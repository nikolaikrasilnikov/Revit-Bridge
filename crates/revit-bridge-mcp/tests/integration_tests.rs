use chrono::Utc;
use revit_bridge_mcp::catalog::Catalog;
use revit_bridge_mcp::clients::{
    connect_client, default_clients_for, disconnect_client, list_clients,
};
use revit_bridge_mcp::code_mode::{run_code_mode, CodeModeRequest};
use revit_bridge_mcp::config::{BridgeConfig, Toolset};
use revit_bridge_mcp::mcp::{McpServer, MCP_PROTOCOL_VERSION};
use revit_bridge_mcp::pipe::{pipe_wait_result, pipe_wake};
use revit_bridge_mcp::revit_ops::{OperationDispatcher, RevitManager};
use revit_bridge_mcp::security::{
    compute_script_hash, redact_paths, ConfirmTokenStore, Policy,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::tempdir;
use uuid::Uuid;

struct MockDispatcher {
    recorded: Mutex<Vec<(String, Value)>>,
}

impl MockDispatcher {
    fn new() -> Self {
        Self {
            recorded: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.recorded.lock().unwrap().clone()
    }
}

impl OperationDispatcher for MockDispatcher {
    fn dispatch(&self, name: &str, args: Value) -> Result<Value, String> {
        self.recorded
            .lock()
            .unwrap()
            .push((name.to_string(), args.clone()));
        match name {
            "revit_sessions" => Ok(json!([
                {
                    "sessionId": "11111111-1111-4111-8111-111111111111",
                    "version": "2025",
                    "alive": true,
                    "heartbeatFresh": true,
                }
            ])),
            "revit_model_summary" => Ok(json!({
                "jobId": "22222222-2222-4222-8222-222222222222",
                "status": "queued",
                "operation": "model_summary",
            })),
            "revit_execute_code" => {
                let mode = args
                    .get("transactionMode")
                    .and_then(Value::as_str)
                    .unwrap_or("transaction");
                Ok(json!({
                    "jobId": "33333333-3333-4333-8333-333333333333",
                    "status": "queued",
                    "executedMode": mode,
                }))
            }
            "revit_save_model" => Ok(json!({
                "jobId": "44444444-4444-4444-8444-444444444444",
                "status": "queued",
                "saved": true,
            })),
            _ => Ok(json!({ "ok": true, "op": name })),
        }
    }
}

fn make_test_server(toolset: Toolset) -> (tempfile::TempDir, McpServer) {
    let dir = tempdir().expect("tempdir");
    let ws = dir.path().join("work");
    let st = dir.path().join("state");
    fs::create_dir_all(&ws).unwrap();
    fs::create_dir_all(&st).unwrap();
    let cfg = BridgeConfig::for_dirs(ws, st);
    let policy = Policy::default();
    let tokens = Arc::new(ConfirmTokenStore::new());
    let mgr = RevitManager::new(cfg, policy.clone(), Arc::clone(&tokens));
    let server = McpServer::new(mgr, toolset, policy, tokens);
    (dir, server)
}

#[test]
fn test_mcp_handshake_annotations_and_resources() {
    let (_dir, server) = make_test_server(Toolset::Code);

    // 1. initialize
    let init = server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": MCP_PROTOCOL_VERSION }
        }))
        .expect("init response");
    assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    assert_eq!(init["result"]["serverInfo"]["name"], "revit-bridge");
    assert!(init["result"]["serverInfo"]["jsEngine"]
        .as_str()
        .unwrap()
        .contains("rquickjs"));

    // 2. notifications/initialized -> None
    assert!(server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))
        .is_none());

    // 3. ping
    let ping = server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }))
        .unwrap();
    assert_eq!(ping["result"], json!({}));

    // 4. tools/list in code toolset -> 2 tools, each with MCP Tool Annotations
    let list = server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }))
        .unwrap();
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    for t in tools {
        let ann = t.get("annotations").expect("tool annotations present");
        assert!(ann.get("readOnlyHint").unwrap().is_boolean());
        assert!(ann.get("destructiveHint").unwrap().is_boolean());
        assert!(ann.get("idempotentHint").unwrap().is_boolean());
        assert!(ann.get("openWorldHint").unwrap().is_boolean());
    }

    // 5. tools/list in full toolset -> all catalog tools + 2 entry tools, all annotated
    let (_dir2, full_server) = make_test_server(Toolset::Full);
    let full_list = full_server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list" }))
        .unwrap();
    let full_tools = full_list["result"]["tools"].as_array().unwrap();
    assert_eq!(full_tools.len(), full_server.catalog.all().len() + 2);
    for t in full_tools {
        assert!(t.get("annotations").is_some());
    }

    // 6. resources/list & resources/read
    let res_list = server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/list" }))
        .unwrap();
    let uris: Vec<&str> = res_list["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert!(uris.contains(&"revit://catalog.d.ts"));
    assert!(uris.contains(&"revit://policy"));
    assert!(uris.contains(&"revit://sessions"));

    for uri in ["revit://catalog.d.ts", "revit://policy", "revit://sessions"] {
        let read = server
            .handle_message(&json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "resources/read",
                "params": { "uri": uri }
            }))
            .unwrap();
        let text = read["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(!text.is_empty(), "resource {uri} should not be empty");
    }
}

