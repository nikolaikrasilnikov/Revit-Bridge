# Architecture — `revit-bridge-rs` (v1.0)

`revit-bridge-rs` разделяет систему на два строго изолированных процесса с чёткой границей ответственности:
1. **Rust MCP Core (`revit-bridge-mcp.exe`)** — сверхлёгкий нативный MCP-сервер (единый `.exe` без внешних зависимостей), отвечающий за протокол MCP, Code Mode 2.0, политики безопасности, редактирование путей, выдачу `confirmToken` и транспорт до Revit.
2. **C# Guarded Add-in (`Revit 2021–2026`)** — тонкий защищённый плагин внутри процесса `Revit.exe`, отвечающий исключительно за выполнение валидированных операций на UI-потоке Revit, Roslyn-песочницу, `ExecutionGuard`, пространственные запросы и рендеринг аннотированных кадров.

---

## 1. High-Level Topology

```mermaid
flowchart LR
    Client["AI Client (Claude / Cursor / Codex / 10+ clients)"]
    subgraph RustCore["Rust MCP Core (revit-bridge-mcp.exe, ~7.6 MB, 0 deps)"]
        Stdio["MCP JSON-RPC 2.0 (stdio)"]
        Policy["HKLM GPO & Path Redaction"]
        Confirm["ConfirmToken Ledger (5m TTL)"]
        JS["Isolated JS Sandbox (Boa / rquickjs 32 MiB)"]
        PipeClient["Named Pipe Client (pipe/1) + Queue Fallback"]
    end
    subgraph RevitProc["Autodesk Revit 2021-2026 (Revit.exe)"]
        PipeSrv["Named Pipe Server (pipe/1) + ExternalEvent"]
        Roslyn["Roslyn Security Sandbox (SemanticModel)"]
        Guard["ExecutionGuard (1 Undo, 20k Guard, Warning Rollback)"]
        Ops["BIM Ops: Scene Graph, Spatial Queries (mm), Annotated Capture"]
        UI["Revit Bridge Ribbon Studio UI (1-click Read-Only)"]
    end

    Client <-->|"MCP stdio + Tool Annotations + Resources"| Stdio
    Stdio --> Policy
    Policy --> Confirm
    Confirm --> JS
    JS -->|"revit.call(op, args)"| PipeClient
    PipeClient <-->|"\\.\pipe\RevitBridge... (~0.10 ms/call)"| PipeSrv
    PipeSrv --> Roslyn
    Roslyn --> Guard
    Guard --> Ops
    UI -.->|"Read-Only Lock / Session Control"| Guard
```

---

## 2. Core Components

### 2.1. Rust MCP Core (`revit-bridge-mcp`)
- **Zero-dependency single binary:** компилируется в статический `revit-bridge-mcp.exe` (~7.6 MB, холодный старт ~3.42 ms, ~5.2 MB idle RAM — см. [BENCHMARK.md](BENCHMARK.md)). Полностью устраняет зависимость от `Node.js 22+` и `node_modules`.
- **MCP Protocol Layer (JSON-RPC 2.0 over stdio):**
  - **Code Mode First:** по умолчанию экспонирует минимальный набор оркестрационных инструментов (`revit_tools`, `revit_code_mode` + базовые служебные вызовы), сокращая контекстный шум и число round-trip между LLM и сервером. Режим `REVIT_BRIDGE_TOOLSET=full` остаётся доступен для клиентов, которым нужны плоские инструменты.
  - **Tool Annotations:** каждый инструмент размечается метаданными MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`), чтобы клиенты применяли корректные политики подтверждения.
  - **MCP Resources:** состояние активных сессий, список открытых документов, сгенерированные `.d.ts` схемы и read-only сводки экспонируются через URI-ресурсы (`revit://sessions`, `revit://schema/code-mode.d.ts`, `revit://policy`).
- **Policy & Privacy Gate:** при старте и перед каждым вызовом применяет корпоративные политики Windows Registry `HKLM` (приоритет выше пользовательских настроек) и редактирует локальные/UNC-пути в ответах (см. [SECURITY.md](SECURITY.md)).
- **ConfirmToken Ledger:** хранит in-memory токены подтверждения с `TTL = 5 минут`, привязанные к `(sessionId, documentId, scriptHash, policyVersion)`.

### 2.2. Isolated JS Runtime (Code Mode 2.0)
- **Автогенерируемый `.d.ts` контракт:** Rust-сервер формирует актуальное TypeScript-описание всех доступных `revit.call(...)` операций и их параметров. Агент читает контракт один раз и пишет типобезопасные скрипты без галлюцинаций аргументов.
- **Полная изоляция от хоста:** в отличие от `node:vm`, встроенный JS-движок не имеет доступа к `fs`, `net`, `child_process`, `process`, `require`, `fetch` или переменным окружения. Единственная внешняя точка входа — строго типизированный мост `revit.call(operation, payload)`.
- **Движок и лимиты ресурсов:**
  - В `v1.0-alpha` протестирован и используется чистый Rust-движок **Boa JS** (лимит итераций цикла `200 000` — отсечка бесконечного цикла за 3 ms, wall-clock таймаут).
  - Целевой production-движок `v1.0` — **QuickJS (`rquickjs`)**, добавляющий детерминированный жёсткий лимит памяти кучи **32 MiB** (`JS_SetMemoryLimit`) и прерывание по прерыванию/таймеру (`JS_SetInterruptHandler`), закрывая memory-bomb DoS на уровне аллокатора.

