"""Generate v3 Telegram Carousel Cards (4 slides, 1200x900) for @bimdevopen.

Built around direct author feedback:
- Card 1: Big punchy value KPIs up front + merged 1-line Bridge->Revit flow + tight Yes/No filter.
- Card 2 (Featured Hero): REAL Autodesk Revit 2025 Annotated Capture floor plan + Studio Legend + 3 crisp facts.
- Card 3: Real empirical benchmark (Node.js vs C# .NET 8 vs Rust + QuickJS) with bar charts + WHY QuickJS (Memory Bomb test).
- Card 4: Offline .rvt (1.2 s) + Version Diff + Excel Issue Register on top; Ctrl+Z & safety compact at the bottom.

Zero em/en dashes, zero exclamation marks, crisp Swiss monochrome + authentic Revit capture accent.
"""
import base64
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "telegram" / "v3"
VIEW_3D_PNG = ROOT / "work" / "live-test" / "work" / "annotated-3d.png"


def txt(x, y, value, size=16, anchor="start", fill="#171717", weight=600):
    return (
        f'<text x="{x:g}" y="{y:g}" text-anchor="{anchor}" '
        f'font-family="Arial, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif" '
        f'font-size="{size}" font-weight="{weight}" fill="{fill}">{escape(value)}</text>'
    )


def arrow_right(x1, y, x2, fill="#171717", sw=2.0):
    return (
        f'<path d="M {x1:g},{y:g} H {x2 - 3:g}" stroke="{fill}" stroke-width="{sw}"/>'
        f'<polygon points="{x2 - 9:g},{y - 5:g} {x2:g},{y:g} {x2 - 9:g},{y + 5:g}" fill="{fill}"/>'
    )


def check_badge(cx, cy, ok=True):
    if ok:
        return (
            f'<circle cx="{cx}" cy="{cy}" r="10.5" fill="#171717"/>'
            f'<path d="M {cx-4.2},{cy+0.5} L {cx-1.1},{cy+3.6} L {cx+4.8},{cy-3.4}" '
            f'fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>'
        )
    return (
        f'<circle cx="{cx}" cy="{cy}" r="10.5" fill="#e5e7eb"/>'
        f'<path d="M {cx-3.6},{cy-3.6} L {cx+3.6},{cy+3.6} M {cx+3.6},{cy-3.6} L {cx-3.6},{cy+3.6}" '
        f'fill="none" stroke="#5b616a" stroke-width="2" stroke-linecap="round"/>'
    )


def header(W, title, sub, badge, badge_w=300):
    bx = W - 40 - badge_w
    return [
        f'<rect width="{W}" height="900" fill="#ffffff"/>',
        txt(40, 62, title, 30, "start", "#171717", 700),
        txt(40, 92, sub, 15, "start", "#5b616a", 400),
        f'<rect x="{bx}" y="36" width="{badge_w}" height="36" rx="18" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
        txt(bx + badge_w / 2, 59, badge, 13, "middle", "#171717", 600),
    ]


def footer(W, left_text, right_text):
    return [
        f'<line x1="40" y1="844" x2="{W - 40}" y2="844" stroke="#e5e7eb" stroke-width="1"/>',
        txt(40, 874, left_text, 13, "start", "#737373", 400),
        txt(W - 40, 874, right_text, 13, "end", "#737373", 600),
    ]


def save_card(slug, title, svg_lines):
    svg = "\n".join(svg_lines)
    (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + svg + "\n", encoding="utf-8")
    html = (
        '<!DOCTYPE html>\n<html lang="ru"><head><meta charset="UTF-8">'
        f"<title>{escape(title)}</title>"
        "<style>html,body{margin:0;padding:0;background:#ffffff;}svg{display:block;width:1200px;height:auto;}</style>"
        f"</head><body>\n{svg}\n</body></html>\n"
    )
    (OUT / f"{slug}.html").write_text(html, encoding="utf-8")
    print(f"generated v3/{slug}.svg")


