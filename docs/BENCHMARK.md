# Эмпирический бенчмарк стека: Rust vs C# (.NET 8) vs Node.js 24

> **Цель эксперимента:** измерить на реальном Windows-стенде (а не по теоретическим предположениям) скорость запуска, потребление памяти, производительность JS Code Mode, латентность Windows Named Pipe (`pipe/1`) и устойчивость песочницы для пяти кандидатов на роль MCP-ядра Revit Bridge v1.0.

Источник сырых данных: `work/stack-benchmark/results.json` (прогон скриптом `work/stack-benchmark/bench.mjs`). Все числа ниже приведены точно по зафиксированным результатам замеров.

---

## 1. Методология тестирования

На одной машине (Windows) через единый тестовый клиент (`McpClient`, JSON-RPC 2.0 over stdio, `protocolVersion: "2025-11-25"`) были прогнаны 5 таргетов:

1. **Node.js 24 (текущий `server.mjs`)** — базовый производственный MCP-сервер Revit Bridge v0.x (замерялись размер артефактов, cold start и idle RAM).
2. **Node.js 24 (`node:vm` worker)** — облегчённый эталонный MCP-сервер на Node.js с worker-изоляцией для Code Mode.
3. **C# .NET 8 Single-File + Jint (34 MB)** — self-contained одиночный `.exe` без тримминга со встроенным JS-интерпретатором Jint.
4. **C# .NET 8 Trimmed Single-File + Jint (11 MB)** — self-contained одиночный `.exe` с IL-триммингом и Jint.
5. **Rust 1.100 Static + Boa JS** — нативный статически скомпилированный `.exe` со встроенным Rust JS-движком Boa.

### Набор тестов для каждого кандидата

| # | Сценарий | Параметры замера |
|---|---|---|
| 1 | **Footprint** | Размер бинарника (и `node_modules` / `node.exe`, если требуется внешний рантайм). |
| 2 | **Cold Start + Idle RAM** | 10 полных перезапусков процесса: `spawn` → `initialize` → `notifications/initialized` → `tools/list`. Медиана, p95 и `WorkingSet64` после старта. |
| 3 | **Simple Code Mode (5 вызовов)** | 1 прогрев + 20 тёплых запусков JS-скрипта, выполняющего 5 последовательных `await revit.call('bench_sessions', {})`. |
| 4 | **Heavy BIM Filtering (2000 элементов)** | 10 запусков JS-скрипта: получение массива из 2000 BIM-элементов, группировка по уровням, подсчёт площади противопожарных стен. Замер медианы, p95 и пикового `WorkingSet64`. |
| 5 | **Real Windows Named Pipe (`pipe/1`)** | 5 запусков JS-скрипта, выполняющего по 30 последовательных вызовов по реальному Windows Named Pipe (`\\.\pipe\RevitBridgeBench_...`) за один вызов `revit_code_mode`. |
| 6 | **Security Torture Suite** | 4 теста подряд на живом сервере: **(a)** попытка побега из песочницы (`process`, `require`, `fetch`, `constructor.constructor`), **(b)** бесконечный цикл `while (true) {}` (`timeoutMs: 400`), **(c)** memory bomb `while (true) { a.push("X".repeat(200000)); }` (`timeoutMs: 1500`), **(d)** проверка выживаемости сервера после атак (`serverSurvived`). |

---

## 2. Сводная таблица результатов

### 2.1. Размер, память и производительность

