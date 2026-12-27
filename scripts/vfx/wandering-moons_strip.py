"""Make Wandering Moons' blade and its haze (ADR 0200), from numbers alone.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/wandering-moons_strip.py

Old silver struck by some 1500 stones: many pits, few great craters, in
swarms, the later ones breaking the earlier, no rim whole. One low light from
one side is worked out here for every texel, with the shadows it throws: the
wall that faces it is bright, the floor behind the near wall black.

wandering-moons-color.png   RGB tarnish, sRGB
wandering-moons-data.png    linear: R height, G how much of the low light
                            falls here (0.5: as on flat metal), B how bare the
                            silver is, A how open to the sky
wandering-moons-fringe.png  256 x 256, goes round both ways: a soft haze
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
W, H = 768, 2400
WRAP = ("wrap", "nearest")
# Where the light comes from: across, along, and how steeply it falls.
FROM = np.array([0.80, 0.60])
STEEP = 0.42


def even(a):
    return (a - a.mean()) / a.std()


def noise(rng, tall, wide, octaves=1, fall=0.6, mode=WRAP, shape=(H, W)):
    total = np.zeros(shape)
    for k in range(octaves):
        total += even(gaussian_filter(rng.normal(size=shape), (tall / 2**k, wide / 2**k), mode=mode)) * fall**k
    return even(total)


def struck(rng, ground):
    """Craters in `ground` (in texels), one after the other."""
    swarm = noise(rng, 110, 90)
    count = 0
    # Great ones first, as a rule: they are older.
    sizes = np.sort(3.0 * (1 - rng.random(1900) * (1 - (3.0 / 74) ** 1.75)) ** (-1 / 1.75))[::-1]
    sizes = sizes[np.argsort(-np.log(sizes) + rng.normal(0, 0.8, sizes.size))]
    for r in sizes:
        x, y = rng.uniform(-10, W + 10), rng.uniform(0, H)
        if r < 30 and swarm[int(y) % H, int(np.clip(x, 0, W - 1))] < rng.normal(-0.1, 0.6):
            continue
        n = int(r * 2.1) + 3
        ys, xs = np.arange(int(y) - n, int(y) + n + 1), np.arange(int(x) - n, int(x) + n + 1)
        xs = xs[(xs >= 0) & (xs < W)]
        if not xs.size:
            continue
        dy, dx = (ys - y)[:, None], (xs - x)[None]
        way = np.arctan2(dy, dx)
        p = rng.uniform(0, 6.28, 5)
        # Never quite round, and its rim broken in places.
        out = 1 + 0.07 * np.sin(2 * way + p[0]) + 0.05 * np.sin(3 * way + p[1]) + 0.035 * np.sin(7 * way + p[2])
        d = np.hypot(dy, dx) / (r * out)
        rim = np.clip(0.45 + 0.6 * np.sin(way + p[3]) + 0.4 * np.sin(3 * way + p[4]), 0, 1)
        deep = 0.46 * r * (r / 12) ** -0.22 * rng.uniform(0.35, 1.0)
        at = np.ix_(ys % H, xs)
        was = ground[at]
        level = was[d < 1.1].mean() if (d < 1.1).any() else 0.0
        inside = np.clip((1.08 - d) / 0.12, 0, 1)
        bowl = -deep * np.clip(1 - np.minimum(d, 1) ** 2.6, 0, 1)
        wall = deep * 0.20 * rim * np.exp(-np.abs(d - 1) / 0.16)
        ground[at] = was * (1 - 0.85 * inside) + 0.85 * inside * level + bowl + wall
        count += 1
    return count


def low_light(h):
    """How much of it falls on each texel, 1 on flat metal; soft-edged shade."""
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2
    gx = np.gradient(h, axis=1)
    falls = (STEEP - gx * FROM[0] - gy * FROM[1]) / np.sqrt(1 + gx**2 + gy**2) / STEEP
    yy, xx = np.mgrid[:H, :W].astype(np.float32)
    shade = np.full(h.shape, -1e9)
    for s in np.concatenate([np.arange(1, 12, 1.0), np.arange(12, 110, 2.5)]):
        there = map_coordinates(h, [yy + FROM[1] * s, np.clip(xx + FROM[0] * s, 0, W - 1)], order=1, mode="grid-wrap")
        shade = np.maximum(shade, there - h - s * STEEP)
    return np.clip(falls, 0, 2.4) * np.clip(0.5 - shade / 1.3, 0, 1)


def main():
    rng = np.random.default_rng(41)
    ground = 1.1 * noise(rng, 70, 40, 3)
    count = struck(rng, ground)
    # Eaten in patches, drawn along the blade in others.
    eaten = np.clip(noise(rng, 90, 60, 3) * 0.8 + 0.1, 0, 1)
    ground += eaten * 0.75 * noise(rng, 2.2, 2.2, 2) + 0.28 * noise(rng, 0.9, 0.9)
    ground += (1 - eaten) * 0.22 * noise(rng, 26, 0.8)
    ground = gaussian_filter(ground, 0.6, mode=WRAP)
    light = low_light(ground)
    hollow = ground - gaussian_filter(ground, 26, mode=WRAP)
    sky = np.clip(1 + np.minimum(hollow, 0) / 14, 0.12, 1)
    x = np.abs(np.arange(W) - W / 2) / (W / 2)
    worn = np.clip((x - 0.90 + 0.03 * noise(rng, 14, 6)) / 0.05, 0, 1)
    bare = np.clip(0.42 + 0.26 * noise(rng, 60, 26, 5) + 0.03 * hollow + 0.6 * worn - 0.3 * (1 - sky), 0, 1)
    gray = 0.30 + 0.40 * bare + 0.03 * noise(rng, 1.2, 1.2) + 0.02 * noise(rng, 40, 1.0)
    stain = np.clip(noise(rng, 34, 24, 4) - 1.25, 0, 1)[..., None] * 0.5
    art = gray[..., None] * np.array([0.97, 1.0, 1.05])
    art = art * (1 - stain) + stain * gray[..., None] * np.array([0.86, 0.72, 0.58])
    height = np.clip(0.66 + ground / 90, 0, 1)
    data = np.dstack([height, light / 2, bare, sky])
    Image.fromarray((art.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "wandering-moons-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "wandering-moons-data.png", optimize=True)
    print(count, "craters", [round(float(data[..., k].mean()), 3) for k in range(4)])
    n = (256, 256)
    haze = [np.clip(0.5 + 0.22 * noise(rng, a, a, 4, 0.6, "wrap", n), 0, 1) for a in (34, 34, 20)]
    haze = np.dstack(haze)
    haze = np.where(haze <= 0.0031308, haze * 12.92, 1.055 * np.maximum(haze, 1e-6) ** (1 / 2.4) - 0.055)
    Image.fromarray((haze * 255 + 0.5).astype(np.uint8)).save(OUT / "wandering-moons-fringe.png", optimize=True)


main()
