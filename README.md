# Revit Bridge

[English](README.md) · [Русский](README.ru.md)

Connect AI coding agents to Autodesk Revit (2021-2026) through **Code Mode**, a local MCP server, Named Pipe signaling, and a guarded .NET add-in with a built-in Revit Ribbon Studio UI. Two primary MCP tools orchestrate **37 Revit operations**, with **seven generic skills** and **pyRevit Assistant**.

![Revit Bridge architecture](docs/architecture/revit-bridge-en.svg)

## Features

- Discover operation schemas with `revit_tools`; combine calls, loops and result filtering in `revit_code_mode`.
- Support Revit 2021-2026 (`net48` for 2021-2024, `net8.0-windows` for 2025-2026) with background open, workset control, and minimized launch.
- Communicate with Revit over Named Pipe (`pipe/1`) for instant wakeups and result delivery, with automatic fallback to the durable file queue.
- Capture view and isolated element PNG previews (`revit_capture_view`) without modifying or saving the model.
- Save reusable C# tools ("My Tools") and share `.mcptools.json` team packs, or run them locally from the `Revit Bridge` ribbon tab (`Tools`, `Clients`, `Session`, 1-click `Read-Only` lock, Light/Dark theme).
- Run protected C# queries, API signature lookup, previews, managed edits, and explicit RVT save / IFC export.
- Connect Claude Desktop, Claude Code, Codex CLI, or Cursor in one click via `connect-ai.mjs` or the `Clients` tab.

**Code Mode is the default interface.** JavaScript orchestrates existing operations; guarded C# runs inside Revit. [Contract and examples](docs/CODE_MODE.md). For clients needing direct tools, set `REVIT_BRIDGE_TOOLSET=full` to expose all operations plus the two primary tools.

```javascript
const sessions = await revit.call('revit_sessions', {});
return sessions.map(s => ({ sessionId: s.sessionId, year: s.year }));
```

## Install

Windows, Revit 2021-2026 and [Node.js 22+](https://nodejs.org/en/download) are required. Installing from source also needs the [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0). An archive with compiled `server/bin/<year>/` does not need the SDK for installation.

Fastest setup (double-click or run in PowerShell):

```powershell
.\installer\Setup.cmd
```

Or run the CLI installer directly:

```powershell
.\install.ps1 -Years 2025 -WorkspaceRoot 'C:\RevitModels' -Language en
node server/connect-ai.mjs --list
node server/connect-ai.mjs --connect claude-code
```

The installer builds a missing bridge, installs locked Node dependencies, writes machine-local configuration and registers the add-in. Restart Revit normally. Register the MCP entry from `server/mcp-client.local.json` in your client, preserving existing settings. For skills, pass `-SkillsPath` with your client's chosen skills directory; existing same-name directories are refused.

[pyRevit](https://github.com/pyrevitlabs/pyRevit/releases) is optional for Python tools, not required by the C# bridge. External drawing helpers use Python and `requirements-tools.txt` outside Revit's interpreter.

## Check

```powershell
node server/doctor.mjs
node server/probe.mjs --list
npm test --prefix server
```

Have your agent read `skills/revit-bridge/SKILL.md`, select exact live session/document IDs, and start with a read-only query.

## Build and remove

```powershell
.\build.ps1 -Years 2021,2022,2023,2024,2025,2026
.\install.ps1 -Years 2025 -CheckOnly
.\install.ps1 -Years 2025 -Remove
```

Keep the registered directory in place. A running Revit process retains its old DLL until restarted. Removal unregisters this product only; it does not delete model data.

## Documentation

[Install](docs/INSTALL.md) · [Code Mode](docs/CODE_MODE.md) · [Skills](docs/SKILLS.md) · [Execution contract](docs/EXECUTION.md) · [Validation](docs/VALIDATION.md) · [Design System](DESIGN.md)

The bridge builds for Revit 2021-2026 (`net48` and `net8.0-windows`). Model rollback does not sandbox arbitrary C# file/network/process effects. No license for the owner's source has been selected; third-party components retain their own terms: [THIRD_PARTY.md](THIRD_PARTY.md).
