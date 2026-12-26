"""Generate Visual-First Telegram cards v2 (RU) for non-programmers (@bimdevopen).

Minimal text, maximum visual clarity: Swiss monochrome mini-diagrams, progress bars,
wireframe floor plan with #1..#3 markers, diff-to-Excel sketch, toggle switches.
Zero programmer jargon, zero em/en dashes, zero exclamation marks.
"""
from html import escape
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "docs" / "telegram" / "v2"


def txt(x, y, value, size=16, anchor="start", fill="#171717", weight=600):
    return (
        f'<text x="{x:g}" y="{y:g}" text-anchor="{anchor}" '
        f'font-family="Arial, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif" '
        f'font-size="{size}" font-weight="{weight}" fill="{fill}">{escape(value)}</text>'
    )


def arrow_right(x1, y, x2, fill="#171717", sw=1.8):
    return (
        f'<path d="M {x1:g},{y:g} H {x2 - 3:g}" stroke="{fill}" stroke-width="{sw}"/>'
        f'<polygon points="{x2 - 9:g},{y - 5:g} {x2:g},{y:g} {x2 - 9:g},{y + 5:g}" fill="{fill}"/>'
    )


def arrow_left(x1, y, x2, fill="#9ca3af", sw=1.5):
    return (
        f'<path d="M {x1:g},{y:g} H {x2 + 3:g}" stroke="{fill}" stroke-width="{sw}"/>'
        f'<polygon points="{x2 + 9:g},{y - 4.5:g} {x2:g},{y:g} {x2 + 9:g},{y + 4.5:g}" fill="{fill}"/>'
    )


