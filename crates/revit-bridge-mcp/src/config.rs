use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeConfig {
    pub workspace_root: PathBuf,
    pub state_root: PathBuf,
    #[serde(default = "default_autodesk_roots")]
    pub autodesk_roots: Vec<PathBuf>,
    #[serde(default = "default_supported_versions")]
    pub supported_versions: Vec<String>,
    #[serde(default)]
    pub package_root: Option<PathBuf>,
}

fn default_autodesk_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from(r"C:\Program Files\Autodesk"),
        PathBuf::from(r"D:\Program Files\Autodesk"),
    ]
}

fn default_supported_versions() -> Vec<String> {
    vec![
        "2021".into(),
        "2022".into(),
        "2023".into(),
        "2024".into(),
        "2025".into(),
        "2026".into(),
        "2027".into(),
    ]
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConfigJson {
    workspace_root: Option<String>,
    state_root: Option<String>,
    autodesk_root: Option<String>,
    autodesk_roots: Option<Vec<String>>,
    supported_versions: Option<Vec<String>>,
}

impl BridgeConfig {
    pub fn load() -> Self {
        let mut cfg = Self::from_discovered_file().unwrap_or_else(Self::default_paths);

        if let Ok(ws) = env::var("REVIT_BRIDGE_WORKSPACE_ROOT") {
            if !ws.trim().is_empty() {
                cfg.workspace_root = PathBuf::from(ws);
            }
        }
        if let Ok(st) = env::var("REVIT_BRIDGE_STATE_ROOT") {
            if !st.trim().is_empty() {
                cfg.state_root = PathBuf::from(st);
            }
        }
        cfg
    }

    pub fn for_dirs(workspace_root: PathBuf, state_root: PathBuf) -> Self {
        Self {
            workspace_root,
            state_root,
            autodesk_roots: default_autodesk_roots(),
            supported_versions: default_supported_versions(),
            package_root: None,
        }
    }

    fn default_paths() -> Self {
        let home = env::var("USERPROFILE")
            .or_else(|_| env::var("HOME"))
            .unwrap_or_else(|_| ".".into());
        let local_app_data = env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| format!(r"{home}\AppData\Local"));

        let workspace_root = PathBuf::from(&home).join("Desktop").join("WORK");
        let state_root = PathBuf::from(&local_app_data)
            .join("RevitBridge")
            .join("state");

        Self {
            workspace_root,
            state_root,
            autodesk_roots: default_autodesk_roots(),
            supported_versions: default_supported_versions(),
            package_root: None,
        }
    }

    fn from_discovered_file() -> Option<Self> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(explicit) = env::var("REVIT_BRIDGE_CONFIG") {
            if !explicit.trim().is_empty() {
                candidates.push(PathBuf::from(explicit));
            }
        }
        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("config.json"));
            }
        }
        if let Ok(appdata) = env::var("APPDATA") {
            candidates.push(PathBuf::from(&appdata).join("RevitBridge").join("config.json"));
        }
        // Known existing installation path on workstation
        candidates.push(PathBuf::from(
            r"D:\Projects\AGENT LIBRARY\MCP\revit-workspace-mcp\config.json",
        ));

        for candidate in candidates {
            if let Some(cfg) = Self::read_file(&candidate) {
                return Some(cfg);
            }
        }
        None
    }

    fn read_file(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        let stripped = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let raw: RawConfigJson = serde_json::from_str(stripped).ok()?;
        let defaults = Self::default_paths();

        let autodesk_roots = match (raw.autodesk_roots, raw.autodesk_root) {
            (Some(roots), _) if !roots.is_empty() => roots.into_iter().map(PathBuf::from).collect(),
            (_, Some(single)) if !single.is_empty() => vec![PathBuf::from(single)],
            _ => defaults.autodesk_roots,
        };

        Some(Self {
            workspace_root: raw
                .workspace_root
                .map(PathBuf::from)
                .unwrap_or(defaults.workspace_root),
            state_root: raw
                .state_root
                .map(PathBuf::from)
                .unwrap_or(defaults.state_root),
            autodesk_roots,
            supported_versions: raw
                .supported_versions
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.supported_versions),
            package_root: path.parent().map(Path::to_path_buf),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toolset {
    Code,
    Full,
}

impl Toolset {
    pub fn from_env() -> Result<Self, String> {
        match env::var("REVIT_BRIDGE_TOOLSET").ok().as_deref() {
            None | Some("") | Some("code") => Ok(Self::Code),
            Some("full") => Ok(Self::Full),
            Some(other) => Err(format!(
                "REVIT_BRIDGE_TOOLSET must be 'code' or 'full', got '{other}'"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Full => "full",
        }
    }
}
