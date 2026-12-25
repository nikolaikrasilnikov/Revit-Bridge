# Revit Bridge (`revit-bridge-rs`)

[English](README.md) · [Русский](README.ru.md) · [Roadmap & Research](ROADMAP.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![Rust MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20(1.48%20MB)-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

A **zero-dependency, 1.48 MB native Rust MCP server** paired with a **Roslyn-sandboxed C# Autodesk Revit add-in** (Revit 2021–2027: `net48` / `net8.0-windows` / `net10.0-windows`). Built around **Code Mode 2.0** (typed `.d.ts` orchestration in an embedded QuickJS isolate), **3-Level 3D Spatial Understanding** (Scene Graph in millimeters + Navisworks-style Annotated Capture), and **7-layer Defense-in-Depth security**.

> **Zero external runtimes required.** No Node.js, no Python, no `.NET SDK` on the user's machine. Zero telemetry, 100% local.

---

## Why Rust + C#? (Verified Benchmarks)

Measured head-to-head on Windows x64 against the previous Node.js 24 server and a single-file .NET 8 + Jint prototype ([full benchmark & methodology](docs/BENCHMARK.md)):

| Metric | Previous Node.js 24 | C# .NET 8 + Jint | **Revit Bridge (`revit-bridge.exe`, Rust + QuickJS)** |
|---|---:|---:|---:|
| **Footprint** | 105.1 MB (`node.exe` + `node_modules`) | 11.2–33.9 MB | **`1.48 MB`** (single `.exe`, 0 deps) |
| **Cold Start (`initialize` + `tools/list`)** | 244.9 ms | 102.2–173.7 ms | **`5.29 ms`** (46× faster) |
| **RAM (Idle → Peak)** | 73.9 MB | 28.9–94.5 MB | **`4.9 MB` → `5.8 MB`** |
| **Named Pipe `pipe/1` IPC (30 calls)** | 35.4 ms (`1.18 ms/call`) | 4.5 ms (`0.15 ms/call`) | **`~2.9 ms`** (`0.10 ms/call`) |
| **Memory Bomb Containment** | 76 ms (V8 worker OOM) | 14 ms (`32 MiB` cap) | **`35 ms`** (`32 MiB` QuickJS cap, server survives) |

---

## Key Features

### 1. Code Mode 2.0 (Cloudflare-style Typed Orchestration)
- **2 primary MCP tools** (`revit_tools`, `revit_code_mode`) orchestrate **40 Revit operations** (set `REVIT_BRIDGE_TOOLSET=full` for direct tools).
- **Auto-generated TypeScript `.d.ts` facade** (`revit_tools` defaults to `format: "dts"` and `revit://catalog.d.ts` MCP Resource) — saves ~70% schema tokens compared to raw JSON Schema.
- **Embedded QuickJS Isolate (`rquickjs`):** zero OS/filesystem/network globals, hard `32 MiB` RAM cap, `1 MiB` stack limit, and wall-clock interrupt handler.
- **Script-Level Dry-Run + Single-Use Confirm Tokens:** run `revit_code_mode({ code, dryRun: true })` to downgrade writes to `preview`, inspect the aggregated plan/diff, and receive a SHA-256 payload-bound `confirmToken` (5-minute TTL) to commit safely as **1 Undo**.

### 2. 3-Level 3D Spatial Understanding (`docs/SPATIAL_3D.md`)
Instead of dumping raw meshes or Revit internal feet into the LLM:
1. **Level 1 — BIM Scene Graph (`revit_model_summary`):** levels & grids in **millimeters**, rooms (`m²` + bbox), category counts, views, and warning totals in ~500–1,500 tokens.
2. **Level 2 — Spatial Queries in mm (`revit_spatial_query`):** `in_room`, `near_element`, `in_box`, `by_level` returning compact analytical primitives (`startMm`, `endMm`, `thicknessMm`, `nearestGrid`, `hostedIds`).
3. **Level 3 — Human-First Annotated Capture (`revit_capture_view`):** Navisworks/Solibri-style visual inspection inside a rolled-back transaction:
   - Multi-color `highlight` groups (`#E03131` clashes, `#2F9E44` edits, etc.)
   - `dimOthers: true` (75% transparency + gray halftone on background elements)
   - `autoZoom: true` (tight `SectionBox` in 3D / `CropBox` in 2D with 15% padding)
   - `markers: true` (numbered pill badges `#1..#N` up to 50 targets with overlap avoidance + legend)
   - Token control: `returnImage: false` saves PNG for human reports at **0 LLM tokens**; `returnImage: true` returns inline MCP image content when visual inspection is needed.

### 3. 7-Layer Defense-in-Depth Security (`docs/SECURITY.md`)
- **QuickJS Isolate:** no `fs`, `net`, `process`, or shell APIs in JavaScript.
- **Roslyn Security Sandbox (`ScriptSecurityAnalyzer.cs`):** static `SemanticModel` verification blocks `System.IO`, `System.Net`, `System.Diagnostics.Process`, `System.Reflection` dynamic load/invoke/emit, `DllImport`/`Marshal`, `Microsoft.Win32.Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, and `stackalloc` before compilation (**27/27 automated sandbox tests passing**).
- **ExecutionGuard (`ExecutionGuard.cs`):** **1 Undo** (`TransactionGroup.Assimilate`), `preview` (`dry_run`), cross-document write rollback, `preserveElements` (up to 20,000 ID+UniqueId guards), automatic rollback on Revit warnings unless explicitly authorized, `WorkflowLease`, and 1-click Ribbon `Read-Only` lock.
- **Enterprise Governance (`PolicyGuard`):** Windows Registry `HKLM\Software\Policies\RevitBridge` (`ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp`, `RedactPaths`), automatic `<USERPROFILE>` path redaction, **0 telemetry**, and **MIT License**.

### 4. MCP 2025-11-25 & 11 AI Clients Built-In
- Native **Tool Annotations** (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) and **MCP Resources** (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`).
- One-command CLI (`revit-bridge clients connect <client>`) supporting **11 AI clients**: `claude-desktop`, `claude-code`, `codex`, `cursor`, `vscode`, `windsurf`, `cline`, `roo-code`, `antigravity`, `opencode`, `zed` — with atomic writes and `.bak` backups.

---

## Quick Start (Build from Source)

Requirements for building from source: Windows x64, Rust 1.85+ (MSVC Build Tools), and .NET 8 SDK. End users only need the compiled `revit-bridge.exe` + Revit add-in DLL.

```powershell
# 1. Build & test the 1.48 MB Rust MCP server
cargo test
cargo build --release

# 2. Check environment, Revit installs, policy & 11 AI clients
.\target\release\revit-bridge.exe doctor
.\target\release\revit-bridge.exe dts

# 3. Connect your AI client in one command
.\target\release\revit-bridge.exe clients connect claude-code
.\target\release\revit-bridge.exe clients connect cursor

# 4. Run Roslyn Security Sandbox tests (27/27) & build Revit add-ins (2021-2027)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2027
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2025
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2024
```

---

## Documentation

- [Roadmap, Competitor Audit & Feature Pros/Cons (RU)](ROADMAP.md)
- [Architecture Overview](docs/ARCHITECTURE.md)
- [Empirical Benchmark: Rust vs C# vs Node.js](docs/BENCHMARK.md)
- [3-Level 3D Spatial Understanding & Annotated Capture](docs/SPATIAL_3D.md)
- [7-Layer Security Model](docs/SECURITY.md)
- [MIT License](LICENSE)

*Note: Optional Python/pyRevit skills remain completely external add-ons and are NOT required by the core Revit Bridge stack.*
