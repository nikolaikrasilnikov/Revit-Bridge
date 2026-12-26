"""Generate human-friendly Telegram cards (RU) for non-programmers (@bimdevopen).

Style: identical minimalist Swiss monochrome palette (#ffffff, #fafafa, #f4f4f5,
#171717, #5b616a, #737373, #d1d5db), larger mobile-readable typography, zero
programmer jargon, zero em/en dashes, zero exclamation marks.
"""
from html import escape
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "docs" / "telegram"


def txt(x, y, value, size=16, anchor="start", fill="#171717", weight=600):
    return (
        f'<text x="{x:g}" y="{y:g}" text-anchor="{anchor}" '
        f'font-family="Arial, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif" '
        f'font-size="{size}" font-weight="{weight}" fill="{fill}">{escape(value)}</text>'
    )


def dash_rect(x, y, w, h, rx=10, fill="#fafafa", stroke="#9ca3af", sw=1.4):
    return (
        f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{rx}" '
        f'fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-dasharray="6 5"/>'
    )


def arrow_right(x1, y, x2, fill="#171717", sw=1.8):
    return (
        f'<path d="M {x1:g},{y:g} H {x2 - 3:g}" stroke="{fill}" stroke-width="{sw}"/>'
        f'<polygon points="{x2 - 9:g},{y - 5:g} {x2:g},{y:g} {x2 - 9:g},{y + 5:g}" fill="{fill}"/>'
    )


def header(W, title, sub, badge, badge_w=340):
    bx = W - 40 - badge_w
    return [
        f'<rect width="{W}" height="900" fill="#ffffff"/>',
        txt(40, 62, title, 30, "start", "#171717", 700),
        txt(40, 92, sub, 15, "start", "#5b616a", 400),
        f'<rect x="{bx}" y="36" width="{badge_w}" height="36" rx="18" fill="#f4f4f5" stroke="#d1d5db" stroke-width="1"/>',
        txt(bx + badge_w / 2, 59, badge, 13, "middle", "#171717", 600),
    ]


def footer(W, left_text, right_text="1 / 3"):
    return [
        f'<line x1="40" y1="844" x2="{W - 40}" y2="844" stroke="#e5e7eb" stroke-width="1"/>',
        txt(40, 874, left_text, 13, "start", "#737373", 400),
        txt(W - 40, 874, right_text, 13, "end", "#737373", 600),
    ]


def wrap_html(title, svg_text, w=1200):
    return (
        '<!DOCTYPE html>\n<html lang="ru"><head><meta charset="UTF-8">'
        f"<title>{escape(title)}</title>"
        "<style>html,body{margin:0;padding:0;background:#ffffff;}"
        f"svg{{display:block;width:{w}px;height:auto;}}</style>"
        f"</head><body>\n{svg_text}\n</body></html>\n"
    )


def save_card(slug, title, svg_lines):
    svg = "\n".join(svg_lines)
    (OUT / f"{slug}.svg").write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + svg + "\n", encoding="utf-8")
    (OUT / f"{slug}.html").write_text(wrap_html(title, svg), encoding="utf-8")
    print(f"generated {slug}.svg")


