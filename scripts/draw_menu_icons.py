#!/usr/bin/env python3
"""Draw the menu bar icons that are made by code, in the painted ones' style:
solid shapes of worn bronze, their detail cut out as black lines.

    uv run --no-project --with pillow==12.3.0 --with numpy==2.2.6 \\
        python scripts/draw_menu_icons.py [out folder]

Writes ``assets/ui/menu/rites.webp`` (128 px), a scroll and a quill. The
bronze's colours are measured from ``spells.webp``. The WebP is tracked, so
the build never runs this.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SIZE = 128
FINE = 16  # drawn this many times larger
# Bronze by height (px, red, green, blue), light above and warm below.
BRONZE = np.array(
    [(24, 186, 175, 164), (59, 187, 176, 165), (73, 179, 165, 153), (87, 170, 152, 135), (104, 163, 143, 125)]
)


class Plate:
    """A black and white drawing in icon pixels."""

    def __init__(self):
        self.image = Image.new("L", (SIZE * FINE, SIZE * FINE), 0)
        self.pen = ImageDraw.Draw(self.image)

    def shape(self, points, fill=255):
        self.pen.polygon([(x * FINE, y * FINE) for x, y in points], fill=fill)

    def bar(self, x0, y0, x1, y1, radius, fill=255):
        box = [v * FINE for v in (x0, y0, x1, y1)]
        self.pen.rounded_rectangle(box, radius * FINE, fill=fill)

    def line(self, points, width, fill=0):
        points = [(x * FINE, y * FINE) for x, y in points]
        self.pen.line(points, fill=fill, width=round(width * FINE), joint="curve")
        r = width * FINE / 2
        for x, y in (points[0], points[-1]):
            self.pen.ellipse((x - r, y - r, x + r, y + r), fill=fill)


def curve(a, b, c, d, steps=40):
    """Points of a cubic curve."""
    t = np.linspace(0, 1, steps)[:, None]
    a, b, c, d = map(np.array, (a, b, c, d))
    return [tuple(p) for p in (1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t**2 * c + t**3 * d]


def rites():
    """A scroll, rolled above and below, and a quill lying over it."""
    scroll = Plate()
    scroll.shape(
        curve((37, 38), (39, 52), (35, 72), (37, 89)) + curve((83, 89), (81, 72), (85, 52), (83, 38))
    )
    scroll.bar(26, 24, 87, 35.5, 5.6)
    scroll.bar(33, 91.5, 94, 103, 5.6)
    # The open ends of the rolls, and the writing.
    scroll.line([(33, 29.8), (38, 29.8)], 2.6)
    scroll.line([(82, 97.2), (87, 97.2)], 2.6)
    for y, end in ((47, 66), (55.5, 60), (64, 54), (81, 73)):
        scroll.line([(45, y), (end, y)], 2.7)

    # Straight up first, its nib at the origin; then turned and laid down.
    left = curve((-1.6, -13), (-10, -24), (-10.5, -44), (0.5, -66))
    right = curve((0.5, -66), (9.5, -48), (9.5, -26), (1.6, -13))
    feather = [*left, *right]
    nib = [(-2.1, -13), (2.1, -13), (2.6, -7), (0, 1), (-2.6, -7)]
    turn, (tx, ty) = np.deg2rad(39), (57, 81)

    def lay(points):
        return [(tx + x * np.cos(turn) - y * np.sin(turn), ty + x * np.sin(turn) + y * np.cos(turn)) for x, y in points]

    quill = Plate()
    quill.shape(lay(feather))
    quill.shape(lay(nib))
    # The shaft, two splits in the vane and the feather's end.
    quill.line(lay([(0, -17), (0.2, -53)]), 2.3)
    quill.line(lay([(9.8, -28), (4.6, -23.5)]), 2.3)
    quill.line(lay([(-10.2, -40), (-4.8, -35.5)]), 2.3)
    # The scroll keeps clear of the quill all round.
    whole = Plate()
    whole.shape(lay(feather))
    whole.shape(lay(nib))
    around = whole.image.resize((SIZE * 4, SIZE * 4), Image.LANCZOS).filter(ImageFilter.MaxFilter(25))
    around = around.filter(ImageFilter.GaussianBlur(2)).point(lambda v: 255 if v > 127 else 0)
    around = around.resize(scroll.image.size, Image.BICUBIC)
    return ImageChops.lighter(ImageChops.subtract(scroll.image, around), quill.image)


def bronze(mask, seed):
    """The drawing as worn bronze over a thin dark edge."""
    rng = np.random.default_rng(seed)
    shape = np.asarray(mask.resize((SIZE, SIZE), Image.LANCZOS), dtype=np.float64) / 255
    rows = np.arange(SIZE)
    color = np.stack([np.interp(rows, BRONZE[:, 0], BRONZE[:, k]) for k in (1, 2, 3)], axis=1)
    color = np.repeat(color[:, None], SIZE, axis=1)
    wear = np.zeros((SIZE, SIZE))
    for cells, weight in ((5, 0.6), (13, 0.4)):
        noise = Image.fromarray(rng.uniform(-1, 1, (cells, cells)).astype(np.float32))
        wear += weight * np.asarray(noise.resize((SIZE, SIZE), Image.BICUBIC))
    color += wear[..., None] * np.array([9.0, 11.0, 13.0])
    # A little darker and warmer at the very edge, as the painted ones are.
    soft = np.asarray(mask.resize((SIZE, SIZE), Image.LANCZOS).filter(ImageFilter.GaussianBlur(1.1))) / 255.0
    edge = np.clip((0.92 - soft) / 0.45, 0, 1)[..., None]
    color = color * (1 - edge * np.array([0.14, 0.22, 0.30]))
    dark = np.asarray(mask.resize((SIZE, SIZE), Image.LANCZOS).filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.GaussianBlur(0.9)))
    under = np.clip(dark / 255.0 * 1.1, 0, 1)
    alpha = shape + (1 - shape) * under * 0.9
    ink = np.array([14.0, 14.0, 17.0])
    rgb = (color * shape[..., None] + ink * (alpha - shape)[..., None]) / np.maximum(alpha, 1e-6)[..., None]
    return Image.fromarray(np.dstack([np.clip(rgb, 0, 255), alpha * 255]).round().astype(np.uint8), "RGBA")


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "assets/ui/menu"
    bronze(rites(), 7).save(out / "rites.webp", "WEBP", quality=92, method=6, alpha_quality=100)
    print(out / "rites.webp")


if __name__ == "__main__":
    main()
