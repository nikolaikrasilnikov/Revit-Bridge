use crate::catalog::{Catalog, ToolAnnotations};
use crate::code_mode::{run_code_mode, CodeModeRequest, JS_ENGINE_NAME};
use crate::config::Toolset;
use crate::revit_ops::{OperationDispatcher, RevitManager};
use crate::security::{get_read_only_state, redact_json_value, ConfirmTokenStore, Policy};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const MCP_PROTOCOL_VERSION: &str = "2025-11-25";

pub struct McpServer {
    pub catalog: Catalog,
    pub manager: RevitManager,
    pub toolset: Toolset,
    pub policy: Policy,
    pub confirm_tokens: Arc<ConfirmTokenStore>,
    pub client_supports_elicitation: AtomicBool,
}

impl McpServer {
    pub fn new(
        manager: RevitManager,
        toolset: Toolset,
        policy: Policy,
        confirm_tokens: Arc<ConfirmTokenStore>,
    ) -> Self {
        Self {
            catalog: Catalog::new(),
            manager,
            toolset,
            policy,
            confirm_tokens,
            client_supports_elicitation: AtomicBool::new(false),
        }
    }

    pub fn client_supports_elicitation(&self) -> bool {
        self.client_supports_elicitation.load(Ordering::SeqCst)
    }

