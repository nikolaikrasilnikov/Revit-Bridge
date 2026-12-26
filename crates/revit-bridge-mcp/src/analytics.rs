use crate::offline_rvt::{
    resolve_workspace_output_file, sha256_bytes, strip_win_verbatim,
};
use crate::security::{atomic_write_bytes, redact_paths};
use base64::Engine;
use chrono::Utc;
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OpenFlags};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub fn snapshots_dir(state_root: &Path) -> PathBuf {
    state_root.join("snapshots")
}

pub fn validate_snapshot_id(id: &str) -> Result<String, String> {
    let clean = id.trim();
    let bytes = clean.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 80
        || !bytes[0].is_ascii_alphanumeric()
        || !bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Invalid snapshotId: expected 1..80 alphanumeric, '-' or '_' characters".into());
    }
    Ok(clean.to_string())
}

pub fn make_snapshot_id(snapshot_name: Option<&str>) -> String {
    let short = &Uuid::new_v4().simple().to_string()[..12];
    if let Some(name) = snapshot_name {
        let slug: String = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .chars()
            .take(40)
            .collect();
        if !slug.is_empty() && slug.as_bytes()[0].is_ascii_alphanumeric() {
            return format!("{slug}-{short}");
        }
    }
    format!("snap-{short}")
}

pub fn snapshot_sqlite_path(state_root: &Path, snapshot_id: &str) -> Result<PathBuf, String> {
    let id = validate_snapshot_id(snapshot_id)?;
    Ok(snapshots_dir(state_root).join(format!("{id}.sqlite")))
}

pub fn snapshot_raw_path(state_root: &Path, snapshot_id: &str) -> Result<PathBuf, String> {
    let id = validate_snapshot_id(snapshot_id)?;
    Ok(snapshots_dir(state_root).join(format!("{id}.raw.json")))
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = OFF;
        PRAGMA synchronous = OFF;

        CREATE TABLE IF NOT EXISTS meta (
            key TEXT PRIMARY KEY,
            value TEXT
        );

        CREATE TABLE IF NOT EXISTS levels (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            elevation_ft REAL,
            elevation_m REAL
        );

        CREATE TABLE IF NOT EXISTS rooms (
            id TEXT PRIMARY KEY,
            number TEXT,
            name TEXT,
            level TEXT,
            area_m2 REAL,
            volume_m3 REAL,
            department TEXT,
            params_json TEXT
        );

        CREATE TABLE IF NOT EXISTS elements (
            id TEXT PRIMARY KEY,
            unique_id TEXT,
            category TEXT,
            built_in_category TEXT,
            family_name TEXT,
            type_name TEXT,
            name TEXT,
            level TEXT,
            workset TEXT,
            phase_created TEXT,
            phase_demolished TEXT,
            bbox_min_x REAL,
            bbox_min_y REAL,
            bbox_min_z REAL,
            bbox_max_x REAL,
            bbox_max_y REAL,
            bbox_max_z REAL,
            params_json TEXT
        );

        CREATE TABLE IF NOT EXISTS warnings (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            guid TEXT,
            severity TEXT,
            description TEXT,
            element_ids_json TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_elements_bic ON elements(built_in_category);
        CREATE INDEX IF NOT EXISTS idx_elements_level ON elements(level);
        CREATE INDEX IF NOT EXISTS idx_elements_type ON elements(type_name);
        "#,
    )
    .map_err(|e| format!("Failed to initialize SQLite snapshot schema: {e}"))
}

fn replace_file_atomic(tmp: &Path, dest: &Path) -> Result<(), String> {
    let mut last_err = None;
    for attempt in 0..6 {
        match fs::rename(tmp, dest) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if dest.exists() {
                    let _ = fs::remove_file(dest);
                    if fs::rename(tmp, dest).is_ok() {
                        return Ok(());
                    }
                }
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(15 * (1 << attempt)));
            }
        }
    }
    let _ = fs::remove_file(tmp);
    Err(format!(
        "Failed to finalize SQLite snapshot {}: {}",
        dest.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
        params![key, value],
    )
    .map_err(|e| format!("Failed to write meta '{key}': {e}"))?;
    Ok(())
}

