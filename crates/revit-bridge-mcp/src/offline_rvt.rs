#[cfg(feature = "offline-rvt")]
use crate::security::{atomic_write_bytes, redact_json_value, redact_paths};
#[cfg(feature = "offline-rvt")]
use serde_json::json;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
#[cfg(feature = "offline-rvt")]
use std::time::Instant;

pub const OFFLINE_RVT_EXTENSIONS: &[&str] = &["rvt", "rfa", "rte", "rft"];

pub fn strip_win_verbatim(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

pub fn sha256_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open file for hashing: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total: u64 = 0;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed to read file for hashing: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((total, format!("{:x}", hasher.finalize())))
}

/// Confine an existing input Revit file (.rvt/.rfa/.rte/.rft) strictly to `workspace_root`,
/// rejecting path traversal and symlinks/junctions.
pub fn resolve_workspace_input_rvt(workspace_root: &Path, input: &str) -> Result<PathBuf, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("path is required".into());
    }
    let root = fs::canonicalize(workspace_root)
        .map_err(|e| format!("workspaceRoot inaccessible: {e}"))?;
    let candidate = if Path::new(trimmed).is_absolute() {
        PathBuf::from(trimmed)
    } else {
        root.join(trimmed)
    };
    let real = fs::canonicalize(&candidate)
        .map_err(|_| "Expected an existing .rvt/.rfa/.rte/.rft file inside workspaceRoot".to_string())?;
    if !real.starts_with(&root) {
        return Err("Path escapes workspaceRoot".into());
    }
    if !real.is_file() {
        return Err("Expected a file, not a directory".into());
    }
    let ext = real
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !OFFLINE_RVT_EXTENSIONS.iter().any(|e| *e == ext) {
        return Err("Expected a .rvt, .rfa, .rte, or .rft file inside workspaceRoot".into());
    }

    // Reject symlinks/junctions anywhere along the relative path inside workspaceRoot
    let rel = real
        .strip_prefix(&root)
        .map_err(|_| "Path escapes workspaceRoot".to_string())?;
    let mut cur = root.clone();
    for comp in rel.components() {
        if let Component::Normal(seg) = comp {
            cur.push(seg);
            if let Ok(m) = fs::symlink_metadata(&cur) {
                if m.file_type().is_symlink() {
                    return Err("Links and junctions are not allowed inside workspaceRoot".into());
                }
            }
        }
    }
    Ok(real)
}