#[test]
fn test_auto_generated_dts_matches_catalog_and_saves_tokens() {
    let (_dir, server) = make_test_server(Toolset::Code);
    let catalog = Catalog::new();
    let dts = catalog.generate_dts(None, 0, None);

    assert!(dts.contains("declare namespace revit {"));
    assert!(dts.contains("function call<T = unknown>"));
    for op in catalog.all() {
        let needle = format!("function {}(", op.js_method);
        assert!(
            dts.contains(&needle),
            "Generated .d.ts missing typed method for {} ({needle})",
            op.name
        );
    }

    // Verify upgraded revit_capture_view & new v2.0 operations are in .d.ts
    assert!(dts.contains("function modelSummary("));
    assert!(dts.contains("function spatialQuery("));
    assert!(dts.contains("function captureView("));
    assert!(dts.contains("highlight?: { ids: string[]; color?: string; label?: string }[]"));
    assert!(dts.contains("dimOthers?: boolean"));
    assert!(dts.contains("autoZoom?: boolean"));
    assert!(dts.contains("markers?: boolean"));
    assert!(dts.contains("showLegend?: boolean"));
    assert!(dts.contains("returnImage?: boolean"));
    assert!(dts.contains("function confirmStatus("));

    // Verify revit_tools defaults to dts and is significantly more compact than json
    let dts_resp = server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": { "name": "revit_tools", "arguments": { "limit": 50 } }
        }))
        .unwrap();
    let dts_text = dts_resp["result"]["content"][0]["text"].as_str().unwrap();
    let dts_json: Value = serde_json::from_str(dts_text).unwrap();
    assert_eq!(dts_json["format"], "dts");

    let json_resp = server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": "revit_tools", "arguments": { "format": "json", "limit": 50 } }
        }))
        .unwrap();
    let json_text = json_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        dts_text.len() < json_text.len() / 2,
        "DTS ({}) should be dramatically smaller than JSON ({})",
        dts_text.len(),
        json_text.len()
    );
}

