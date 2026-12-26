# Revit Bridge v1.0.0 — Rust + QuickJS MCP Core, Roslyn Sandbox & 3D Spatial Capture

**Zero external runtimes · `1.48 MB` native Rust MCP server · Revit `2021–2027` (`net48` / `net8` / `net10`) · MIT License**

---

## Highlights (EN)

- **Native Rust + QuickJS Core (`revit-bridge.exe`, 1.48 MB):** `5.29 ms` cold start (46× faster than Node.js), `4.9–5.8 MB` RAM, zero Node.js/Python/`.NET SDK` runtime dependencies on end-user machines.
- **Code Mode 2.0:** 2 primary MCP tools (`revit_tools`, `revit_code_mode`) orchestrate 40 Revit operations via an auto-generated TypeScript `.d.ts` facade (~70% schema token savings), isolated inside `rquickjs` (`32 MiB` hard memory cap, wall-clock interrupt), with **Script-Level Dry-Run (`dryRun: true`)** + single-use SHA-256 `confirmToken` (5m TTL) + **1 Undo**.
- **7-Layer Security:** Roslyn `SemanticModel` sandbox (`ScriptSecurityAnalyzer.cs`, 27/27 tests) blocking `System.IO`, `System.Net`, `Process`, dynamic `Reflection`, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`/`extern`/`stackalloc`; `ExecutionGuard` (1 Undo, 20k `preserveElements`, warning rollback, cross-doc rollback); Windows GPO (`HKLM\Software\Policies\RevitBridge`); `<USERPROFILE>` path redaction; 0 telemetry.
- **3-Level 3D Spatial Understanding:** `revit_model_summary` (BIM Scene Graph in mm), `revit_spatial_query` (`in_room`/`near_element`/`in_box`/`by_level` in mm + `nearestGrid` + `builtInCategory`), and Navisworks-style `revit_capture_view` (`highlight`, `dimOthers` with halftoned annotations, `autoZoom`, calibrated `#1..#N` callouts + built-in **Studio Legend Footer**).
- **One-Click MSI & 11 AI Clients:** `PerUser` (no admin) and `PerMachine` (`msiexec /i ... /qn` for Intune/SCCM) `.msi` installers bundling `revit-bridge.exe` + all 7 Revit add-in builds (`2021–2027`), plus `revit-bridge clients connect <client>` for 11 AI clients.

---

## Главное в релизе (RU)

- **Нативный Rust + QuickJS (`revit-bridge.exe`, `1.48 МБ`):** холодный старт `5.29 мс` (в 46× быстрее Node.js), `4.9–5.8 МБ` RAM, без установки Node.js, Python и `.NET SDK`.
- **Code Mode 2.0:** 2 основных инструмента (`revit_tools`, `revit_code_mode`) на 40 операций Revit, автогенерируемый `.d.ts` (-70% токенов), изолированный `rquickjs` (лимит `32 MiB` RAM), **Script-Level Dry-Run** + одноразовый SHA-256 `confirmToken` (5 мин) + **1 Undo**.
- **Безопасность в 7 слоёв:** статическая Roslyn-песочница (`27/27` тестов), `ExecutionGuard` (1 Undo, защита 20 000 элементов, откат warnings), групповые политики `HKLM\Software\Policies\RevitBridge`, маскирование путей `<USERPROFILE>`, 0 телеметрии, лицензия **MIT**.
- **3-уровневое понимание 3D:** `revit_model_summary` (уровни/оси/комнаты в мм), `revit_spatial_query` (в мм + ближайшая ось + `builtInCategory`) и `revit_capture_view` v2 (`highlight`, `dimOthers` с приглушением текстовых выносок, `autoZoom`, откалиброванные маркеры `#1..#N` и встроенная **Studio-легенда**).
- **MSI и 11 AI-клиентов:** `PerUser` и `PerMachine` (Intune/SCCM) инсталляторы со всеми 7 версиями Revit (`2021–2027`) и автоподключение 11 клиентов одной командой.

---

## Release Assets & Install

| File | Description |
|---|---|
| `RevitBridge-v1.0.0-x64-PerUser.msi` | Individual workstation installer (no admin, `%LocalAppData%\RevitBridge`, Revit 2021–2027) |
| `RevitBridge-v1.0.0-x64-PerMachine.msi` | Enterprise Intune/SCCM installer (`msiexec /i RevitBridge-v1.0.0-x64-PerMachine.msi /qn`) |
| `revit-bridge-v1.0.0-win-x64.exe` | Standalone `1.48 MB` Rust + QuickJS MCP server binary |
| `SHA256SUMS.txt` | SHA-256 verification checksums for all release assets |

### Verification Summary
- `cargo test --workspace`: **11/11 PASS**
- `RoslynSandboxTests`: **27/27 PASS** (20 attack vectors blocked, 7 legitimate BIM scripts allowed)
- Multi-version C# add-in builds: **Revit 2021, 2022, 2023, 2024 (`net48`), 2025, 2026 (`net8.0-windows`), 2027 (`net10.0-windows`) — 0 errors**
- Live E2E verified in Autodesk Revit 2025 (`Snowdon Towers Sample Architectural.rvt`)
