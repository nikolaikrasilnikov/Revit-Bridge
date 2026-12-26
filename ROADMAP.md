# Revit Bridge v1.1 (`revit-bridge-rs`) — Roadmap & Architectural Decisions

> **Цель v1.0:** перенести MCP-ядро Revit Bridge на единый статический Rust-бинарник без внешних зависимостей, закрыть все архитектурные и security-пробелы, выявленные внешним аудитом и сравнением с конкурентами, и заложить стандарт 3-уровневого понимания 3D BIM-моделей для AI-агентов.

Связанные спецификации:
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Rust MCP Core, изолированный JS-движок, Named Pipe `pipe/1`, C# Guarded Add-in
- [docs/BENCHMARK.md](docs/BENCHMARK.md) — эмпирический бенчмарк Rust vs C# (.NET 8) vs Node.js 24
- [docs/SPATIAL_3D.md](docs/SPATIAL_3D.md) — 3-уровневая архитектура понимания 3D-модели и токен-экономика
- [docs/SECURITY.md](docs/SECURITY.md) — Defense-in-Depth: JS Isolate, Roslyn Sandbox, Dry-Run + Confirm Token, GPO, Path Redaction

---

## 1. Аудит конкурентов и разбор внешней критики (почему создан v1.0)

### 1.1. Внешний аудит предыдущего поколения Revit-Bridge

При внешнем инженерном аудите предыдущей версии Revit-Bridge (по публичному `README.md`) проект получил следующие оценки:

| Критерий | Оценка v0.x | Главная причина критики |
|---|---:|---|
| **Безопасность (Security)** | **2 / 5** | Явная оговорка в README: откат модели не песочит произвольный C# (`System.IO`, сеть, процессы); JS Code Mode крутился в `node:vm`; отсутствовало описание политик GPO, редактирования путей и `confirmToken`. |
| **Установка (Install)** | **3 / 5** | Трёхстековый порог входа: требовался **Node.js 22+**, .NET 8 SDK (при сборке из исходников) и опциональный Python/pyRevit. Нет корпоративного MSI для Intune/SCCM. |
| **Экосистема (Ecosystem)** | **3 / 5** | Из коробки поддерживались 4 AI-клиента (`Claude Desktop`, `Claude Code`, `Codex CLI`, `Cursor`) без единого автоконфигуратора под 10+ клиентов, без Tool Annotations и MCP Resources. |
| **Лицензия** | **Не выбрана** | В README прямо значилось *«No license for the owner's source has been selected»* — юридический блокер для любого корпоративного внедрения. |

### 1.2. Сравнение с ключевыми конкурентами

| Решение | Security / Install / Eco | Сильные стороны, которые стоит учесть | Ограничения / слабые места |
|---|---:|---|---|
| **Model MCP** (Д. Шарафутдинов) | **5 / 5 / 5** | Лицензия MIT; MSI-установщик для Intune/SCCM; 1 Undo; `dry_run`; `confirmToken` (5 мин); скрытие локальных путей (`redact paths`); корпоративная политика `HKLM ExecuteCode`; снепшоты; Excel-реестр замечаний; опциональный SSH/HTTP. | Нет Code Mode-оркестрации в одном вызове (больше round-trip и расход контекста на цепочках), нет визуального Ribbon Studio UI внутри Revit. |
| **DraftCodeLab/revit-mcp** | **4 / 4 / 4** | 100% C#; единый `.exe` без Node.js; широкий охват Revit **2019–2027**; SQLite Read-Model для быстрых запросов; автонастройка под **10 AI-клиентов**. | Фоновая синхронизация SQLite рискует отдавать устаревший кэш при Worksharing; нет встроенного JS Code Mode для локальной агрегации больших выборок. |
| **Nonica Revit MCP** | **3 / 5 / 4** | Очень простая установка для конечного BIM-пользователя, понятный UX. | Ограниченная глубина безопасности и корпоративного контроля (GPO/sandbox/Code Mode). |
| **Autodesk Revit MCP Server** | **4 / 4 / 3** | Официальная поддержка вендора, доверие со стороны Enterprise IT. | Доступен только с **Revit 2027.2+**, закрытая/ограниченная экосистема и медленный цикл развития под реальные BIM-воркфлоу. |
| **Revit Bridge v1.0 (`revit-bridge-rs`)** *(цель)* | **5 / 5 / 5** | Единый 7.6 MB Rust `.exe` (0 зависимостей) + C# Add-in (2021–2026, v1.1: 2027); Code Mode 2.0 (`.d.ts` + isolated JS); Roslyn Security Sandbox; Script-Level Dry-Run + `confirmToken` (5м) + 1 Undo; HKLM GPO + Path Redaction; 3-уровневое понимание 3D + Annotated Capture; MIT + MSI + 10+ клиентов. | Требует строгой дисциплины против раздувания скоупа (см. раздел 3). |

