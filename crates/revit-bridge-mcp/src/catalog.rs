use serde::Serialize;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone)]
pub struct ParamDef {
    pub name: &'static str,
    pub ts_type: &'static str,
    pub json_type: &'static str,
    pub required: bool,
    pub description: &'static str,
    pub enum_values: &'static [&'static str],
    pub array_item_type: Option<&'static str>,
}

impl ParamDef {
    pub const fn req(
        name: &'static str,
        ts_type: &'static str,
        json_type: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            name,
            ts_type,
            json_type,
            required: true,
            description,
            enum_values: &[],
            array_item_type: None,
        }
    }

    pub const fn opt(
        name: &'static str,
        ts_type: &'static str,
        json_type: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            name,
            ts_type,
            json_type,
            required: false,
            description,
            enum_values: &[],
            array_item_type: None,
        }
    }

    pub const fn with_enum(mut self, values: &'static [&'static str]) -> Self {
        self.enum_values = values;
        self
    }

    pub const fn with_items(mut self, item_type: &'static str) -> Self {
        self.array_item_type = Some(item_type);
        self
    }

    pub fn to_json_schema(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("type".into(), json!(self.json_type));
        obj.insert("description".into(), json!(self.description));
        if !self.enum_values.is_empty() {
            obj.insert("enum".into(), json!(self.enum_values));
        }
        if let Some(item_ty) = self.array_item_type {
            obj.insert("items".into(), json!({ "type": item_ty }));
        }
        Value::Object(obj)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolAnnotations {
    pub title: String,
    pub read_only_hint: bool,
    pub destructive_hint: bool,
    pub idempotent_hint: bool,
    pub open_world_hint: bool,
}

#[derive(Debug, Clone)]
pub struct OperationDef {
    pub name: &'static str,
    pub js_method: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub mutating: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub returns_ts: &'static str,
    pub params: Vec<ParamDef>,
}

impl OperationDef {
    pub fn annotations(&self) -> ToolAnnotations {
        ToolAnnotations {
            title: self.title.into(),
            read_only_hint: !self.mutating,
            destructive_hint: self.destructive,
            idempotent_hint: self.idempotent,
            open_world_hint: false,
        }
    }

    pub fn input_json_schema(&self) -> Value {
        let mut props = Map::new();
        let mut required = Vec::new();
        for p in &self.params {
            props.insert(p.name.into(), p.to_json_schema());
            if p.required {
                required.push(json!(p.name));
            }
        }
        let mut schema = Map::new();
        schema.insert("type".into(), json!("object"));
        schema.insert("properties".into(), Value::Object(props));
        if !required.is_empty() {
            schema.insert("required".into(), Value::Array(required));
        }
        schema.insert("additionalProperties".into(), json!(false));
        Value::Object(schema)
    }

    pub fn has_required_params(&self) -> bool {
        self.params.iter().any(|p| p.required)
    }

    pub fn format_ts_method(&self) -> String {
        if self.params.is_empty() {
            return format!(
                "  /** {} */\n  function {}(): Promise<{}>;",
                self.description, self.js_method, self.returns_ts
            );
        }
        let fields: Vec<String> = self
            .params
            .iter()
            .map(|p| {
                let opt = if p.required { "" } else { "?" };
                format!("{}{}: {}", p.name, opt, p.ts_type)
            })
            .collect();
        let arg_opt = if self.has_required_params() { "" } else { "?" };
        format!(
            "  /** {} */\n  function {}(args{}: {{ {} }}): Promise<{}>;",
            self.description,
            self.js_method,
            arg_opt,
            fields.join("; "),
            self.returns_ts
        )
    }
}

pub struct Catalog {
    ops: Vec<OperationDef>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}

impl Catalog {
    pub fn new() -> Self {
        Self {
            ops: build_operations(),
        }
    }

    pub fn all(&self) -> &[OperationDef] {
        &self.ops
    }

    pub fn get(&self, name: &str) -> Option<&OperationDef> {
        self.ops.iter().find(|o| o.name == name)
    }

    pub fn get_by_js_method(&self, js_method: &str) -> Option<&OperationDef> {
        self.ops.iter().find(|o| o.js_method == js_method)
    }

    pub fn search(&self, query: &str) -> Vec<&OperationDef> {
        let terms: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        if terms.is_empty() {
            return self.ops.iter().collect();
        }
        self.ops
            .iter()
            .filter(|op| {
                let hay = format!(
                    "{} {} {} {}",
                    op.name, op.js_method, op.category, op.description
                )
                .to_lowercase();
                terms.iter().all(|t| hay.contains(t))
            })
            .collect()
    }

    /// Auto-generate the compact TypeScript `.d.ts` facade from the single-source catalog.
    pub fn generate_dts(&self, query: Option<&str>, offset: usize, limit: Option<usize>) -> String {
        let matches = match query {
            Some(q) if !q.trim().is_empty() => self.search(q),
            _ => self.ops.iter().collect(),
        };
        let sliced: Vec<&OperationDef> = match limit {
            Some(lim) => matches.into_iter().skip(offset).take(lim).collect(),
            None => matches.into_iter().skip(offset).collect(),
        };

        let mut out = String::with_capacity(8192);
        out.push_str("// Auto-generated Revit Bridge Code Mode 2.0 TypeScript Facade\n");
        out.push_str("interface ElementRef { id: string; uniqueId: string }\n");
        out.push_str("interface CaptureMarker { x: number; y: number; z: number; label?: string; color?: string }\n");
        out.push_str("interface BBox3D { min: [number, number, number]; max: [number, number, number] }\n");
        out.push_str("interface SavedToolParam { name: string; description?: string; defaultValue?: string }\n");
        out.push_str("interface IssueItem { id?: string; severity?: string; category?: string; elementIds?: string[] | string; level?: string; levelGrid?: string; title: string; description?: string; status?: string; screenshot?: string }\n");
        out.push_str("interface QueuedJob { sessionId: string; jobId: string; status: string; operation: string; transport?: string }\n\n");
        out.push_str("declare namespace revit {\n");
        out.push_str("  /** Low-level dispatch to any catalog operation by snake_case name. */\n");
        out.push_str("  function call<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T>;\n\n");

        for op in sliced {
            out.push_str(&op.format_ts_method());
            out.push('\n');
        }
        out.push_str("}\n");
        out
    }
}

fn p_session() -> ParamDef {
    ParamDef::req("sessionId", "string", "string", "Exact session UUID from revit_sessions")
}
fn p_request() -> ParamDef {
    ParamDef::opt("requestId", "string", "string", "Optional idempotency UUID")
}
fn p_document() -> ParamDef {
    ParamDef::req("documentId", "string", "string", "Exact document UUID from revit_documents")
}
fn p_workflow() -> ParamDef {
    ParamDef::opt("workflowId", "string", "string", "Optional lease UUID from revit_workflow")
}
fn p_preserve() -> ParamDef {
    ParamDef::opt("preserveElements", "ElementRef[]", "array", "Protected prior element IDs+UniqueIds")
        .with_items("object")
}

fn build_operations() -> Vec<OperationDef> {
    vec![
        // --- Discovery & Sessions ---
        OperationDef {
            name: "revit_installations",
            js_method: "installations",
            title: "List Revit Installations",
            category: "session",
            description: "List installed supported Revit versions and executable paths.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Array<{ year: string; executable: string }>",
            params: vec![],
        },
        OperationDef {
            name: "revit_models",
            js_method: "models",
            title: "Discover RVT Models",
            category: "session",
            description: "Find local .rvt files under workspaceRoot without opening them.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::opt("query", "string", "string", "Case-insensitive path filter"),
                ParamDef::opt("offset", "number", "integer", "Pagination offset (default 0)"),
                ParamDef::opt("limit", "number", "integer", "Max results 1..500 (default 100)"),
                ParamDef::opt("includeBackups", "boolean", "boolean", "Include .0001.rvt backups"),
            ],
        },
        OperationDef {
            name: "revit_launch",
            js_method: "launch",
            title: "Launch Revit Worker",
            category: "session",
            description: "Launch or reuse a Revit version worker process.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("year", "string", "string", "Revit year (e.g. '2024', '2025')"),
                ParamDef::opt("newInstance", "boolean", "boolean", "Force a separate Revit process"),
                ParamDef::opt("minimized", "boolean", "boolean", "Start window minimized"),
            ],
        },
        OperationDef {
            name: "revit_sessions",
            js_method: "sessions",
            title: "List Active Revit Sessions",
            category: "session",
            description: "List available Revit Bridge sessions with liveness and heartbeat info.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Array<Record<string, unknown>>",
            params: vec![ParamDef::opt(
                "includeUnavailable",
                "boolean",
                "boolean",
                "Include dead or stale sessions for diagnostics",
            )],
        },
        OperationDef {
            name: "revit_startup_diagnostics",
            js_method: "startupDiagnostics",
            title: "Startup Diagnostics",
            category: "session",
            description: "Inspect running Revit processes and latest local startup journal.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![ParamDef::req("year", "string", "string", "Revit year")],
        },
        OperationDef {
            name: "revit_documents",
            js_method: "documents",
            title: "List Documents",
            category: "read",
            description: "Queue a read-only list of open documents in a Revit session.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![p_session(), p_request()],
        },
        // --- High-Level Semantic Read & Visual Intelligence (v2.0) ---
        OperationDef {
            name: "revit_model_summary",
            js_method: "modelSummary",
            title: "Model Summary",
            category: "read",
            description: "Instant semantic overview of a document: levels, category counts, views, warnings, and rooms.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_document(),
                ParamDef::opt("includeLevels", "boolean", "boolean", "Include level elevations (default true)"),
                ParamDef::opt("includeCategories", "boolean", "boolean", "Include category element counts (default true)"),
                ParamDef::opt("includeViews", "boolean", "boolean", "Include graphical views/sheets summary (default true)"),
                ParamDef::opt("includeWarnings", "boolean", "boolean", "Include warning count summary (default true)"),
                ParamDef::opt("includeRooms", "boolean", "boolean", "Include room/area summary (default false)"),
            ],
        },
        OperationDef {
            name: "revit_spatial_query",
            js_method: "spatialQuery",
            title: "Spatial Query",
            category: "geometry",
            description: "Query elements by 3D bounding box, proximity radius (mm), level, or room without writing C#.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_document(),
                ParamDef::opt("bbox", "BBox3D", "object", "3D bounding box { min: [x,y,z], max: [x,y,z] } in mm"),
                ParamDef::opt("point", "[number, number, number]", "array", "Center point [x,y,z] in mm").with_items("number"),
                ParamDef::opt("radiusMm", "number", "number", "Search radius in millimeters around point"),
                ParamDef::opt("levelName", "string", "string", "Filter by level name"),
                ParamDef::opt("roomId", "string", "string", "Filter elements inside a specific room ElementId"),
                ParamDef::opt("categories", "string[]", "array", "Optional BuiltInCategory or display category filters").with_items("string"),
                ParamDef::opt("limit", "number", "integer", "Max elements returned (default 200)"),
            ],
        },
        OperationDef {
            name: "revit_capture_view",
            js_method: "captureView",
            title: "Capture View Snapshot",
            category: "visual",
            description: "Export PNG snapshot of a view with optional highlight, dimOthers, autoZoom, 3D markers, and inline MCP image return.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_document(),
                ParamDef::opt("viewId", "string", "string", "Graphical view/sheet ElementId; defaults to active view or {3D}"),
                ParamDef::opt("elementIds", "string[]", "array", "ElementIds to temporarily isolate").with_items("string"),
                ParamDef::opt("highlight", "{ ids: string[]; color?: string; label?: string }[]", "array", "Color-coded element groups to highlight in Navisworks style").with_items("object"),
                ParamDef::opt("dimOthers", "boolean", "boolean", "Ghost/dim non-highlighted model and annotation elements"),
                ParamDef::opt("autoZoom", "boolean", "boolean", "Auto-frame SectionBox/CropBox tightly around highlighted/isolated elements"),
                ParamDef::opt("markers", "boolean", "boolean", "Draw numbered pill badges (#1..#N, max 50) on highlighted elements"),
                ParamDef::opt("showLegend", "boolean", "boolean", "Append Studio legend footer bar below the PNG (defaults true when markers=true)"),
                ParamDef::opt("returnImage", "boolean", "boolean", "Return PNG inline as MCP image content block"),
                ParamDef::opt("pixelSize", "number", "integer", "Output image dimension 320..3840 (default 1280)"),
                ParamDef::opt("path", "string", "string", "Optional .png output path inside workspaceRoot"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Overwrite existing output PNG"),
            ],
        },
        // --- Guarded C# Execution & Inspection ---
        OperationDef {
            name: "revit_query",
            js_method: "query",
            title: "Read-Only C# Query",
            category: "read",
            description: "Run protected read-only C# against an explicit document; accidental writes fail and roll back.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("code", "string", "string", "C# body (variables: uiapp, document, parameters)"),
                ParamDef::opt("parameters", "string[]", "array", "Optional string parameters").with_items("string"),
                p_preserve(),
            ],
        },
        OperationDef {
            name: "revit_execute_code",
            js_method: "executeCode",
            title: "Guarded C# Execute",
            category: "write",
            description: "Run protected C# against a document (transaction, preview, or query). Downgraded to preview in dryRun.",
            mutating: true,
            destructive: true,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("code", "string", "string", "C# body (variables: uiapp, document, parameters)"),
                ParamDef::opt("parameters", "string[]", "array", "Optional string parameters").with_items("string"),
                p_preserve(),
                ParamDef::opt("transactionMode", "'none' | 'query' | 'transaction' | 'preview'", "string", "Execution mode (default 'transaction')")
                    .with_enum(&["none", "query", "transaction", "preview"]),
                ParamDef::opt("warningPolicy", "'rollback' | 'allow_warnings'", "string", "Warning policy (default 'rollback')")
                    .with_enum(&["rollback", "allow_warnings"]),
                ParamDef::opt("warningApproval", "string", "string", "Explicit user authorization text for allow_warnings"),
            ],
        },
        OperationDef {
            name: "revit_api_lookup",
            js_method: "apiLookup",
            title: "Revit API Reflection Lookup",
            category: "read",
            description: "Inspect signatures, overloads, properties and enums from the exact loaded Revit API assemblies.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                ParamDef::req("name", "string", "string", "Type or member name, e.g. 'Wall.Create'"),
                ParamDef::opt("offset", "number", "integer", "Pagination offset"),
                ParamDef::opt("limit", "number", "integer", "Max results 1..100"),
            ],
        },
        OperationDef {
            name: "revit_check_preservation",
            js_method: "checkPreservation",
            title: "Verify Preserved Elements",
            category: "read",
            description: "Verify every supplied element ID and UniqueId still exists unmodified in a document.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_document(),
                ParamDef::req("preserveElements", "ElementRef[]", "array", "Element references to verify").with_items("object"),
            ],
        },
        // --- Document Lifecycle ---
        OperationDef {
            name: "revit_inspect_model",
            js_method: "inspectModel",
            title: "Inspect RVT BasicFileInfo",
            category: "read",
            description: "Read BasicFileInfo (saved year, worksharing) without opening the model. Omit sessionId for instant offline inspection (no Revit required).",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::opt("sessionId", "string", "string", "Optional session UUID for live Revit inspect; omit for instant offline rvt-rs inspection"),
                p_request(),
                ParamDef::req("path", "string", "string", "Path to .rvt/.rfa/.rte/.rft file inside workspaceRoot"),
            ],
        },
        OperationDef {
            name: "revit_new_model",
            js_method: "newModel",
            title: "Create New Background Model",
            category: "lifecycle",
            description: "Create a new unsaved background project in a Revit worker.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                ParamDef::opt("units", "'Metric' | 'Imperial'", "string", "Project units (default 'Metric')")
                    .with_enum(&["Metric", "Imperial"]),
            ],
        },
        OperationDef {
            name: "revit_open_model",
            js_method: "openModel",
            title: "Open RVT Model",
            category: "lifecycle",
            description: "Open an .rvt file from workspaceRoot (supports detached, background, worksets close_all).",
            mutating: false,
            destructive: false,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                ParamDef::req("path", "string", "string", "Path to .rvt inside workspaceRoot"),
                ParamDef::opt("allowUpgrade", "boolean", "boolean", "Explicitly allow Revit version upgrade"),
                ParamDef::opt("mode", "'normal' | 'detached_preserve_worksets' | 'detached_discard_worksets'", "string", "Open mode")
                    .with_enum(&["normal", "detached_preserve_worksets", "detached_discard_worksets"]),
                ParamDef::opt("background", "boolean", "boolean", "Open headless without UI views/VRAM"),
                ParamDef::opt("worksets", "'default' | 'close_all'", "string", "Workset loading strategy")
                    .with_enum(&["default", "close_all"]),
                ParamDef::opt("openDialogPolicy", "'auto' | 'manual'", "string", "Post-open dialog handling")
                    .with_enum(&["auto", "manual"]),
            ],
        },
        OperationDef {
            name: "revit_save_model",
            js_method: "saveModel",
            title: "Save RVT Model",
            category: "lifecycle",
            description: "Explicitly authorized save/SaveAs of a non-workshared RVT inside workspaceRoot.",
            mutating: true,
            destructive: true,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("expectedPath", "string", "string", "Current document path (empty string for unsaved)"),
                ParamDef::opt("path", "string", "string", "Optional SaveAs destination inside workspaceRoot"),
                ParamDef::req("authorizeSave", "true", "boolean", "Must be true to authorize saving"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Allow overwriting existing SaveAs target"),
            ],
        },
        OperationDef {
            name: "revit_export_ifc",
            js_method: "exportIfc",
            title: "Export IFC",
            category: "lifecycle",
            description: "Explicitly authorized native IFC export from a document and 3D view.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("expectedPath", "string", "string", "Current document path"),
                ParamDef::req("path", "string", "string", "Output .ifc path inside workspaceRoot"),
                ParamDef::req("viewId", "string", "string", "3D view ElementId"),
                ParamDef::opt("configurationPath", "string", "string", "Optional Autodesk IFC JSON config path"),
                ParamDef::req("authorizeExport", "true", "boolean", "Must be true to authorize export"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Allow overwriting existing IFC"),
                ParamDef::opt("disableSectionBox", "boolean", "boolean", "Temporarily disable section box for export"),
            ],
        },
        OperationDef {
            name: "revit_close_model",
            js_method: "closeModel",
            title: "Close Background Model",
            category: "lifecycle",
            description: "Close an inactive background document WITHOUT saving.",
            mutating: true,
            destructive: true,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("discardChanges", "true", "boolean", "Must be true to confirm discarding unsaved changes"),
            ],
        },
        // --- Jobs, Queue, Events, Warnings, Workflows ---
        OperationDef {
            name: "revit_job",
            js_method: "job",
            title: "Poll Job Result",
            category: "queue",
            description: "Read durable job state/result (uses Named Pipe instant push when waitMs > 0).",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("jobId", "string", "string", "Job UUID"),
                ParamDef::opt("waitMs", "number", "integer", "Wait up to 0..10000ms for completion"),
            ],
        },
        OperationDef {
            name: "revit_cancel_job",
            js_method: "cancelJob",
            title: "Cancel Pending Job",
            category: "queue",
            description: "Atomically cancel an unclaimed pending job.",
            mutating: true,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("jobId", "string", "string", "Pending job UUID"),
            ],
        },
        OperationDef {
            name: "revit_queue",
            js_method: "queue",
            title: "Inspect Session Queue",
            category: "queue",
            description: "Read queue depth, current phase, and pending jobs from disk without blocking Revit.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![p_session()],
        },
        OperationDef {
            name: "revit_events",
            js_method: "events",
            title: "Read Session Events",
            category: "queue",
            description: "Read captured Revit failure, exception and dialog events from disk.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::opt("afterSequence", "number", "integer", "Return events after sequence number"),
                ParamDef::opt("limit", "number", "integer", "Max events 1..500"),
            ],
        },
        OperationDef {
            name: "revit_warnings",
            js_method: "warnings",
            title: "Document Warnings",
            category: "read",
            description: "Queue warning analysis for an explicit document (grouped GUIDs, severity, element IDs).",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::opt("offset", "number", "integer", "Pagination offset"),
                ParamDef::opt("limit", "number", "integer", "Max groups 1..500"),
            ],
        },
        OperationDef {
            name: "revit_warning_report",
            js_method: "warningReport",
            title: "Captured Warning Report",
            category: "queue",
            description: "Analyze captured failure/dialog events and rollback evidence from disk.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::opt("jobId", "string", "string", "Optional job UUID to correlate rollback evidence"),
                ParamDef::opt("afterSequence", "number", "integer", "Start after event sequence"),
                ParamDef::opt("limit", "number", "integer", "Max events to scan"),
            ],
        },
        OperationDef {
            name: "revit_workflow",
            js_method: "workflow",
            title: "Workflow Lease",
            category: "queue",
            description: "Acquire, renew, or release a multi-step workflow lease on a Revit session.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                ParamDef::req("workflowId", "string", "string", "Workflow UUID"),
                ParamDef::req("action", "'acquire' | 'renew' | 'release'", "string", "Lease action")
                    .with_enum(&["acquire", "renew", "release"]),
                ParamDef::opt("owner", "string", "string", "Lease owner label"),
                ParamDef::opt("ttlSeconds", "number", "integer", "Lease TTL 30..900s"),
            ],
        },
        // --- Durable Batches ---
        OperationDef {
            name: "revit_model_chunks",
            js_method: "modelChunks",
            title: "Durable Chunked Modelling",
            category: "batch",
            description: "Run durable chunked C# modelling across items with preservation checkpoints.",
            mutating: true,
            destructive: true,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                p_document(),
                p_request(),
                ParamDef::req("code", "string", "string", "Per-item C# body"),
                ParamDef::req("items", "string[]", "array", "JSON-encoded item payloads").with_items("string"),
                ParamDef::opt("parameters", "string[]", "array", "Shared string parameters").with_items("string"),
                ParamDef::opt("verifyCode", "string", "string", "Optional protected query verification script"),
                p_preserve(),
                ParamDef::opt("mode", "'transaction' | 'preview'", "string", "Chunk mode (default 'transaction')")
                    .with_enum(&["transaction", "preview"]),
                ParamDef::opt("initialBatchSize", "number", "integer", "Initial chunk size 1..100"),
                ParamDef::opt("maxBatchSize", "number", "integer", "Max chunk size 1..100"),
                ParamDef::opt("targetChunkMs", "number", "integer", "Target duration per chunk (ms)"),
                ParamDef::opt("yieldMs", "number", "integer", "UI yield delay between chunks (ms)"),
            ],
        },
        OperationDef {
            name: "revit_batch_status",
            js_method: "batchStatus",
            title: "Batch Status",
            category: "batch",
            description: "Read durable chunk batch progress and active leaf job from disk.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("batchId", "string", "string", "Batch UUID"),
            ],
        },
        OperationDef {
            name: "revit_batch_results",
            js_method: "batchResults",
            title: "Batch Chunk Results",
            category: "batch",
            description: "Read per-chunk IDs, transaction status and timings from disk.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("batchId", "string", "string", "Batch UUID"),
                ParamDef::opt("offset", "number", "integer", "Chunk offset"),
                ParamDef::opt("limit", "number", "integer", "Max chunks 1..100"),
            ],
        },
        OperationDef {
            name: "revit_batch_checkpoint",
            js_method: "batchCheckpoint",
            title: "Batch Preservation Checkpoint",
            category: "batch",
            description: "Read confirmed batch preservation element references from disk.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("batchId", "string", "string", "Batch UUID"),
                ParamDef::opt("offset", "number", "integer", "Element offset"),
                ParamDef::opt("limit", "number", "integer", "Max elements 1..1000"),
            ],
        },
        OperationDef {
            name: "revit_cancel_batch",
            js_method: "cancelBatch",
            title: "Cancel Batch",
            category: "batch",
            description: "Request cancellation of a durable chunk batch.",
            mutating: true,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                p_session(),
                ParamDef::req("batchId", "string", "string", "Batch UUID"),
            ],
        },
        // --- Security & Governance ---
        OperationDef {
            name: "revit_set_read_only",
            js_method: "setReadOnly",
            title: "Workstation Read-Only Lock",
            category: "security",
            description: "Read or toggle the workstation-wide read-only lock shared with the Revit Ribbon UI.",
            mutating: true,
            destructive: false,
            idempotent: true,
            returns_ts: "{ readOnly: boolean; reason: string | null; updatedUtc: string | null }",
            params: vec![
                ParamDef::opt("enabled", "boolean", "boolean", "Omit to inspect; true enables lock, false disables"),
                ParamDef::opt("reason", "string", "string", "Optional reason string"),
            ],
        },
        OperationDef {
            name: "revit_confirm_status",
            js_method: "confirmStatus",
            title: "Confirm Token Status",
            category: "security",
            description: "Inspect dry-run confirmation token state (valid, expired, used, remaining TTL) without consuming it.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![ParamDef::opt(
                "token",
                "string",
                "string",
                "Optional confirmToken to inspect; omit for summary count",
            )],
        },
        // --- Saved Tools Library ---
        OperationDef {
            name: "revit_save_tool",
            js_method: "saveTool",
            title: "Save Reusable C# Tool",
            category: "tools",
            description: "Save or update a reusable C# procedure in My Tools.",
            mutating: true,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("name", "string", "string", "Tool slug ^[a-z0-9][a-z0-9_-]{1,63}$"),
                ParamDef::opt("title", "string", "string", "Display title"),
                ParamDef::opt("description", "string", "string", "Tool description"),
                ParamDef::req("code", "string", "string", "C# source code"),
                ParamDef::opt("transactionMode", "'query' | 'transaction' | 'preview'", "string", "Default execution mode")
                    .with_enum(&["query", "transaction", "preview"]),
                ParamDef::opt("parameters", "SavedToolParam[]", "array", "Parameter definitions").with_items("object"),
                ParamDef::opt("pack", "string", "string", "Optional pack grouping name"),
                ParamDef::opt("showOnRibbon", "boolean", "boolean", "Show button in Revit Ribbon"),
            ],
        },
        OperationDef {
            name: "revit_list_tools",
            js_method: "listTools",
            title: "List Saved Tools",
            category: "tools",
            description: "List saved C# tools in My Tools library.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::opt("query", "string", "string", "Search filter"),
                ParamDef::opt("pack", "string", "string", "Filter by pack name"),
            ],
        },
        OperationDef {
            name: "revit_get_tool",
            js_method: "getTool",
            title: "Get Saved Tool",
            category: "tools",
            description: "Read full definition and C# source code of a saved tool.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![ParamDef::req("name", "string", "string", "Saved tool name")],
        },
        OperationDef {
            name: "revit_run_tool",
            js_method: "runTool",
            title: "Run Saved Tool",
            category: "tools",
            description: "Run a saved C# tool by name through the guarded execution pipeline.",
            mutating: true,
            destructive: true,
            idempotent: false,
            returns_ts: "QueuedJob",
            params: vec![
                p_session(),
                p_request(),
                p_workflow(),
                p_document(),
                ParamDef::req("name", "string", "string", "Saved tool name"),
                ParamDef::opt("parameters", "string[]", "array", "Runtime parameters").with_items("string"),
                p_preserve(),
                ParamDef::opt("transactionMode", "'query' | 'transaction' | 'preview'", "string", "Override transaction mode")
                    .with_enum(&["query", "transaction", "preview"]),
                ParamDef::opt("warningPolicy", "'rollback' | 'allow_warnings'", "string", "Warning policy")
                    .with_enum(&["rollback", "allow_warnings"]),
                ParamDef::opt("warningApproval", "string", "string", "Explicit warning approval text"),
            ],
        },
        OperationDef {
            name: "revit_delete_tool",
            js_method: "deleteTool",
            title: "Delete Saved Tool",
            category: "tools",
            description: "Delete a saved C# tool by name from My Tools.",
            mutating: true,
            destructive: true,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![ParamDef::req("name", "string", "string", "Saved tool name")],
        },
        OperationDef {
            name: "revit_export_pack",
            js_method: "exportPack",
            title: "Export Tool Pack",
            category: "tools",
            description: "Export saved C# tools to a .mcptools.json team pack inside workspaceRoot.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("packName", "string", "string", "Pack name"),
                ParamDef::opt("description", "string", "string", "Pack description"),
                ParamDef::opt("toolNames", "string[]", "array", "Specific tools to export (empty = all)").with_items("string"),
                ParamDef::req("path", "string", "string", "Destination .mcptools.json path inside workspaceRoot"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Overwrite existing file"),
            ],
        },
        OperationDef {
            name: "revit_import_pack",
            js_method: "importPack",
            title: "Import Tool Pack",
            category: "tools",
            description: "Import a .mcptools.json team tool pack into My Tools without executing code.",
            mutating: true,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("path", "string", "string", "Source .mcptools.json path inside workspaceRoot"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Overwrite existing tools with same name"),
            ],
        },
        // --- Offline RVT Reader (no Revit required) ---
        OperationDef {
            name: "revit_offline_inspect",
            js_method: "offlineInspect",
            title: "Offline RVT Inspect",
            category: "offline",
            description: "Inspect .rvt/.rfa/.rte/.rft metadata, BasicFileInfo, TransmissionData, ProjectInformation, and SHA-256 directly from disk without Revit.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("path", "string", "string", "Path to .rvt/.rfa/.rte/.rft inside workspaceRoot"),
            ],
        },
        OperationDef {
            name: "revit_offline_elements",
            js_method: "offlineElements",
            title: "Offline RVT Elements",
            category: "offline",
            description: "Extract paginated building elements (ifcType, name, elementId, storey, material) and honest diagnostics directly from an .rvt file without Revit.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("path", "string", "string", "Path to .rvt/.rfa/.rte/.rft inside workspaceRoot"),
                ParamDef::opt("ifcType", "string", "string", "Optional case-insensitive IFC type filter (e.g. 'IfcWall')"),
                ParamDef::opt("offset", "number", "integer", "Pagination offset (default 0)"),
                ParamDef::opt("limit", "number", "integer", "Max elements 1..1000 (default 100)"),
            ],
        },
        OperationDef {
            name: "revit_offline_export",
            js_method: "offlineExport",
            title: "Offline RVT Export",
            category: "offline",
            description: "Export an .rvt file offline (no Revit required) to IFC4 (.ifc), 3D glTF (.glb), plan SVG (.svg), or schedule CSV (.csv) inside workspaceRoot.",
            mutating: false,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("path", "string", "string", "Source .rvt/.rfa/.rte/.rft path inside workspaceRoot"),
                ParamDef::req("format", "'ifc' | 'glb' | 'svg' | 'csv'", "string", "Target export format")
                    .with_enum(&["ifc", "glb", "svg", "csv"]),
                ParamDef::req("outputPath", "string", "string", "Destination file path inside workspaceRoot"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Overwrite existing output file (default false)"),
            ],
        },
        // --- SQLite Model Snapshots, SQL Analytics, Diff & Excel Issue Register ---
        OperationDef {
            name: "revit_snapshot_export",
            js_method: "snapshotExport",
            title: "Export Model Snapshot to SQLite",
            category: "analytics",
            description: "Build a queryable local SQLite model snapshot (meta, levels, rooms, elements, warnings) from either a live Revit document (sessionId+documentId) or an offline .rvt file (offlinePath).",
            mutating: false,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::opt("sessionId", "string", "string", "Live Revit session UUID (use with documentId)"),
                ParamDef::opt("documentId", "string", "string", "Live Revit document UUID (use with sessionId)"),
                p_request(),
                ParamDef::opt("offlinePath", "string", "string", "Offline .rvt path inside workspaceRoot (no Revit required)"),
                ParamDef::opt("snapshotName", "string", "string", "Optional human-readable snapshot name"),
                ParamDef::opt("categories", "string[]", "array", "Optional category/IFC type filters").with_items("string"),
                ParamDef::opt("includeParameters", "boolean", "boolean", "Include element parameters JSON (default true)"),
                ParamDef::opt("limit", "number", "integer", "Optional max element count"),
            ],
        },
        OperationDef {
            name: "revit_list_snapshots",
            js_method: "listSnapshots",
            title: "List SQLite Snapshots",
            category: "analytics",
            description: "List all stored SQLite model snapshots with metadata, element counts, warning counts, and file sizes.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![],
        },
        OperationDef {
            name: "revit_sql",
            js_method: "sql",
            title: "Query Snapshot with Read-Only SQL",
            category: "analytics",
            description: "Run read-only SQL (SELECT / WITH / EXPLAIN) against a stored SQLite model snapshot (enforced via SQLITE_OPEN_READ_ONLY + PRAGMA query_only).",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("snapshotId", "string", "string", "Snapshot ID from revit_snapshot_export or revit_list_snapshots"),
                ParamDef::req("query", "string", "string", "Single read-only SQL statement (SELECT, WITH, or EXPLAIN)"),
                ParamDef::opt("limit", "number", "integer", "Max rows returned 1..2000 (default 200)"),
            ],
        },
        OperationDef {
            name: "revit_snapshot_diff",
            js_method: "snapshotDiff",
            title: "Diff Two Model Snapshots",
            category: "analytics",
            description: "Compare two SQLite model snapshots element-by-element to report added, removed, and modified elements with field-level deltas and category breakdown.",
            mutating: false,
            destructive: false,
            idempotent: true,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::req("beforeSnapshotId", "string", "string", "Baseline snapshot ID"),
                ParamDef::req("afterSnapshotId", "string", "string", "Updated snapshot ID"),
                ParamDef::opt("category", "string", "string", "Optional case-insensitive category filter"),
                ParamDef::opt("limit", "number", "integer", "Max items per diff list 1..2000 (default 200)"),
            ],
        },
        OperationDef {
            name: "revit_export_issues",
            js_method: "exportIssues",
            title: "Export BIM Issue Register",
            category: "analytics",
            description: "Export QA/coordination issues to a styled Excel workbook (.xlsx with dark header, freeze pane, autofilter & severity color-coding), CSV (.csv), or JSON (.json) inside workspaceRoot.",
            mutating: false,
            destructive: false,
            idempotent: false,
            returns_ts: "Record<string, unknown>",
            params: vec![
                ParamDef::opt("title", "string", "string", "Optional workbook / register title (default 'BIM Issue Register')"),
                ParamDef::req("issues", "IssueItem[]", "array", "Array of issue objects to export").with_items("object"),
                ParamDef::opt("format", "'xlsx' | 'csv' | 'json'", "string", "Output format (default 'xlsx')")
                    .with_enum(&["xlsx", "csv", "json"]),
                ParamDef::req("path", "string", "string", "Destination file path inside workspaceRoot"),
                ParamDef::opt("overwrite", "boolean", "boolean", "Overwrite existing file (default false)"),
            ],
        },
    ]
}
