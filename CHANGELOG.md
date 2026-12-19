# Changelog

## 0.3.0 - Multi-Version, Named Pipe, View Capture, My Tools & Installer

- Multi-version Revit 2021-2026 support (`net48` for 2021-2024 with `AssemblyResolver` and `IdCompat`, `net8.0-windows` for 2025-2026, plus optional `Nice3point.Revit.Api` NuGet build).
- Background model opening (`background: true`), workset control (`worksets: "close_all"`, `detached_discard_worksets`), minimized launch (`minimized: true`), GC cleanup on close, and Revit 2021-2024 IFC/detached SaveAs fixes.
- Named Pipe signaling (`\\.\pipe\RevitWorkspaceBridge.<pid>`, `pipe/1`) for instant wakeups and result push with automatic fallback to the durable file queue.
- Visual view and isolated element PNG capture (`revit_capture_view`) without modifying or saving the model.
- Workstation read-only lock (`revit_set_read_only` + Ribbon button) enforced in both the MCP server and Revit add-in.
- Saved C# tools ("My Tools") and shareable `.mcptools.json` team packs (`revit_save_tool`, `revit_list_tools`, `revit_get_tool`, `revit_run_tool`, `revit_delete_tool`, `revit_export_pack`, `revit_import_pack`) plus unified Revit Bridge Studio UI (`Tools`, `Clients`, `Session`, inline C# code/output drawer, Revit Light/Dark theme, `bim/dev` vector mark, and 1-click `Read-Only` lock toggle on the `Revit Bridge` ribbon tab; see `DESIGN.md`).
- One-click `connect-ai.mjs` helper (Claude Desktop, Claude Code, Codex, Cursor), `installer/Install-RevitBridge.ps1` / `Setup.cmd`, and WiX v4 MSI recipe (`installer/RevitBridge.wxs`).

## 0.2.0 - Code Mode

- Make Code Mode the default MCP interface: operation discovery and JavaScript orchestration over the existing 28 validated handlers.
- Add bounded worker execution, compact call receipts, generated request IDs and explicit timeout recovery; no automatic replay or native cancellation.
- Preserve the direct tools with REVIT_BRIDGE_TOOLSET=full.
- Update bilingual documentation, the main agent skill and architecture figures to place Code Mode inside the MCP server.
- The native Revit bridge is unchanged; live model execution has not been revalidated in this release.

## 0.1.0 — packaging preview

- Extract the generic guarded bridge and 28-tool MCP server.
- Remove specialized adapters and machine-specific settings.
- Add portable installation, build and diagnostics scripts.
- Package seven bilingual generic skills with twelve Python helpers.
- Add Russian/English documentation and neutral architecture figures.
- Keep Code Mode explicitly planned until its source is verified.

The release is a packaging preview. See docs/VALIDATION.md for fresh checks and remaining runtime limits.