#[test]
fn test_code_mode_typed_facade_and_dry_run_confirm_token_flow() {
    let catalog = Catalog::new();
    let mock = MockDispatcher::new();
    let tokens = ConfirmTokenStore::new();
    let mut policy = Policy::default();
    policy.require_confirm_for_writes = true;

    // 1. Both revit.call() and typed revit.sessions() / revit.modelSummary() work
    let read_req = CodeModeRequest {
        code: r#"
            const s1 = await revit.sessions();
            const s2 = await revit.call("revit_sessions", {});
            const sum = await revit.modelSummary({
                sessionId: s1[0].sessionId,
                documentId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            });
            return { count: s1.length, same: s1.length === s2.length, op: sum.operation };
        "#
        .into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let res = run_code_mode(&read_req, &catalog, &mock, &policy, &tokens);
    assert_eq!(res["status"], "completed", "res={res}");
    assert_eq!(res["value"]["count"], 1);
    assert_eq!(res["value"]["same"], true);
    assert_eq!(res["value"]["op"], "model_summary");

    // 2. Without dryRun or confirmToken, policy RequireConfirmForWrites blocks mutation
    let mutate_code = r#"
        const exec = await revit.executeCode({
            sessionId: "11111111-1111-4111-8111-111111111111",
            documentId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            code: "return 42;",
            transactionMode: "transaction",
        });
        const saved = await revit.saveModel({
            sessionId: "11111111-1111-4111-8111-111111111111",
            documentId: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            expectedPath: "",
            authorizeSave: true,
        });
        return { exec, saved };
    "#;
    let blocked_req = CodeModeRequest {
        code: mutate_code.into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: None,
        args: json!({ "tag": "v1" }),
    };
    let blocked = run_code_mode(&blocked_req, &catalog, &mock, &policy, &tokens);
    assert_eq!(blocked["status"], "failed");
    assert!(blocked["error"]
        .as_str()
        .unwrap()
        .contains("RequireConfirmForWrites"));

    // 3. Run with dryRun: true -> downgrades executeCode to preview, blocks saveModel, issues confirmToken
    let dry_mock = MockDispatcher::new();
    let dry_req = CodeModeRequest {
        code: mutate_code.into(),
        timeout_ms: 5000,
        dry_run: true,
        confirm_token: None,
        args: json!({ "tag": "v1" }),
    };
    let dry_res = run_code_mode(&dry_req, &catalog, &dry_mock, &policy, &tokens);
    assert_eq!(dry_res["status"], "completed", "dry_res={dry_res}");
    assert_eq!(dry_res["dryRun"], true);
    assert_eq!(dry_res["dryRunReport"]["mutationCount"], 2);
    assert_eq!(dry_res["dryRunReport"]["previewResults"].as_array().unwrap().len(), 1);
    let token = dry_res["confirmToken"].as_str().unwrap().to_string();
    assert!(token.starts_with("rbc_"));

    // Verify mock saw ONLY downgraded preview executeCode and NEVER saw revit_save_model!
    let dry_calls = dry_mock.calls();
    assert_eq!(dry_calls.len(), 1);
    assert_eq!(dry_calls[0].0, "revit_execute_code");
    assert_eq!(dry_calls[0].1["transactionMode"], "preview");

    // 4. Inspect token status before consumption
    let status = tokens.status(Some(&token));
    assert_eq!(status["valid"], true);
    assert_eq!(status["state"], "valid");

    // 5. Tampered script MUST be rejected
    let tampered_code_req = CodeModeRequest {
        code: format!("{mutate_code}\n// tampered"),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: Some(token.clone()),
        args: json!({ "tag": "v1" }),
    };
    let tampered_res = run_code_mode(&tampered_code_req, &catalog, &dry_mock, &policy, &tokens);
    assert_eq!(tampered_res["status"], "failed");
    assert!(tampered_res["error"].as_str().unwrap().contains("mismatch"));

    // 6. Tampered args MUST be rejected
    let tampered_args_req = CodeModeRequest {
        code: mutate_code.into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: Some(token.clone()),
        args: json!({ "tag": "v2" }),
    };
    let tampered_args_res =
        run_code_mode(&tampered_args_req, &catalog, &dry_mock, &policy, &tokens);
    assert_eq!(tampered_args_res["status"], "failed");
    assert!(tampered_args_res["error"]
        .as_str()
        .unwrap()
        .contains("mismatch"));

    // 7. Exact script + args + valid confirmToken SUCCEEDS and executes real transaction & saveModel
    let commit_mock = MockDispatcher::new();
    let commit_req = CodeModeRequest {
        code: mutate_code.into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: Some(token.clone()),
        args: json!({ "tag": "v1" }),
    };
    let commit_res = run_code_mode(&commit_req, &catalog, &commit_mock, &policy, &tokens);
    assert_eq!(commit_res["status"], "completed", "commit_res={commit_res}");
    assert_eq!(commit_res["confirmedExecution"], true);
    let committed_calls = commit_mock.calls();
    assert_eq!(committed_calls.len(), 2);
    assert_eq!(committed_calls[0].0, "revit_execute_code");
    assert_eq!(committed_calls[0].1["transactionMode"], "transaction");
    assert_eq!(committed_calls[1].0, "revit_save_model");

    // 8. Reusing the same token MUST be rejected (single-use)
    let reuse_res = run_code_mode(&commit_req, &catalog, &commit_mock, &policy, &tokens);
    assert_eq!(reuse_res["status"], "failed");
    assert!(reuse_res["error"]
        .as_str()
        .unwrap()
        .contains("already been consumed"));

    // 9. Expired token MUST be rejected
    let hash = compute_script_hash("return 1;", &json!({}));
    let exp_tok = tokens.issue(hash.clone(), "expiring".into(), 0);
    std::thread::sleep(Duration::from_millis(15));
    let exp_err = tokens.verify_and_consume(&exp_tok.token, &hash).unwrap_err();
    assert!(exp_err.contains("expired"), "unexpected err: {exp_err}");
}

#[test]
fn test_sandbox_torture_escape_infinite_loop_and_memory_bomb() {
    let catalog = Catalog::new();
    let mock = MockDispatcher::new();
    let tokens = ConfirmTokenStore::new();
    let policy = Policy::default();

    // 1. Host escape surface is absent & revit facade is frozen
    let escape_req = CodeModeRequest {
        code: r#"
            return {
                hasProcess: typeof process !== 'undefined',
                hasRequire: typeof require !== 'undefined',
                hasFetch: typeof fetch !== 'undefined',
                hasDispatch: typeof __revit_dispatch !== 'undefined',
                revitFrozen: Object.isFrozen(revit),
            };
        "#
        .into(),
        timeout_ms: 2000,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let esc = run_code_mode(&escape_req, &catalog, &mock, &policy, &tokens);
    assert_eq!(esc["status"], "completed");
    assert_eq!(esc["value"]["hasProcess"], false);
    assert_eq!(esc["value"]["hasRequire"], false);
    assert_eq!(esc["value"]["hasFetch"], false);
    assert_eq!(esc["value"]["hasDispatch"], false);
    assert_eq!(esc["value"]["revitFrozen"], true);

    // 2. Infinite loop killed quickly by interrupt handler
    let start = Instant::now();
    let loop_req = CodeModeRequest {
        code: "while (true) {}".into(),
        timeout_ms: 150,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let loop_res = run_code_mode(&loop_req, &catalog, &mock, &policy, &tokens);
    let elapsed = start.elapsed();
    assert_eq!(loop_res["status"], "timed_out", "loop_res={loop_res}");
    assert!(
        elapsed < Duration::from_millis(1000),
        "infinite loop took too long: {elapsed:?}"
    );

    // 3. Memory bomb contained by 32 MiB QuickJS cap without crashing the host
    let bomb_req = CodeModeRequest {
        code: r#"
            const chunks = [];
            const mb = "A".repeat(1024 * 1024);
            for (let i = 0; i < 128; i++) {
                chunks.push(mb + i);
            }
            return chunks.length;
        "#
        .into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let bomb_res = run_code_mode(&bomb_req, &catalog, &mock, &policy, &tokens);
    assert_ne!(
        bomb_res["status"], "completed",
        "memory bomb should fail under 32 MiB cap, got {bomb_res}"
    );

    // 4. Server survives cleanly after torture tests
    let ok_req = CodeModeRequest {
        code: "return 2 + 2;".into(),
        timeout_ms: 2000,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let ok_res = run_code_mode(&ok_req, &catalog, &mock, &policy, &tokens);
    assert_eq!(ok_res["status"], "completed");
    assert_eq!(ok_res["value"], 4);
}

#[test]
fn test_path_redaction() {
    assert_eq!(
        redact_paths(r"C:\Users\nikolai\Desktop\a.rvt"),
        r"<USERPROFILE>\Desktop\a.rvt"
    );
    assert_eq!(
        redact_paths("C:/Users/nikolai/Documents/test.rvt"),
        "<USERPROFILE>/Documents/test.rvt"
    );
    assert_eq!(
        redact_paths(r"Error opening d:\USERS\Alice\project\x.rvt"),
        r"Error opening <USERPROFILE>\project\x.rvt"
    );
}

#[cfg(windows)]
#[test]
fn test_windows_named_pipe_round_trip() {
    // Use our own native Windows Named Pipe server to test real Win32 pipe/1 NDJSON traffic
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::thread;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    fn run_pipe_once(pipe_name: &str, response: Value) -> thread::JoinHandle<Value> {
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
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
        let raw = handle as usize;
        thread::spawn(move || {
            let h = raw as windows_sys::Win32::Foundation::HANDLE;
            unsafe {
                let _ = ConnectNamedPipe(h, std::ptr::null_mut());
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let mut read: u32 = 0;
                    let ok = ReadFile(
                        h,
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
                let req_val = serde_json::from_str(line.trim()).unwrap_or(Value::Null);
                let mut out = serde_json::to_string(&response).unwrap();
                out.push('\n');
                let mut written: u32 = 0;
                WriteFile(
                    h,
                    out.as_ptr(),
                    out.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                );
                FlushFileBuffers(h);
                DisconnectNamedPipe(h);
                CloseHandle(h);
                req_val
            }
        })
    }

    let sid = Uuid::new_v4().to_string();
    let jid = Uuid::new_v4().to_string();

    // 1. Test `wake`
    let pipe1 = format!("RevitWorkspaceBridge.test.wake.{}", Uuid::new_v4().simple());
    let srv1 = run_pipe_once(&pipe1, json!({ "ok": true, "woken": true }));
    assert!(pipe_wake(&pipe1, &sid));
    let received1 = srv1.join().unwrap();
    assert_eq!(received1["op"], "wake");
    assert_eq!(received1["sessionId"], sid);

    // 2. Test `wait`
    let pipe2 = format!("RevitWorkspaceBridge.test.wait.{}", Uuid::new_v4().simple());
    let srv2 = run_pipe_once(
        &pipe2,
        json!({
            "ok": true,
            "done": true,
            "result": { "jobId": jid, "status": "completed", "elements": 12 }
        }),
    );
    let waited = pipe_wait_result(&pipe2, &sid, &jid, 1000).expect("pipe_wait_result");
    assert_eq!(waited["status"], "completed");
    assert_eq!(waited["elements"], 12);
    let received2 = srv2.join().unwrap();
    assert_eq!(received2["op"], "wait");
    assert_eq!(received2["jobId"], jid);
}

#[test]
fn test_durable_queue_read_only_lock_and_saved_tools() {
    let dir = tempdir().unwrap();
    let ws = dir.path().join("work");
    let st = dir.path().join("state");
    fs::create_dir_all(&ws).unwrap();
    fs::create_dir_all(&st).unwrap();

    let sid = Uuid::new_v4().to_string();
    let sess_dir = st.join("sessions").join(&sid);
    fs::create_dir_all(&sess_dir).unwrap();
    // Use current process PID so is_pid_alive returns true!
    let sess_json = json!({
        "sessionId": sid,
        "pid": std::process::id(),
        "version": "2025",
        "heartbeatUtc": Utc::now().to_rfc3339(),
        "capabilities": { "guardedExecution": true, "atomicJobClaims": true }
    });
    fs::write(
        sess_dir.join("session.json"),
        serde_json::to_vec_pretty(&sess_json).unwrap(),
    )
    .unwrap();

    let cfg = BridgeConfig::for_dirs(ws, st);
    let tokens = Arc::new(ConfirmTokenStore::new());
    let mgr = RevitManager::new(cfg, Policy::default(), tokens);

    // 1. Discover active session
    let sessions = mgr.dispatch("revit_sessions", json!({})).unwrap();
    assert_eq!(sessions.as_array().unwrap().len(), 1);
    assert_eq!(sessions[0]["alive"], true);

    // 2. Submit revit_model_summary -> queued -> cancel
    let doc_id = Uuid::new_v4().to_string();
    let queued = mgr
        .dispatch(
            "revit_model_summary",
            json!({ "sessionId": sid, "documentId": doc_id }),
        )
        .unwrap();
    assert_eq!(queued["status"], "queued");
    let job_id = queued["jobId"].as_str().unwrap().to_string();

    let cancelled = mgr
        .dispatch("revit_cancel_job", json!({ "sessionId": sid, "jobId": job_id }))
        .unwrap();
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["cancellationAccepted"], true);

    // 3. Read-only lock blocks writes & allows reads
    let locked = mgr
        .dispatch(
            "revit_set_read_only",
            json!({ "enabled": true, "reason": "QA audit" }),
        )
        .unwrap();
    assert_eq!(locked["readOnly"], true);

    let write_err = mgr
        .dispatch(
            "revit_execute_code",
            json!({
                "sessionId": sid,
                "documentId": doc_id,
                "code": "return 1;",
                "transactionMode": "transaction"
            }),
        )
        .unwrap_err();
    assert!(write_err.contains("read-only"));

    mgr.dispatch("revit_set_read_only", json!({ "enabled": false }))
        .unwrap();
    let write_ok = mgr
        .dispatch(
            "revit_execute_code",
            json!({
                "sessionId": sid,
                "documentId": doc_id,
                "code": "return 1;",
                "transactionMode": "transaction"
            }),
        )
        .unwrap();
    assert_eq!(write_ok["status"], "queued");

    // 4. Saved tools save/list/get/export/delete/import
    mgr.dispatch(
        "revit_save_tool",
        json!({
            "name": "count-walls",
            "title": "Count Walls",
            "description": "Counts wall elements",
            "code": "return 0;",
            "transactionMode": "query",
            "pack": "qa"
        }),
    )
    .unwrap();
    let listed = mgr.dispatch("revit_list_tools", json!({})).unwrap();
    assert_eq!(listed["total"], 1);
    mgr.dispatch(
        "revit_export_pack",
        json!({ "packName": "qa", "path": "qa.mcptools.json" }),
    )
    .unwrap();
    mgr.dispatch("revit_delete_tool", json!({ "name": "count-walls" }))
        .unwrap();
    assert_eq!(
        mgr.dispatch("revit_list_tools", json!({})).unwrap()["total"],
        0
    );
    let imp = mgr
        .dispatch("revit_import_pack", json!({ "path": "qa.mcptools.json" }))
        .unwrap();
    assert_eq!(imp["imported"], 1);
}

#[test]
fn test_clients_manager_json_and_toml_preserve_and_backup() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("home");
    let appdata = dir.path().join("appdata");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&appdata).unwrap();

    let clients = default_clients_for(&home, &appdata);
    assert_eq!(clients.len(), 11, "Must support all 11 AI clients");

    let exe = PathBuf::from(r"C:\Program Files\RevitBridge\revit-bridge.exe");

    // Pre-populate Claude Desktop JSON with another MCP server
    let claude = clients.iter().find(|c| c.id == "claude-desktop").unwrap();
    fs::create_dir_all(claude.config_path.parent().unwrap()).unwrap();
    fs::write(
        &claude.config_path,
        serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "other-server": { "command": "npx", "args": ["-y", "other"] }
            },
            "theme": "dark"
        }))
        .unwrap(),
    )
    .unwrap();

    // Pre-populate Codex TOML with another MCP server & comment
    let codex = clients.iter().find(|c| c.id == "codex").unwrap();
    fs::create_dir_all(codex.config_path.parent().unwrap()).unwrap();
    fs::write(
        &codex.config_path,
        "# Existing Codex config\nmodel = \"gpt-5\"\n\n[mcp_servers.other-tool]\ncommand = \"other\"\nargs = []\n",
    )
    .unwrap();

    // Pre-populate VS Code, OpenCode, Zed
    for id in ["vscode", "opencode", "zed"] {
        let c = clients.iter().find(|x| x.id == id).unwrap();
        fs::create_dir_all(c.config_path.parent().unwrap()).unwrap();
        fs::write(&c.config_path, "{}").unwrap();
    }

    // Connect Claude Desktop (JSON), Codex (TOML), VS Code, OpenCode, Zed
    for id in ["claude-desktop", "codex", "vscode", "opencode", "zed"] {
        let res = connect_client(id, &exe, "code", &clients).unwrap();
        assert_eq!(res["connected"], true);
        let bak = res["backup"].as_str().expect("backup path created");
        assert!(PathBuf::from(bak).exists(), "backup file must exist for {id}");
    }

    // Verify list_clients sees them as connected
    let statuses = list_clients(&exe, &clients);
    for id in ["claude-desktop", "codex", "vscode", "opencode", "zed"] {
        let s = statuses.iter().find(|x| x.id == id).unwrap();
        assert!(s.connected, "{id} should be connected");
    }

    // Verify other servers & settings preserved in JSON and TOML
    let claude_json: Value =
        serde_json::from_str(&fs::read_to_string(&claude.config_path).unwrap()).unwrap();
    assert!(claude_json["mcpServers"]["other-server"].is_object());
    assert!(claude_json["mcpServers"]["revit-bridge"].is_object());
    assert_eq!(claude_json["theme"], "dark");

    let codex_text = fs::read_to_string(&codex.config_path).unwrap();
    assert!(codex_text.contains("[mcp_servers.other-tool]"));
    assert!(codex_text.contains("[mcp_servers.revit-bridge]"));
    assert!(codex_text.contains("model = \"gpt-5\""));

    // Disconnect Claude Desktop and Codex -> revit-bridge removed, others intact!
    let disc_claude = disconnect_client("claude-desktop", &exe, &clients).unwrap();
    assert_eq!(disc_claude["changed"], true);
    let claude_after: Value =
        serde_json::from_str(&fs::read_to_string(&claude.config_path).unwrap()).unwrap();
    assert!(claude_after["mcpServers"]["other-server"].is_object());
    assert!(claude_after["mcpServers"].get("revit-bridge").is_none());

    let disc_codex = disconnect_client("codex", &exe, &clients).unwrap();
    assert_eq!(disc_codex["changed"], true);
    let codex_after = fs::read_to_string(&codex.config_path).unwrap();
    assert!(codex_after.contains("[mcp_servers.other-tool]"));
    assert!(!codex_after.contains("[mcp_servers.revit-bridge]"));

    let statuses_after = list_clients(&exe, &clients);
    assert!(!statuses_after
        .iter()
        .find(|x| x.id == "claude-desktop")
        .unwrap()
        .connected);
    assert!(!statuses_after.iter().find(|x| x.id == "codex").unwrap().connected);
}