def header(W, title, sub, badge, badge_w=310):
    bx = W - 40 - badge_w
    return [
        f'<rect width="{W}" height="900" fill="#ffffff"/>',
        txt(40, 62, title, 31, "start", "#171717", 700),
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


def check_badge(cx, cy, ok=True):
    if ok:
        return (
            f'<circle cx="{cx}" cy="{cy}" r="11" fill="#171717"/>'
            f'<path d="M {cx-4.5},{cy+0.5} L {cx-1.2},{cy+3.8} L {cx+5},{cy-3.5}" '
            f'fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>'
        )
    return (
        f'<circle cx="{cx}" cy="{cy}" r="11" fill="#e5e7eb"/>'
        f'<path d="M {cx-3.8},{cy-3.8} L {cx+3.8},{cy+3.8} M {cx+3.8},{cy-3.8} L {cx-3.8},{cy+3.8}" '
        f'fill="none" stroke="#5b616a" stroke-width="2" stroke-linecap="round"/>'
    )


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
    print(f"generated v2/{slug}.svg")


def build_card_1():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Revit Bridge за 5 секунд",
        "Что это за программа и нужно ли тратить на неё время",
        "Revit 2021-2027 · 1 установщик · MIT",
        badge_w=310,
    )

    # --- Visual 3-station pipeline (y=124..468) ---
    s.append('<rect x="40" y="124" width="1120" height="340" rx="14" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')

    # Station 1: Mini Chat UI
    s += [
        '<rect x="68" y="154" width="318" height="280" rx="12" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
        # Window dots
        '<circle cx="92" cy="176" r="4" fill="#d1d5db"/><circle cx="106" cy="176" r="4" fill="#d1d5db"/><circle cx="120" cy="176" r="4" fill="#d1d5db"/>',
        txt(362, 180, "1. Твой чат с ИИ", 12, "end", "#737373", 600),
        '<line x1="68" y1="194" x2="386" y2="194" stroke="#f3f4f6" stroke-width="1"/>',
        # User chat bubble
        '<rect x="90" y="216" width="274" height="72" rx="10" fill="#171717"/>',
        txt(108, 246, "«Найди двери без марки", 14.5, "start", "#ffffff", 600),
        txt(108, 268, "и собери отчёт в Excel»", 14.5, "start", "#ffffff", 600),
        # AI reply bubble
        '<rect x="90" y="306" width="212" height="44" rx="10" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
        txt(108, 333, "Нашёл 14 шт. Вот PNG и .xlsx", 13, "start", "#171717", 600),
        # Clients row
        txt(227, 404, "Claude · Cursor · Codex · VS Code", 12.5, "middle", "#5b616a", 400),
    ]

    # Station 2: Local Bridge Hub (focal)
    s += [
        '<rect x="441" y="154" width="318" height="280" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>',
        txt(600, 186, "2. Мост на твоём ПК", 16, "middle", "#171717", 700),
        # Shield icon centered
        '<path d="M 600,206 L 632,218 V 246 C 632,268 618,284 600,292 C 582,284 568,268 568,246 V 218 Z" fill="#171717"/>',
        '<path d="M 588,248 L 597,257 L 614,238" fill="none" stroke="#ffffff" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>',
        # 3 clean pills
        '<rect x="466" y="314" width="128" height="32" rx="16" fill="#ffffff" stroke="#171717" stroke-width="1.2"/>',
        txt(530, 335, "1 установщик", 12.5, "middle", "#171717", 600),
        '<rect x="606" y="314" width="128" height="32" rx="16" fill="#ffffff" stroke="#171717" stroke-width="1.2"/>',
        txt(670, 335, "0 телеметрии", 12.5, "middle", "#171717", 600),
        '<rect x="466" y="356" width="268" height="34" rx="17" fill="#ffffff" stroke="#737373" stroke-width="1" stroke-dasharray="4 3"/>',
        txt(600, 378, "Читает .rvt даже без Revit", 12.8, "middle", "#171717", 600),
        txt(600, 416, "Без Python и Node.js", 12.5, "middle", "#5b616a", 400),
    ]

    # Station 3: Mini Revit 3D Building + Output chips
    s += [
        '<rect x="814" y="154" width="318" height="280" rx="12" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>',
        txt(973, 186, "3. Модель в Revit", 16, "middle", "#171717", 700),
        # Isometric minimal BIM building wireframe
        '<polygon points="973,208 1038,238 973,268 908,238" fill="#f4f4f5" stroke="#171717" stroke-width="1.6"/>',
        '<polygon points="908,238 973,268 973,328 908,298" fill="#ffffff" stroke="#171717" stroke-width="1.6"/>',
        '<polygon points="1038,238 973,268 973,328 1038,298" fill="#e5e7eb" stroke="#171717" stroke-width="1.6"/>',
        # Floor slabs lines
        '<path d="M 908,268 L 973,298 L 1038,268" fill="none" stroke="#737373" stroke-width="1.1"/>',
        # Highlighted door marker cleanly aligned on front-left isometric wall
        '<polygon points="926,282 946,291 946,315 926,306" fill="#171717"/>',
        # 3 crisp output badges
        '<rect x="836" y="354" width="84" height="34" rx="6" fill="#171717"/>',
        txt(878, 376, "1 Ctrl+Z", 12.5, "middle", "#ffffff", 700),
        '<rect x="931" y="354" width="84" height="34" rx="6" fill="#f4f4f5" stroke="#171717" stroke-width="1.2"/>',
        txt(973, 376, "PNG #1..3", 12.5, "middle", "#171717", 600),
        '<rect x="1026" y="354" width="84" height="34" rx="6" fill="#f4f4f5" stroke="#171717" stroke-width="1.2"/>',
        txt(1068, 376, "Excel", 12.5, "middle", "#171717", 600),
        txt(973, 416, "Сначала черновик, потом «Ок»", 12.5, "middle", "#5b616a", 400),
    ]

    # Arrows between stations
    s.append(arrow_right(386, 294, 441, "#171717", 2.2))
    s.append(arrow_right(759, 294, 814, "#171717", 2.2))

    # --- Bottom Decision Matrix (super short bullets + check/cross icons) ---
    s.append(txt(40, 514, "Нужно ли это именно вам", 20, "start", "#171717", 700))

    # YES column
    s.append('<rect x="40" y="534" width="544" height="280" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>')
    s.append(txt(68, 574, "Да, пригодится", 18, "start", "#171717", 700))
    yes_rows = [
        "BIM-координатор, ГАП или архитектор в Revit",
        "Много ручных проверок, параметров и таблиц",
        "Принимаете и сравниваете модели подрядчиков",
        "Уже работаете с ИИ или хотите начать",
    ]
    for i, label in enumerate(yes_rows):
        ry = 622 + i * 48
        s.append(check_badge(80, ry - 5, ok=True))
        s.append(txt(104, ry, label, 15.5, "start", "#171717", 500))

    # NO column
    s.append('<rect x="616" y="534" width="544" height="280" rx="12" fill="#fafafa" stroke="#9ca3af" stroke-width="1.4" stroke-dasharray="6 5"/>')
    s.append(txt(644, 574, "Можно пройти мимо", 18, "start", "#5b616a", 700))
    no_rows = [
        "Открываете Revit раз в месяц посмотреть 3D",
        "Не пользуетесь ИИ-ассистентами вообще",
        "Хватает 2-3 привычных кнопок на ленте",
        "Нужна кнопка «Сделай весь проект сам»",
    ]
    for i, label in enumerate(no_rows):
        ry = 622 + i * 48
        s.append(check_badge(656, ry - 5, ok=False))
        s.append(txt(680, ry, label, 15.5, "start", "#5b616a", 400))

    s += footer(W, "@bimdevopen · Revit Bridge v1.1", "1 / 3")
    s.append("</svg>")
    save_card("01-overview-visual-tg", "Revit Bridge за 5 секунд", s)


