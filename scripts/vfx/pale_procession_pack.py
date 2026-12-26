"""Make Pale Procession's paintings (ADR 0200): old bone, dead fire, walkers.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/pale_procession_pack.py BONE.png TARGET.png

BONE.png is a flat slab of weathered bone on pale gray; TARGET.png is the
infusion's own target picture, from which the hooded shapes of mist are.

The first two hold two strips side by side, one going on where the other ends:
pale-procession-color.png   the bone, sRGB, darker and grayer than painted;
                            its alpha: pits, which the shader opens at the
                            edges, the guard and the point
pale-procession-data.png    linear: R height, G the dead light in the marrow
                            line up its middle, B how near that is
pale-procession-fringe.png  noise that goes round both ways, for the fire's
                            shader: R large, G small (sRGB, as all fringes)
pale-procession-air.png     R four walkers side by side, their heads on top;
                            G noise that goes round both ways
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scrivened_steel_pack import OUT, SIZE, join, noise  # noqa: E402

WRAP = ("wrap", "nearest")
# The two walkers in TARGET.png that nothing stands before: left, top, right,
# bottom, and whether turned about; then each one's own build: how wide and how
# tall (of its cell), how far it leans, how it sways, where it begins to tear.
WALKERS = [
    (140, 322, 252, 838, 0, 0.98, 0.8, 0.06, 5, 300), (640, 296, 756, 830, 0, 0.7, 1.0, -0.05, 9, 520),
    (640, 296, 756, 830, 1, 0.84, 0.9, 0.12, 7, 390), (140, 322, 252, 838, 1, 0.62, 0.72, -0.1, 12, 240),
]


def save(page, part):
    Image.fromarray((page.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"pale-procession-{part}.png", optimize=True)


# Two strips, one after the other: what is on a long blade never comes again.
LONG = (SIZE[0], 2 * SIZE[1])
# Cuts of BONE.png (left, top, right, bottom, as shares), and how each lies:
# 1 turned left for right, 2 upside down. Only three have a slanting break.
CUTS = [
    (0.14, 0.05, 0.56, 0.27, 0), (0.13, 0.22, 0.58, 0.5, 0), (0.2, 0.64, 0.6, 0.83, 1), (0.14, 0.36, 0.5, 0.55, 2),
    (0.13, 0.45, 0.56, 0.73, 1), (0.3, 0.83, 0.54, 0.98, 0), (0.18, 0.05, 0.46, 0.26, 3), (0.24, 0.65, 0.5, 0.82, 2),
    (0.2, 0.37, 0.48, 0.54, 1), (0.13, 0.05, 0.5, 0.25, 1), (0.24, 0.24, 0.56, 0.45, 3), (0.15, 0.36, 0.46, 0.54, 0),
    (0.2, 0.65, 0.54, 0.82, 0), (0.16, 0.06, 0.4, 0.25, 2),
]


def bone(path):
    """The slab's smooth, crazed side in cuts of many sizes, going round."""
    picture = np.asarray(Image.open(path).convert("RGB"), np.float32) / 255
    h, w = picture.shape[:2]
    pieces = []
    for x0, y0, x1, y1, way in CUTS:
        cut = picture[int(y0 * h) : int(y1 * h), int(x0 * w) : int(x1 * w)]
        cut = cut[:, ::-1] if way & 1 else cut
        cut = cut[::-1] if way & 2 else cut
        rows = int(cut.shape[0] * SIZE[0] / cut.shape[1] / 1.9)
        cut = np.asarray(Image.fromarray((cut * 255).astype(np.uint8)).resize((SIZE[0], rows), Image.LANCZOS), np.float32) / 255
        # The slab's own shading would be a dark band at every seam.
        broad = gaussian_filter(np.maximum(cut.mean(2), 0.35), (40, 70), mode="nearest")
        pieces.append(np.clip(cut * (0.74 / broad)[..., None], 0, 1))
    whole = pieces[0]
    for piece in [*pieces[1:], pieces[0]]:
        whole = join(whole, piece)
    half = pieces[0].shape[0] // 2
    whole = whole[half : whole.shape[0] - (pieces[0].shape[0] - half)]
    print("rows", len(whole))
    return np.asarray(Image.fromarray((whole * 255 + 0.5).astype(np.uint8)).resize(LONG, Image.LANCZOS), np.float32) / 255


def halves(page):
    return np.hstack([page[: SIZE[1]], page[SIZE[1] :]])