/// Ingest a raw JSON snapshot (`stateRoot/snapshots/<snapshot_id>.raw.json`) written by the
/// live Revit C# add-in into a durable indexed `.sqlite` database.
pub fn ingest_raw_snapshot(state_root: &Path, snapshot_id: &str) -> Result<Value, String> {
    let id = validate_snapshot_id(snapshot_id)?;
    let dir = snapshots_dir(state_root);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create snapshots dir: {e}"))?;

    let raw_path = snapshot_raw_path(state_root, &id)?;
    let sqlite_path = snapshot_sqlite_path(state_root, &id)?;
    let tmp_path = dir.join(format!("{id}.{}.sqlite.tmp", Uuid::new_v4().simple()));

    let raw_text = fs::read_to_string(&raw_path)
        .map_err(|e| format!("Failed to read raw snapshot {}: {e}", raw_path.display()))?;
    let clean = raw_text.strip_prefix('\u{feff}').unwrap_or(&raw_text);
    let data: Value =
        serde_json::from_str(clean).map_err(|e| format!("Invalid raw snapshot JSON: {e}"))?;

    let captured_utc = data
        .get("capturedUtc")
        .or_else(|| data.pointer("/meta/capturedUtc"))
        .and_then(Value::as_str)
        .map(String::from)
        .unwrap_or_else(|| Utc::now().to_rfc3339());
    let name = data
        .get("snapshotName")
        .or_else(|| data.get("name"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&id)
        .to_string();
    let doc_title = data
        .get("documentTitle")
        .or_else(|| data.pointer("/meta/documentTitle"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let revit_version = data
        .get("revitVersion")
        .or_else(|| data.pointer("/meta/revitVersion"))
        .and_then(|v| {
            v.as_str()
                .map(String::from)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let source = data
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("live")
        .to_string();

    let mut conn = Connection::open(&tmp_path)
        .map_err(|e| format!("Failed to create SQLite snapshot: {e}"))?;
    init_schema(&conn)?;

    let (level_count, room_count, element_count, warnings_count) = {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Failed to start SQLite transaction: {e}"))?;

        let mut lc = 0usize;
        if let Some(levels) = data.get("levels").and_then(Value::as_array) {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO levels (id, name, elevation_ft, elevation_m) VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("Failed to prepare levels insert: {e}"))?;
            for (idx, lv) in levels.iter().enumerate() {
                let lid = json_str_or(lv, &["id", "elementId"], &format!("level-{idx}"));
                let lname = json_str_or(lv, &["name"], &format!("Level {idx}"));
                let elev_ft = lv
                    .get("elevationFt")
                    .or_else(|| lv.get("elevationFeet"))
                    .and_then(Value::as_f64);
                let elev_m = lv
                    .get("elevationM")
                    .or_else(|| lv.get("elevationMeters"))
                    .and_then(Value::as_f64)
                    .or_else(|| lv.get("elevationMm").and_then(Value::as_f64).map(|mm| mm / 1000.0))
                    .or_else(|| elev_ft.map(|ft| ft * 0.3048));
                let elev_ft = elev_ft.or_else(|| elev_m.map(|m| m / 0.3048));
                stmt.execute(params![lid, lname, elev_ft, elev_m])
                    .map_err(|e| format!("Failed to insert level: {e}"))?;
                lc += 1;
            }
        }

        let mut rc = 0usize;
        if let Some(rooms) = data.get("rooms").and_then(Value::as_array) {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO rooms (id, number, name, level, area_m2, volume_m3, department, params_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(|e| format!("Failed to prepare rooms insert: {e}"))?;
            for (idx, rm) in rooms.iter().enumerate() {
                let rid = json_str_or(rm, &["id", "elementId"], &format!("room-{idx}"));
                let number = json_opt_str(rm, &["number"]);
                let rname = json_opt_str(rm, &["name"]);
                let level = json_opt_str(rm, &["level", "levelName"]);
                let area_m2 = rm.get("areaM2").or_else(|| rm.get("area")).and_then(Value::as_f64);
                let volume_m3 = rm
                    .get("volumeM3")
                    .or_else(|| rm.get("volume"))
                    .and_then(Value::as_f64);
                let dept = json_opt_str(rm, &["department"]);
                let params_json = rm
                    .get("params")
                    .or_else(|| rm.get("parameters"))
                    .map(|p| p.to_string());
                stmt.execute(params![
                    rid,
                    number,
                    rname,
                    level,
                    area_m2,
                    volume_m3,
                    dept,
                    params_json
                ])
                .map_err(|e| format!("Failed to insert room: {e}"))?;
                rc += 1;
            }
        }

        let mut ec = 0usize;
        if let Some(elements) = data.get("elements").and_then(Value::as_array) {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO elements (id, unique_id, category, built_in_category, family_name, type_name, name, level, workset, phase_created, phase_demolished, bbox_min_x, bbox_min_y, bbox_min_z, bbox_max_x, bbox_max_y, bbox_max_z, params_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                )
                .map_err(|e| format!("Failed to prepare elements insert: {e}"))?;
            for (idx, el) in elements.iter().enumerate() {
                let eid = json_str_or(el, &["id", "elementId"], &format!("el-{idx}"));
                let uid = json_opt_str(el, &["uniqueId", "unique_id"]);
                let cat = json_opt_str(el, &["category"]);
                let bic = json_opt_str(el, &["builtInCategory", "built_in_category", "ifcType"])
                    .or_else(|| cat.clone());
                let fam = json_opt_str(el, &["familyName", "family_name", "family"]);
                let ty = json_opt_str(el, &["typeName", "type_name", "type"]);
                let ename = json_opt_str(el, &["name"]);
                let level = json_opt_str(el, &["level", "levelName", "storey"]);
                let workset = json_opt_str(el, &["workset"]);
                let phase_c = json_opt_str(el, &["phaseCreated", "phase_created", "phase"]);
                let phase_d = json_opt_str(el, &["phaseDemolished", "phase_demolished"]);
                let (min_x, min_y, min_z, max_x, max_y, max_z) = extract_bbox(el);
                let params_json = el
                    .get("params")
                    .or_else(|| el.get("parameters"))
                    .or_else(|| el.get("paramsJson"))
                    .map(|p| {
                        if let Some(s) = p.as_str() {
                            s.to_string()
                        } else {
                            p.to_string()
                        }
                    });
                stmt.execute(params![
                    eid, uid, cat, bic, fam, ty, ename, level, workset, phase_c, phase_d, min_x,
                    min_y, min_z, max_x, max_y, max_z, params_json
                ])
                .map_err(|e| format!("Failed to insert element: {e}"))?;
                ec += 1;
            }
        }

        let mut wc = 0usize;
        if let Some(warnings) = data.get("warnings").and_then(Value::as_array) {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO warnings (guid, severity, description, element_ids_json) VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("Failed to prepare warnings insert: {e}"))?;
            for w in warnings {
                let guid = json_opt_str(w, &["guid", "failureDefinitionId"]);
                let sev = json_opt_str(w, &["severity"]).unwrap_or_else(|| "Warning".into());
                let desc = w
                    .as_str()
                    .map(String::from)
                    .or_else(|| json_opt_str(w, &["description", "message"]));
                let eids = w
                    .get("elementIds")
                    .or_else(|| w.get("failingElementIds"))
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "[]".into());
                stmt.execute(params![guid, sev, desc, eids])
                    .map_err(|e| format!("Failed to insert warning: {e}"))?;
                wc += 1;
            }
        }

        set_meta(&tx, "snapshot_id", &id)?;
        set_meta(&tx, "name", &name)?;
        set_meta(&tx, "source", &source)?;
        set_meta(&tx, "document_title", &doc_title)?;
        set_meta(&tx, "revit_version", &revit_version)?;
        set_meta(&tx, "captured_utc", &captured_utc)?;
        set_meta(&tx, "element_count", &ec.to_string())?;
        set_meta(&tx, "warnings_count", &wc.to_string())?;

        tx.commit()
            .map_err(|e| format!("Failed to commit SQLite snapshot: {e}"))?;
        (lc, rc, ec, wc)
    };
    drop(conn);

    replace_file_atomic(&tmp_path, &sqlite_path)?;
    let _ = fs::remove_file(&raw_path);

    let size_bytes = fs::metadata(&sqlite_path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "snapshotId": id,
        "name": name,
        "source": source,
        "documentTitle": doc_title,
        "revitVersion": revit_version,
        "capturedUtc": captured_utc,
        "levelCount": level_count,
        "roomCount": room_count,
        "elementCount": element_count,
        "warningsCount": warnings_count,
        "sizeBytes": size_bytes,
    }))
}

#[cfg(feature = "offline-rvt")]
pub fn build_offline_snapshot(
    workspace_root: &Path,
    state_root: &Path,
    args: &Value,
    redact: bool,
) -> Result<Value, String> {
    use crate::offline_rvt::resolve_workspace_input_rvt;
    use rvt::ifc::entities::IfcEntity;
    use rvt::ifc::RvtDocExporter;

    let start = Instant::now();
    let offline_path = args
        .get("offlinePath")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "offlinePath is required for offline snapshot".to_string())?;
    let resolved = resolve_workspace_input_rvt(workspace_root, offline_path)?;

    let cat_filter: Vec<String> = args
        .get("categories")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let max_elements = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|n| n.clamp(1, 500_000) as usize);

    let snapshot_name = args
        .get("snapshotName")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let id = make_snapshot_id(snapshot_name);
    let display_name = snapshot_name
        .map(String::from)
        .unwrap_or_else(|| {
            resolved
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| id.clone())
        });

    let mut meta = rvt::metadata::read_metadata(&resolved)
        .map_err(|e| format!("Failed to read Revit metadata: {e}"))?;
    if redact {
        meta.redact();
    }

    let mut rf = rvt::RevitFile::open(&resolved)
        .map_err(|e| format!("Failed to open Revit file: {e}"))?;
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .map_err(|e| format!("Failed to extract Revit model offline: {e}"))?;
    let model = &result.model;

    let dir = snapshots_dir(state_root);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create snapshots dir: {e}"))?;
    let sqlite_path = snapshot_sqlite_path(state_root, &id)?;
    let tmp_path = dir.join(format!("{id}.{}.sqlite.tmp", Uuid::new_v4().simple()));

    let captured_utc = Utc::now().to_rfc3339();
    let doc_title = meta
        .title
        .clone()
        .or_else(|| model.project_name.clone())
        .unwrap_or_else(|| {
            resolved
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        });
    let revit_version = meta.revit_version.to_string();

    let mut conn = Connection::open(&tmp_path)
        .map_err(|e| format!("Failed to create SQLite snapshot: {e}"))?;
    init_schema(&conn)?;

    let (level_count, room_count, element_count, warnings_count) = {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Failed to start transaction: {e}"))?;

        let mut lc = 0usize;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO levels (id, name, elevation_ft, elevation_m) VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("Failed to prepare levels insert: {e}"))?;
            for (idx, st) in model.building_storeys.iter().enumerate() {
                let lid = format!("storey-{idx}");
                stmt.execute(params![lid, st.name, st.elevation_feet, st.elevation_feet * 0.3048])
                    .map_err(|e| format!("Failed to insert level: {e}"))?;
                lc += 1;
            }
        }

        let mut rc = 0usize;
        let mut ec = 0usize;
        {
            let mut el_stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO elements (id, unique_id, category, built_in_category, family_name, type_name, name, level, workset, phase_created, phase_demolished, bbox_min_x, bbox_min_y, bbox_min_z, bbox_max_x, bbox_max_y, bbox_max_z, params_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                )
                .map_err(|e| format!("Failed to prepare elements insert: {e}"))?;
            let mut rm_stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO rooms (id, number, name, level, area_m2, volume_m3, department, params_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(|e| format!("Failed to prepare rooms insert: {e}"))?;

            for (idx, entity) in model.entities.iter().enumerate() {
                let IfcEntity::BuildingElement {
                    ifc_type,
                    name,
                    type_guid,
                    storey_index,
                    property_set,
                    location_feet,
                    extrusion,
                    ..
                } = entity
                else {
                    continue;
                };

                if !cat_filter.is_empty() {
                    let lower_ty = ifc_type.to_ascii_lowercase();
                    if !cat_filter.iter().any(|f| lower_ty.contains(f)) {
                        continue;
                    }
                }
                if let Some(max) = max_elements {
                    if ec >= max {
                        break;
                    }
                }

                let eid = type_guid
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("offline-{idx}"));
                let uid = model.global_ids.elements.get(&idx).cloned();
                let level = storey_index
                    .and_then(|i| model.building_storeys.get(i))
                    .map(|s| s.name.clone());
                let (family_name, type_name) = split_family_type(name);
                let (min_x, min_y, min_z, max_x, max_y, max_z) = match (location_feet, extrusion) {
                    (Some([x, y, z]), Some(ext)) => (
                        Some(*x),
                        Some(*y),
                        Some(*z),
                        Some(*x + ext.width_feet),
                        Some(*y + ext.depth_feet),
                        Some(*z + ext.height_feet),
                    ),
                    (Some([x, y, z]), None) => {
                        (Some(*x), Some(*y), Some(*z), Some(*x), Some(*y), Some(*z))
                    }
                    _ => (None, None, None, None, None, None),
                };
                let params_json = property_set
                    .as_ref()
                    .and_then(|ps| serde_json::to_string(ps).ok());

                el_stmt
                    .execute(params![
                        eid,
                        uid,
                        ifc_type,
                        ifc_type,
                        family_name,
                        type_name,
                        name,
                        level,
                        Option::<String>::None,
                        Option::<String>::None,
                        Option::<String>::None,
                        min_x,
                        min_y,
                        min_z,
                        max_x,
                        max_y,
                        max_z,
                        params_json,
                    ])
                    .map_err(|e| format!("Failed to insert offline element: {e}"))?;
                ec += 1;

                if ifc_type.eq_ignore_ascii_case("IFCSPACE") {
                    rm_stmt
                        .execute(params![
                            eid,
                            Option::<String>::None,
                            name,
                            level,
                            Option::<f64>::None,
                            Option::<f64>::None,
                            Option::<String>::None,
                            params_json,
                        ])
                        .map_err(|e| format!("Failed to insert offline room: {e}"))?;
                    rc += 1;
                }
            }
        }

        let mut wc = 0usize;
        {
            let mut w_stmt = tx
                .prepare(
                    "INSERT INTO warnings (guid, severity, description, element_ids_json) VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("Failed to prepare warnings insert: {e}"))?;
            for w in &result.diagnostics.warnings {
                w_stmt
                    .execute(params![Option::<String>::None, "Warning", w, "[]"])
                    .map_err(|e| format!("Failed to insert offline warning: {e}"))?;
                wc += 1;
            }
        }

        let clean_src = strip_win_verbatim(&resolved);
        let stored_src = if redact {
            redact_paths(&clean_src)
        } else {
            clean_src
        };
        set_meta(&tx, "snapshot_id", &id)?;
        set_meta(&tx, "name", &display_name)?;
        set_meta(&tx, "source", "offline")?;
        set_meta(&tx, "document_title", &doc_title)?;
        set_meta(&tx, "revit_version", &revit_version)?;
        set_meta(&tx, "captured_utc", &captured_utc)?;
        set_meta(&tx, "element_count", &ec.to_string())?;
        set_meta(&tx, "warnings_count", &wc.to_string())?;
        set_meta(&tx, "source_path", &stored_src)?;

        tx.commit()
            .map_err(|e| format!("Failed to commit offline SQLite snapshot: {e}"))?;
        (lc, rc, ec, wc)
    };
    drop(conn);

    replace_file_atomic(&tmp_path, &sqlite_path)?;
    let size_bytes = fs::metadata(&sqlite_path).map(|m| m.len()).unwrap_or(0);

    Ok(json!({
        "snapshotId": id,
        "name": display_name,
        "source": "offline",
        "documentTitle": doc_title,
        "revitVersion": revit_version,
        "capturedUtc": captured_utc,
        "levelCount": level_count,
        "roomCount": room_count,
        "elementCount": element_count,
        "warningsCount": warnings_count,
        "sizeBytes": size_bytes,
        "diagnostics": serde_json::to_value(&result.diagnostics).unwrap_or(Value::Null),
        "elapsedMs": start.elapsed().as_millis() as u64,
    }))
}

