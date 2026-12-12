"""Рисует баннеры README обоих языков: `python docs/assets/banner.py` (нужны Pillow и шрифты Segoe UI)."""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ASSETS = Path(__file__).parent
FONTS = Path("C:/Windows/Fonts")
W, H = 1280, 400
S = 2  # плотность: картинка чёткая на экранах с высоким DPI

BG = (15, 15, 16)
INK = (245, 245, 247)
INK_2 = (161, 161, 166)
ACCENT = (255, 122, 26)
CHIP = (28, 28, 30)
LINE = (56, 56, 58)

# подпись, слоган, три плашки
TEXTS = {
    "ru": (
        "Локальная диктовка для Windows",
        "Зажал клавишу — сказал — отпустил. Текст уже в активном поле.",
        ("GigaAM-v4", "CPU, без видеокарты", "100% локально"),
    ),
    "en": (
        "Local dictation for Windows, Russian and English",
        "Hold a key — speak — release. The text is already in your field.",
        ("GigaAM-v4", "CPU only, no GPU", "100% local"),
    ),
}


def font(name, size):
    return ImageFont.truetype(str(FONTS / name), size * S)


def box(*values):
    return [v * S for v in values]


title = font("seguisb.ttf", 72)
subtitle = font("segoeui.ttf", 28)
slogan = font("segoeui.ttf", 24)
chip = font("segoeui.ttf", 18)

for lang, (tagline, motto, chips) in TEXTS.items():
    image = Image.new("RGBA", (W * S, H * S), BG + (255,))

    # мягкое свечение за значком
    glow = Image.radial_gradient("L").resize((760 * S, 760 * S))
    glow = glow.point(lambda v: int(max(0.0, 1 - v / 128) ** 1.6 * 56))
    layer = Image.new("RGBA", image.size, ACCENT + (0,))
    alpha = Image.new("L", image.size, 0)
    alpha.paste(glow, (-40 * S, -232 * S))
    layer.putalpha(alpha)
    image.alpha_composite(layer)

    draw = ImageDraw.Draw(image)

    # блок «значок + текст» ставится по центру
    lines = [
        ("Voice Bridge", title, INK),
        (tagline, subtitle, INK_2),
        (motto, slogan, INK),
    ]
    ICON, GAP = 200, 56
    text_width = max(draw.textlength(text, font=f) for text, f, _ in lines) / S
    left = round((W - ICON - GAP - text_width) / 2)

    icon = Image.open(ASSETS / "icon-256.png").convert("RGBA").resize((ICON * S, ICON * S), Image.LANCZOS)
    image.alpha_composite(icon, (left * S, 46 * S))

    x = left + ICON + GAP
    # y — базовая линия каждой строки
    for (text, f, color), y in zip(lines, (100, 150, 196)):
        draw.text(box(x, y), text, font=f, fill=color, anchor="ls")

    cx = x
    for text, color in zip(chips, (ACCENT, INK_2, ACCENT)):
        width = draw.textlength(text, font=chip) / S + 36
        draw.rounded_rectangle(box(cx, 216, cx + width, 252), radius=9 * S, fill=CHIP, outline=LINE, width=S)
        draw.text(box(cx + width / 2, 234), text, font=chip, fill=color, anchor="mm")
        cx += width + 12

    # волна громкости: выше в середине, затухает к краям
    BARS, STEP = 65, 17
    start = (W - (BARS - 1) * STEP) / 2
    for i in range(BARS):
        fade = math.sin(math.pi * (i + 0.5) / BARS)
        level = abs(0.65 * math.sin(i * 0.55) + 0.35 * math.sin(i * 1.7 + 1))
        half = 3 + 36 * level * (0.35 + 0.65 * fade)
        strength = 0.25 + 0.75 * fade
        color = tuple(round(b + (a - b) * strength) for a, b in zip(ACCENT, BG))
        bx = start + i * STEP
        draw.rounded_rectangle(box(bx - 2.5, 318 - half, bx + 2.5, 318 + half), radius=2.5 * S, fill=color)

    image.convert("RGB").save(ASSETS / f"banner-{lang}.png", optimize=True)