### 1.3. Главный инженерный инсайт аудита

Разбор критики показал ровно две равнозначные половины проблемы:

1. **«Скрытые защиты» (~50% просадки оценки):** внутри C#-аддина уже работали серьёзные механизмы защиты — `ExecutionGuard` (схлопывание правок в **1 Undo**), режим `preview`, Roslyn AST rewriter, защита сохранности модели (`preservation 20k` элементов), откат при критических предупреждениях (`warning rollback`) и `WorkflowLease`. Однако они почти не были отражены в публичной документации и спецификации безопасности.
2. **Реальные технические пробелы (~50% просадки оценки):**
   - зависимость от внешнего `Node.js 22+` (~105 MB footprint, ~245 ms холодный старт, ~74 MB idle RAM);
   - отсутствие реальной статической песочницы для C# (`System.IO` / `System.Net` / `Process` / `Reflection.Emit` / `P/Invoke`) на уровне Roslyn `SemanticModel`;
   - запуск JS Code Mode в `node:vm` (официально не является security boundary);
   - отсутствие лицензии MIT, корпоративного MSI-установщика, HKLM GPO-политик, редактирования путей и автонастройки 10+ AI-клиентов.

---

## 2. Эмпирический выбор стека (резюме бенчмарка)

Перед стартом v1.0 был проведён прямой замер 5 реальных реализаций MCP-сервера на одном стенде (Windows, идентичный JSON-RPC 2.0 stdio handshake, 5-вызовный Code Mode, агрегация 2000 BIM-элементов, 30 последовательных вызовов по реальному Windows Named Pipe `pipe/1` и 4 security torture-теста). Полный отчёт — в [docs/BENCHMARK.md](docs/BENCHMARK.md).

| Стек | Размер / Footprint | Cold Start (median / p95) | Idle → Peak RAM | Code Mode 2000 els (med / p95) | 30× Named Pipe (med / per call) | Loop Kill / Mem Bomb |
|---|---:|---:|---:|---:|---:|---:|
| **Node.js 24 (`server.mjs`)** | 105.11 MB (`node.exe` + `node_modules`) | 244.89 ms / 249.03 ms | 73.9 MB / — | — | — | — |
| **Node.js 24 (`node:vm` worker)** | 88.53 MB (нужен внешний `node.exe`) | 35.88 ms / 42.7 ms | 51.8 → 65.5 MB | 22.08 ms / 23.7 ms | 35.36 ms (1.18 ms) | 412 ms / 76 ms |
| **C# .NET 8 Single-File + Jint** | 33.92 MB (1 `.exe`, 0 deps) | 102.15 ms / 105.29 ms | 51.0 → 94.5 MB | 12.49 ms / 44.38 ms | 4.49 ms (0.15 ms) | 37 ms / 14 ms (32 MiB) |
| **C# .NET 8 Trimmed + Jint** | 11.15 MB (1 `.exe`, 0 deps) | 173.67 ms / 179.67 ms | 28.9 → 58.6 MB | 16.58 ms / 46.19 ms | 5.62 ms (0.19 ms) | 40 ms / 15 ms (32 MiB) |
| **Rust 1.100 Static + Boa JS** | **7.6 MB** (1 `.exe`, 0 deps) | **3.42 ms / 4.88 ms** (**71× быстрее**) | **5.2 → 8.8 MB** | **7.02 ms / 7.45 ms** | **2.94 ms (0.10 ms)** | **3 ms** / 1506 ms* |

