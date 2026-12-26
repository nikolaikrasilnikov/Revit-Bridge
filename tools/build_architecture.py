"""Generate neutral RU/EN GitHub architecture and workflow-cycle figures (stdlib only).

Preserves the minimalist Swiss monochrome aesthetic of the original Revit Bridge
diagram (#ffffff canvas, #fafafa zone containers, #f4f4f5 focal nodes with 2px #171717
borders, #737373 orthogonal rounded connectors, physical dashed segments for portability).
"""
from html import escape
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "docs" / "architecture"

ARCH_TEXT = {
    "en": dict(
        title="Architecture & Data Flow (v1.1)",
        badge="v1.1 · 0 deps · Revit 2021–2027 · Offline .rvt · MIT",
        z_client="AI Client (11 supported)",
        z_server="Local Rust MCP Server (revit-bridge.exe)",
        z_revit="Autodesk Revit (2021–2027 · net48 / net8 / net10)",
        agent="AI Agent",
        agent_sub="Claude · Cursor · Codex · VS Code · CLI",
        mcp="MCP 2025-11-25",
        mcp_sub="stdio / HTTP+Bearer · Elicitation · Resources",
        skills="Skills & Team Packs",
        skills_sub="optional instructions · .mcptools.json",
        code_mode="Code Mode 2.0",
        code_mode_sub="QuickJS Isolate (32 MiB) · Auto .d.ts · 48 ops",
        dry_run="Dry-Run → Confirm → Commit",
        dry_run_sub="preview diff · SHA-256 token / Elicitation · 1 Undo",
        offline="Offline RVT (rvt-rs)",
        offline_sub="No Revit · Inspect · IFC/glTF",
        analytics="SQLite & Excel",
        analytics_sub="On-Demand · SQL · Diff · XLSX",
        security="Security & Policy",
        security_sub="HKLM GPO · Redact Paths · Read-Only · 0 telemetry",
        ipc="Transport & Queue",
        ipc_sub="Win32 Named Pipe (pipe/1) · durable file fallback",
        sandbox="Roslyn Security Sandbox",
        sandbox_sub="SemanticModel · blocks IO / Net / Process / Reflection",
        guard="ExecutionGuard",
        guard_sub="1 Undo · Preservation 20k · Warning Rollback · Lease",
        spatial="Spatial 3D (mm)",
        spatial_sub="Scene Graph · inRoom · near · Grids",
        capture="Annotated Capture",
        capture_sub="Highlight · dim · #1..N · Legend",
        snapshot="On-Demand Snapshot",
        snapshot_sub="Read-only JSON in mm · no background sync drift",
        model="Revit Model (RVT)",
        model_sub="Live Document · Studio UI · My Tools",
        e_discover=".d.ts / calls",
        e_pipe="pipe/1 (0.1 ms)",
        e_return="Feedback loop: mm primitives · SQLite/Diff/XLSX · PNG + #1..N legend · diff / receipt",
        leg_solid="Primary execution flow",
        leg_dashed="Feedback loop / fallback / optional",
        leg_focal="Core isolation boundary",
        desc="Revit Bridge v1.1 architecture: AI agents connect over MCP 2025-11-25 (stdio or opt-in HTTP+Bearer with Elicitation) to the native Rust MCP server featuring QuickJS Code Mode 2.0 (48 ops), Dry-Run confirm tokens, built-in offline .rvt reading (rvt-rs), on-demand SQLite/Diff/Excel analytics, and HKLM policies; Win32 Named Pipe dispatches live jobs to the Roslyn-sandboxed C# Revit add-in (2021-2027) with ExecutionGuard, 3D spatial context in mm, Annotated Capture, and read-only Snapshot Export.",
    ),
    "ru": dict(
        title="Архитектура и схема работы (v1.1)",
        badge="v1.1 · 0 зависимостей · Revit 2021–2027 · Offline .rvt · MIT",
        z_client="AI-клиент (11 клиентов)",
        z_server="Локальный Rust MCP-сервер (revit-bridge.exe)",
        z_revit="Autodesk Revit (2021–2027 · net48 / net8 / net10)",
        agent="AI-агент",
        agent_sub="Claude · Cursor · Codex · VS Code · CLI",
        mcp="Протокол MCP 2025-11-25",
        mcp_sub="stdio / HTTP+Bearer · Elicitation · Resources",
        skills="Skills и Team Packs",
        skills_sub="опциональные инструкции · .mcptools.json",
        code_mode="Code Mode 2.0",
        code_mode_sub="QuickJS Isolate (32 MiB) · Авто-.d.ts · 48 операций",
        dry_run="Цикл Dry-Run → Confirm → Commit",
        dry_run_sub="preview diff · SHA-256 / Elicitation · 1 Undo",
        offline="Offline RVT (rvt-rs)",
        offline_sub="Без Revit · Inspect · IFC/glTF",
        analytics="SQLite и Excel",
        analytics_sub="Снепшоты · SQL · Diff · XLSX",
        security="Безопасность и политики",
        security_sub="HKLM GPO · Redact Paths · Read-Only · 0 телеметрии",
        ipc="Транспорт и очередь",
        ipc_sub="Win32 Named Pipe (pipe/1) · файловый fallback",
        sandbox="Roslyn Security Sandbox",
        sandbox_sub="SemanticModel · бан IO / Net / Process / Reflection",
        guard="ExecutionGuard",
        guard_sub="1 Undo · Preservation 20k · Warning Rollback · Lease",
        spatial="Spatial 3D (мм)",
        spatial_sub="Scene Graph · inRoom · near · Оси",
        capture="Annotated Capture",
        capture_sub="Highlight · dim · #1..N · Легенда",
        snapshot="On-Demand Snapshot",
        snapshot_sub="Read-only JSON в мм · без фонового рассинхрона",
        model="Модель Revit (RVT)",
        model_sub="Живой документ · Studio UI · My Tools",
        e_discover=".d.ts / вызовы",
        e_pipe="pipe/1 (0.1 мс)",
        e_return="Обратная связь: примитивы в мм · SQLite/Diff/XLSX · PNG + легенда #1..N · diff / квитанция",
        leg_solid="Основной путь выполнения",
        leg_dashed="Обратная связь / fallback / опционально",
        leg_focal="Ключевой контур изоляции",
        desc="Архитектура Revit Bridge v1.1: AI-агент подключается по MCP 2025-11-25 (stdio или opt-in HTTP+Bearer с Elicitation) к нативному Rust MCP-серверу с QuickJS Code Mode 2.0 (48 операций), Dry-Run токенами, офлайн-чтением .rvt через rvt-rs, on-demand SQLite/Diff/Excel аналитикой и политиками HKLM; по Win32 Named Pipe живые задания уходят в защищённый Roslyn-песочницей C#-аддин (Revit 2021-2027) с ExecutionGuard, 3D-контекстом в мм, Annotated Capture и Snapshot Export.",
    ),
}