| Метрика | Node.js 24 (`server.mjs`) | Node.js 24 (`node:vm` worker) | C# .NET 8 Full + Jint | C# .NET 8 Trimmed + Jint | **Rust 1.100 Static + Boa JS** |
|---|---:|---:|---:|---:|---:|
| **Footprint** | 105.11 MB (`88.53 MB node.exe + 16.58 MB node_modules`) | 88.53 MB (нужен внешний `node.exe`) | 33.92 MB (1 `.exe`, 0 deps) | 11.15 MB (1 `.exe`, 0 deps) | **7.6 MB** (1 `.exe`, 0 deps) |
| **Cold Start (median)** | 244.89 ms | 35.88 ms | 102.15 ms | 173.67 ms | **3.42 ms** (**71.6× быстрее** `server.mjs`) |
| **Cold Start (p95)** | 249.03 ms | 42.7 ms | 105.29 ms | 179.67 ms | **4.88 ms** |
| **Idle RAM** | 73.9 MB | 51.8 MB | 51 MB | 28.9 MB | **5.2 MB** |
| **Peak RAM (2000 els)** | — | 65.5 MB | 94.5 MB | 58.6 MB | **8.8 MB** |
| **Code Mode 5 calls (med / p95)** | — | 22.06 ms / 22.82 ms | **0.43 ms** / 0.57 ms | 0.44 ms / 0.62 ms | 0.66 ms / 0.76 ms |
| **Code Mode 2000 els (med / p95)** | — | 22.08 ms / 23.7 ms | 12.49 ms / 44.38 ms | 16.58 ms / 46.19 ms | **7.02 ms / 7.45 ms** |
| **30× Named Pipe (median)** | — | 35.36 ms | 4.49 ms | 5.62 ms | **2.94 ms** |
| **Named Pipe (per call)** | — | 1.18 ms/call | 0.15 ms/call | 0.19 ms/call | **0.10 ms/call** |

### 2.2. Результаты Security Torture Suite

| Тест безопасности | Node.js 24 (`node:vm` worker) | C# .NET 8 Full + Jint | C# .NET 8 Trimmed + Jint | Rust 1.100 Static + Boa JS |
|---|---|---|---|---|
| **Host Escape Blocked** | Да (`leaks=[]`) | Да (`leaks=[]`) | Да (`leaks=[]`) | Да (`leaks=[]`) |
| **Infinite Loop Kill** | Да — **412 ms** (`timed_out: Code Mode deadline exceeded`) | Да — **37 ms** (`Statement limit exceeded`) | Да — **40 ms** (`Statement limit exceeded`) | Да — **3 ms** (`RuntimeLimit: Maximum loop iteration limit 200000 exceeded`) |
| **Memory Bomb Kill** | Да — **76 ms** (`JS heap out of memory`) | Да — **14 ms** (`Memory limit exceeded (32 MiB)`) | Да — **15 ms** (`Memory limit exceeded (32 MiB)`) | Да — **1506 ms** (`timed_out: Code Mode deadline exceeded`) |
| **Server Survived** | Да | Да | Да | Да |

---

## 3. Визуальное сравнение ключевых метрик

### Cold Start (median, ms — меньше лучше)

```mermaid
xychart-beta
    title "MCP Cold Start Median (ms)"
    x-axis ["Node real", "C# Trimmed", "C# Full", "Node vm", "Rust Static"]
    y-axis "Milliseconds" 0 --> 260
    bar [244.89, 173.67, 102.15, 35.88, 3.42]
```

### Idle & Peak RAM (MB — меньше лучше)

```mermaid
xychart-beta
    title "Process Working Set RAM (MB): Idle vs Peak"
    x-axis ["Node real", "Node vm", "C# Full", "C# Trimmed", "Rust Static"]
    y-axis "Megabytes" 0 --> 100
    bar [73.9, 51.8, 51.0, 28.9, 5.2]
    line [73.9, 65.5, 94.5, 58.6, 8.8]
```

---

## 4. Инженерные выводы

### 4.1. Почему Rust безоговорочно выигрывает для MCP-ядра
1. **Мгновенный холодный старт (3.42 ms vs 244.89 ms):** MCP-клиенты (особенно CLI-агенты вроде Claude Code и Codex CLI) часто поднимают серверы на сессию или по требованию. Разница в **71×** превращает заметную задержку запуска в мгновенный отклик.
2. **Минимальный след в памяти (5.2 MB idle → 8.8 MB peak):** на машине BIM-координатора, где Revit уже занимает 8–32 GB RAM, 8.8 MB против 74–94.5 MB — критически аккуратное поведение, особенно при параллельных сессиях агентов.
3. **Предсказуемые p95-хвосты без GC-пауз:** при обработке 2000 BIM-элементов C# (.NET 8) показывает медиану 12.49–16.58 ms, но p95 улетает в **44.38–46.19 ms** из-за сборок мусора. У Rust медиана **7.02 ms**, а p95 **7.45 ms** — практически нулевой джиттер.
4. **Самый быстрый Named Pipe IPC:** 2.94 ms на 30 последовательных вызовов (`0.10 ms/call`) — в **11.8× быстрее** Node.js (`1.18 ms/call`) и в **1.5–1.9× быстрее** C#.
5. **Минимальный автономный дистрибутив:** 7.6 MB одним `.exe` с нулём зависимостей — против 105.11 MB у Node.js и 11.15–33.92 MB у C# (причём у C# Trimmed уменьшение размера до 11.15 MB заметно ухудшило cold start со 102.15 ms до 173.67 ms).

