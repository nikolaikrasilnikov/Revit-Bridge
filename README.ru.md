# Revit Bridge

[English](README.md) · [Русский](README.ru.md) · [Роадмап и исследования](ROADMAP.md) · [История изменений](CHANGELOG.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Release](https://img.shields.io/badge/Release-v1.0.0-171717.svg)](RELEASE_NOTES.md)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20(1.48%20MB)-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

Подключение AI-агентов к Autodesk Revit (**2021–2027**: `net48` / `net8.0-windows` / `net10.0-windows`) через **нативный Rust MCP-сервер весом `1.48 МБ` без зависимостей**, встроенную изолированную песочницу **QuickJS (`Code Mode 2.0`)**, **Win32 Named Pipe (`pipe/1`)** и защищённую **Roslyn-песочницей C#-надстройку**.

> **Ноль внешних рантаймов у пользователя:** не нужен Node.js, не нужен Python, не нужен `.NET SDK`. Единый MSI-установщик (`PerUser` и `PerMachine` для Intune/SCCM), **0 телеметрии**, 100% локально, лицензия **MIT**.

![Архитектура Revit Bridge](docs/architecture/revit-bridge-ru.svg)

---

## Как это работает (3 рабочих цикла)

![Рабочие циклы агента Revit Bridge](docs/architecture/revit-bridge-cycles-ru.svg)

1. **Цикл понимания 3D (Чтение · минимум токенов):** агент получает компактную TypeScript `.d.ts`-схему (`revit_tools`, экономия ~70% токенов против JSON Schema), снимает Уровень 1 **BIM Scene Graph** (`revit_model_summary` — уровни, оси в **мм**, помещения в `м²`, категории, виды, предупреждения), делает Уровень 2 **Spatial Query** (`revit_spatial_query` — `in_room`, `near_element`, `in_box`, `by_level` в миллиметрах с авто-привязкой к ближайшей оси `nearestGrid` и языко-независимым `builtInCategory`) и формирует Уровень 3 **Annotated Capture** (`highlight`, `dimOthers` с приглушением аннотаций, `autoZoom`, маркеры `#1..#N` + встроенная Studio-легенда).
2. **Цикл безопасной правки (Запись · 1 Undo):** многошаговый JS-скрипт запускается в QuickJS с `dryRun: true` — записи автоматически переводятся в `preview` (откат транзакции внутри Revit), возвращается сводный diff и одноразовый SHA-256 `confirmToken` (TTL 5 мин), после подтверждения всё применяется атомарно как **1 Undo** (`TransactionGroup.Assimilate`).
3. **Цикл пакетного моделирования (Chunks):** массовое моделирование идёт через `revit_model_chunks` адаптивными порциями ~500 мс (интерфейс Revit не зависает), с охраной до **20 000 элементов `ID+UniqueId`** (`preserveElements`), автооткатом при предупреждениях и независимой проверкой `verifyCode`.

---

## Реальные замеры (Rust + QuickJS vs C# vs Node.js)

Сравнение на одном стенде Windows x64 ([методика и графики](docs/BENCHMARK.md)):

| Метрика | Прежний Node.js 24 | C# .NET 8 + Jint | **Revit Bridge v1.0 (`revit-bridge.exe`, Rust + QuickJS)** |
|---|---:|---:|---:|
| **Размер на диске** | 105.1 МБ (`node.exe` + `node_modules`) | 11.2–33.9 МБ | **`1.48 МБ`** (1 `.exe`, 0 зависимостей) |
| **Холодный старт MCP** | 244.9 мс | 102.2–173.7 мс | **`5.29 мс`** (в 46× быстрее) |
| **RAM (Idle → Peak после torture)** | 73.9 МБ | 28.9–94.5 МБ | **`4.9 МБ` → `5.8 МБ`** |
| **Named Pipe `pipe/1` (30 вызовов)** | 35.4 мс (`1.18 мс/вызов`) | 4.5 мс (`0.15 мс/вызов`) | **`~2.9 мс`** (`0.10 мс/вызов`) |
| **Защита от Memory Bomb** | 76 мс (V8 OOM) | 14 мс (лимит 32 MiB) | **`35 мс`** (жёсткий лимит `32 MiB` QuickJS) |

---

## Установка (единый MSI без зависимостей)

Скачайте установщик из [GitHub Releases](../../releases) (внутри `revit-bridge.exe` + собранные аддины под **Revit 2021–2027**):

- **Для одного пользователя (`PerUser`, без прав администратора):**
  Запустите `RevitBridge-v1.0.0-x64-PerUser.msi` — ставится в `%LocalAppData%\RevitBridge`, добавляет `revit-bridge` в User `PATH` и регистрирует `.addin` в `%AppData%\Autodesk\Revit\Addins\<год>`.
- **Корпоративный деплой / Intune / SCCM (`PerMachine`, тихая установка):**
  ```powershell
  msiexec /i RevitBridge-v1.0.0-x64-PerMachine.msi /qn
  ```
  Ставится в `%ProgramFiles%\RevitBridge`, добавляет `revit-bridge` в Machine `PATH` и регистрирует `.addin` в `%ProgramData%\Autodesk\Revit\Addins\<год>`.

### Подключение AI-клиента (11 клиентов из коробки)

```powershell
revit-bridge doctor
revit-bridge clients list
revit-bridge clients connect claude-code
```

Поддерживаемые клиенты (`--toolset code` по умолчанию или `--toolset full`):
`claude-desktop` · `claude-code` · `codex` · `cursor` · `vscode` · `windsurf` · `cline` · `roo-code` · `antigravity` · `opencode` · `zed` (атомарное обновление конфигов с `.bak`-резервированием).

---

## Пример Code Mode 2.0

Два основных MCP-инструмента (`revit_tools` + `revit_code_mode`) управляют **40 операциями Revit** (для прямых инструментов задайте `REVIT_BRIDGE_TOOLSET=full`). Типизированный `.d.ts` отдаётся через `revit_tools` (`format: "dts"`), команду `revit-bridge dts` и MCP-ресурс `revit://catalog.d.ts`:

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

## 7 слоёв безопасности

| Слой | Механизм | Как работает |
|---|---|---|
| **1. QuickJS Isolate** | Встроенный `rquickjs` | Ноль OS/FS/Net API в JS; лимит `32 MiB` RAM; стек `1 MiB`; прерывание по таймеру |
| **2. Roslyn Security Sandbox** | `ScriptSecurityAnalyzer.cs` (`SemanticModel`) | До компиляции блокирует `System.IO`, `System.Net`, `Process`, динамическую `Reflection`, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, `stackalloc` (**27/27 тестов**) |
| **3. Script-Level Dry-Run** | `dryRun: true` + `confirmToken` | Переводит записи в `preview`, привязывает одноразовый SHA-256 токен к скрипту и аргументам (5 мин) |
| **4. ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` | **1 Undo** (`TransactionGroup.Assimilate`), откат правок в соседних документах, `preserveElements` (20 000 ID), автооткат при warnings, `WorkflowLease`, запрет C# `Save/Sync/Close/Export` |
| **5. Корпоративные политики (GPO)** | `HKLM\Software\Policies\RevitBridge` | Централизованное управление `ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp` (только HKLM), `RedactPaths` |
| **6. Приватность и локальность** | Path Redaction + Ribbon Lock | Маскирует `%USERPROFILE%` → `<USERPROFILE>`, кнопка `Read-Only` на ленте, **0 телеметрии** |
| **7. Безопасность протокола** | MCP 2025-11-25 Annotations | Явные `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint` на всех инструментах |

---

## Сборка и проверка из исходников

Требования для сборки: Windows x64, Rust 1.85+ (MSVC Build Tools), .NET 8 и .NET 10 SDK, WiX Toolset v5.0.2 (для MSI).

```powershell
# 1. Тесты (11/11) и релизная сборка Rust MCP-сервера (1.48 МБ)
cargo test --workspace
cargo build --release --bin revit-bridge

# 2. Тесты C# Roslyn Security Sandbox (27/27)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release

# 3. Сборка всех 7 аддинов (2021-2027) и обоих MSI (PerUser + PerMachine)
.\installer\build-msi.ps1 -Version "1.0.0"

# 4. Перегенерация двуязычных SVG-диаграмм (только stdlib Python 3)
python .\tools\build_architecture.py
```

---

## Документация

- [Архитектура](docs/ARCHITECTURE.md)
- [Эмпирический бенчмарк: Rust vs C# vs Node.js](docs/BENCHMARK.md)
- [3-уровневое понимание 3D и Annotated Capture](docs/SPATIAL_3D.md)
- [7-слойная модель безопасности](docs/SECURITY.md)
- [Роадмап, разбор конкурентов и матрица «За / Против»](ROADMAP.md)
- [История изменений](CHANGELOG.md) · [Release Notes v1.0.0](RELEASE_NOTES.md) · [Лицензия MIT](LICENSE)

*Примечание: Python-помощники и pyRevit-скиллы вынесены за пределы ядра как опциональные внешние модули — базовый стек Revit Bridge их не требует.*
