#!/usr/bin/env python3
"""Make the game's cursors from its one painted cursor.

The page never shows a system cursor: every state is `assets/ui/cursor.png`
(and its @2x double, both cut by `prepare_ui_art.py`) with something small
added: an edge of light, or a mark in the empty corner beside the handle.
The art and its click point stay where they are, so nothing jumps when the
state changes. The marks are drawn here, with colours from the palette.

    uv run --no-project --with pillow --with numpy python scripts/build_cursors.py

writes `assets/ui/cursor-<state>.png`, their @2x doubles and
`web/src/styles/cursor-art.css`. `--sheet FILE` also draws them all on dark
and light ground, at real size and enlarged.
"""

import argparse
import re
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/ui"
CSS = ROOT / "web/src/styles/cursor-art.css"
# The crystal's tip in the 1x art; no side over 32 px, or browsers drop the
# cursor near the window's edge.
TIP = (2, 1)
SIZE = 32
# Marks are drawn this much larger, then reduced.
FINE = 16


def palette():
    css = (ROOT / "web/src/styles/palette.css").read_text()
    return {
        name: tuple(int(value[i:i + 2], 16) for i in (0, 2, 4))
        for name, value in re.findall(r"--pal-([\w-]+):\s*#([0-9a-fA-F]{6})\b", css)
    }


PAL = palette()
GOLD, PALE, DARK = PAL["gold-4"], PAL["gold-5"], PAL["obsidian-1"]
STEEL = PAL["obsidian-11"]
# The gold of the art itself, tarnished.
BRASS = tuple(int(g * 0.62 + s * 0.12) for g, s in zip(GOLD, STEEL))
RED, GREEN = PAL["ember-4"], PAL["leaf-4"]


def base(scale):
    art = Image.open(OUT / ("cursor.png" if scale == 1 else "cursor@2x.png")).convert("RGBA")
    page = Image.new("RGBA", (SIZE * scale, SIZE * scale))
    page.paste(art, (0, 0))
    return page


