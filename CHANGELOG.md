# Changelog

All notable changes to **Revit Bridge (`revit-bridge-rs`)** are documented in this file.

## [1.0.0] — 2026-12-26

### Highlights
- **Zero-Dependency Native Rust MCP Server (`revit-bridge.exe`, 1.48 MB):** replaces the previous Node.js 22+ server with a single static Windows x64 executable (`5.29 ms` cold start, `4.9–5.8 MB` RAM, 0 external runtimes).
- **Code Mode 2.0 (QuickJS Isolate):** embedded `rquickjs` v0.9.0 engine with strict `32 MiB` memory limit, `1 MiB` stack limit, wall-clock interrupt handler, auto-generated TypeScript `.d.ts` facade across **40 operations**, and **Script-Level Dry-Run (`dryRun: true`)** with single-use SHA-256 `confirmToken` (5-minute TTL).
- **Roslyn Security Sandbox (C# Add-in):** `ScriptSecurityAnalyzer.cs` statically validates every agent C# script on the Roslyn `SemanticModel` before emit, blocking `System.IO`, `System.Net`, `Process`, dynamic `Reflection`, `DllImport`/`Marshal`, `Microsoft.Win32.Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, and `stackalloc` (`MCP_SANDBOX_VIOLATION`, **27/27 automated tests**).
- **3-Level 3D Spatial Understanding:**
  - Level 1 — `revit_model_summary`: BIM Scene Graph (levels, grids in **mm**, rooms in `m²`, categories, views, warnings).
  - Level 2 — `revit_spatial_query`: `in_room`, `near_element`, `in_box`, `by_level` returning compact millimeter primitives with `nearestGrid` and language-neutral `builtInCategory`.
  - Level 3 — `revit_capture_view` v2 (`AnnotatedCapture.cs`): Navisworks-style multi-color `highlight` groups, `dimOthers` (including halftoned 2D annotations), tight `autoZoom` (`SectionBox` / `CropBox` + `AnnotationCropActive`), content-bbox calibrated `#1..#N` pill markers with overlap avoidance, and built-in **Studio Legend Footer** (`showLegend: true`).
- **Full Revit 2021–2027 Support:** multi-target C# add-in (`net48` for 2021–2024, `net8.0-windows` for 2025–2026, `net10.0-windows` for 2027 via `Nice3point.Revit.Api 2027.4.0`), using deterministic NuGet Roslyn `4.11.0`.
- **Enterprise Governance & MCP 2025-11-25:** Windows Registry GPO (`HKLM\Software\Policies\RevitBridge`), automatic `<USERPROFILE>` path redaction, 0 telemetry, MIT License, Tool Annotations, MCP Resources (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`), and 1-command CLI auto-connect for **11 AI clients**.
- **WiX v5 MSI Installers & GitHub CI/Release:** single-file `PerUser` and `PerMachine` (Intune/SCCM silent deploy) `.msi` installers (`11.67 MB`, bundling `revit-bridge.exe` + all 7 Revit add-in builds `2021–2027`) plus automated GitHub Actions workflows.

### Live Verification Fixes
- Detached `Revit.exe` child launches (`Stdio::null()` + `DETACHED_PROCESS`) so Revit/Dynamo logs never pollute the MCP stdio JSON-RPC stream.
- Added explicit payload defaults in Rust for `revit_open_model`, `revit_capture_view`, `revit_query`, and `revit_execute_code`.
- Fixed 64-bit `BuiltInCategory` enum handling (`Int64` in Revit 2024–2027 vs `Int32` in 2021–2023) and localized Revit category filtering.
- Verified end-to-end live against Autodesk Revit 2025 (`Snowdon Towers Sample Architectural.rvt`), `11/11` Rust tests, and `27/27` C# Roslyn sandbox tests.