CYCLES_TEXT = {
    "en": dict(
        title="Core Working Cycles (v1.1)",
        subtitle="How agents understand 3D models, apply guarded edits, batch-model in chunks, and run offline SQLite/Excel QC",
        c1_title="1. 3D Understanding Loop (Read · Low Token)",
        c1_s1=("Schema Discovery", "revit_tools (.d.ts) · -70% tokens"),
        c1_s2=("Level 1: Scene Graph", "levels · grids (mm) · rooms · views"),
        c1_s3=("Level 2: Spatial Query", "in_room / near · mm primitives"),
        c1_s4=("Level 3: Visual Proof", "highlight · dimOthers · #1..N + legend"),
        c1_loop="re-query or inspect visually if anomaly detected",
        c2_title="2. Safe Mutation Loop (Write · 1 Undo)",
        c2_s1=("Script Dry-Run", "revit_code_mode(dryRun: true)"),
        c2_s2=("Sandbox + Preview", "Roslyn check · rollback tx"),
        c2_s3=("Diff + Token / Elicit", "SHA-256 confirmToken · Elicitation"),
        c2_s4=("Atomic Commit", "ExecutionGuard · 1 Undo · verified"),
        c2_loop="reject & refine script if warnings or diff fail review",
        c3_title="3. Durable Modeling Loop (Batch Chunks)",
        c3_s1=("Chunk Plan", "revit_model_chunks (items[])"),
        c3_s2=("Adaptive Slice", "~500 ms budget · Revit UI yields"),
        c3_s3=("Preservation Guard", "up to 20,000 ID+UniqueId locked"),
        c3_s4=("Checkpoint & Verify", "verifyCode query · durable resume"),
        c3_loop="next adaptive chunk until completed or cancelled cleanly",
        c4_title="4. Offline & Analytics Loop (Zero-Revit / On-Demand SQLite)",
        c4_s1=("Offline .rvt / Snapshot", "rvt-rs (no Revit) or snapshot_export"),
        c4_s2=("Indexed SQLite", "on-demand .sqlite · zero bg drift"),
        c4_s3=("revit.sql & Diff", "read-only SQL · v1 vs v2 UniqueId"),
        c4_s4=("QC Issue Register", "styled .xlsx · OWASP CSV · JSON"),
        c4_loop="attach Annotated Capture PNGs & re-diff after revisions",
        leg_step="Forward step",
        leg_loop="Iterative cycle / refinement",
        leg_guard="Guarded boundary",
        desc="Four operational cycles of Revit Bridge v1.1: low-token 3D understanding in millimeters, safe mutation with script-level dry-run and confirm tokens, durable adaptive chunk modeling, and offline .rvt / on-demand SQLite, Diff, and Excel QC reporting.",
    ),
    "ru": dict(
        title="Рабочие циклы агента (v1.1)",
        subtitle="Как ИИ понимает 3D-модель, безопасно вносит правки, моделирует порциями и проводит аудит в SQLite / Excel",
        c1_title="1. Цикл понимания 3D (Чтение · минимум токенов)",
        c1_s1=("Поиск операций", "revit_tools (.d.ts) · -70% токенов"),
        c1_s2=("Уровень 1: Scene Graph", "уровни · оси (мм) · комнаты · виды"),
        c1_s3=("Уровень 2: Spatial Query", "in_room / near · примитивы в мм"),
        c1_s4=("Уровень 3: Визуализация", "highlight · dimOthers · #1..N + легенда"),
        c1_loop="повторный локальный запрос или визуальная проверка при расхождении",
        c2_title="2. Цикл безопасной правки (Запись · 1 Undo)",
        c2_s1=("Скрипт Dry-Run", "revit_code_mode(dryRun: true)"),
        c2_s2=("Песочница + Preview", "Roslyn-проверка · откат tx"),
        c2_s3=("Diff + Токен / Elicit", "SHA-256 confirmToken · Elicitation"),
        c2_s4=("Атомарный Commit", "ExecutionGuard · 1 Undo · проверка"),
        c2_loop="отказ и доработка скрипта при предупреждениях или неверном diff",
        c3_title="3. Цикл пакетного моделирования (Chunks)",
        c3_s1=("План порций", "revit_model_chunks (items[])"),
        c3_s2=("Адаптивная порция", "бюджет ~500 мс · UI Revit не висит"),
        c3_s3=("Защита элементов", "до 20 000 ID+UniqueId под охраной"),
        c3_s4=("Checkpoint и Verify", "проверка verifyCode · сохранение прогресса"),
        c3_loop="следующая адаптивная порция до завершения или безопасной отмены",
        c4_title="4. Цикл офлайн-анализа и аудита (Без Revit / On-Demand SQLite)",
        c4_s1=("Offline .rvt / Снепшот", "rvt-rs (без Revit) или snapshot_export"),
        c4_s2=("Индексный SQLite", "on-demand .sqlite · без рассинхрона"),
        c4_s3=("revit.sql и Model Diff", "read-only SQL · сверка v1 vs v2"),
        c4_s4=("Реестр замечаний QC", "оформленный .xlsx · CSV · JSON"),
        c4_loop="приложить PNG из Annotated Capture и переснять diff после исправлений",
        leg_step="Основной шаг",
        leg_loop="Итеративный цикл / доработка",
        leg_guard="Защищённый контур",
        desc="Четыре рабочих цикла Revit Bridge v1.1: понимание 3D-модели в миллиметрах, безопасная запись через Dry-Run и confirmToken, пакетное моделирование адаптивными порциями и офлайн-анализ .rvt / on-demand SQLite, Model Diff и Excel-реестр замечаний.",
    ),
}


