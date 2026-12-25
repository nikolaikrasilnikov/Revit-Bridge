# Security Architecture — Defense-in-Depth (`revit-bridge-rs`)

> **Цель:** закрыть все замечания внешнего security-аудита (с 2/5 до 5/5) и обеспечить корпоративную готовность (Enterprise IT / InfoSec / Intune / Active Directory GPO) без ущерба для скорости работы AI-агентов.

---

## 1. Threat Model

`revit-bridge-rs` проектируется исходя из того, что код, генерируемый LLM, является **недоверенным (untrusted input)**:
1. **Prompt Injection / галлюцинации LLM:** модель может попытаться прочитать локальные файлы, отправить данные по сети, запустить внешний процесс или выполнить массовое удаление элементов в производственной BIM-модели.
2. **Resource Exhaustion (DoS):** бесконечный цикл или неконтролируемая аллокация памяти в Code Mode скрипте не должны ронять MCP-сервер или подвешивать `Revit.exe`.
3. **Утечка корпоративных метаданных:** локальные пути (`C:\Users\ivanov\...`), имена корпоративных серверов (`\\bim-srv-01\Projects\...`) и пути к файлам хранилища не должны бесконтрольно утекать в облачные LLM API.
4. **Несанкционированное выполнение кода на рабочих станциях:** корпоративный ИБ-отдел должен иметь возможность централизованно отключить выполнение произвольного кода или перевести плагин в строгий Read-Only режим без возможности обхода пользователем.

---

## 2. 7 Layers of Defense-in-Depth

```mermaid
flowchart TD
    L7["Layer 7: Zero Telemetry + Local-Only Pipe ACL + MIT Source Auditability"]
    L6["Layer 6: Path Redaction (Usernames / UNC Shares -> Workspace Aliases)"]
    L5["Layer 5: HKLM GPO Policy (Enterprise Override: AllowExecuteCode, ForceReadOnly)"]
    L1["Layer 1: Isolated JS Engine (No Node/FS/Net, Loop Limit, 32 MiB Cap via rquickjs)"]
    L3["Layer 3: Script-Level Dry-Run + ConfirmToken (5m TTL, Single-Turn Only)"]
    L2["Layer 2: Roslyn Security Sandbox (Static SemanticModel Allowlist/Denylist)"]
    L4["Layer 4: Revit ExecutionGuard (1 Undo, Preservation 20k, Warning Rollback, Read-Only Lock)"]

    L5 --> L1
    L1 --> L3
    L3 --> L2
    L2 --> L4
    L4 --> L6
    L6 --> L7
```

---

### Layer 1 — Isolated JS Engine (Code Mode 2.0)

В v0.x Code Mode использовал `node:vm`, который официально не является границей безопасности (подвержен prototype/constructor escape и разделяет рантайм Node.js).

В `revit-bridge-rs` используется встроенный изолированный JS-движок без каких-либо хост-API:
- **Zero Host Surface:** в глобальной области видимости отсутствуют `process`, `require`, `import`, `fs`, `net`, `fetch`, `Buffer`, `child_process`, `setTimeout` с выходом в ОС. Проверено тестом на `constructor.constructor` escape (`leaks=[]`).
- **Fresh Isolate per Execution:** каждый вызов `revit_code_mode` получает чистый контекст, исключая загрязнение прототипов между запусками.
- **CPU / Loop Containment:** жёсткий лимит итераций цикла (`200 000`) и wall-clock дедлайн. В бенчмарке `while (true) {}` прерывается за **3 ms**, сервер остаётся в строю.
- **Hard Memory Ceiling (32 MiB):** в `v1.0-alpha` (Boa JS) memory bomb ограничивается таймаутом; в `v1.0` production переход на **QuickJS (`rquickjs`)** включает жёсткий лимит аллокатора `JS_SetMemoryLimit(32 MiB)` для мгновенной отсечки аллокационных атак.

---

### Layer 2 — Roslyn Security Sandbox (Static `SemanticModel` Verification)

**Прямое закрытие главного пробела v0.x:** ранее в README указывалось, что *«Model rollback does not sandbox arbitrary C# file/network/process effects»*.

В `revit-bridge-rs` любой динамический C#-код, пришедший на выполнение в Revit Add-in, проходит **двухуровневую статическую проверку Roslyn ДО вызова `Emit()` и загрузки сборки в память**:

