use crate::catalog::Catalog;
use crate::revit_ops::OperationDispatcher;
use crate::security::{
    compute_script_hash, ConfirmTokenStore, Policy, CONFIRM_TOKEN_TTL_SECS,
};
use rquickjs::{Context, Function, Runtime};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const JS_ENGINE_NAME: &str = "rquickjs (QuickJS, 32 MiB cap)";
pub const MEMORY_LIMIT_BYTES: usize = 32 * 1024 * 1024;
pub const STACK_LIMIT_BYTES: usize = 1024 * 1024;
pub const MAX_CODE_CHARS: usize = 64_000;
pub const MAX_CALLS: usize = 32;
pub const MAX_WIRE_BYTES: usize = 1024 * 1024;
pub const MAX_RESULT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct CodeModeRequest {
    pub code: String,
    pub timeout_ms: u64,
    pub dry_run: bool,
    pub confirm_token: Option<String>,
    pub args: Value,
}

impl CodeModeRequest {
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let code = value
            .get("code")
            .and_then(Value::as_str)
            .ok_or_else(|| "Expected 1..64000 characters of JavaScript in 'code'".to_string())?
            .to_string();
        if code.trim().is_empty() || code.len() > MAX_CODE_CHARS {
            return Err("Expected 1..64000 characters of JavaScript".into());
        }
        let timeout_ms = value
            .get("timeoutMs")
            .and_then(Value::as_u64)
            .unwrap_or(10_000);
        if !(100..=30_000).contains(&timeout_ms) {
            return Err("timeoutMs must be 100..30000".into());
        }
        let dry_run = value
            .get("dryRun")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let confirm_token = value
            .get("confirmToken")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let args = value.get("args").cloned().unwrap_or_else(|| json!({}));

        Ok(Self {
            code,
            timeout_ms,
            dry_run,
            confirm_token,
            args,
        })
    }
}

struct RunState {
    calls: Vec<Value>,
    planned_mutations: Vec<Value>,
    preview_results: Vec<Value>,
    warnings: Vec<String>,
}

fn is_call_mutating(op_name: &str, args: &Value, catalog: &Catalog) -> bool {
    match op_name {
        "revit_execute_code" => {
            let mode = args
                .get("transactionMode")
                .and_then(Value::as_str)
                .unwrap_or("transaction");
            mode == "transaction"
        }
        "revit_model_chunks" => {
            let mode = args
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("transaction");
            mode == "transaction"
        }
        "revit_run_tool" => {
            let mode = args.get("transactionMode").and_then(Value::as_str);
            !matches!(mode, Some("query" | "preview"))
        }
        "revit_set_read_only" => args.get("enabled").is_some(),
        _ => catalog.get(op_name).map(|o| o.mutating).unwrap_or(true),
    }
}

