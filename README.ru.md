# Revit Bridge

[English](README.md) · [Русский](README.ru.md)

Локальный комплект для работы AI-агента с Autodesk Revit (2021-2026): **Code Mode**, MCP-сервер, Named Pipe и защищённая .NET-надстройка со встроенным интерфейсом Revit Bridge Studio. Два основных MCP-инструмента оркестрируют **37 операций Revit**, плюс **семь универсальных навыков** и **pyRevit Assistant**.

![Архитектура Revit Bridge](docs/architecture/revit-bridge-ru.svg)

## Возможности

- Поиск схем операций через `revit_tools`; объединение вызовов, циклов и обработки результатов в `revit_code_mode`.
- Поддержка Revit 2021-2026 (`net48` для 2021-2024, `net8.0-windows` для 2025-2026), фоновое открытие моделей, управление рабочими наборами и свёрнутый запуск.
- Обмен через Named Pipe (`pipe/1`) для мгновенного пробуждения и доставки результатов с автоматическим откатом на файловую очередь.
- Визуальный захват видов и изолированных элементов в PNG (`revit_capture_view`) без изменения и сохранения модели.
- Сохраняемые C#-инструменты ("My Tools") и переносимые командные паки `.mcptools.json`, плюс вкладка ленты `Revit Bridge` (единое окно `Tools` / `Clients` / `Session`, 1-клик `Read-Only` и темы Light/Dark).
- Чтение через C#, справочник API, предпросмотр, управляемые изменения, сохранение RVT и экспорт IFC.
- Подключение Claude Desktop, Claude Code, Codex CLI и Cursor в один клик через `connect-ai.mjs` или вкладку `Clients`.

**Code Mode: основной интерфейс по умолчанию.** JavaScript объединяет существующие операции; защищённый C# выполняется внутри Revit. [Описание и примеры](docs/CODE_MODE.ru.md). Для клиентов, которым нужны прямые инструменты, задайте `REVIT_BRIDGE_TOOLSET=full`: будут доступны все операции и два основных инструмента.

```javascript
const sessions = await revit.call('revit_sessions', {});
return sessions.map(s => ({ sessionId: s.sessionId, year: s.year }));
```

## Установка

Нужны Windows, Revit 2021-2026 и [Node.js 22+](https://nodejs.org/en/download). Для установки из исходников также нужен [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0). Если архив содержит готовый `server/bin/<год>/`, SDK для установки не требуется.

Быстрая установка (двойной клик или из PowerShell):

```powershell
.\installer\Setup.cmd
```

Либо запуск установщика вручную:

```powershell
.\install.ps1 -Years 2025 -WorkspaceRoot 'C:\RevitModels' -Language ru
node server/connect-ai.mjs --list
node server/connect-ai.mjs --connect claude-code
```

Установщик собирает недостающий мост, устанавливает зафиксированные Node-зависимости, создаёт локальные настройки и регистрирует надстройку. Затем штатно перезапустите Revit. Добавьте MCP-запись из `server/mcp-client.local.json` в настройки агента, сохранив другие подключения. Для навыков передайте `-SkillsPath` с каталогом вашего клиента; одноимённые каталоги не перезаписываются.

[pyRevit](https://github.com/pyrevitlabs/pyRevit/releases) нужен для необязательных Python-инструментов. C#-мост его не требует. Помощники разбора геометрии используют внешний Python и `requirements-tools.txt`.

## Проверка

```powershell
node server/doctor.mjs
node server/probe.mjs --list
npm test --prefix server
```

Попросите агента прочитать `skills/revit-bridge/SKILL.md`, выбрать актуальные UUID сеанса и документа и начать с чтения.

## Сборка и удаление

```powershell
.\build.ps1 -Years 2021,2022,2023,2024,2025,2026
.\install.ps1 -Years 2025 -CheckOnly
.\install.ps1 -Years 2025 -Remove
```

Не перемещайте зарегистрированную папку. Открытый Revit использует прежнюю DLL до перезапуска. Удаление снимает регистрацию только продукта; модели не удаляются.

## Документация

[Установка](docs/INSTALL.ru.md) · [Code Mode](docs/CODE_MODE.ru.md) · [Навыки](docs/SKILLS.ru.md) · [Контракт](docs/EXECUTION.ru.md) · [Проверки](docs/VALIDATION.ru.md) · [Дизайн-система](DESIGN.md)

Надстройка собирается под Revit 2021-2026 (`net48` и `net8.0-windows`). Транзакции не изолируют внешние файлы, сеть и процессы произвольного C#. Лицензия собственных исходников пока не выбрана; сторонние компоненты сохраняют свои условия: [THIRD_PARTY.md](THIRD_PARTY.md).