def build_card_1():
    """Card 1: Big Value KPIs up front + clean 1-line flow + concise Yes/No filter."""
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Revit Bridge v1.1: главные цифры",
        "Мост между ИИ-ассистентом и Revit на Rust: быстро, локально и без лишних программ",
        "Бесплатно · MIT · 0 телеметрии",
        badge_w=274,
    )

    # --- TOP HERO: 4 BIG KPI TILES (y=124..304) ---
    kpis = [
        (40, "5.3 мс", "старт моста", "в 46 раз быстрее Node.js", True),
        (324, "-70%", "расход лимитов ИИ", "Code Mode вместо 60 тулов", True),
        (608, "0", "лишних программ", "1 MSI, без Python и Node", False),
        (892, "2021-2027", "все версии Revit", "+ чтение .rvt без Revit", False),
    ]
    for kx, big, l1, l2, dark_top in kpis:
        fill = "#f4f4f5" if dark_top else "#ffffff"
        stroke = "#171717" if dark_top else "#737373"
        sw = 2.0 if dark_top else 1.3
        big_size = 44 if len(big) <= 6 else 36
        s += [
            f'<rect x="{kx}" y="124" width="268" height="176" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>',
            txt(kx + 134, 198, big, big_size, "middle", "#171717", 700),
            txt(kx + 134, 240, l1, 15.5, "middle", "#171717", 700),
            txt(kx + 134, 268, l2, 12.8, "middle", "#5b616a", 400),
        ]

    # --- MIDDLE: SINGLE LINEAR FLOW (Bridge + Revit merged cleanly, y=328..516) ---
    s.append('<rect x="40" y="328" width="1120" height="184" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(68, 362, "Как устроен путь от задачи до результата", 14.5, "start", "#5b616a", 600))

    # Box 1: AI Client
    s += [
        '<rect x="68" y="384" width="256" height="102" rx="10" fill="#ffffff" stroke="#737373" stroke-width="1.3"/>',
        txt(196, 424, "Твой ИИ-ассистент", 16.5, "middle", "#171717", 700),
        txt(196, 452, "Claude · Cursor · Codex · VS Code", 12.2, "middle", "#5b616a", 400),
        arrow_right(324, 435, 366, "#171717", 2.0),
    ]

    # Box 2 (Merged focal Core): Revit Bridge + Revit / Offline .rvt
    s += [
        '<rect x="366" y="378" width="440" height="114" rx="10" fill="#171717"/>',
        txt(586, 412, "Revit Bridge (Rust + QuickJS)", 17.5, "middle", "#ffffff", 700),
        '<rect x="386" y="430" width="192" height="44" rx="7" fill="#27272a" stroke="#52525b" stroke-width="1"/>',
        txt(482, 457, "Живой Revit 2021-2027", 13, "middle", "#ffffff", 600),
        '<rect x="594" y="430" width="192" height="44" rx="7" fill="#27272a" stroke="#52525b" stroke-width="1"/>',
        txt(690, 457, "Офлайн .rvt (без Revit)", 13, "middle", "#ffffff", 600),
        arrow_right(806, 435, 848, "#171717", 2.0),
    ]

    # Box 3: Real Deliverables
    s += [
        '<rect x="848" y="384" width="284" height="102" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        txt(990, 422, "Готовый результат", 16.5, "middle", "#171717", 700),
        txt(990, 450, "Правка · План PNG · Excel · IFC", 12.8, "middle", "#5b616a", 600),
    ]

    # --- BOTTOM: CONCISE YES / NO FILTER (y=544..816) ---
    s.append(txt(40, 566, "Нужно ли это именно вам", 19, "start", "#171717", 700))

    # YES
    s.append('<rect x="40" y="586" width="544" height="228" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>')
    s.append(txt(68, 622, "Да, стоит ставить", 17, "start", "#171717", 700))
    yes_rows = [
        "BIM-координатор, ГАП или архитектор в Revit 2021-2027",
        "Много проверок моделей, параметров, таблиц и отчётов",
        "Принимаете и сравниваете модели подрядчиков",
    ]
    for i, label in enumerate(yes_rows):
        ry = 668 + i * 48
        s.append(check_badge(80, ry - 5, ok=True))
        s.append(txt(104, ry, label, 14.8, "start", "#171717", 500))

    # NO
    s.append('<rect x="616" y="586" width="544" height="228" rx="12" fill="#fafafa" stroke="#9ca3af" stroke-width="1.4" stroke-dasharray="6 5"/>')
    s.append(txt(644, 622, "Можно пройти мимо", 17, "start", "#5b616a", 700))
    no_rows = [
        "Открываете Revit раз в месяц просто посмотреть модель",
        "Не пользуетесь ИИ-ассистентами и не планируете",
        "Все задачи уже закрывают 2-3 готовые кнопки",
    ]
    for i, label in enumerate(no_rows):
        ry = 668 + i * 48
        s.append(check_badge(656, ry - 5, ok=False))
        s.append(txt(680, ry, label, 14.8, "start", "#5b616a", 400))

    s += footer(W, "@bimdevopen · Revit Bridge v1.1", "1 / 4")
    s.append("</svg>")
    save_card("01-core-value-tg", "Revit Bridge v1.1: главные цифры", s)


def build_card_2():
    """Card 2 (Featured Hero): REAL Autodesk Revit 2025 3D cutaway close-up + crisp #1..#3 callouts + Studio Legend."""
    W, H = 1200, 900
    b64 = base64.b64encode(VIEW_3D_PNG.read_bytes()).decode("ascii")
    s = [
        f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">',
        "<defs>",
        '  <clipPath id="view3d-crop"><rect x="42" y="128" width="1116" height="492" rx="10"/></clipPath>',
        '  <filter id="pill-shadow" x="-20%" y="-20%" width="140%" height="140%">'
        '    <feDropShadow dx="0" dy="3" stdDeviation="3" flood-color="#000000" flood-opacity="0.28"/>'
        '  </filter>',
        "</defs>",
    ]
    s += header(
        W,
        "Фишка для людей: умные 3D-скрины из Revit",
        "Реальный 3D-вид из Revit 2025: ИИ сам наезжает, красит цели, гасит фон и ставит номера",
        "Живой 3D-кадр · Revit 2025",
        badge_w=246,
    )

    # Outer crisp viewport frame around the real 3D Revit cutaway
    s.append('<rect x="40" y="126" width="1120" height="546" rx="12" fill="#ffffff" stroke="#171717" stroke-width="2"/>')
    # Source annotated-3d.png is 1440 x 2519.
    # Tightly cropped close-up onto the 3D stairwell + red architectural facade + windows + roof terrace
    # (showing source x≈220..1380, y≈240..1020 -> clean geometry with ZERO old badges!)
    s.append(
        f'<image href="data:image/png;base64,{b64}" x="-180" y="-120" width="1440" height="2519" '
        f'clip-path="url(#view3d-crop)"/>'
    )

    # Subtle top-left camera/mode pill inside 3D viewport
    s += [
        '<rect x="62" y="146" width="248" height="32" rx="16" fill="#ffffff" fill-opacity="0.92" stroke="#d1d5db" stroke-width="1"/>',
        txt(186, 167, "3D-разрез · Авто-зум (SectionBox)", 12, "middle", "#171717", 600),
    ]

    # Crisp upright v2 vector callout pins (#1, #2, #3) pointing precisely at real 3D geometry
    # #1 -> Red highlighted exterior facade wall (upper-left red area)
    s += [
        '<line x1="774" y1="274" x2="774" y2="338" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>',
        '<line x1="774" y1="274" x2="774" y2="338" stroke="#171717" stroke-width="2.2" stroke-linecap="round"/>',
        '<circle cx="774" cy="340" r="5" fill="#171717" stroke="#ffffff" stroke-width="2"/>',
        '<g filter="url(#pill-shadow)">',
        '  <rect x="744" y="242" width="60" height="36" rx="18" fill="#171717" stroke="#ffffff" stroke-width="2.5"/>',
        txt(774, 266, "#1", 16, "middle", "#ffffff", 700),
        "</g>",
    ]
    # #2 -> Middle 3D window opening on red facade
    s += [
        '<line x1="896" y1="436" x2="896" y2="496" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>',
        '<line x1="896" y1="436" x2="896" y2="496" stroke="#e53935" stroke-width="2.2" stroke-linecap="round"/>',
        '<circle cx="896" cy="498" r="5" fill="#e53935" stroke="#ffffff" stroke-width="2"/>',
        '<g filter="url(#pill-shadow)">',
        '  <rect x="866" y="404" width="60" height="36" rx="18" fill="#e53935" stroke="#ffffff" stroke-width="2.5"/>',
        txt(896, 428, "#2", 16, "middle", "#ffffff", 700),
        "</g>",
    ]
    # #3 -> Dimmed halftoned stairwell on left
    s += [
        '<line x1="408" y1="438" x2="408" y2="494" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>',
        '<line x1="408" y1="438" x2="408" y2="494" stroke="#5b616a" stroke-width="2.2" stroke-linecap="round"/>',
        '<circle cx="408" cy="496" r="5" fill="#5b616a" stroke="#ffffff" stroke-width="2"/>',
        '<g filter="url(#pill-shadow)">',
        '  <rect x="378" y="406" width="60" height="36" rx="18" fill="#5b616a" stroke="#ffffff" stroke-width="2.5"/>',
        txt(408, 430, "#3", 16, "middle", "#ffffff", 700),
        "</g>",
    ]

    # Dark Studio Legend Footer (matching AnnotatedCapture.cs v2!)
    s += [
        '<path d="M 41,620 H 1159 V 660 Q 1159,671 1148,671 H 52 Q 41,671 41,660 Z" fill="#171717"/>',
        '<circle cx="68" cy="646" r="6" fill="#171717" stroke="#ffffff" stroke-width="1.8"/>',
        txt(84, 651, "#1  Фасадная стена (подсветка)", 13.5, "start", "#ffffff", 600),
        '<circle cx="348" cy="646" r="6" fill="#e53935"/>',
        txt(364, 651, "#2  Оконный проём (проверка)", 13.5, "start", "#ffffff", 600),
        '<circle cx="628" cy="646" r="6" fill="#9ca3af"/>',
        txt(644, 651, "#3  Лестница (фон приглушён)", 13.5, "start", "#ffffff", 600),
        txt(1136, 651, "Revit 2025 · Annotated Capture v2", 12.8, "end", "#a1a1aa", 400),
    ]

    # Bottom 3 crisp value cards
    feats = [
        (40, "0 токенов ИИ", "когда скрин для человека", "картинка сохраняется сразу на диск"),
        (424, "Авто-зум + фон", "без ручных настроек вида", "сам обрезает 3D и приглушает фон"),
        (808, "Сразу в чат ГИПу", "понятно за 2 секунды", "вместо простыни из ID элементов"),
    ]
    for fx, fbig, fl1, fl2 in feats:
        s += [
            f'<rect x="{fx}" y="696" width="352" height="122" rx="10" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
            txt(fx + 24, 738, fbig, 22, "start", "#171717", 700),
            txt(fx + 24, 768, fl1, 14, "start", "#171717", 600),
            txt(fx + 24, 794, fl2, 12.8, "start", "#5b616a", 400),
        ]

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · Annotated Capture v2", "2 / 4")
    s.append("</svg>")
    save_card("02-annotated-capture-tg", "Фишка для людей: умные 3D-скрины из Revit", s)


def build_card_3():
    """Card 3: Empirical Stack Benchmark (Node.js vs C# .NET 8 vs Rust+QuickJS) + WHY QuickJS."""
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Почему Rust + QuickJS: реальные замеры",
        "Собрали и прогнали 4 стека на одном ПК под Windows. Вот почему победил Rust + QuickJS",
        "Честный бенчмарк · Windows x64",
        badge_w=278,
    )

    # --- LEFT PANEL: 3 CLEAN HORIZONTAL BAR CHARTS (x=40..624, y=126..816) ---
    s.append('<rect x="40" y="126" width="584" height="690" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(68, 166, "Замеры MCP-сервера (меньше = лучше)", 18, "start", "#171717", 700))

    charts = [
        (198, "Холодный старт (время до готовности)", [
            ("Node.js 24", 244.9, 244.9, "245 мс", False),
            ("C# .NET 8 (1 exe)", 102.2, 244.9, "102 мс", False),
            ("Rust + QuickJS", 5.3, 244.9, "5.3 мс  (46x)", True),
        ]),
        (406, "Потребление памяти RAM (пик)", [
            ("Node.js 24", 73.9, 94.5, "74 МБ", False),
            ("C# .NET 8 (1 exe)", 94.5, 94.5, "59-95 МБ", False),
            ("Rust + QuickJS", 5.8, 94.5, "5.8 МБ  (13x)", True),
        ]),
        (614, "Вес ядра на диске (без зависимостей)", [
            ("Node.js 24 + модули", 105.1, 105.1, "105 МБ", False),
            ("C# .NET 8 (1 exe)", 33.9, 105.1, "11-34 МБ", False),
            ("Rust + QuickJS (ядро)", 1.48, 105.1, "1.48 МБ*", True),
        ]),
    ]

    bar_x = 68
    bar_max_w = 370
    for cy, ctitle, rows in charts:
        s.append(txt(68, cy, ctitle, 14.5, "start", "#5b616a", 600))
        for idx, (lbl, val, vmax, vtext, highlight) in enumerate(rows):
            ry = cy + 20 + idx * 52
            bw = max(14, int((val / vmax) * bar_max_w))
            s.append(txt(68, ry + 13, lbl, 13, "start", "#171717" if highlight else "#5b616a", 700 if highlight else 400))
            s.append(f'<rect x="{bar_x}" y="{ry + 21}" width="{bar_max_w}" height="16" rx="8" fill="#e5e7eb"/>')
            bfill = "#171717" if highlight else "#9ca3af"
            s.append(f'<rect x="{bar_x}" y="{ry + 21}" width="{bw}" height="16" rx="8" fill="{bfill}"/>')
            s.append(txt(bar_x + bar_max_w + 16, ry + 34, vtext, 13.5, "start", "#171717" if highlight else "#5b616a", 700 if highlight else 600))

    s.append(txt(68, 796, "*Полный v1.1 с офлайн-чтением .rvt, SQLite и Excel в одном .exe = 14.1 МБ", 11.5, "start", "#737373", 400))

    # --- RIGHT PANEL: WHY QUICKJS + WHY RUST (x=648..1160, y=126..816) ---
    # Top block: Why QuickJS (Memory Bomb visual proof!)
    s += [
        '<rect x="648" y="126" width="512" height="404" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>',
        txt(676, 168, "Почему именно QuickJS", 20, "start", "#171717", 700),
        txt(676, 196, "Тест «Бомба памяти»: ИИ случайно запустил бесконечный массив", 13, "start", "#5b616a", 400),
        # Comparison bars inside right panel
        '<rect x="676" y="218" width="456" height="148" rx="10" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
        # Boa bar
        txt(696, 248, "Rust + Boa JS (прототип)", 13.5, "start", "#5b616a", 600),
        txt(1112, 248, "1 506 мс (нет лимита ОЗУ)", 13, "end", "#5b616a", 600),
        '<rect x="696" y="260" width="416" height="18" rx="9" fill="#e5e7eb"/>',
        '<rect x="696" y="260" width="416" height="18" rx="9" fill="#9ca3af"/>',
        # QuickJS bar
        txt(696, 314, "Rust + QuickJS (финал)", 14, "start", "#171717", 700),
        txt(1112, 314, "35 мс (отрублен на 32 МБ)", 13.5, "end", "#171717", 700),
        '<rect x="696" y="326" width="416" height="18" rx="9" fill="#e5e7eb"/>',
        '<rect x="696" y="326" width="20" height="18" rx="9" fill="#171717"/>',
        # 3 sharp bullets under chart
        check_badge(688, 404, ok=True),
        txt(710, 409, "Жёсткий потолок 32 МБ RAM: сервер не падает", 14, "start", "#171717", 600),
        check_badge(688, 448, ok=True),
        txt(710, 453, "ИИ пишет на JS чище всего: 0.77 мс на 2 000 эл.", 14, "start", "#171717", 600),
        check_badge(688, 492, ok=True),
        txt(710, 497, "Ноль доступа к диску и сети внутри JS-песочницы", 14, "start", "#171717", 600),
    ]

    # Bottom block: Why Rust + C# duo
    s += [
        '<rect x="648" y="554" width="512" height="262" rx="14" fill="#171717"/>',
        txt(676, 598, "Главный бонус связки Rust + C#", 19, "start", "#ffffff", 700),
        '<rect x="676" y="620" width="456" height="76" rx="9" fill="#27272a" stroke="#3f3f46" stroke-width="1"/>',
        txt(696, 652, "Rust снаружи (мост)", 15, "start", "#ffffff", 700),
        txt(696, 678, "Мгновенный старт + вшитый rvt-rs (читает .rvt без Revit)", 12.8, "start", "#d4d4d8", 400),
        '<rect x="676" y="712" width="456" height="76" rx="9" fill="#27272a" stroke="#3f3f46" stroke-width="1"/>',
        txt(696, 744, "C# внутри Revit (аддин 2021-2027)", 15, "start", "#ffffff", 700),
        txt(696, 770, "Родной Revit API + статическая проверка кода до запуска", 12.8, "start", "#d4d4d8", 400),
    ]

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · эмпирические замеры", "3 / 4")
    s.append("</svg>")
    save_card("03-benchmark-rust-quickjs-tg", "Почему Rust + QuickJS: реальные замеры", s)


def build_card_4():
    """Card 4: Offline .rvt + Diff + Excel on top (featured); Ctrl+Z & safety compact at bottom."""
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Офлайн-проверка, Excel и защита модели",
        "Проверка файлов без запуска Revit, готовый реестр замечаний и страховка от ошибок",
        "v1.1 · всё в одном файле",
        badge_w=236,
    )

    # --- TOP LEFT: Offline .rvt + Model Diff (y=126..534) ---
    s += [
        '<rect x="40" y="126" width="544" height="404" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
        txt(68, 168, "Проверка .rvt без запуска Revit", 20, "start", "#171717", 700),
        # 2 big real measured numbers from Snowdon Towers 93 MB test!
        '<rect x="68" y="192" width="234" height="118" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.3"/>',
        txt(185, 250, "1.2 сек", 38, "middle", "#171717", 700),
        txt(185, 286, "паспорт модели 93 МБ", 13, "middle", "#5b616a", 600),
        '<rect x="322" y="192" width="234" height="118" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.3"/>',
        txt(439, 250, "6 319 эл.", 36, "middle", "#171717", 700),
        txt(439, 286, "выгрузка в SQLite за 10 с", 13, "middle", "#5b616a", 600),
        # Linear Version Diff flow
        txt(68, 352, "Сравнение версий от подрядчика", 15, "start", "#171717", 700),
        '<rect x="68" y="374" width="132" height="68" rx="8" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
        txt(134, 404, "Модель v1", 13.5, "middle", "#5b616a", 700),
        txt(134, 424, "вчера", 11.8, "middle", "#737373", 400),
        txt(214, 414, "+", 20, "middle", "#171717", 700),
        '<rect x="228" y="374" width="132" height="68" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        txt(294, 404, "Модель v2", 13.5, "middle", "#171717", 700),
        txt(294, 424, "сегодня", 11.8, "middle", "#5b616a", 400),
        arrow_right(360, 408, 396, "#171717", 2.0),
        '<rect x="398" y="370" width="158" height="76" rx="8" fill="#171717"/>',
        txt(477, 400, "+12  /  -3  /  ~8", 15, "middle", "#ffffff", 700),
        txt(477, 426, "точный список правок", 11.5, "middle", "#d1d5db", 400),
        txt(68, 492, "Плюс экспорт в IFC4, glTF и CSV без открытого Revit.", 13.5, "start", "#5b616a", 400),
    ]

    # --- TOP RIGHT: Ready Excel QC Issue Register (y=126..534) ---
    s += [
        '<rect x="616" y="126" width="544" height="404" rx="14" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        txt(644, 168, "Готовый Excel-реестр замечаний", 20, "start", "#171717", 700),
        txt(644, 196, "Не простыня в чате, а нормальный .xlsx с фильтрами для ГИПа", 13.5, "start", "#5b616a", 400),
        # Realistic clean Excel sheet preview
        '<rect x="644" y="220" width="488" height="242" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        '<path d="M 644,230 Q 644,220 654,220 H 1122 Q 1132,220 1132,230 V 256 H 644 Z" fill="#171717"/>',
        txt(664, 243, "Реестр_замечаний_АР.xlsx", 13.5, "start", "#ffffff", 700),
        txt(1112, 243, "Автофильтр · Статусы", 11.5, "end", "#a1a1aa", 400),
        # Column headers row
        '<rect x="645" y="256" width="486" height="36" fill="#f4f4f5"/>',
        '<line x1="644" y1="292" x2="1132" y2="292" stroke="#d1d5db" stroke-width="1"/>',
        txt(664, 279, "ID", 12, "start", "#5b616a", 700),
        txt(726, 279, "Важность", 12, "start", "#5b616a", 700),
        txt(832, 279, "Этаж", 12, "start", "#5b616a", 700),
        txt(914, 279, "Проблема", 12, "start", "#5b616a", 700),
    ]
    rows_xl = [
        ("QC-1", "Критично", "Этаж 2", "Шахта не вырезана", True),
        ("QC-2", "Важно", "Этаж 3", "Нет марки у 14 дверей", False),
        ("QC-3", "Важно", "Этаж 1", "Комната 0 м² (разрыв)", False),
        ("QC-4", "Инфо", "Кровля", "Изменён тип после v1", False),
    ]
    for i, (rid, sev, flr, desc, crit) in enumerate(rows_xl):
        ry = 292 + i * 42
        if i > 0:
            s.append(f'<line x1="644" y1="{ry}" x2="1132" y2="{ry}" stroke="#e5e7eb" stroke-width="1"/>')
        s.append(txt(664, ry + 26, rid, 12.5, "start", "#171717", 700))
        badge_bg = "#171717" if crit else "#e5e7eb"
        badge_fg = "#ffffff" if crit else "#171717"
        s.append(f'<rect x="724" y="{ry + 10}" width="84" height="22" rx="11" fill="{badge_bg}"/>')
        s.append(txt(766, ry + 25, sev, 11, "middle", badge_fg, 700))
        s.append(txt(832, ry + 26, flr, 12.5, "start", "#5b616a", 400))
        s.append(txt(914, ry + 26, desc, 12.5, "start", "#171717", 500))

    s.append(txt(644, 496, "Генерируется нативно в Rust: установленный Excel не требуется.", 13.5, "start", "#5b616a", 400))

    # --- BOTTOM COMPACT SAFETY STRIP (Ctrl+Z neatly at the end! y=558..814) ---
    s.append('<rect x="40" y="558" width="1120" height="162" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(68, 594, "А модель не сломает? Встроенная страховка", 16.5, "start", "#171717", 700))

    safeties = [
        (68, "Черновик → 1 Ctrl+Z", "Сначала прогон «понарошку»,", "после «Ок» всё в одной отмене."),
        (434, "Запрет на диск и сеть", "ИИ не удалит файлы на ПК", "и не сохранит RVT без спроса."),
        (800, "Кнопка «Только чтение»", "Включается в 1 клик на ленте", "Revit + политика ИТ (GPO)."),
    ]
    for sx, stitle, sl1, sl2 in safeties:
        s += [
            f'<rect x="{sx}" y="612" width="332" height="88" rx="10" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
            check_badge(sx + 24, 639, ok=True),
            txt(sx + 44, 644, stitle, 14.5, "start", "#171717", 700),
            txt(sx + 20, 670, sl1, 12.5, "start", "#5b616a", 400),
            txt(sx + 20, 688, sl2, 12.5, "start", "#5b616a", 400),
        ]

    # Bottom install strip
    s += [
        '<rect x="40" y="742" width="1120" height="72" rx="12" fill="#171717"/>',
        txt(600, 784, "1 установщик Windows (MSI) под Revit 2021-2027 · подключение 11 ИИ-клиентов одной командой", 16, "middle", "#ffffff", 700),
    ]

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · исходники и релиз на GitHub", "4 / 4")
    s.append("</svg>")
    save_card("04-offline-excel-safety-tg", "Офлайн-проверка, Excel и защита модели", s)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    build_card_1()
    build_card_2()
    build_card_3()
    build_card_4()


if __name__ == "__main__":
    main()