def build_card_1():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Revit Bridge: что это за штука",
        "Простыми словами: как ИИ подключается к Revit и нужно ли это вам",
        "Revit 2021-2027 · 1 установщик · бесплатно",
        badge_w=346,
    )

    # Top section: 3 simple steps
    s.append('<rect x="40" y="122" width="1120" height="330" rx="12" fill="#fafafa" stroke="#d1d5db" stroke-width="1"/>')
    s.append(txt(64, 158, "Как это работает за 3 шага", 15, "start", "#5b616a", 600))

    cards = [
        (64, False, "1. Пишешь задачу словами", [
            "«Найди двери без марки на 3 этаже,",
            "проверь площади комнат и собери",
            "таблицу ошибок в Excel»",
        ], "Работает в Claude, Cursor, Codex, VS Code"),
        (434, True, "2. Мост внутри твоего ПК", [
            "Один обычный установщик Windows,",
            "без Python, Node.js и ручной возни.",
            "Читает .rvt даже без запуска Revit.",
        ], "100% локально · ничего не сливает в сеть"),
        (804, False, "3. Revit делает рутину", [
            "Сначала черновик и список правок.",
            "Меняет модель только после твоего «Ок».",
            "Отдаёт понятные скрины и Excel.",
        ], "Все правки откатываются одним Ctrl+Z"),
    ]
    for cx, focal, title, lines, foot in cards:
        fill = "#f4f4f5" if focal else "#ffffff"
        stroke = "#171717" if focal else "#737373"
        sw = 2.2 if focal else 1.2
        s.append(f'<rect x="{cx}" y="178" width="332" height="248" rx="10" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>')
        s.append(txt(cx + 22, 218, title, 18, "start", "#171717", 700))
        for i, ln in enumerate(lines):
            s.append(txt(cx + 22, 258 + i * 28, ln, 14, "start", "#374151", 400))
        s.append(f'<line x1="{cx + 22}" y1="368" x2="{cx + 310}" y2="368" stroke="#e5e7eb" stroke-width="1"/>')
        s.append(txt(cx + 22, 398, foot, 12.8, "start", "#171717" if focal else "#5b616a", 600 if focal else 400))

    s.append(arrow_right(396, 302, 434, "#171717"))
    s.append(arrow_right(766, 302, 804, "#171717"))

    # Bottom section: Do you need this? (2 columns)
    s.append(txt(40, 496, "Честный тест: нужно ли это именно вам", 19, "start", "#171717", 700))

    # Yes box
    s.append('<rect x="40" y="518" width="544" height="296" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2"/>')
    s.append('<rect x="64" y="542" width="164" height="30" rx="15" fill="#171717"/>')
    s.append(txt(146, 562, "Да, стоит ставить", 13.5, "middle", "#ffffff", 700))
    yes_items = [
        "• Вы BIM-координатор, ГАП, архитектор или инженер в Revit",
        "• Много рутины: проверки, параметры, ведомости, аудит АГР",
        "• Принимаете модели от подрядчиков и ищете, что изменилось",
        "• Хотите проверять .rvt и собирать Excel даже без запуска Revit",
        "• Уже пользуетесь ИИ (Claude / Cursor / Codex) или хотите начать",
    ]
    for i, item in enumerate(yes_items):
        s.append(txt(64, 608 + i * 40, item, 14.2, "start", "#171717", 500))

    # No box
    s.append(dash_rect(616, 518, 544, 296, rx=12, fill="#fafafa", stroke="#9ca3af", sw=1.4))
    s.append('<rect x="640" y="542" width="186" height="30" rx="15" fill="#e5e7eb"/>')
    s.append(txt(733, 562, "Скорее не нужно", 13.5, "middle", "#5b616a", 700))
    no_items = [
        "• Открываете Revit раз в месяц просто посмотреть 3D-модель",
        "• Не пользуетесь ИИ-ассистентами и не планируете пробовать",
        "• Всю вашу работу уже закрывают 2-3 привычные кнопки",
        "• Нужна волшебная кнопка «Сделай весь проект сам без контроля»",
        "• Работаете в Revit 2020 или старше (поддержка с 2021 по 2027)",
    ]
    for i, item in enumerate(no_items):
        s.append(txt(640, 608 + i * 40, item, 14.2, "start", "#5b616a", 400))

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · открытый исходный код (MIT)", "1 / 3")
    s.append("</svg>")
    save_card("01-revit-bridge-overview-tg", "Revit Bridge: что это за штука", s)