def build_card_2():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Code Mode: пинг-понг против 1 хода",
        "Почему обычный ИИ-плагин сжигает лимиты, а Revit Bridge нет",
        "Главная фишка моста",
        badge_w=210,
    )

    # --- LEFT VISUAL: Traditional MCP Ping-Pong ---
    s.append('<rect x="40" y="128" width="544" height="474" rx="14" fill="#fafafa" stroke="#9ca3af" stroke-width="1.4" stroke-dasharray="6 5"/>')
    s.append(txt(68, 168, "Обычный ИИ-плагин", 20, "start", "#5b616a", 700))
    s.append(txt(556, 168, "15 кругов", 14, "end", "#737373", 600))

    # Two vertical poles: AI and Revit
    s += [
        '<rect x="74" y="196" width="108" height="44" rx="8" fill="#ffffff" stroke="#9ca3af" stroke-width="1.2"/>',
        txt(128, 223, "ИИ-чат", 14, "middle", "#5b616a", 700),
        '<rect x="442" y="196" width="108" height="44" rx="8" fill="#ffffff" stroke="#9ca3af" stroke-width="1.2"/>',
        txt(496, 223, "Revit", 14, "middle", "#5b616a", 700),
        '<line x1="128" y1="240" x2="128" y2="466" stroke="#d1d5db" stroke-width="2"/>',
        '<line x1="496" y1="240" x2="496" y2="466" stroke="#d1d5db" stroke-width="2"/>',
    ]
    # 6 ping-pong arrows back and forth
    pings = [
        (264, True, "1. Дай список стен"),
        (296, False, "2 000 стен сырьём → в чат"),
        (328, True, "2. Дай двери по этажам"),
        (360, False, "800 дверей сырьём → в чат"),
        (392, True, "3. ... 15. Проверь параметры"),
        (424, False, "Чат переполнен, ИИ путается"),
    ]
    for py, to_right, plabel in pings:
        if to_right:
            s.append(arrow_right(132, py, 492, "#9ca3af", 1.5))
        else:
            s.append(arrow_left(492, py, 132, "#737373", 1.5))
        s.append(f'<rect x="206" y="{py - 12}" width="212" height="22" rx="4" fill="#fafafa"/>')
        s.append(txt(312, py + 3, plabel, 11.5, "middle", "#5b616a", 600 if not to_right else 400))

    # Chat memory gauge: 95% FULL
    s += [
        '<rect x="74" y="490" width="476" height="84" rx="10" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>',
        txt(96, 518, "Память чата ИИ", 13.5, "start", "#5b616a", 600),
        txt(528, 518, "95% забито мусором", 13.5, "end", "#5b616a", 700),
        '<rect x="96" y="534" width="432" height="20" rx="10" fill="#e5e7eb"/>',
        '<rect x="96" y="534" width="408" height="20" rx="10" fill="#737373"/>',
    ]

    # --- RIGHT VISUAL: Code Mode 1-Shot ---
    s.append('<rect x="616" y="128" width="544" height="474" rx="14" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>')
    s.append(txt(644, 168, "Revit Bridge (Code Mode)", 20, "start", "#171717", 700))
    s.append('<rect x="1044" y="148" width="90" height="28" rx="14" fill="#171717"/>')
    s.append(txt(1089, 167, "1 ход", 13, "middle", "#ffffff", 700))

    # 3 vertical actors: AI -> Local PC Filter -> Revit
    s += [
        '<rect x="644" y="196" width="112" height="44" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(700, 223, "ИИ-чат", 14, "middle", "#171717", 700),
        '<rect x="814" y="196" width="156" height="44" rx="8" fill="#171717"/>',
        txt(892, 223, "Фильтр на ПК", 14, "middle", "#ffffff", 700),
        '<rect x="1024" y="196" width="108" height="44" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(1078, 223, "Revit", 14, "middle", "#171717", 700),
        '<line x1="700" y1="240" x2="700" y2="466" stroke="#d1d5db" stroke-width="2"/>',
        '<line x1="892" y1="240" x2="892" y2="466" stroke="#171717" stroke-width="2.2"/>',
        '<line x1="1078" y1="240" x2="1078" y2="466" stroke="#d1d5db" stroke-width="2"/>',
    ]

    # Step 1: AI -> PC (1 mini-script)
    s.append(arrow_right(704, 286, 888, "#171717", 2.2))
    s.append('<rect x="734" y="260" width="124" height="22" rx="4" fill="#f4f4f5"/>')
    s.append(txt(796, 275, "1 мини-скрипт", 12, "middle", "#171717", 700))

    # Step 2: PC <-> Revit local fast loop (box on PC line)
    s.append(arrow_right(896, 330, 1074, "#171717", 1.8))
    s.append(arrow_left(1074, 366, 896, "#171717", 1.8))
    s.append('<rect x="928" y="336" width="114" height="22" rx="4" fill="#ffffff" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(985, 351, "2 000 элементов", 11, "middle", "#171717", 600))

    # Black local filter badge on PC lifeline
    s.append('<rect x="814" y="376" width="156" height="40" rx="8" fill="#171717"/>')
    s.append(txt(892, 401, "Отбор за 1 мс", 13.5, "middle", "#ffffff", 700))

    # Step 3: PC -> AI (tiny summary!)
    s.append(arrow_left(888, 456, 704, "#171717", 2.4))
    s.append('<rect x="720" y="426" width="152" height="22" rx="4" fill="#ffffff" stroke="#171717" stroke-width="1.2"/>')
    s.append(txt(796, 441, "Итог: 14 ошибок", 12, "middle", "#171717", 700))

    # Chat memory gauge: 15% CLEAN
    s += [
        '<rect x="644" y="490" width="488" height="84" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(666, 518, "Память чата ИИ", 13.5, "start", "#171717", 700),
        txt(1110, 518, "15% · только суть", 13.5, "end", "#171717", 700),
        '<rect x="666" y="534" width="444" height="20" rx="10" fill="#e5e7eb"/>',
        '<rect x="666" y="534" width="68" height="20" rx="10" fill="#171717"/>',
    ]

    # --- Bottom 3 Big Visual Metric Tiles (y=632..814) ---
    tiles = [
        (40, "-70%", "меньше расход лимитов", "подписки хватает на рабочий день"),
        (424, "1 мс", "отбор 2 000 элементов", "считает твой ПК, а не чат ИИ"),
        (808, "3D в мм", "оси, этажи, комнаты", "а не сырые ревитовские футы"),
    ]
    for tx, big, sub1, sub2 in tiles:
        s += [
            f'<rect x="{tx}" y="632" width="352" height="180" rx="12" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
            txt(tx + 176, 704, big, 46, "middle", "#171717", 700),
            txt(tx + 176, 748, sub1, 15.5, "middle", "#171717", 700),
            txt(tx + 176, 776, sub2, 13, "middle", "#5b616a", 400),
        ]

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · Code Mode", "2 / 3")
    s.append("</svg>")
    save_card("02-code-mode-visual-tg", "Code Mode: пинг-понг против 1 хода", s)


def build_card_3():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Защита модели и результат на выходе",
        "4 схемы: как защищён проект и что вы получаете в руки",
        "Черновик · 1 Ctrl+Z · Скрины · Excel",
        badge_w=310,
    )

    # --- QUADRANT 1: Dry-Run -> Confirm -> 1 Ctrl+Z (Mini visual flow) ---
    s += [
        '<rect x="40" y="126" width="544" height="284" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
        txt(68, 166, "1. Сначала черновик, потом 1 Ctrl+Z", 18.5, "start", "#171717", 700),
        # 3 visual nodes in a row
        '<rect x="68" y="198" width="144" height="96" rx="8" fill="#ffffff" stroke="#737373" stroke-width="1.2" stroke-dasharray="5 4"/>',
        txt(140, 238, "Прогон", 14.5, "middle", "#171717", 700),
        txt(140, 260, "«понарошку»", 13, "middle", "#5b616a", 400),
        arrow_right(212, 246, 240, "#171717", 1.8),
        '<rect x="240" y="198" width="144" height="96" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        txt(312, 234, "Список правок", 14, "middle", "#171717", 700),
        txt(312, 258, "«38 дверей»", 13, "middle", "#5b616a", 400),
        txt(312, 278, "Твоё «Ок»", 12.5, "middle", "#171717", 700),
        arrow_right(384, 246, 412, "#171717", 1.8),
        '<rect x="412" y="198" width="144" height="96" rx="8" fill="#171717"/>',
        txt(484, 242, "1 Ctrl+Z", 17, "middle", "#ffffff", 700),
        txt(484, 268, "откат за клик", 12.5, "middle", "#d1d5db", 400),
        # Bottom caption
        txt(68, 344, "Без твоего подтверждения модель не меняется.", 14.5, "start", "#171717", 600),
        txt(68, 372, "Все правки ложатся в одну отмену.", 13.5, "start", "#5b616a", 400),
    ]

    # --- QUADRANT 2: Computer & Model Lock (Visual Permissions + Toggle) ---
    s += [
        '<rect x="616" y="126" width="544" height="284" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>',
        txt(644, 166, "2. Компьютер и файл под замком", 18.5, "start", "#171717", 700),
        # Permissions rows
        check_badge(658, 212, ok=True),
        txt(682, 217, "Чтение и согласованные правки внутри Revit", 14.2, "start", "#171717", 600),
        check_badge(658, 256, ok=False),
        txt(682, 261, "Доступ к файлам диска, почте и интернету", 14.2, "start", "#5b616a", 400),
        check_badge(658, 300, ok=False),
        txt(682, 305, "Случайный Save, Sync или закрытие RVT", 14.2, "start", "#5b616a", 400),
        # Ribbon Read-Only switch visual
        '<rect x="644" y="334" width="488" height="52" rx="10" fill="#ffffff" stroke="#171717" stroke-width="1.4"/>',
        '<rect x="662" y="346" width="52" height="28" rx="14" fill="#171717"/>',
        '<circle cx="700" cy="360" r="10" fill="#ffffff"/>',
        txt(730, 365, "Кнопка «Только чтение» прямо на ленте Revit", 14, "start", "#171717", 700),
    ]

    # --- QUADRANT 3: Visual Wireframe Floor Plan + #1..#3 + Studio Legend ---
    s += [
        '<rect x="40" y="434" width="544" height="284" rx="12" fill="#ffffff" stroke="#737373" stroke-width="1.4"/>',
        txt(68, 472, "3. Скрины с подсветкой для коллег", 18.5, "start", "#171717", 700),
        # Mini Annotated Capture viewport frame
        '<rect x="68" y="492" width="488" height="172" rx="8" fill="#fafafa" stroke="#171717" stroke-width="1.5"/>',
        # Dimmed background architectural plan walls (light gray)
        '<rect x="94" y="512" width="436" height="106" fill="none" stroke="#d1d5db" stroke-width="3"/>',
        '<line x1="224" y1="512" x2="224" y2="618" stroke="#d1d5db" stroke-width="2.5"/>',
        '<line x1="372" y1="512" x2="372" y2="618" stroke="#d1d5db" stroke-width="2.5"/>',
        '<line x1="224" y1="564" x2="372" y2="564" stroke="#d1d5db" stroke-width="2"/>',
        # Grid circles top
        '<circle cx="94" cy="502" r="7" fill="#ffffff" stroke="#9ca3af" stroke-width="1"/>',
        txt(94, 505.5, "1", 9, "middle", "#737373", 600),
        '<circle cx="224" cy="502" r="7" fill="#ffffff" stroke="#9ca3af" stroke-width="1"/>',
        txt(224, 505.5, "2", 9, "middle", "#737373", 600),
        '<circle cx="372" cy="502" r="7" fill="#ffffff" stroke="#9ca3af" stroke-width="1"/>',
        txt(372, 505.5, "3", 9, "middle", "#737373", 600),
        # Highlighted element #1 (door wall segment)
        '<rect x="136" y="509" width="44" height="7" fill="#171717"/>',
        '<circle cx="158" cy="542" r="14" fill="#171717"/>',
        txt(158, 547, "#1", 11.5, "middle", "#ffffff", 700),
        # Highlighted element #2 (shaft box)
        '<rect x="256" y="524" width="48" height="28" fill="#d1d5db" stroke="#171717" stroke-width="2"/>',
        '<line x1="256" y1="524" x2="304" y2="552" stroke="#171717" stroke-width="1.2"/>',
        '<circle cx="326" cy="538" r="14" fill="#171717"/>',
        txt(326, 543, "#2", 11.5, "middle", "#ffffff", 700),
        # Highlighted element #3 (room corner)
        '<rect x="418" y="546" width="84" height="52" fill="#e5e7eb" stroke="#171717" stroke-width="2" stroke-dasharray="4 3"/>',
        '<circle cx="460" cy="572" r="14" fill="#171717"/>',
        txt(460, 577, "#3", 11.5, "middle", "#ffffff", 700),
        # Built-in Studio Dark Legend Footer inside the mini screenshot!
        '<path d="M 68,632 H 556 V 656 Q 556,664 548,664 H 76 Q 68,664 68,656 Z" fill="#171717"/>',
        txt(84, 652, "#1 Нет марки   ·   #2 Шахта не вырезана   ·   #3 Площадь 0 м²", 11.8, "start", "#ffffff", 600),
        txt(68, 696, "Сам приближает, приглушает фон и подписывает легенду.", 13.8, "start", "#5b616a", 400),
    ]

    # --- QUADRANT 4: Offline .rvt + Version Diff -> Mini Excel Table ---
    s += [
        '<rect x="616" y="434" width="544" height="284" rx="12" fill="#ffffff" stroke="#737373" stroke-width="1.4"/>',
        txt(644, 472, "4. Проверка без Revit, сравнение и Excel", 18.5, "start", "#171717", 700),
        # Left mini files v1 vs v2
        '<rect x="644" y="500" width="114" height="56" rx="7" fill="#fafafa" stroke="#737373" stroke-width="1.2"/>',
        txt(701, 524, "Модель v1", 12.5, "middle", "#5b616a", 700),
        txt(701, 544, "вчера (.rvt)", 11, "middle", "#737373", 400),
        '<rect x="644" y="576" width="114" height="56" rx="7" fill="#f4f4f5" stroke="#171717" stroke-width="1.6"/>',
        txt(701, 600, "Модель v2", 12.5, "middle", "#171717", 700),
        txt(701, 620, "сегодня (.rvt)", 11, "middle", "#5b616a", 400),
        # Merge bracket into Diff pills
        '<path d="M 758,528 H 776 V 604 H 758 M 776,566 H 796" fill="none" stroke="#171717" stroke-width="1.6"/>',
        '<polygon points="790,561 799,566 790,571" fill="#171717"/>',
        # Diff summary block
        '<rect x="800" y="514" width="100" height="104" rx="8" fill="#f4f4f5" stroke="#171717" stroke-width="1.4"/>',
        txt(850, 538, "Сверка", 12.5, "middle", "#171717", 700),
        txt(850, 562, "+12 новых", 11.5, "middle", "#171717", 600),
        txt(850, 582, "-3 удалено", 11.5, "middle", "#5b616a", 600),
        txt(850, 602, "~8 правок", 11.5, "middle", "#5b616a", 600),
        arrow_right(900, 566, 926, "#171717", 1.8),
        # Mini Excel spreadsheet illustration
        '<rect x="928" y="498" width="204" height="156" rx="8" fill="#ffffff" stroke="#171717" stroke-width="1.6"/>',
        '<path d="M 928,506 Q 928,498 936,498 H 1124 Q 1132,498 1132,506 V 526 H 928 Z" fill="#171717"/>',
        txt(940, 517, "Отчёт.xlsx  (реестр)", 11.5, "start", "#ffffff", 700),
        # Grid rows inside mini Excel
        '<line x1="928" y1="552" x2="1132" y2="552" stroke="#e5e7eb" stroke-width="1"/>',
        '<line x1="928" y1="578" x2="1132" y2="578" stroke="#e5e7eb" stroke-width="1"/>',
        '<line x1="928" y1="604" x2="1132" y2="604" stroke="#e5e7eb" stroke-width="1"/>',
        '<line x1="928" y1="630" x2="1132" y2="630" stroke="#e5e7eb" stroke-width="1"/>',
        '<line x1="984" y1="526" x2="984" y2="654" stroke="#e5e7eb" stroke-width="1"/>',
        txt(938, 543, "ID", 10.5, "start", "#737373", 700),
        txt(994, 543, "Замечание", 10.5, "start", "#737373", 700),
        txt(938, 569, "#1", 10.5, "start", "#171717", 700),
        txt(994, 569, "Дверь без марки", 10.5, "start", "#171717", 400),
        txt(938, 595, "#2", 10.5, "start", "#171717", 700),
        txt(994, 595, "Шахта не вырезана", 10.5, "start", "#171717", 400),
        txt(938, 621, "#3", 10.5, "start", "#171717", 700),
        txt(994, 621, "Комната 0 м²", 10.5, "start", "#171717", 400),
        txt(938, 646, "...", 10.5, "start", "#737373", 400),
        txt(994, 646, "Фильтры + статусы", 10.5, "start", "#737373", 400),
        txt(644, 696, "Работает даже с закрытым Revit. Готовый файл для ГИПа.", 13.8, "start", "#5b616a", 400),
    ]

    # Bottom bold install bar
    s += [
        '<rect x="40" y="742" width="1120" height="74" rx="12" fill="#171717"/>',
        txt(600, 785, "Ставится за 1 минуту одним установщиком Windows (MSI) · Revit 2021-2027 · 0 телеметрии", 16.5, "middle", "#ffffff", 700),
    ]

    s += footer(W, "@bimdevopen · Revit Bridge v1.1", "3 / 3")
    s.append("</svg>")
    save_card("03-safety-results-visual-tg", "Защита модели и результат на выходе", s)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    build_card_1()
    build_card_2()
    build_card_3()


if __name__ == "__main__":
    main()
