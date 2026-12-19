# Revit Bridge Design System (DESIGN.md)

## Visual Thesis

Native Autodesk Revit engineering utility in the `bim/dev` visual language: high-clarity Light Studio and Revit Dark themes, flat hairline lists instead of nested cards, Icon-First secondary controls, and one unified Studio window instead of scattered TaskDialogs.

## Brand Mark

- Official `bim/dev` isometric house vector mark (`0..96 x 0..96` geometry from `bimdevopen.github.io`) rendered natively in WPF for the Ribbon `Bridge` button (`32x32` / `16x16`) and Studio Window header/icon.
- Single-stroke `1.6px` rounded vector icons for secondary toolbar and row controls (`Code`, `Delete`, `Import`, `Export`, `Copy`, `Open Folder`, `Theme`, `Read-Only`).

## Palette & Ergonomics (IESNA / APCA Verified)

Pure `#FFFFFF` and `#000000` are banned. Shell-to-surface luminance ratio stays below `3:1` in both themes.

| Token | Revit Light | Revit Dark | Role |
|---|---|---|---|
| `Shell` | `#F5F6F8` | `#1E2229` | Window header, tab bar, footer, input fills |
| `Surface` | `#FBFCFD` | `#252A33` | Primary content list canvas |
| `Hover` | `#EEF1F5` | `#2E3440` | Subtle row and button hover state |
| `Line` | `#E2E6EC` | `#343B48` | `1px` hairline structural dividers |
| `Ink` | `#242933` | `#D8DDE6` | Primary text and titles |
| `Muted` | `#565E6C` | `#A6AEBA` | Secondary descriptions, file paths, metadata |
| `Accent` | `#1A6FD1` | `#4B95EC` | Brand mark, active tab indicator, single primary CTA |
| `AccentFg` | `#FBFCFD` | `#0F141B` | Primary CTA foreground |
| `Ok` | `#1D8354` | `#38B87C` | Live pipe status, connected client, read-only query dot |
| `Warn` | `#B45309` | `#E2A03F` | Read-Only Lock active state, write transaction dot |
| `Danger` | `#C84031` | `#E06356` | Destructive delete hover, execution error output |
| `CodeBg` | `#F1F3F6` | `#181C22` | Inline C# code and result drawer |

## Typography

- UI Sans: `Segoe UI` (14px semibold window title, 13px semibold row title, 12px body/buttons, 11.5px secondary descriptions, 11px labels/badges).
- Code & Telemetry Mono: `Cascadia Mono`, fallback `Consolas` (11-12.5px) for C# code, pipe paths, config paths, hashes, revisions, timings, and memory readout.

## Structural Rules

- **Ribbon (`Revit Bridge` tab):** 3 buttons total: `Control` panel (`Bridge` with `bim/dev` logo, 1-click `Read-Only` lock toggle without modal dialog) and `Library` panel (`My Tools`).
- **Unified Studio Window:** 1 window with 3 one-word tabs (`Tools`, `Clients`, `Session`), live status chip, synced `Read-Only` pill switch, and `Light`/`Dark` theme toggle (auto-detects Revit 2024+ `UIThemeManager.CurrentTheme`).
- **No Nested Cards:** Rows are separated strictly by `1px` hairlines. Code and run results open inline beneath the selected tool row.
- **One Primary CTA per View:** At most one filled accent button per active panel (`Run` on the primary tool, `Connect` on the first unconnected client).