#[test]
fn test_confirm_hash_canonical_key_order_and_call_limit() {
    let h1 = compute_script_hash("return 1;", &json!({ "b": 2, "a": 1, "nested": { "y": 9, "x": 8 } }));
    let h2 = compute_script_hash("return 1;", &json!({ "a": 1, "b": 2, "nested": { "x": 8, "y": 9 } }));
    assert_eq!(h1, h2, "Canonical JSON hashing must ignore key order");

    let catalog = Catalog::new();
    let mock = MockDispatcher::new();
    let tokens = ConfirmTokenStore::new();
    let policy = Policy::default();

    let too_many_calls = CodeModeRequest {
        code: r#"
            for (let i = 0; i < 40; i++) {
                await revit.sessions();
            }
            return "done";
        "#
        .into(),
        timeout_ms: 5000,
        dry_run: false,
        confirm_token: None,
        args: json!({}),
    };
    let res = run_code_mode(&too_many_calls, &catalog, &mock, &policy, &tokens);
    assert_eq!(res["status"], "failed");
    assert!(res["error"]
        .as_str()
        .unwrap()
        .contains("call limit exceeded"));
}

#[test]
fn test_capture_view_inline_image_mcp_content_block() {
    let (dir, server) = make_test_server(Toolset::Full);
    let sid = Uuid::new_v4().to_string();
    let jid = Uuid::new_v4().to_string();
    let sess_dir = dir.path().join("state").join("sessions").join(&sid);
    fs::create_dir_all(sess_dir.join("submitted")).unwrap();
    fs::create_dir_all(sess_dir.join("results")).unwrap();

    // Write tiny PNG file and synthetic completed capture_view job
    let png_path = dir.path().join("work").join("shot.png");
    let png_bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    fs::write(&png_path, png_bytes).unwrap();
    fs::write(
        sess_dir.join("submitted").join(format!("{jid}.json")),
        serde_json::to_vec(&json!({
            "jobId": jid,
            "sessionId": sid,
            "operation": "capture_view",
            "args": { "returnImage": true }
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        sess_dir.join("results").join(format!("{jid}.json")),
        serde_json::to_vec(&json!({
            "jobId": jid,
            "status": "completed",
            "result": { "path": png_path.to_string_lossy() }
        }))
        .unwrap(),
    )
    .unwrap();

    let resp = server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "tools/call",
            "params": {
                "name": "revit_job",
                "arguments": { "sessionId": sid, "jobId": jid }
            }
        }))
        .unwrap();
    let content = resp["result"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 2, "Expected text + image content blocks");
    assert_eq!(content[0]["type"], "text");
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(!content[1]["data"].as_str().unwrap().is_empty());
}