#[cfg(not(feature = "offline-rvt"))]
pub fn build_offline_snapshot(
    _workspace_root: &Path,
    _state_root: &Path,
    _args: &Value,
    _redact: bool,
) -> Result<Value, String> {
    Err("Offline snapshot export requires the 'offline-rvt' Cargo feature".into())
}

fn read_snapshot_summary(db_path: &Path) -> Result<Value, String> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Failed to open snapshot {}: {e}", db_path.display()))?;
    let _ = conn.execute_batch("PRAGMA query_only = ON;");

    let mut meta: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM meta") {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        }) {
            for row in rows.flatten() {
                if let Some(val) = row.1 {
                    meta.insert(row.0, val);
                }
            }
        }
    }

    let fallback_id = db_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let snapshot_id = meta
        .get("snapshot_id")
        .cloned()
        .unwrap_or_else(|| fallback_id.clone());
    let name = meta
        .get("name")
        .cloned()
        .unwrap_or_else(|| snapshot_id.clone());
    let source = meta
        .get("source")
        .cloned()
        .unwrap_or_else(|| "unknown".into());
    let doc_title = meta.get("document_title").cloned().unwrap_or_default();
    let revit_version = meta.get("revit_version").cloned().unwrap_or_default();
    let captured_utc = meta.get("captured_utc").cloned().unwrap_or_default();

    let elem_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM elements", [], |r| r.get(0))
        .unwrap_or(0);
    let warn_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM warnings", [], |r| r.get(0))
        .unwrap_or(0);
    let size_bytes = fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);

    Ok(json!({
        "snapshotId": snapshot_id,
        "name": name,
        "source": source,
        "documentTitle": doc_title,
        "revitVersion": revit_version,
        "capturedUtc": captured_utc,
        "elementCount": elem_count,
        "warningsCount": warn_count,
        "sizeBytes": size_bytes,
    }))
}