/// Confine an output file path strictly to `workspace_root`, validating extension,
/// rejecting path traversal & symlinks, creating missing safe parent subdirectories,
/// and enforcing `overwrite`.
pub fn resolve_workspace_output_file(
    workspace_root: &Path,
    input: &str,
    allowed_exts: &[&str],
    overwrite: bool,
) -> Result<PathBuf, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Output path is required".into());
    }
    let raw_path = Path::new(trimmed);
    let ext = raw_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !allowed_exts.iter().any(|e| e.eq_ignore_ascii_case(&ext)) {
        return Err(format!(
            "Output file extension must be one of: {}",
            allowed_exts
                .iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    // Reject explicit parent-dir traversal segments up front
    for comp in raw_path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err("Path traversal ('..') is not allowed in output path".into());
        }
    }

    let root = fs::canonicalize(workspace_root)
        .map_err(|e| format!("workspaceRoot inaccessible: {e}"))?;
    let candidate = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else {
        root.join(raw_path)
    };
    let parent = candidate
        .parent()
        .ok_or_else(|| "Invalid output path".to_string())?;
    let fname = candidate
        .file_name()
        .ok_or_else(|| "Invalid output filename".to_string())?;

    // Find deepest existing ancestor of parent and ensure it sits inside workspaceRoot
    let mut probe = parent.to_path_buf();
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    while !probe.exists() {
        let seg = probe
            .file_name()
            .ok_or_else(|| "Output path escapes workspaceRoot".to_string())?
            .to_os_string();
        missing_tail.push(seg);
        probe = probe
            .parent()
            .ok_or_else(|| "Output path escapes workspaceRoot".to_string())?
            .to_path_buf();
    }

    let real_ancestor = fs::canonicalize(&probe)
        .map_err(|e| format!("Failed to resolve output ancestor directory: {e}"))?;
    if !real_ancestor.starts_with(&root) {
        return Err("Output path must be inside workspaceRoot".into());
    }

    // Check no symlinks on existing portion under root
    let existing_rel = real_ancestor
        .strip_prefix(&root)
        .map_err(|_| "Output path escapes workspaceRoot".to_string())?;
    let mut check = root.clone();
    for comp in existing_rel.components() {
        if let Component::Normal(seg) = comp {
            check.push(seg);
            if let Ok(m) = fs::symlink_metadata(&check) {
                if m.file_type().is_symlink() {
                    return Err("Links and junctions are not allowed in output path".into());
                }
            }
        }
    }

    // Build remaining parent directories safely inside workspaceRoot
    let mut final_parent = real_ancestor;
    for seg in missing_tail.into_iter().rev() {
        final_parent.push(seg);
    }
    if !final_parent.exists() {
        fs::create_dir_all(&final_parent)
            .map_err(|e| format!("Failed to create output directory: {e}"))?;
    }
    let real_parent = fs::canonicalize(&final_parent)
        .map_err(|e| format!("Failed to verify output directory: {e}"))?;
    if !real_parent.starts_with(&root) {
        return Err("Output directory escapes workspaceRoot".into());
    }

    let final_path = real_parent.join(fname);
    if let Ok(m) = fs::symlink_metadata(&final_path) {
        if m.file_type().is_symlink() {
            return Err("Output target cannot be a symlink".into());
        }
        if m.is_dir() {
            return Err("Output path points to an existing directory".into());
        }
        if !overwrite {
            return Err("Output file already exists; set overwrite: true to replace".into());
        }
    }

    Ok(final_path)
}

#[cfg(feature = "offline-rvt")]
fn format_reported_path(path: &Path, redact: bool) -> String {
    let clean = strip_win_verbatim(path);
    if redact {
        redact_paths(&clean)
    } else {
        clean
    }
}

#[cfg(feature = "offline-rvt")]
pub fn offline_inspect(workspace_root: &Path, args: &Value, redact: bool) -> Result<Value, String> {
    let start = Instant::now();
    let raw_path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required string parameter 'path'".to_string())?;
    let resolved = resolve_workspace_input_rvt(workspace_root, raw_path)?;
    let (file_bytes, sha256) = sha256_file(&resolved)?;

    let mut meta = rvt::metadata::read_metadata(&resolved)
        .map_err(|e| format!("Failed to parse Revit file metadata: {e}"))?;
    if redact {
        meta.redact();
    }

    let mut rf = rvt::RevitFile::open(&resolved)
        .map_err(|e| format!("Failed to open Revit file container: {e}"))?;

    let has_signature = rf.has_revit_signature();
    let phases = rf.project_phases();
    let project_info = rf.document_atom().ok().flatten();
    let transmission = rvt::transmission_data::probe_transmission_data(&mut rf).ok();

    let (summary_opt, summary_strict_ok, summary_diagnostics) = match rf.summarize_strict() {
        Ok(s) => (Some(s), true, Value::Null),
        Err(strict_err) => match rf.summarize_lossy() {
            Ok(decoded) => (
                Some(decoded.value),
                false,
                serde_json::to_value(&decoded.diagnostics).unwrap_or(Value::Null),
            ),
            Err(_) => (None, false, json!({ "strictError": strict_err.to_string() })),
        },
    };

    let reported_path = format_reported_path(&resolved, redact);
    let mut out = json!({
        "mode": "offline",
        "path": reported_path,
        "bytes": file_bytes,
        "sha256": sha256,
        "revitVersion": meta.revit_version.to_string(),
        "savedVersion": meta.revit_version,
        "build": meta.build,
        "title": meta.title,
        "lastSaved": meta.last_saved,
        "worksharing": meta.worksharing,
        "workshared": meta.workshared,
        "username": meta.username,
        "centralModelPath": meta.central_model_path,
        "lastSavePath": meta.last_save_path,
        "documentGuid": meta.document_guid,
        "documentIncrements": meta.document_increments,
        "locale": meta.locale,
        "singleUserCloudModel": meta.single_user_cloud_model,
        "hasRevitSignature": has_signature,
        "phases": phases,
        "metadata": serde_json::to_value(&meta).unwrap_or(Value::Null),
        "projectInformation": project_info.and_then(|p| serde_json::to_value(p).ok()),
        "transmissionData": transmission.and_then(|t| serde_json::to_value(t).ok()),
        "summaryStrict": summary_strict_ok,
        "summaryDiagnostics": summary_diagnostics,
        "streamCount": summary_opt.as_ref().map(|s| s.streams.len()),
        "partitionStream": summary_opt.as_ref().and_then(|s| s.partition_stream.clone()),
        "classCount": summary_opt.as_ref().map(|s| s.class_name_count),
        "classSample": summary_opt.as_ref().map(|s| s.class_name_sample.clone()),
        "elapsedMs": start.elapsed().as_millis() as u64,
    });

    if redact {
        redact_json_value(&mut out);
    }
    Ok(out)
}

