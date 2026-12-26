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

## How It Works (3 Core Cycles)

![Revit Bridge Core Working Cycles](docs/architecture/revit-bridge-cycles-en.svg)

1. **3D Understanding Loop (Read · Low Token):** Agents discover typed TypeScript `.d.ts` contracts (`revit_tools`, ~70% fewer tokens than JSON Schema), inspect the model's Level 1 **BIM Scene Graph** (`revit_model_summary` — levels, grids in **mm**, rooms in `m²`, categories, views, warnings), drill into Level 2 **Spatial Queries** (`revit_spatial_query` — `in_room`, `near_element`, `in_box`, `by_level` returning compact millimeter primitives + `nearestGrid` + language-neutral `builtInCategory`), and verify visually via Level 3 **Annotated Capture** (`highlight`, `dimOthers`, `autoZoom`, `#1..#N` pill badges + Studio Legend Footer).
2. **Safe Mutation Loop (Write · 1 Undo):** Multi-step JavaScript scripts execute inside QuickJS with `dryRun: true` — write operations automatically downgrade to `preview` (rolled back inside Revit), return a structured diff + single-use SHA-256 `confirmToken` (5-minute TTL), and commit atomically as **1 Undo** (`TransactionGroup.Assimilate`) after approval.
3. **Durable Modeling Loop (Batch Chunks):** Heavy modeling runs via `revit_model_chunks` in adaptive ~500 ms slices so Revit UI stays responsive, protecting up to **20,000 `ID+UniqueId` elements** (`preserveElements`), rolling back any slice on warnings, and verifying results independently with `verifyCode`.

---

## Verified Benchmarks (Rust + QuickJS vs C# vs Node.js)

Measured head-to-head on Windows x64 ([full report & methodology](docs/BENCHMARK.md)):

| Metric | Legacy Node.js 24 | C# .NET 8 + Jint | **Revit Bridge v1.0 (`revit-bridge.exe`, Rust + QuickJS)** |
|---|---:|---:|---:|
| **Footprint** | 105.1 MB (`node.exe` + `node_modules`) | 11.2–33.9 MB | **`1.48 MB`** (single `.exe`, 0 deps) |
| **Cold Start (`initialize` + `tools/list`)** | 244.9 ms | 102.2–173.7 ms | **`5.29 ms`** (46× faster) |
| **RAM (Idle → Peak after torture)** | 73.9 MB | 28.9–94.5 MB | **`4.9 MB` → `5.8 MB`** |
| **Named Pipe `pipe/1` IPC (30 calls)** | 35.4 ms (`1.18 ms/call`) | 4.5 ms (`0.15 ms/call`) | **`~2.9 ms`** (`0.10 ms/call`) |
| **Memory Bomb Containment** | 76 ms (V8 OOM) | 14 ms (32 MiB cap) | **`35 ms`** (`32 MiB` QuickJS cap, server survives) |

---

## Install (MSI — Zero Dependencies)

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

Two primary MCP tools (`revit_tools` + `revit_code_mode`) orchestrate **40 Revit operations** (set `REVIT_BRIDGE_TOOLSET=full` for direct tools). Typed `.d.ts` facade is served by `revit_tools` (default `format: "dts"`), `revit-bridge dts`, and MCP Resource `revit://catalog.d.ts`:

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

*Note: Optional Python/pyRevit skills remain completely external add-ons and are NOT required by the core Revit Bridge stack.*