def crack(at, thick, first, last, seed, least=0.06):
    """A long crack at `at` across, `thick` wide, between two shares of the
    strip (both 0: all of it): how far each place is inside it, 0 to 1."""
    w, h = LONG
    rng = np.random.default_rng(seed)
    wander = gaussian_filter1d(rng.standard_normal(h), 45, mode="wrap")
    jag = gaussian_filter1d(rng.standard_normal(h), 7, mode="wrap")
    middle = at + 0.022 * wander / wander.std() + 0.006 * jag / jag.std()
    wide = gaussian_filter1d(rng.standard_normal(h), 28, mode="wrap")
    wide = thick * np.clip(0.75 + 0.5 * wide / wide.std(), least, 2.0)
    if last > first:
        y = np.arange(h) / h
        wide = wide * np.clip(np.minimum(y - first, last - y) / 0.05, 0, 1)
    x = (np.arange(w) + 0.5) / w
    far = np.abs(x[None] - middle[:, None]) + 0.0035 * noise((h, w), (3, 4), seed + 1)
    # Where it has run out there is none, or the noise leaves a row of dots.
    return np.clip(1 - far / np.maximum(wide[:, None], 1e-4), 0, 1) * np.clip(wide[:, None] / 0.0025 - 0.4, 0, 1)


def pits(seed):
    """Pores of very different size, scattered unevenly: no net."""
    w, h = LONG
    rng = np.random.default_rng(seed)
    crowd = np.clip(0.5 + 0.7 * noise((h, w), (30, 40), seed + 1), 0.03, 1)
    page = np.zeros((h, w), np.float32)
    for _ in range(18000):
        x, y = rng.uniform(0, w), rng.uniform(0, h)
        if rng.random() > crowd[int(y), int(x)]:
            continue
        size = 3.2 + 12.0 * rng.random() ** 3.0
        # The strip is drawn out 1.9 times along the blade.
        long = size * rng.uniform(0.9, 2.2) / 1.9
        reach = int(max(size, long) * 1.4) + 2
        yy, xx = np.mgrid[int(y) - reach : int(y) + reach + 1, int(x) - reach : int(x) + reach + 1]
        ok = (xx >= 0) & (xx < w)
        turn = rng.uniform(-0.4, 0.4)
        dx, dy = xx - x, yy - y
        far = np.hypot((dx + dy * turn) / size, (dy - dx * turn) / long)
        hole = np.clip((1.05 - far) / 0.45, 0, 1) * rng.uniform(0.55, 1)
        rows, cols = yy[ok] % h, xx[ok]
        page[rows, cols] = np.maximum(page[rows, cols], hole[ok])
    return gaussian_filter(page, (0.6, 1.0))


def around(shape, sizes, seed):
    """Noise that goes round both ways, even from 0 to 1."""
    raw = np.random.default_rng(seed)
    page = sum(a * (n := gaussian_filter(raw.standard_normal(shape), s, mode="wrap")) / n.std() for s, a in sizes)
    rank = np.argsort(np.argsort(page.ravel())).reshape(shape)
    return (rank / rank.size).astype(np.float32)


