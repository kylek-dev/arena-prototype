"""Make Whetstone Gleam's blade (ADR 0200) from numbers alone.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/whetstone-gleam_strip.py

Steel fresh off a coarse stone: an even grain, single straight scratches that
cross it at many angles, a bevel along both edges ground once more on a finer stone, a
few deep gouges, pits, and oil that has run and been wiped. It goes round down
the blade.

whetstone-gleam-color.png  its color, sRGB
whetstone-gleam-data.png   linear: R height, G how rough, B oil, A the bevel
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
W, H = 768, 2400
rng = np.random.default_rng(31)


def even(a):
    return (a - a.mean()) / a.std()


def noise(down, over):
    return even(gaussian_filter(rng.normal(size=(H, W)), (down, over), mode="wrap"))


def grain(wide, long):
    """The stone's even grain, straight and at one slant."""
    lines = even(gaussian_filter(rng.normal(size=(H, W * 2)), (wide, long), mode="wrap"))
    y, x = np.mgrid[:H, :W].astype(float)
    return map_coordinates(lines, [y + 0.30 * x, x + W / 2], order=1, mode="grid-wrap")


def scratches(count, long, deep, wide, slant, spread):
    """Single straight scratches anywhere, each its own angle, length and
    depth, thin at both ends."""
    a = np.zeros((H, W))
    for _ in range(count):
        n = rng.uniform(*long) ** 1.0
        way = np.arctan(rng.normal(slant, spread))
        t = np.arange(-n / 2, n / 2, 0.5)
        x, y = rng.uniform(0, W) + t * np.cos(way), rng.uniform(0, H) - t * np.sin(way)
        ok = (x >= 0) & (x < W)
        ends = np.clip((1 - np.abs(t) / (n / 2)) * 4, 0, 1)
        np.add.at(a, (y[ok].astype(int) % H, x[ok].astype(int)), (ends * rng.uniform(*deep))[ok])
    return gaussian_filter(a, wide, mode="wrap") * wide * 1.6


def main():
    x = np.abs(np.arange(W) + 0.5 - W / 2) / (W / 2)
    # The bevel's border wanders a little: it was ground by hand.
    border = 0.70 + 0.012 * gaussian_filter1d(rng.normal(size=(H, 2)), 60, axis=0, mode="wrap") * 60**0.5
    side = (np.arange(W) > W / 2).astype(int)
    where = (x[None] - border[:, side]) / 0.012
    bevel = np.clip(where + 0.5, 0, 1)
    lip = np.exp(-((where / 1.6) ** 2))

    # Over an even grain single scratches cross, most of them one way, some
    # steeper, some against it.
    fine = 0.8 * grain(0.7, 190) + 0.5 * grain(1.6, 240)
    single = scratches(1500, (60, 420), (0.2, 1.0), 0.75, 0.36, 0.10)
    single += scratches(420, (80, 620), (0.3, 1.1), 0.9, -0.24, 0.14)
    single += scratches(260, (50, 300), (0.3, 1.0), 0.8, 1.1, 0.35)
    gouges = np.clip(scratches(20, (60, 260), (0.5, 1.1), 0.9, 0.4, 0.3), 0, 0.6)
    worn = np.clip(0.75 + 0.25 * noise(120, 80), 0.3, 1.1)
    coarse = (0.55 * fine - 1.5 * np.clip(single, 0, 1.6) + 0.35) * worn
    pits = np.clip(noise(1.6, 1.6) - 3.3, 0, 1) * np.clip(noise(70, 50), 0, 1.5)
    pits = np.clip(pits * 2.5, 0, 1) * (1 - bevel)
    ground = coarse * (1 - bevel) + fine * 0.45 * bevel

    # Oil: broad and dark, thicker where it ran together, wiped along the blade.
    # The shader draws it out along the blade, so that it does not come round
    # again on a long one.
    run = 0.75 * noise(70, 13) + 0.45 * noise(25, 7) + 0.18 * noise(8, 3)
    oil = np.clip((run - 1.15) / 0.9, 0, 1)
    beads = np.clip((noise(1.8, 4) - 2.6) * 2.2, 0, 1) * np.clip(run + 0.6, 0, 1)
    oil = np.clip(oil + 0.7 * beads, 0, 1)

    height = 0.5 + 0.085 * ground - 0.30 * gouges - 0.28 * pits + 0.10 * lip
    tone = 0.46 + 0.055 * ground + 0.03 * noise(120, 60) - 0.20 * gouges - 0.24 * pits + 0.13 * bevel + 0.12 * lip
    stain = 0.5 + 0.5 * np.clip(noise(90, 45), -1, 1)
    hue = np.array([0.985, 1.0, 1.03]) * (1 - stain[..., None] * 0.5) + np.array([1.02, 1.0, 0.965]) * stain[..., None] * 0.5
    color = np.clip(tone[..., None] * hue, 0, 1)
    rough = np.clip(0.46 + 0.05 * coarse * (1 - bevel) - 0.16 * bevel + 0.25 * pits, 0.08, 1)
    data = np.dstack([height, rough, oil, bevel])
    Image.fromarray((color * 255 + 0.5).astype(np.uint8)).save(OUT / "whetstone-gleam-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "whetstone-gleam-data.png", optimize=True)


main()