### 4.2. Единственный нюанс прототипа Boa JS → решение с QuickJS (`rquickjs`)
Бенчмарк честно выявил важное ограничение движка **Boa JS**:
- Boa блестяще останавливает бесконечные циклы за **3 ms** (`Maximum loop iteration limit 200000 exceeded`),
- но у Boa **нет встроенного жёсткого лимита памяти кучи в байтах**. Поэтому memory bomb (`"X".repeat(200000)` в цикле) была остановлена только по общему таймауту Code Mode через **1506 ms**, тогда как Jint в C# прервал её за **14–15 ms** на отметке ровно **32 MiB**.

**Архитектурное решение:** оставить Rust как платформу MCP-ядра, но для production-сборки v1.0 использовать встроенный **QuickJS (`rquickjs`)**, который нативно поддерживает:
- `JS_SetMemoryLimit(rt, 32 * 1024 * 1024)` — детерминированный жёсткий потолок кучи 32 MiB на уровне аллокатора (аналогично 14 ms отсечке в Jint);
- `JS_SetInterruptHandler` — мгновенное прерывание бесконечных циклов и дедлайнов;
- малый бинарный footprint (дополняет Rust-бинарник менее чем на ~1–1.5 MB).

### 4.3. Стратегический бонус выбора Rust
Единый нативный Rust-бинарник позволяет в `v1.1` встроить прямо в MCP-сервер библиотеку офлайн-чтения `.rvt` файлов (`rvt-rs`) — чтобы агент мог инспектировать версии моделей, `BasicFileInfo`, рабочие наборы и базовые метаданные в папке проекта вообще без запуска Autodesk Revit.


---

## 7. Финальный замер продакшн-бинарника `revit-bridge.exe` (Rust + `rquickjs` QuickJS)

После выбора Rust прототип был переведён с `boa_engine` на **`rquickjs` v0.9.0 (QuickJS)** с жёстким байтовым лимитом памяти (`set_memory_limit(32 MiB)`), стеком `1 MiB` и обработчиком прерываний (`set_interrupt_handler`). Реальные замеры собранного `target/release/revit-bridge.exe` (Windows x64):

| Метрика | Было (Node.js 24 `server.mjs`) | Прототип Rust + Boa | **Прод `revit-bridge.exe` (Rust + QuickJS)** |
|---|---:|---:|---:|
| **Размер дистрибутива** | 105.11 MB (`node.exe` + `node_modules`) | 7.60 MB | **`1.48 MB`** (1 `.exe`, 0 зависимостей) |
| **Холодный старт MCP (медиана / p95)** | 244.89 ms / 249.03 ms | 3.42 ms / 4.88 ms | **`5.29 ms` / `8.09 ms`** (46× быстрее) |
| **Память RAM (Idle → Peak после torture)** | 73.9 MB | 5.2 MB → 8.8 MB | **`4.9 MB` → `5.8 MB`** |
| **Memory Bomb (`32 MiB cap`)** | 76 ms (V8 OOM) | 1506 ms (timeout) | **`35 ms`** (`out of memory`, сервер выжил) |
| **Infinite Loop (`while(true){}`)** | 412 ms | 3 ms | **`250 ms`** (точно по `timeoutMs`, interrupt) |
| **Автотесты (Rust + Roslyn C#)** | 64 Node tests | — | **11/11 Rust + 27/27 Roslyn C# PASS** |
