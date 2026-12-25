use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const CONFIRM_TOKEN_TTL_SECS: u64 = 300;

/// Enterprise policy resolved from Windows Registry (HKLM\Software\Policies\RevitBridge
/// and HKCU\Software\Policies\RevitBridge). HKLM takes precedence over HKCU.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub read_only: bool,
    pub allow_execute_code: bool,
    pub require_confirm_for_writes: bool,
    pub redact_paths: bool,
    pub source: String,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            read_only: false,
            allow_execute_code: true,
            require_confirm_for_writes: false,
            redact_paths: true,
            source: "default".into(),
        }
    }
}

impl Policy {
    pub fn load() -> Self {
        #[cfg(windows)]
        {
            Self::load_from_windows_registry()
        }
        #[cfg(not(windows))]
        {
            Self::default()
        }
    }

    #[cfg(windows)]
    fn load_from_windows_registry() -> Self {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
        use winreg::RegKey;

        const SUBKEY: &str = r"Software\Policies\RevitBridge";

        let mut policy = Self::default();
        let mut sources: Vec<&str> = Vec::new();

        // Read HKCU first, then override with HKLM (machine policy wins).
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(SUBKEY, KEY_READ) {
            sources.push("HKCU");
            if let Ok(v) = key.get_value::<u32, _>("ReadOnly") {
                policy.read_only = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("AllowExecuteCode") {
                policy.allow_execute_code = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("RequireConfirmForWrites") {
                policy.require_confirm_for_writes = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("RedactPaths") {
                policy.redact_paths = v != 0;
            }
        }

        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(key) = hklm.open_subkey_with_flags(SUBKEY, KEY_READ) {
            sources.push("HKLM");
            if let Ok(v) = key.get_value::<u32, _>("ReadOnly") {
                policy.read_only = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("AllowExecuteCode") {
                policy.allow_execute_code = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("RequireConfirmForWrites") {
                policy.require_confirm_for_writes = v != 0;
            }
            if let Ok(v) = key.get_value::<u32, _>("RedactPaths") {
                policy.redact_paths = v != 0;
            }
        }

        if !sources.is_empty() {
            policy.source = format!("registry:{}", sources.join("+"));
        }

        policy
    }
}

/// Workstation read-only lock shared with the Revit Bridge Ribbon UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadOnlyState {
    pub read_only: bool,
    pub reason: Option<String>,
    pub updated_utc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy_enforced: Option<bool>,
}

pub fn read_only_lock_paths(state_root: &Path) -> (PathBuf, PathBuf) {
    (
        state_root.join("read-only.lock.json"),
        state_root.join("read-only.json"),
    )
}

pub fn get_read_only_state(state_root: &Path, policy: &Policy) -> ReadOnlyState {
    if policy.read_only {
        return ReadOnlyState {
            read_only: true,
            reason: Some(format!("Enforced by enterprise policy ({})", policy.source)),
            updated_utc: None,
            policy_enforced: Some(true),
        };
    }

    let (primary, compat) = read_only_lock_paths(state_root);
    for path in [&primary, &compat] {
        if let Ok(text) = fs::read_to_string(path) {
            let clean = text.strip_prefix('\u{feff}').unwrap_or(&text);
            if let Ok(val) = serde_json::from_str::<Value>(clean) {
                if val.get("readOnly").and_then(Value::as_bool).unwrap_or(false) {
                    return ReadOnlyState {
                        read_only: true,
                        reason: val.get("reason").and_then(Value::as_str).map(String::from),
                        updated_utc: val
                            .get("updatedUtc")
                            .and_then(Value::as_str)
                            .map(String::from),
                        policy_enforced: Some(false),
                    };
                }
            }
        }
    }

    ReadOnlyState {
        read_only: false,
        reason: None,
        updated_utc: None,
        policy_enforced: Some(false),
    }
}

pub fn set_read_only_state(
    state_root: &Path,
    policy: &Policy,
    enabled: bool,
    reason: Option<&str>,
) -> Result<ReadOnlyState, String> {
    if !enabled && policy.read_only {
        return Err(format!(
            "Cannot disable read-only mode: enforced by enterprise policy ({})",
            policy.source
        ));
    }

    fs::create_dir_all(state_root)
        .map_err(|e| format!("Failed to create state directory: {e}"))?;
    let (primary, compat) = read_only_lock_paths(state_root);
    let now = Utc::now().to_rfc3339();
    let clean_reason: String = reason
        .unwrap_or("MCP client")
        .chars()
        .take(200)
        .collect();

    if !enabled {
        let _ = fs::remove_file(&primary);
        let _ = fs::remove_file(&compat);
        return Ok(ReadOnlyState {
            read_only: false,
            reason: Some(clean_reason),
            updated_utc: Some(now),
            policy_enforced: Some(false),
        });
    }

    let payload = json!({
        "readOnly": true,
        "reason": clean_reason,
        "updatedUtc": now,
    });
    atomic_write_json(&primary, &payload)?;
    // Mirror to read-only.json for Ribbon compatibility
    let _ = atomic_write_json(&compat, &payload);

    Ok(ReadOnlyState {
        read_only: true,
        reason: Some(clean_reason),
        updated_utc: Some(now),
        policy_enforced: Some(false),
    })
}

pub fn atomic_write_json(path: &Path, value: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| format!("Failed to serialize JSON: {e}"))?;
    atomic_write_bytes(path, &bytes)
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create parent directory: {e}"))?;
    }
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    fs::write(&tmp, bytes).map_err(|e| format!("Failed to write temp file: {e}"))?;

    let mut last_err = None;
    for attempt in 0..6 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                // On Windows, rename over an existing file can fail if file exists or is briefly locked.
                if path.exists() {
                    let _ = fs::remove_file(path);
                    if fs::rename(&tmp, path).is_ok() {
                        return Ok(());
                    }
                }
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(15 * (1 << attempt)));
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(format!(
        "Failed to atomically replace {}: {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

/// Canonicalize JSON recursively with sorted keys so SHA-256 hashing is deterministic.
pub fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

/// Compute SHA-256 hex digest bound to the exact script + normalized args.
pub fn compute_script_hash(code: &str, args: &Value) -> String {
    let canonical_args = canonicalize_json(args);
    let serialized_args = serde_json::to_string(&canonical_args).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(b"revit-bridge-confirm-v1\n");
    hasher.update(code.as_bytes());
    hasher.update(b"\n--ARGS--\n");
    hasher.update(serialized_args.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[derive(Debug, Clone)]
pub struct ConfirmEntry {
    pub token: String,
    pub sha256: String,
    pub summary: String,
    pub expires_at: Instant,
    pub expires_utc: String,
    pub used: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmTokenInfo {
    pub token: String,
    pub sha256: String,
    pub expires_utc: String,
    pub ttl_seconds: u64,
}

pub struct ConfirmTokenStore {
    entries: Mutex<HashMap<String, ConfirmEntry>>,
}

impl Default for ConfirmTokenStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfirmTokenStore {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn issue(&self, sha256: String, summary: String, ttl_secs: u64) -> ConfirmTokenInfo {
        let now = Instant::now();
        let expires_at = now + Duration::from_secs(ttl_secs);
        let expires_utc = (Utc::now() + chrono::Duration::seconds(ttl_secs as i64)).to_rfc3339();
        let token = format!(
            "rbc_{}{}",
            Uuid::new_v4().simple(),
            &Uuid::new_v4().simple().to_string()[..8]
        );

        let entry = ConfirmEntry {
            token: token.clone(),
            sha256: sha256.clone(),
            summary,
            expires_at,
            expires_utc: expires_utc.clone(),
            used: false,
        };

        let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        // Prune stale expired entries
        map.retain(|_, v| v.expires_at > now);
        map.insert(token.clone(), entry);

        ConfirmTokenInfo {
            token,
            sha256,
            expires_utc,
            ttl_seconds: ttl_secs,
        }
    }

    pub fn verify_and_consume(
        &self,
        token: &str,
        expected_sha256: &str,
    ) -> Result<ConfirmEntry, String> {
        let now = Instant::now();
        let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map
            .get_mut(token)
            .ok_or_else(|| "Invalid or unknown confirmToken".to_string())?;

        if entry.used {
            return Err("confirmToken has already been consumed (single-use)".into());
        }
        if now > entry.expires_at {
            return Err("confirmToken has expired (5-minute TTL)".into());
        }
        if entry.sha256 != expected_sha256 {
            return Err(
                "confirmToken mismatch: script or arguments were modified after dry-run".into(),
            );
        }

        entry.used = true;
        Ok(entry.clone())
    }

    pub fn status(&self, token: Option<&str>) -> Value {
        let now = Instant::now();
        let map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let active_count = map
            .values()
            .filter(|e| !e.used && e.expires_at > now)
            .count();

        if let Some(tok) = token {
            match map.get(tok) {
                None => json!({
                    "found": false,
                    "valid": false,
                    "state": "not_found",
                    "activeTokens": active_count,
                }),
                Some(entry) => {
                    let expired = now > entry.expires_at;
                    let state = if entry.used {
                        "used"
                    } else if expired {
                        "expired"
                    } else {
                        "valid"
                    };
                    let remaining = if expired {
                        0
                    } else {
                        entry.expires_at.saturating_duration_since(now).as_secs()
                    };
                    json!({
                        "found": true,
                        "valid": !entry.used && !expired,
                        "state": state,
                        "sha256": entry.sha256,
                        "summary": entry.summary,
                        "expiresUtc": entry.expires_utc,
                        "remainingSeconds": remaining,
                        "activeTokens": active_count,
                    })
                }
            }
        } else {
            json!({
                "activeTokens": active_count,
                "ttlSeconds": CONFIRM_TOKEN_TTL_SECS,
            })
        }
    }
}

/// Redact Windows user profile paths (`C:\Users\<name>`, `%USERPROFILE%`) and UNC hostnames.
pub fn redact_paths(input: &str) -> String {
    let mut out = input.to_string();

    // 1. Replace current USERPROFILE explicitly (both backslash and forward-slash)
    if let Ok(profile) = env::var("USERPROFILE") {
        if !profile.is_empty() {
            out = replace_case_insensitive(&out, &profile, "<USERPROFILE>");
            let fwd = profile.replace('\\', "/");
            out = replace_case_insensitive(&out, &fwd, "<USERPROFILE>");
        }
    }

    // 2. Replace any generic `<Drive>:\Users\<username>` or `<Drive>:/Users/<username>`
    out = redact_generic_windows_users(&out);

    // 3. Replace UNC machine hostname `\\<COMPUTERNAME>\` if present
    if let Ok(host) = env::var("COMPUTERNAME") {
        let host = host.trim();
        if host.len() >= 2 {
            let unc = format!(r"\\{host}\");
            out = replace_case_insensitive(&out, &unc, r"\\<HOST>\");
        }
    }

    out
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    if hay_lower.len() != haystack.len() {
        // Fallback for non-ASCII strings: match char-by-char lowercased slices safely
        return replace_case_insensitive_unicode(haystack, needle, replacement);
    }
    let mut result = String::with_capacity(haystack.len());
    let mut pos = 0;
    while let Some(idx) = hay_lower[pos..].find(&needle_lower) {
        let abs = pos + idx;
        result.push_str(&haystack[pos..abs]);
        result.push_str(replacement);
        pos = abs + needle.len();
    }
    result.push_str(&haystack[pos..]);
    result
}

fn replace_case_insensitive_unicode(haystack: &str, needle: &str, replacement: &str) -> String {
    let needle_chars: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
    if needle_chars.is_empty() {
        return haystack.to_string();
    }
    let src_chars: Vec<char> = haystack.chars().collect();
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0;
    while i < src_chars.len() {
        if i + needle_chars.len() <= src_chars.len() {
            let matched = src_chars[i..i + needle_chars.len()]
                .iter()
                .zip(&needle_chars)
                .all(|(a, b)| a.to_lowercase().next() == Some(*b));
            if matched {
                out.push_str(replacement);
                i += needle_chars.len();
                continue;
            }
        }
        out.push(src_chars[i]);
        i += 1;
    }
    out
}

fn redact_generic_windows_users(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        // Match `[A-Za-z]:\Users\<user>` or `[A-Za-z]:/Users/<user>`
        if i + 9 < bytes.len()
            && bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
        {
            let sep = bytes[i + 2];
            let next_slice = &input[i + 3..];
            if next_slice.len() >= 6
                && next_slice[..5].eq_ignore_ascii_case("users")
                && (next_slice.as_bytes()[5] == sep
                    || next_slice.as_bytes()[5] == b'\\'
                    || next_slice.as_bytes()[5] == b'/')
            {
                let user_start = i + 3 + 6;
                let mut user_end = user_start;
                while user_end < bytes.len() {
                    let b = bytes[user_end];
                    if b == b'\\'
                        || b == b'/'
                        || b == b'"'
                        || b == b'\''
                        || b == b' '
                        || b == b'\n'
                        || b == b'\r'
                        || b == b'\t'
                        || b == b','
                        || b == b')'
                        || b == b']'
                        || b == b'}'
                    {
                        break;
                    }
                    user_end += 1;
                }
                if user_end > user_start {
                    out.push_str("<USERPROFILE>");
                    i = user_end;
                    continue;
                }
            }
        }
        // Advance safely by UTF-8 char
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Recursively redact user profile paths in diagnostic strings inside a JSON Value.
/// Skips keys that hold exact operational paths Revit needs (optional flag) or redacts all strings.
pub fn redact_json_value(value: &mut Value) {
    match value {
        Value::String(s) => {
            *s = redact_paths(s);
        }
        Value::Array(arr) => {
            for item in arr {
                redact_json_value(item);
            }
        }
        Value::Object(map) => {
            for (_, v) in map.iter_mut() {
                redact_json_value(v);
            }
        }
        _ => {}
    }
}