/// Execute a JavaScript async function body inside a hardened QuickJS sandbox.
pub fn run_code_mode(
    req: &CodeModeRequest,
    catalog: &Catalog,
    dispatcher: &dyn OperationDispatcher,
    policy: &Policy,
    confirm_tokens: &ConfirmTokenStore,
) -> Value {
    let run_id = Uuid::new_v4().to_string();
    let script_hash = compute_script_hash(&req.code, &req.args);

    // Verify and consume confirmToken up front when committing (non-dryRun)
    let mut confirmed_execution = false;
    if !req.dry_run {
        if let Some(tok) = &req.confirm_token {
            match confirm_tokens.verify_and_consume(tok, &script_hash) {
                Ok(_) => confirmed_execution = true,
                Err(err) => {
                    return json!({
                        "runId": run_id,
                        "status": "failed",
                        "error": err,
                        "calls": [],
                    });
                }
            }
        }
    }

    let deadline = Instant::now() + Duration::from_millis(req.timeout_ms);
    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_interrupt = Arc::clone(&timed_out);

    let rt = match Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            return json!({
                "runId": run_id,
                "status": "failed",
                "error": format!("Failed to initialize JS runtime: {e}"),
                "calls": [],
            });
        }
    };

    rt.set_memory_limit(MEMORY_LIMIT_BYTES);
    rt.set_max_stack_size(STACK_LIMIT_BYTES);
    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            timed_out_interrupt.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    })));

    let ctx = match Context::full(&rt) {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "runId": run_id,
                "status": "failed",
                "error": format!("Failed to initialize JS context: {e}"),
                "calls": [],
            });
        }
    };

    let state = Arc::new(Mutex::new(RunState {
        calls: Vec::new(),
        planned_mutations: Vec::new(),
        preview_results: Vec::new(),
        warnings: Vec::new(),
    }));

    // Build facade method map from the single-source Catalog
    let method_pairs: Vec<(&str, &str)> = catalog
        .all()
        .iter()
        .map(|op| (op.js_method, op.name))
        .collect();
    let method_map_json = serde_json::to_string(&method_pairs).unwrap_or_else(|_| "[]".into());
    let args_json = serde_json::to_string(&req.args).unwrap_or_else(|_| "{}".into());

    let dry_run = req.dry_run;
    let require_confirm = policy.require_confirm_for_writes;
    let state_for_cb = Arc::clone(&state);
    let timed_out_cb = Arc::clone(&timed_out);

    // SAFETY / LIFETIME: `rquickjs::Function::new` requires `'static` closure;
    // since `ctx.with(...)` and `rt` complete synchronously within this function call
    // and never escape, we wrap the trait object pointer safely inside a scoped closure
    // via a raw pointer guarded by this stack frame.
    let dispatcher_ptr = dispatcher as *const dyn OperationDispatcher;
    let catalog_ptr = catalog as *const Catalog;
    // Transmute lifetime to 'static strictly for the synchronous scope of `ctx.with` below;
    // `rt` and `ctx` are dropped before `run_code_mode` returns.
    let dispatcher_static: &'static dyn OperationDispatcher = unsafe { std::mem::transmute(dispatcher_ptr) };
    let catalog_static: &'static Catalog = unsafe { std::mem::transmute(catalog_ptr) };

    let eval_outcome: Result<(), String> = ctx.with(|ctx| {
        let dispatch_fn = Function::new(ctx.clone(), move |op_name: String, args_str: String| -> String {
            if Instant::now() >= deadline {
                timed_out_cb.store(true, Ordering::SeqCst);
                return json!({ "ok": false, "error": "Code Mode deadline exceeded" }).to_string();
            }

            let mut st = state_for_cb.lock().unwrap_or_else(|e| e.into_inner());
            if st.calls.len() >= MAX_CALLS {
                return json!({
                    "ok": false,
                    "error": format!("Code Mode call limit exceeded ({MAX_CALLS})")
                })
                .to_string();
            }

            let call_index = st.calls.len();
            if catalog_static.get(&op_name).is_none() {
                let err = format!("Unknown operation: {op_name}. Use revit_tools.");
                st.calls.push(json!({
                    "index": call_index,
                    "tool": op_name,
                    "status": "failed",
                    "error": err,
                }));
                return json!({ "ok": false, "error": err }).to_string();
            }

            let parsed_args: Value = match serde_json::from_str(&args_str) {
                Ok(v) if v.is_object() => v,
                Ok(Value::Null) => json!({}),
                Ok(_) => {
                    return json!({ "ok": false, "error": "Operation arguments must be a JSON object" }).to_string();
                }
                Err(e) => {
                    return json!({ "ok": false, "error": format!("Invalid JSON args: {e}") }).to_string();
                }
            };

            let mutating = is_call_mutating(&op_name, &parsed_args, catalog_static);

            // Enforce policy RequireConfirmForWrites if not dryRun and not confirmed
            if !dry_run && require_confirm && !confirmed_execution && mutating {
                let err = "Policy RequireConfirmForWrites is enabled: run revit_code_mode with dryRun: true first to obtain a confirmToken, then re-run with confirmToken.".to_string();
                st.calls.push(json!({
                    "index": call_index,
                    "tool": op_name,
                    "status": "blocked",
                    "error": err,
                }));
                return json!({ "ok": false, "error": err }).to_string();
            }

            // Script-Level Dry-Run interception for mutating operations
            if dry_run && mutating {
                if op_name == "revit_execute_code" {
                    let mut preview_args = parsed_args.clone();
                    if let Some(m) = preview_args.as_object_mut() {
                        m.insert("transactionMode".into(), json!("preview"));
                    }
                    let code_snippet: String = parsed_args
                        .get("code")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .chars()
                        .take(160)
                        .collect();
                    st.planned_mutations.push(json!({
                        "index": call_index,
                        "operation": "revit_execute_code",
                        "action": "downgraded_to_preview",
                        "originalTransactionMode": parsed_args.get("transactionMode").and_then(Value::as_str).unwrap_or("transaction"),
                        "effectiveTransactionMode": "preview",
                        "sessionId": parsed_args.get("sessionId").cloned().unwrap_or(Value::Null),
                        "documentId": parsed_args.get("documentId").cloned().unwrap_or(Value::Null),
                        "codeSnippet": code_snippet,
                    }));
                    // Drop lock while dispatching preview
                    drop(st);
                    let preview_res = dispatcher_static.dispatch("revit_execute_code", preview_args);
                    let mut st = state_for_cb.lock().unwrap_or_else(|e| e.into_inner());
                    match preview_res {
                        Ok(val) => {
                            st.preview_results.push(json!({
                                "index": call_index,
                                "operation": "revit_execute_code",
                                "result": val,
                            }));
                            st.calls.push(json!({
                                "index": call_index,
                                "tool": op_name,
                                "status": "dry_run_preview",
                                "downgradedTo": "preview",
                            }));
                            return json!({
                                "ok": true,
                                "value": {
                                    "dryRun": true,
                                    "downgradedTo": "preview",
                                    "previewResult": val,
                                }
                            })
                            .to_string();
                        }
                        Err(err) => {
                            let warn = format!(
                                "revit_execute_code preview could not run live ({err}); recorded as planned mutation"
                            );
                            st.warnings.push(warn.clone());
                            st.calls.push(json!({
                                "index": call_index,
                                "tool": op_name,
                                "status": "dry_run_simulated",
                                "warning": warn,
                            }));
                            return json!({
                                "ok": true,
                                "value": {
                                    "dryRun": true,
                                    "downgradedTo": "preview",
                                    "simulated": true,
                                    "warning": warn,
                                }
                            })
                            .to_string();
                        }
                    }
                } else {
                    // Lifecycle or other mutating operation: block execution and record intent
                    let warn = format!(
                        "Dry-run intercepted mutating operation '{op_name}' (not executed)"
                    );
                    st.planned_mutations.push(json!({
                        "index": call_index,
                        "operation": op_name,
                        "action": "blocked_simulated",
                        "args": parsed_args,
                    }));
                    st.warnings.push(warn.clone());
                    st.calls.push(json!({
                        "index": call_index,
                        "tool": op_name,
                        "status": "dry_run_blocked",
                    }));
                    return json!({
                        "ok": true,
                        "value": {
                            "dryRun": true,
                            "blocked": true,
                            "simulated": true,
                            "plannedOperation": op_name,
                            "args": parsed_args,
                        }
                    })
                    .to_string();
                }
            }

            // Normal dispatch: release lock while running operation
            drop(st);
            let result = dispatcher_static.dispatch(&op_name, parsed_args);
            let mut st = state_for_cb.lock().unwrap_or_else(|e| e.into_inner());
            match result {
                Ok(val) => {
                    let wire = json!({ "ok": true, "value": val }).to_string();
                    if wire.len() > MAX_WIRE_BYTES {
                        let err = "Operation response exceeds 1 MiB; use pagination".to_string();
                        st.calls.push(json!({
                            "index": call_index,
                            "tool": op_name,
                            "status": "failed",
                            "error": err,
                        }));
                        return json!({ "ok": false, "error": err }).to_string();
                    }
                    let mut entry = json!({
                        "index": call_index,
                        "tool": op_name,
                        "status": "returned",
                    });
                    if let (Some(eobj), Some(vobj)) = (entry.as_object_mut(), val.as_object()) {
                        for k in ["sessionId", "jobId", "batchId"] {
                            if let Some(v) = vobj.get(k) {
                                eobj.insert(k.into(), v.clone());
                            }
                        }
                    }
                    st.calls.push(entry);
                    wire
                }
                Err(err) => {
                    let short: String = err.chars().take(2000).collect();
                    st.calls.push(json!({
                        "index": call_index,
                        "tool": op_name,
                        "status": "failed",
                        "error": short,
                    }));
                    json!({ "ok": false, "error": short }).to_string()
                }
            }
        })
        .map_err(|e| format!("Failed to bind host dispatcher: {e}"))?;

        let globals = ctx.globals();
        globals
            .set("__revit_dispatch", dispatch_fn)
            .map_err(|e| format!("Failed to set dispatcher: {e}"))?;
        globals
            .set("__revit_methods_json", method_map_json)
            .map_err(|e| format!("Failed to set method map: {e}"))?;
        globals
            .set("__revit_args_json", args_json)
            .map_err(|e| format!("Failed to set args json: {e}"))?;

        // Build frozen `revit` facade and remove internal bootstrap globals before executing user code.
        let harness = format!(
            r#"
(function() {{
  const __dispatch = globalThis.__revit_dispatch;
  const __methods = JSON.parse(globalThis.__revit_methods_json);
  const __args = Object.freeze(JSON.parse(globalThis.__revit_args_json));
  delete globalThis.__revit_dispatch;
  delete globalThis.__revit_methods_json;
  delete globalThis.__revit_args_json;

  const __revit = {{
    call(name, args) {{
      return new Promise((resolve, reject) => {{
        try {{
          const raw = __dispatch(String(name), JSON.stringify(args === undefined ? {{}} : args));
          const parsed = JSON.parse(raw);
          if (!parsed.ok) reject(new Error(parsed.error || 'Operation failed'));
          else resolve(parsed.value);
        }} catch (err) {{
          reject(err);
        }}
      }});
    }}
  }};

  for (const [jsName, opName] of __methods) {{
    __revit[jsName] = (args) => __revit.call(opName, args);
  }}
  Object.freeze(__revit);

  const __userFn = async function(revit, args) {{
{user_code}
  }};

  globalThis.__revit_outcome = null;
  __userFn(__revit, __args).then(
    (val) => {{
      try {{
        globalThis.__revit_outcome = JSON.stringify({{ ok: true, value: val === undefined ? null : val }});
      }} catch (serErr) {{
        globalThis.__revit_outcome = JSON.stringify({{ ok: false, error: 'Return value is not JSON-serializable: ' + String(serErr) }});
      }}
    }},
    (err) => {{
      const msg = (err && typeof err === 'object' && 'message' in err) ? String(err.message) : String(err);
      globalThis.__revit_outcome = JSON.stringify({{ ok: false, error: msg }});
    }}
  );
}})();
"#,
            user_code = req.code
        );

        let eval_res: rquickjs::Result<()> = ctx.eval(harness);
        if let Err(e) = eval_res {
            let detail = format_js_error(&ctx, e);
            return Err(detail);
        }
        Ok(())
    });

    let eval_outcome: Result<String, String> = match eval_outcome {
        Err(e) => Err(e),
        Ok(()) => {
            // Drain microtask queue (async/await promises) OUTSIDE ctx.with() so Runtime RefCell is not double-borrowed
            let mut job_err: Option<String> = None;
            while rt.is_job_pending() {
                if Instant::now() >= deadline {
                    timed_out.store(true, Ordering::SeqCst);
                    job_err = Some("Code Mode deadline exceeded".into());
                    break;
                }
                match rt.execute_pending_job() {
                    Ok(true) => continue,
                    Ok(false) => break,
                    Err(e) => {
                        let detail = ctx
                            .with(|c| format_caught_exception(&c))
                            .unwrap_or_else(|| format!("Unhandled promise job error: {e:?}"));
                        job_err = Some(detail);
                        break;
                    }
                }
            }

            if let Some(err) = job_err {
                Err(err)
            } else {
                ctx.with(|ctx| {
                    let globals = ctx.globals();
                    let outcome: Option<String> = globals
                        .get("__revit_outcome")
                        .map_err(|e| format!("Failed to read script outcome: {e}"))?;
                    outcome.ok_or_else(|| {
                        "Script did not resolve its Promise before exiting".to_string()
                    })
                })
            }
        }
    };

    // Drop QuickJS context & runtime explicitly before inspecting results
    drop(ctx);
    drop(rt);

    let st = state.lock().unwrap_or_else(|e| e.into_inner());
    let was_timed_out = timed_out.load(Ordering::SeqCst);

    if was_timed_out {
        return json!({
            "runId": run_id,
            "status": "timed_out",
            "error": "Code Mode deadline exceeded",
            "calls": st.calls,
            "note": "Timeout stopped the JS sandbox, not any already-queued native Revit job. Reconcile recorded jobIds before retrying.",
        });
    }

    match eval_outcome {
        Err(err) => {
            let status = if err.to_lowercase().contains("interrupted") {
                "timed_out"
            } else {
                "failed"
            };
            json!({
                "runId": run_id,
                "status": status,
                "error": err,
                "calls": st.calls,
            })
        }
        Ok(raw_json) => {
            if raw_json.len() > MAX_RESULT_BYTES {
                return json!({
                    "runId": run_id,
                    "status": "failed",
                    "error": format!("Code Mode return value exceeds {} KiB limit", MAX_RESULT_BYTES / 1024),
                    "calls": st.calls,
                });
            }
            let parsed: Value = serde_json::from_str(&raw_json).unwrap_or_else(|_| {
                json!({ "ok": false, "error": "Malformed script outcome JSON" })
            });
            let ok = parsed.get("ok").and_then(Value::as_bool).unwrap_or(false);
            if !ok {
                let err_msg = parsed
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Script failed");
                let mut fail_resp = json!({
                    "runId": run_id,
                    "status": "failed",
                    "error": err_msg,
                    "calls": st.calls,
                });
                if err_msg.contains("RequireConfirmForWrites") {
                    fail_resp["requiresConfirmation"] = json!(true);
                    fail_resp["elicitationSchema"] = build_elicitation_schema(None, 0);
                }
                return fail_resp;
            }

            let mut response = json!({
                "runId": run_id,
                "status": "completed",
                "value": parsed.get("value").cloned().unwrap_or(Value::Null),
                "calls": st.calls,
            });

            if confirmed_execution {
                response["confirmedExecution"] = json!(true);
            }

            if req.dry_run {
                let summary = format!(
                    "dryRun: {} planned mutation(s), {} total call(s)",
                    st.planned_mutations.len(),
                    st.calls.len()
                );
                let tok = confirm_tokens.issue(script_hash, summary, CONFIRM_TOKEN_TTL_SECS);
                response["dryRun"] = json!(true);
                response["dryRunReport"] = json!({
                    "mutationCount": st.planned_mutations.len(),
                    "plannedMutations": st.planned_mutations,
                    "previewResults": st.preview_results,
                    "warnings": st.warnings,
                });
                response["confirmToken"] = json!(tok.token);
                response["confirmTokenSha256"] = json!(tok.sha256);
                response["confirmTokenExpiresUtc"] = json!(tok.expires_utc);
                response["confirmTokenTtlSeconds"] = json!(tok.ttl_seconds);
                response["elicitationSchema"] =
                    build_elicitation_schema(Some(&tok.token), st.planned_mutations.len());
            }

            response
        }
    }
}