def txt(x, y, value, size=14, anchor="middle", fill="#171717", weight=600):
    return (
        f'<text x="{x:g}" y="{y:g}" text-anchor="{anchor}" '
        f'font-family="Arial, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif" '
        f'font-size="{size}" font-weight="{weight}" fill="{fill}">{escape(value)}</text>'
    )


def dash_seg(x1, y1, x2, y2, on=5, step=9):
    dx_total = x2 - x1
    dy_total = y2 - y1
    length = (dx_total * dx_total + dy_total * dy_total) ** 0.5
    if length < 1e-6:
        return ""
    dx, dy = dx_total / length, dy_total / length
    parts = []
    s = 0.0
    while s < length:
        e = min(s + on, length)
        parts.append(f"M {x1 + dx * s:.1f},{y1 + dy * s:.1f} L {x1 + dx * e:.1f},{y1 + dy * e:.1f}")
        s += step
    return " ".join(parts)


def dash_poly(points, on=5, step=9):
    segs = []
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        segs.append(dash_seg(x1, y1, x2, y2, on=on, step=step))
    return " ".join(s for s in segs if s)


def arrow_head(x, y, direction="right", fill="#737373"):
    if direction == "right":
        pts = f"{x - 7:g},{y - 4:g} {x:g},{y:g} {x - 7:g},{y + 4:g}"
    elif direction == "left":
        pts = f"{x + 7:g},{y - 4:g} {x:g},{y:g} {x + 7:g},{y + 4:g}"
    elif direction == "down":
        pts = f"{x - 4:g},{y - 7:g} {x:g},{y:g} {x + 4:g},{y - 7:g}"
    else:  # up
        pts = f"{x - 4:g},{y + 7:g} {x:g},{y:g} {x + 4:g},{y + 7:g}"
    return f'<polygon points="{pts}" fill="{fill}"/>'


