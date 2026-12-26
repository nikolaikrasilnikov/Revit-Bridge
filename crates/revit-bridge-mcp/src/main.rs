use revit_bridge_mcp::catalog::Catalog;
use revit_bridge_mcp::clients::{connect_client, default_clients, disconnect_client, list_clients};
use revit_bridge_mcp::code_mode::JS_ENGINE_NAME;
use revit_bridge_mcp::config::{BridgeConfig, Toolset};
use revit_bridge_mcp::http_transport::{generate_bearer_token, run_http_server};
use revit_bridge_mcp::mcp::{McpServer, MCP_PROTOCOL_VERSION};
use revit_bridge_mcp::revit_ops::RevitManager;
use revit_bridge_mcp::security::{get_read_only_state, redact_json_value, ConfirmTokenStore, Policy};
use revit_bridge_mcp::update::check_for_updates;
use serde_json::json;
use std::env;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(err) = run_cli(&args) {
        eprintln!("revit-bridge error: {err}");
        process::exit(1);
    }
}

fn run_cli(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("serve");
    match cmd {
        "serve" => run_serve(if args.is_empty() { &[] } else { &args[1..] }),
        "dts" => {
            let catalog = Catalog::new();
            print!("{}", catalog.generate_dts(None, 0, None));
            Ok(())
        }
        "doctor" => {
            let json_mode = args.iter().any(|a| a == "--json");
            let check_update = args.iter().any(|a| a == "--check-update");
            run_doctor(json_mode, check_update)
        }
        "check-update" => {
            let json_mode = args.iter().any(|a| a == "--json");
            run_check_update(json_mode)
        }
        "clients" => run_clients_cli(&args[1..]),
        "--version" | "-V" | "version" => {
            println!(
                "revit-bridge {} (MCP {}, {})",
                env!("CARGO_PKG_VERSION"),
                MCP_PROTOCOL_VERSION,
                JS_ENGINE_NAME
            );
            Ok(())
        }
        "--help" | "-h" | "help" => {
            print_help();
            Ok(())
        }
        other => Err(format!("Unknown subcommand '{other}'. Run `revit-bridge --help`.")),
    }
}

fn run_serve(args: &[String]) -> Result<(), String> {
    let mut http_bind: Option<String> = None;
    let mut http_token: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--http" => {
                let addr = args
                    .get(i + 1)
                    .filter(|s| !s.starts_with('-'))
                    .ok_or_else(|| "Usage: revit-bridge serve --http <bind_addr> [--token <secret>]".to_string())?;
                http_bind = Some(addr.clone());
                i += 2;
            }
            "--token" => {
                let tok = args
                    .get(i + 1)
                    .filter(|s| !s.starts_with('-'))
                    .ok_or_else(|| "Expected value after --token".to_string())?;
                http_token = Some(tok.clone());
                i += 2;
            }
            other => {
                return Err(format!(
                    "Unknown serve option '{other}'. Expected --http <addr> [--token <secret>]."
                ));
            }
        }
    }

    let config = BridgeConfig::load();
    let policy = Policy::load();
    let toolset = Toolset::from_env()?;
    let tokens = Arc::new(ConfirmTokenStore::new());
    let manager = RevitManager::new(config, policy.clone(), Arc::clone(&tokens));
    let server = McpServer::new(manager, toolset, policy, tokens);

    if let Some(bind_addr) = http_bind {
        let token = match http_token {
            Some(t) if !t.trim().is_empty() => t,
            _ => match env::var("REVIT_BRIDGE_HTTP_TOKEN") {
                Ok(t) if !t.trim().is_empty() => t,
                _ => {
                    let generated = generate_bearer_token();
                    eprintln!("Generated one-time Bearer token (save it now): {generated}");
                    generated
                }
            },
        };
        return run_http_server(&bind_addr, Arc::new(server), token);
    }

    server
        .run_stdio()
        .map_err(|e| format!("MCP stdio error: {e}"))
}

