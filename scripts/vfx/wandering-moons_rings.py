"""Make the rings round Wandering Moons (ADR 0200): dust and rubble as they lie
in half a round of a ring, and put them under the moons.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/wandering-moons_rings.py [PREVIEW.png]

wandering-moons-air.png  2048 x 1024. Above: the four moons, as
wandering-moons_moons.py made them. Below, 2048 x 512: across half a round (it
goes round, inside a margin of 16 pixels), down from the ring's inner edge to
its outer; R, G which way a grain's face looks, B haze of the finest dust,
alpha the grains and stones themselves.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/wandering-moons-air.png"
WIDE, TALL, MARGIN = 2016, 512, 16


def noise(rng, down, across):
    n = gaussian_filter(rng.normal(size=(TALL, WIDE)), (down, across), mode=("reflect", "wrap"))
    return n / n.std()


def main():
    rng = np.random.default_rng(21)
    # Where matter gathers: drawn out along the road, and wakes leaning over it.
    y, x = np.mgrid[0:TALL, 0:WIDE].astype(np.float64)
    lean = lambda f, k: map_coordinates(f, [y, x + k * y], order=1, mode="grid-wrap")
    long = noise(rng, 7, 150) + 0.8 * noise(rng, 3, 90) + 0.5 * noise(rng, 1.3, 40)
    wakes = lean(noise(rng, 26, 26), 2.0) + 0.7 * lean(noise(rng, 11, 12), 2.0) + 0.45 * lean(noise(rng, 4, 5), 1.6)
    gather = long / long.std() * 0.38 + wakes / wakes.std() * 0.85
    haze = np.clip(0.47 + 0.17 * gather + 0.075 * noise(rng, 0.9, 1.1) + 0.05 * noise(rng, 2.2, 3.0), 0, 1)
    likely = np.exp(1.15 * gather)
    likely /= likely.sum()
    height, cover = np.zeros((TALL, WIDE)), np.zeros((TALL, WIDE))
    turn = [np.zeros((TALL, WIDE)), np.zeros((TALL, WIDE))]
    spots = rng.choice(TALL * WIDE, 42000, p=likely.ravel())
    size = np.sort(0.9 + 0.75 * rng.pareto(2.5, spots.size)).clip(0, 15)
    for spot, r in zip(spots, size):
        cy, cx = divmod(int(spot), WIDE)
        if cy < r * 1.5 or cy > TALL - r * 1.5:
            continue
        n = int(r * 1.5) + 2
        ys, xs = np.arange(cy - n, cy + n + 1), np.arange(cx - n, cx + n + 1) % WIDE
        ys = ys.clip(0, TALL - 1)
        v, u = np.mgrid[-n : n + 1, -n : n + 1] / r
        # Broken along a few faces, each looking its own way.
        sides = rng.integers(5, 8)
        a = (np.arange(sides) + rng.uniform(-0.35, 0.35, sides)) / sides * 2 * np.pi
        far = rng.uniform(0.62, 1.0, sides)
        away = np.stack([far[j] - u * np.cos(a[j]) - v * np.sin(a[j]) for j in range(sides)])
        deep, first = away.min(0), away.argmin(0)
        flat = deep > rng.uniform(0.25, 0.5)
        tilt = rng.uniform(-0.35, 0.35, 2)
        nx = np.where(flat, tilt[0], 0.72 * np.cos(a)[first])
        ny = np.where(flat, tilt[1], 0.72 * np.sin(a)[first])
        if r > 4:
            nx, ny = nx + 0.22 * gaussian_filter(rng.normal(size=nx.shape), 1.0), ny + 0.22 * gaussian_filter(rng.normal(size=nx.shape), 1.0)
        c = np.clip(deep * r + 0.5, 0, 1) * min(1.0, 0.45 + r / 4)
        at = np.ix_(ys, xs)
        for k, new in ((0, nx), (1, ny)):
            turn[k][at] = turn[k][at] * (1 - c) + new * c
        cover[at] = np.maximum(cover[at] * (1 - c) + c, cover[at])
    print("grains cover", cover.mean(), "haze", haze.mean())
    part = np.dstack([turn[0] * 0.5 + 0.5, turn[1] * 0.5 + 0.5, haze, cover]).clip(0, 1)
    part = np.concatenate([part[:, -MARGIN:], part, part[:, :MARGIN]], 1)
    rgb = part[..., :3]
    part[..., :3] = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-6) ** (1 / 2.4) - 0.055)
    part = (part * 255 + 0.5).astype(np.uint8)
    moons = np.asarray(Image.open(OUT).convert("RGBA"))[:512]
    Image.fromarray(np.vstack([moons, part])).save(OUT, optimize=True)
    if len(sys.argv) > 1:
        Image.fromarray(np.vstack([part[..., 2], part[..., 3], part[..., 0]])).save(sys.argv[1])


main()