def build_card_2():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Code Mode: почему он не тупит",
        "Главная разница между обычным ИИ-плагином для Revit и моим мостом",
        "В 3-5 раз меньше расход лимитов ИИ",
        badge_w=310,
    )

    # Panel 1: Traditional MCP
    s.append(dash_rect(40, 126, 1120, 224, rx=12, fill="#fafafa", stroke="#9ca3af", sw=1.4))
    s.append(txt(68, 164, "Обычный ИИ-плагин для Revit (50-80 отдельных команд)", 18, "start", "#5b616a", 700))
    ox = [68, 336, 604, 872]
    osteps = [
        ("50+ команд в чате", "ИИ читает длинную инструкцию"),
        ("Запрос #1: дай стены", "Revit шлёт сырой список"),
        ("2 000 стен в чат ИИ", "Память чата забита мусором"),
        ("Запросы #2 ... #15", "ИИ путается и теряет нить"),
    ]
    for i, (t1, t2) in enumerate(osteps):
        s.append(f'<rect x="{ox[i]}" y="186" width="236" height="84" rx="8" fill="#ffffff" stroke="#9ca3af" stroke-width="1.2"/>')
        s.append(txt(ox[i] + 118, 220, t1, 14.5, "middle", "#5b616a", 700))
        s.append(txt(ox[i] + 118, 246, t2, 12, "middle", "#737373", 400))
        if i < 3:
            s.append(arrow_right(ox[i] + 236, 228, ox[i + 1], "#9ca3af", 1.5))
    s.append(txt(68, 316, "Итог: ИИ бегает туда-сюда 15 раз и сжигает дневной лимит сообщений на одной задаче.", 14.5, "start", "#737373", 600))

    # Panel 2: Revit Bridge Code Mode
    s.append('<rect x="40" y="376" width="1120" height="236" rx="12" fill="#f4f4f5" stroke="#171717" stroke-width="2.2"/>')
    s.append(txt(68, 414, "Revit Bridge: Code Mode (как работает мой мост)", 18.5, "start", "#171717", 700))
    nsteps = [
        ("Короткая шпаргалка", "Только нужные действия", False),
        ("ИИ пишет мини-скрипт", "1 раз вместо 15 вопросов", False),
        ("Твой ПК сам считает", "Фильтр 2 000 эл. за 1 мс", True),
        ("Готовый сжатый ответ", "«Нашёл 14 ошибок на 3 эт.»", False),
    ]
    for i, (t1, t2, dark) in enumerate(nsteps):
        bg = "#171717" if dark else "#ffffff"
        fg1 = "#ffffff" if dark else "#171717"
        fg2 = "#d1d5db" if dark else "#5b616a"
        s.append(f'<rect x="{ox[i]}" y="438" width="236" height="88" rx="8" fill="{bg}" stroke="#171717" stroke-width="1.5"/>')
        s.append(txt(ox[i] + 118, 474, t1, 14.8, "middle", fg1, 700))
        s.append(txt(ox[i] + 118, 500, t2, 12.2, "middle", fg2, 400))
        if i < 3:
            s.append(arrow_right(ox[i] + 236, 482, ox[i + 1], "#171717", 1.8))
    s.append(txt(68, 574, "Итог: сырые данные остаются у тебя на ПК. В чат ИИ возвращается только суть, без лишней воды.", 14.8, "start", "#171717", 600))

    # Bottom 3 benefit cards
    benefits = [
        (40, "Экономит подписку ИИ", [
            "На 70% меньше служебного текста.",
            "Лимитов Claude / Cursor хватает",
            "на реальный рабочий день.",
        ]),
        (424, "Тянет крупные модели", [
            "Считает и фильтрует на твоём ПК",
            "мгновенно, не перегружая память",
            "чата и не вешая окно Revit.",
        ]),
        (808, "Понимает 3D в мм", [
            "Видит этажи, оси, комнаты и сам",
            "делает понятные скрины вида",
            "с номерами #1, #2, #3.",
        ]),
    ]
    for bx, btitle, blines in benefits:
        s.append(f'<rect x="{bx}" y="642" width="352" height="174" rx="10" fill="#ffffff" stroke="#737373" stroke-width="1.2"/>')
        s.append(txt(bx + 24, 682, btitle, 17.5, "start", "#171717", 700))
        for i, ln in enumerate(blines):
            s.append(txt(bx + 24, 718 + i * 26, ln, 13.8, "start", "#5b616a", 400))

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · Code Mode 2.0", "2 / 3")
    s.append("</svg>")
    save_card("02-code-mode-explained-tg", "Code Mode: почему он не тупит", s)