#[cfg(feature = "offline-rvt")]
pub fn offline_elements(workspace_root: &Path, args: &Value, redact: bool) -> Result<Value, String> {
    use rvt::ifc::entities::IfcEntity;
    use rvt::ifc::RvtDocExporter;

    let start = Instant::now();
    let raw_path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required string parameter 'path'".to_string())?;
    let ifc_filter = args
        .get("ifcType")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(100)
        .clamp(1, 1000) as usize;

    let resolved = resolve_workspace_input_rvt(workspace_root, raw_path)?;
    let mut rf = rvt::RevitFile::open(&resolved)
        .map_err(|e| format!("Failed to open Revit file: {e}"))?;
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .map_err(|e| format!("Failed to extract offline elements: {e}"))?;

    let model = &result.model;
    let mut matched: Vec<Value> = Vec::new();
    for entity in &model.entities {
        if let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            predefined_type,
            storey_index,
            material_index,
            material_layer_set_index,
            material_profile_set_index,
            location_feet,
            rotation_radians,
            extrusion,
            solid_shape,
            representation_map_index,
            ..
        } = entity
        {
            if let Some(ref f) = ifc_filter {
                if !ifc_type.to_ascii_lowercase().contains(f) {
                    continue;
                }
            }
            let storey = storey_index.and_then(|i| model.building_storeys.get(i));
            let material = material_profile_set_index
                .and_then(|i| model.material_profile_sets.get(i))
                .map(|s| s.name.clone())
                .or_else(|| {
                    material_layer_set_index
                        .and_then(|i| model.material_layer_sets.get(i))
                        .map(|s| s.name.clone())
                })
                .or_else(|| material_index.and_then(|i| model.materials.get(i)).map(|m| m.name.clone()));

            let has_geometry = extrusion.is_some()
                || solid_shape.is_some()
                || representation_map_index.is_some();

            matched.push(json!({
                "elementId": type_guid,
                "ifcType": ifc_type,
                "predefinedType": predefined_type,
                "name": name,
                "storey": storey.map(|s| s.name.clone()),
                "storeyElevationM": storey.map(|s| (s.elevation_feet * 0.3048 * 1000.0).round() / 1000.0),
                "material": material,
                "locationFeet": location_feet,
                "rotationRadians": rotation_radians,
                "hasGeometry": has_geometry,
            }));
        }
    }

    let total = matched.len();
    let page: Vec<Value> = matched.into_iter().skip(offset).take(limit).collect();
    let next_offset = if offset + limit < total {
        json!(offset + limit)
    } else {
        Value::Null
    };

    let storeys: Vec<Value> = model
        .building_storeys
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "elevationFt": s.elevation_feet,
                "elevationM": (s.elevation_feet * 0.3048 * 1000.0).round() / 1000.0,
            })
        })
        .collect();

    let mut out = json!({
        "mode": "offline",
        "path": format_reported_path(&resolved, redact),
        "total": total,
        "offset": offset,
        "limit": limit,
        "nextOffset": next_offset,
        "storeys": storeys,
        "elements": page,
        "diagnostics": serde_json::to_value(&result.diagnostics).unwrap_or(Value::Null),
        "elapsedMs": start.elapsed().as_millis() as u64,
    });
    if redact {
        redact_json_value(&mut out);
    }
    Ok(out)
}

