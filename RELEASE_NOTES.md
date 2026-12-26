# Revit Bridge v1.1.0 — Built-in Offline `.rvt` (`rvt-rs`), On-Demand SQLite / Model Diff / Excel QC & Streamable HTTP

**Zero external runtimes · Native Rust + QuickJS + `rvt-rs` + SQLite + Excel (`14.09 MB`) · Revit `2021–2027` (`net48` / `net8` / `net10`) · MIT License**

---

## Highlights (EN)

- **Built-in Offline `.rvt`/`.rfa` Reader & Exporter (`rvt` / `rvt-rs`, Apache-2.0, zero `unsafe`):** inspect models and export **IFC4 / glTF / SVG / CSV** directly inside `revit-bridge.exe` **without launching Autodesk Revit** (`revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export`, plus automatic offline fallback in `revit_inspect_model` when `sessionId` is omitted). Verified on the 93.2 MB `Snowdon Towers Sample Architectural.rvt` (Revit 2025) in **`~1.45 s`**.
- **On-Demand SQLite Snapshots, Read-Only SQL, Model Diff & Styled Excel QC Issue Register:**
  - `SnapshotExporter.cs` (`snapshot_export`, pure read-only, zero transactions) + Rust bundled `rusqlite` & `rust_xlsxwriter`.
  - Deliberately **on-demand** (no always-on background SQLite sync — zero Worksharing cache drift).
  - `revit_snapshot_export` (live Revit or offline `.rvt`), `revit_list_snapshots`, strictly read-only `revit_sql` (`SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`), `revit_snapshot_diff` (element-by-element `UniqueId` diff), and `revit_export_issues` (styled `.xlsx` with dark header, autofilter, frozen header row, color-coded severities; plus OWASP-safe `.csv` and `.json`).
- **Opt-In Streamable HTTP + Bearer Auth:** `revit-bridge serve --http <addr> [--token <secret>]` with constant-time Bearer auth and localhost `Origin` guard (`stdio` with zero listening ports remains default).
- **MCP Elicitation (`2025-11-25`) Progressive Enhancement:** auto-detects `clientCapabilities.elicitation` and attaches native confirmation schemas alongside single-use SHA-256 `confirmToken`.
- **Manual Opt-In Update Check:** `revit-bridge check-update [--json]` and `revit-bridge doctor --check-update` (0 background telemetry preserved).
- **Code Mode 2.0 Expanded to 48 Operations:** all 8 new operations auto-generated into `revit.d.ts` and callable inside the `32 MiB` QuickJS isolate.

---

## Главное в релизе (RU)

- **Встроенное офлайн-чтение и экспорт `.rvt`/`.rfa` (`rvt-rs`, Apache-2.0):** инспекция моделей и экспорт в **IFC4 / glTF / SVG / CSV** прямо из `revit-bridge.exe` **без запуска Revit** (`revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export` + офлайн-фоллбэк в `revit_inspect_model`). Проверено вживую на 93.2 МБ модели `Snowdon Towers Sample Architectural.rvt` за **`~1.45 с`**.
- **On-Demand SQLite-снепшоты, `revit.sql`, Model Diff и Excel-реестр замечаний:**
  - Новый read-only экспортёр `SnapshotExporter.cs` (без транзакций) + встроенные `rusqlite` и `rust_xlsxwriter`.
  - Строго **on-demand** без фоновой синхронизации SQLite (ноль рассинхрона в Worksharing).
  - `revit_snapshot_export` (живой Revit или офлайн `.rvt`), `revit_list_snapshots`, строго read-only `revit_sql`, `revit_snapshot_diff` (сравнение версий по `UniqueId`) и `revit_export_issues` (оформленный `.xlsx` с фильтрами и цветовой подсветкой критичности, OWASP-safe `.csv` и `.json`).
- **Opt-In Streamable HTTP + Bearer Auth:** `revit-bridge serve --http <addr> [--token <secret>]` с проверкой `Origin` и Bearer-токеном (по умолчанию остаётся чистый локальный `stdio`).
- **MCP Elicitation (`2025-11-25`):** прогрессивное улучшение поверх `confirmToken` для клиентов с поддержкой нативных диалогов.
- **Ручная проверка обновлений:** `revit-bridge check-update` / `doctor --check-update` (0 фоновой телеметрии).
- **Code Mode 2.0 расширен до 48 операций** с автогенерацией TypeScript `.d.ts`.

---

## Release Assets & Install

| File | Description |
|---|---|
| `RevitBridge-v1.1.0-x64-PerUser.msi` | Individual workstation installer (no admin, `%LocalAppData%\RevitBridge`, Revit 2021–2027) |
| `RevitBridge-v1.1.0-x64-PerMachine.msi` | Enterprise Intune/SCCM installer (`msiexec /i RevitBridge-v1.1.0-x64-PerMachine.msi /qn`) |
| `revit-bridge-v1.1.0-win-x64.exe` | Standalone zero-dependency Rust + QuickJS + `rvt-rs` + SQLite + Excel MCP server binary |
| `SHA256SUMS.txt` | SHA-256 verification checksums for all release assets |

### Verification Summary
- `cargo test --workspace`: **18/18 PASS** (including C# `SnapshotExporter.cs` ↔ Rust `ingest_raw_snapshot` contract test, offline `rvt-rs`, SQLite read-only guard, Model Diff, Excel `.xlsx`, HTTP Bearer/Origin, Elicitation, and `check-update`)
- `cargo check --no-default-features`: **0 warnings, 0 errors**
- `RoslynSandboxTests`: **27/27 PASS** (20 attack vectors blocked, 7 legitimate BIM scripts allowed)
- Multi-version C# add-in builds (`BridgeVersion = 1.1.0`): **Revit 2021, 2022, 2023, 2024 (`net48`), 2025, 2026 (`net8.0-windows`), 2027 (`net10.0-windows`) — 0 errors**
- Live offline `rvt-rs` verification on `Snowdon Towers Sample Architectural.rvt` (93.2 MB, Revit 2025) — **0 Revit instances required**
