# Revit Bridge

[English](README.md) · [Русский](README.ru.md) · [Роадмап и исследования](ROADMAP.md) · [История изменений](CHANGELOG.md) · [Сторонние компоненты](THIRD_PARTY.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Release](https://img.shields.io/badge/Release-v1.1.0-171717.svg)](https://github.com/nikolaikrasilnikov/Revit-Bridge/releases/tag/v1.1.0)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20%2B%20rvt--rs-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

Подключение AI-агентов к Autodesk Revit (**2021–2027**: `net48` / `net8.0-windows` / `net10.0-windows`) — **плюс офлайн-анализ `.rvt` файлов вообще без запуска Revit** — через **нативный Rust MCP-сервер без внешних зависимостей**, встроенную песочницу **QuickJS (`Code Mode 2.0`)**, движок **`rvt-rs`**, **on-demand SQLite / Model Diff / Excel-реестр замечаний**, **Win32 Named Pipe (`pipe/1`)** и защищённую **Roslyn-песочницей C#-надстройку**.

> **Ноль внешних рантаймов у пользователя:** не нужен Node.js, не нужен Python, не нужен `.NET SDK`, не нужен установленный Excel. Единый MSI-установщик (`PerUser` и `PerMachine` для Intune/SCCM), **0 телеметрии**, 100% локально по умолчанию (`stdio` + опциональный `--http` с Bearer-токеном), лицензия **MIT**.

![Архитектура Revit Bridge](docs/architecture/revit-bridge-ru.svg)

---

## Что нового в `v1.1.0`

- **Встроенное офлайн-чтение `.rvt` / `.rfa` (`rvt-rs`, Apache-2.0, zero `unsafe`):** `revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export` (**IFC4 / glTF / SVG / CSV**) + автоматический офлайн-фоллбэк в `revit_inspect_model`, если не указан `sessionId` — проверка 93-мегабайтной модели Revit 2025 за **~1.45 с** без запуска Revit.
- **On-Demand SQLite-снепшоты + `revit.sql` + Model Diff + Excel-реестр замечаний:** явные read-only снимки модели (`revit_snapshot_export` из живого Revit или офлайн из `.rvt` — **без фоновой синхронизации**, ноль рассинхрона в Worksharing), строго read-only `revit_sql`, сравнение версий модели по `UniqueId` (`revit_snapshot_diff`) и выгрузка оформленного **`.xlsx` реестра замечаний** (`revit_export_issues` с тёмной шапкой, автофильтром, цветовой кодировкой критичности; плюс OWASP-safe `.csv` и `.json`).
- **Opt-In Streamable HTTP + Bearer Auth:** `revit-bridge serve --http 127.0.0.1:8787 [--token <secret>]` с constant-time проверкой токена и защитой `Origin` от DNS-rebinding (по умолчанию остаётся чистый локальный `stdio` без открытых портов).
- **MCP Elicitation (`2025-11-25`) поверх `confirmToken`:** автоопределение `clientCapabilities.elicitation` при `initialize` и передача нативной схемы подтверждения рядом с одноразовым SHA-256 `confirmToken`.
- **Ручная проверка обновлений:** `revit-bridge check-update` и `revit-bridge doctor --check-update` (никогда не ходит в сеть в фоне при работе MCP — 0 телеметрии сохраняется).
- **Безопасное фоновое открытие (`background: true`, `minimized: true`, `worksets: "close_all"`, `openDialogPolicy: "auto"`):** запускает Revit свёрнутым без перехвата фокуса, открывает модели без UI/VRAM-нагрузки, выставляет `IgnoreExtensibleStorageSchemaConflict = true`, безопасно пропускает allowlist некритичных окон при открытии/апгрейде (никогда не закрывая ошибки и неизвестные диалоги) и возвращает `openDiagnostics`.

---

## Почему Revit Bridge не такой, как остальные Revit MCP

Большинство MCP-серверов для Revit строятся по одной из двух крайностей: либо вываливают агенту **50–80 плоских CRUD-инструментов** (сжигая контекст и ломаясь на нестандартной задаче), либо открывают **голый `execute_code` на C#** поверх Node.js/Python без изоляции файловой системы и без понимания 3D-геометрии.

**Revit Bridge спроектирован иначе — вокруг пяти инженерных принципов:**

1. **Code Mode 2.0 вместо свалки из 60 тулов (подход Cloudflare для BIM):** агент получает всего **2 основных инструмента** (`revit_tools`, `revit_code_mode`) и компактный автогенерируемый TypeScript `.d.ts` на **48 операций** (-70% токенов против сырых JSON Schema). Промежуточные циклы, фильтрация 2 000 элементов и агрегация крутятся **внутри локальной JS-песочницы**, а в контекст LLM возвращается только сжатый итог.
2. **Почему именно JavaScript для оркестрации ИИ:** JavaScript/TypeScript — язык №1 по объёму и качеству в обучающих выборках всех современных LLM (Claude, Gemini, GPT). Агенты пишут на нём циклы, `async/await` и обработку JSON почти без синтаксических ошибок — значительно надёжнее, чем цепочки из 15 последовательных RPC-вызовов.
3. **Почему Rust + встроенный QuickJS + `rvt-rs`, а не Node.js, Python или 100% C#:**
   - **Против Node.js / Python:** пользователю не нужно ставить Node.js 22+ или Python-окружение; уходит небезопасный `node:vm` и 245 мс холодного старта.
   - **Против 100% C# для MCP-хоста:** мы собрали прототипы на всех стеках и прогнали их на одном стенде (таблица ниже). **Rust + QuickJS** дал холодный старт **~5–6 мс** (в 20–46× быстрее C#/Node), память **~5 МБ** (в 10–16× меньше), стабильный `p95` без GC-пауз, жёсткий C-лимит кучи `32 MiB` и позволил вшить прямо в один статический `.exe` (**`14.1 МБ`** целиком, при ядре всего `1.48 МБ`) офлайн-парсер `.rvt` (`rvt-rs`), встроенный SQLite и генератор Excel `.xlsx` без единой внешней зависимости.
   - **Почему аддин остаётся на C#:** Revit API работает внутри процесса `Revit.exe` на `.NET` (`net48` / `net8` / `net10`). Каждый язык делает то, в чём он лучший: **Rust** — сверхлёгкий мгновенный MCP-оркестратор, QuickJS, офлайн-`.rvt` и SQLite/Excel; **C#** — нативный исполнитель внутри Revit с `Roslyn Security Sandbox` и `ExecutionGuard`.
4. **3-уровневое понимание 3D в миллиметрах (для LLM) + инженерные скрины (для человека):** вместо сырых ревитовских футов и мегабайтных дампов агент читает оси, уровни, комнаты и примитивы в **мм**, а для отчётов человеку и самопроверки снимает кадры в стиле Navisworks/Solibri (`highlight` + `dimOthers` + `autoZoom` + `#1..#N` + встроенная Studio-легенда).
5. **On-Demand снепшоты вместо вечной фоновой синхронизации SQLite:** фоновый кэш неизбежно разъезжается с живой многопользовательской моделью (Worksharing). Явный `revit_snapshot_export` фиксирует точную точку отсчёта для `revit_sql`, `revit_snapshot_diff` и Excel-реестра замечаний.

---

## Подробный разбор каждого блока со схемы архитектуры

### Зона 1 — AI-клиент (`11 поддерживаемых клиентов`)

| Блок на схеме | Что это | Зачем нужно и какую проблему решает |
|---|---|---|
| **AI-агент** | Claude Desktop / Code, Cursor, Codex CLI, VS Code Copilot, Windsurf, Cline, Roo Code, Antigravity, OpenCode, Zed. | Постановщик задачи: формулирует план, запрашивает контекст модели, пишет короткий JS-сценарий для Code Mode и проверяет итог. |
| **Протокол MCP 2025-11-25** | Локальный `stdio` (или опциональный Streamable HTTP + Bearer) JSON-RPC 2.0 с **Tool Annotations**, **Elicitation** и **MCP Resources** (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`). | Единый стандарт подключения: клиенты сами отличают безопасное чтение от записи, показывают нативные диалоги подтверждения и читают схему/политику напрямую. |
| **Skills и Team Packs** *(опционально)* | Инструкции для агента (`SKILL.md`) и переносимые командные паки C#-процедур `.mcptools.json`. | Позволяют закрепить стандарты конкретной компании (АГР, аудит, оформление) и делиться готовыми проверенными инструментами внутри BIM-отдела. |

### Зона 2 — Локальный Rust MCP-сервер (`revit-bridge.exe`, 0 внешних зависимостей)

| Блок на схеме | Что это | Зачем нужно и какую проблему решает |
|---|---|---|
| **Code Mode 2.0** *(ключевой контур изоляции)* | Встроенный движок **QuickJS (`rquickjs`)** + автогенерируемый `.d.ts` на **48 операций**. | Экономит ~70% токенов на описаниях тулов, убирает 10–20 лишних раунд-трипов LLM и полностью изолирует JS: ноль доступа к ФС/сети/процессам, жёсткие лимиты `32 MiB` RAM, `1 MiB` стека и прерывание по таймеру. |
| **Цикл Dry-Run → Confirm → Commit** | Режим `revit_code_mode({ code, dryRun: true })` + одноразовый SHA-256 `confirmToken` (TTL 5 мин) + схема MCP Elicitation. | Снимает страх пускать ИИ в живую модель: в `dryRun` все записи переводятся в `preview` (откат в Revit), агент показывает сводный diff, а коммит возможен только с токеном, привязанным к точному тексту скрипта. |
| **Offline RVT (`rvt-rs`)** | Чистый Rust (`#![forbid(unsafe_code)]`) парсер `.rvt`/`.rfa` и экспортёр (`revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export`). | Позволяет за секунду проверить версию Revit, Worksharing, метаданные, элементы и выгрузить IFC4/glTF/SVG/CSV **вообще не открывая Revit**. |
| **SQLite и Excel** | Встроенный `rusqlite` + `rust_xlsxwriter` (`revit_snapshot_export`, `revit_sql`, `revit_snapshot_diff`, `revit_export_issues`). | Даёт мгновенные read-only SQL-выборки, сравнение версий модели по `UniqueId` (Model Diff) и готовый оформленный **`.xlsx`-реестр замечаний** для ГИПа, ГАПа и подрядчиков. |
| **Безопасность и политики** | Чтение политик Windows Registry (`HKLM\Software\Policies\RevitBridge`), **Path Redaction** (`%USERPROFILE%` → `<USERPROFILE>`), замок `Read-Only`, **0 телеметрии**. | Корпоративный комплаенс: ИТ-отдел через GPO/Intune может заблокировать запись или произвольный C#, а имена пользователей и локальные пути не утекают в облако LLM. |
| **Транспорт и очередь** | Нативный **Win32 Named Pipe (`pipe/1`, `0.1 мс`)** + отказоустойчивая файловая очередь (`pending / claims / results`). | Мгновенное пробуждение Revit и доставка результата без задержек; если UI Revit занят модальным окном или перезагружается, состояние заданий сохраняется на диске и не теряется. |

### Зона 3 — Autodesk Revit (`2021–2027 · net48 / net8 / net10`)

| Блок на схеме | Что это | Зачем нужно и какую проблему решает |
|---|---|---|
| **Roslyn Security Sandbox** *(ключевой контур изоляции)* | Статический анализатор `ScriptSecurityAnalyzer.cs` на базе Roslyn `SemanticModel`, запускаемый **до** `Emit()` каждой C#-сборки. | Устраняет главную уязвимость всех C# Revit MCP: жёстко блокирует `System.IO`, `System.Net`, `Process`, динамическую `Reflection`/загрузку сборок, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern` и `stackalloc` (**27/27 автотестов**). |
| **ExecutionGuard** | Оболочка исполнения `ExecutionGuard.cs` + AST-переписчик `GuardRewriter`. | Оборачивает правки в **1 Undo** (`TransactionGroup.Assimilate`), блокирует случайные `Save/Sync/Close/Export` из C#, откатывает запись в соседних документах, охраняет до **20 000 `preserveElements`**, откатывает транзакцию при любых warnings без явного разрешения и держит `WorkflowLease`. |
| **Spatial 3D (мм)** | `SpatialContext.cs` — Уровень 1 (`revit_model_summary`) и Уровень 2 (`revit_spatial_query`). | Переводит внутренние футы Revit в **миллиметры и м²**, строит топологию `Уровни → Оси → Комнаты → Элементы`, автоматически вычисляет ближайшую ось (`nearestGrid: "3/E"`) и добавляет языко-независимый `builtInCategory` (`OST_Walls`) для русской и любой другой локализации Revit. |
| **Annotated Capture** | `AnnotatedCapture.cs` — Уровень 3 (`revit_capture_view` v2) внутри откатываемой транзакции. | Создаёт наглядные снимки для инженера и визуальной самопроверки LLM: цветные группы `highlight`, приглушение модели и текстовых выносок (`dimOthers`), авто-зум (`SectionBox` / `CropBox` + `AnnotationCropActive`), откалиброванные маркеры `#1..#N` и **встроенную Studio-легенду** внизу PNG. При `returnImage: false` тратит **0 токенов** LLM. |
| **On-Demand Snapshot** | `SnapshotExporter.cs` (`snapshot_export`) — строго read-only, без транзакций. | Выгружает нормализованные `levels`, `rooms`, `elements` (в мм/м²/м³) и `warnings` в JSON для мгновенной индексации в SQLite на стороне Rust — без блокировок Worksharing и без устаревающего фонового кэша. |
| **Модель Revit (RVT)** | Живой документ Revit + встроенный **Revit Bridge Studio UI** (вкладка ленты, `My Tools`, кнопка `Read-Only`, темы Light/Dark). | Всё работает прямо с открытой моделью без конвертаций, а сохранённые агентом удачные C#-инструменты можно запускать с ленты Revit уже без ИИ. |
| **Обратная связь** *(пунктир внизу)* | Возврат сжатых примитивов в мм, результатов SQLite/Diff/XLSX, PNG + легенды `#1..#N`, diff-отчёта и квитанции задания. | Замыкает петлю «прочитал → проверил → скорректировал», не засоряя контекст агента лишними мегабайтами данных. |

---

## Как это работает (4 рабочих цикла)

![Рабочие циклы агента Revit Bridge](docs/architecture/revit-bridge-cycles-ru.svg)

1. **Цикл понимания 3D (Чтение · минимум токенов):** `.d.ts`-поиск → `model_summary` (скелет здания в мм за ~500–1500 токенов) → `spatial_query` (локальный срез в мм по комнате/осям/радиусу) → `capture_view` (подсветка + `#1..#N` + Studio-легенда для проверки глазами или отчёта человеку).
2. **Цикл безопасной правки (Запись · 1 Undo):** `revit_code_mode(dryRun: true)` → `Roslyn Sandbox` + `preview`-откат → отчёт diff + одноразовый `confirmToken` (5 мин) / Elicitation → подтверждение → атомарный `Commit` как **1 Undo**.
3. **Цикл пакетного моделирования (Chunks):** `revit_model_chunks` → адаптивные порции по ~500 мс (Revit UI остаётся отзывчивым) → охрана до 20 000 `ID+UniqueId` + откат при warnings → контрольная точка и независимая проверка `verifyCode`.
4. **Цикл офлайн-анализа и аудита (Без Revit / On-Demand SQLite):** `rvt-rs` офлайн-чтение `.rvt` или живой `snapshot_export` → индексный `.sqlite` (без фонового рассинхрона) → read-only `revit_sql` и `revit_snapshot_diff` (сверка v1 vs v2) → оформленный `.xlsx`-реестр замечаний в связке со скринами Annotated Capture.

---

## Эмпирические замеры: почему выбран Rust + QuickJS

Перед переписыванием мы собрали **рабочие прототипы на всех трёх стеках** (Node.js 24, .NET 8 + Jint, Rust + Boa, и финальный Rust + QuickJS) и прогнали единый стенд [bench.mjs](docs/BENCHMARK.md) на Windows x64:

| Стек | Размер на диске | Холодный старт MCP (медиана / p95) | RAM (Idle → Peak) | Code Mode (5 вызовов) | 2000 BIM-эл. в JS (мед. / p95) | Named Pipe (30 вызовов) | Защита: `while(true)` | Защита: Memory Bomb |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Node.js 24** (`server.mjs` + `node:vm`) | 105.1 МБ (`node.exe` + `node_modules`) | 244.9 / 249.0 мс | 73.9 МБ | 22.06 мс | 22.1 / 23.7 мс | 35.36 мс (`1.18 мс/вызов`) | 412 мс (timeout) | 76 мс (V8 OOM) |
| **C# .NET 8 Full + Jint** (single-file) | 33.9 МБ (1 `.exe`) | 102.2 / 105.3 мс | 51.0 → 94.5 МБ | 0.43 мс | 12.5 / 44.4 мс | 4.49 мс (`0.15 мс/вызов`) | 37 мс (stmt cap) | 14 мс (`32 MiB` cap) |
| **C# .NET 8 Trimmed + Jint** (single-file) | 11.2 МБ (1 `.exe`) | 173.7 / 179.7 мс | 28.9 → 58.6 МБ | 0.44 мс | 16.6 / 46.2 мс | 5.62 мс (`0.19 мс/вызов`) | 40 мс (stmt cap) | 15 мс (`32 MiB` cap) |
| **Rust 1.100 + Boa JS** (прототип) | 7.6 МБ (1 `.exe`) | 3.4 / 4.9 мс | 5.2 → 8.8 МБ | 0.66 мс | 7.0 / 7.5 мс | 2.94 мс (`0.10 мс/вызов`) | 3 мс (loop cap) | 1506 мс (только timeout*) |
| **Rust + QuickJS (`v1.0` ядро)** | **`1.48 МБ`** (1 `.exe`, 0 deps) | **`5.3 / 8.1 мс`** (46× быстрее) | **`4.9 → 5.8 МБ`** | **`~0.7 мс`** | **`0.77 мс`** (JS-агрегация) | **`~2.9 мс`** (`0.10 мс/вызов`) | **`250 мс`** (точно по `timeoutMs`) | **`35 мс`** (`32 MiB` cap, жив) |
| **Rust + QuickJS + `rvt-rs` + SQLite + Excel (`v1.1` полный)** | **`14.1 МБ`** (1 `.exe`, 0 deps) | **`~6 мс`** | **`~5–6 МБ`** idle | **`~0.7 мс`** | **`0.77 мс`** | **`~2.9 мс`** (`0.10 мс/вызов`) | **`250 мс`** (точно по `timeoutMs`) | **`35 мс`** (`32 MiB` cap, жив) |

*\*Даже со встроенным офлайн-парсером `.rvt`/IFC4 (`rvt-rs`), полным SQLite, нативным генератором `.xlsx` и QuickJS VM внутри одного статического `.exe`, бинарник `v1.1` весит **`14.1 МБ`** — в **7.5× меньше Node.js** и в **2.4× меньше полного `.NET 8` single-file** (при желании собирается без `rvt-rs` флагом `--no-default-features`).*

---

## Установка (единый MSI без зависимостей)

Скачайте установщик из [GitHub Releases](https://github.com/nikolaikrasilnikov/Revit-Bridge/releases/latest) (внутри `revit-bridge.exe` + собранные аддины под **Revit 2021–2027**):

- **Для одного пользователя (`PerUser`, без прав администратора):**
  Запустите `RevitBridge-v1.1.0-x64-PerUser.msi` — ставится в `%LocalAppData%\RevitBridge`, добавляет `revit-bridge` в User `PATH` и регистрирует `.addin` в `%AppData%\Autodesk\Revit\Addins\<год>`.
- **Корпоративный деплой / Intune / SCCM (`PerMachine`, тихая установка):**
  ```powershell
  msiexec /i RevitBridge-v1.1.0-x64-PerMachine.msi /qn
  ```
  Ставится в `%ProgramFiles%\RevitBridge`, добавляет `revit-bridge` в Machine `PATH` и регистрирует `.addin` в `%ProgramData%\Autodesk\Revit\Addins\<год>`.

### Подключение AI-клиента (11 клиентов) и CLI-утилиты

```powershell
revit-bridge doctor
revit-bridge clients list
revit-bridge clients connect claude-code

# Опционально: ручная проверка обновлений (0 фоновой телеметрии)
revit-bridge check-update

# Опционально: Streamable HTTP с Bearer-токеном (по умолчанию — чистый stdio)
revit-bridge serve --http 127.0.0.1:8787 --token my-secret-token
```

Поддерживаемые клиенты (`--toolset code` по умолчанию или `--toolset full`):
`claude-desktop` · `claude-code` · `codex` · `cursor` · `vscode` · `windsurf` · `cline` · `roo-code` · `antigravity` · `opencode` · `zed` (атомарное обновление конфигов с `.bak`-резервированием).

---

## Пример Code Mode 2.0 (Офлайн `.rvt` + SQLite + Excel-реестр)

![Как работает Code Mode 2.0](docs/architecture/revit-bridge-code-mode-ru.svg)

```javascript
// 1. Инспекция 93 МБ .rvt файла вообще без запуска Revit
const info = await revit.offlineInspect({ path: "Models/Snowdon.rvt" });

// 2. Снепшот в SQLite, read-only SQL и выгрузка оформленного Excel-реестра замечаний
const snap = await revit.snapshotExport({ offlinePath: "Models/Snowdon.rvt", snapshotName: "v2" });
const missingTypes = await revit.sql({
  snapshotId: snap.snapshotId,
  query: "SELECT id, category, level FROM elements WHERE type_name IS NULL LIMIT 50"
});
await revit.exportIssues({
  path: "Reports/qc-issues.xlsx",
  format: "xlsx",
  issues: missingTypes.rows.map((r, i) => ({
    id: `QC-${i + 1}`,
    severity: "Medium",
    category: r.category,
    elementIds: [r.id],
    level: r.level,
    title: "Пустой тип элемента",
    description: "У элемента не заполнен Type Name"
  }))
});
return { version: info.revitVersion, issuesFound: missingTypes.rowCount };
```

---

## 7 слоёв безопасности

| Слой | Механизм | Как работает |
|---|---|---|
| **1. QuickJS Isolate** | Встроенный `rquickjs` | Ноль OS/FS/Net API в JS; лимит `32 MiB` RAM; стек `1 MiB`; прерывание по таймеру |
| **2. Roslyn Security Sandbox** | `ScriptSecurityAnalyzer.cs` (`SemanticModel`) | До компиляции блокирует `System.IO`, `System.Net`, `Process`, динамическую `Reflection`, `DllImport`/`Marshal`, `Registry`, `Environment.Exit`/env vars, `unsafe`, `extern`, `stackalloc` (**27/27 тестов**) |
| **3. Script-Level Dry-Run** | `dryRun: true` + `confirmToken` + Elicitation | Переводит записи в `preview`, привязывает одноразовый SHA-256 токен к скрипту и аргументам (5 мин) |
| **4. ExecutionGuard** | `ExecutionGuard.cs` + `GuardRewriter` | **1 Undo** (`TransactionGroup.Assimilate`), откат правок в соседних документах, `preserveElements` (20 000 ID), автооткат при warnings, `WorkflowLease`, запрет C# `Save/Sync/Close/Export` |
| **5. Корпоративные политики (GPO)** | `HKLM\Software\Policies\RevitBridge` | Централизованное управление `ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp` (только HKLM), `RedactPaths` |
| **6. Приватность и Read-Only** | Path Redaction + Ribbon Lock + Read-Only SQL | Маскирует `%USERPROFILE%` → `<USERPROFILE>`, кнопка `Read-Only` на ленте, `SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only=ON`, **0 телеметрии** |
| **7. Безопасность протокола и HTTP** | MCP 2025-11-25 Annotations + HTTP Auth | Явные `readOnlyHint`/`destructiveHint`, чистый `stdio` по умолчанию, constant-time Bearer и проверка localhost `Origin` для opt-in `--http` |

---

## Сборка и проверка из исходников

Требования для сборки: Windows x64, Rust 1.85+ (MSVC Build Tools), .NET 8 и .NET 10 SDK, WiX Toolset v5.0.2 (для MSI).

```powershell
# 1. Тесты (18/18) и релизная сборка Rust MCP-сервера
cargo test --workspace
cargo build --release --bin revit-bridge

# 2. Тесты C# Roslyn Security Sandbox и OpenDialogPolicy (34/34)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release

# 3. Сборка всех 7 аддинов (2021-2027) и обоих MSI (PerUser + PerMachine)
.\installer\build-msi.ps1 -Version "1.1.0"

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
- [История изменений](CHANGELOG.md) · [Release Notes v1.1.0](RELEASE_NOTES.md) · [Сторонние компоненты](THIRD_PARTY.md) · [Лицензия MIT](LICENSE)
