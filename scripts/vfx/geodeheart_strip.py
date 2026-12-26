"""Make Geodeheart's blade (ADR 0200) from one painting of a split geode.

    uv run --no-project --with pillow --with numpy --with scipy --with scikit-image \
        python -I scripts/vfx/geodeheart_strip.py PAINTING.png

The painting is flat: rock, an agate rim and crystals from each side to the
middle. It is taken apart by the distance from its rim and laid along new
openings of our own shape, which narrow and close, over a sheet of the same
rock, quilted. The strip runs on without a join down the blade.

geodeheart-color.png  RGB its colour, sRGB; A how high it stands (0 the
                      bottom of the hollow, 1 the rock)
geodeheart-data.png   linear: R, G which way each facet leans (0.5: not at
                      all), across and along; B how much it is rock; A how far
                      a facet is clear crystal that may flash
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, gaussian_filter1d, map_coordinates, median_filter
from skimage.feature import peak_local_max
from skimage.measure import regionprops_table
from skimage.segmentation import watershed

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
W, H = 768, 2400
rng = np.random.default_rng(11)


def noise(size, sigma):
    n = gaussian_filter(rng.normal(size=size), sigma, mode="wrap")
    return n / n.std()


def quilt(pieces, patch=92, over=30):
    """A sheet of rock from strips of it, each patch cut in where it fits."""
    step = patch - over
    rows, cols = H // step, W // step + 2
    big = np.zeros((rows * step + over, cols * step + over, 3), np.float32)
    for j in range(rows):
        for i in range(cols):
            y, x = j * step, i * step
            best, chosen = np.inf, None
            for _ in range(60):
                src = pieces[rng.integers(len(pieces))]
                a = rng.integers(0, src.shape[0] - patch)
                b = rng.integers(0, src.shape[1] - patch + 1)
                p = src[a : a + patch, b : b + patch]
                if rng.random() < 0.5:
                    p = p[:, ::-1]
                old = big[y : y + patch, x : x + patch]
                cost = 0.0
                if j:
                    cost += ((p[:over] - old[:over]) ** 2).sum()
                if i:
                    cost += ((p[:, :over] - old[:, :over]) ** 2).sum()
                if cost < best:
                    best, chosen = cost, p
            keep = np.ones((patch, patch), np.float32)
            old = big[y : y + patch, x : x + patch]
            err = gaussian_filter(((chosen - old) ** 2).sum(2), 1)
            ramp = np.arange(patch)
            for down, use, e in ((True, j, err[:over].T), (False, i, err[:, :over])):
                if not use:
                    continue
                cost = e.copy()
                for k in range(1, patch):
                    up = np.pad(cost[k - 1], 1, constant_values=np.inf)
                    cost[k] += np.minimum(np.minimum(up[:-2], up[1:-1]), up[2:])
                at = int(np.argmin(cost[-1]))
                cut = np.zeros(patch)
                for k in range(patch - 1, -1, -1):
                    cut[k] = at
                    if k:
                        low = max(at - 1, 0)
                        at = low + int(np.argmin(cost[k - 1, low : at + 2]))
                m = np.clip((ramp[None] - cut[:, None]) / 3 + 0.5, 0, 1)
                keep *= m.T if down else m
            big[y : y + patch, x : x + patch] = old * (1 - keep[..., None]) + chosen * keep[..., None]
    sheet = big[: rows * step + over, :W]
    # Its end into its beginning.
    t = np.linspace(0, 1, over)[:, None, None]
    sheet[:over] = sheet[-over:] * (1 - t) + sheet[:over] * t
    sheet = sheet[: rows * step]
    return np.asarray(Image.fromarray((sheet * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS), np.float32) / 255


def rim_of(half):
    """Where rock ends and agate begins on each row of the left half."""
    light = gaussian_filter(half.mean(2), (5, 5))
    rim = np.array([int(np.argmax(row[50:] > 0.43)) + 50 for row in light], float)
    return gaussian_filter1d(median_filter(rim, 81, mode="wrap"), 20, mode="wrap")


JOIN = 170


def join(a, b):
    """`b` under `a`, over JOIN rows, along the path of least difference."""
    end, start = a[-JOIN:], b[:JOIN]
    cost = gaussian_filter(np.abs(end - start).sum(2), 1.5)
    for x in range(1, cost.shape[1]):
        above = np.pad(cost[:, x - 1], 1, constant_values=np.inf)
        cost[:, x] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    y = int(np.argmin(cost[12:-12, -1])) + 12
    path = np.zeros(cost.shape[1])
    for x in range(cost.shape[1] - 1, -1, -1):
        path[x] = y
        if x:
            low = max(y - 1, 0)
            y = low + int(np.argmin(cost[low : y + 2, x - 1]))
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 8 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    strip = join(join(piece, piece[:, ::-1]), piece)
    cut = piece.shape[0] // 2
    strip = strip[cut : strip.shape[0] - (piece.shape[0] - cut)]
    art = np.asarray(Image.fromarray((strip * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS), np.float32) / 255
    halves = [art, art[:, ::-1]]
    rims = [rim_of(h) for h in halves]
    print("rims", [(round(r.min()), round(r.mean()), round(r.max())) for r in rims])
    thin = [int(np.percentile(r, 5)) - 6 for r in rims]
    rock = quilt([h[:, 6:t] for h, t in zip(halves, thin)], patch=min(92, min(thin) - 10), over=26)

    # Where our opening's two rims run: it narrows, and once it closes.
    y = np.arange(H, dtype=np.float32)
    knots = np.array([0, 200, 520, 900, 1230, 1420, 1560, 1850, 2120, 2400.0])
    half = np.interp(y, knots, np.array([150, 250, 282, 240, 95, -75, 60, 245, 235, 150.0]))
    half = gaussian_filter1d(half, 60, mode="wrap") + 5 * gaussian_filter1d(rng.normal(size=H), 14, mode="wrap") * 14**0.5
    middle = W / 2 + 26 * np.sin(y / H * 2 * np.pi * 2 + 1.0)
    x = np.arange(W, dtype=np.float32)[None]
    # Each half of the painting pushed in or out by row, never bent otherwise.
    looks, deep = [], []
    for look, rim, way in ((halves[0], rims[0], 1), (halves[1], rims[1], -1)):
        place = x if way > 0 else W - 1 - x
        edge = (middle if way > 0 else W - 1 - middle) - half
        d = place - edge[:, None]
        cols = np.clip(d + rim[:, None], 0, W - 1)
        rows = np.repeat(y[:, None], W, 1)
        looks.append(np.dstack([map_coordinates(look[..., c], [rows, cols], order=1, mode="nearest") for c in range(3)]))
        deep.append(d)
    # They meet in the middle on a crooked line.
    crooked = 26 * noise((H, W), 20)
    meet = np.clip((x - middle[:, None] + crooked) / 5 + 0.5, 0, 1)[..., None]
    laid = looks[0] * (1 - meet) + looks[1] * meet
    pad = 400
    inside = np.minimum(*deep) > 0
    wrap = np.vstack([inside[-pad:], inside, inside[:pad]])
    d = distance_transform_edt(wrap) - distance_transform_edt(~wrap)
    d = gaussian_filter(d.astype(np.float32), 2.0)[pad:-pad]
    stone = np.clip((-d - 14) / 10, 0, 1)[..., None]
    # The rock in lumps, stained.
    lump = 0.6 * noise((H, W), 55) + 0.4 * noise((H, W), 22)
    stain = noise((H, W), 70)[..., None] * np.array([0.035, 0.018, -0.01])
    color = laid * (1 - stone) + rock * (0.86 + 0.13 * lump[..., None] + stain) * stone

    # Rock and agate to the rim's inner end (about 62 px in), then crystal.
    rocky = 1 - np.clip((d - 50) / 14, 0, 1)
    # Facets: patches of even tone.
    grey = gaussian_filter(color, (1.6, 1.6, 0))
    slope = np.sqrt(sum(np.gradient(grey[..., c], axis=a) ** 2 for c in range(3) for a in (0, 1)))
    slope = gaussian_filter(slope, 1.2)
    marks = np.zeros((H, W), np.int32)
    seeds = peak_local_max(-slope, min_distance=12, exclude_border=False)
    marks[tuple(seeds.T)] = np.arange(1, len(seeds) + 1)
    facets = watershed(slope, marks, compactness=0.0004)
    tone = regionprops_table(facets, intensity_image=grey.mean(2), properties=("label", "mean_intensity", "area", "centroid"))
    n = facets.max() + 1
    lean, turn = np.zeros(n), rng.uniform(0, 2 * np.pi, n)
    lean[1:] = rng.uniform(0.12, 0.8, n - 1)
    bright = np.zeros(n)
    bright[tone["label"]] = tone["mean_intensity"]
    nx, ny = (lean * np.cos(turn))[facets], (lean * np.sin(turn))[facets]
    print(len(seeds), "facets")
    crystal = 1 - rocky
    data = np.zeros((H, W, 4), np.float32)
    for k, v in enumerate((nx, ny)):
        data[..., k] = 0.5 + 0.5 * gaussian_filter(v * crystal, 0.8)
    data[..., 2] = rocky
    data[..., 3] = gaussian_filter(rng.uniform(0, 1, n)[facets], 0.6) * crystal

    light = color.mean(2)
    fine = light - gaussian_filter(light, 12, mode=("wrap", "nearest"))
    # Down from the rim in steps; the middle lies deepest.
    fall = np.interp(d, [-9, 0, 18, 44, 60, 110, 190, 270], [1.0, 0.95, 0.86, 0.74, 0.55, 0.36, 0.14, 0.0])
    tip = gaussian_filter((bright[facets] - 0.25) * 0.35 + (lean[facets] - 0.4) * 0.12, 1.5) * crystal
    fall = fall + stone[..., 0] * (0.06 * lump - 0.08)
    height = np.clip(fall + tip + fine * (0.2 + 0.5 * stone[..., 0]) - 0.04, 0, 1)
    rgba = np.dstack([color, height])
    Image.fromarray((rgba.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "geodeheart-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "geodeheart-data.png", optimize=True)


main()