**Почему победил Rust:**
- **Холодный старт 3.42 ms** — в **71× быстрее** текущего Node.js `server.mjs` (244.89 ms) и в **30–50× быстрее** C# Single-File (102.15–173.67 ms). CLI-агенты вроде Claude Code и Codex CLI перезапускают MCP-серверы на каждый контекст — с Rust старт незаметен.
- **Память 5.2 MB idle / 8.8 MB peak** — без GC-спайков (у C# p95 на 2000 элементах улетает в 44.38–46.19 ms, у Rust — 7.45 ms).
- **Named Pipe `pipe/1`: 2.94 ms за 30 вызовов (0.10 ms/call)** — в 12× быстрее Node.js.
- **Честная оговорка по JS-движку (`*`):** прототип на **Boa JS** убивает бесконечный цикл за **3 ms**, но не имеет жёсткого лимита кучи в байтах (memory bomb остановилась только по дедлайну за 1506 ms, тогда как Jint отсёк её за 14–15 ms на границе 32 MiB). Поэтому для production Code Mode 2.0 целевой выбор внутри Rust — **QuickJS (`rquickjs`)**, который даёт нативный `JS_SetMemoryLimit(32 MiB)` + interrupt handler при сохранении размера бинарника и скорости Rust.
- **Будущая синергия:** Rust-бинарник открывает прямую дорогу к встроенному офлайн-парсингу `.rvt` файлов (через `rvt-rs`) без запуска Revit.

---

## 3. Матрица решений «За и Против» (Anti-Scope-Creep)

Жёсткий отбор фич позволяет довести v1.0 до состояния **5/5/5** без расползания сроков и деградации надёжности.

### 3.1. Принято в `v1.0`

| Фича | За (ценность) | Против / риски и как закрываем |
|---|---|---|
| **Rust single `.exe` (0 deps)** | 7.6 MB, старт 3.42 ms, 5.2 MB RAM, никаких конфликтов с Node.js у пользователей и в корпоративных сетях. | Две кодовые базы (Rust MCP + C# Revit Add-in). Закрывается чётким контрактом IPC `pipe/1` и генерацией схем. |
| **Вынос Python/pyRevit во внешние аддоны** | Ядро перестаёт требовать Python и `requirements-tools.txt`; чистая установка для 95% пользователей. | Пользователи pyRevit должны ставить аддон отдельно — документируем как опциональный пакет. |
| **Code Mode 2.0 (`.d.ts` + isolated JS)** | Экономит 70–90% контекста LLM на многошаговых запросах; автогенерируемые `.d.ts` уменьшают галлюцинации сигнатур; настоящий JS isolate вместо `node:vm`. | В Boa нет жёсткого байтового лимита кучи → переход на `rquickjs` с жёстким лимитом 32 MiB и таймаутом. |
| **Script-Level Dry-Run + `confirmToken` (5m TTL) + 1 Undo** | Предсказуемый дифф перед записью в модель, защита от случайного разрушения, единый Ctrl+Z. | **Критическое правило Revit API:** *НИКОГДА* не держать открытую `TransactionGroup` между разными ходами LLM (это вешает UI, ломает Undo-стек и блокирует Worksharing). Dry-run всегда выполняется в один ход с немедленным `RollBack()`, а подтверждённый `confirmToken` (TTL 5 мин) заново запускает детерминированный пакет в одном атомарном ходе. |
| **Human-First Annotated Capture** | Кадр в стиле Navisworks/Solibri (`highlight`, `dimOthers` 75%, `autoZoom`, маркеры `#1..#N` только на целях) понятен и инженеру, и VLM; `returnImage: false` даёт 0 vision-токенов для отчётов. | Генерация скриншотов в Revit возможна только при открытом UI-виде → для `background: true` фиксируем путь к локальному SVG/Three.js fallback. |
| **BIM Semantic Snapshot (`revit_model_summary`) + Spatial Queries в мм** | Агент понимает уровни, оси, помещения и пространственные связи за ~500–1500 токенов в миллиметрах вместо сырых футов Revit. | Нужно не перегрузить summary — жёсткий лимит на примитивы (~25 токенов на элемент в Spatial Queries). |
| **Roslyn Security Sandbox** | Статический анализ по `SemanticModel` (allowlist + denylist IO/Net/Process/Reflection.Emit/PInvoke/unsafe) закрывает главную уязвимость v0.x до компиляции в память. | Ложноположительные блокировки на легитимных скриптах → покрываем набором unit-тестов (`tests/roslyn-sandbox`) и понятными сообщениями об отказе. |
| **HKLM GPO + Path Redaction + MIT** | Полная готовность к корпоративной ИБ: запрет `ExecuteCode` и принудительный Read-Only через реестр HKLM (Intune/GPO), скрытие имён пользователей и UNC-путей, прозрачная MIT-лицензия. | Необходимо гарантировать приоритет `HKLM` над любыми локальными конфигами и env-переменными. |
| **Tool Annotations + MCP Resources** | Клиенты (Claude, Cursor, VS Code) нативно отличают read-only инструменты от деструктивных (`readOnlyHint`, `destructiveHint`) и читают метаданные сессии как ресурсы. | Минимальные трудозатраты, высокий выигрыш в совместимости с MCP-спецификацией. |
| **MSI (Single/MultiUser) + 10+ AI-клиентов + мягкая проверка обновлений** | Тихая корпоративная раскатка `msiexec /qn`, подключение 10+ клиентов одной командой, уведомление о новых версиях без риска повредить работающий Revit. | Требуется WiX-пайплайн и корректная регистрация `.addin` в `ProgramData` (AllUsers) / `AppData` (PerUser). |

### 3.2. Отложено в `v1.1`

- **On-demand SQLite Snapshot + `revit.sql` + Model Diff / Excel-реестр замечаний:**
  - *Осознанное архитектурное решение:* **НЕ делать always-on фоновую синхронизацию SQLite** (как в Read-Model подходах), потому что в многопользовательском Worksharing и при частых локальных правках фоновый кэш неизбежно расходится с живым документом Revit и порождает скрытые баги. Вместо этого в v1.1 будет явный **on-demand снимок** (`revit_snapshot_export`), поверх которого мгновенно работают `revit.sql`, сравнение версий (Model Diff) и выгрузка Excel-реестра замечаний.
- **Поддержка Revit 2027 (`net10.0`):** добавление целевого фреймворка и CI-сборки сразу после стабилизации SDK 2027.
- **Opt-in Streamable HTTP + Bearer auth:** для удалённых/контейнерных агентов и корпоративных ферм (по умолчанию в v1.0 транспорт остаётся строго локальным stdio + Named Pipe).
- **MCP Elicitation как progressive enhancement поверх `confirmToken`:** клиенты с поддержкой Elicitation покажут нативный диалог подтверждения, остальные продолжат работать через универсальный `confirmToken`.
- **Офлайн-чтение `.rvt` через `rvt-rs`:** чтение `BasicFileInfo`, списка рабочих наборов, версий и базовых метаданных напрямую из Rust-бинарника без открытия Revit.

### 3.3. Осознанно отклонено / Не сейчас

- **MCP Tasks:** спецификация всё ещё нестабильно поддерживается разными MCP-клиентами. Наш существующий механизм durable `revit_job` работает одинаково надёжно во всех клиентах уже сегодня.
- **MCP Apps (SEP-1865):** слабая поддержка в CLI-агентах (Claude Code, Codex CLI) и прямое дублирование уже существующего нативного **Revit Bridge Studio UI** на ленте Revit.
- **Тихий самоперезаписывающийся автоапдейтер:** категорически небезопасно в среде Revit, где процесс держит файловые блокировки на загруженных `.dll`, а корпоративные ИБ-политики запрещают неконтролируемую подмену исполняемых файлов. Вместо него — только мягкая (read-only) проверка обновлений и явная установка нового MSI.

---

## 4. Архитектура и 3-уровневое понимание 3D-модели

- **Двухпроцессная архитектура:** лёгкий Rust MCP-сервер (`revit-bridge-mcp.exe`) берёт на себя JSON-RPC stdio, изоляцию JS Code Mode 2.0, политику HKLM GPO, редактирование путей, выдачу `confirmToken` и маршалинг по Windows Named Pipe (`pipe/1`). Внутри Revit остаётся тонкий, строго защищённый C#-аддин (`ExecutionGuard` + Roslyn Security Sandbox + Revit API ExternalEvent). Подробнее: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **3-уровневое понимание 3D:** вместо дампа сырых мешей и футов (15 000–40 000 токенов за 200 стен) агент движется сверху вниз:
  1. **Уровень 1 (BIM Scene Graph):** уровни, сетки осей и топология помещений в мм (~500–1 500 токенов).
  2. **Уровень 2 (Spatial Queries в мм):** `in_room`, `near_element`, `in_box_mm`, `in_grid_box` (~25 токенов на элемент).
  3. **Уровень 3 (Annotated Capture):** 1–2 визуальных кадра с `highlight`, `dimOthers` 75%, `autoZoom` и маркерами `#1..#N` (~300–1 500 токенов при `returnImage: true`, 0 токенов при `returnImage: false`). Подробнее: [docs/SPATIAL_3D.md](docs/SPATIAL_3D.md).
- **Безопасность по принципу Defense-in-Depth:** 7 независимых рубежей защиты от изоляции JS до HKLM GPO и нулевой телеметрии. Подробнее: [docs/SECURITY.md](docs/SECURITY.md).

---

## 5. Поэтапные вехи (Milestones)

### `v1.0-alpha` — Фундамент Rust MCP Core и Security-контракт *(текущий этап)*
- [x] Эмпирический бенчмарк стеков (Node.js 24 vs C# .NET 8 Full/Trimmed vs Rust Static) и фиксация архитектуры ([docs/BENCHMARK.md](docs/BENCHMARK.md))
- [x] Лицензия MIT ([LICENSE](LICENSE)) и полная архитектурная/security/3D документация (`ROADMAP.md`, `docs/*.md`)
- [x] Базовый Rust MCP-сервер (`crates/revit-bridge-mcp`): JSON-RPC 2.0 stdio, Tool Annotations, MCP Resources
- [x] Изолированный JS Code Mode 2.0 runtime + автогенерация `.d.ts` контрактов + таймаут/лимит циклов
- [x] Клиент Windows Named Pipe (`pipe/1`) с откатом на файловую очередь
- [x] Модуль `confirmToken` (5m TTL, привязка к хешу плана/сессии) и Script-Level Dry-Run контракт
- [x] Модуль HKLM GPO-политик и Path Redaction (скрытие локальных/UNC-путей)
- [x] Прототип и набор автотестов Roslyn Security Sandbox (`tests/roslyn-sandbox`)

### `v1.0` — Production Release (выполнено — тег `v1.0.0`)
- [x] Миграция JS-движка в `revit-bridge-mcp` на QuickJS (`rquickjs`) с жёстким лимитом памяти **32 MiB** (`JS_SetMemoryLimit`) — бинарник `1.48 МБ`, холодный старт `5.29 мс`
- [x] Полная интеграция Roslyn Security Sandbox (`SemanticModel` allowlist/denylist, `27/27` тестов) в C# Guarded Add-in (Revit 2021–2027: `net48` + `net8.0-windows` + `net10.0-windows`)
- [x] Реализация `revit_model_summary` (BIM Scene Graph в мм) и Spatial Queries (`in_room`, `near_element`, `in_box`, `by_level`)
- [x] Реализация Human-First Annotated Capture (`highlight`, `dimOthers` с приглушением 2D-аннотаций, `autoZoom`, маркеры `#1..#N`, встроенная Studio-легенда, режимы `returnImage: true/false`)
- [x] Двухфазный Script-Level Dry-Run + `confirmToken` в `ExecutionGuard` (строго без межходовых `TransactionGroup`)
- [x] MSI-установщик (Single-User & Multi-User / Intune / SCCM) + единый CLI-конфигуратор для **11 AI-клиентов**
- [x] Выпуск первого публичного релиза под лицензией MIT

### `v1.1` — Offline `.rvt`, Enterprise Analytics & Revit 2027 (выполнено — тег `v1.1.0`)
- [x] Офлайн-чтение `.rvt`/`.rfa` напрямую из Rust-бинарника через **`rvt` (`rvt-rs`, Apache-2.0)** без запуска Revit (`revit_offline_inspect`, `revit_offline_elements`, `revit_offline_export` в IFC4/glTF/SVG/CSV + офлайн-фоллбэк в `revit_inspect_model`)
- [x] On-demand SQLite Snapshot (`revit_snapshot_export` + C# `SnapshotExporter.cs` + `revit_list_snapshots`) и строго read-only `revit_sql` (**без always-on фоновой синхронизации**)
- [x] Model Diff (`revit_snapshot_diff` по `UniqueId`) и генерация оформленного Excel-реестра замечаний (`revit_export_issues` в `.xlsx` / OWASP-safe `.csv` / `.json`)
- [x] Поддержка **Revit 2027 (`net10.0-windows`)** во всех сборках и MSI-установщиках
- [x] Opt-in Streamable HTTP транспорт с Bearer-авторизацией и проверкой `Origin` (`revit-bridge serve --http <addr> [--token <secret>]`; `stdio` остаётся транспортом по умолчанию)
- [x] MCP Elicitation (`2025-11-25`) как progressive enhancement поверх `confirmToken`
- [x] Ручная read-only проверка обновлений (`revit-bridge check-update`, `doctor --check-update`, 0 фоновой телеметрии)

### `v1.2` — Headless Visuals & Team Ecosystem
- [ ] Headless SVG / Three.js генератор аннотированных планов/аксонометрий для `background: true` (когда UI-вид Revit недоступен)
- [ ] Отдельные пакеты внешних аддонов для Python / pyRevit (полная развязка от ядра)
- [ ] Подписанные командные пакеты `.mcptools.json` с привязкой к политикам HKLM GPO
- [ ] Готовые корпоративные шаблоны развёртывания (ADMX/ADML для Active Directory GPO и Intune)
