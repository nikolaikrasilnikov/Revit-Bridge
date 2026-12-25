use crate::security::{atomic_write_bytes, atomic_write_json};
use chrono::Utc;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const SERVER_NAME: &str = "revit-bridge";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientFormat {
    JsonStandard,
    JsonVsCode,
    JsonOpenCode,
    JsonZed,
    TomlCodex,
}

#[derive(Debug, Clone)]
pub struct ClientSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub format: ClientFormat,
    pub config_path: PathBuf,
    pub detect_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientStatus {
    pub id: String,
    pub name: String,
    pub format: String,
    pub detected: bool,
    pub connected: bool,
    pub config_path: String,
}

pub fn default_clients() -> Vec<ClientSpec> {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let appdata = env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join("AppData").join("Roaming"));
    default_clients_for(&home, &appdata)
}

/// Returns all 11 supported AI clients rooted at the provided `home` and `appdata` dirs.
pub fn default_clients_for(home: &Path, appdata: &Path) -> Vec<ClientSpec> {
    vec![
        ClientSpec {
            id: "claude-desktop",
            name: "Claude Desktop",
            format: ClientFormat::JsonStandard,
            config_path: appdata.join("Claude").join("claude_desktop_config.json"),
            detect_path: appdata.join("Claude"),
        },
        ClientSpec {
            id: "claude-code",
            name: "Claude Code",
            format: ClientFormat::JsonStandard,
            config_path: home.join(".claude.json"),
            detect_path: home.join(".claude"),
        },
        ClientSpec {
            id: "codex",
            name: "Codex CLI",
            format: ClientFormat::TomlCodex,
            config_path: home.join(".codex").join("config.toml"),
            detect_path: home.join(".codex"),
        },
        ClientSpec {
            id: "cursor",
            name: "Cursor",
            format: ClientFormat::JsonStandard,
            config_path: home.join(".cursor").join("mcp.json"),
            detect_path: home.join(".cursor"),
        },
        ClientSpec {
            id: "vscode",
            name: "VS Code",
            format: ClientFormat::JsonVsCode,
            config_path: appdata.join("Code").join("User").join("mcp.json"),
            detect_path: appdata.join("Code"),
        },
        ClientSpec {
            id: "windsurf",
            name: "Windsurf",
            format: ClientFormat::JsonStandard,
            config_path: home.join(".codeium").join("windsurf").join("mcp_config.json"),
            detect_path: home.join(".codeium").join("windsurf"),
        },
        ClientSpec {
            id: "cline",
            name: "Cline",
            format: ClientFormat::JsonStandard,
            config_path: appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")
                .join("settings")
                .join("cline_mcp_settings.json"),
            detect_path: appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        },
        ClientSpec {
            id: "roo-code",
            name: "Roo Code",
            format: ClientFormat::JsonStandard,
            config_path: appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline")
                .join("settings")
                .join("mcp_settings.json"),
            detect_path: appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline"),
        },
        ClientSpec {
            id: "antigravity",
            name: "Antigravity",
            format: ClientFormat::JsonStandard,
            config_path: home.join(".gemini").join("antigravity").join("mcp_config.json"),
            detect_path: home.join(".gemini").join("antigravity"),
        },
        ClientSpec {
            id: "opencode",
            name: "OpenCode",
            format: ClientFormat::JsonOpenCode,
            config_path: home.join(".config").join("opencode").join("opencode.json"),
            detect_path: home.join(".config").join("opencode"),
        },
        ClientSpec {
            id: "zed",
            name: "Zed",
            format: ClientFormat::JsonZed,
            config_path: appdata.join("Zed").join("settings.json"),
            detect_path: appdata.join("Zed"),
        },
    ]
}

fn format_label(fmt: ClientFormat) -> &'static str {
    match fmt {
        ClientFormat::TomlCodex => "toml",
        _ => "json",
    }
}

fn json_container_key(fmt: ClientFormat) -> &'static str {
    match fmt {
        ClientFormat::JsonStandard => "mcpServers",
        ClientFormat::JsonVsCode => "servers",
        ClientFormat::JsonOpenCode => "mcp",
        ClientFormat::JsonZed => "context_servers",
        ClientFormat::TomlCodex => "",
    }
}

