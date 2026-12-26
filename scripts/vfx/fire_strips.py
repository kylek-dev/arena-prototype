"""Make the blade strips of the three infusions of fire (ADR 0200), each from
one painting of a flat piece of its material.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/fire_strips.py cinder-fissure|ember-temper|ashen-shroud PAINTING.png

The piece and its mirror image (left for right) are laid one under the other,
each joined to the next along the path where they differ least, so the strip
runs on along any blade.

<infusion>-color.png  sRGB, 768 x 2400
<infusion>-data.png   linear, R height. The rest differs:
  cinder-fissure  G how hot the melt, B rock rather than what lies in a gap
  ember-temper    G bare steel's own grain, B scale rather than bare steel
  ashen-shroud    G how deep in a crack, B white ash
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, grey_closing, grey_opening

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
JOIN = 170
SIZE = (768, 2400)
WRAP = ("wrap", "nearest")


def join(a, b):
    """`b` under `a`, over JOIN rows, along the path of least difference."""
    end, start = a[-JOIN:], b[:JOIN]
    cost = gaussian_filter(np.abs(end - start).sum(2), 1.5)
    best = cost.copy()
    for x in range(1, best.shape[1]):
        above = np.pad(best[:, x - 1], 1, constant_values=np.inf)
        best[:, x] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    y = int(np.argmin(best[12:-12, -1])) + 12
    path = []
    for x in range(best.shape[1] - 1, -1, -1):
        path.append(y)
        if x:
            low = max(y - 1, 0)
            y = low + int(np.argmin(best[low : y + 2, x - 1]))
    path = np.array(path[::-1])
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 10 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def strip(path, crop):
    """The painting as a strip that goes round, 0 to 1."""
    piece = Image.open(path).convert("RGB")
    x0, y0, x1, y1 = crop
    piece = piece.crop((int(x0 * piece.width), int(y0 * piece.height), int(x1 * piece.width), int(y1 * piece.height)))
    piece = np.asarray(piece.resize((768, 768 * piece.height // piece.width), Image.LANCZOS), np.float32) / 255
    turns = [piece, piece[:, ::-1]]
    long = turns[0]
    for turn in turns[1:] + turns[:1]:
        long = join(long, turn)
    # From the middle of the first piece to the middle of its second coming.
    half = piece.shape[0] // 2
    long = long[half : long.shape[0] - (piece.shape[0] - half)]
    whole = Image.fromarray((long * 255 + 0.5).astype(np.uint8)).resize(SIZE, Image.LANCZOS)
    return np.asarray(whole, np.float32) / 255


def ramp(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def soft(x, by):
    return gaussian_filter(x, by, mode=WRAP)


def cinder(c):
    light = c @ np.array([0.3, 0.5, 0.2], np.float32)
    # Rock has no colour; what is red or yellow is melt, or lit by it.
    warm = c[..., 0] - c[..., 2]
    heat = ramp(0.16, 0.85, warm) * ramp(0.25, 0.9, c[..., 0])
    heat = np.maximum(heat, ramp(0.6, 1.0, c[..., 1]) * ramp(0.1, 0.3, warm))
    # The gaps: dark or hot, wider than a pit in the rock.
    gap = np.maximum(ramp(0.155, 0.095, soft(light, 3)), ramp(0.1, 0.28, soft(warm, 2)))
    gap = grey_opening(grey_closing(gap, (9, 9), mode="wrap"), (11, 11), mode="wrap")
    gap = soft(gap, 2.5)
    rock = 1 - gap
    fine = light - soft(light, 9)
    height = 0.1 + 0.62 * soft(rock, 3) + 0.9 * fine * (0.35 + 0.65 * rock) + 0.16 * (soft(light, 24) - 0.3) * rock
    # The rock's own paint without the red light on it.
    grey = light[..., None] * np.array([1.0, 0.98, 0.99], np.float32)
    much = (rock * ramp(0.03, 0.12, warm))[..., None]
    return c * (1 - much) + grey * much, height, soft(heat, 0.8), rock


def ember(c):
    light = c @ np.array([0.3, 0.5, 0.2], np.float32)
    # Scale is darker and rough, steel smooth and light or warm in colour.
    warm = c[..., 0] - c[..., 2]
    rough = np.sqrt(soft((light - soft(light, 5)) ** 2, 9))
    scale = ramp(0.52, 0.36, soft(light, 6) + 0.9 * np.maximum(soft(warm, 6), 0) - 0.6 * rough)
    scale = grey_opening(grey_closing(scale, (15, 15), mode="wrap"), (11, 11), mode="wrap")
    scale = soft(scale, 1.6)
    fine = light - soft(light, 12)
    height = 0.3 + 0.32 * scale + fine * (0.5 + 0.7 * scale)
    return c, height, np.clip(0.5 + 2.2 * (light - soft(light, 20)), 0, 1), scale


def ashen(c):
    light = c @ np.array([0.3, 0.5, 0.2], np.float32)
    broad = soft(light, 22)
    crack = ramp(0.5, 0.18, light / np.maximum(broad, 0.08)) * ramp(0.2, 0.08, light)
    crack = np.maximum(crack, 0.9 * ramp(0.55, 0.3, soft(light, 3) / np.maximum(broad, 0.08)))
    ash = ramp(0.42, 0.68, light) * (1 - crack)
    fine = light - soft(light, 10)
    height = 0.5 - 0.42 * soft(crack, 1.5) + 0.75 * fine + 0.14 * soft(ash, 3)
    return c, height, soft(crack, 0.8), soft(ash, 0.6)


KINDS = {
    "cinder-fissure": (cinder, (0.0, 0.0, 1.0, 1.0)),
    "ember-temper": (ember, (0.012, 0.0, 0.988, 1.0)),
    # The painting has a white border.
    "ashen-shroud": (ashen, (0.045, 0.03, 0.975, 0.965)),
}


def main():
    name = sys.argv[1]
    make, crop = KINDS[name]
    color, height, green, blue = make(strip(sys.argv[2], crop))
    data = np.dstack([height, green, blue])
    for part, picture in (("color", color), ("data", data)):
        file = OUT / f"{name}-{part}.png"
        Image.fromarray((picture.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(file, optimize=True)
        print(file.name, [round(float(picture[..., k].mean()), 3) for k in range(3)])


main()