pub fn list_snapshots(state_root: &Path) -> Result<Value, String> {
    let dir = snapshots_dir(state_root);
    let entries = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({ "count": 0, "snapshots": [] }));
        }
        Err(e) => return Err(format!("Failed to list snapshots: {e}")),
    };

    let mut list: Vec<Value> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("sqlite") && p.is_file() {
            if let Ok(summary) = read_snapshot_summary(&p) {
                list.push(summary);
            }
        }
    }
    list.sort_by(|a, b| {
        let ta = a.get("capturedUtc").and_then(Value::as_str).unwrap_or("");
        let tb = b.get("capturedUtc").and_then(Value::as_str).unwrap_or("");
        tb.cmp(ta)
    });

    Ok(json!({
        "count": list.len(),
        "snapshots": list,
    }))
}

fn validate_readonly_sql(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("SQL query cannot be empty".into());
    }
    // Strip one optional trailing semicolon
    let without_trailing = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if without_trailing.is_empty() {
        return Err("SQL query cannot be empty".into());
    }
    // Reject multiple statements (any remaining semicolon outside string literals — to be maximally
    // safe against injection, reject any semicolon inside the query body).
    if without_trailing.contains(';') {
        return Err("Multiple SQL statements (';') are not allowed in revit_sql".into());
    }
    // Reject leading comments to avoid masking write statements
    if without_trailing.starts_with("--") || without_trailing.starts_with("/*") {
        return Err("Leading SQL comments are not allowed; query must start with SELECT, WITH, or EXPLAIN".into());
    }
    let first_word = without_trailing
        .split(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    if !matches!(first_word.as_str(), "SELECT" | "WITH" | "EXPLAIN") {
        return Err(format!(
            "Read-only SQL guard rejected '{first_word}': query must start with SELECT, WITH, or EXPLAIN"
        ));
    }
    Ok(without_trailing.to_string())
}