/// Build an MCP 2025-11-25 Elicitation form schema so Elicitation-capable hosts can render
/// a native confirmation dialog while standard clients continue using `confirmToken`.
pub fn build_elicitation_schema(confirm_token: Option<&str>, mutation_count: usize) -> Value {
    let message = match confirm_token {
        Some(_) => format!(
            "Approve committing {mutation_count} planned Revit mutation(s) with the single-use confirmToken."
        ),
        None => "Mutations require confirmation: run with dryRun: true to preview and obtain a single-use confirmToken.".to_string(),
    };
    let mut token_prop = json!({
        "type": "string",
        "title": "Confirmation Token",
        "description": "Single-use SHA-256 confirmToken bound to the exact dry-run script and args."
    });
    if let Some(tok) = confirm_token {
        token_prop["default"] = json!(tok);
    }
    json!({
        "mode": "form",
        "message": message,
        "requestedSchema": {
            "type": "object",
            "properties": {
                "confirm": {
                    "type": "boolean",
                    "title": "Confirm Revit Mutation",
                    "description": "Set true to authorize committing the exact previewed script.",
                    "default": false
                },
                "confirmToken": token_prop
            },
            "required": ["confirm", "confirmToken"]
        }
    })
}

fn format_caught_exception(ctx: &rquickjs::Ctx<'_>) -> Option<String> {
    let exc = ctx.catch();
    if exc.is_undefined() || exc.is_null() {
        return None;
    }
    if let Some(obj) = exc.as_object() {
        let msg: Option<String> = obj.get("message").ok();
        let name: Option<String> = obj.get("name").ok();
        if let Some(m) = msg {
            return Some(match name {
                Some(n) if !n.is_empty() => format!("{n}: {m}"),
                _ => m,
            });
        }
    }
    exc.as_string().and_then(|s| s.to_string().ok())
}

fn format_js_error(ctx: &rquickjs::Ctx<'_>, err: rquickjs::Error) -> String {
    if matches!(err, rquickjs::Error::Exception) {
        if let Some(msg) = format_caught_exception(ctx) {
            return msg;
        }
    }
    err.to_string()
}