fn norm_path_str(p: &Path) -> String {
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = abs.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn matches_exe_or_name(key: &str, entry: &Value, exe_norm_lower: &str) -> bool {
    if key == SERVER_NAME {
        return true;
    }
    let dump = entry.to_string().replace("\\\\", "/").replace('\\', "/").to_lowercase();
    let target = exe_norm_lower.replace('\\', "/");
    !target.is_empty() && dump.contains(&target)
}

fn is_connected(spec: &ClientSpec, exe_path: &Path) -> bool {
    let text = match fs::read_to_string(&spec.config_path) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let clean = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let exe_norm = norm_path_str(exe_path).to_lowercase();

    match spec.format {
        ClientFormat::TomlCodex => {
            if let Ok(doc) = clean.parse::<toml_edit::DocumentMut>() {
                if let Some(tbl) = doc.get("mcp_servers").and_then(|v| v.as_table()) {
                    if tbl.contains_key(SERVER_NAME) {
                        return true;
                    }
                }
            }
            let norm_text = clean.replace('\\', "/").to_lowercase();
            let norm_exe = exe_norm.replace('\\', "/");
            norm_text.contains(&norm_exe)
        }
        fmt => {
            let root: Value = match serde_json::from_str(clean) {
                Ok(v) => v,
                Err(_) => return false,
            };
            let key = json_container_key(fmt);
            let Some(servers) = root.get(key).and_then(Value::as_object) else {
                return false;
            };
            servers
                .iter()
                .any(|(k, v)| matches_exe_or_name(k, v, &exe_norm))
        }
    }
}

pub fn list_clients(exe_path: &Path, clients: &[ClientSpec]) -> Vec<ClientStatus> {
    clients
        .iter()
        .map(|c| ClientStatus {
            id: c.id.into(),
            name: c.name.into(),
            format: format_label(c.format).into(),
            detected: c.detect_path.exists() || c.config_path.exists(),
            connected: is_connected(c, exe_path),
            config_path: c.config_path.to_string_lossy().to_string(),
        })
        .collect()
}

fn backup_existing(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let stamp = Utc::now().timestamp_millis();
    let bak = PathBuf::from(format!("{}.bak-{stamp}", path.display()));
    fs::copy(path, &bak).map_err(|e| format!("Failed to create backup {}: {e}", bak.display()))?;
    Ok(Some(bak.to_string_lossy().to_string()))
}

pub fn connect_client(
    client_id: &str,
    exe_path: &Path,
    toolset: &str,
    clients: &[ClientSpec],
) -> Result<Value, String> {
    if !matches!(toolset, "code" | "full") {
        return Err("toolset must be 'code' or 'full'".into());
    }
    let spec = clients
        .iter()
        .find(|c| c.id == client_id)
        .ok_or_else(|| {
            let ids: Vec<&str> = clients.iter().map(|c| c.id).collect();
            format!(
                "Unknown client '{client_id}'. Expected one of: {}",
                ids.join(", ")
            )
        })?;

    if let Some(parent) = spec.config_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir {}: {e}", parent.display()))?;
    }
    let backup = backup_existing(&spec.config_path)?;
    let exe_str = norm_path_str(exe_path);

    match spec.format {
        ClientFormat::TomlCodex => {
            let existing = fs::read_to_string(&spec.config_path).unwrap_or_default();
            let mut doc: toml_edit::DocumentMut = existing
                .parse()
                .map_err(|e| format!("Failed to parse TOML {}: {e}", spec.config_path.display()))?;

            if !doc.contains_key("mcp_servers") {
                let mut t = toml_edit::Table::new();
                t.set_implicit(true);
                doc["mcp_servers"] = toml_edit::Item::Table(t);
            }
            let servers = doc["mcp_servers"]
                .as_table_mut()
                .ok_or_else(|| "Existing [mcp_servers] is not a TOML table".to_string())?;

            let mut entry = toml_edit::Table::new();
            entry["command"] = toml_edit::value(exe_str.replace('\\', "/"));
            entry["args"] = toml_edit::value(toml_edit::Array::new());
            if toolset == "full" {
                let mut env_tbl = toml_edit::InlineTable::new();
                env_tbl.insert("REVIT_BRIDGE_TOOLSET", "full".into());
                entry["env"] = toml_edit::value(env_tbl);
            }
            servers.insert(SERVER_NAME, toml_edit::Item::Table(entry));

            atomic_write_bytes(&spec.config_path, doc.to_string().as_bytes())?;
        }
        fmt => {
            let mut root: Value = if spec.config_path.exists() {
                let text = fs::read_to_string(&spec.config_path)
                    .map_err(|e| format!("Failed to read {}: {e}", spec.config_path.display()))?;
                let clean = text.strip_prefix('\u{feff}').unwrap_or(&text);
                if clean.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(clean)
                        .map_err(|e| format!("Invalid JSON in {}: {e}", spec.config_path.display()))?
                }
            } else {
                json!({})
            };

            let container_key = json_container_key(fmt);
            let root_obj = root
                .as_object_mut()
                .ok_or_else(|| "Config root must be a JSON object".to_string())?;
            if !root_obj
                .get(container_key)
                .map(Value::is_object)
                .unwrap_or(false)
            {
                root_obj.insert(container_key.into(), Value::Object(Map::new()));
            }

            let entry = build_json_entry(fmt, &exe_str, toolset);
            root_obj
                .get_mut(container_key)
                .and_then(Value::as_object_mut)
                .unwrap()
                .insert(SERVER_NAME.into(), entry);

            atomic_write_json(&spec.config_path, &root)?;
        }
    }

    Ok(json!({
        "connected": true,
        "client": spec.id,
        "name": spec.name,
        "serverName": SERVER_NAME,
        "toolset": toolset,
        "executable": exe_str,
        "configPath": spec.config_path.to_string_lossy(),
        "backup": backup,
    }))
}