def build_card_3():
    W, H = 1200, 900
    s = [f'<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img">']
    s += header(
        W,
        "Не сломает ли ИИ модель и что на выходе",
        "4 вещи, которые реально важны BIM-инженеру, ГАПу и ГИПу в работе",
        "Черновик · 1 Ctrl+Z · Кнопка «Только чтение»",
        badge_w=360,
    )

    grid = [
        (40, 126, True, "1. Сначала черновик, потом 1 Ctrl+Z", [
            "Перед правкой ИИ прогоняет действие «понарошку»",
            "и сразу откатывает его внутри Revit.",
            "Показывает список: «поменяю 38 дверей на 2 этаже».",
            "После твоего «Ок» применяет всё одним шагом Ctrl+Z.",
        ]),
        (616, 126, True, "2. Модель и компьютер под замком", [
            "ИИ физически не может удалять файлы на диске,",
            "запускать чужие программы или лезть в интернет.",
            "Не может случайно сохранить или закрыть проект.",
            "На ленте Revit есть кнопка «Только чтение» в 1 клик.",
        ]),
        (40, 424, False, "3. Понятные скрины для коллег", [
            "Вместо простыней из ID сам приближает нужное место,",
            "приглушает фон и подсвечивает проблемные элементы.",
            "Ставит номера #1, #2, #3 и рисует легенду внизу кадра.",
            "Картинку можно сразу отправлять архитектору или ГИПу.",
        ]),
        (616, 424, False, "4. Проверка без Revit, сравнение и Excel", [
            "Читает .rvt и выгружает IFC даже с закрытым Revit.",
            "Сравнивает модель подрядчика «вчера vs сегодня»:",
            "что добавили, что удалили, где поменялись параметры.",
            "Собирает готовый Excel-реестр замечаний с фильтрами.",
        ]),
    ]

    for gx, gy, focal, gtitle, glines in grid:
        fill = "#f4f4f5" if focal else "#ffffff"
        stroke = "#171717" if focal else "#737373"
        sw = 2.0 if focal else 1.2
        s.append(f'<rect x="{gx}" y="{gy}" width="544" height="274" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>')
        s.append(txt(gx + 28, gy + 48, gtitle, 19, "start", "#171717", 700))
        s.append(f'<line x1="{gx + 28}" y1="{gy + 68}" x2="{gx + 516}" y2="{gy + 68}" stroke="#d1d5db" stroke-width="1"/>')
        for i, ln in enumerate(glines):
            s.append(txt(gx + 28, gy + 108 + i * 38, ln, 14.5, "start", "#374151", 400))

    # Bottom takeaway strip
    s.append('<rect x="40" y="726" width="1120" height="88" rx="12" fill="#171717"/>')
    s.append(txt(600, 764, "Установка за 1 минуту: один обычный установщик Windows (MSI) под Revit 2021-2027", 17.5, "middle", "#ffffff", 700))
    s.append(txt(600, 792, "Без Python, без Node.js, без ручных правок конфигов · работает локально · 0 телеметрии", 13.8, "middle", "#d1d5db", 400))

    s += footer(W, "@bimdevopen · Revit Bridge v1.1 · безопасность и результат", "3 / 3")
    s.append("</svg>")
    save_card("03-safety-and-results-tg", "Не сломает ли ИИ модель и что на выходе", s)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    build_card_1()
    build_card_2()
    build_card_3()


if __name__ == "__main__":
    main()
