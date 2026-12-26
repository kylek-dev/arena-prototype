"""Make Whetstone Gleam's blade (ADR 0200) from numbers alone.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/whetstone-gleam_strip.py

Steel fresh off a coarse stone: long scores all one way over older, finer ones
the other way, a bevel along both edges ground once more on a finer stone, a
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


def scores(slope, wide, long, few=0.0):
    """Lines across the blade, sinking `slope` rows a column, a bit bowed as a
    hand draws them."""
    lines = gaussian_filter(rng.normal(size=(H, W * 2)), (wide, long), mode="wrap")
    lines = even(lines)
    if few:
        lines = np.clip(lines - few, 0, None)
    y, x = np.mgrid[:H, :W].astype(float)
    bow = 14 * np.sin((x / W - 0.5) * 2.2)
    return map_coordinates(lines, [y + slope * x + bow, x + W / 2], order=1, mode="grid-wrap")


def main():
    x = np.abs(np.arange(W) + 0.5 - W / 2) / (W / 2)
    # The bevel's border wanders a little: it was ground by hand.
    border = 0.70 + 0.012 * gaussian_filter1d(rng.normal(size=(H, 2)), 60, axis=0, mode="wrap") * 60**0.5
    side = (np.arange(W) > W / 2).astype(int)
    where = (x[None] - border[:, side]) / 0.012
    bevel = np.clip(where + 0.5, 0, 1)
    lip = np.exp(-((where / 1.6) ** 2))

    # Strokes of a hand: each patch has its own angle, depth and length, and
    # between them the steel is nearly smooth.
    coarse = np.zeros((H, W))
    for slope, wide, long, much in ((0.42, 0.9, 130, 0.9), (0.27, 1.5, 55, 0.8), (0.60, 1.1, 34, 0.8), (0.36, 2.2, 90, 0.6), (-0.22, 0.8, 45, 0.45)):
        coarse += much * scores(slope, wide, long) * np.clip(0.15 + 0.55 * noise(110, 70) + 0.3 * noise(26, 18), 0, 1.5)
    smooth = np.clip(0.6 + 0.75 * noise(90, 46), 0.06, 1.15)
    coarse *= smooth
    fine = 0.5 * scores(0.12, 0.6, 160) + 0.25 * scores(0.16, 1.1, 70)
    # Bands where the stone bit harder.
    bite = np.clip(0.75 + 0.3 * scores(0.42, 26, 200), 0.3, 1.5)
    gouges = scores(0.47, 1.3, 75, few=2.7) + 0.8 * scores(0.31, 1.0, 40, few=2.9)
    gouges = np.clip(gouges / 0.7, 0, 1)
    pits = np.clip(noise(1.6, 1.6) - 3.3, 0, 1) * np.clip(noise(70, 50), 0, 1.5)
    pits = np.clip(pits * 2.5, 0, 1) * (1 - bevel)
    ground = coarse * bite * (1 - bevel) + fine * 0.55 * bevel

    # Oil: broad and dark, thicker where it ran together, wiped along the blade.
    run = 0.75 * noise(170, 13) + 0.45 * noise(60, 7) + 0.18 * noise(18, 3)
    oil = np.clip((run - 1.15) / 0.9, 0, 1)
    beads = np.clip((noise(4, 4) - 2.6) * 2.2, 0, 1) * np.clip(run + 0.6, 0, 1)
    oil = np.clip(oil + 0.7 * beads, 0, 1) * (1 - 0.8 * bevel)

    height = 0.5 + 0.085 * ground - 0.30 * gouges - 0.28 * pits + 0.10 * lip
    tone = 0.46 + 0.055 * ground + 0.03 * noise(120, 60) - 0.20 * gouges - 0.24 * pits + 0.13 * bevel + 0.12 * lip
    tone = tone * (1 - 0.2 * oil)
    stain = 0.5 + 0.5 * np.clip(noise(90, 45), -1, 1)
    hue = np.array([0.985, 1.0, 1.03]) * (1 - stain[..., None] * 0.5) + np.array([1.02, 1.0, 0.965]) * stain[..., None] * 0.5
    color = np.clip(tone[..., None] * hue, 0, 1)
    rough = np.clip(0.46 + 0.05 * coarse * (1 - bevel) - 0.16 * bevel - 0.20 * oil + 0.25 * pits, 0.08, 1)
    data = np.dstack([height, rough, oil, bevel])
    Image.fromarray((color * 255 + 0.5).astype(np.uint8)).save(OUT / "whetstone-gleam-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "whetstone-gleam-data.png", optimize=True)


main()