#[cfg(feature = "offline-rvt")]
pub fn offline_export(workspace_root: &Path, args: &Value, redact: bool) -> Result<Value, String> {
    use rvt::ifc::gltf::model_to_glb;
    use rvt::ifc::schedule_csv::{elements_csv, CsvOptions, LengthUnit};
    use rvt::ifc::sheet::{render_plan_svg, SheetOptions};
    use rvt::ifc::{run_export, write_step, ExportOptions};

    let start = Instant::now();
    let raw_path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required string parameter 'path'".to_string())?;
    let format = args
        .get("format")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .ok_or_else(|| "Missing required string parameter 'format' (ifc|glb|svg|csv)".to_string())?;
    if !matches!(format.as_str(), "ifc" | "glb" | "svg" | "csv") {
        return Err(format!(
            "Unsupported offline export format '{format}'. Expected one of: ifc, glb, svg, csv"
        ));
    }
    let output_raw = args
        .get("outputPath")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required string parameter 'outputPath'".to_string())?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let resolved_in = resolve_workspace_input_rvt(workspace_root, raw_path)?;
    let resolved_out =
        resolve_workspace_output_file(workspace_root, output_raw, &[format.as_str()], overwrite)?;

    let mut rf = rvt::RevitFile::open(&resolved_in)
        .map_err(|e| format!("Failed to open Revit file: {e}"))?;
    let result = run_export(&mut rf, &ExportOptions::default())
        .map_err(|e| format!("Failed to export Revit file offline: {e}"))?;

    let bytes: Vec<u8> = match format.as_str() {
        "ifc" => write_step(&result.model).into_bytes(),
        "glb" => model_to_glb(&result.model),
        "svg" => render_plan_svg(&result.model, &SheetOptions::default()).into_bytes(),
        "csv" => elements_csv(
            &result.model,
            &CsvOptions {
                unit: LengthUnit::Metres,
                excel_bom: true,
            },
        )
        .into_bytes(),
        _ => unreachable!(),
    };

    atomic_write_bytes(&resolved_out, &bytes)?;
    let sha256 = sha256_bytes(&bytes);

    let mut out = json!({
        "mode": "offline",
        "sourcePath": format_reported_path(&resolved_in, redact),
        "outputPath": format_reported_path(&resolved_out, redact),
        "format": format,
        "bytes": bytes.len(),
        "sha256": sha256,
        "diagnostics": serde_json::to_value(&result.diagnostics).unwrap_or(Value::Null),
        "elapsedMs": start.elapsed().as_millis() as u64,
    });
    if redact {
        redact_json_value(&mut out);
    }
    Ok(out)
}

#[cfg(not(feature = "offline-rvt"))]
pub fn offline_inspect(_workspace_root: &Path, _args: &Value, _redact: bool) -> Result<Value, String> {
    Err("Offline RVT reader is disabled (compile with feature 'offline-rvt')".into())
}

#[cfg(not(feature = "offline-rvt"))]
pub fn offline_elements(_workspace_root: &Path, _args: &Value, _redact: bool) -> Result<Value, String> {
    Err("Offline RVT reader is disabled (compile with feature 'offline-rvt')".into())
}

#[cfg(not(feature = "offline-rvt"))]
pub fn offline_export(_workspace_root: &Path, _args: &Value, _redact: bool) -> Result<Value, String> {
    Err("Offline RVT reader is disabled (compile with feature 'offline-rvt')".into())
}
