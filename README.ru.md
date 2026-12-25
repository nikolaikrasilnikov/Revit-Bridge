# Revit Bridge (`revit-bridge-rs`)

[English](README.md) · [Русский](README.ru.md) · [Роадмап и исследования](ROADMAP.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![MCP Protocol](https://img.shields.io/badge/MCP-2025--11--25-blue.svg)](docs/ARCHITECTURE.md)
[![Rust MCP Core](https://img.shields.io/badge/MCP%20Core-Rust%20%2B%20QuickJS%20(1.48%20MB)-orange.svg)](docs/BENCHMARK.md)
[![Revit](https://img.shields.io/badge/Autodesk%20Revit-2021--2027-informational.svg)](bridge/RevitWorkspaceBridge.csproj)

**Единый нативный MCP-сервер на Rust весом `1.48 МБ` без внешних зависимостей** в связке с **защищённой Roslyn-песочницей C#-надстройкой для Autodesk Revit (2021–2027: `net48` / `net8.0-windows` / `net10.0-windows`)**. Построен вокруг **Code Mode 2.0** (типизированный `.d.ts` в изолированном QuickJS), **3-уровневого понимания 3D-модели** (Scene Graph в миллиметрах + инженерная визуализация в стиле Navisworks) и **7 слоёв безопасности**.

> **Ноль внешних рантаймов у пользователя:** не нужен Node.js, не нужен Python, не нужен `.NET SDK`. 0 телеметрии, 100% локально, лицензия **MIT**.

---

## Почему Rust + C#? (Реальные замеры на Windows x64)

Сравнение на одном стенде с прежней версией на Node.js 24 и прототипом на .NET 8 + Jint ([подробная методика и графики](docs/BENCHMARK.md)):

| Метрика | Прежний Node.js 24 | C# .NET 8 + Jint | **Revit Bridge (`revit-bridge.exe`, Rust + QuickJS)** |
|---|---:|---:|---:|
| **Размер на диске** | 105.1 МБ (`node.exe` + `node_modules`) | 11.2–33.9 МБ | **`1.48 МБ`** (1 `.exe`, 0 зависимостей) |
| **Холодный старт MCP** | 244.9 мс | 102.2–173.7 мс | **`5.29 мс`** (в 46× быстрее) |
| **Память RAM (Idle → Peak)** | 73.9 МБ | 28.9–94.5 МБ | **`4.9 МБ` → `5.8 МБ`** |
| **Named Pipe `pipe/1` (30 вызовов)** | 35.4 мс (`1.18 мс/вызов`) | 4.5 мс (`0.15 мс/вызов`) | **`~2.9 мс`** (`0.10 мс/вызов`) |
| **Защита от Memory Bomb** | 76 мс (V8 worker OOM) | 14 мс (лимит 32 MiB) | **`35 мс`** (жёсткий лимит 32 MiB QuickJS) |

---

## Главные возможности

### 1. Code Mode 2.0 (оркестрация в стиле Cloudflare)
- **2 основных MCP-инструмента** (`revit_tools`, `revit_code_mode`) управляют **40 операциями Revit** (для прямого списка инструментов задайте `REVIT_BRIDGE_TOOLSET=full`).
- **Автогенерируемый TypeScript `.d.ts`** (`revit_tools` по умолчанию отдаёт `format: "dts"`, а также доступен как MCP-ресурс `revit://catalog.d.ts`) — экономит ~70% токенов по сравнению с сырыми JSON Schema.
- **Встроенный QuickJS (`rquickjs`):** в JS физически нет доступа к файлам, сети и процессам ОС; жёсткие лимиты `32 MiB` RAM, `1 MiB` стека и прерывание по таймеру.
- **Script-Level Dry-Run + одноразовые Confirm Tokens:** запуск `revit_code_mode({ code, dryRun: true })` переводит записи в `preview`, собирает план изменений и выдаёт одноразовый SHA-256 `confirmToken` (TTL 5 минут) для безопасного применения как **1 Undo**.

### 2. 3-уровневое понимание 3D-модели ([подробнее](docs/SPATIAL_3D.md))
Вместо свалки сырых мешей и ревитовских футов:
1. **Уровень 1 — BIM Scene Graph (`revit_model_summary`):** уровни и оси в **миллиметрах**, помещения (`м²` + bbox), сводка категорий, видов и предупреждений (~500–1 500 токенов).
2. **Уровень 2 — Пространственные запросы в мм (`revit_spatial_query`):** `in_room`, `near_element`, `in_box`, `by_level` с компактными примитивами (`startMm`, `endMm`, `thicknessMm`, `nearestGrid`, `hostedIds`).
3. **Уровень 3 — Осмысленные снимки для человека (`revit_capture_view` v2):** инженерная подсветка в откатываемой транзакции (модель не меняется):
   - Цветные группы `highlight` (`#E03131` коллизии, `#2F9E44` правки и т.д.)
   - `dimOthers: true` (фон приглушается серым + 75% прозрачности — как в Navisworks/Solibri)
   - `autoZoom: true` (автоматический `SectionBox` в 3D / `CropBox` на плане вокруг выделенных элементов с отступом 15%)
   - `markers: true` (точечные выноски `#1..#N` до 50 целей без наложений + легенда с `ElementId`)
   - Контроль токенов: `returnImage: false` сохраняет PNG для отчёта человеку (**0 токенов** в контекст LLM); `returnImage: true` передаёт картинку агенту, когда нужна визуальная проверка.

### 3. Безопасность в 7 слоёв ([подробнее](docs/SECURITY.md))
- **QuickJS Isolate:** отсутствие хост-API ОС в JavaScript.
- **Roslyn Security Sandbox (`ScriptSecurityAnalyzer.cs`):** статическая проверка по `SemanticModel` до компиляции C# блокирует `System.IO`, `System.Net`, `System.Diagnostics.Process`, динамическую загрузку/вызов `System.Reflection`, `DllImport`/`Marshal`, `Microsoft.Win32.Registry`, `Environment.Exit`/переменные среды, `unsafe`, `extern`, `stackalloc` (**27/27 автотестов пройдено**).
- **ExecutionGuard (`ExecutionGuard.cs`):** **1 Undo** (`TransactionGroup.Assimilate`), `preview` (`dry_run`), откат случайной записи в соседних документах, защита до **20 000 `preserveElements`**, автооткат при предупреждениях Revit, `WorkflowLease`, кнопка `Read-Only` на ленте.
- **Корпоративные политики (`PolicyGuard`):** реестр Windows `HKLM\Software\Policies\RevitBridge` (`ReadOnly`, `AllowExecuteCode`, `AllowUnsafeCSharp`, `RedactPaths`), автоматическое редактирование путей (`<USERPROFILE>`), **0 телеметрии**, лицензия **MIT**.

### 4. MCP 2025-11-25 и 11 AI-клиентов из коробки
- Нативные **Tool Annotations** (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) и **MCP Resources** (`revit://catalog.d.ts`, `revit://policy`, `revit://sessions`).
- Подключение в 1 команду (`revit-bridge clients connect <id>`) для **11 клиентов**: `claude-desktop`, `claude-code`, `codex`, `cursor`, `vscode`, `windsurf`, `cline`, `roo-code`, `antigravity`, `opencode`, `zed` (атомарная запись + `.bak` бэкапы).

---

## Быстрый старт (сборка из исходников)

```powershell
# 1. Тесты и релизная сборка Rust MCP-сервера (1.48 МБ)
cargo test
cargo build --release

# 2. Диагностика среды, найденных версий Revit и 11 AI-клиентов
.\target\release\revit-bridge.exe doctor
.\target\release\revit-bridge.exe dts

# 3. Подключение AI-клиента в одну команду
.\target\release\revit-bridge.exe clients connect claude-code
.\target\release\revit-bridge.exe clients connect cursor

# 4. Тесты Roslyn Security Sandbox (27/27) и сборка C#-аддина (2021-2027)
dotnet run --project tests\roslyn-sandbox\RoslynSandboxTests.csproj -c Release
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2027
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2025
dotnet build bridge\RevitWorkspaceBridge.csproj -c Release -p:RevitYear=2024
```

---

## Документация

- [Роадмап, разбор конкурентов и матрица «За / Против»](ROADMAP.md)
- [Архитектура](docs/ARCHITECTURE.md)
- [Бенчмарк: Rust vs C# vs Node.js](docs/BENCHMARK.md)
- [3-уровневое понимание 3D и Annotated Capture](docs/SPATIAL_3D.md)
- [7-слойная модель безопасности](docs/SECURITY.md)
- [Лицензия MIT](LICENSE)

*Примечание: Python-помощники и pyRevit-скиллы вынесены за пределы ядра как опциональные внешние модули — базовый стек Revit Bridge их не требует.*