pub fn query_sql(state_root: &Path, args: &Value) -> Result<Value, String> {
    let start = Instant::now();
    let snapshot_id = args
        .get("snapshotId")
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing required string parameter 'snapshotId'".to_string())?;
    let id = validate_snapshot_id(snapshot_id)?;
    let query_raw = args
        .get("query")
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing required string parameter 'query'".to_string())?;
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(200)
        .clamp(1, 2000) as usize;

    let sql = validate_readonly_sql(query_raw)?;
    let db_path = snapshot_sqlite_path(state_root, &id)?;
    if !db_path.is_file() {
        return Err(format!("Snapshot not found: {id}"));
    }

    let conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Failed to open snapshot read-only: {e}"))?;
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(|e| format!("Failed to enforce SQLite query_only mode: {e}"))?;

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("SQL prepare error: {e}"))?;
    let columns: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let col_count = columns.len();

    let mut rows_out: Vec<Value> = Vec::new();
    let mut truncated = false;
    let mut rows = stmt
        .query([])
        .map_err(|e| format!("SQL execution error: {e}"))?;
    while let Some(row) = rows
        .next()
        .map_err(|e| format!("SQL row fetch error: {e}"))?
    {
        if rows_out.len() >= limit {
            truncated = true;
            break;
        }
        let mut obj = Map::with_capacity(col_count);
        for (i, col_name) in columns.iter().enumerate() {
            let val = match row.get_ref(i) {
                Ok(ValueRef::Null) => Value::Null,
                Ok(ValueRef::Integer(n)) => json!(n),
                Ok(ValueRef::Real(f)) => json!(f),
                Ok(ValueRef::Text(bytes)) => json!(String::from_utf8_lossy(bytes).to_string()),
                Ok(ValueRef::Blob(bytes)) => {
                    json!(base64::engine::general_purpose::STANDARD.encode(bytes))
                }
                Err(_) => Value::Null,
            };
            obj.insert(col_name.clone(), val);
        }
        rows_out.push(Value::Object(obj));
    }

    Ok(json!({
        "snapshotId": id,
        "columns": columns,
        "rows": rows_out,
        "rowCount": rows_out.len(),
        "truncated": truncated,
        "elapsedMs": start.elapsed().as_millis() as u64,
    }))
}

