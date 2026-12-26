use serde_json::{json, Value};
use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;

pub const DEFAULT_UPDATE_URL: &str =
    "https://api.github.com/repos/nikolaikrasilnikov/revit-bridge/releases/latest";

/// Strictly opt-in manual update check. Never called automatically by MCP stdio/HTTP server.
pub fn check_for_updates() -> Value {
    let current = env!("CARGO_PKG_VERSION");
    let url = env::var("REVIT_BRIDGE_UPDATE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_UPDATE_URL.to_string());

    let raw = match fetch_release_json(&url) {
        Ok(text) => text,
        Err(err) => {
            return json!({
                "status": "offline",
                "currentVersion": current,
                "latestVersion": Value::Null,
                "releaseUrl": Value::Null,
                "sourceUrl": url,
                "error": err,
            });
        }
    };

    let parsed: Value = match serde_json::from_str(raw.trim()) {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "status": "offline",
                "currentVersion": current,
                "latestVersion": Value::Null,
                "releaseUrl": Value::Null,
                "sourceUrl": url,
                "error": format!("Invalid release metadata JSON: {err}"),
            });
        }
    };

    let tag = parsed
        .get("tag_name")
        .or_else(|| parsed.get("version"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let latest = tag.strip_prefix('v').unwrap_or(tag).trim();
    if latest.is_empty() {
        return json!({
            "status": "offline",
            "currentVersion": current,
            "latestVersion": Value::Null,
            "releaseUrl": parsed.get("html_url").cloned().unwrap_or(Value::Null),
            "sourceUrl": url,
            "error": "Release metadata missing tag_name",
        });
    }

    let status = match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) if lat > cur => "update_available",
        (Some(_), Some(_)) => "up_to_date",
        _ => {
            if latest != current {
                "update_available"
            } else {
                "up_to_date"
            }
        }
    };

    json!({
        "status": status,
        "currentVersion": current,
        "latestVersion": latest,
        "releaseUrl": parsed.get("html_url").cloned().unwrap_or(Value::Null),
        "publishedAt": parsed.get("published_at").cloned().unwrap_or(Value::Null),
        "sourceUrl": url,
    })
}

pub fn parse_semver(ver: &str) -> Option<(u64, u64, u64)> {
    let core = ver
        .trim()
        .strip_prefix('v')
        .unwrap_or(ver.trim())
        .split('-')
        .next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn fetch_release_json(url: &str) -> Result<String, String> {
    if let Some(rest) = url.strip_prefix("http://") {
        return fetch_plain_http(rest);
    }
    if url.starts_with("https://") {
        return fetch_https_native(url);
    }
    Err(format!("Unsupported update URL scheme: {url}"))
}

fn fetch_plain_http(host_and_path: &str) -> Result<String, String> {
    let (host_port, path) = match host_and_path.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (host_and_path, "/".to_string()),
    };
    let addr = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:80")
    };
    let mut stream =
        TcpStream::connect(&addr).map_err(|e| format!("Failed to connect to {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nUser-Agent: revit-bridge/{}\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
        env!("CARGO_PKG_VERSION")
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP write failed: {e}"))?;
    let mut resp = Vec::new();
    stream
        .read_to_end(&mut resp)
        .map_err(|e| format!("HTTP read failed: {e}"))?;
    let text = String::from_utf8_lossy(&resp).to_string();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .ok_or_else(|| "Malformed HTTP response".to_string())?;
    let status_line = head.lines().next().unwrap_or("");
    if !status_line.contains(" 200 ") {
        return Err(format!("Unexpected HTTP status: {status_line}"));
    }
    Ok(body.to_string())
}

#[cfg(windows)]
fn fetch_https_native(url: &str) -> Result<String, String> {
    let escaped = url.replace('\'', "''");
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; \
         $r = Invoke-RestMethod -Uri '{escaped}' -TimeoutSec 5 -Headers @{{'User-Agent'='revit-bridge/{}';'Accept'='application/vnd.github+json'}}; \
         $r | ConvertTo-Json -Depth 6 -Compress",
        env!("CARGO_PKG_VERSION")
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("Failed to execute native HTTPS check: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "HTTPS check failed".into()
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(not(windows))]
fn fetch_https_native(url: &str) -> Result<String, String> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "5",
            "-H",
            &format!("User-Agent: revit-bridge/{}", env!("CARGO_PKG_VERSION")),
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .output()
        .map_err(|e| format!("Failed to execute curl HTTPS check: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