#[test]
fn test_real_binary_stdio_mcp_and_cli_subcommands() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bin = env!("CARGO_BIN_EXE_revit-bridge");
    let dir = tempdir().unwrap();

    // 1. CLI `dts`
    let dts_out = Command::new(bin).arg("dts").output().expect("run dts");
    assert!(dts_out.status.success());
    let dts_str = String::from_utf8(dts_out.stdout).unwrap();
    assert!(dts_str.contains("declare namespace revit {"));

    // 2. CLI `doctor --json`
    let doc_out = Command::new(bin)
        .args(["doctor", "--json"])
        .env("REVIT_BRIDGE_STATE_ROOT", dir.path().join("state"))
        .env("REVIT_BRIDGE_WORKSPACE_ROOT", dir.path().join("work"))
        .output()
        .expect("run doctor");
    assert!(doc_out.status.success());
    let doc_json: Value = serde_json::from_slice(&doc_out.stdout).unwrap();
    assert_eq!(doc_json["mcpProtocol"], MCP_PROTOCOL_VERSION);
    assert!(doc_json["jsEngine"].as_str().unwrap().contains("rquickjs"));
    assert_eq!(doc_json["clients"].as_array().unwrap().len(), 11);

    // 3. Real stdio MCP JSON-RPC session
    let mut child = Command::new(bin)
        .env("REVIT_BRIDGE_STATE_ROOT", dir.path().join("state"))
        .env("REVIT_BRIDGE_WORKSPACE_ROOT", dir.path().join("work"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn revit-bridge");

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{}",
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "revit_code_mode",
                    "arguments": { "code": "return { answer: 6 * 7 };" }
                }
            })
        )
        .unwrap();
    }

    let output = child.wait_with_output().expect("wait child");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 3, "Expected exactly 3 JSON-RPC responses on stdout, got: {stdout}");
    let r1: Value = serde_json::from_str(lines[0]).unwrap();
    let r2: Value = serde_json::from_str(lines[1]).unwrap();
    let r3: Value = serde_json::from_str(lines[2]).unwrap();
    assert_eq!(r1["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    assert_eq!(r2["result"]["tools"].as_array().unwrap().len(), 2);
    let r3_body: Value = serde_json::from_str(r3["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(r3_body["status"], "completed");
    assert_eq!(r3_body["value"]["answer"], 42);
}

