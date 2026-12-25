use serde_json::{json, Value};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;

pub fn pipe_address(pipe_name: &str) -> Result<String, String> {
    let trimmed = pipe_name.trim();
    if trimmed.is_empty() {
        return Err("Invalid pipe name".into());
    }
    if trimmed.starts_with(r"\\.\pipe\") || trimmed.starts_with('/') {
        return Ok(trimmed.to_string());
    }
    Ok(format!(r"\\.\pipe\{trimmed}"))
}

pub fn pipe_request(pipe_name: &str, payload: &Value, timeout_ms: u64) -> Result<Value, String> {
    let target = pipe_address(pipe_name)?;
    let clamped_timeout = timeout_ms.max(200);
    let mut line = serde_json::to_string(payload)
        .map_err(|e| format!("Failed to serialize pipe payload: {e}"))?;
    line.push('\n');

    let (tx, rx) = mpsc::channel();
    let target_clone = target.clone();
    thread::spawn(move || {
        let res = pipe_roundtrip_blocking(&target_clone, line.as_bytes(), clamped_timeout);
        let _ = tx.send(res);
    });

    match rx.recv_timeout(Duration::from_millis(clamped_timeout + 150)) {
        Ok(res) => res,
        Err(_) => Err("Pipe request timed out".into()),
    }
}

#[cfg(windows)]
fn pipe_roundtrip_blocking(target: &str, request_bytes: &[u8], timeout_ms: u64) -> Result<Value, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE,
        INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

    let wide: Vec<u16> = OsStr::new(target)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let handle = loop {
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if h != INVALID_HANDLE_VALUE {
            break h;
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_PIPE_BUSY {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Pipe busy timeout".into());
            }
            let wait_ms = remaining.as_millis().min(500) as u32;
            unsafe {
                WaitNamedPipeW(wide.as_ptr(), wait_ms);
            }
            continue;
        }
        return Err(format!("Failed to connect to named pipe {target} (Win32 error {err})"));
    };

    struct HandleGuard(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let _guard = HandleGuard(handle);

    // Write full request
    let mut written_total = 0usize;
    while written_total < request_bytes.len() {
        let mut written: u32 = 0;
        let ok = unsafe {
            WriteFile(
                handle,
                request_bytes[written_total..].as_ptr(),
                (request_bytes.len() - written_total) as u32,
                &mut written,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("Pipe write failed (Win32 error {err})"));
        }
        written_total += written as usize;
    }

    // Read NDJSON line until '\n'
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    loop {
        let mut read_bytes: u32 = 0;
        let ok = unsafe {
            ReadFile(
                handle,
                chunk.as_mut_ptr(),
                chunk.len() as u32,
                &mut read_bytes,
                std::ptr::null_mut(),
            )
        };
        if read_bytes > 0 {
            buf.extend_from_slice(&chunk[..read_bytes as usize]);
            if let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                let line = std::str::from_utf8(&buf[..nl])
                    .map_err(|e| format!("Pipe UTF-8 error: {e}"))?
                    .trim();
                return serde_json::from_str(line)
                    .map_err(|e| format!("Pipe JSON parse error: {e}"));
            }
            if buf.len() > MAX_RESPONSE_BYTES {
                return Err("Pipe response too large (>5 MiB)".into());
            }
        }
        if ok == 0 || read_bytes == 0 {
            if !buf.is_empty() {
                let line = std::str::from_utf8(&buf)
                    .map_err(|e| format!("Pipe UTF-8 error: {e}"))?
                    .trim();
                if !line.is_empty() {
                    return serde_json::from_str(line)
                        .map_err(|e| format!("Pipe JSON parse error: {e}"));
                }
            }
            return Err("Pipe closed before response".into());
        }
    }
}

#[cfg(not(windows))]
fn pipe_roundtrip_blocking(_target: &str, _request_bytes: &[u8], _timeout_ms: u64) -> Result<Value, String> {
    Err("Named pipes require Windows".into())
}

pub fn pipe_wake(pipe_name: &str, session_id: &str) -> bool {
    let payload = json!({
        "op": "wake",
        "sessionId": session_id,
    });
    match pipe_request(pipe_name, &payload, 500) {
        Ok(reply) => {
            reply.get("ok").and_then(Value::as_bool).unwrap_or(false)
                && reply.get("woken").and_then(Value::as_bool).unwrap_or(false)
        }
        Err(_) => false,
    }
}

pub fn pipe_wait_result(
    pipe_name: &str,
    session_id: &str,
    job_id: &str,
    timeout_ms: u64,
) -> Option<Value> {
    if timeout_ms == 0 {
        return None;
    }
    let clamped = timeout_ms.clamp(50, 10_000);
    let payload = json!({
        "op": "wait",
        "sessionId": session_id,
        "jobId": job_id,
        "timeoutMs": clamped,
    });
    match pipe_request(pipe_name, &payload, clamped + 1000) {
        Ok(reply) => {
            let ok = reply.get("ok").and_then(Value::as_bool).unwrap_or(false);
            let done = reply.get("done").and_then(Value::as_bool).unwrap_or(false);
            if ok && done {
                if let Some(res) = reply.get("result") {
                    if res.is_object() {
                        return Some(res.clone());
                    }
                }
            }
            None
        }
        Err(_) => None,
    }
}

#[cfg(all(test, windows))]
pub mod test_support {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    /// Spawns a single-request Windows Named Pipe server on a background thread for testing.
    pub fn spawn_one_shot_pipe_server<F>(pipe_name: &str, handler: F) -> thread::JoinHandle<()>
    where
        F: FnOnce(Value) -> Value + Send + 'static,
    {
        let full = pipe_address(pipe_name).expect("valid pipe name");
        let wide: Vec<u16> = OsStr::new(&full)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // Create the pipe synchronously BEFORE returning so the client can connect immediately!
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                2000,
                std::ptr::null(),
            )
        };
        assert_ne!(handle, INVALID_HANDLE_VALUE, "CreateNamedPipeW failed");

        let raw_handle = handle as usize;
        thread::spawn(move || {
            let handle = raw_handle as windows_sys::Win32::Foundation::HANDLE;
            unsafe {
                let _ = ConnectNamedPipe(handle, std::ptr::null_mut());
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let mut read: u32 = 0;
                    let ok = ReadFile(
                        handle,
                        chunk.as_mut_ptr(),
                        chunk.len() as u32,
                        &mut read,
                        std::ptr::null_mut(),
                    );
                    if read > 0 {
                        buf.extend_from_slice(&chunk[..read as usize]);
                        if buf.contains(&b'\n') {
                            break;
                        }
                    }
                    if ok == 0 || read == 0 {
                        break;
                    }
                }
                let line = String::from_utf8_lossy(&buf);
                let req: Value = serde_json::from_str(line.trim()).unwrap_or(json!({}));
                let resp = handler(req);
                let mut out = serde_json::to_string(&resp).unwrap();
                out.push('\n');
                let mut written: u32 = 0;
                WriteFile(
                    handle,
                    out.as_ptr(),
                    out.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                );
                FlushFileBuffers(handle);
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
        })
    }
}
