"""Make Adder's Weep's blade strip (ADR 0200) from two paintings.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/adders_weep_blade.py METAL_A.png METAL_B.png

Both are flat pieces of steel eaten by acid, bare and dry: the bile itself is
real geometry (`weapon_glow/slime.rs`). They are laid down in turn, each time
turned another way so that nothing is seen twice, and joined where they
differ least.

adders-weep-color.png  its color, sRGB
adders-weep-data.png   linear: R how high it stands, G where acid still sits
                       (thin, on some rims and in some pits), B how deep it is
                       eaten (0: whole metal)
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_opening, gaussian_filter, label

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
JOIN = 200
SIZE = (768, 2400)
# For a square texel.
LONG = 4560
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


def metal(name, left, right):
    """A painting between its edges: light, and what is eaten away."""
    art = Image.open(name).convert("L")
    art = art.crop((left, 0, right, art.height))
    art = np.asarray(art.resize((768, round(art.height * 768 / art.width)), Image.LANCZOS), np.float32) / 255
    side = np.abs(np.linspace(-1, 1, 768))[None]
    # What lies beyond its nibbled edges is gone: as dark as a hole.
    beyond = np.zeros(art.shape, bool)
    for shade in (art > 0.70, (art < 0.16) & (gaussian_filter(np.abs(art - gaussian_filter(art, 2)), 3) < 0.004)):
        parts, _ = label(binary_opening(shade, iterations=3))
        ends = np.unique(np.concatenate([parts[:, :3].ravel(), parts[:, -3:].ravel()]))
        beyond |= np.isin(parts, ends[ends > 0]) & (side > 0.7)
    gone = gaussian_filter(beyond.astype(np.float32), 1.5)
    art = art / np.median(art) * 0.30
    art = art * (1 - gone) + 0.02 * gone
    # Broad dark places are pits.
    broad = gaussian_filter(art, 7)
    deep = np.clip((0.215 - broad) / 0.13, 0, 1)
    return np.dstack([art, np.maximum(deep, gone)])


def main():
    a, b = metal(sys.argv[1], 14, 752), metal(sys.argv[2], 30, 736)
    strip = a
    for piece in (a[::-1, ::-1], b[:, ::-1], a[:, ::-1], a):
        strip = join(strip, piece)
    # From the middle of the first to the middle of the last, which is it again.
    half = a.shape[0] // 2
    strip = strip[half : strip.shape[0] - (a.shape[0] - half)]
    strip = np.dstack([
        np.asarray(Image.fromarray(strip[..., k]).resize((768, LONG), Image.LANCZOS)) for k in range(2)])
    light, deep = np.clip(strip[..., 0], 0, 1), np.clip(strip[..., 1], 0, 1)

    fine = light - gaussian_filter(light, 12, mode=WRAP)
    height = np.clip(0.62 + 1.1 * fine - 0.55 * gaussian_filter(deep, 5, mode=WRAP), 0, 1)
    # Acid stays on some rims and in some pits, not on all.
    rng = np.random.default_rng(5)
    lot = gaussian_filter(rng.standard_normal(light.shape), 95, mode=WRAP)
    lot = np.clip((lot / lot.std() - 0.2) / 0.7, 0, 1)
    soft = gaussian_filter(deep, 5, mode=WRAP)
    rim = np.clip(np.hypot(*np.gradient(soft)) * 34 - 0.25, 0, 1) * np.clip(0.4 + 3 * fine, 0, 1)
    acid = lot * np.clip(rim + 0.35 * np.clip(soft - 0.45, 0, 1), 0, 1)
    # Steel, not bark: its fine grain is quiet, its craters are not.
    calm = gaussian_filter(light, 5, mode=WRAP)
    light = calm + (light - calm) * (0.35 + 0.35 * np.clip(soft * 2, 0, 1))
    tone = np.clip(light, 0, 0.75) ** 1.35 * (1 - 0.72 * deep)
    color = tone[..., None] * np.array([0.98, 1.0, 1.0])
    # Darkened and stained where acid sat.
    color = color * (1 - 0.45 * lot[..., None]) + lot[..., None] * np.array([0.004, 0.012, 0.003])

    def save(picture, name):
        picture = Image.fromarray((np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8))
        picture.resize(SIZE, Image.LANCZOS).save(OUT / f"adders-weep-{name}.png", optimize=True)

    save(color, "color")
    save(np.dstack([height, acid, deep]), "data")


main()