fn build_json_entry(fmt: ClientFormat, exe_str: &str, toolset: &str) -> Value {
    let mut env_map = Map::new();
    if toolset == "full" {
        env_map.insert("REVIT_BRIDGE_TOOLSET".into(), json!("full"));
    }

    match fmt {
        ClientFormat::JsonStandard => {
            let mut obj = Map::new();
            obj.insert("command".into(), json!(exe_str));
            obj.insert("args".into(), json!([]));
            if !env_map.is_empty() {
                obj.insert("env".into(), Value::Object(env_map));
            }
            Value::Object(obj)
        }
        ClientFormat::JsonVsCode => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!("stdio"));
            obj.insert("command".into(), json!(exe_str));
            obj.insert("args".into(), json!([]));
            if !env_map.is_empty() {
                obj.insert("env".into(), Value::Object(env_map));
            }
            Value::Object(obj)
        }
        ClientFormat::JsonOpenCode => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!("local"));
            obj.insert("command".into(), json!([exe_str]));
            obj.insert("enabled".into(), json!(true));
            if !env_map.is_empty() {
                obj.insert("environment".into(), Value::Object(env_map));
            }
            Value::Object(obj)
        }
        ClientFormat::JsonZed => {
            let mut cmd = Map::new();
            cmd.insert("path".into(), json!(exe_str));
            cmd.insert("args".into(), json!([]));
            if !env_map.is_empty() {
                cmd.insert("env".into(), Value::Object(env_map));
            }
            json!({ "command": Value::Object(cmd) })
        }
        ClientFormat::TomlCodex => unreachable!(),
    }
}

pub fn disconnect_client(
    client_id: &str,
    exe_path: &Path,
    clients: &[ClientSpec],
) -> Result<Value, String> {
    let spec = clients
        .iter()
        .find(|c| c.id == client_id)
        .ok_or_else(|| format!("Unknown client '{client_id}'"))?;

    if !spec.config_path.exists() {
        return Ok(json!({
            "disconnected": true,
            "changed": false,
            "client": spec.id,
            "configPath": spec.config_path.to_string_lossy(),
        }));
    }

    let backup = backup_existing(&spec.config_path)?;
    let exe_norm = norm_path_str(exe_path).to_lowercase();

    match spec.format {
        ClientFormat::TomlCodex => {
            let orig = fs::read_to_string(&spec.config_path)
                .map_err(|e| format!("Failed to read {}: {e}", spec.config_path.display()))?;
            let mut doc: toml_edit::DocumentMut = orig
                .parse()
                .map_err(|e| format!("Failed to parse TOML {}: {e}", spec.config_path.display()))?;
            let mut changed = false;
            if let Some(tbl) = doc.get_mut("mcp_servers").and_then(|v| v.as_table_mut()) {
                for key in [SERVER_NAME, "revit-workspace"] {
                    if tbl.remove(key).is_some() {
                        changed = true;
                    }
                }
            }
            if changed {
                atomic_write_bytes(&spec.config_path, doc.to_string().as_bytes())?;
            }
            Ok(json!({
                "disconnected": true,
                "changed": changed,
                "client": spec.id,
                "configPath": spec.config_path.to_string_lossy(),
                "backup": backup,
            }))
        }
        fmt => {
            let text = fs::read_to_string(&spec.config_path)
                .map_err(|e| format!("Failed to read {}: {e}", spec.config_path.display()))?;
            let clean = text.strip_prefix('\u{feff}').unwrap_or(&text);
            let mut root: Value = serde_json::from_str(clean)
                .map_err(|e| format!("Invalid JSON in {}: {e}", spec.config_path.display()))?;
            let key = json_container_key(fmt);
            let mut changed = false;
            if let Some(servers) = root.get_mut(key).and_then(Value::as_object_mut) {
                let to_remove: Vec<String> = servers
                    .iter()
                    .filter(|(k, v)| {
                        k.as_str() == SERVER_NAME
                            || k.as_str() == "revit-workspace"
                            || matches_exe_or_name(k, v, &exe_norm)
                    })
                    .map(|(k, _)| k.clone())
                    .collect();
                for k in to_remove {
                    servers.remove(&k);
                    changed = true;
                }
            }
            if changed {
                atomic_write_json(&spec.config_path, &root)?;
            }
            Ok(json!({
                "disconnected": true,
                "changed": changed,
                "client": spec.id,
                "configPath": spec.config_path.to_string_lossy(),
                "backup": backup,
            }))
        }
    }
}