### 2.3. IPC Transport: Named Pipe `pipe/1` + Durable File Queue Fallback
- **Основной канал (`pipe/1`):** локальный Windows Named Pipe (`\\.\pipe\RevitBridge_<session>`) с ACL текущего пользователя. Формат — newline-delimited JSON. В Rust 30 последовательных вызовов проходят за **2.94 ms** (**0.10 ms/call**).
- **Откат на файловую очередь и `revit_job`:** если канал занят длительной операцией (открытие тяжёлой модели, массовый экспорт IFC, перестроение геометрии), запрос автоматически обслуживается через durable file queue с асинхронным опросом `revit_job`, не блокируя MCP stdio и работая одинаково стабильно во всех AI-клиентах (в отличие от пока нестабильных MCP Tasks).

### 2.4. C# Guarded Add-in (`Revit 2021–2026`)
- **Мультитаргетинг:**
  - `net48` — Revit 2021, 2022, 2023, 2024;
  - `net8.0-windows` — Revit 2025, 2026;
  - *(v1.1)* `net10.0` — Revit 2027.
- **UI-Thread Marshaling:** все обращения к Revit API проходят строго через `IExternalEventHandler` без нарушения потоковой модели Revit.
- **Roslyn Security Sandbox:** перед выполнением любого динамического C#-кода строится `CSharpCompilation`, и статический анализатор на базе `SemanticModel` проверяет все символы, типы и вызовы по allowlist/denylist. Опасный код отклоняется до `Emit()` (см. [SECURITY.md](SECURITY.md)).
- **`ExecutionGuard`:**
  - оборачивает все изменения одного запроса в единую `TransactionGroup` с `Assimilate()` (**1 Undo**);
  - отслеживает количество удаляемых/изменяемых элементов (**Preservation Guard 20k**);
  - подключает `IFailuresPreprocessor` для автоматического отката при критических предупреждениях и подавления зависающих модальных окон;
  - держит `WorkflowLease` для последовательного исполнения операций и уважает 1-click `Read-Only` переключатель на ленте Revit Bridge Studio UI.
- **BIM Engine:** реализует `revit_model_summary` (BIM Scene Graph в мм), пространственные запросы (`in_room`, `near_element`, `in_box_mm`, `in_grid_box`) и Human-First Annotated Capture (см. [SPATIAL_3D.md](SPATIAL_3D.md)).

### 2.5. Decoupled Add-ons & Future `rvt-rs` Synergy
- **Python / pyRevit вынесены из ядра:** базовый стек v1.0 не требует Python. Внешние скрипты и pyRevit-интеграции поставляются отдельными опциональными аддонами.
- **Будущая синергия (`v1.1`):** Rust-ядро позволяет встроить нативный офлайн-парсер `.rvt` (`rvt-rs`) для чтения `BasicFileInfo`, рабочих наборов и метаданных модели без запуска `Revit.exe`.

---

## 3. Single-Turn Dry-Run & Commit Lifecycle

**Ненарушимое правило Revit API:** нельзя открывать `TransactionGroup` на одном ходе LLM, возвращать предпросмотр агенту и ждать подтверждения на следующем ходе. Открытая транзакция замораживает UI Revit, ломает стек Undo и создаёт блокировки Worksharing.

Поэтому двухфазное подтверждение в `revit-bridge-rs` работает строго как **два независимых одноходовых прогона**:

```mermaid
sequenceDiagram
    participant LLM as AI Agent
    participant Rust as Rust MCP Core
    participant Revit as C# Guarded Add-in

    LLM->>Rust: revit_code_mode(code, dryRun=true)
    Rust->>Rust: Validate Policy (HKLM GPO) + Run JS Isolate
    Rust->>Revit: pipe/1 batch plan (mode=dry_run)
    Revit->>Revit: Open TransactionGroup -> Execute -> Compute Diff & Warnings
    Revit->>Revit: RollBack() immediately (model untouched!)
    Revit-->>Rust: Diff report (created/modified/deleted, warnings)
    Rust->>Rust: Mint confirmToken (5m TTL, bound to doc + planHash)
    Rust-->>LLM: Redacted diff + confirmToken

    Note over LLM,Revit: Model has NO open transaction between LLM turns

    LLM->>Rust: revit_code_mode(code, confirmToken=tok)
    Rust->>Rust: Verify token TTL, planHash, sessionId, HKLM policy
    Rust->>Revit: pipe/1 batch plan (mode=commit)
    Revit->>Revit: ExecutionGuard: TransactionGroup -> Execute -> Assimilate() (1 Undo)
    Revit-->>Rust: Commit result + element IDs
    Rust-->>LLM: Redacted result
```

---

## 4. Planned v1.1 Extensions (Zero Architectural Debt)

Архитектурные швы заложены заранее, без реализации лишнего в v1.0:
- **On-Demand SQLite Snapshot (`revit_snapshot_export`):** явная одноразовая выгрузка таблицы элементов/параметров/геометрии в локальный `.sqlite` файл по запросу агента (осознанно **не** always-on фоновая синхронизация, чтобы исключить stale cache в Worksharing). Поверх файла Rust-ядро сможет напрямую выполнять `revit.sql`, diff двух версий и генерацию Excel-реестра замечаний.
- **Streamable HTTP + Bearer:** дополнительный транспортный адаптер рядом со stdio в `revit-bridge-mcp`, выключенный по умолчанию.
- **MCP Elicitation:** прогрессивное улучшение поверх `confirmToken` для клиентов, поддерживающих интерактивные запросы подтверждения в протоколе MCP.