#[derive(Debug, Clone)]
struct ElementRecord {
    id: String,
    category: Option<String>,
    built_in_category: Option<String>,
    family_name: Option<String>,
    type_name: Option<String>,
    name: Option<String>,
    level: Option<String>,
    workset: Option<String>,
    phase_created: Option<String>,
    phase_demolished: Option<String>,
    params_json: Option<String>,
}

fn load_elements_for_diff(
    db_path: &Path,
    category_filter: Option<&str>,
) -> Result<BTreeMap<String, ElementRecord>, String> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Failed to open snapshot {}: {e}", db_path.display()))?;
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(|e| format!("Failed to set query_only: {e}"))?;

    let mut stmt = conn
        .prepare(
            "SELECT id, category, built_in_category, family_name, type_name, name, level, workset, phase_created, phase_demolished, params_json FROM elements",
        )
        .map_err(|e| format!("Failed to query elements: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ElementRecord {
                id: r.get(0)?,
                category: r.get(1)?,
                built_in_category: r.get(2)?,
                family_name: r.get(3)?,
                type_name: r.get(4)?,
                name: r.get(5)?,
                level: r.get(6)?,
                workset: r.get(7)?,
                phase_created: r.get(8)?,
                phase_demolished: r.get(9)?,
                params_json: r.get(10)?,
            })
        })
        .map_err(|e| format!("Failed to iterate elements: {e}"))?;

    let cat_lower = category_filter.map(|s| s.trim().to_ascii_lowercase());
    let mut map = BTreeMap::new();
    for rec in rows.flatten() {
        if let Some(ref filter) = cat_lower {
            if !filter.is_empty() {
                let c1 = rec
                    .category
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let c2 = rec
                    .built_in_category
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !c1.contains(filter) && !c2.contains(filter) {
                    continue;
                }
            }
        }
        map.insert(rec.id.clone(), rec);
    }
    Ok(map)
}

pub fn snapshot_diff(state_root: &Path, args: &Value) -> Result<Value, String> {
    let before_id = validate_snapshot_id(
        args.get("beforeSnapshotId")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing required string parameter 'beforeSnapshotId'".to_string())?,
    )?;
    let after_id = validate_snapshot_id(
        args.get("afterSnapshotId")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing required string parameter 'afterSnapshotId'".to_string())?,
    )?;
    let category_filter = args.get("category").and_then(Value::as_str);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(200)
        .clamp(1, 2000) as usize;

    let before_path = snapshot_sqlite_path(state_root, &before_id)?;
    let after_path = snapshot_sqlite_path(state_root, &after_id)?;
    if !before_path.is_file() {
        return Err(format!("Before snapshot not found: {before_id}"));
    }
    if !after_path.is_file() {
        return Err(format!("After snapshot not found: {after_id}"));
    }

    let before_meta = read_snapshot_summary(&before_path)?;
    let after_meta = read_snapshot_summary(&after_path)?;
    let before_elems = load_elements_for_diff(&before_path, category_filter)?;
    let after_elems = load_elements_for_diff(&after_path, category_filter)?;

    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut modified_count = 0usize;
    let mut unchanged_count = 0usize;

    let mut added: Vec<Value> = Vec::new();
    let mut removed: Vec<Value> = Vec::new();
    let mut modified: Vec<Value> = Vec::new();
    let mut by_category: BTreeMap<String, [usize; 3]> = BTreeMap::new(); // [added, removed, modified]

    for (id, a) in &after_elems {
        let cat_key = a
            .category
            .clone()
            .or_else(|| a.built_in_category.clone())
            .unwrap_or_else(|| "Uncategorized".into());
        match before_elems.get(id) {
            None => {
                added_count += 1;
                by_category.entry(cat_key).or_insert([0, 0, 0])[0] += 1;
                if added.len() < limit {
                    added.push(json!({
                        "id": a.id,
                        "category": a.category,
                        "builtInCategory": a.built_in_category,
                        "familyName": a.family_name,
                        "typeName": a.type_name,
                        "name": a.name,
                        "level": a.level,
                    }));
                }
            }
            Some(b) => {
                let mut changes = Map::new();
                compare_opt_field(&mut changes, "category", &b.category, &a.category);
                compare_opt_field(
                    &mut changes,
                    "builtInCategory",
                    &b.built_in_category,
                    &a.built_in_category,
                );
                compare_opt_field(&mut changes, "familyName", &b.family_name, &a.family_name);
                compare_opt_field(&mut changes, "typeName", &b.type_name, &a.type_name);
                compare_opt_field(&mut changes, "name", &b.name, &a.name);
                compare_opt_field(&mut changes, "level", &b.level, &a.level);
                compare_opt_field(&mut changes, "workset", &b.workset, &a.workset);
                compare_opt_field(
                    &mut changes,
                    "phaseCreated",
                    &b.phase_created,
                    &a.phase_created,
                );
                compare_opt_field(
                    &mut changes,
                    "phaseDemolished",
                    &b.phase_demolished,
                    &a.phase_demolished,
                );
                compare_opt_field(&mut changes, "paramsJson", &b.params_json, &a.params_json);

                if changes.is_empty() {
                    unchanged_count += 1;
                } else {
                    modified_count += 1;
                    by_category.entry(cat_key).or_insert([0, 0, 0])[2] += 1;
                    if modified.len() < limit {
                        modified.push(json!({
                            "id": a.id,
                            "category": a.category,
                            "typeName": a.type_name,
                            "changes": Value::Object(changes),
                        }));
                    }
                }
            }
        }
    }

    for (id, b) in &before_elems {
        if !after_elems.contains_key(id) {
            removed_count += 1;
            let cat_key = b
                .category
                .clone()
                .or_else(|| b.built_in_category.clone())
                .unwrap_or_else(|| "Uncategorized".into());
            by_category.entry(cat_key).or_insert([0, 0, 0])[1] += 1;
            if removed.len() < limit {
                removed.push(json!({
                    "id": b.id,
                    "category": b.category,
                    "builtInCategory": b.built_in_category,
                    "familyName": b.family_name,
                    "typeName": b.type_name,
                    "name": b.name,
                    "level": b.level,
                }));
            }
        }
    }

    let by_cat_json: Map<String, Value> = by_category
        .into_iter()
        .map(|(k, [a, r, m])| (k, json!({ "added": a, "removed": r, "modified": m })))
        .collect();
    let truncated =
        added_count > added.len() || removed_count > removed.len() || modified_count > modified.len();

    Ok(json!({
        "before": before_meta,
        "after": after_meta,
        "summary": {
            "addedCount": added_count,
            "removedCount": removed_count,
            "modifiedCount": modified_count,
            "unchangedCount": unchanged_count,
            "byCategory": Value::Object(by_cat_json),
        },
        "added": added,
        "removed": removed,
        "modified": modified,
        "truncated": truncated,
    }))
}