def box(x, y, w, h, title, sub="", focal=False, optional=False, title_size=15, sub_size=11):
    fill = "#f4f4f5" if focal else "#ffffff"
    stroke = "none" if optional else ("#171717" if focal else "#737373")
    sw = 2 if focal else 1
    out = [f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>']
    if optional:
        d = " ".join([
            dash_seg(x, y, x + w, y),
            dash_seg(x + w, y, x + w, y + h),
            dash_seg(x + w, y + h, x, y + h),
            dash_seg(x, y + h, x, y),
        ])
        out.append(f'<path d="{d}" fill="none" stroke="#737373" stroke-width="1"/>')
    if sub:
        out.append(txt(x + w / 2, y + h / 2 - 4, title, title_size, weight=600))
        out.append(txt(x + w / 2, y + h / 2 + 16, sub, sub_size, fill="#5b616a", weight=400))
    else:
        out.append(txt(x + w / 2, y + h / 2 + 5, title, title_size, weight=600))
    return f'<g data-node="{escape(title)}">' + "".join(out) + "</g>"


def wrap_html(lang, title, svg_text, min_w):
    return (
        f'<!DOCTYPE html>\n<html lang="{lang}"><head><meta charset="UTF-8">'
        f'<meta name="viewport" content="width=device-width, initial-scale=1.0">'
        f"<title>Revit Bridge — {escape(title)}</title>"
        f"<style>html,body {{ margin:0; background:#ffffff; }} "
        f".diagram-container {{ width:100%; overflow-x:auto; }} "
        f"svg {{ display:block; width:100%; min-width:{min_w}px; }} "
        f"@media print {{ .diagram-container {{ overflow-x:visible; }} svg {{ min-width:0; }} }}</style>"
        f'</head><body><main class="diagram-container">\n{svg_text}\n</main></body></html>\n'
    )


def build_architecture():
    for lang, t in ARCH_TEXT.items():
        slug = f"revit-bridge-{lang}"
        W, H = 1200, 916
        s = [
            f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="{slug}-title {slug}-desc" id="{slug}-root">',
            f'<title id="{slug}-title">Revit Bridge — {escape(t["title"])}</title>',
            f'<desc id="{slug}-desc">{escape(t["desc"])}</desc>',
            f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
            # Header
            txt(32, 54, "Revit Bridge", 28, "start", "#171717", 700),
            txt(32, 78, t["title"], 12.5, "start", "#5b616a", 400),
            # Right-aligned compact spec pill
            '<rect x="744" y="34" width="424" height="32" rx="16" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
            txt(956, 55, t["badge"], 11.2, "middle", "#171717", 600),
        ]

        # 3 Zone containers (y=112..768, height 656)
        zones = [
            (32, 112, 260, 656, t["z_client"]),
            (328, 112, 396, 656, t["z_server"]),
            (760, 112, 408, 656, t["z_revit"]),
        ]
        for zx, zy, zw, zh, zlabel in zones:
            s.append(f'<rect x="{zx}" y="{zy}" width="{zw}" height="{zh}" rx="8" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
            s.append(txt(zx + 20, zy + 28, zlabel, 12, "start", "#5b616a", 600))

        # --- Solid primary connectors ---
        s += [
            # Zone 1: Agent -> MCP
            '<path d="M 162,232 V 262" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(162, 266, "down"),
            # MCP -> Code Mode 2.0 (discovery + execution)
            '<path d="M 272,304 H 302 Q 310,304 310,296 V 202 Q 310,194 318,194 H 346" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(350, 194, "right"),
            '<rect x="276" y="236" width="68" height="20" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(310, 250, t["e_discover"], 9.5, "middle", "#5b616a", 600),
            # Skills -> MCP (optional dashed)
            f'<path d="{dash_seg(162, 646, 162, 348)}" fill="none" stroke="#737373" stroke-width="1.2"/>',
            arrow_head(162, 344, "up"),

            # Zone 2: Code Mode -> Dry-Run -> (Offline RVT | SQLite & Excel) -> Security -> IPC
            '<path d="M 526,234 V 262" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 266, "down"),
            # Dry-Run splits to Offline RVT (left) & SQLite/Excel (right)
            '<path d="M 526,342 V 360 H 436 V 374" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(436, 378, "down"),
            '<path d="M 526,342 V 360 H 616 V 374" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(616, 378, "down"),
            # Both merge into Security & Policy
            '<path d="M 436,454 V 474 H 526 V 490" fill="none" stroke="#737373" stroke-width="1.4"/>',
            '<path d="M 616,454 V 474 H 526 V 490" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 494, "down"),
            # Security & Policy -> Transport & Queue
            '<path d="M 526,570 V 642" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 646, "down"),

            # Rust IPC -> Revit Roslyn Sandbox (Named Pipe pipe/1)
            '<path d="M 700,688 H 734 Q 742,688 742,680 V 202 Q 742,194 750,194 H 778" fill="none" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(782, 194, "right", "#171717"),
            '<rect x="703" y="424" width="78" height="22" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(742, 439, t["e_pipe"], 10, "middle", "#171717", 600),

            # Zone 3: Sandbox -> ExecutionGuard -> (Spatial | Capture) -> On-Demand Snapshot -> Model
            '<path d="M 964,234 V 262" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(964, 266, "down"),
            '<path d="M 964,342 V 360 H 872 V 374" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(872, 378, "down"),
            '<path d="M 964,342 V 360 H 1056 V 374" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(1056, 378, "down"),
            '<path d="M 872,454 V 474 H 964 V 490" fill="none" stroke="#737373" stroke-width="1.4"/>',
            '<path d="M 1056,454 V 474 H 964 V 490" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(964, 494, "down"),
            '<path d="M 964,570 V 642" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(964, 646, "down"),

            # Bottom feedback return loop (dashed): Model -> Transport -> back into MCP Protocol
            f'<path d="{dash_poly([(964, 728), (964, 808), (310, 808), (310, 326), (276, 326)])}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            arrow_head(272, 326, "left", "#5b616a"),
            f'<path d="{dash_seg(526, 808, 526, 732)}" fill="none" stroke="#5b616a" stroke-width="1.3"/>',
            arrow_head(526, 728, "up", "#5b616a"),
            '<rect x="332" y="794" width="608" height="26" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(636, 811, t["e_return"], 10.5, "middle", "#5b616a", 400),
        ]

        # --- Nodes ---
        # Zone 1: AI Client
        s += [
            box(52, 152, 220, 80, t["agent"], t["agent_sub"], title_size=16),
            box(52, 266, 220, 78, t["mcp"], t["mcp_sub"], title_size=14, sub_size=9.5),
            box(52, 646, 220, 82, t["skills"], t["skills_sub"], optional=True, title_size=14, sub_size=9.8),
        ]
        # Zone 2: Rust MCP Server
        s += [
            box(352, 152, 348, 82, t["code_mode"], t["code_mode_sub"], focal=True, title_size=17),
            box(352, 266, 348, 76, t["dry_run"], t["dry_run_sub"], title_size=14, sub_size=10.5),
            box(352, 378, 168, 76, t["offline"], t["offline_sub"], title_size=13, sub_size=10),
            box(532, 378, 168, 76, t["analytics"], t["analytics_sub"], title_size=13, sub_size=10),
            box(352, 494, 348, 76, t["security"], t["security_sub"], title_size=14, sub_size=10.5),
            box(352, 646, 348, 82, t["ipc"], t["ipc_sub"], title_size=14),
        ]
        # Zone 3: Autodesk Revit
        s += [
            box(784, 152, 360, 82, t["sandbox"], t["sandbox_sub"], focal=True, title_size=16),
            box(784, 266, 360, 76, t["guard"], t["guard_sub"], title_size=15, sub_size=10.5),
            box(784, 378, 174, 76, t["spatial"], t["spatial_sub"], title_size=13.5, sub_size=10),
            box(970, 378, 174, 76, t["capture"], t["capture_sub"], title_size=13.5, sub_size=10),
            box(784, 494, 360, 76, t["snapshot"], t["snapshot_sub"], title_size=14, sub_size=10.5),
            box(784, 646, 360, 82, t["model"], t["model_sub"], title_size=15),
        ]

        # Footer legend
        s += [
            '<line x1="32" y1="852" x2="1168" y2="852" stroke="#e5e7eb" stroke-width="1"/>',
            '<path d="M 32,882 H 68" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(72, 882, "right", "#171717"),
            txt(84, 886, t["leg_solid"], 11.5, "start", "#5b616a", 400),
            f'<path d="{dash_seg(330, 882, 368, 882)}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            txt(380, 886, t["leg_dashed"], 11.5, "start", "#5b616a", 400),
            '<rect x="740" y="872" width="28" height="18" rx="4" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(780, 886, t["leg_focal"], 11.5, "start", "#5b616a", 400),
            "</svg>",
        ]

        image = "\n".join(s)
        (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + image + "\n", encoding="utf-8")
        (OUT / f"{slug}.html").write_text(wrap_html(lang, t["title"], image, W), encoding="utf-8")
        print(f"generated {slug}.svg")


def build_cycles():
    for lang, t in CYCLES_TEXT.items():
        slug = f"revit-bridge-cycles-{lang}"
        W, H = 1200, 780
        s = [
            f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="{slug}-title {slug}-desc" id="{slug}-root">',
            f'<title id="{slug}-title">Revit Bridge — {escape(t["title"])}</title>',
            f'<desc id="{slug}-desc">{escape(t["desc"])}</desc>',
            f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
            txt(32, 48, t["title"], 24, "start", "#171717", 700),
            txt(32, 72, t["subtitle"], 12.5, "start", "#5b616a", 400),
        ]

        lanes = [
            (96, t["c1_title"], [t["c1_s1"], t["c1_s2"], t["c1_s3"], t["c1_s4"]], t["c1_loop"], 3),
            (256, t["c2_title"], [t["c2_s1"], t["c2_s2"], t["c2_s3"], t["c2_s4"]], t["c2_loop"], 1),
            (416, t["c3_title"], [t["c3_s1"], t["c3_s2"], t["c3_s3"], t["c3_s4"]], t["c3_loop"], 2),
            (576, t["c4_title"], [t["c4_s1"], t["c4_s2"], t["c4_s3"], t["c4_s4"]], t["c4_loop"], 1),
        ]

        for ly, ltitle, steps, loop_label, focal_idx in lanes:
            s.append(f'<rect x="32" y="{ly}" width="1136" height="142" rx="8" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
            s.append(txt(52, ly + 24, ltitle, 12.5, "start", "#171717", 600))

            xs = [52, 336, 620, 904]
            bw, bh = 244, 62
            by = ly + 38
            for i, (st, ssub) in enumerate(steps):
                s.append(box(xs[i], by, bw, bh, st, ssub, focal=(i == focal_idx), title_size=13.5, sub_size=10.5))
                if i < 3:
                    x1 = xs[i] + bw
                    x2 = xs[i + 1] - 2
                    ym = by + bh / 2
                    s.append(f'<path d="M {x1},{ym:g} H {x2}" fill="none" stroke="#737373" stroke-width="1.4"/>')
                    s.append(arrow_head(xs[i + 1], ym, "right"))

            # Return cycle arrow along the bottom of the lane
            ry = ly + 124
            s.append(f'<path d="{dash_poly([(1026, by + bh), (1026, ry), (174, ry), (174, by + bh + 4)])}" fill="none" stroke="#5b616a" stroke-width="1.2"/>')
            s.append(arrow_head(174, by + bh, "up", "#5b616a"))
            s.append(f'<rect x="350" y="{ry - 11}" width="500" height="20" rx="4" fill="#fafafa"/>')
            s.append(txt(600, ry + 3, loop_label, 10.5, "middle", "#5b616a", 400))

        # Footer legend
        s += [
            '<line x1="32" y1="736" x2="1168" y2="736" stroke="#e5e7eb" stroke-width="1"/>',
            '<path d="M 32,760 H 68" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(72, 760, "right"),
            txt(84, 764, t["leg_step"], 11.5, "start", "#5b616a", 400),
            f'<path d="{dash_seg(280, 760, 318, 760)}" fill="none" stroke="#5b616a" stroke-width="1.2"/>',
            txt(330, 764, t["leg_loop"], 11.5, "start", "#5b616a", 400),
            '<rect x="640" y="750" width="28" height="18" rx="4" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(680, 764, t["leg_guard"], 11.5, "start", "#5b616a", 400),
            "</svg>",
        ]

        image = "\n".join(s)
        (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + image + "\n", encoding="utf-8")
        (OUT / f"{slug}.html").write_text(wrap_html(lang, t["title"], image, W), encoding="utf-8")
        print(f"generated {slug}.svg")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    build_architecture()
    build_cycles()
    build_code_mode()


CODE_MODE_TEXT = {
    "en": dict(
        title="Code Mode 2.0 — How It Works",
        subtitle="Orchestrating 48 Revit & offline operations in 1 LLM call inside an isolated QuickJS runtime",
        badge="2 MCP tools · 48 ops · QuickJS 32 MiB · -70% tokens",
        cmp_old_title="Traditional MCP (50–80 flat tools)",
        cmp_old_steps=["50+ JSON schemas", "Call #1", "2,000 raw els → LLM", "Calls #2..15"],
        cmp_old_note="10–20 LLM round-trips · burns context tokens on raw arrays & retries",
        cmp_new_title="Revit Bridge Code Mode 2.0 (2 tools)",
        cmp_new_steps=["revit_tools (.d.ts)", "1 JS script", "Filter in QuickJS", "Compact summary"],
        cmp_new_note="1 LLM call · -70% schema tokens · raw data stays local outside LLM context",
        z1="1. Discovery & Script (AI Agent)",
        z2="2. QuickJS Isolate (revit-bridge.exe)",
        z3="3. Execution (Offline or Live Revit)",
        n_discover="revit_tools (.d.ts)",
        n_discover_sub="auto-generated TypeScript · only needed ops",
        n_script="Concise JS Script",
        n_script_sub="async (revit, args) { ... }",
        code_lines=[
            "const s = await revit.sessions({});",
            "const sum = await revit.modelSummary({ ... });",
            "const bad = sum.rooms.filter(r => r.areaM2 <= 0);",
            "return { rooms: sum.roomsTotal, bad: bad.length };",
        ],
        e_call="revit_code_mode",
        n_vm="QuickJS Sandbox (rquickjs)",
        n_vm_sub="0 OS/FS/Net globals · 32 MiB RAM · 1 MiB stack · timeout interrupt",
        n_facade="Typed Facade: revit.* (48 ops)",
        n_facade_sub="loops, filtering & aggregation run locally in JS (0.77 ms / 2k els)",
        n_dry="Dry-Run Gate (dryRun: true)",
        n_dry_sub="writes → preview · SHA-256 token",
        n_pol="Policy & Limits",
        n_pol_sub="≤30 calls · HKLM GPO · Redact",
        e_offline="local (0 ms)",
        e_pipe="pipe/1 (0.1 ms)",
        n_off="Offline Rust Engine (no Revit)",
        n_off_sub="rvt-rs (.rvt) · SQLite · revit.sql · Diff · .xlsx",
        n_live="Revit Add-in (2021–2027)",
        n_live_sub="Roslyn Sandbox · ExecutionGuard (1 Undo)",
        n_live_sub2="Spatial 3D (mm) · Annotated Capture v2 · Snapshot",
        e_return="Only the final JS return value enters LLM context: compact JSON summary · diff + confirmToken · PNG/XLSX paths",
        leg_solid="Execution flow",
        leg_dashed="Compact return / dry-run feedback",
        leg_focal="Hard isolation boundary",
        desc="How Revit Bridge Code Mode 2.0 works: comparison with traditional 50-80 flat MCP tools, compact .d.ts discovery, execution inside a 32 MiB QuickJS isolate with Dry-Run confirm tokens and GPO policies, routing to either offline Rust rvt-rs/SQLite/Excel or live Revit via Named Pipe pipe/1, returning only a compact summary to the LLM.",
    ),
    "ru": dict(
        title="Code Mode 2.0 — как это работает",
        subtitle="Оркестрация 48 операций Revit и офлайн-анализа за 1 вызов ИИ внутри изолированного QuickJS",
        badge="2 MCP-тула · 48 операций · QuickJS 32 MiB · -70% токенов",
        cmp_old_title="Обычный MCP (50–80 плоских тулов)",
        cmp_old_steps=["50+ JSON-схем", "Вызов #1", "2 000 эл. → в LLM", "Вызовы #2..15"],
        cmp_old_note="10–20 раунд-трипов LLM · сжигает тысячи токенов контекста на сырых массивах",
        cmp_new_title="Revit Bridge Code Mode 2.0 (2 тула)",
        cmp_new_steps=["revit_tools (.d.ts)", "1 JS-скрипт", "Фильтр в QuickJS", "Сжатый итог"],
        cmp_new_note="1 вызов LLM · -70% токенов на схемах · сырые данные не попадают в контекст ИИ",
        z1="1. Поиск и скрипт (AI-агент)",
        z2="2. Изолят QuickJS (revit-bridge.exe)",
        z3="3. Исполнение (Офлайн или Revit)",
        n_discover="revit_tools (.d.ts)",
        n_discover_sub="авто-.d.ts · только нужные сигнатуры",
        n_script="Короткий JS-скрипт",
        n_script_sub="async (revit, args) { ... }",
        code_lines=[
            "const s = await revit.sessions({});",
            "const sum = await revit.modelSummary({ ... });",
            "const bad = sum.rooms.filter(r => r.areaM2 <= 0);",
            "return { rooms: sum.roomsTotal, bad: bad.length };",
        ],
        e_call="revit_code_mode",
        n_vm="Песочница QuickJS (rquickjs)",
        n_vm_sub="0 OS/FS/Net · лимит 32 MiB RAM · стек 1 MiB · таймер",
        n_facade="Типизированный фасад revit.* (48 операций)",
        n_facade_sub="циклы, фильтры и агрегация локально в JS (0.77 мс / 2000 эл.)",
        n_dry="Dry-Run (dryRun: true)",
        n_dry_sub="запись → preview · SHA-256 токен",
        n_pol="Политики и лимиты",
        n_pol_sub="≤30 вызовов · HKLM GPO · Redact",
        e_offline="локально",
        e_pipe="pipe/1 (0.1 мс)",
        n_off="Офлайн-движок Rust (без Revit)",
        n_off_sub="rvt-rs (.rvt) · SQLite · revit.sql · Diff · .xlsx",
        n_live="Аддин Revit (2021–2027)",
        n_live_sub="Roslyn Sandbox · ExecutionGuard (1 Undo)",
        n_live_sub2="Spatial 3D (мм) · Annotated Capture v2 · Snapshot",
        e_return="В контекст LLM возвращается только return JS: сжатый JSON · diff + confirmToken · пути PNG/XLSX",
        leg_solid="Основной поток выполнения",
        leg_dashed="Возврат сжатого итога / dry-run",
        leg_focal="Жёсткий контур изоляции",
        desc="Как работает Code Mode 2.0 в Revit Bridge: сравнение с обычными 50-80 тулами MCP, поиск операций через авто-.d.ts, выполнение короткого JS внутри песочницы QuickJS (32 MiB) с Dry-Run confirmToken и политиками GPO, маршрутизация в офлайн Rust (rvt-rs/SQLite/Excel) или живой Revit по pipe/1, и возврат в LLM только сжатой сводки.",
    ),
}


def mono_txt(x, y, value, size=10.5, fill="#171717", weight=400):
    return (
        f'<text x="{x:g}" y="{y:g}" text-anchor="start" '
        f'font-family="Consolas, Menlo, Monaco, monospace" '
        f'font-size="{size}" font-weight="{weight}" fill="{fill}">{escape(value)}</text>'
    )


def build_code_mode():
    for lang, t in CODE_MODE_TEXT.items():
        slug = f"revit-bridge-code-mode-{lang}"
        W, H = 1200, 824
        s = [
            f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="{slug}-title {slug}-desc" id="{slug}-root">',
            f'<title id="{slug}-title">Revit Bridge — {escape(t["title"])}</title>',
            f'<desc id="{slug}-desc">{escape(t["desc"])}</desc>',
            f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
            # Header
            txt(32, 50, t["title"], 26, "start", "#171717", 700),
            txt(32, 74, t["subtitle"], 12.5, "start", "#5b616a", 400),
            '<rect x="758" y="30" width="410" height="32" rx="16" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
            txt(963, 51, t["badge"], 11.2, "middle", "#171717", 600),
        ]

        # --- Top Comparison Strip (y=98..224) ---
        # Left: Traditional MCP (dashed border, muted)
        s.append('<rect x="32" y="98" width="552" height="122" rx="8" fill="#fafafa" stroke="none"/>')
        d_old = " ".join([
            dash_seg(32, 98, 584, 98),
            dash_seg(584, 98, 584, 220),
            dash_seg(584, 220, 32, 220),
            dash_seg(32, 220, 32, 98),
        ])
        s.append(f'<path d="{d_old}" fill="none" stroke="#9ca3af" stroke-width="1.2"/>')
        s.append(txt(50, 122, t["cmp_old_title"], 12.5, "start", "#5b616a", 600))
        ox = [50, 182, 314, 446]
        for i, label in enumerate(t["cmp_old_steps"]):
            s.append(f'<rect x="{ox[i]}" y="136" width="118" height="40" rx="5" fill="#ffffff" stroke="#9ca3af" stroke-width="1"/>')
            s.append(txt(ox[i] + 59, 160, label, 10.2, "middle", "#5b616a", 600))
            if i < 3:
                s.append(f'<path d="M {ox[i]+118},156 H {ox[i+1]-2}" stroke="#9ca3af" stroke-width="1.2"/>')
                s.append(arrow_head(ox[i+1], 156, "right", "#9ca3af"))
        s.append(txt(50, 202, t["cmp_old_note"], 10.5, "start", "#737373", 400))

        # Right: Code Mode 2.0 (crisp focal border)
        s.append('<rect x="616" y="98" width="552" height="122" rx="8" fill="#f4f4f5" stroke="#171717" stroke-width="1.6"/>')
        s.append(txt(634, 122, t["cmp_new_title"], 12.5, "start", "#171717", 700))
        nx = [634, 766, 898, 1030]
        for i, label in enumerate(t["cmp_new_steps"]):
            fill_c = "#ffffff" if i != 2 else "#171717"
            txt_c = "#171717" if i != 2 else "#ffffff"
            s.append(f'<rect x="{nx[i]}" y="136" width="118" height="40" rx="5" fill="{fill_c}" stroke="#171717" stroke-width="1.2"/>')
            s.append(txt(nx[i] + 59, 160, label, 10.0, "middle", txt_c, 600))
            if i < 3:
                s.append(f'<path d="M {nx[i]+118},156 H {nx[i+1]-2}" stroke="#171717" stroke-width="1.4"/>')
                s.append(arrow_head(nx[i+1], 156, "right", "#171717"))
        s.append(txt(634, 202, t["cmp_new_note"], 10.5, "start", "#171717", 600))

        # --- 3 Main Pipeline Zone Containers (y=244..694, height 450) ---
        zones = [
            (32, 244, 300, 444, t["z1"]),
            (372, 244, 412, 444, t["z2"]),
            (824, 244, 344, 444, t["z3"]),
        ]
        for zx, zy, zw, zh, zlabel in zones:
            s.append(f'<rect x="{zx}" y="{zy}" width="{zw}" height="{zh}" rx="8" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
            s.append(txt(zx + 18, zy + 28, zlabel, 12, "start", "#5b616a", 600))

        # --- Connectors ---
        s += [
            # Zone 1: Discover -> Script
            '<path d="M 182,362 V 396" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(182, 400, "down"),
            # Zone 1 Script -> Zone 2 QuickJS Sandbox
            '<path d="M 312,462 H 342 Q 350,462 350,454 V 334 Q 350,326 358,326 H 388" fill="none" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(392, 326, "right", "#171717"),
            '<rect x="306" y="382" width="90" height="22" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(351, 397, t["e_call"], 9.5, "middle", "#171717", 600),

            # Zone 2: VM -> Facade -> (Dry-Run | Policy)
            '<path d="M 578,366 V 396" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(578, 400, "down"),
            '<path d="M 578,478 V 500 H 486 V 520" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(486, 524, "down"),
            '<path d="M 578,478 V 500 H 670 V 520" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(670, 524, "down"),

            # Zone 2 -> Zone 3 (Upper branch: Offline Rust)
            '<path d="M 762,438 H 796 Q 804,438 804,430 V 350 Q 804,342 812,342 H 840" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(844, 342, "right"),
            '<rect x="770" y="378" width="68" height="20" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(804, 392, t["e_offline"], 9.5, "middle", "#5b616a", 600),

            # Zone 2 -> Zone 3 (Lower branch: Live Revit via pipe/1)
            '<path d="M 762,566 H 840" fill="none" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(844, 566, "right", "#171717"),
            '<rect x="765" y="538" width="76" height="20" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(803, 552, t["e_pipe"], 9.5, "middle", "#171717", 600),

            # Bottom dashed return loop: Zone 3 -> Zone 2 -> Zone 1
            f'<path d="{dash_poly([(996, 626), (996, 728), (182, 728), (182, 606)])}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            arrow_head(182, 602, "up", "#5b616a"),
            f'<path d="{dash_seg(578, 728, 578, 610)}" fill="none" stroke="#5b616a" stroke-width="1.2"/>',
            arrow_head(578, 606, "up", "#5b616a"),
            '<rect x="242" y="714" width="700" height="26" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(592, 731, t["e_return"], 10.2, "middle", "#5b616a", 400),
        ]

        # --- Zone 1 Nodes ---
        s.append(box(52, 286, 260, 76, t["n_discover"], t["n_discover_sub"], title_size=14, sub_size=10))
        # Script node with inline mini JS snippet
        s += [
            '<rect x="52" y="400" width="260" height="200" rx="6" fill="#ffffff" stroke="#737373" stroke-width="1"/>',
            txt(182, 428, t["n_script"], 14.5, "middle", "#171717", 600),
            txt(182, 446, t["n_script_sub"], 10.5, "middle", "#5b616a", 400),
            '<rect x="64" y="460" width="236" height="126" rx="5" fill="#f4f4f5" stroke="#e5e7eb" stroke-width="1"/>',
        ]
        for idx, line in enumerate(t["code_lines"]):
            s.append(mono_txt(72, 484 + idx * 26, line, 8.1, "#171717"))

        # --- Zone 2 Nodes ---
        s += [
            box(394, 286, 368, 80, t["n_vm"], t["n_vm_sub"], focal=True, title_size=15.5, sub_size=9.8),
            box(394, 400, 368, 78, t["n_facade"], t["n_facade_sub"], title_size=14, sub_size=9.8),
            box(394, 524, 180, 82, t["n_dry"], t["n_dry_sub"], title_size=12.8, sub_size=9.6),
            box(582, 524, 180, 82, t["n_pol"], t["n_pol_sub"], title_size=12.8, sub_size=9.6),
        ]

        # --- Zone 3 Nodes ---
        s.append(box(846, 294, 302, 96, t["n_off"], t["n_off_sub"], title_size=14, sub_size=10))
        # Live Revit focal box (3 lines for clarity)
        s += [
            '<rect x="846" y="492" width="302" height="134" rx="6" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(997, 534, t["n_live"], 15.5, "middle", "#171717", 600),
            txt(997, 560, t["n_live_sub"], 10.8, "middle", "#171717", 600),
            txt(997, 584, t["n_live_sub2"], 10.0, "middle", "#5b616a", 400),
        ]

        # Footer legend
        s += [
            '<line x1="32" y1="764" x2="1168" y2="764" stroke="#e5e7eb" stroke-width="1"/>',
            '<path d="M 32,792 H 68" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(72, 792, "right", "#171717"),
            txt(84, 796, t["leg_solid"], 11.5, "start", "#5b616a", 400),
            f'<path d="{dash_seg(330, 792, 368, 792)}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            txt(380, 796, t["leg_dashed"], 11.5, "start", "#5b616a", 400),
            '<rect x="740" y="782" width="28" height="18" rx="4" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(780, 796, t["leg_focal"], 11.5, "start", "#5b616a", 400),
            "</svg>",
        ]

        image = "\n".join(s)
        (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + image + "\n", encoding="utf-8")
        (OUT / f"{slug}.html").write_text(wrap_html(lang, t["title"], image, W), encoding="utf-8")
        print(f"generated {slug}.svg")


if __name__ == "__main__":
    main()
