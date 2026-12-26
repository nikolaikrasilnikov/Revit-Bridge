use crate::mcp::{McpServer, MCP_PROTOCOL_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use uuid::Uuid;

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_HEADER_LINES: usize = 128;

/// Generate a cryptographically random 32-byte (64-char hex) bearer token using OS CSPRNG.
pub fn generate_bearer_token() -> String {
    let mut hasher = Sha256::new();
    // 3 * 122 bits = 366 bits of OS CSPRNG entropy via uuid v4 (getrandom)
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.update(Uuid::new_v4().as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Constant-time byte comparison to prevent timing side-channels on Bearer auth.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff: u8 = if a.len() == b.len() { 0 } else { 1 };
    for i in 0..max_len {
        let ba = a.get(i).copied().unwrap_or(0);
        let bb = b.get(i).copied().unwrap_or(0);
        diff |= ba ^ bb;
    }
    diff == 0
}

/// Validate `Origin` header against DNS rebinding: absent Origin is allowed (non-browser clients),
/// while present Origin MUST be strictly localhost / 127.0.0.1 / [::1].
pub fn is_allowed_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    if trimmed.is_empty() {
        return true;
    }
    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else {
        return false;
    };
    // Strip optional trailing slash (RFC 6454 origins don't have paths, reject any path)
    if rest.contains('/') || rest.contains('?') || rest.contains('#') || rest.contains('@') {
        return false;
    }
    let host = if let Some(after_bracket) = rest.strip_prefix("[::1]") {
        if after_bracket.is_empty() || is_valid_port_suffix(after_bracket) {
            return true;
        }
        return false;
    } else {
        match rest.split_once(':') {
            Some((h, port)) => {
                if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                    return false;
                }
                h
            }
            None => rest,
        }
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

fn is_valid_port_suffix(s: &str) -> bool {
    match s.strip_prefix(':') {
        Some(p) => !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

pub struct HttpServerHandle {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}

impl HttpServerHandle {
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Unblock accept() with a quick loopback connect
        let _ = TcpStream::connect(self.addr);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for HttpServerHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Start an opt-in Streamable HTTP server in a background thread (used by tests & embedders).
pub fn spawn_http_server(
    bind_addr: &str,
    server: Arc<McpServer>,
    token: String,
) -> Result<HttpServerHandle, String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Failed to bind HTTP listener on '{bind_addr}': {e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("Failed to read listener address: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    let token = Arc::new(token);

    let join = thread::spawn(move || {
        for incoming in listener.incoming() {
            if stop_bg.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(stream) = incoming {
                if stop_bg.load(Ordering::SeqCst) {
                    break;
                }
                let srv = Arc::clone(&server);
                let tok = Arc::clone(&token);
                thread::spawn(move || {
                    handle_connection(stream, &srv, &tok);
                });
            }
        }
    });

    Ok(HttpServerHandle {
        addr,
        stop,
        join: Some(join),
    })
}

/// Run the blocking Streamable HTTP MCP server on `bind_addr` until interrupted.
pub fn run_http_server(
    bind_addr: &str,
    server: Arc<McpServer>,
    token: String,
) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Failed to bind HTTP listener on '{bind_addr}': {e}"))?;
    let actual_addr = listener
        .local_addr()
        .map_err(|e| format!("Failed to read bound address: {e}"))?;
    let token = Arc::new(token);

    eprintln!(
        "revit-bridge {} Streamable HTTP listening on http://{actual_addr} (MCP {MCP_PROTOCOL_VERSION})",
        env!("CARGO_PKG_VERSION")
    );
    eprintln!("  Endpoints: GET /health, POST /mcp (Authorization: Bearer <token>)");

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let srv = Arc::clone(&server);
                let tok = Arc::clone(&token);
                thread::spawn(move || {
                    handle_connection(stream, &srv, &tok);
                });
            }
            Err(e) => {
                eprintln!("HTTP accept error: {e}");
            }
        }
    }
    Ok(())
}

fn handle_connection(stream: TcpStream, server: &McpServer, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut writer = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut reader = BufReader::new(stream);

    // 1. Read HTTP request line
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.trim_end_matches(&['\r', '\n'][..]).split_whitespace().collect();
    if parts.len() < 2 {
        let _ = write_json_response(
            &mut writer,
            400,
            "Bad Request",
            &[],
            &json!({ "error": "Malformed HTTP request line" }),
        );
        return;
    }
    let method = parts[0];
    let target = parts[1].split('?').next().unwrap_or(parts[1]);

    // 2. Read HTTP headers
    let mut headers: HashMap<String, String> = HashMap::new();
    for _ in 0..MAX_HEADER_LINES {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
            Err(_) => return,
        }
    }

    // 3. Route dispatch
    match (method, target) {
        ("GET", "/health") => {
            let body = json!({
                "ok": true,
                "name": "revit-bridge",
                "version": env!("CARGO_PKG_VERSION"),
                "transport": "streamable-http",
            });
            let _ = write_json_response(&mut writer, 200, "OK", &[], &body);
        }
        ("POST", "/mcp") => {
            // Origin check (DNS rebinding guard)
            if let Some(origin) = headers.get("origin") {
                if !is_allowed_origin(origin) {
                    let _ = write_json_response(
                        &mut writer,
                        403,
                        "Forbidden",
                        &[],
                        &json!({ "error": "Forbidden Origin header (localhost only)" }),
                    );
                    return;
                }
            }

            // Bearer auth check (constant-time)
            let provided = headers
                .get("authorization")
                .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")));
            let authorized = provided
                .map(|p| constant_time_eq(p.as_bytes(), token.as_bytes()))
                .unwrap_or(false);
            if !authorized {
                let _ = write_json_response(
                    &mut writer,
                    401,
                    "Unauthorized",
                    &[("WWW-Authenticate", "Bearer realm=\"revit-bridge\"")],
                    &json!({ "error": "Missing or invalid Bearer token" }),
                );
                return;
            }

            // Read body according to Content-Length
            let content_len: usize = headers
                .get("content-length")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if content_len > MAX_BODY_BYTES {
                let _ = write_json_response(
                    &mut writer,
                    413,
                    "Payload Too Large",
                    &[],
                    &json!({ "error": "Request body exceeds 4 MiB limit" }),
                );
                return;
            }
            let mut body_bytes = vec![0u8; content_len];
            if content_len > 0 && reader.read_exact(&mut body_bytes).is_err() {
                let _ = write_json_response(
                    &mut writer,
                    400,
                    "Bad Request",
                    &[],
                    &json!({ "error": "Incomplete HTTP request body" }),
                );
                return;
            }

            let msg: Value = match serde_json::from_slice(&body_bytes) {
                Ok(v) => v,
                Err(e) => {
                    let _ = write_json_response(
                        &mut writer,
                        400,
                        "Bad Request",
                        &[("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)],
                        &json!({
                            "jsonrpc": "2.0",
                            "id": Value::Null,
                            "error": { "code": -32700, "message": format!("Parse error: {e}") }
                        }),
                    );
                    return;
                }
            };

            match server.handle_message(&msg) {
                Some(resp) => {
                    let _ = write_json_response(
                        &mut writer,
                        200,
                        "OK",
                        &[("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)],
                        &resp,
                    );
                }
                None => {
                    let _ = write_empty_response(
                        &mut writer,
                        202,
                        "Accepted",
                        &[("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)],
                    );
                }
            }
        }
        (_, "/health") | (_, "/mcp") => {
            let _ = write_json_response(
                &mut writer,
                405,
                "Method Not Allowed",
                &[],
                &json!({ "error": format!("Method {method} not allowed for {target}") }),
            );
        }
        _ => {
            let _ = write_json_response(
                &mut writer,
                404,
                "Not Found",
                &[],
                &json!({ "error": format!("Not found: {target}") }),
            );
        }
    }
}

fn write_json_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    extra_headers: &[(&str, &str)],
    body: &Value,
) -> std::io::Result<()> {
    let payload = body.to_string();
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        payload.len()
    );
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

fn write_empty_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    extra_headers: &[(&str, &str)],
) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n"
    );
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.flush()
}