1. **Syntax & Modifier Restrictions:**
   - запрет `unsafe` блоков, указателей (`*`, `stackalloc` в unsafe), `extern`, `[DllImport]` / `[LibraryImport]` (P/Invoke);
   - запрет `#pragma warning disable` для обхода диагностик и директивы `global using` вне разрешённого списка.
2. **SemanticModel Symbol Allowlist / Denylist:**
   - **Разрешено (Allowlist):** `Autodesk.Revit.DB.*`, `Autodesk.Revit.UI.*` (ограниченное read/selection подмножество), `System` (базовые примитивы, `Math`, `Guid`, `DateTime`, `String`), `System.Collections.Generic`, `System.Linq`, `System.Text`, `System.Text.RegularExpressions` (с таймаутом), `System.Text.Json`.
   - **Жёстко заблокировано (Denylist):**
     - `System.IO.*` (чтение/запись/удаление файлов, кроме санкционированных буферов через API моста);
     - `System.Net.*`, `System.Net.Http.*`, `System.Net.Sockets.*` (никаких сетевых вызовов);
     - `System.Diagnostics.Process`, `ProcessStartInfo` (запрет запуска внешних программ и PowerShell/cmd);
     - `System.Reflection.Emit.*`, `Assembly.Load*`, `Type.GetType`, `Activator.CreateInstance`, `MethodInfo.Invoke` (блокировка обхода статического анализа через рефлексию);
     - `System.Runtime.InteropServices.*`, `Microsoft.Win32.*`, `System.Environment.Exit`, `System.Threading.Thread` / неконтролируемые фоновые потоки.
3. **Непрерывная верификация:** все векторы обхода (включая полностью квалифицированные имена, алиасы `using X = System.IO.File`, рефлексию и `dynamic`) покрываются автоматическим набором тестов в `tests/roslyn-sandbox`.

---

### Layer 3 — Script-Level Dry-Run & `confirmToken` (5-Minute TTL)

Чтобы исключить неожиданные правки модели, все модифицирующие операции поддерживают строгий двухфазный протокол:

1. **Dry-Run (Предпросмотр):**
   - выполняется внутри Revit, собирает точный дифф (`createdCount`, `modifiedCount`, `deletedCount`, затронутые категории, список предупреждений Revit);
   - транзакция **немедленно откатывается (`RollBack()`)** в рамках того же хода;
   - Rust MCP Core выпускает криптографически случайный `confirmToken` с **TTL = 5 минут**, жёстко привязанный к `(sessionId, documentId, normalizedPlanHash)`.
2. **Commit (Применение):**
   - при повторном вызове с `confirmToken` Rust-ядро проверяет срок действия, совпадение хеша скрипта/плана и неизменность политики;
   - токен **одноразовый** (после успешного применения немедленно аннулируется);
   - изменения применяются за один атомарный ход.

> **Критическое правило Revit API:** система **никогда** не оставляет открытую `TransactionGroup` между ходами LLM. Модель всегда находится в консистентном состоянии между запросами агента.

---

### Layer 4 — `ExecutionGuard` Inside Revit

Проверенные механизмы защиты внутри C#-аддина (ранее скрытые, теперь документированные как обязательный контракт):

- **1 Undo (`TransactionGroup.Assimilate()`):** сколько бы операций ни выполнил скрипт (создание 50 элементов, простановка марок, изменение параметров), в истории Revit всё схлопывается в **один** шаг `Ctrl+Z`.
- **Preservation Guard (порог 20 000 элементов):** автоматический предохранитель против массового удаления или разрушения модели. Превышение порога (настраивается политикой HKLM) блокирует коммит и откатывает транзакцию.
- **Warning Rollback (`IFailuresPreprocessor`):** перехватывает предупреждения и ошибки Revit API; при критических/неразрешимых сбоях немедленно выполняет откат без зависания UI на модальных диалогах.
- **WorkflowLease:** гарантирует эксклюзивное последовательное выполнение изменяющих операций без гонок между параллельными вызовами.
- **1-Click Read-Only Lock:** физический переключатель на ленте **Revit Bridge Studio UI**, мгновенно запрещающий любые модификации документа со стороны AI на уровне аддина.

---

### Layer 5 — Enterprise Governance (HKLM GPO Policy)

Для централизованного управления через **Active Directory GPO, Microsoft Intune и SCCM** Rust MCP Core и C# Add-in читают ветку реестра:

