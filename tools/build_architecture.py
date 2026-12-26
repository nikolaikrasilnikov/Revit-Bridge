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
        title="Architecture & Data Flow",
        badge="1.48 MB · 0 deps · Revit 2021–2027 · MIT",
        z_client="AI Client (11 supported)",
        z_server="Local Rust MCP Server (revit-bridge.exe)",
        z_revit="Autodesk Revit (2021–2027 · net48 / net8 / net10)",
        agent="AI Agent",
        agent_sub="Claude · Cursor · Codex · VS Code · CLI",
        mcp="MCP 2025-11-25",
        mcp_sub="stdio JSON-RPC · Annotations · Resources",
        skills="Skills & Team Packs",
        skills_sub="optional instructions · .mcptools.json",
        code_mode="Code Mode 2.0",
        code_mode_sub="QuickJS Isolate (32 MiB) · Auto .d.ts · 40 ops",
        dry_run="Dry-Run → Confirm → Commit",
        dry_run_sub="preview diff · SHA-256 token (5m) · 1 Undo",
        security="Security & Policy",
        security_sub="HKLM GPO · Path Redaction · Read-Only · 0 telemetry",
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
        model="Revit Model (RVT)",
        model_sub="Live Document · Studio UI · My Tools",
        e_discover=".d.ts / calls",
        e_pipe="pipe/1 (0.1 ms)",
        e_return="Feedback loop: mm primitives · PNG + #1..N legend · diff / receipt (0 tokens when returnImage=false)",
        leg_solid="Primary execution flow",
        leg_dashed="Feedback loop / fallback / optional",
        leg_focal="Core isolation boundary",
        desc="AI agents connect over MCP 2025-11-25 to the 1.48 MB native Rust MCP server with QuickJS Code Mode 2.0, Dry-Run confirm tokens, and HKLM policies; Win32 Named Pipe dispatches jobs to the Roslyn-sandboxed C# Revit add-in with ExecutionGuard, 3D spatial context in millimeters, and Navisworks-style Annotated Capture.",
    ),
    "ru": dict(
        title="Архитектура и схема работы",
        badge="1.48 МБ · 0 зависимостей · Revit 2021–2027 · MIT",
        z_client="AI-клиент (11 клиентов)",
        z_server="Локальный Rust MCP-сервер (revit-bridge.exe)",
        z_revit="Autodesk Revit (2021–2027 · net48 / net8 / net10)",
        agent="AI-агент",
        agent_sub="Claude · Cursor · Codex · VS Code · CLI",
        mcp="Протокол MCP 2025-11-25",
        mcp_sub="stdio JSON-RPC · Annotations · Resources",
        skills="Skills и Team Packs",
        skills_sub="опциональные инструкции · .mcptools.json",
        code_mode="Code Mode 2.0",
        code_mode_sub="QuickJS Isolate (32 MiB) · Авто-.d.ts · 40 операций",
        dry_run="Цикл Dry-Run → Confirm → Commit",
        dry_run_sub="preview diff · SHA-256 токен (5 мин) · 1 Undo",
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
        model="Модель Revit (RVT)",
        model_sub="Живой документ · Studio UI · My Tools",
        e_discover=".d.ts / вызовы",
        e_pipe="pipe/1 (0.1 мс)",
        e_return="Цикл обратной связи: примитивы в мм · PNG + легенда #1..N · diff / квитанция (0 токенов при returnImage=false)",
        leg_solid="Основной путь выполнения",
        leg_dashed="Обратная связь / fallback / опционально",
        leg_focal="Ключевой контур изоляции",
        desc="AI-агент общается по MCP 2025-11-25 с нативным Rust-сервером (1.48 МБ) с QuickJS Code Mode 2.0, Dry-Run токенами и политиками HKLM; по Win32 Named Pipe задания уходят в защищённый Roslyn-песочницей C#-аддин с ExecutionGuard, пространственным 3D-контекстом в миллиметрах и Annotated Capture.",
    ),
}

