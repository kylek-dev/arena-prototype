"""Make Rime Whisper's blade and its blown snow (ADR 0200).

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/rime-whisper_strip.py PAINTING.png

The painting is flat black ice over steel, white cracks and bubbles in it, a
crust of snow along its right edge. It is never mirrored left for right, for
the snow lies on one edge only: below it comes its own upside-down picture,
cut in some way down so that the join has no symmetry.

rime-whisper-color.png  its color, sRGB
rime-whisper-data.png   linear: R height, G cracks and bubbles deep in the
                        ice, B snow on top, A scratched steel under it
rime-whisper-air.png    1024 x 1024, goes round both ways: up is away from the
                        blade. R grains and short streaks, G fine powder, each
                        as bright as its rank, B puffs; from numbers alone
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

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
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 14 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def best(a, b, low, high):
    """The row of `b` between `low` and `high` that goes on best from `a`."""
    end = gaussian_filter(a[-JOIN:], (3, 3, 0))
    soft = gaussian_filter(b, (3, 3, 0))
    return min(range(low, high, 6), key=lambda k: float(np.abs(end - soft[k : k + JOIN]).mean()))


def blade(path):
    piece = np.asarray(Image.open(path).convert("RGB"), np.float32) / 255
    turned = piece[::-1]
    k = best(piece, turned, 220, 520)
    strip = join(piece, turned[k:])
    k = best(strip, piece, 60, 420)
    strip = join(strip, piece[k:])
    # From a row of the first piece to the same row of the last.
    first = k + 40
    last = strip.shape[0] - (piece.shape[0] - first)
    strip = strip[first:last]
    art = np.asarray(Image.fromarray((strip * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS), np.float32) / 255
    print("rows", strip.shape[0], "stretched", round(H / strip.shape[0], 2))
    light = art.mean(2)
    wrap = ("wrap", "nearest")
    x = np.arange(W) / W
    # Snow lies at the right, rough and pale; what is pale elsewhere is in the ice.
    rough = gaussian_filter(np.abs(light - gaussian_filter(light, 3, mode=wrap)), 9, mode=wrap)
    broad = gaussian_filter(light, 7, mode=wrap)
    place = np.clip((x - 0.76) / 0.08, 0, 1)
    snow = np.clip((broad - 0.36) / 0.16, 0, 1) * place * np.clip(rough / 0.03, 0, 1)
    snow = np.maximum(snow, np.clip((x - 0.93) / 0.04, 0, 1) * np.clip((broad - 0.3) / 0.1, 0, 1))
    snow = gaussian_filter(snow, 1.5, mode=wrap)
    steel = np.clip((0.085 - x) / 0.01, 0, 1)[None] * np.ones((H, 1))
    ground = gaussian_filter(np.minimum(light, 0.3), 60, mode=wrap)
    crack = np.clip((light - ground - 0.045) / 0.42, 0, 1) * (1 - snow) * (1 - steel)
    fine = light - gaussian_filter(light, 8, mode=wrap)
    height = np.clip(0.4 + 0.42 * gaussian_filter(snow, 3, mode=wrap) + fine * (0.12 + 0.75 * snow + 0.6 * steel), 0, 1)
    # The snow is a crust of grains, loose where it ends: its own look, not the
    # painting's, which is chipped like stone.
    rng = np.random.default_rng(8)
    grain = sum(gaussian_filter(rng.normal(size=(H, W)), s, mode=wrap) * s * k for s, k in ((1.3, 1.0), (2.6, 0.9), (6, 0.6)))
    grain = (grain - grain.mean()) / grain.std()
    heaps = gaussian_filter(rng.normal(size=(H, W)), (34, 9), mode=wrap)
    heaps = heaps / heaps.std()
    # A drift along the edge, here thick, there nearly gone.
    drift = gaussian_filter(rng.normal(size=(H, 1)), (70, 0), mode=wrap)
    drift = drift / drift.std() + 0.5 * heaps
    reach = 0.15 + 0.055 * drift
    lies = 0.5 + (x[None] - (1 - np.clip(reach, 0.035, 0.29))) / 0.045
    lies = np.maximum(lies, 0.3 * gaussian_filter(snow, 5, mode=wrap))
    snow = gaussian_filter(np.clip((lies + 0.24 * grain - 0.5) / 0.4, 0, 1), 0.8, mode=wrap)
    # It is heaped: high at the edge of the blade, rounded down to the ice, where
    # it lies in its own soft shade.
    dome = 1 - np.exp(-distance_transform_edt(snow > 0.35) / 26)
    dome = gaussian_filter(dome, 5, mode=wrap)
    slope = np.gradient(gaussian_filter(dome + 0.10 * heaps, 6, mode=wrap), axis=0)
    slope = np.clip(slope / (2.2 * slope.std()), -1, 1)
    white = np.clip(0.24 + 0.60 * dome + 0.10 * slope + 0.10 * grain, 0.08, 1)[..., None]
    art = art * (1 - snow[..., None]) + snow[..., None] * white
    crack = crack * (1 - snow)
    height = height * (1 - snow) + snow * np.clip(0.42 + 0.42 * dome + 0.09 * grain, 0, 1)
    data = np.dstack([height, crack, snow, steel])
    Image.fromarray((art * 255 + 0.5).astype(np.uint8)).save(OUT / "rime-whisper-color.png", optimize=True)
    Image.fromarray((data.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / "rime-whisper-data.png", optimize=True)


def stored(a):
    """The file is read as sRGB: stored so that it comes back as it is."""
    a = np.clip(a, 0, 1)
    a = np.where(a <= 0.0031308, a * 12.92, 1.055 * np.maximum(a, 1e-6) ** (1 / 2.4) - 0.055)
    return Image.fromarray((a * 255 + 0.5).astype(np.uint8))


def grains(rng, n, count, wide, long):
    """Separate grains, some drawn out by their haste, each at its own angle.
    A grain is as bright as its rank, 0 to 1, so that a shader can leave out
    as many as it likes: only those above a level are seen."""
    a = np.zeros((n, n))
    for _ in range(count):
        x, y = rng.uniform(0, n, 2)
        w = rng.uniform(*wide)
        half = w + rng.uniform(0, 1) ** 4 * long
        lean = rng.normal(0, 0.07)
        size = int(half + 3 * w) + 2
        dy, dx = np.mgrid[-size : size + 1, -size : size + 1]
        dx, dy = dx - (x % 1), dy - (y % 1)
        run = dy * np.cos(lean) + dx * np.sin(lean)
        off = dx * np.cos(lean) - dy * np.sin(lean)
        faint = 1 - 0.75 * np.clip(np.abs(run) / half, 0, 1) ** 2 * (half > 2 * w)
        run = np.maximum(np.abs(run) - (half - w), 0)
        dot = np.clip(1.45 - np.hypot(run, off) / w, 0, 1) * faint * rng.uniform(0.12, 1)
        at = np.ix_((int(y) + np.arange(-size, size + 1)) % n, (int(x) + np.arange(-size, size + 1)) % n)
        a[at] = np.maximum(a[at], dot)
    return a


def wind(name, n, seed):
    rng = np.random.default_rng(seed)
    area = (n / 1024) ** 2
    big = grains(rng, n, int(2600 * area), (1.2, 2.9), 44)
    small = grains(rng, n, int(17000 * area), (0.8, 1.6), 5)
    puff = gaussian_filter(rng.normal(size=(n, n)), (46, 34), mode="wrap") * 40
    puff += gaussian_filter(rng.normal(size=(n, n)), (17, 14), mode="wrap") * 10
    puff = np.clip(0.5 + 0.24 * (puff - puff.mean()) / puff.std(), 0, 1)
    stored(np.dstack([big, small, puff])).save(OUT / f"rime-whisper-{name}.png", optimize=True)


blade(sys.argv[1])
wind("air", 1024, 17)