fn run_check_update(json_mode: bool) -> Result<(), String> {
    let report = check_for_updates();
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        return Ok(());
    }
    let status = report
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("offline");
    let current = report
        .get("currentVersion")
        .and_then(|v| v.as_str())
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    let latest = report
        .get("latestVersion")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    match status {
        "up_to_date" => println!("revit-bridge v{current} is up to date (latest: v{latest})."),
        "update_available" => {
            println!("Update available: revit-bridge v{current} -> v{latest}");
            if let Some(url) = report.get("releaseUrl").and_then(|v| v.as_str()) {
                println!("  Release: {url}");
            }
        }
        _ => {
            println!("Update check offline (current: v{current}).");
            if let Some(err) = report.get("error").and_then(|v| v.as_str()) {
                println!("  Detail: {err}");
            }
        }
    }
    Ok(())
}

fn current_exe_path() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("revit-bridge.exe"))
}

fn run_doctor(json_mode: bool, check_update: bool) -> Result<(), String> {
    let exe = current_exe_path();
    let config = BridgeConfig::load();
    let policy = Policy::load();
    let toolset = Toolset::from_env().unwrap_or(Toolset::Code);
    let tokens = Arc::new(ConfirmTokenStore::new());
    let manager = RevitManager::new(config.clone(), policy.clone(), tokens);
    let read_only = get_read_only_state(&config.state_root, &policy);
    let installs = manager.installations();
    let sessions = manager.sessions(true).unwrap_or_else(|_| json!([]));
    let clients_spec = default_clients();
    let clients = list_clients(&exe, &clients_spec);
    let catalog_count = Catalog::new().all().len();

    let update_info = if check_update {
        Some(check_for_updates())
    } else {
        None
    };

    let mut report = json!({
        "binary": exe.to_string_lossy(),
        "version": env!("CARGO_PKG_VERSION"),
        "mcpProtocol": MCP_PROTOCOL_VERSION,
        "jsEngine": JS_ENGINE_NAME,
        "toolset": toolset.as_str(),
        "catalogOperations": catalog_count,
        "offlineRvt": cfg!(feature = "offline-rvt"),
        "workspaceRoot": config.workspace_root.to_string_lossy(),
        "stateRoot": config.state_root.to_string_lossy(),
        "policy": policy,
        "readOnlyLock": read_only,
        "revitInstallations": installs,
        "sessions": sessions,
        "clients": clients,
    });
    if let Some(upd) = &update_info {
        report["update"] = upd.clone();
    }

    if json_mode {
        if policy.redact_paths {
            redact_json_value(&mut report);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        return Ok(());
    }

    println!("Revit Bridge MCP Server v{}", env!("CARGO_PKG_VERSION"));
    println!("  Binary:       {}", exe.display());
    println!("  MCP Protocol: {MCP_PROTOCOL_VERSION}");
    println!("  JS Engine:    {JS_ENGINE_NAME}");
    println!("  Toolset:      {} ({catalog_count} catalog ops)", toolset.as_str());
    println!(
        "  Policy:       source={} readOnly={} allowExecuteCode={} requireConfirm={} redactPaths={}",
        policy.source,
        policy.read_only,
        policy.allow_execute_code,
        policy.require_confirm_for_writes,
        policy.redact_paths
    );
    println!(
        "  Read-Only:    {} ({})",
        read_only.read_only,
        read_only.reason.as_deref().unwrap_or("unlocked")
    );
    println!("\nRevit Installations:");
    if let Some(arr) = installs.as_array() {
        if arr.is_empty() {
            println!("  (none detected)");
        } else {
            for item in arr {
                println!(
                    "  - Revit {} -> {}",
                    item.get("year").and_then(|v| v.as_str()).unwrap_or("?"),
                    item.get("executable").and_then(|v| v.as_str()).unwrap_or("?")
                );
            }
        }
    }
    println!("\nActive Sessions:");
    if let Some(arr) = sessions.as_array() {
        let ready: Vec<&serde_json::Value> = arr
            .iter()
            .filter(|s| {
                s.get("alive").and_then(|v| v.as_bool()).unwrap_or(false)
                    && s.get("heartbeatFresh")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
            })
            .collect();
        let stale_count = arr.len().saturating_sub(ready.len());
        println!("  Ready: {} (historical/stale: {stale_count})", ready.len());
        if ready.is_empty() {
            println!("  (no active Revit Bridge sessions right now)");
        } else {
            for s in ready {
                let sid = s.get("sessionId").and_then(|v| v.as_str()).unwrap_or("?");
                let ver = s.get("version").and_then(|v| v.as_str()).unwrap_or("?");
                let pid = s.get("pid").and_then(|v| v.as_u64()).unwrap_or(0);
                println!("  - {sid}  Revit {ver} (PID {pid})  [READY]");
            }
        }
    }
    println!("\nAI Clients ({}):", clients.len());
    for c in &clients {
        let state = if c.connected {
            "CONNECTED"
        } else if c.detected {
            "detected"
        } else {
            "not found"
        };
        println!("  - {:<15} {:<16} [{}] {}", c.id, c.name, state, c.config_path);
    }
    if let Some(upd) = update_info {
        println!(
            "\nUpdate Check: {} (current={}, latest={})",
            upd.get("status").and_then(|v| v.as_str()).unwrap_or("offline"),
            upd.get("currentVersion").and_then(|v| v.as_str()).unwrap_or(env!("CARGO_PKG_VERSION")),
            upd.get("latestVersion").and_then(|v| v.as_str()).unwrap_or("-")
        );
    }
    Ok(())
}

fn run_clients_cli(args: &[String]) -> Result<(), String> {
    let exe = current_exe_path();
    let clients = default_clients();
    let json_mode = args.iter().any(|a| a == "--json");
    let sub = args.first().map(String::as_str).unwrap_or("list");

    match sub {
        "list" => {
            let statuses = list_clients(&exe, &clients);
            if json_mode {
                let out = json!({
                    "executable": exe.to_string_lossy(),
                    "clients": statuses,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
            } else {
                println!("Revit Bridge executable: {}", exe.display());
                for c in &statuses {
                    let state = if c.connected {
                        "CONNECTED"
                    } else if c.detected {
                        "detected"
                    } else {
                        "not found"
                    };
                    println!(
                        "  - {:<15} {:<16} [{}] {}",
                        c.id, c.name, state, c.config_path
                    );
                }
            }
            Ok(())
        }
        "connect" => {
            let id = args
                .get(1)
                .filter(|s| !s.starts_with('-'))
                .ok_or_else(|| "Usage: revit-bridge clients connect <id> [--toolset code|full]".to_string())?;
            let toolset = args
                .windows(2)
                .find(|w| w[0] == "--toolset")
                .map(|w| w[1].as_str())
                .unwrap_or("code");
            let res = connect_client(id, &exe, toolset, &clients)?;
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            Ok(())
        }
        "disconnect" => {
            let id = args
                .get(1)
                .filter(|s| !s.starts_with('-'))
                .ok_or_else(|| "Usage: revit-bridge clients disconnect <id>".to_string())?;
            let res = disconnect_client(id, &exe, &clients)?;
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            Ok(())
        }
        other => Err(format!(
            "Unknown clients subcommand '{other}'. Expected: list, connect, disconnect"
        )),
    }
}

fn print_help() {
    println!(
        "revit-bridge {} — Zero-dependency Rust MCP server for Autodesk Revit Bridge\n\n\
USAGE:\n  \
  revit-bridge [serve]                                      Run MCP 2025-11-25 stdio server (zero ports)\n  \
  revit-bridge serve --http <addr> [--token <secret>]       Run opt-in Streamable HTTP MCP server with Bearer auth\n  \
  revit-bridge doctor [--json] [--check-update]             Inspect binary, policy, Revit & AI clients\n  \
  revit-bridge check-update [--json]                        Manual read-only check for newer GitHub release\n  \
  revit-bridge dts                                          Print auto-generated revit.d.ts contract\n  \
  revit-bridge clients list [--json]                        List all 11 supported AI clients\n  \
  revit-bridge clients connect <id> [--toolset code|full]   Connect an AI client (atomic + .bak backup)\n  \
  revit-bridge clients disconnect <id>                      Disconnect an AI client (atomic + .bak backup)\n  \
  revit-bridge --version                                    Show version & active JS engine",
        env!("CARGO_PKG_VERSION")
    );
}