fn compare_opt_field(
    changes: &mut Map<String, Value>,
    key: &str,
    before: &Option<String>,
    after: &Option<String>,
) {
    if before != after {
        changes.insert(
            key.to_string(),
            json!({
                "before": before,
                "after": after,
            }),
        );
    }
}

struct IssueRow {
    id: String,
    severity: String,
    category: String,
    element_ids: String,
    level_grid: String,
    title: String,
    description: String,
    status: String,
    screenshot: String,
}

fn parse_issue_rows(issues: &[Value]) -> Vec<IssueRow> {
    issues
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let id = json_str_or(item, &["id", "issueId"], &format!("ISS-{:03}", i + 1));
            let severity = json_str_or(item, &["severity"], "Medium");
            let category = json_str_or(item, &["category"], "General");
            let element_ids = match item.get("elementIds").or_else(|| item.get("element_ids")) {
                Some(Value::Array(arr)) => arr
                    .iter()
                    .map(|v| {
                        v.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| v.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                Some(Value::String(s)) => s.clone(),
                Some(v) if !v.is_null() => v.to_string(),
                _ => String::new(),
            };
            let level_grid = json_str_or(item, &["levelGrid", "levelOrGrid", "level", "grid"], "");
            let title = json_str_or(item, &["title", "summary"], "");
            let description = json_str_or(item, &["description", "details", "message"], "");
            let status = json_str_or(item, &["status"], "Open");
            let screenshot = json_str_or(item, &["screenshot", "image", "viewPath"], "");
            IssueRow {
                id,
                severity,
                category,
                element_ids,
                level_grid,
                title,
                description,
                status,
                screenshot,
            }
        })
        .collect()
}

pub fn export_issues(
    workspace_root: &Path,
    args: &Value,
    redact: bool,
) -> Result<Value, String> {
    let issues = args
        .get("issues")
        .and_then(Value::as_array)
        .ok_or_else(|| "Missing required array parameter 'issues'".to_string())?;
    let format = args
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or("xlsx")
        .trim()
        .to_ascii_lowercase();
    if !matches!(format.as_str(), "xlsx" | "csv" | "json") {
        return Err(format!(
            "Unsupported issue export format '{format}'. Expected: xlsx, csv, or json"
        ));
    }
    let out_raw = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing required string parameter 'path'".to_string())?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("BIM Issue Register");

    let dest =
        resolve_workspace_output_file(workspace_root, out_raw, &[format.as_str()], overwrite)?;
    let rows = parse_issue_rows(issues);

    let bytes: Vec<u8> = match format.as_str() {
        "xlsx" => build_issues_xlsx(title, &rows)?,
        "csv" => build_issues_csv(&rows).into_bytes(),
        "json" => serde_json::to_vec_pretty(&json!({
            "title": title,
            "exportedUtc": Utc::now().to_rfc3339(),
            "issueCount": issues.len(),
            "issues": issues,
        }))
        .map_err(|e| format!("Failed to serialize issues JSON: {e}"))?,
        _ => unreachable!(),
    };

    atomic_write_bytes(&dest, &bytes)?;
    let sha256 = sha256_bytes(&bytes);
    let clean_dest = strip_win_verbatim(&dest);
    let reported_path = if redact {
        redact_paths(&clean_dest)
    } else {
        clean_dest
    };

    Ok(json!({
        "path": reported_path,
        "format": format,
        "title": title,
        "issueCount": rows.len(),
        "bytes": bytes.len(),
        "sha256": sha256,
    }))
}