CYCLES_TEXT = {
    "en": dict(
        title="Core Working Cycles",
        subtitle="How agents inspect 3D models, apply guarded edits, and run durable chunk batches",
        c1_title="1. 3D Understanding Loop (Read · Low Token)",
        c1_s1=("Schema Discovery", "revit_tools (.d.ts) · -70% tokens"),
        c1_s2=("Level 1: Scene Graph", "levels · grids (mm) · rooms · views"),
        c1_s3=("Level 2: Spatial Query", "in_room / near · mm primitives"),
        c1_s4=("Level 3: Visual Proof", "highlight · dimOthers · #1..N + legend"),
        c1_loop="re-query or inspect visually if anomaly detected",
        c2_title="2. Safe Mutation Loop (Write · 1 Undo)",
        c2_s1=("Script Dry-Run", "revit_code_mode(dryRun: true)"),
        c2_s2=("Sandbox + Preview", "Roslyn check · rollback tx"),
        c2_s3=("Diff + Token", "SHA-256 confirmToken (5m TTL)"),
        c2_s4=("Atomic Commit", "ExecutionGuard · 1 Undo · verified"),
        c2_loop="reject & refine script if warnings or diff fail review",
        c3_title="3. Durable Modeling Loop (Batch Chunks)",
        c3_s1=("Chunk Plan", "revit_model_chunks (items[])"),
        c3_s2=("Adaptive Slice", "~500 ms budget · Revit UI yields"),
        c3_s3=("Preservation Guard", "up to 20,000 ID+UniqueId locked"),
        c3_s4=("Checkpoint & Verify", "verifyCode query · durable resume"),
        c3_loop="next adaptive chunk until completed or cancelled cleanly",
        leg_step="Forward step",
        leg_loop="Iterative cycle / refinement",
        leg_guard="Guarded boundary",
        desc="Three operational cycles of Revit Bridge v1.0: low-token 3D understanding in millimeters, safe mutation with script-level dry-run and confirm tokens, and durable adaptive chunk modeling.",
    ),
    "ru": dict(
        title="Рабочие циклы агента",
        subtitle="Как ИИ понимает 3D-модель, безопасно вносит правки и моделирует короткими порциями",
        c1_title="1. Цикл понимания 3D (Чтение · минимум токенов)",
        c1_s1=("Поиск операций", "revit_tools (.d.ts) · -70% токенов"),
        c1_s2=("Уровень 1: Scene Graph", "уровни · оси (мм) · комнаты · виды"),
        c1_s3=("Уровень 2: Spatial Query", "in_room / near · примитивы в мм"),
        c1_s4=("Уровень 3: Визуализация", "highlight · dimOthers · #1..N + легенда"),
        c1_loop="повторный локальный запрос или визуальная проверка при расхождении",
        c2_title="2. Цикл безопасной правки (Запись · 1 Undo)",
        c2_s1=("Скрипт Dry-Run", "revit_code_mode(dryRun: true)"),
        c2_s2=("Песочница + Preview", "Roslyn-проверка · откат tx"),
        c2_s3=("Diff + Токен", "SHA-256 confirmToken (5 мин)"),
        c2_s4=("Атомарный Commit", "ExecutionGuard · 1 Undo · проверка"),
        c2_loop="отказ и доработка скрипта при предупреждениях или неверном diff",
        c3_title="3. Цикл пакетного моделирования (Chunks)",
        c3_s1=("План порций", "revit_model_chunks (items[])"),
        c3_s2=("Адаптивная порция", "бюджет ~500 мс · UI Revit не висит"),
        c3_s3=("Защита элементов", "до 20 000 ID+UniqueId под охраной"),
        c3_s4=("Checkpoint и Verify", "проверка verifyCode · сохранение прогресса"),
        c3_loop="следующая адаптивная порция до завершения или безопасной отмены",
        leg_step="Основной шаг",
        leg_loop="Итеративный цикл / доработка",
        leg_guard="Защищённый контур",
        desc="Три рабочих цикла Revit Bridge v1.0: понимание 3D-модели в миллиметрах, безопасная запись через Dry-Run и confirmToken, и пакетное моделирование адаптивными порциями.",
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
        W, H = 1200, 820
        s = [
            f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="{slug}-title {slug}-desc" id="{slug}-root">',
            f'<title id="{slug}-title">Revit Bridge — {escape(t["title"])}</title>',
            f'<desc id="{slug}-desc">{escape(t["desc"])}</desc>',
            f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
            # Header
            txt(32, 54, "Revit Bridge", 28, "start", "#171717", 700),
            txt(32, 78, t["title"], 12.5, "start", "#5b616a", 400),
            # Right-aligned compact spec pill
            '<rect x="790" y="34" width="378" height="32" rx="16" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
            txt(979, 55, t["badge"], 11.5, "middle", "#171717", 600),
        ]

        # 3 Zone containers
        zones = [
            (32, 112, 260, 560, t["z_client"]),
            (328, 112, 396, 560, t["z_server"]),
            (760, 112, 408, 560, t["z_revit"]),
        ]
        for zx, zy, zw, zh, zlabel in zones:
            s.append(f'<rect x="{zx}" y="{zy}" width="{zw}" height="{zh}" rx="8" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
            s.append(txt(zx + 20, zy + 28, zlabel, 12, "start", "#5b616a", 600))

        # --- Solid primary connectors ---
        # Agent -> MCP -> Code Mode 2.0
        s += [
            '<path d="M 162,232 V 274" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(162, 278, "down"),
            # MCP -> Code Mode 2.0 (discovery + execution)
            '<path d="M 272,306 H 302 Q 310,306 310,298 V 202 Q 310,194 318,194 H 346" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(350, 194, "right"),
            '<rect x="276" y="236" width="68" height="20" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(310, 250, t["e_discover"], 9.5, "middle", "#5b616a", 600),
            # Skills -> MCP/Agent (optional dashed)
            f'<path d="{dash_seg(162, 548, 162, 360)}" fill="none" stroke="#737373" stroke-width="1.2"/>',
            arrow_head(162, 356, "up"),
            # Inside Rust MCP Server: Code Mode -> Dry-Run -> Security -> IPC
            '<path d="M 526,236 V 274" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 278, "down"),
            '<path d="M 526,356 V 394" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 398, "down"),
            '<path d="M 526,476 V 544" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(526, 548, "down"),
            # Rust IPC -> Revit Roslyn Sandbox (Named Pipe pipe/1)
            '<path d="M 700,590 H 734 Q 742,590 742,582 V 202 Q 742,194 750,194 H 778" fill="none" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(782, 194, "right", "#171717"),
            '<rect x="703" y="362" width="78" height="22" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(742, 377, t["e_pipe"], 10, "middle", "#171717", 600),
            # Inside Revit: Sandbox -> ExecutionGuard -> (Spatial + Capture) -> Model
            '<path d="M 964,236 V 274" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(964, 278, "down"),
            # ExecutionGuard splits to Spatial (left) and Capture (right)
            '<path d="M 964,356 V 376 H 872 V 394" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(872, 398, "down"),
            '<path d="M 964,356 V 376 H 1056 V 394" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(1056, 398, "down"),
            # Spatial + Capture -> Model
            '<path d="M 872,476 V 512 H 964 V 544" fill="none" stroke="#737373" stroke-width="1.4"/>',
            '<path d="M 1056,476 V 512 H 964 V 544" fill="none" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(964, 548, "down"),
            # Bottom feedback return loop (dashed): Model -> Transport -> back into MCP Protocol
            f'<path d="{dash_poly([(964, 632), (964, 712), (310, 712), (310, 332), (276, 332)])}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            arrow_head(272, 332, "left", "#5b616a"),
            f'<path d="{dash_seg(526, 712, 526, 636)}" fill="none" stroke="#5b616a" stroke-width="1.3"/>',
            arrow_head(526, 632, "up", "#5b616a"),
            '<rect x="336" y="698" width="600" height="26" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
            txt(636, 715, t["e_return"], 10.5, "middle", "#5b616a", 400),
        ]

        # --- Nodes ---
        # Zone 1: AI Client
        s += [
            box(52, 152, 220, 80, t["agent"], t["agent_sub"], title_size=16),
            box(52, 278, 220, 78, t["mcp"], t["mcp_sub"], title_size=14),
            box(52, 548, 220, 74, t["skills"], t["skills_sub"], optional=True, title_size=14),
        ]
        # Zone 2: Rust MCP Server
        s += [
            box(352, 152, 348, 84, t["code_mode"], t["code_mode_sub"], focal=True, title_size=17),
            box(352, 278, 348, 78, t["dry_run"], t["dry_run_sub"], title_size=14),
            box(352, 398, 348, 78, t["security"], t["security_sub"], title_size=14),
            box(352, 548, 348, 84, t["ipc"], t["ipc_sub"], title_size=14),
        ]
        # Zone 3: Autodesk Revit
        s += [
            box(784, 152, 360, 84, t["sandbox"], t["sandbox_sub"], focal=True, title_size=16),
            box(784, 278, 360, 78, t["guard"], t["guard_sub"], title_size=15),
            box(784, 398, 174, 78, t["spatial"], t["spatial_sub"], title_size=13.5, sub_size=10),
            box(970, 398, 174, 78, t["capture"], t["capture_sub"], title_size=13.5, sub_size=10),
            box(784, 548, 360, 84, t["model"], t["model_sub"], title_size=15),
        ]

        # Footer legend
        s += [
            '<line x1="32" y1="756" x2="1168" y2="756" stroke="#e5e7eb" stroke-width="1"/>',
            '<path d="M 32,786 H 68" stroke="#171717" stroke-width="1.6"/>',
            arrow_head(72, 786, "right", "#171717"),
            txt(84, 790, t["leg_solid"], 11.5, "start", "#5b616a", 400),
            f'<path d="{dash_seg(330, 786, 368, 786)}" fill="none" stroke="#5b616a" stroke-width="1.4"/>',
            txt(380, 790, t["leg_dashed"], 11.5, "start", "#5b616a", 400),
            '<rect x="740" y="776" width="28" height="18" rx="4" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(780, 790, t["leg_focal"], 11.5, "start", "#5b616a", 400),
            "</svg>",
        ]

        image = "\n".join(s)
        (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + image + "\n", encoding="utf-8")
        (OUT / f"{slug}.html").write_text(wrap_html(lang, t["title"], image, W), encoding="utf-8")
        print(f"generated {slug}.svg")


def build_cycles():
    for lang, t in CYCLES_TEXT.items():
        slug = f"revit-bridge-cycles-{lang}"
        W, H = 1200, 620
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
            s.append(f'<rect x="360" y="{ry - 11}" width="480" height="20" rx="4" fill="#fafafa"/>')
            s.append(txt(600, ry + 3, loop_label, 10.5, "middle", "#5b616a", 400))

        # Footer legend
        s += [
            '<line x1="32" y1="576" x2="1168" y2="576" stroke="#e5e7eb" stroke-width="1"/>',
            '<path d="M 32,600 H 68" stroke="#737373" stroke-width="1.4"/>',
            arrow_head(72, 600, "right"),
            txt(84, 604, t["leg_step"], 11.5, "start", "#5b616a", 400),
            f'<path d="{dash_seg(280, 600, 318, 600)}" fill="none" stroke="#5b616a" stroke-width="1.2"/>',
            txt(330, 604, t["leg_loop"], 11.5, "start", "#5b616a", 400),
            '<rect x="640" y="590" width="28" height="18" rx="4" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
            txt(680, 604, t["leg_guard"], 11.5, "start", "#5b616a", 400),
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


if __name__ == "__main__":
    main()
