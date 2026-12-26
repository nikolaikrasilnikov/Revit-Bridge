"""Generate v4 Minimalist Visual Telegram Carousel (5 slides, 1200x900) for @bimdevopen.

Ruthless text subtraction:
- NO redundant subtitles under titles.
- NO filler explanatory captions under blocks.
- Dedicated Slide 3 on Smart Snapshots / 3D Vision for AI vs Humans (~40,000 vs ~500 vs 0 tokens).
- Larger real Autodesk Revit 2025 3D cutaway on Slide 2.
- Zero em/en dashes, zero exclamation marks.
"""
import base64
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "telegram" / "v4"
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


def header(W, title, badge, badge_w=260):
    bx = W - 40 - badge_w
    return [
        f'<rect width="{W}" height="900" fill="#ffffff"/>',
        txt(40, 68, title, 34, "start", "#171717", 700),
        f'<rect x="{bx}" y="38" width="{badge_w}" height="38" rx="19" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
        txt(bx + badge_w / 2, 62, badge, 13.5, "middle", "#171717", 600),
    ]


def footer(W, right_text):
    return [
        f'<line x1="40" y1="846" x2="{W - 40}" y2="846" stroke="#e5e7eb" stroke-width="1"/>',
        txt(40, 876, "@bimdevopen · Revit Bridge v1.1", 13, "start", "#737373", 400),
        txt(W - 40, 876, right_text, 13, "end", "#737373", 600),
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
    print(f"generated v4/{slug}.svg")


def build_card_1():
    """Slide 1/5: Big KPIs + 1-line flow + concise Yes/No."""
    W = 1200
    s = [f'<svg viewBox="0 0 {W} 900" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(W, "Revit Bridge v1.1", "Бесплатно · MIT · 0 телеметрии", badge_w=274)

    # 4 huge KPIs (y=112..312)
    kpis = [
        (40, "5.3 мс", "старт моста", "46× быстрее Node.js", True),
        (324, "-70%", "расход лимитов", "Code Mode (2 тула)", True),
        (608, "0", "лишних программ", "1 MSI · без Python/Node", False),
        (892, "2021-2027", "версии Revit", "+ .rvt через rvt-rs", False),
    ]
    for kx, big, l1, l2, focal in kpis:
        fill = "#f4f4f5" if focal else "#ffffff"
        stroke = "#171717" if focal else "#737373"
        sw = 2.0 if focal else 1.3
        bsz = 48 if len(big) <= 6 else 38
        s += [
            f'<rect x="{kx}" y="112" width="268" height="196" rx="14" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>',
            txt(kx + 134, 198, big, bsz, "middle", "#171717", 700),
            txt(kx + 134, 244, l1, 16.5, "middle", "#171717", 700),
            txt(kx + 134, 274, l2, 13, "middle", "#5b616a", 400),
        ]

    # Single clean flow (y=340..500)
    s += [
        '<rect x="40" y="340" width="1120" height="156" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>',
        '<rect x="68" y="368" width="256" height="100" rx="10" fill="#ffffff" stroke="#737373" stroke-width="1.3"/>',
        txt(196, 412, "ИИ-агент", 18, "middle", "#171717", 700),
        txt(196, 440, "Claude · Cursor · Codex", 13, "middle", "#5b616a", 400),
        arrow_right(324, 418, 366, "#171717", 2.2),

        '<rect x="366" y="362" width="440" height="112" rx="10" fill="#171717"/>',
        txt(586, 396, "Revit Bridge (Rust + QuickJS)", 18, "middle", "#ffffff", 700),
        '<rect x="386" y="414" width="192" height="44" rx="7" fill="#27272a" stroke="#52525b" stroke-width="1"/>',
        txt(482, 441, "Живой Revit 2021-2027", 13.2, "middle", "#ffffff", 600),
        '<rect x="594" y="414" width="192" height="44" rx="7" fill="#27272a" stroke="#52525b" stroke-width="1"/>',
        txt(690, 441, "Офлайн .rvt (rvt-rs)", 13.2, "middle", "#ffffff", 600),
        arrow_right(806, 418, 848, "#171717", 2.2),

        '<rect x="848" y="368" width="284" height="100" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.6"/>',
        txt(990, 412, "Результат", 18, "middle", "#171717", 700),
        txt(990, 440, "Правки · 3D PNG · Excel", 13.5, "middle", "#5b616a", 600),
    ]

    # Ultra-short Yes / No (y=532..816)
    s.append('<rect x="40" y="532" width="544" height="284" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>')
    s.append(txt(70, 578, "Кому нужно", 20, "start", "#171717", 700))
    for i, label in enumerate([
        "BIM-координатор, ГАП, архитектор",
        "Много проверок, параметров и таблиц",
        "Приёмка и сверка моделей подрядчиков",
    ]):
        ry = 638 + i * 58
        s.append(check_badge(82, ry - 5, ok=True))
        s.append(txt(108, ry, label, 16, "start", "#171717", 500))

    s.append('<rect x="616" y="532" width="544" height="284" rx="14" fill="#fafafa" stroke="#9ca3af" stroke-width="1.4" stroke-dasharray="6 5"/>')
    s.append(txt(646, 578, "Кому мимо", 20, "start", "#5b616a", 700))
    for i, label in enumerate([
        "Revit открываете раз в месяц",
        "Не пользуетесь ИИ-ассистентами",
        "Хватает 2-3 готовых кнопок",
    ]):
        ry = 638 + i * 58
        s.append(check_badge(658, ry - 5, ok=False))
        s.append(txt(684, ry, label, 16, "start", "#5b616a", 400))

    s += footer(W, "1 / 5")
    s.append("</svg>")
    save_card("01-value-tg", "Revit Bridge v1.1", s)


def build_card_2():
    """Slide 2/5: Larger real Revit 2025 3D close-up hero, zero clutter."""
    W = 1200
    b64 = base64.b64encode(VIEW_3D_PNG.read_bytes()).decode("ascii")
    s = [
        f'<svg viewBox="0 0 {W} 900" xmlns="http://www.w3.org/2000/svg" role="img">',
        "<defs>",
        '  <clipPath id="view3d-crop"><rect x="42" y="108" width="1116" height="546" rx="10"/></clipPath>',
        '  <filter id="pill-shadow" x="-20%" y="-20%" width="140%" height="140%">'
        '    <feDropShadow dx="0" dy="3" stdDeviation="3" flood-color="#000000" flood-opacity="0.28"/>'
        '  </filter>',
        "</defs>",
    ]
    s += header(W, "Умные 3D-скрины из Revit", "Живой кадр · Revit 2025", badge_w=236)

    # Big clean viewport (y=106..704)
    s.append('<rect x="40" y="106" width="1120" height="600" rx="14" fill="#ffffff" stroke="#171717" stroke-width="2"/>')
    s.append(
        f'<image href="data:image/png;base64,{b64}" x="-180" y="-120" width="1440" height="2519" '
        f'clip-path="url(#view3d-crop)"/>'
    )

    # Subtle top-left badge
    s += [
        '<rect x="62" y="126" width="212" height="32" rx="16" fill="#ffffff" fill-opacity="0.92" stroke="#d1d5db" stroke-width="1"/>',
        txt(168, 147, "3D-разрез · Авто-зум", 12.5, "middle", "#171717", 600),
    ]

    # Sniper-aligned callout pins (#1 wall, #2 window, #3 stairwell)
    pins = [
        (774, 242, 340, "#171717", "#1"),
        (896, 404, 498, "#e53935", "#2"),
        (408, 406, 496, "#5b616a", "#3"),
    ]
    for px, py, ty, col, lbl in pins:
        s += [
            f'<line x1="{px}" y1="{py+32}" x2="{px}" y2="{ty-2}" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>',
            f'<line x1="{px}" y1="{py+32}" x2="{px}" y2="{ty-2}" stroke="{col}" stroke-width="2.2" stroke-linecap="round"/>',
            f'<circle cx="{px}" cy="{ty}" r="5" fill="{col}" stroke="#ffffff" stroke-width="2"/>',
            '<g filter="url(#pill-shadow)">',
            f'  <rect x="{px-30}" y="{py}" width="60" height="36" rx="18" fill="{col}" stroke="#ffffff" stroke-width="2.5"/>',
            txt(px, py + 24, lbl, 16, "middle", "#ffffff", 700),
            "</g>",
        ]

    # Studio Dark Legend Footer
    s += [
        '<path d="M 41,654 H 1159 V 694 Q 1159,705 1148,705 H 52 Q 41,705 41,694 Z" fill="#171717"/>',
        '<circle cx="68" cy="680" r="6" fill="#171717" stroke="#ffffff" stroke-width="1.8"/>',
        txt(84, 685, "#1  Фасадная стена", 14, "start", "#ffffff", 600),
        '<circle cx="274" cy="680" r="6" fill="#e53935"/>',
        txt(290, 685, "#2  Оконный проём", 14, "start", "#ffffff", 600),
        '<circle cx="484" cy="680" r="6" fill="#9ca3af"/>',
        txt(500, 685, "#3  Лестница (фон приглушён)", 14, "start", "#ffffff", 600),
        txt(1136, 685, "Annotated Capture v2", 13, "end", "#a1a1aa", 400),
    ]

    # 3 crisp single-fact pills below (y=728..818)
    pills = [
        (40, "Авто-зум", "сам наезжает на участок"),
        (424, "Приглушённый фон", "выделены только цели"),
        (808, "Номера + легенда", "готовый кадр без ручной возни"),
    ]
    for x0, big, sub in pills:
        s += [
            f'<rect x="{x0}" y="728" width="352" height="90" rx="12" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
            txt(x0 + 24, 767, big, 20, "start", "#171717", 700),
            txt(x0 + 24, 796, sub, 14, "start", "#5b616a", 400),
        ]

    s += footer(W, "2 / 5")
    s.append("</svg>")
    save_card("02-smart-3d-capture-tg", "Умные 3D-скрины из Revit", s)


def build_card_3():
    """Slide 3/5 (NEW dedicated card): Why snapshots & 3D captures work for BOTH AI and Humans."""
    W = 1200
    s = [f'<svg viewBox="0 0 {W} 900" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(W, "Снимки модели: для ИИ и для людей", "1 инструмент · 2 режима", badge_w=236)

    # --- TOP VISUAL CONTRAST: Raw 3D data vs 1 Smart Capture (y=112..354) ---
    s.append('<rect x="40" y="112" width="1120" height="236" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(70, 152, "Сколько контекста ИИ тратит на понимание сложного 3D-узла", 17.5, "start", "#171717", 700))

    # Row 1: Raw text/mesh dump -> 40 000 tokens
    s += [
        txt(70, 198, "Выгрузить 3D-геометрию и координаты текстом", 15, "start", "#5b616a", 600),
        txt(1130, 198, "~40 000 токенов", 18, "end", "#5b616a", 700),
        '<rect x="70" y="212" width="1060" height="26" rx="13" fill="#e5e7eb"/>',
        '<rect x="70" y="212" width="1060" height="26" rx="13" fill="#9ca3af"/>',
    ]

    # Row 2: 1 Smart 3D Snapshot -> ~500 tokens (80x smaller!)
    s += [
        txt(70, 282, "Показать ИИ 1 размеченный 3D-снимок", 16, "start", "#171717", 700),
        txt(1130, 282, "~500 токенов  (в 80× меньше)", 19, "end", "#171717", 700),
        '<rect x="70" y="296" width="1060" height="26" rx="13" fill="#e5e7eb"/>',
        '<rect x="70" y="296" width="32" height="26" rx="13" fill="#171717"/>',
    ]

    # --- BOTTOM 2 MODES: FOR AI vs FOR HUMANS (y=380..816) ---
    # LEFT: For AI (3-level 3D understanding)
    s += [
        '<rect x="40" y="380" width="544" height="436" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>',
        '<rect x="68" y="408" width="132" height="32" rx="16" fill="#171717"/>',
        txt(134, 429, "Для ИИ", 14, "middle", "#ffffff", 700),
        txt(216, 430, "Понять 3D без перегруза", 19, "start", "#171717", 700),
    ]
    # 3 clean stacked visual steps inside AI mode
    steps_ai = [
        (466, "1", "Скелет в мм", "уровни · оси · комнаты", "~800 токенов", False),
        (566, "2", "Локальный срез", "1 комната или радиус", "25 ток / эл.", False),
        (666, "3", "1 кадр при сложном 3D", "лестницы · фасады · узлы", "~500 токенов", True),
    ]
    for sy, num, stitle, ssub, stok, dark in steps_ai:
        bg = "#171717" if dark else "#ffffff"
        fg1 = "#ffffff" if dark else "#171717"
        fg2 = "#d1d5db" if dark else "#5b616a"
        bc = "#ffffff" if dark else "#171717"
        bfg = "#171717" if dark else "#ffffff"
        s += [
            f'<rect x="68" y="{sy}" width="488" height="80" rx="10" fill="{bg}" stroke="#171717" stroke-width="1.3"/>',
            f'<circle cx="102" cy="{sy+40}" r="16" fill="{bc}"/>',
            txt(102, sy + 46, num, 15, "middle", bfg, 700),
            txt(134, sy + 36, stitle, 16, "start", fg1, 700),
            txt(134, sy + 60, ssub, 13, "start", fg2, 400),
            txt(536, sy + 46, stok, 14, "end", fg1, 700),
        ]
    s.append(txt(68, 786, "ИИ сначала читает цифры, а смотрит глазами только туда, где нужно.", 13.5, "start", "#171717", 600))

    # RIGHT: For Humans (0 LLM tokens!)
    s += [
        '<rect x="616" y="380" width="544" height="436" rx="14" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        '<rect x="644" y="408" width="166" height="32" rx="16" fill="#f4f4f5" stroke="#171717" stroke-width="1.4"/>',
        txt(727, 429, "Для человека", 14, "middle", "#171717", 700),
        txt(826, 430, "Отчёты и вопросы", 19, "start", "#171717", 700),
        # Big hero stat: 0 tokens!
        '<rect x="644" y="466" width="488" height="156" rx="12" fill="#171717"/>',
        txt(888, 544, "0 токенов ИИ", 46, "middle", "#ffffff", 700),
        txt(888, 592, "картинка сохраняется сразу на диск, не уходит в чат", 14.5, "middle", "#d4d4d8", 400),
    ]
    # 3 short bullet uses
    for i, item in enumerate([
        "Скрин в чат ГИПу или архитектору с номерами #1..#N",
        "Карточка вопроса на доске задач вместо текста",
        "Фиксация «до / после» правки в одном масштабе",
    ]):
        ry = 666 + i * 50
        s.append(check_badge(660, ry - 5, ok=True))
        s.append(txt(686, ry, item, 14.8, "start", "#171717", 500))

    s += footer(W, "3 / 5")
    s.append("</svg>")
    save_card("03-vision-vs-data-tg", "Снимки модели: для ИИ и для людей", s)


def build_card_4():
    """Slide 4/5: Stack Benchmark + WHY QuickJS (no filler text)."""
    W = 1200
    s = [f'<svg viewBox="0 0 {W} 900" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(W, "Почему Rust + QuickJS", "Реальные замеры · Windows x64", badge_w=274)

    # LEFT: 3 clean bar charts (y=112..816)
    s.append('<rect x="40" y="112" width="584" height="704" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    charts = [
        (158, "Холодный старт (меньше = лучше)", [
            ("Node.js 24", 244.9, 244.9, "245 мс", False),
            ("C# .NET 8", 102.2, 244.9, "102 мс", False),
            ("Rust + QuickJS", 5.3, 244.9, "5.3 мс  (46×)", True),
        ]),
        (378, "Память RAM (пик)", [
            ("Node.js 24", 73.9, 94.5, "74 МБ", False),
            ("C# .NET 8", 94.5, 94.5, "59-95 МБ", False),
            ("Rust + QuickJS", 5.8, 94.5, "5.8 МБ  (13×)", True),
        ]),
        (598, "Вес ядра на диске", [
            ("Node.js 24", 105.1, 105.1, "105 МБ", False),
            ("C# .NET 8", 33.9, 105.1, "11-34 МБ", False),
            ("Rust + QuickJS", 1.48, 105.1, "1.48 МБ*", True),
        ]),
    ]
    bar_x, bar_max_w = 68, 370
    for cy, ctitle, rows in charts:
        s.append(txt(68, cy, ctitle, 16, "start", "#171717", 700))
        for idx, (lbl, val, vmax, vtext, hi) in enumerate(rows):
            ry = cy + 22 + idx * 54
            bw = max(14, int((val / vmax) * bar_max_w))
            s.append(txt(68, ry + 13, lbl, 13.5, "start", "#171717" if hi else "#5b616a", 700 if hi else 400))
            s.append(f'<rect x="{bar_x}" y="{ry + 22}" width="{bar_max_w}" height="16" rx="8" fill="#e5e7eb"/>')
            s.append(f'<rect x="{bar_x}" y="{ry + 22}" width="{bw}" height="16" rx="8" fill="{"#171717" if hi else "#9ca3af"}"/>')
            s.append(txt(bar_x + bar_max_w + 16, ry + 35, vtext, 14, "start", "#171717" if hi else "#5b616a", 700 if hi else 600))

    s.append(txt(68, 796, "*Полный v1.1 со встроенным open-source rvt-rs + SQLite + Excel = 14.1 МБ", 12, "start", "#737373", 400))

    # RIGHT TOP: Why QuickJS (Memory Bomb visual)
    s += [
        '<rect x="648" y="112" width="512" height="416" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>',
        txt(676, 158, "Почему именно QuickJS", 21, "start", "#171717", 700),
        txt(676, 186, "Тест «Бомба памяти» (бесконечный массив)", 13.5, "start", "#5b616a", 600),
        '<rect x="676" y="208" width="456" height="156" rx="10" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
        txt(696, 240, "Rust + Boa JS", 14, "start", "#5b616a", 600),
        txt(1112, 240, "1 506 мс (нет лимита)", 13.5, "end", "#5b616a", 600),
        '<rect x="696" y="254" width="416" height="18" rx="9" fill="#e5e7eb"/>',
        '<rect x="696" y="254" width="416" height="18" rx="9" fill="#9ca3af"/>',
        txt(696, 310, "Rust + QuickJS", 14.5, "start", "#171717", 700),
        txt(1112, 310, "35 мс (потолок 32 МБ)", 14, "end", "#171717", 700),
        '<rect x="696" y="324" width="416" height="18" rx="9" fill="#e5e7eb"/>',
        '<rect x="696" y="324" width="20" height="18" rx="9" fill="#171717"/>',
        check_badge(688, 404, ok=True),
        txt(710, 409, "Сервер выживает при любом сбое скрипта", 14.5, "start", "#171717", 600),
        check_badge(688, 450, ok=True),
        txt(710, 455, "0.77 мс на 2 000 эл. · ИИ пишет JS чище всего", 14.5, "start", "#171717", 600),
        check_badge(688, 496, ok=True),
        txt(710, 501, "0 доступа к диску и сети внутри JS", 14.5, "start", "#171717", 600),
    ]

    # RIGHT BOTTOM: Rust + C# Split
    s += [
        '<rect x="648" y="552" width="512" height="264" rx="14" fill="#171717"/>',
        txt(676, 598, "Связка Rust + C#", 20, "start", "#ffffff", 700),
        '<rect x="676" y="620" width="456" height="76" rx="9" fill="#27272a" stroke="#3f3f46" stroke-width="1"/>',
        txt(696, 652, "Rust снаружи", 15.5, "start", "#ffffff", 700),
        txt(696, 678, "Старт 5 мс + подключил open-source rvt-rs (без Revit)", 13, "start", "#d4d4d8", 400),
        '<rect x="676" y="712" width="456" height="76" rx="9" fill="#27272a" stroke="#3f3f46" stroke-width="1"/>',
        txt(696, 744, "C# внутри Revit 2021-2027", 15.5, "start", "#ffffff", 700),
        txt(696, 770, "Родной API + статическая песочница", 13, "start", "#d4d4d8", 400),
    ]

    s += footer(W, "4 / 5")
    s.append("</svg>")
    save_card("04-rust-quickjs-bench-tg", "Почему Rust + QuickJS", s)


def build_card_5():
    """Slide 5/5: Offline .rvt + Excel Register on top; compact Ctrl+Z safety at bottom."""
    W = 1200
    s = [f'<svg viewBox="0 0 {W} 900" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(W, "Офлайн .rvt, Excel и защита", "Всё в 1 установщике MSI", badge_w=246)

    # TOP LEFT: Offline .rvt + Diff (y=112..524)
    s += [
        '<rect x="40" y="112" width="544" height="412" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
        txt(68, 158, "Офлайн .rvt (open-source rvt-rs)", 20, "start", "#171717", 700),
        '<rect x="68" y="184" width="234" height="128" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(185, 246, "1.2 сек", 40, "middle", "#171717", 700),
        txt(185, 286, "паспорт модели 93 МБ", 13.5, "middle", "#5b616a", 600),
        '<rect x="322" y="184" width="234" height="128" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(439, 246, "6 319 эл.", 38, "middle", "#171717", 700),
        txt(439, 286, "в SQLite за 10 сек", 13.5, "middle", "#5b616a", 600),
        # Version Diff
        txt(68, 356, "Сравнение версий", 16, "start", "#171717", 700),
        '<rect x="68" y="378" width="132" height="72" rx="8" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
        txt(134, 410, "Модель v1", 14, "middle", "#5b616a", 700),
        txt(134, 432, "вчера", 12, "middle", "#737373", 400),
        txt(214, 420, "+", 20, "middle", "#171717", 700),
        '<rect x="228" y="378" width="132" height="72" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        txt(294, 410, "Модель v2", 14, "middle", "#171717", 700),
        txt(294, 432, "сегодня", 12, "middle", "#5b616a", 400),
        arrow_right(360, 414, 396, "#171717", 2.0),
        '<rect x="398" y="374" width="158" height="80" rx="8" fill="#171717"/>',
        txt(477, 408, "+12 / -3 / ~8", 16, "middle", "#ffffff", 700),
        txt(477, 434, "точный diff", 12, "middle", "#d1d5db", 400),
        txt(68, 494, "Движок rvt-rs (Apache-2.0) · + экспорт IFC4 / glTF / CSV", 13.5, "start", "#5b616a", 600),
    ]

    # TOP RIGHT: Clean Excel Table (y=112..524)
    s += [
        '<rect x="616" y="112" width="544" height="412" rx="14" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        txt(644, 158, "Готовый Excel-реестр (.xlsx)", 20, "start", "#171717", 700),
        '<rect x="644" y="186" width="488" height="278" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.5"/>',
        '<path d="M 644,196 Q 644,186 654,186 H 1122 Q 1132,186 1132,196 V 224 H 644 Z" fill="#171717"/>',
        txt(664, 210, "Реестр_замечаний_АР.xlsx", 14, "start", "#ffffff", 700),
        txt(1112, 210, "Фильтры · Статусы", 12, "end", "#a1a1aa", 400),
        '<rect x="645" y="224" width="486" height="38" fill="#f4f4f5"/>',
        '<line x1="644" y1="262" x2="1132" y2="262" stroke="#d1d5db" stroke-width="1"/>',
        txt(664, 248, "ID", 12.5, "start", "#5b616a", 700),
        txt(726, 248, "Важность", 12.5, "start", "#5b616a", 700),
        txt(832, 248, "Этаж", 12.5, "start", "#5b616a", 700),
        txt(914, 248, "Проблема", 12.5, "start", "#5b616a", 700),
    ]
    for i, (rid, sev, flr, desc, crit) in enumerate([
        ("QC-1", "Критично", "Этаж 2", "Шахта не вырезана", True),
        ("QC-2", "Важно", "Этаж 3", "Нет марки у 14 дверей", False),
        ("QC-3", "Важно", "Этаж 1", "Комната 0 м² (разрыв)", False),
        ("QC-4", "Инфо", "Кровля", "Изменён тип после v1", False),
    ]):
        ry = 262 + i * 50
        if i > 0:
            s.append(f'<line x1="644" y1="{ry}" x2="1132" y2="{ry}" stroke="#e5e7eb" stroke-width="1"/>')
        s.append(txt(664, ry + 31, rid, 13, "start", "#171717", 700))
        s.append(f'<rect x="724" y="{ry + 14}" width="84" height="24" rx="12" fill="{"#171717" if crit else "#e5e7eb"}"/>')
        s.append(txt(766, ry + 30, sev, 11.5, "middle", "#ffffff" if crit else "#171717", 700))
        s.append(txt(832, ry + 31, flr, 13, "start", "#5b616a", 400))
        s.append(txt(914, ry + 31, desc, 13, "start", "#171717", 500))

    s.append(txt(644, 496, "Без Excel и Python на компьютере", 14, "start", "#5b616a", 600))

    # BOTTOM COMPACT SAFETY STRIP (Ctrl+Z neatly tucked at the end! y=552..714)
    s.append('<rect x="40" y="552" width="1120" height="160" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(68, 590, "Защита модели", 17, "start", "#171717", 700))
    for sx, stitle, ssub in [
        (68, "Черновик → 1 Ctrl+Z", "сначала прогон, потом «Ок»"),
        (434, "Запрет на диск и сеть", "без случайного Save / Close"),
        (800, "Кнопка «Только чтение»", "в 1 клик на ленте Revit"),
    ]:
        s += [
            f'<rect x="{sx}" y="610" width="332" height="82" rx="10" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
            check_badge(sx + 26, 640, ok=True),
            txt(sx + 48, 645, stitle, 15.5, "start", "#171717", 700),
            txt(sx + 48, 672, ssub, 13, "start", "#5b616a", 400),
        ]

    # Bottom install CTA bar
    s += [
        '<rect x="40" y="740" width="1120" height="74" rx="12" fill="#171717"/>',
        txt(600, 783, "1 установщик MSI · Revit 2021-2027 · 11 ИИ-клиентов · GitHub (MIT)", 17, "middle", "#ffffff", 700),
    ]

    s += footer(W, "5 / 5")
    s.append("</svg>")
    save_card("05-offline-excel-safety-tg", "Офлайн .rvt, Excel и защита", s)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    build_card_1()
    build_card_2()
    build_card_3()
    build_card_4()
    build_card_5()


if __name__ == "__main__":
    main()