def light_edge(page, scale, colour, glow=0.55):
    """A line of light round the art, with a soft one outside it."""
    alpha = page.getchannel("A").point(lambda a: 255 if a > 150 else a // 3)
    line = alpha.filter(ImageFilter.MaxFilter(3)).point(lambda a: int(a * 0.9))
    if scale == 2:
        line = ImageChops.lighter(line, line.filter(ImageFilter.GaussianBlur(0.8)))
    halo = line.filter(ImageFilter.GaussianBlur(1.6 * scale)).point(lambda a: int(a * glow))
    under = Image.new("RGBA", page.size, (*colour, 0))
    under.putalpha(ImageChops.lighter(line, halo))
    return Image.alpha_composite(under, page)


def shade(page, bright, colour):
    alpha = page.getchannel("A")
    page = ImageEnhance.Color(page).enhance(colour)
    page = ImageEnhance.Brightness(page).enhance(bright)
    page.putalpha(alpha)
    return page


def mark(page, scale, draw, colour=BRASS, rim=0.7, small=0.82):
    """`draw(pen, k)` paints a mask in 1x pixels times `k`; it is laid down in
    `colour`, paler at its top, over a dark rim that holds on pale ground."""
    k = FINE * scale
    mask = Image.new("L", (SIZE * k, SIZE * k))
    draw(ImageDraw.Draw(mask), k)
    if small != 1:
        # About the art's lower right, where the handle ends.
        turn = 1 / small
        at = 27 * k * (1 - turn)
        mask = mask.transform(mask.size, Image.AFFINE, (turn, 0, at, 0, turn, at), Image.BILINEAR)
    grown = mask.resize((SIZE * scale * 4,) * 2, Image.BOX)
    grown = grown.filter(ImageFilter.MaxFilter(2 * round(rim * scale * 4) + 1))
    grown = grown.resize(page.size, Image.LANCZOS)
    drawn = mask.resize(page.size, Image.LANCZOS)
    box = drawn.getbbox()
    rows = np.linspace(1.35, 0.7, box[3] - box[1])
    fill = np.zeros((*page.size[::-1], 4), np.uint8)
    for y, light in zip(range(box[1], box[3]), rows):
        fill[y, :, :3] = np.clip(np.array(colour) * light, 0, 255)
    fill[..., 3] = np.asarray(drawn)
    rimmed = Image.new("RGBA", page.size, (*DARK, 0))
    rimmed.putalpha(grown)
    return Image.alpha_composite(Image.alpha_composite(page, rimmed), Image.fromarray(fill))


def scaled(points, k):
    return [(x * k, y * k) for x, y in points]


def glint(pen, k):
    x, y, long, thin = 15.5, 4.5, 3.6, 0.75
    pen.polygon(scaled([(x, y - long), (x + thin, y - thin), (x + long, y), (x + thin, y + thin),
                        (x, y + long), (x - thin, y + thin), (x - long, y), (x - thin, y - thin)], k), 255)


def bar(pen, k, x0, y0, x1, y1, r=0.9):
    pen.rounded_rectangle((x0 * k, y0 * k, x1 * k, y1 * k), r * k, 255)


def open_gauntlet(pen, k):
    for x, top in ((22, 20.6), (24.5, 19.4), (27, 19.6), (29.3, 21.2)):
        bar(pen, k, x - 0.8, top, x + 0.8, 26)
    bar(pen, k, 21.2, 25.6, 30.1, 30.4, 1.6)
    pen.polygon(scaled([(18.6, 23.8), (19.9, 23.2), (22.4, 26.2), (22.4, 29)], k), 255)


def closed_gauntlet(pen, k):
    for x in (22, 24.5, 27, 29.4):
        bar(pen, k, x - 0.85, 22.4, x + 0.85, 25.6)
    bar(pen, k, 21.2, 26.2, 30.2, 30.6, 1.5)
    bar(pen, k, 19.6, 25.4, 23.4, 27.4, 1)


def arrow_head(pen, k, x, y, dx, dy, size=2.5):
    pen.polygon(scaled([(x + dx * size, y + dy * size), (x - dy * size, y + dx * size),
                        (x + dy * size, y - dx * size)], k), 255)


def move(pen, k):
    x, y, r = 25, 25, 3.4
    bar(pen, k, x - r, y - 0.75, x + r, y + 0.75, 0)
    bar(pen, k, x - 0.75, y - r, x + 0.75, y + r, 0)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        arrow_head(pen, k, x + dx * r, y + dy * r, dx, dy)


def resize(pen, k):
    pen.line(scaled([(21.5, 21.5), (28.5, 28.5)], k), 255, round(1.6 * k))
    pen.polygon(scaled([(20, 20), (25, 20), (20, 25)], k), 255)
    pen.polygon(scaled([(30, 30), (25, 30), (30, 25)], k), 255)


def cross(pen, k):
    for a, b in (((21.5, 21.5), (29, 29)), ((29, 21.5), (21.5, 29))):
        pen.line(scaled([a, b], k), 255, round(2.1 * k))


def caret(pen, k):
    bar(pen, k, 20.5, 1, 21.5, 13, 0)
    for y in (1, 12):
        bar(pen, k, 19, y, 23, y + 1, 0)


# state: what it does to the cursor, and when the page shows it.
STATES = {
    "interact": (lambda p, s: mark(light_edge(p, s, GOLD), s, glint, PALE, 0.4, 1), "over what can be used"),
    "interact-far": (lambda p, s: shade(light_edge(p, s, GOLD, 0.2), 0.62, 0.55), "over it, out of reach"),
    "attack": (lambda p, s: light_edge(p, s, RED, 0.45), "over an enemy"),
    "help": (lambda p, s: light_edge(p, s, GREEN, 0.4), "over an ally"),
    "grab": (lambda p, s: mark(p, s, open_gauntlet, STEEL), "over what can be dragged"),
    "grabbing": (lambda p, s: mark(p, s, closed_gauntlet, STEEL), "dragging it"),
    "move": (lambda p, s: mark(p, s, move), "over a window's grip"),
    "resize": (lambda p, s: mark(p, s, resize), "over a corner that resizes"),
    "not-allowed": (lambda p, s: mark(shade(p, 0.6, 0.3), s, cross, tuple(int(c * 0.85) for c in RED)), "over what is disabled"),
    "text": (lambda p, s: mark(p, s, caret, PAL["obsidian-12"], 0.6, 1), "over text to edit"),
}


def url(name, scale):
    return f'url("../../../assets/ui/{name}{"@2x" if scale == 2 else ""}.png")'


def write_css(tip):
    lines = [
        "/* Generated by scripts/build_cursors.py. Do not edit. */",
        "/* The game's cursor and its states, each with its double for high-DPI",
        "   screens and its click point at the crystal's tip, in CSS pixels. CSS",
        "   asks for a system cursor last; it shows only if the image can't load. */",
        ":root {",
    ]
    for token, name, note in [
        ("--cursor-game-set", "cursor", "everywhere else"),
        *((f"--cursor-{s}", f"cursor-{s}", note) for s, (_, note) in STATES.items()),
    ]:
        lines += [
            f"  /* {note} */",
            f"  {token}:",
            f"    image-set({url(name, 1)} 1x, {url(name, 2)} 2x) {tip[0]}",
            f"    {tip[1]},",
            "    auto;",
        ]
    CSS.write_text("\n".join([*lines, "}", ""]))


def build(tip=TIP):
    for state, (make, _) in STATES.items():
        for scale in (1, 2):
            path = OUT / f"cursor-{state}{'@2x' if scale == 2 else ''}.png"
            make(base(scale), scale).save(path, "PNG", optimize=True)
    write_css(tip)


def sheet(path):
    names = ["", *STATES]
    wide, tall = 200, 330
    page = Image.new("RGB", (wide * len(names), tall * 2))
    pen = ImageDraw.Draw(page)
    for row, (ground, ink) in enumerate(((DARK, (230, 230, 235)), (PAL["sand-6"], DARK))):
        pen.rectangle((0, row * tall, page.width, (row + 1) * tall), ground)
        for i, name in enumerate(names):
            x, y = i * wide + 10, row * tall
            stem = "cursor" + (f"-{name}" if name else "")
            two = Image.open(OUT / f"{stem}@2x.png").convert("RGBA")
            one = Image.open(OUT / f"{stem}.png").convert("RGBA")
            large = two.resize((two.width * 3, two.height * 3), Image.NEAREST)
            pen.text((x, y + 8), name or "game", ink)
            page.paste(large, (x, y + 30), large)
            page.paste(two, (x, y + 242), two)
            page.paste(one, (x + 90, y + 258), one)
    page.save(path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sheet", type=Path)
    args = parser.parse_args()
    build()
    if args.sheet:
        sheet(args.sheet)
