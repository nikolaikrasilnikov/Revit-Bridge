# Revit Bridge

[English](README.md) · [Русский](README.ru.md) · [Roadmap & Research](ROADMAP.md) · [Changelog](CHANGELOG.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Release](https://img.shields.io/badge/Release-v1.0.0-171717.svg)](RELEASE_NOTES.md)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20(1.48%20MB)-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

Connect AI coding agents to Autodesk Revit (**2021–2027**: `net48` / `net8.0-windows` / `net10.0-windows`) through a **1.48 MB zero-dependency native Rust MCP server** with an embedded **QuickJS isolate (`Code Mode 2.0`)**, **Win32 Named Pipe (`pipe/1`)**, and a **Roslyn-sandboxed C# Revit add-in**.

> **Zero external runtimes on the user's machine:** no Node.js, no Python, no `.NET SDK`. Single MSI installer (`PerUser` & `PerMachine` for Intune/SCCM), **0 telemetry**, 100% local, **MIT License**.

![Revit Bridge Architecture](docs/architecture/revit-bridge-en.svg)

---

## Why Revit Bridge Is Built Differently

Most Revit MCP servers fall into one of two traps: either they dump **50–80 flat CRUD tools** into the LLM context (wasting thousands of tokens and breaking on multi-step engineering logic), or they expose an **unrestricted C# `execute_code` endpoint** on top of Node.js/Python with no filesystem/network sandbox and no structured 3D spatial layer.

**Revit Bridge takes a fundamentally different architecture built on four engineering decisions:**

1. **Code Mode 2.0 instead of 60 flat tools (Cloudflare-style orchestration for BIM):** The agent sees just **2 primary MCP tools** (`revit_tools`, `revit_code_mode`) plus a compact auto-generated TypeScript `.d.ts` contract (~70% fewer tokens than raw JSON Schema). Loops, filtering 2,000 BIM elements, and aggregation execute **locally inside the JS sandbox** — only the concise summary enters the LLM context.
2. **Why JavaScript for AI orchestration:** JavaScript/TypeScript is the #1 best-represented language across modern LLM training corpora (Claude, Gemini, GPT). Models write loops, `async/await`, and JSON transformations in JS with dramatically fewer errors than chaining 15 sequential raw MCP tool calls.
3. **Why Rust + Embedded QuickJS instead of Node.js, Python, or 100% C#:**
   - **Over Node.js / Python:** end users never install Node.js 22+ or Python environments; eliminates `node:vm` (officially not a security boundary) and 245 ms cold starts.
   - **Over 100% C# for the MCP host:** we built and benchmarked both stacks head-to-head on Windows x64 (table below). **Rust + QuickJS** delivered a **7–23× smaller binary** (`1.48 MB` vs `11–34 MB`), **20× faster cold start** (`5.3 ms` vs `102–174 ms`), **10–16× lower RAM** (`4.9–5.8 MB` vs `58–95 MB`), zero GC pauses on `p95`, a hard `32 MiB` allocator cap, and a direct path to future zero-Revit offline `.rvt` inspection via Rust (`rvt`).
   - **Why C# stays inside Revit:** Revit API runs in-process inside `Revit.exe` on `.NET` (`net48` / `net8` / `net10`). Each language owns what it does best: **Rust** = ultra-light, instant MCP/QuickJS/IPC orchestrator; **C#** = native Revit API executor with `Roslyn Security Sandbox` and `ExecutionGuard`.
4. **3-Level 3D Spatial Understanding in Millimeters (for the LLM) + Annotated Engineering Captures (for Humans):** instead of internal Revit feet or raw meshes, agents inspect levels, grids, rooms, and compact primitives in **mm**, and produce Navisworks/Solibri-style visual proof (`highlight` + `dimOthers` + `autoZoom` + `#1..#N` + built-in Studio Legend Footer).

---

## Component-by-Component Architecture Breakdown

### Zone 1 — AI Client (`11 supported clients`)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **AI Agent** | Claude Desktop / Code, Cursor, Codex CLI, VS Code Copilot, Windsurf, Cline, Roo Code, Antigravity, OpenCode, Zed. | Plans the engineering workflow, discovers typed `.d.ts` operations, writes concise JS orchestration scripts, and verifies outcomes. |
| **MCP 2025-11-25** | Local `stdio` JSON-RPC 2.0 with **Tool Annotations** (`readOnlyHint`, `destructiveHint`) and **MCP Resources** (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`). | Standardized client integration: hosts automatically distinguish safe read-only actions from writes and read schemas/policies directly. |
| **Skills & Team Packs** *(optional)* | Agent skill instructions (`SKILL.md`) and shareable `.mcptools.json` C# team packs. | Encodes firm-specific BIM standards and lets teams share audited, reusable Revit tools across engineers. |

### Zone 2 — Local Rust MCP Server (`revit-bridge.exe`, `1.48 MB`, 0 deps)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **Code Mode 2.0** *(core isolation boundary)* | Embedded **QuickJS (`rquickjs`)** isolate + auto-generated `.d.ts` facade over **40 operations** (`revit.modelSummary()`, `revit.spatialQuery()`, `revit.captureView()`, `revit.query()`, etc.). | Cuts ~70% of schema tokens, replaces 10–20 LLM round-trips with one local script, and enforces true isolation: zero OS/FS/Net APIs, strict `32 MiB` RAM cap, `1 MiB` stack, and wall-clock interrupt handler. |
| **Dry-Run → Confirm → Commit** | `revit_code_mode({ code, dryRun: true })` + single-use SHA-256 `confirmToken` store (5-minute TTL). | Removes the fear of letting AI touch live BIM models: `dryRun` downgrades writes to `preview` (rolled back in Revit), returns a structured diff, and commits only with a token bound to the exact script & args. |
| **Security & Policy** | Windows Registry GPO (`HKLM\Software\Policies\RevitBridge`), **Path Redaction** (`%USERPROFILE%` → `<USERPROFILE>`), `Read-Only` lock, **0 telemetry**. | Enterprise governance: IT/BIM admins can lock write/C# execution via GPO/Intune, and user profile paths never leak to cloud LLM providers. |
| **Transport & Queue** | Native **Win32 Named Pipe (`pipe/1`, `0.1 ms`)** + durable on-disk queue fallback (`pending / claims / results`). | Instant wakeup and sub-millisecond IPC when Revit is idle; durable job recovery if Revit UI is blocked by a modal dialog or restarts. |

### Zone 3 — Autodesk Revit (`2021–2027 · net48 / net8 / net10`)

| Diagram Block | What It Is | Why It Exists & Problem Solved |
|---|---|---|
| **Roslyn Security Sandbox** *(core isolation boundary)* | Static `ScriptSecurityAnalyzer.cs` walking Roslyn `SemanticModel` **before** `Emit()` on every C# script. | Closes the #1 security hole of C# Revit MCPs: blocks `System.IO`, `System.Net`, `Process`, dynamic `Reflection`/assembly loading, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, and `stackalloc` (**27/27 automated tests**). |
| **ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` AST protection wrapper. | Collapses edits into **1 Undo** (`TransactionGroup.Assimilate`), blocks accidental C# `Save/Sync/Close/Export`, reverts edits in adjacent open documents, guards up to **20,000 `preserveElements`**, rolls back on warnings unless authorized, and enforces `WorkflowLease`. |
| **Spatial 3D (mm)** | `SpatialContext.cs` — Level 1 (`revit_model_summary`) and Level 2 (`revit_spatial_query`). | Converts Revit internal feet to **millimeters & m²**, builds `Levels → Grids → Rooms → Elements` topology, computes `nearestGrid` (`"3/E"`), and includes language-neutral `builtInCategory` (`OST_Walls`) for non-English Revit installs. |
| **Annotated Capture** | `AnnotatedCapture.cs` — Level 3 (`revit_capture_view` v2) inside an always-rolled-back transaction. | Produces human-ready visual proof: color-coded `highlight` groups, halftoned background & 2D annotations (`dimOthers`), tight `autoZoom` (`SectionBox`/`CropBox` + `AnnotationCropActive`), calibrated `#1..#N` badges, and a **Studio Legend Footer**. Costs **0 LLM tokens** when `returnImage: false`. |
| **Revit Model (RVT)** | Live Revit document + native **Revit Bridge Studio UI** (Ribbon tab, `My Tools`, 1-click `Read-Only` lock, Light/Dark themes). | Operates directly on the live BIM database; proven AI-authored C# procedures can be promoted to `My Tools` and run from the Ribbon without AI. |
| **Feedback Loop** *(bottom dashed path)* | Returns compact millimeter primitives, PNG + `#1..#N` legend, diff reports, and job receipts to the MCP client. | Closes the read → verify → refine loop while keeping raw model noise out of the LLM context window. |

---

## How It Works (3 Core Cycles)

![Revit Bridge Core Working Cycles](docs/architecture/revit-bridge-cycles-en.svg)

1. **3D Understanding Loop (Read · Low Token):** `.d.ts` discovery → `model_summary` (millimeter Scene Graph in ~500–1,500 tokens) → `spatial_query` (local millimeter slice by room/grid/radius) → `capture_view` (`highlight` + `#1..#N` + Studio Legend for visual check or human reporting).
2. **Safe Mutation Loop (Write · 1 Undo):** `revit_code_mode(dryRun: true)` → `Roslyn Sandbox` + `preview` rollback → diff + single-use `confirmToken` (5m) → approval → atomic `Commit` as **1 Undo**.
3. **Durable Modeling Loop (Batch Chunks):** `revit_model_chunks` → adaptive ~500 ms slices (Revit UI stays responsive) → 20,000 `ID+UniqueId` preservation + warning rollback → checkpoint & independent `verifyCode` verification.

---

## Empirical Benchmark: Why Rust + QuickJS Won

We built working prototypes across all three stacks (Node.js 24, .NET 8 + Jint, Rust + Boa, and production Rust + QuickJS) and benchmarked them identically on Windows x64 ([full methodology & charts](docs/BENCHMARK.md)):

| Stack | Footprint | Cold Start (median / p95) | RAM (Idle → Peak) | Code Mode (5 calls) | 2,000 BIM Els in JS (med / p95) | Named Pipe (30 calls) | Torture: `while(true)` | Torture: Memory Bomb |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Node.js 24** (`server.mjs` + `node:vm`) | 105.1 MB (`node.exe` + `node_modules`) | 244.9 / 249.0 ms | 73.9 MB | 22.06 ms | 22.1 / 23.7 ms | 35.36 ms (`1.18 ms/call`) | 412 ms (timeout) | 76 ms (V8 OOM) |
| **C# .NET 8 Full + Jint** (single-file) | 33.9 MB (1 `.exe`) | 102.2 / 105.3 ms | 51.0 → 94.5 MB | 0.43 ms | 12.5 / 44.4 ms | 4.49 ms (`0.15 ms/call`) | 37 ms (stmt cap) | 14 ms (`32 MiB` cap) |
| **C# .NET 8 Trimmed + Jint** (single-file) | 11.2 MB (1 `.exe`) | 173.7 / 179.7 ms | 28.9 → 58.6 MB | 0.44 ms | 16.6 / 46.2 ms | 5.62 ms (`0.19 ms/call`) | 40 ms (stmt cap) | 15 ms (`32 MiB` cap) |
| **Rust 1.100 + Boa JS** (prototype) | 7.6 MB (1 `.exe`) | 3.4 / 4.9 ms | 5.2 → 8.8 MB | 0.66 ms | 7.0 / 7.5 ms | 2.94 ms (`0.10 ms/call`) | 3 ms (loop cap) | 1,506 ms (timeout only*) |
| **Rust + QuickJS (`revit-bridge.exe`, prod)** | **`1.48 MB`** (1 `.exe`, 0 deps) | **`5.3 / 8.1 ms`** (46× faster) | **`4.9 → 5.8 MB`** | **`~0.7 ms`** | **`0.77 ms`** (JS aggregation) | **`~2.9 ms`** (`0.10 ms/call`) | **`250 ms`** (interrupt at exact `timeoutMs`) | **`35 ms`** (`32 MiB` QuickJS cap, survives) |

*\*The Memory Bomb stress test is exactly why production switched from `boa_engine` to **`rquickjs` (QuickJS)**: it preserved ~5 ms cold start and ~5 MB RAM, shrank the binary from `7.6 MB` down to **`1.48 MB`**, and added a hard allocator-level `32 MiB` memory cap (`35 ms` containment without crashing the host).*

---

## Install (Single MSI — Zero Dependencies)

Download the MSI from [GitHub Releases](../../releases) (bundles `revit-bridge.exe` + compiled add-ins for **Revit 2021–2027**):

- **Individual Workstation (`PerUser`, no admin required):**
  Run `RevitBridge-v1.0.0-x64-PerUser.msi` — installs to `%LocalAppData%\RevitBridge`, adds `revit-bridge` to User `PATH`, and registers manifests in `%AppData%\Autodesk\Revit\Addins\<year>`.
- **Enterprise / Intune / SCCM (`PerMachine`, silent deploy):**
  ```powershell
  msiexec /i RevitBridge-v1.0.0-x64-PerMachine.msi /qn
  ```
  Installs to `%ProgramFiles%\RevitBridge`, adds `revit-bridge` to Machine `PATH`, and registers manifests in `%ProgramData%\Autodesk\Revit\Addins\<year>`.

### Connect Your AI Client (11 Supported Clients)

```powershell
revit-bridge doctor
revit-bridge clients list
revit-bridge clients connect claude-code
```

Supported clients (`--toolset code` default, or `--toolset full`):
`claude-desktop` · `claude-code` · `codex` · `cursor` · `vscode` · `windsurf` · `cline` · `roo-code` · `antigravity` · `opencode` · `zed` (atomic config updates with automatic `.bak` backups).

---

## Code Mode 2.0 Example

```javascript
const sessions = await revit.sessions({});
const s = sessions.find(x => x.alive && x.heartbeatFresh);
const sumJob = await revit.modelSummary({ sessionId: s.sessionId, documentId });
const summary = await revit.job({ sessionId: s.sessionId, jobId: sumJob.jobId, waitMs: 5000 });
return {
  levels: summary.result.levels.length,
  grids: summary.result.grids.length,
  rooms: summary.result.roomsTotal,
  warnings: summary.result.warningsCount
};
```

---

## 7-Layer Defense-in-Depth Security

| Layer | Mechanism | Enforcement |
|---|---|---|
| **1. JS Isolate** | Embedded `rquickjs` (QuickJS) | Zero OS/FS/Net globals; `32 MiB` RAM cap; `1 MiB` stack; wall-clock interrupt handler |
| **2. Roslyn Security Sandbox** | `ScriptSecurityAnalyzer.cs` (`SemanticModel`) | Blocks `System.IO`, `System.Net`, `Process`, dynamic `Reflection`, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, `stackalloc` before emit (**27/27 tests**) |
| **3. Script-Level Dry-Run** | `dryRun: true` + `confirmToken` | Downgrades writes to `preview`, binds SHA-256 token to exact script + args (5m TTL, single-use) |
| **4. ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` | **1 Undo** (`TransactionGroup.Assimilate`), cross-doc rollback, `preserveElements` (20,000 IDs), automatic warning rollback, `WorkflowLease`, blocks C# `Save/Sync/Close/Export` |
| **5. Enterprise Policy (GPO)** | `HKLM\Software\Policies\RevitBridge` | Centrally control `ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp` (HKLM-only), `RedactPaths` |
| **6. Privacy & Local-Only** | Path Redaction + Ribbon Lock | Replaces `%USERPROFILE%` with `<USERPROFILE>`, 1-click Ribbon `Read-Only` lock, **0 telemetry** |
| **7. Protocol Safety** | MCP 2025-11-25 Annotations | Explicit `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint` on all tools |

---

## Build & Verify from Source

Requirements: Windows x64, Rust 1.85+ (MSVC Build Tools), .NET 8 & .NET 10 SDKs, WiX Toolset v5.0.2 (for MSI).

```powershell
# 1. Rust MCP tests (11/11) & release build (1.48 MB)
cargo test --workspace
cargo build --release --bin revit-bridge

# 2. C# Roslyn Security Sandbox tests (27/27)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release

# 3. Build Revit add-ins (2021-2027) & both PerUser / PerMachine MSIs
.\installer\build-msi.ps1 -Version "1.0.0"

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
- [Changelog](CHANGELOG.md) · [Release Notes v1.0.0](RELEASE_NOTES.md) · [MIT License](LICENSE)
