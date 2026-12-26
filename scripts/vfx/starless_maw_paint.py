"""Make Starless Maw's paintings (ADR 0200): its black steel from one painting,
and the threads of light and dust that fall along it, drawn here.

    uv run --no-project --with pillow --with numpy --with scipy --with opencv-python-headless python -I \
        scripts/vfx/starless_maw_paint.py PAINTING.png

starless-maw-color.png  sRGB, the steel (as thunder_vein_strip.py lays it)
starless-maw-data.png   linear: R height; G broad torn streaks, B fine threads.
                        G and B are not laid on the blade: the shader reads
                        them along the way things fall (across: which stream,
                        going round; down: how far along it, going round).
starless-maw-air.png    1024 x 1024, sRGB curve: R broad smoke, G grains of dust,
                        B torn smoke, all three laid the same way and longer
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.interpolate import CubicSpline
from scipy.ndimage import gaussian_filter

sys.path.insert(0, str(Path(__file__).parent))
from thunder_vein_strip import OUT, WRAP, save, strip  # noqa: E402

ROUND = ("wrap", "wrap")


def threads(rng, high, wide, count, long, thick, wander):
    """Fine lines running down, each with its own length, going round."""
    out = np.zeros((high, wide), np.float32)
    x = np.arange(wide)[None]
    for _ in range(count):
        n = int(rng.uniform(*long) * high)
        t = np.linspace(0, 1, n)
        at = rng.uniform(0, wide) + wander * CubicSpline(np.linspace(0, 1, 6), rng.normal(size=6))(t)
        # Sharp where it leads, drawn out behind.
        bright = rng.uniform(0.15, 1) ** 1.8 * np.clip(t / 0.7, 0, 1) ** 1.4 * np.clip((1 - t) / 0.06, 0, 1)
        bright *= 0.6 + 0.4 * np.interp(t, np.linspace(0, 1, 25), rng.random(25))
        away = np.abs((x - at[:, None] + wide / 2) % wide - wide / 2)
        line = bright[:, None] * np.exp(-((away / rng.uniform(*thick)) ** 2))
        rows = (rng.integers(high) + np.arange(n)) % high
        out[rows] = np.maximum(out[rows], line)
    return out


def torn(rng, high, wide, down, across, over=0.5, sharp=0.18):
    """Noise drawn out downward and cut into rags."""
    n = sum(a * gaussian_filter(rng.normal(size=(high, wide)).astype(np.float32), (down * k, across * k), mode=ROUND)
            * down * k for a, k in ((1.0, 1.0), (0.6, 0.5), (0.35, 0.25)))
    n = (n - n.mean()) / n.std()
    return np.clip((n - over) / (sharp * 6), 0, 1) ** 1.3


def scratches(rng, high, wide):
    """Hair-fine straight cuts, a little aslant."""
    import cv2

    out = np.zeros((high, wide), np.float32)
    for _ in range(420):
        x, y, n = rng.uniform(0, wide), rng.uniform(0, high), rng.uniform(40, 420)
        lean = rng.normal() * 0.12
        a, b = (int(x), int(y)), (int(x + lean * n), int(y + n))
        cv2.line(out, a, b, float(rng.uniform(0.03, 0.16) * rng.choice([-1, 1])), 1, cv2.LINE_AA)
    return out


def cloud(rng, high, wide, down, across):
    """Soft smoke drawn out downward, 0 to 1, no edge in it."""
    n = sum(a * gaussian_filter(rng.normal(size=(high, wide)), (down * k, across * k), mode=ROUND) * k
            for a, k in ((1.0, 1.0), (0.9, 0.5), (0.7, 0.25), (0.45, 0.12)))
    n = (n - n.mean()) / n.std()
    return np.clip(0.5 + n / 5, 0, 1)


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    # The ground it lies on, out: its edges run a little ragged.
    piece = piece[:, 40:845]
    warm = (piece[..., 0] - piece[..., 2] > 0.02) & (piece.min(2) > 0.36)
    warm[:, 90:-90] = False
    piece[gaussian_filter(warm.astype(np.float32), 2) > 0.1] = 0.12
    broad = gaussian_filter(piece.mean(2), (170, 12), mode="nearest")
    piece = np.clip(piece * (0.22 / np.maximum(broad, 0.07))[..., None], 0, 1)
    color = strip(piece)
    light = color @ np.array([0.3, 0.5, 0.2], np.float32)
    fine = light - gaussian_filter(light, 10, mode=WRAP)
    # Its long grain halved, or it reads as wood; fine scratches of our own.
    grain = gaussian_filter(light, (24, 1.5), mode=WRAP) - gaussian_filter(light, (24, 30), mode=WRAP)
    color = np.clip(color - 0.7 * grain[..., None], 0, 1)
    light = light - 0.7 * grain
    color = np.clip(light[..., None] + (color - light[..., None]) * 0.5, 0, 1) ** 1.35 * np.array([0.78, 0.80, 0.92])
    rng = np.random.default_rng(5)
    high, wide = color.shape[:2]
    lines = threads(rng, high, wide, 42, (0.2, 0.65), (3.0, 8.5), 14.0)
    fine = fine - 0.7 * grain + scratches(rng, high, wide)
    rags = torn(rng, high, wide, 90, 7)
    save("starless-maw", "color", color)
    save("starless-maw", "data", np.dstack([0.5 + 1.3 * fine, rags, lines]))
    n = 1024
    dust = np.zeros((n, n), np.float32)
    for size, count, much in ((0.8, 2600, 0.6), (1.3, 700, 1.0)):
        dots = np.zeros((n, n), np.float32)
        dots[rng.integers(n, size=count), rng.integers(n, size=count)] = rng.random(count)
        dots = gaussian_filter(dots, (size * 2.4, size), mode=ROUND)
        dust = np.maximum(dust, much * dots / dots.max() * 1.6)
    smoke = cloud(rng, n, n, 120, 52), cloud(rng, n, n, 46, 24)
    dust *= 0.15 + 0.85 * torn(rng, n, n, 70, 24, 0.0, 0.25)
    air = np.clip(np.dstack([smoke[0], dust, smoke[1]]), 0, 1)
    save("starless-maw", "air", np.where(air <= 0.0031308, air * 12.92, 1.055 * air ** (1 / 2.4) - 0.055))


main()
