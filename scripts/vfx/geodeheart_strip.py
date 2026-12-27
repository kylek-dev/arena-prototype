"""Make Geodeheart's blade (ADR 0200) from one painting of a split geode.

    uv run --no-project --with pillow --with numpy --with scipy \
        python -I scripts/vfx/geodeheart_strip.py PAINTING.png

The painting is flat: rock, an agate rim and crystals from each side to the
middle. Only its rock is used: a crust of it, quilted, that has come off the
steel in places, broken open on a deep hollow of our own shape, with agate of
our own colors round it, lined with crystals (geodeheart_hollow.py).

geodeheart-color.png  RGB its colour, sRGB; A how high it stands (0 the
                      bottom of the hollow, 1 the rock)
geodeheart-data.png   linear: R, G which way each facet looks (0.5: straight
                      out), across and along; B how much it is rock; A each
                      facet's own number; on rock: bare steel
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, gaussian_filter1d, median_filter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from geodeheart_hollow import DEPTH, lining, stone  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
# Worked at this size, saved at that: one strip is as long as a greatsword.
W, H = 768, 4916
SIZE = (640, 4096)
# How wide the agate is.
AGATE = 40.0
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


def bands(d, light):
    """Agate by how far in from the rock: many lines, each its own stone."""
    gray, cream, ochre, brown, slate, white = (np.array(c) / 255 for c in (
        (122, 124, 126), (206, 196, 172), (146, 116, 76), (82, 64, 49), (66, 70, 76), (222, 219, 210)))
    lines = [(0, brown), (6, cream), (13, slate), (20, gray), (30, white), (36, ochre), (44, brown), (49, cream), (58, gray), (67, slate)]
    # A short ramp from each to the next, so that a line stays a line.
    at = np.array([v for a, _ in lines for v in (a, a + 1.6)][1:] + [130.0])
    tone = np.array([c for _, c in lines for _ in (0, 1)])
    color = np.dstack([np.interp(d, at, tone[:, c]) for c in range(3)])
    # Old and dusty: its lines are quiet.
    color = 0.62 * color + 0.38 * gaussian_filter(color, (7, 7, 0)) * np.array([0.86, 0.86, 0.88])
    return color * (0.68 + 0.9 * (light - gaussian_filter(light, 9)))[..., None]


def teeth(rng_, amount):
    """The jagged line where agate ends and the first crystals stand."""
    y, out = 0, []
    while y < H:
        out += [(y, rng_.uniform(-0.2, 0.2) * amount), (y + rng_.uniform(5, 11), rng_.uniform(0.5, 1.4) * amount)]
        y += rng_.uniform(13, 30)
    out = np.array(out + [(H, out[0][1])])
    return np.interp(np.arange(H), out[:, 0], out[:, 1])


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    n_ = -(-H // piece.shape[0]) + 1
    strip = piece
    for k in range(1, n_):
        strip = join(strip, piece[:, ::-1] if k % 2 else piece)
    art = strip[:H]
    halves = [art, art[:, ::-1]]
    rims = [rim_of(h) for h in halves]
    # One half is moved along, or the same crystals would stand side by side in
    # level rows. Its seam falls where the steel is bare.
    halves[1], rims[1] = (np.roll(v, int(0.9 * H), axis=0) for v in (halves[1], rims[1]))
    print("rims", [(round(r.min()), round(r.mean()), round(r.max())) for r in rims])
    thin = [int(np.percentile(r, 5)) - 6 for r in rims]
    rock = quilt([h[:, 6:t] for h, t in zip(halves, thin)], patch=min(92, min(thin) - 10), over=26)

    # The openings, from the guard up: one great hollow, a vein that wanders
    # off from it, a small one to the side, and a last vein.
    y = np.arange(H, dtype=np.float32)
    knots = np.array([0, 0.05, 0.09, 0.14, 0.21, 0.27, 0.32, 0.36, 0.385, 0.42, 0.50, 0.555, 0.585, 0.615, 0.65, 0.68, 0.72, 0.76, 0.80, 1.0]) * H
    width = np.array([-90, -40, 190, 320, 345, 310, 280, 190, 60, 20, 18, 130, 262, 312, 250, 96, 16, 10, -80, -90.0])
    middle = np.interp(y, np.array([0, 0.1, 0.2, 0.3, 0.37, 0.42, 0.47, 0.52, 0.57, 0.615, 0.67, 0.72, 0.77, 1.0]) * H,
                       W / 2 + np.array([0, -40, -14, 34, 70, 20, -70, -20, 90, 120, 60, -20, 30, 0.0]))
    width, middle = gaussian_filter1d(width, 1), gaussian_filter1d(middle, 22, mode="wrap")
    half = gaussian_filter1d(np.interp(y, knots, width), 26, mode="wrap")
    # Its agate is thinner where it is small.
    wide = (AGATE * np.clip(0.34 + half / 330, 0.34, 1.0))[:, None]
    x = np.arange(W, dtype=np.float32)[None]
    rows = np.repeat(y[:, None], W, 1)
    # Broken, not cut: each side has its own notches.
    deep, smooth = [], []
    for way in (1, -1):
        rough = sum(a * gaussian_filter1d(rng.normal(size=H), s_, mode="wrap") * s_**0.5 * 1.9 for a, s_ in ((17, 60), (9, 17), (3, 4)))
        place = x if way > 0 else W - 1 - x
        edge = (middle if way > 0 else W - 1 - middle) - half
        smooth.append(place - edge[:, None])
        deep.append(smooth[-1] + (rough * np.clip(half / 120, 0.3, 1))[:, None])
    pad = 400
    inside = np.minimum(*deep) > 0
    wrap = np.vstack([inside[-pad:], inside, inside[:pad]])
    d = distance_transform_edt(wrap) - distance_transform_edt(~wrap)
    d = gaussian_filter(d.astype(np.float32), 1.5)[pad:-pad]
    crooked = 26 * noise((H, W), 20)
    meet = np.clip((x - middle[:, None] + crooked) / 5 + 0.5, 0, 1)[..., None]
    start = np.where(meet[..., 0] > 0.5, wide + teeth(rng, 15)[:, None], wide + teeth(rng, 15)[:, None])
    high, ways, facet, up, whose = lining(d, start, np.random.default_rng(4))
    laid = stone(high, up, whose, facet)
    grain = 0.5 + 0.035 * noise((H, W), 1.2) + 0.03 * noise((H, W), 5)
    banded = bands(d * AGATE / wide + 5 * noise((H, W), 34) + 1.6 * noise((H, W), 9), grain)
    into = np.clip((d - start) / 3 + 0.5, 0, 1)[..., None]
    laid = banded * (1 - into) + laid * into
    # A dark seam under their feet.
    laid *= (1 - 0.6 * np.exp(-(((d - start) / 3.5) ** 2)))[..., None]
    crusty = np.clip((-d - 2) / 6, 0, 1)[..., None]
    lump = 0.6 * noise((H, W), 55) + 0.4 * noise((H, W), 22)
    stain = noise((H, W), 70)[..., None] * np.array([0.03, 0.018, -0.008])
    crusted = rock * (0.86 + 0.15 * lump[..., None] + stain)

    # The crust has come off along the edges and toward the point: bare, worn
    # steel (the sheet of Whetstone Gleam, darkened).
    f = y[:, None] / H
    side = np.abs(x - W / 2) / (W / 2)
    point = np.interp(f, [0, 0.03, 0.31, 0.38, 0.49, 0.55, 0.59, 0.68, 0.76, 0.84, 0.97, 1.0], [0.0, -0.8, -0.5, 0.75, 1.0, 0.1, -0.5, -0.2, 0.7, 1.9, 1.9, 0.0])
    off = 0.62 * noise((H, W), (90, 60)) + 0.34 * noise((H, W), 24) + 0.16 * noise((H, W), 7) + 0.05 * noise((H, W), 2) + 2.5 * (side - 0.66) + 0.45 * (x < W / 2) + point
    off = np.minimum(off, (-d - 26) / 16)
    steel = np.clip(off / 0.05 + 0.5, 0, 1)
    crust = distance_transform_edt(steel > 0.5)
    sheet = np.asarray(Image.open(OUT / "whetstone-gleam-color.png").convert("RGB"), np.float32) / 255
    sheet = np.vstack([sheet, sheet, sheet[:, ::-1]])[:H]
    worn = np.clip(0.5 + 0.5 * noise((H, W), (40, 26)), 0, 1)[..., None]
    rust = np.exp(-crust / 26.0)[..., None] * (0.4 + 0.6 * worn)
    metal = sheet * (0.60 + 0.25 * worn) * (1 - rust * np.array([0.42, 0.50, 0.54])) * (1 - 0.62 * np.exp(-crust / 7.0))[..., None]
    lip = np.exp(-distance_transform_edt(steel < 0.5) / 7.0)[..., None]
    crusted = crusted * (1 + 0.28 * lip)
    crusted = crusted * (1 - steel[..., None]) + metal * steel[..., None]
    color = laid * (1 - crusty) + crusted * crusty

    # Rock and agate to the jagged line, then crystal.
    rocky = 1 - np.clip((d - start) / 5 + 0.5, 0, 1)
    crystal = 1 - rocky
    data = np.zeros((H, W, 4), np.float32)
    for k in (0, 1):
        data[..., k] = 0.5 + 0.5 * ways[..., k] * crystal
    data[..., 2] = rocky
    data[..., 3] = facet * crystal + steel * crusty[..., 0] * rocky

    light = color.mean(2)
    fine = light - gaussian_filter(light, 12, mode=("wrap", "nearest"))
    # The agate slopes down to the first crystals, a thick worn lip. All in
    # texels, 0 the crust's own height.
    bare = steel * crusty[..., 0]
    lip_ = -34 * np.clip(d / wide, 0, 1) ** 1.6 - 1.5 * np.clip(-d / 9, 0, 1) + 15 * np.exp(-(((d + 4) / 26) ** 2)) + 2.2 * noise((H, W), (16, 11)) * np.exp(-(((d - 10) / 40) ** 2))
    rough_ = crusty[..., 0] * (3.4 * lump - 3) * (1 - bare) - 14 * bare + fine * (1.5 + 38 * crusty[..., 0] * (1 - 0.8 * bare))
    height = (lip_ + rough_) * (1 - crystal) + high * crystal
    height = np.clip(0.92 + height / DEPTH, 0, 1)

    rgba = np.dstack([color, height])
    for name, picture in (("color", rgba), ("data", data)):
        out = Image.fromarray((picture.clip(0, 1) * 255 + 0.5).astype(np.uint8))
        # Channel by channel: alpha here is no cover.
        out = Image.merge("RGBA", [c.resize(SIZE, Image.LANCZOS) for c in out.split()])
        out.save(OUT / f"geodeheart-{name}.png", optimize=True)


main()
