"""Make Levin Edge's paintings (ADR 0200): numbers only, no outside picture.

    uv run --no-project --with pillow --with numpy --with scipy python -I scripts/vfx/levin_edge.py

levin-edge-color.png  sRGB, dark brushed steel
levin-edge-data.png   linear: R height, G a net of thin arcs, B wisps
levin-edge-air.png    linear, goes round both ways: R long wisps, G fine
                      threads, B slow clouds that bend the other two
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter1d, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
rng = np.random.default_rng(1741)


def noise(shape, rows, cols, falls=1.6, most=90):
    """Noise that goes round: `rows` and `cols` waves over the picture at its
    largest, finer ones weaker by `falls`. Mean 0, deviation 1."""
    h, w = shape
    fy = np.fft.fftfreq(h, 1 / h)[:, None] / rows
    fx = np.fft.rfftfreq(w, 1 / w)[None] / cols
    f = np.hypot(fx, fy)
    weight = np.where((f >= 0.7) & (f < most), np.maximum(f, 1e-6) ** -falls, 0)
    n = np.fft.irfft2(np.fft.rfft2(rng.normal(size=shape)) * weight, shape)
    return (n - n.mean()) / n.std()


def bend(a, dy, dx):
    y, x = np.mgrid[: a.shape[0], : a.shape[1]].astype(float)
    return map_coordinates(a, [y + dy, x + dx], order=1, mode="grid-wrap")


def ranks(a, low=2, high=99):
    lo, hi = np.percentile(a, [low, high])
    return np.clip((a - lo) / (hi - lo), 0, 1)


def threads(shape, rows, cols, width, warp):
    n = bend(noise(shape, rows, cols, 1.9), noise(shape, rows * 3, cols * 3) * warp, noise(shape, rows * 3, cols * 3) * warp)
    gy, gx = np.gradient(n)
    return np.exp(-np.abs(n) / (np.hypot(gx, gy) + 0.004) / width)


def save(name, *parts):
    a = np.stack(parts, -1) if len(parts) == 3 else parts[0]
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"levin-edge-{name}.png", optimize=True)


# The steel: ground across, a few longer scratches, slow stains.
S = (1200, 384)
grain = gaussian_filter1d(rng.normal(size=S), 14, axis=1, mode="wrap")
grain /= grain.std()
stains = noise(S, 5, 2)
scratch = threads(S, 3, 1, 0.8, 1.0) * (noise(S, 8, 3) > 0.7)
tone = 0.17 + 0.02 * grain + 0.022 * stains + 0.06 * scratch
save("color", tone[..., None] * np.array([0.88, 1.0, 1.1]))
net = np.maximum(threads(S, 7, 3, 1.5, 7), 0.6 * threads(S, 14, 5, 1.1, 5))
wisps = ranks(bend(noise(S, 4, 4, 1.5), noise(S, 8, 3) * 16, noise(S, 6, 3) * 14))
save("data", ranks(grain + 0.8 * stains - 2 * scratch), net, wisps)

# The plasma: wisps drawn out along the blade (down the picture).
A = (512, 512)
slow = noise(A, 2, 2, 1.8)
ridge = 1 - np.abs(bend(noise(A, 2, 5, 2.0, 14), slow * 26, noise(A, 3, 3, 2.0, 8) * 20)) / 1.4
fine = 1 - np.abs(bend(noise(A, 3, 10, 1.8, 14), slow * 26, noise(A, 5, 5, 2.0, 8) * 13)) / 0.9
save("air", np.clip(ridge, 0, 1) ** 1.6, np.clip(fine, 0, 1) ** 2.2, ranks(slow, 1, 99))