    pub fn run_stdio(&self) -> io::Result<()> {
        let stdin = io::stdin();
        let stdout = io::stdout();
        let mut out = io::BufWriter::new(stdout.lock());

        for line_res in stdin.lock().lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let msg: Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    let err_resp = json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": { "code": -32700, "message": format!("Parse error: {e}") }
                    });
                    writeln!(out, "{err_resp}")?;
                    out.flush()?;
                    continue;
                }
            };
            if let Some(resp) = self.handle_message(&msg) {
                writeln!(out, "{resp}")?;
                out.flush()?;
            }
        }
        Ok(())
    }

    /// Process a single JSON-RPC 2.0 message; returns `None` for notifications.
    pub fn handle_message(&self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");

        // JSON-RPC notifications have no `id`
        if id.is_none() {
            return None;
        }
        let id = id.unwrap();
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

        let result = match method {
            "initialize" => Ok(self.handle_initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(self.handle_tools_list()),
            "tools/call" => self.handle_tools_call(&params),
            "resources/list" => Ok(self.handle_resources_list()),
            "resources/read" => self.handle_resources_read(&params),
            other => Err((-32601, format!("Method not found: {other}"))),
        };

        Some(match result {
            Ok(val) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": val,
            }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message },
            }),
        })
    }

    fn handle_initialize(&self, params: &Value) -> Value {
        let elicitation_supported = params
            .pointer("/capabilities/elicitation")
            .map(|v| !v.is_null() && v != &Value::Bool(false))
            .unwrap_or(false);
        self.client_supports_elicitation
            .store(elicitation_supported, Ordering::SeqCst);

        json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
            },
            "serverInfo": {
                "name": "revit-bridge",
                "version": env!("CARGO_PKG_VERSION"),
                "jsEngine": JS_ENGINE_NAME,
                "toolset": self.toolset.as_str(),
                "elicitationSupported": elicitation_supported,
            },
            "instructions": "Use revit_tools (default format='dts') to inspect typed revit.* methods, then run revit_code_mode with async JS (use dryRun:true before mutations to preview and receive a single-use confirmToken).",
        })
    }

    fn handle_tools_list(&self) -> Value {
        let mut tools = Vec::new();

        // Always expose Code Mode 2.0 entry tools
        let tools_ann = ToolAnnotations {
            title: "Discover Revit Operations".into(),
            read_only_hint: true,
            destructive_hint: false,
            idempotent_hint: true,
            open_world_hint: false,
        };
        tools.push(json!({
            "name": "revit_tools",
            "description": "Discover Revit Bridge operations available inside Code Mode. Defaults to compact TypeScript (.d.ts) facade (saves ~75% tokens); pass format='json' for JSON Schemas.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional search keywords", "default": "" },
                    "format": { "type": "string", "enum": ["dts", "json"], "description": "Output format (default 'dts')", "default": "dts" },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
                },
                "additionalProperties": false
            },
            "annotations": tools_ann,
        }));

        let code_ann = ToolAnnotations {
            title: "Execute Revit Code Mode 2.0 Script".into(),
            read_only_hint: false,
            destructive_hint: true,
            idempotent_hint: false,
            open_world_hint: false,
        };
        tools.push(json!({
            "name": "revit_code_mode",
            "description": "Primary Revit interface. Execute an async JavaScript function body inside a 32 MiB QuickJS sandbox with typed revit.* methods (e.g. await revit.sessions(), await revit.modelSummary(...)) or revit.call(name, args). Supports dryRun:true (auto-downgrades mutations to preview and returns a single-use SHA-256 confirmToken) and confirmToken commit.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": { "type": "string", "minLength": 1, "maxLength": 64000, "description": "Async JS function body (receives `revit` and `args`)" },
                    "timeoutMs": { "type": "integer", "minimum": 100, "maximum": 30000, "default": 10000 },
                    "dryRun": { "type": "boolean", "default": false, "description": "Intercept mutations (downgrade executeCode to preview, block lifecycle writes) and issue a single-use confirmToken" },
                    "confirmToken": { "type": "string", "description": "Single-use SHA-256 token from a prior dryRun to authorize exact script+args commit" },
                    "args": { "type": "object", "description": "Optional frozen JSON arguments exposed as `args` inside the script" }
                },
                "required": ["code"],
                "additionalProperties": false
            },
            "annotations": code_ann,
        }));

        if self.toolset == Toolset::Full {
            for op in self.catalog.all() {
                tools.push(json!({
                    "name": op.name,
                    "description": op.description,
                    "inputSchema": op.input_json_schema(),
                    "annotations": op.annotations(),
                }));
            }
        }

        json!({ "tools": tools })
    }

    fn handle_tools_call(&self, params: &Value) -> Result<Value, (i32, String)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| (-32602, "Missing tool name".to_string()))?;
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        match name {
            "revit_tools" => {
                let res = self.run_revit_tools(&arguments);
                Ok(tool_ok(res, false))
            }
            "revit_code_mode" => match CodeModeRequest::from_json(&arguments) {
                Ok(req) => {
                    let mut res = run_code_mode(
                        &req,
                        &self.catalog,
                        &self.manager,
                        &self.policy,
                        &self.confirm_tokens,
                    );
                    if res.get("elicitationSchema").is_some() {
                        res["clientSupportsElicitation"] =
                            json!(self.client_supports_elicitation());
                    }
                    if self.policy.redact_paths {
                        redact_json_value(&mut res);
                    }
                    let is_error = res.get("status").and_then(Value::as_str) != Some("completed");
                    Ok(tool_ok(res, is_error))
                }
                Err(e) => Ok(tool_err(e)),
            },
            other => {
                if self.toolset != Toolset::Full {
                    return Ok(tool_err(format!(
                        "Tool '{other}' is only directly callable when REVIT_BRIDGE_TOOLSET=full. Use revit_code_mode instead."
                    )));
                }
                match self.manager.dispatch(other, arguments) {
                    Ok(mut val) => {
                        let inline_image = extract_inline_image(&mut val);
                        if self.policy.redact_paths {
                            redact_json_value(&mut val);
                        }
                        let mut content = vec![json!({
                            "type": "text",
                            "text": val.to_string(),
                        })];
                        if let Some((b64, mime)) = inline_image {
                            content.push(json!({
                                "type": "image",
                                "data": b64,
                                "mimeType": mime,
                            }));
                        }
                        Ok(json!({ "content": content }))
                    }
                    Err(e) => {
                        let msg = if self.policy.redact_paths {
                            crate::security::redact_paths(&e)
                        } else {
                            e
                        };
                        Ok(tool_err(msg))
                    }
                }
            }
        }
    }

    fn run_revit_tools(&self, args: &Value) -> Value {
        let query = args.get("query").and_then(Value::as_str).unwrap_or("");
        let format = args.get("format").and_then(Value::as_str).unwrap_or("dts");
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let matches = self.catalog.search(query);
        let total = matches.len();

        if format == "json" {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 100) as usize;
            let page: Vec<Value> = matches
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|op| {
                    json!({
                        "name": op.name,
                        "jsMethod": op.js_method,
                        "category": op.category,
                        "description": op.description,
                        "mutating": op.mutating,
                        "inputSchema": op.input_json_schema(),
                        "annotations": op.annotations(),
                    })
                })
                .collect();
            let next_offset = if offset + limit < total {
                json!(offset + limit)
            } else {
                Value::Null
            };
            json!({
                "format": "json",
                "total": total,
                "nextOffset": next_offset,
                "operations": page,
            })
        } else {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .clamp(1, 100) as usize;
            let dts = self.catalog.generate_dts(Some(query), offset, Some(limit));
            let next_offset = if offset + limit < total {
                json!(offset + limit)
            } else {
                Value::Null
            };
            json!({
                "format": "dts",
                "total": total,
                "returned": total.saturating_sub(offset).min(limit),
                "nextOffset": next_offset,
                "dts": dts,
            })
        }
    }

    fn handle_resources_list(&self) -> Value {
        json!({
            "resources": [
                {
                    "uri": "revit://catalog.d.ts",
                    "name": "Revit Bridge Code Mode 2.0 TypeScript Facade",
                    "description": "Auto-generated TypeScript declarations for all revit.* Code Mode methods.",
                    "mimeType": "text/typescript"
                },
                {
                    "uri": "revit://policy",
                    "name": "Revit Bridge Security Policy & Lock State",
                    "description": "Effective enterprise registry policy, workstation read-only lock, JS engine limits, and confirm token summary.",
                    "mimeType": "application/json"
                },
                {
                    "uri": "revit://sessions",
                    "name": "Active Revit Bridge Sessions",
                    "description": "Live local Revit Bridge worker sessions and heartbeat health.",
                    "mimeType": "application/json"
                }
            ]
        })
    }

    fn handle_resources_read(&self, params: &Value) -> Result<Value, (i32, String)> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(|| (-32602, "Missing resource uri".to_string()))?;

        match uri {
            "revit://catalog.d.ts" => {
                let dts = self.catalog.generate_dts(None, 0, None);
                Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "text/typescript",
                        "text": dts,
                    }]
                }))
            }
            "revit://policy" => {
                let ro = get_read_only_state(&self.manager.config.state_root, &self.policy);
                let payload = json!({
                    "policy": self.policy,
                    "readOnlyLock": ro,
                    "jsEngine": JS_ENGINE_NAME,
                    "toolset": self.toolset.as_str(),
                    "elicitationSupported": self.client_supports_elicitation(),
                    "confirmTokens": self.confirm_tokens.status(None),
                });
                Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": serde_json::to_string_pretty(&payload).unwrap_or_default(),
                    }]
                }))
            }
            "revit://sessions" => {
                let mut sessions = self.manager.sessions(true).unwrap_or_else(|_| json!([]));
                if self.policy.redact_paths {
                    redact_json_value(&mut sessions);
                }
                Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": serde_json::to_string_pretty(&sessions).unwrap_or_default(),
                    }]
                }))
            }
            other => Err((-32602, format!("Unknown resource URI: {other}"))),
        }
    }
}

fn tool_ok(val: Value, is_error: bool) -> Value {
    let mut obj = json!({
        "content": [{
            "type": "text",
            "text": val.to_string(),
        }]
    });
    if is_error {
        obj["isError"] = json!(true);
    }
    obj
}

fn tool_err(message: String) -> Value {
    json!({
        "isError": true,
        "content": [{
            "type": "text",
            "text": message,
        }]
    })
}

fn extract_inline_image(val: &mut Value) -> Option<(String, String)> {
    let obj = val.as_object_mut()?;
    let b64 = obj.get("imageBase64")?.as_str()?.to_string();
    let mime = obj
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("image/png")
        .to_string();
    obj.insert("imageBase64".into(), json!("[attached as MCP image content]"));
    Some((b64, mime))
}
