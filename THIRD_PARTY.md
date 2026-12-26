# Third-Party Notices & Attributions

Revit Bridge (`revit-bridge-rs`) is licensed under the [MIT License](LICENSE).
The compiled binaries and MSI installers include or build upon the following open-source projects:

## Embedded Rust Crates (`revit-bridge.exe`)

| Component | Version | License | Purpose & Attribution |
|---|---:|---|---|
| **[rvt](https://crates.io/crates/rvt)** (`rvt-rs`) | `0.31.x` | **Apache-2.0** | Pure-Rust, `#![forbid(unsafe_code)]` offline Autodesk Revit `.rvt`/`.rfa` parser & IFC4/glTF/SVG/CSV exporter. Attribution: `DrunkOnJava/rvt-rs` contributors. |
| **[rquickjs](https://crates.io/crates/rquickjs)** & **QuickJS** | `0.9.x` | **MIT** | Embedded JavaScript isolate for `Code Mode 2.0` (`32 MiB` hard memory cap, wall-clock interrupt handler). QuickJS by Fabrice Bellard & Charlie Gordon. |
| **[rusqlite](https://crates.io/crates/rusqlite)** & **SQLite** | `0.32.x` (`bundled`) | **MIT** / **Public Domain** | Embedded SQLite engine for on-demand model snapshots, read-only `revit_sql`, and `revit_snapshot_diff`. |
| **[rust_xlsxwriter](https://crates.io/crates/rust_xlsxwriter)** | `0.84.x` | **MIT / Apache-2.0** | Native `.xlsx` workbook generator for BIM QC Issue Registers (`revit_export_issues`). |
| **[serde](https://crates.io/crates/serde)** / **[serde_json](https://crates.io/crates/serde_json)** | `1.x` | **MIT / Apache-2.0** | JSON-RPC 2.0 MCP serialization and structured BIM payload handling. |
| **[sha2](https://crates.io/crates/sha2)**, **[uuid](https://crates.io/crates/uuid)**, **[chrono](https://crates.io/crates/chrono)**, **[base64](https://crates.io/crates/base64)**, **[toml_edit](https://crates.io/crates/toml_edit)** | various | **MIT / Apache-2.0** | SHA-256 `confirmToken` binding, job UUIDs, ISO-8601 timestamps, inline PNG encoding, and lossless TOML client config editing. |
| **[windows-sys](https://crates.io/crates/windows-sys)**, **[winreg](https://crates.io/crates/winreg)** | `0.59` / `0.55` | **MIT / Apache-2.0** | Native Win32 Named Pipe (`pipe/1`) IPC and Windows Registry GPO (`HKLM\Software\Policies\RevitBridge`) policy reader. |

## C# Revit Add-in & Packaging (`RevitWorkspaceBridge.dll` & MSI)

| Component | Version | License | Purpose & Attribution |
|---|---:|---|---|
| **[Microsoft.CodeAnalysis.CSharp](https://www.nuget.org/packages/Microsoft.CodeAnalysis.CSharp)** (Roslyn) | `4.11.0` | **MIT** | `SemanticModel` static analysis (`ScriptSecurityAnalyzer.cs`), AST guard rewriting, and in-memory script compilation. |
| **[Nice3point.Revit.Api](https://github.com/Nice3point/RevitApi)** *(compile-time reference only)* | `2021–2027` | **MIT** | Multi-version Revit API reference assemblies for deterministic CI builds across Revit 2021–2027 (not redistributed at runtime). |
| **[WiX Toolset](https://wixtoolset.org/)** *(build-time packaging)* | `5.0.2` | **MS-RL** | `PerUser` and `PerMachine` Windows Installer (`.msi`) generation. |

---

*Apache-2.0 Notice (for `rvt`): Licensed under the Apache License, Version 2.0. You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0. Unless required by applicable law or agreed to in writing, software distributed under the License is distributed on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.*