fn sanitize_sheet_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
        .take(31)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Issues".to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_issues_xlsx(title: &str, rows: &[IssueRow]) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet
        .set_name(&sanitize_sheet_name(title))
        .map_err(|e| format!("Failed to name Excel sheet: {e}"))?;

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1E2229))
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let body_fmt = Format::new()
        .set_text_wrap()
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin);

    let sev_high_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x9B1C1C))
        .set_background_color(Color::RGB(0xFDE8E8))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin);

    let sev_med_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x92400E))
        .set_background_color(Color::RGB(0xFEF3C7))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin);

    let sev_low_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x03543F))
        .set_background_color(Color::RGB(0xDEF7EC))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin);

    let headers = [
        ("ID", 12.0),
        ("Severity", 14.0),
        ("Category", 22.0),
        ("Element IDs", 22.0),
        ("Level / Grid", 18.0),
        ("Title", 32.0),
        ("Description", 48.0),
        ("Status", 14.0),
        ("Screenshot", 28.0),
    ];

    worksheet
        .set_row_height(0, 24)
        .map_err(|e| format!("Failed to set header height: {e}"))?;
    for (col, (label, width)) in headers.iter().enumerate() {
        let c = col as u16;
        worksheet
            .write_string_with_format(0, c, *label, &header_fmt)
            .map_err(|e| format!("Failed to write Excel header: {e}"))?;
        worksheet
            .set_column_width(c, *width)
            .map_err(|e| format!("Failed to set column width: {e}"))?;
    }

    for (idx, r) in rows.iter().enumerate() {
        let row_num = (idx + 1) as u32;
        let sev_lower = r.severity.trim().to_ascii_lowercase();
        let sev_fmt = if sev_lower.contains("crit") || sev_lower.contains("high") || sev_lower == "error" {
            &sev_high_fmt
        } else if sev_lower.contains("med") || sev_lower.contains("warn") {
            &sev_med_fmt
        } else if sev_lower.contains("low") || sev_lower.contains("info") {
            &sev_low_fmt
        } else {
            &body_fmt
        };

        worksheet
            .write_string_with_format(row_num, 0, &r.id, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 1, &r.severity, sev_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 2, &r.category, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 3, &r.element_ids, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 4, &r.level_grid, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 5, &r.title, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 6, &r.description, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 7, &r.status, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
        worksheet
            .write_string_with_format(row_num, 8, &r.screenshot, &body_fmt)
            .map_err(|e| format!("Excel write error: {e}"))?;
    }

    worksheet
        .set_freeze_panes(1, 0)
        .map_err(|e| format!("Failed to freeze top row: {e}"))?;
    let last_row = rows.len() as u32;
    worksheet
        .autofilter(0, 0, last_row, 8)
        .map_err(|e| format!("Failed to set autofilter: {e}"))?;

    workbook
        .save_to_buffer()
        .map_err(|e| format!("Failed to serialize XLSX workbook: {e}"))
}

fn csv_escape(cell: &str) -> String {
    // Neutralize spreadsheet formula injection per OWASP CSV guidance
    let safe = if let Some(first) = cell.chars().next() {
        if matches!(first, '=' | '+' | '-' | '@' | '\t' | '\r') {
            format!("'{cell}")
        } else {
            cell.to_string()
        }
    } else {
        String::new()
    };
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn build_issues_csv(rows: &[IssueRow]) -> String {
    let mut out = String::from("\u{feff}ID,Severity,Category,Element IDs,Level / Grid,Title,Description,Status,Screenshot\r\n");
    for r in rows {
        let cells = [
            csv_escape(&r.id),
            csv_escape(&r.severity),
            csv_escape(&r.category),
            csv_escape(&r.element_ids),
            csv_escape(&r.level_grid),
            csv_escape(&r.title),
            csv_escape(&r.description),
            csv_escape(&r.status),
            csv_escape(&r.screenshot),
        ];
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    out
}

fn json_opt_str(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(s) = val.as_str() {
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            } else if val.is_i64() || val.is_u64() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn json_str_or(v: &Value, keys: &[&str], fallback: &str) -> String {
    json_opt_str(v, keys).unwrap_or_else(|| fallback.to_string())
}

fn extract_bbox(
    el: &Value,
) -> (
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
) {
    if let Some(bb) = el
        .get("bbox")
        .or_else(|| el.get("bboxMm"))
        .and_then(Value::as_object)
    {
        let min = bb.get("min").and_then(Value::as_array);
        let max = bb.get("max").and_then(Value::as_array);
        if let (Some(mn), Some(mx)) = (min, max) {
            if mn.len() == 3 && mx.len() == 3 {
                return (
                    mn[0].as_f64(),
                    mn[1].as_f64(),
                    mn[2].as_f64(),
                    mx[0].as_f64(),
                    mx[1].as_f64(),
                    mx[2].as_f64(),
                );
            }
        }
    }
    (
        el.get("bboxMinX").and_then(Value::as_f64),
        el.get("bboxMinY").and_then(Value::as_f64),
        el.get("bboxMinZ").and_then(Value::as_f64),
        el.get("bboxMaxX").and_then(Value::as_f64),
        el.get("bboxMaxY").and_then(Value::as_f64),
        el.get("bboxMaxZ").and_then(Value::as_f64),
    )
}

#[cfg(feature = "offline-rvt")]
fn split_family_type(name: &str) -> (Option<String>, Option<String>) {
    if let Some((fam, ty)) = name.split_once(':') {
        let f = fam.trim();
        let t = ty.trim();
        (
            (!f.is_empty()).then(|| f.to_string()),
            (!t.is_empty()).then(|| t.to_string()),
        )
    } else {
        (None, (!name.trim().is_empty()).then(|| name.trim().to_string()))
    }
}
