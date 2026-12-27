# Revit Bridge

[English](README.md) · [Русский](README.ru.md) · [Roadmap & Research](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Third-Party Notices](THIRD_PARTY.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Release](https://img.shields.io/badge/Release-v1.1.0-171717.svg)](https://github.com/nikolaikrasilnikov/Revit-Bridge/releases/tag/v1.1.0)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20%2B%20rvt--rs-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

Connect AI coding agents to Autodesk Revit (**2021–2027**: `net48` / `net8.0-windows` / `net10.0-windows`) — **and inspect `.rvt` files offline without launching Revit** — through a **zero-dependency native Rust MCP server** with an embedded **QuickJS isolate (`Code Mode 2.0`)**, built-in **`rvt-rs`** offline `.rvt` engine, **on-demand SQLite / Model Diff / Excel QC Issue Register**, **Win32 Named Pipe (`pipe/1`)**, and a **Roslyn-sandboxed C# Revit add-in**.

> **Zero external runtimes on the user's machine:** no Node.js, no Python, no `.NET SDK`, no Excel required. Single MSI installer (`PerUser` & `PerMachine` for Intune/SCCM), **0 telemetry**, 100% local by default (`stdio` + optional `--http` with Bearer auth), **MIT License**.

![Revit Bridge Architecture](docs/architecture/revit-bridge-en.svg)

---

## What's New in `v1.1.0`

- **Built-in Offline `.rvt` / `.rfa` Reader (`rvt-rs`, Apache-2.0, zero unsafe Rust):** `revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export` (**IFC4 / glTF / SVG / CSV**), plus automatic offline fallback in `revit_inspect_model` when `sessionId` is omitted — inspect a 93 MB Revit 2025 model in **~1.45 s** without opening Revit.
- **On-Demand SQLite Snapshots + `revit.sql` + Model Diff + Excel Issue Register:** capture read-only point-in-time snapshots (`revit_snapshot_export` from live Revit or offline `.rvt` — **no always-on background sync**, zero Worksharing cache drift), query with strictly read-only `revit_sql`, compare revisions by `UniqueId` (`revit_snapshot_diff`), and export formatted **`.xlsx` QC Issue Registers** (`revit_export_issues` with dark header, autofilter, color-coded severities; plus OWASP-safe `.csv` and `.json`).
- **Opt-In Streamable HTTP + Bearer Auth:** `revit-bridge serve --http 127.0.0.1:8787 [--token <secret>]` with constant-time Bearer validation and anti-DNS-rebinding `Origin` check (local `stdio` with zero listening ports remains the default).
- **MCP Elicitation (`2025-11-25`) Progressive Enhancement:** detects `clientCapabilities.elicitation` on `initialize` and emits structured confirmation schemas alongside single-use SHA-256 `confirmToken`.
- **Manual Opt-In Update Check:** `revit-bridge check-update` and `revit-bridge doctor --check-update` (never runs in background during `serve` — 0 telemetry preserved).
- **Safe Unattended Open (`background: true`, `minimized: true`, `worksets: "close_all"`, `openDialogPolicy: "auto"`):** launches Revit minimized without stealing focus, opens models headless without UI/VRAM overhead, sets `IgnoreExtensibleStorageSchemaConflict = true`, automatically dismisses allowlisted non-destructive open/upgrade warnings while never auto-dismissing errors or unknown dialogs, and returns structured `openDiagnostics`.

---

## Why Revit Bridge Is Built Differently

Most Revit MCP servers fall into one of two traps: either they dump **50–80 flat CRUD tools** into the LLM context (wasting thousands of tokens and breaking on multi-step engineering logic), or they expose an **unrestricted C# `execute_code` endpoint** on top of Node.js/Python with no filesystem/network sandbox and no structured 3D spatial layer.

**Revit Bridge takes a fundamentally different architecture built on five engineering decisions:**

1. **Code Mode 2.0 instead of 60 flat tools (Cloudflare-style orchestration for BIM):** The agent sees just **2 primary MCP tools** (`revit_tools`, `revit_code_mode`) plus a compact auto-generated TypeScript `.d.ts` contract over **48 operations** (~70% fewer tokens than raw JSON Schema). Loops, filtering 2,000 BIM elements, and aggregation execute **locally inside the JS sandbox** — only the concise summary enters the LLM context.
2. **Why JavaScript for AI orchestration:** JavaScript/TypeScript is the #1 best-represented language across modern LLM training corpora (Claude, Gemini, GPT). Models write loops, `async/await`, and JSON transformations in JS with dramatically fewer errors than chaining 15 sequential raw MCP tool calls.
3. **Why Rust + Embedded QuickJS + `rvt-rs` instead of Node.js, Python, or 100% C#:**
   - **Over Node.js / Python:** end users never install Node.js 22+ or Python environments; eliminates `node:vm` (officially not a security boundary) and 245 ms cold starts.
   - **Over 100% C# for the MCP host:** we built and benchmarked all stacks head-to-head on Windows x64 (table below). **Rust + QuickJS** delivered **~5 ms cold start** (20–46× faster than C#/Node), **~5 MB RAM** (10–16× lower), zero GC pauses on `p95`, a hard `32 MiB` allocator cap, and native zero-dependency embedding of **`rvt-rs`** (offline `.rvt` parsing), **bundled SQLite**, and **native `.xlsx` generation** inside a single `14.1 MB` `.exe` (with the core runtime at just `1.48 MB`).
   - **Why C# stays inside Revit:** Revit API runs in-process inside `Revit.exe` on `.NET` (`net48` / `net8` / `net10`). Each language owns what it does best: **Rust** = instant MCP/QuickJS/offline-`.rvt`/SQLite/Excel orchestrator; **C#** = native Revit API executor with `Roslyn Security Sandbox` and `ExecutionGuard`.
4. **3-Level 3D Spatial Understanding in Millimeters (for the LLM) + Annotated Engineering Captures (for Humans):** instead of internal Revit feet or raw meshes, agents inspect levels, grids, rooms, and compact primitives in **mm**, and produce Navisworks/Solibri-style visual proof (`highlight` + `dimOthers` + `autoZoom` + `#1..#N` + built-in Studio Legend Footer).
5. **On-Demand Snapshots Instead of Always-On Background SQLite Sync:** background database sync inevitably drifts from live Worksharing models. Explicit `revit_snapshot_export` captures an exact, reproducible baseline for `revit_sql`, `revit_snapshot_diff`, and `.xlsx` QC registers.

---

## Component-by-Component Architecture Breakdown

### Zone 1 — AI Client (`11 supported clients`)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **AI Agent** | Claude Desktop / Code, Cursor, Codex CLI, VS Code Copilot, Windsurf, Cline, Roo Code, Antigravity, OpenCode, Zed. | Plans the engineering workflow, discovers typed `.d.ts` operations, writes concise JS orchestration scripts, and verifies outcomes. |
| **MCP 2025-11-25** | Local `stdio` (or opt-in Streamable HTTP + Bearer) JSON-RPC 2.0 with **Tool Annotations**, **Elicitation**, and **MCP Resources** (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`). | Standardized client integration: hosts automatically distinguish read-only actions from writes, support native confirmation dialogs where available, and read schemas/policies directly. |
| **Skills & Team Packs** *(optional)* | Agent skill instructions (`SKILL.md`) and shareable `.mcptools.json` C# team packs. | Encodes firm-specific BIM standards and lets teams share audited, reusable Revit tools across engineers. |

### Zone 2 — Local Rust MCP Server (`revit-bridge.exe`, 0 external deps)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **Code Mode 2.0** *(core isolation boundary)* | Embedded **QuickJS (`rquickjs`)** isolate + auto-generated `.d.ts` facade over **48 operations**. | Cuts ~70% of schema tokens, replaces 10–20 LLM round-trips with one local script, and enforces true isolation: zero OS/FS/Net APIs, strict `32 MiB` RAM cap, `1 MiB` stack, and wall-clock interrupt handler. |
| **Dry-Run → Confirm → Commit** | `revit_code_mode({ code, dryRun: true })` + single-use SHA-256 `confirmToken` (5m TTL) + MCP Elicitation schema. | Removes the fear of letting AI touch live BIM models: `dryRun` downgrades writes to `preview` (rolled back in Revit), returns a structured diff, and commits only with a token bound to the exact script & args. |
| **Offline RVT (`rvt-rs`)** | Pure-Rust, `#![forbid(unsafe_code)]` `.rvt`/`.rfa` parser & exporter (`revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export`). | Inspects file versions, worksharing, metadata, elements, and exports IFC4/glTF/SVG/CSV **without opening Revit** — ideal for batch audits, triage, and CI checks. |
| **SQLite & Excel** | Bundled `rusqlite` + `rust_xlsxwriter` (`revit_snapshot_export`, `revit_sql`, `revit_snapshot_diff`, `revit_export_issues`). | Runs instant read-only SQL analytics, compares model revisions by `UniqueId`, and delivers styled **`.xlsx` QC Issue Registers** directly to architects, PMs, and clients. |
| **Security & Policy** | Windows Registry GPO (`HKLM\Software\Policies\RevitBridge`), **Path Redaction** (`%USERPROFILE%` → `<USERPROFILE>`), `Read-Only` lock, **0 telemetry**. | Enterprise governance: IT/BIM admins can lock write/C# execution via GPO/Intune, and user profile paths never leak to cloud LLM providers. |
| **Transport & Queue** | Native **Win32 Named Pipe (`pipe/1`, `0.1 ms`)** + durable on-disk queue fallback (`pending / claims / results`). | Instant wakeup and sub-millisecond IPC when Revit is idle; durable job recovery if Revit UI is blocked by a modal dialog or restarts. |

### Zone 3 — Autodesk Revit (`2021–2027 · net48 / net8 / net10`)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **Roslyn Security Sandbox** *(core isolation boundary)* | Static `ScriptSecurityAnalyzer.cs` walking Roslyn `SemanticModel` **before** `Emit()` on every C# script. | Closes the #1 security hole of C# Revit MCPs: blocks `System.IO`, `System.Net`, `Process`, dynamic `Reflection`/assembly loading, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, and `stackalloc` (**27/27 automated tests**). |
| **ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` AST protection wrapper. | Collapses edits into **1 Undo** (`TransactionGroup.Assimilate`), blocks accidental C# `Save/Sync/Close/Export`, reverts edits in adjacent open documents, guards up to **20,000 `preserveElements`**, rolls back on warnings unless authorized, and enforces `WorkflowLease`. |
| **Spatial 3D (mm)** | `SpatialContext.cs` — Level 1 (`revit_model_summary`) and Level 2 (`revit_spatial_query`). | Converts Revit internal feet to **millimeters & m²**, builds `Levels → Grids → Rooms → Elements` topology, computes `nearestGrid` (`"3/E"`), and includes language-neutral `builtInCategory` (`OST_Walls`) for non-English Revit installs. |
| **Annotated Capture** | `AnnotatedCapture.cs` — Level 3 (`revit_capture_view` v2) inside an always-rolled-back transaction. | Produces human-ready visual proof: color-coded `highlight` groups, halftoned background & 2D annotations (`dimOthers`), tight `autoZoom` (`SectionBox`/`CropBox` + `AnnotationCropActive`), calibrated `#1..#N` badges, and a **Studio Legend Footer**. Costs **0 LLM tokens** when `returnImage: false`. |
| **On-Demand Snapshot** | `SnapshotExporter.cs` (`snapshot_export`) — pure read-only, zero transactions. | Streams normalized `levels`, `rooms`, `elements` (in mm/m²/m³), and `warnings` to JSON for instant Rust SQLite ingestion — zero Worksharing locks, zero stale background caches. |
| **Revit Model (RVT)** | Live Revit document + native **Revit Bridge Studio UI** (Ribbon tab, `My Tools`, 1-click `Read-Only` lock, Light/Dark themes). | Operates directly on the live BIM database; proven AI-authored C# procedures can be promoted to `My Tools` and run from the Ribbon without AI. |
| **Feedback Loop** *(bottom dashed path)* | Returns compact millimeter primitives, SQLite/Diff/XLSX results, PNG + `#1..#N` legend, diff reports, and job receipts. | Closes the read → verify → refine loop while keeping raw model noise out of the LLM context window. |

---

## How It Works (4 Core Cycles)

![Revit Bridge Core Working Cycles](docs/architecture/revit-bridge-cycles-en.svg)

1. **3D Understanding Loop (Read · Low Token):** `.d.ts` discovery → `model_summary` (millimeter Scene Graph in ~500–1,500 tokens) → `spatial_query` (local millimeter slice by room/grid/radius) → `capture_view` (`highlight` + `#1..#N` + Studio Legend for visual check or human reporting).
2. **Safe Mutation Loop (Write · 1 Undo):** `revit_code_mode(dryRun: true)` → `Roslyn Sandbox` + `preview` rollback → diff + single-use `confirmToken` (5m) / Elicitation → approval → atomic `Commit` as **1 Undo**.
3. **Durable Modeling Loop (Batch Chunks):** `revit_model_chunks` → adaptive ~500 ms slices (Revit UI stays responsive) → 20,000 `ID+UniqueId` preservation + warning rollback → checkpoint & independent `verifyCode` verification.
4. **Offline & Analytics Loop (Zero-Revit / On-Demand SQLite):** `rvt-rs` offline `.rvt` inspection or live `snapshot_export` → indexed `.sqlite` (zero bg sync drift) → read-only `revit_sql` & `revit_snapshot_diff` (v1 vs v2) → styled `.xlsx` QC Issue Register paired with Annotated Capture screenshots.

---

## Empirical Benchmark: Why Rust + QuickJS Won

We built working prototypes across all three stacks (Node.js 24, .NET 8 + Jint, Rust + Boa, and production Rust + QuickJS) and benchmarked them identically on Windows x64 ([full methodology & charts](docs/BENCHMARK.md)):

| Stack | Footprint | Cold Start (median / p95) | RAM (Idle → Peak) | Code Mode (5 calls) | 2,000 BIM Els in JS (med / p95) | Named Pipe (30 calls) | Torture: `while(true)` | Torture: Memory Bomb |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Node.js 24** (`server.mjs` + `node:vm`) | 105.1 MB (`node.exe` + `node_modules`) | 244.9 / 249.0 ms | 73.9 MB | 22.06 ms | 22.1 / 23.7 ms | 35.36 ms (`1.18 ms/call`) | 412 ms (timeout) | 76 ms (V8 OOM) |
| **C# .NET 8 Full + Jint** (single-file) | 33.9 MB (1 `.exe`) | 102.2 / 105.3 ms | 51.0 → 94.5 MB | 0.43 ms | 12.5 / 44.4 ms | 4.49 ms (`0.15 ms/call`) | 37 ms (stmt cap) | 14 ms (`32 MiB` cap) |
| **C# .NET 8 Trimmed + Jint** (single-file) | 11.2 MB (1 `.exe`) | 173.7 / 179.7 ms | 28.9 → 58.6 MB | 0.44 ms | 16.6 / 46.2 ms | 5.62 ms (`0.19 ms/call`) | 40 ms (stmt cap) | 15 ms (`32 MiB` cap) |
| **Rust 1.100 + Boa JS** (prototype) | 7.6 MB (1 `.exe`) | 3.4 / 4.9 ms | 5.2 → 8.8 MB | 0.66 ms | 7.0 / 7.5 ms | 2.94 ms (`0.10 ms/call`) | 3 ms (loop cap) | 1,506 ms (timeout only*) |
| **Rust + QuickJS (`v1.0` core)** | **`1.48 MB`** (1 `.exe`, 0 deps) | **`5.3 / 8.1 ms`** (46× faster) | **`4.9 → 5.8 MB`** | **`~0.7 ms`** | **`0.77 ms`** (JS aggregation) | **`~2.9 ms`** (`0.10 ms/call`) | **`250 ms`** (exact `timeoutMs`) | **`35 ms`** (`32 MiB` cap, survives) |
| **Rust + QuickJS + `rvt-rs` + SQLite + Excel (`v1.1` full)** | **`14.1 MB`** (1 `.exe`, 0 deps) | **`~6 ms`** | **`~5–6 MB`** idle | **`~0.7 ms`** | **`0.77 ms`** | **`~2.9 ms`** (`0.10 ms/call`) | **`250 ms`** (exact `timeoutMs`) | **`35 ms`** (`32 MiB` cap, survives) |

*\*Even with an entire offline `.rvt` parser/IFC4 exporter (`rvt-rs`), bundled SQLite, native `.xlsx` generator, and QuickJS VM compiled into one static binary, `v1.1` stays **7.5× smaller than Node.js** and **2.4× smaller than a full .NET 8 single-file executable** (and builds down to a compact core with `--no-default-features`).*

---

## Install (Single MSI — Zero Dependencies)

Download the MSI from [GitHub Releases](https://github.com/nikolaikrasilnikov/Revit-Bridge/releases/latest) (bundles `revit-bridge.exe` + compiled add-ins for **Revit 2021–2027**):

- **Individual Workstation (`PerUser`, no admin required):**
  Run `RevitBridge-v1.1.0-x64-PerUser.msi` — installs to `%LocalAppData%\RevitBridge`, adds `revit-bridge` to User `PATH`, and registers manifests in `%AppData%\Autodesk\Revit\Addins\<year>`.
- **Enterprise / Intune / SCCM (`PerMachine`, silent deploy):**
  ```powershell
  msiexec /i RevitBridge-v1.1.0-x64-PerMachine.msi /qn
  ```
  Installs to `%ProgramFiles%\RevitBridge`, adds `revit-bridge` to Machine `PATH`, and registers manifests in `%ProgramData%\Autodesk\Revit\Addins\<year>`.

### Connect Your AI Client (11 Supported Clients) & CLI Utilities

```powershell
revit-bridge doctor
revit-bridge clients list
revit-bridge clients connect claude-code

# Optional: manual read-only update check (never runs automatically in background)
revit-bridge check-update

# Optional: opt-in Streamable HTTP transport with Bearer auth (default is pure stdio)
revit-bridge serve --http 127.0.0.1:8787 --token my-secret-token
```

Supported clients (`--toolset code` default, or `--toolset full`):
`claude-desktop` · `claude-code` · `codex` · `cursor` · `vscode` · `windsurf` · `cline` · `roo-code` · `antigravity` · `opencode` · `zed` (atomic config updates with automatic `.bak` backups).

---

## Code Mode 2.0 Example (Live + Offline + Excel QC)

![Revit Bridge Code Mode 2.0](docs/architecture/revit-bridge-code-mode-en.svg)

```javascript
// 1. Inspect a 93 MB .rvt file offline without launching Revit
const info = await revit.offlineInspect({ path: "Models/Snowdon.rvt" });

// 2. Or snapshot a live Revit model into SQLite, query, and export a styled Excel QC register
const snap = await revit.snapshotExport({ offlinePath: "Models/Snowdon.rvt", snapshotName: "v2" });
const missingMarks = await revit.sql({
  snapshotId: snap.snapshotId,
  query: "SELECT id, category, level FROM elements WHERE type_name IS NULL LIMIT 50"
});
await revit.exportIssues({
  path: "Reports/qc-issues.xlsx",
  format: "xlsx",
  issues: missingMarks.rows.map((r, i) => ({
    id: `QC-${i + 1}`,
    severity: "Medium",
    category: r.category,
    elementIds: [r.id],
    level: r.level,
    title: "Missing Type Name",
    description: "Element has empty type assignment"
  }))
});
return { version: info.revitVersion, issuesFound: missingMarks.rowCount };
```

---

## 7-Layer Defense-in-Depth Security

| Layer | Mechanism | Enforcement |
|---|---|---|
| **1. JS Isolate** | Embedded `rquickjs` (QuickJS) | Zero OS/FS/Net globals; `32 MiB` RAM cap; `1 MiB` stack; wall-clock interrupt handler |
| **2. Roslyn Security Sandbox** | `ScriptSecurityAnalyzer.cs` (`SemanticModel`) | Blocks `System.IO`, `System.Net`, `Process`, dynamic `Reflection`, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, `stackalloc` before emit (**27/27 tests**) |
| **3. Script-Level Dry-Run** | `dryRun: true` + `confirmToken` + Elicitation | Downgrades writes to `preview`, binds SHA-256 token to exact script + args (5m TTL, single-use) |
| **4. ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` | **1 Undo** (`TransactionGroup.Assimilate`), cross-doc rollback, `preserveElements` (20,000 IDs), automatic warning rollback, `WorkflowLease`, blocks C# `Save/Sync/Close/Export` |
| **5. Enterprise Policy (GPO)** | `HKLM\Software\Policies\RevitBridge` | Centrally control `ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp` (HKLM-only), `RedactPaths` |
| **6. Privacy & Read-Only Guards** | Path Redaction + Ribbon Lock + Read-Only SQL | Replaces `%USERPROFILE%` with `<USERPROFILE>`, 1-click Ribbon `Read-Only` lock, `SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only=ON`, **0 telemetry** |
| **7. Protocol & Transport Safety** | MCP 2025-11-25 Annotations + HTTP Auth | Explicit `readOnlyHint`/`destructiveHint`, pure `stdio` default, constant-time Bearer & localhost `Origin` guard on opt-in `--http` |

---

## Build & Verify from Source

Requirements: Windows x64, Rust 1.85+ (MSVC Build Tools), .NET 8 & .NET 10 SDKs, WiX Toolset v5.0.2 (for MSI).

```powershell
# 1. Rust MCP tests (18/18) & release build
cargo test --workspace
cargo build --release --bin revit-bridge

# 2. C# Roslyn Security Sandbox & OpenDialogPolicy tests (34/34)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release

# 3. Build Revit add-ins (2021-2027) & both PerUser / PerMachine MSIs
.\installer\build-msi.ps1 -Version "1.1.0"

# 4. Regenerate bilingual architecture SVGs (Python 3 stdlib only)
python .\tools\build_architecture.py
```

---

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md)
- [Empirical Benchmark: Rust vs C# vs Node.js](docs/BENCHMARK.md)
- [3-Level 3D Spatial Understanding & Annotated Capture](docs/SPATIAL_3D.md)
- [7-Layer Security Model](docs/SECURITY.md)
- [Roadmap, Competitor Audit & Feature Decisions (RU)](ROADMAP.md)
- [Changelog](CHANGELOG.md) · [Release Notes v1.1.0](RELEASE_NOTES.md) · [Third-Party Notices](THIRD_PARTY.md) · [MIT License](LICENSE)