```text
HKEY_LOCAL_MACHINE\SOFTWARE\Policies\RevitBridge
```

Обычный пользователь Windows **не имеет прав на запись в `HKLM`**, поэтому политики ИБ невозможно обойти через переменные окружения, аргументы CLI или локальные JSON-конфиги.

| Параметр реестра (REG_DWORD / REG_SZ) | По умолчанию | Эффект при задании в HKLM |
|---|---|---|
| `AllowExecuteCode` (DWORD) | `1` | `0` — полностью отключает динамический C# (`revit_execute_code`) и кастомные скрипты; разрешены только встроенные типизированные операции. |
| `ForceReadOnly` (DWORD) | `0` | `1` — принудительно переводит сервер и аддин в Read-Only; любые мутирующие операции отклоняются на входе. |
| `RequireConfirmToken` (DWORD) | `1` | `1` — запрещает мутирующие вызовы без предварительного Dry-Run и валидного `confirmToken`. |
| `MaxDeleteThreshold` (DWORD) | `20000` | Переопределяет максимальное число удаляемых элементов в `Preservation Guard` (вплоть до `0` для полного запрета удалений). |
| `RedactPaths` (DWORD) | `1` | `1` — принудительно включает редактирование путей (нельзя отключить пользователем). |
| `AllowedWorkspaceRoots` (REG_MULTI_SZ) | *(не задано)* | Ограничивает директории, из которых разрешено открывать модели и сохранять артефакты/скриншоты. |

---

### Layer 6 — Path Redaction & Privacy

Перед возвратом любого JSON-ответа, ошибки или стектрейса в LLM Rust MCP Core пропускает полезную нагрузку через детерминированный санитайзер путей:
- пути внутри рабочей директории заменяются на относительные алиасы: `D:\Projects\ClientA\Model.rvt` → `<workspace>/Model.rvt`;
- профили пользователей Windows обезличиваются: `C:\Users\n.krasilnikov\AppData\...` → `C:\Users\<user>\AppData\...`;
- корпоративные UNC-пути скрывают имена серверов и шар: `\\corp-bim-01\Projects\Secret\Central.rvt` → `\\<host>\<share>\...\Central.rvt`;
- внутренние маппинги остаются только в локальной памяти Rust-процесса, поэтому агент сохраняет работоспособность, не видя чувствительных идентификаторов инфраструктуры.

---

### Layer 7 — Zero Telemetry, Local-Only IPC & MIT Transparency

- **Zero Telemetry:** ни Rust MCP Core, ни C# Add-in не отправляют телеметрию, crash-дампы, статистику использования или метаданные моделей на внешние серверы.
- **Local-Only IPC by Default:** Named Pipe `pipe/1` создаётся исключительно локально с ACL текущего пользователя Windows (без открытия TCP-портов). Опциональный Streamable HTTP с Bearer-авторизацией отложен в `v1.1` и будет выключен по умолчанию.
- **No Silent Self-Updating:** никаких фоновых самоперезаписывающихся апдейтеров (безопасно для блокировок DLL в Revit и требований ИБ). Только опциональная read-only проверка наличия нового релиза.
- **MIT License:** полный исходный код открыт для независимого аудита безопасности и корпоративной пересборки из исходников ([LICENSE](../LICENSE)).

---

## 3. Security Posture Comparison

| Механизм защиты | Revit Bridge v0.x | `revit-bridge-rs` v1.0 |
|---|---|---|
| Изоляция JS Code Mode | `node:vm` (не security boundary) | Embedded JS Isolate (Boa / `rquickjs` 32 MiB cap, 0 host APIs) |
| Песочница динамического C# | Только откат модели (нет запрета IO/Net/Process) | Roslyn `SemanticModel` static Allowlist/Denylist до `Emit()` |
| Двухфазный Dry-Run + `confirmToken` | Только `preview` без подписанного токена | Script-Level Dry-Run + `confirmToken` (5m TTL, одноразовый) |
| 1 Undo + Preservation 20k + Warning Rollback | Было в коде, не документировано | Обязательный контракт `ExecutionGuard` + документация |
| Корпоративный контроль (HKLM GPO) | Отсутствовал | `HKLM\SOFTWARE\Policies\RevitBridge` (Intune/SCCM/GPO) |
| Path Redaction | Отсутствовал | Автоматическое скрытие `<user>` и UNC-путей в Rust Core |
| Лицензия | Не выбрана | **MIT** |
