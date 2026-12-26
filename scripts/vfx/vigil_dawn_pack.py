"""Make Vigil Dawn's paintings (ADR 0200): scorched gilding with light under it.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/vigil_dawn_pack.py GILDING.png

GILDING.png is a flat piece of old gold leaf, cracked, light in its cracks.

vigil-dawn-color.png   the leaf, sRGB, its cracks filled in dark
vigil-dawn-data.png    linear: R how high the leaf stands, G the light in the
                       cracks, B how near a crack is (what lies there is lit)
vigil-dawn-fringe.png  torn leaf standing off an edge, on black; bottom row the
                       edge; its lit rim is the brightest in it
vigil-dawn-air.png     over: 4 x 2 loose scraps of leaf on black; under: 4 rays,
                       from their root (left) out: R the ray, G the dust in it
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scrivened_steel_pack import OUT, SIZE, noise, strip  # noqa: E402

WRAP = ("wrap", "nearest")


def save(page, part):
    Image.fromarray((page.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"vigil-dawn-{part}.png", optimize=True)


def grey(c):
    return c @ np.array([0.3, 0.55, 0.15], np.float32)


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    piece = piece[:, int(0.045 * piece.shape[1]) : int(0.955 * piece.shape[1])]
    # Its foot is darker than its head, which would show where they meet.
    rows = np.median(grey(piece), 1)
    rows = gaussian_filter(rows, 70, mode="nearest")
    c = strip(np.clip(piece * ((rows.mean() / rows) ** 0.8)[:, None, None], 0, 1))
    # Its broad scorched blots, seen again and again along a long blade, calmer.
    broad = gaussian_filter(np.minimum(grey(c), 0.6), 55, mode=WRAP)
    c = c * np.clip((broad.mean() / broad) ** 0.55, 0.7, 1.6)[..., None] * (1 - (grey(c) > 0.78))[..., None] + c * (grey(c) > 0.78)[..., None]
    c = c.clip(0, 1)
    light = grey(c)
    # What burns: white, or amber purer than the leaf ever is.
    hot = np.clip((light - 0.8) / 0.16, 0, 1)
    pure = np.clip((c[..., 0] - c[..., 2] - 0.62) / 0.25, 0, 1) * np.clip((c[..., 0] - 0.78) / 0.15, 0, 1)
    hot = np.maximum(hot, 0.55 * pure)
    # Crumpled leaf shines too, but no light is near it.
    near_big = gaussian_filter((hot > 0.5).astype(np.float32), 5, mode=WRAP)
    hot *= np.clip(near_big * 5 - 0.35, 0, 1)
    glow = np.clip(gaussian_filter(hot, 0.8, mode=WRAP), 0, 1)
    around = sum(gaussian_filter(hot, s, mode=WRAP) * a for s, a in [(6, 1.2), (16, 1.3), (38, 1.4)])
    around = np.clip(around * 1.5, 0, 1)
    # The leaf alone: the light the painter put on it, taken off again.
    leaf = c * (1 - np.clip(glow * 1.3, 0, 1))[..., None]
    leaf = leaf / (1 + 0.8 * around[..., None])
    fine = light - gaussian_filter(light, 9, mode=WRAP)
    height = np.clip(0.55 + 0.75 * np.clip(fine, -0.4, 0.4) * (1 - glow) - 0.5 * gaussian_filter(glow, 1.5, mode=WRAP) + 0.25 * np.clip(around - glow, 0, 1), 0, 1)
    save(leaf, "color")
    save(np.dstack([height, glow, around]), "data")
    fringe(leaf, glow)
    air(leaf, glow)
    print("light", float(glow.mean()), "near", float(around.mean()))


def cloth(leaf, glow, shape, seed):
    """Leaf of `shape`, cut from where the painting has the least light."""
    rng = np.random.default_rng(seed)
    h, w = shape[0] // 2, shape[1] // 2
    best = None
    for _ in range(300):
        y, x = rng.integers(0, leaf.shape[0] - h), rng.integers(0, leaf.shape[1] - w)
        lit = glow[y : y + h, x : x + w].mean() + 0.05 * rng.random()
        if best is None or lit < best[0]:
            best = lit, y, x
    _, y, x = best
    cut = Image.fromarray((leaf[y : y + h, x : x + w].clip(0, 1) * 255).astype(np.uint8))
    return np.asarray(cut.resize(shape[::-1], Image.LANCZOS), np.float32) / 255 * 1.5


def folds(shape, size, seed):
    """Light on crumpled leaf: flat faces with sharp creases between."""
    a = np.abs(noise(shape, size, seed)) + 0.6 * np.abs(noise(shape, size * 0.45, seed + 1))
    slope = np.gradient(a, axis=0) * 0.8 + np.gradient(a, axis=1) * 0.6
    slope = slope / (slope.std() + 1e-6)
    return np.clip(0.8 + 0.36 * slope, 0.15, 2.0)


def burnt(shape, seed):
    """The rim of a torn `shape` as it burns: how much is ember, how much soot."""
    inner = distance_transform_edt(shape > 0.5)
    where = np.clip(0.65 + 0.7 * noise(shape.shape, 16, seed), 0, 1.4)
    return np.exp(-(inner / 3.6) ** 2) * where, np.exp(-inner / 9.0) * np.clip(where + 0.2, 0, 1)


def fringe(leaf, glow):
    w, h = 2048, 256
    x = np.arange(w)
    round_ = lambda size, seed: noise((w, 8), (size, 3), seed)[:, 4]
    tall = 0.12 + 0.6 * np.clip(round_(38, 1), 0, 3) + 0.14 * np.clip(round_(11, 2), -0.6, 3)
    # Torn: each scrap has one steep side.
    y = np.arange(h)[::-1, None] / h
    lean = (x[None] + (y * 46 * np.clip(round_(150, 3) * 2, -1, 1)[None]).astype(int)) % w
    top = np.clip(tall, 0.03, 0.88)[lean]
    rag = noise((w, h), (3, 5), 4).T * 0.02 + noise((w, h), (9, 12), 5).T * 0.035
    shape = np.clip((top + rag - y) * h / 2, 0, 1) * (y < 0.95)
    gold = np.zeros((h, w, 3), np.float32)
    for k in range(8):
        cut = cloth(leaf, glow, (h, 256), 100 + k)
        gold[:, k * 256 : (k + 1) * 256] = cut if k % 2 == 0 else cut[:, ::-1]
    for k in range(8):
        a = (k * 256) % w
        band = [(a + j) % w for j in range(-14, 14)]
        for i, col in enumerate(band[:14]):
            t = (i + 1) / 29
            gold[:, col] = gold[:, col] * (1 - t) + gold[:, band[27 - i]] * t
    ember, soot = burnt(shape, 9)
    c = gold * folds((h, w), 20, 7)[..., None] * 0.95 * (1 - 0.75 * soot)[..., None] + 0.03
    c = c * (1 - ember.clip(0, 1))[..., None] + ember[..., None] * np.array([1.0, 0.8, 0.42])
    save(c * shape[..., None], "fringe")


def air(leaf, glow):
    page = np.zeros((1024, 1024, 3), np.float32)
    n = 256
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    for k in range(8):
        rng = np.random.default_rng(300 + k)
        turn = rng.uniform(0, np.pi)
        u = (x - 128) * np.cos(turn) + (y - 128) * np.sin(turn)
        v = -(x - 128) * np.sin(turn) + (y - 128) * np.cos(turn)
        long, wide = rng.uniform(78, 98), rng.uniform(34, 62)
        v = v + rng.uniform(-22, 22) * (u / 90) ** 2
        # A torn sheet: straight sides, bites out of them.
        d = np.maximum(np.abs(u) - long * (1 + 0.25 * v / 60), np.abs(v) - wide * (1 - 0.45 * u / 100))
        d = d + 9 * np.abs(noise((n, n), 14, 310 + k)) + 5 * np.abs(noise((n, n), 5, 320 + k)) + 1.2 * noise((n, n), 1.6, 330 + k)
        shape = np.clip(0.5 - d / 1.6, 0, 1)
        ember, soot = burnt(shape, 340 + k)
        c = cloth(leaf, glow, (n, n), 350 + k) * folds((n, n), 24, 360 + 2 * k)[..., None] * 1.05
        c = c * (1 - 0.8 * soot)[..., None] + 0.03
        c = c * (1 - ember.clip(0, 1))[..., None] + ember[..., None] * np.array([1.0, 0.72, 0.3])
        a, b = (k // 4) * n, (k % 4) * n
        page[a : a + n, b : b + n] = c * shape[..., None]
    # Rays, 1024 long and 128 high each: shafts within a shaft, no two as
    # bright, that wear out unevenly.
    for k in range(4):
        rng = np.random.default_rng(400 + k)
        t = np.linspace(0, 1, 1024)[None]
        s = np.linspace(-1, 1, 128)[:, None]
        spread = 0.45 + 0.55 * t
        across = s / spread
        base = 512 + across.repeat(1024, 1) if across.shape[1] == 1 else 512 + across * 470
        line = gaussian_filter(rng.standard_normal(1024), 46)
        thin = gaussian_filter(rng.standard_normal(1024), 15)
        line = line / line.std() + 0.35 * thin / thin.std()
        shafts = np.interp(base.ravel(), np.arange(1024), line).reshape(base.shape)
        ray = np.clip(0.5 + 0.42 * shafts, 0, 1.5) * np.clip(1 - np.abs(across), 0, 1) ** 0.8
        mist = np.clip(0.72 + 0.26 * noise((128, 1024), (13, 34), 410 + k), 0.1, 1.4)
        ray = gaussian_filter(ray, (1.2, 3)) * mist * (1 - t) ** 1.25 * np.clip(t / 0.03, 0, 1)
        ray *= np.clip((1 - np.abs(s)) / 0.12, 0, 1)
        specks = np.clip(noise((128, 1024), 1.0, 420 + k) - 2.9, 0, 1) * 2
        top = 512 + 128 * k
        page[top : top + 128] = np.dstack([ray * 0.9, gaussian_filter(specks, 0.6) * 1.5 * np.clip(ray * 3, 0, 1), ray * 0])
    save(page, "air")


main()
