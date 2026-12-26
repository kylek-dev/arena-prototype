"""Make Wandering Moons' blade (ADR 0200) from one painting of cratered silver.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/wandering-moons_strip.py PAINTING.png

The painting is flat, evenly lit metal pitted by craters, worn bright along
both edges. It and its mirror image are laid one under the other, joined where
they differ least, and go round. How high the metal stands is read from the
painting: a rim is brighter than what it stands in.

wandering-moons-color.png  RGB its color, sRGB, a large crater every so often
                           made deeper
wandering-moons-data.png   linear: R height, G how bare the silver is, B how
                           deep in a crater, A dust
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, maximum_filter
from scipy.signal import fftconvolve

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
W, H = 768, 2400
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


def craters(light):
    """Where round rims are and how wide: rings matched at every size."""
    line = np.clip(light - gaussian_filter(light, 9, mode="wrap"), 0, 0.2)
    found = []
    for r in np.unique(np.geomspace(9, 100, 34).round().astype(int)):
        n = r + 8
        yy, xx = np.mgrid[-n : n + 1, -n : n + 1]
        d = np.hypot(xx, yy)
        ring = np.exp(-(((d - r) / 2.2) ** 2))
        beside = np.exp(-(((d - r) / 5.5) ** 2))
        kernel = ring / ring.sum() - beside / beside.sum()
        fit = fftconvolve(np.vstack([line[-n:], line, line[:n]]), kernel, mode="same")[n:-n]
        for y, x in np.argwhere((fit == maximum_filter(fit, 9)) & (fit > 0.012)):
            found.append((fit[y, x] * r**0.25, y, x, r))
    kept = []
    for f, y, x, r in sorted(found, reverse=True):
        if all(np.hypot(y - b, x - c) > 0.75 * max(r, s) for _, b, c, s in kept):
            kept.append((f, y, x, r))
        if len(kept) == 130:
            break
    return kept


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    strip = join(join(piece, piece[:, ::-1]), piece)
    cut = piece.shape[0] // 2
    strip = strip[cut : strip.shape[0] - (piece.shape[0] - cut)]
    art = np.asarray(Image.fromarray((strip * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS), np.float32) / 255
    light = art.mean(2)
    wrap = ("wrap", "nearest")
    bowls = np.zeros((H, W), np.float32)
    deep = np.zeros((H, W), np.float32)
    yy, xx = np.mgrid[:H, :W].astype(np.float32)
    kept = craters(light)
    for _, y, x, r in kept:
        d = np.hypot((yy - y + H / 2) % H - H / 2, xx - x) / r
        shape = np.where(d < 1, d**2.4 * 1.35 - 1.0, 0.35 * np.exp(-(((d - 1) / 0.22) ** 1.0)) * (d >= 1))
        # A great crater is deep, a small one a dent.
        bowls = np.where(d < 1.9, bowls + shape * min(r / 70, 1) ** 0.8, bowls)
        deep = np.maximum(deep, np.clip(1 - d, 0, 1) * min(r / 40, 1))
    fine = light - gaussian_filter(light, 10, mode=wrap)
    height = np.clip(0.62 + 0.36 * gaussian_filter(bowls, 1.2, mode=wrap) + 0.55 * fine, 0, 1)
    edge = np.clip((np.abs(np.arange(W) - W / 2) / (W / 2) - 0.88) / 0.1, 0, 1)
    bare = np.clip((light - 0.42) / 0.3 + 0.4 * edge, 0, 1)
    dust = gaussian_filter(np.clip((art[..., 0] - art[..., 2] - 0.02) / 0.06, 0, 1), 1.5, mode=wrap) * (1 - bare)
    data = np.dstack([height, bare, deep, dust])
    Image.fromarray((art * 255 + 0.5).astype(np.uint8)).save(OUT / "wandering-moons-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "wandering-moons-data.png", optimize=True)
    print(len(kept), "craters", [round(float(data[..., k].mean()), 3) for k in range(4)])


main()