def main():
    c = bone(sys.argv[1])
    light = c.mean(2)
    fine = light - gaussian_filter(light, 9, mode=WRAP)
    # One marrow line up the middle; long cracks beside it, dead.
    marrow = crack(0.5, 0.032, 0, 0, 50, 0.3)
    others = [(0.27, 0.011, 0.02, 0.2, 60), (0.71, 0.012, 0.13, 0.31, 70), (0.36, 0.008, 0.36, 0.47, 80), (0.83, 0.009, 0.4, 0.6, 90), (0.22, 0.01, 0.54, 0.7, 110), (0.66, 0.008, 0.68, 0.78, 120), (0.31, 0.012, 0.8, 0.96, 130), (0.76, 0.009, 0.85, 0.94, 140)]
    dead = np.max([crack(*o) for o in others], 0)
    ragged = np.clip(0.6 + 0.35 * noise(light.shape, (20, 14), 9), 0.35, 1)
    deep = gaussian_filter(np.clip(marrow * 1.5, 0, 1) * ragged, (1.2, 0.8), mode=WRAP)
    near = sum(gaussian_filter(deep, s, mode=WRAP) * a for s, a in [(5, 0.9), (16, 1.3), (40, 1.5)])
    height = 0.6 + 0.8 * np.clip(fine, -0.35, 0.3) - 0.45 * np.clip(marrow * 3, 0, 1) - 0.4 * np.clip(dead * 2, 0, 1)
    # Stained: dirt lies along the cracks, at the edges and in broad blots.
    blot = np.clip(0.55 + 0.26 * noise(light.shape, (32, 62), 3) + 0.12 * noise(light.shape, (6, 12), 4), 0, 1)
    x = np.abs(np.linspace(-1, 1, SIZE[0]))[None]
    by = gaussian_filter(np.clip(marrow * 3, 0, 1) + np.clip(dead * 3, 0, 1), (22, 22), mode=WRAP)
    grime = (1 - 0.5 * np.clip(by * 2.2, 0, 1)) * (1 - 0.35 * np.clip((x - 0.6) / 0.4, 0, 1))
    color = c ** 1.8 * ((0.6 + 0.4 * blot) * grime)[..., None] * np.array([0.92, 0.9, 0.74])
    color *= (1 - 0.92 * np.clip(marrow * 4, 0, 1))[..., None] * (1 - 0.88 * np.clip(dead * 3, 0, 1))[..., None]
    save(halves(np.dstack([color, pits(100)])), "color")
    save(halves(np.dstack([height, deep, near])), "data")
    save(np.dstack([around((256, 2048), [(22, 1), (10, 0.35)], 5), around((256, 2048), [(10, 1), (5, 0.4)], 6), np.zeros((256, 2048))]), "fringe")

    art = np.asarray(Image.open(sys.argv[2]).convert("RGB"), np.float32) / 255
    page = np.zeros((1024, 1024, 3), np.float32)
    y, x = np.mgrid[0:1024, 0:256].astype(np.float32)
    for k, (a, b, c_, d, turned, broad, high, lean, sway, tears) in enumerate(WALKERS):
        cut = art[b:d, a:c_, 1]
        cut = cut[:, ::-1] if turned else cut
        cut = cut - np.percentile(cut, 12, axis=1, keepdims=True).clip(0, 0.25)
        cut = np.asarray(Image.fromarray(np.clip(cut * 255 * 1.4, 0, 255).astype(np.uint8)).resize((int(224 * broad), int(940 * high)), Image.BICUBIC), np.float32) / 255
        body = np.zeros((1024, 256), np.float32)
        left = 128 - cut.shape[1] // 2
        body[40 : 40 + cut.shape[0], left : left + cut.shape[1]] = cut
        # Filled: a veil densest in its middle, its folds in it, dark only
        # under the hood, and threads for a foot.
        wide = gaussian_filter(body, (9, 7))
        on = wide > 0.3 * wide.max()
        rows = np.where(on.any(1))[0]
        whole = np.zeros_like(body)
        for row in rows:
            left, right = np.where(on[row])[0][[0, -1]]
            t = (x[row] - (left + right) / 2) / max((right - left) / 2, 1)
            whole[row] = np.clip(1.08 - t * t, 0, 1) ** 0.8
        whole = gaussian_filter(whole, (12, 7))
        folds = noise((1024, 256), (70, 5), 20 + k) * 0.6 + noise((1024, 256), (26, 9), 24 + k) * 0.5
        veil = whole * np.clip(0.76 + 0.12 * folds, 0.35, 1.1) + 0.25 * gaussian_filter(body, 4)
        top = rows[0]
        head = np.where(on[top + 110])[0].mean()
        veil *= 1 - 0.62 * np.exp(-(((x - head) / 21) ** 2) - ((y - top - 120) / 46) ** 2)
        threads = np.clip(0.5 + 0.75 * noise((1024, 256), (90, 3.6), 28 + k), 0, 1)
        low = np.clip((y - top - tears) / (380 * high), 0, 1)
        body = gaussian_filter(veil * (1 - low + low * threads) * (1 - 0.55 * low), 2)
        # Each bends its own way, and not as a stiff board.
        shift = lean * (y - 500) * 0.5 + sway * np.sin(y / 120 + k * 1.9)
        body = map_coordinates(body, [y, x + shift], order=1, mode="constant")
        body *= np.clip((np.minimum(x, 255 - x)) / 30, 0, 1) * np.clip(y / 30, 0, 1) * np.clip((1010 - y) / 160, 0, 1)
        page[:, k * 256 : (k + 1) * 256, 0] = body / max(np.percentile(body, 99.5), 0.05)
    page[..., 1] = around((1024, 1024), [(34, 1), (13, 0.6), (5, 0.25)], 30)
    save(page, "air")
    print("light", float(deep.mean()), "near", float(near.mean()))


main()
