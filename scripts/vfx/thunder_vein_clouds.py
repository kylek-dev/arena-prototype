#!/usr/bin/env python3
"""Thunder Vein's thunderhead (ADR 0200): four storm clouds for its cards.

    uv run --no-project --with numpy --with scipy --with opencv-python-headless python -I \
        scripts/vfx/thunder_vein_clouds.py OUTDIR

Each is a solid cloud: balls with smaller balls growing on them, four sizes
down, their skin eaten into by noise, here crisp and heaped, there frayed out.
It is looked at from the front with its own shadows worked out for a light
from three sides, so that the shader can light it from wherever a bolt is.
OUTDIR/clouds.npy, 4 x 512 x 512 x 4, linear: R lit from the left, G from the
right, B from above, A how much it covers. thunder_vein_bolts.py puts them
in the atlas. Seeds are fixed; the processor only, about five minutes.
"""
import sys
from pathlib import Path

import cv2
import numpy as np
from scipy import ndimage

N, DEEP, CELL = 320, 200, 512
# The heaps each begins as: x, y (down), radius, in shares of the cell.
SHAPES = [
    [(0.40, 0.56, 0.15), (0.57, 0.50, 0.17), (0.50, 0.36, 0.11), (0.70, 0.60, 0.09), (0.28, 0.63, 0.08)],
    [(0.36, 0.62, 0.13), (0.48, 0.52, 0.14), (0.60, 0.42, 0.13), (0.70, 0.30, 0.09), (0.30, 0.45, 0.07)],
    [(0.50, 0.34, 0.13), (0.45, 0.50, 0.14), (0.54, 0.63, 0.13), (0.66, 0.48, 0.09), (0.40, 0.73, 0.07)],
    [(0.32, 0.54, 0.12), (0.46, 0.43, 0.14), (0.60, 0.55, 0.14), (0.70, 0.40, 0.10), (0.48, 0.68, 0.10)],
]


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(rng, scale, octaves=3):
    """About 0, deviation 1; features of `scale` cells and finer."""
    out = np.zeros((N, DEEP, N), np.float32)
    for k in range(octaves):
        s = max(scale / 2**k, 1.5)
        small = tuple(int(np.ceil(n / s)) + 3 for n in out.shape)
        lattice = rng.standard_normal(small).astype(np.float32)
        part = ndimage.zoom(lattice, s, order=2)[: N, : DEEP, : N]
        out += part * 0.55**k
    return (out - out.mean()) / out.std()


def cloud(seed, heaps):
    rng = np.random.default_rng(seed)
    balls = [np.array([[x, 0.5 * DEEP / N + rng.uniform(-0.03, 0.03), y, r] for x, y, r in heaps])]
    for many, low, high in ((14, 0.34, 0.62), (11, 0.3, 0.55), (7, 0.3, 0.5)):
        last = balls[-1]
        way = rng.standard_normal((len(last), many, 3))
        way[..., 2] -= 0.35  # they heap upward
        way /= np.linalg.norm(way, axis=-1, keepdims=True)
        size = last[:, None, 3] * rng.uniform(low, high, (len(last), many))
        at = last[:, None, :3] + way * last[:, None, 3:4] * rng.uniform(0.75, 1.0, (len(last), many, 1))
        balls.append(np.concatenate([at, size[..., None]], -1).reshape(-1, 4))
    # How deep inside, in cells: axes down, away, right.
    inside = np.full((N, DEEP, N), -14.0, np.float32)
    for x, z, y, r in np.concatenate(balls) * N:
        reach = r + 14
        lo = [max(int(c - reach), 0) for c in (y, z, x)]
        hi = [min(int(c + reach) + 2, n) for c, n in zip((y, z, x), inside.shape)]
        if any(a >= b for a, b in zip(lo, hi)):
            continue
        a, b, c = np.ogrid[lo[0] : hi[0], lo[1] : hi[1], lo[2] : hi[2]]
        here = inside[lo[0] : hi[0], lo[1] : hi[1], lo[2] : hi[2]]
        np.maximum(here, r - np.sqrt((a - y) ** 2 + (b - z) ** 2 + (c - x) ** 2), out=here)
    # Bent a little, eaten into, and in places frayed right out.
    bend = [noise(rng, 46, 3) * 5 for _ in range(3)]
    grid = np.meshgrid(*(np.arange(n, dtype=np.float32) for n in inside.shape), indexing="ij", copy=False)
    inside = ndimage.map_coordinates(inside, [g + b for g, b in zip(grid, bend)], order=1, mode="nearest")
    del grid, bend
    fray = smoothstep(-1.0, 1.2, noise(rng, 80, 2) + np.linspace(-0.6, 0.9, N, dtype=np.float32)[:, None, None])
    fine = noise(rng, 22, 4)
    # It frays inward only: nothing is left floating round it.
    body = np.minimum(inside - 1.4 * fine - fray * (4.0 + 7.0 * fine), inside + 2.5)
    thick = smoothstep(0.0, 1.0, body / (3.0 + 16.0 * fray) + 0.15) * (1 - 0.72 * fray) * 0.11
    yy, xx = np.mgrid[:N, :N] / (N - 1) * 2 - 1
    thick *= (1 - smoothstep(0.72, 0.95, np.hypot(xx, yy)))[:, None, :]

    def shade(axis, back):
        a = np.flip(thick, axis) if back else thick
        # Light scatters: no shadow in it has a hard edge.
        way = ndimage.gaussian_filter(np.cumsum(a, axis) - a, 3.0)
        lit = 0.72 * np.exp(-way * 0.75) + 0.28 * np.exp(-way * 0.16)
        return np.flip(lit, axis) if back else lit

    seen = np.exp(-(np.cumsum(thick, 1) - thick)) * (1 - np.exp(-thick))
    cover = seen.sum(1)
    out = []
    for axis, back in ((2, False), (2, True), (0, False)):
        lit = (seen * shade(axis, back)).sum(1)
        # Spread past its rim, so that no filter draws a dark line there.
        soft, weight = (cv2.GaussianBlur(p, (0, 0), 5) for p in (lit, cover))
        out.append(np.where(cover > 0.03, lit / np.maximum(cover, 1e-4), soft / np.maximum(weight, 1e-4)))
    out.append(cover)
    return np.stack([cv2.resize(p.astype(np.float32), (CELL, CELL), interpolation=cv2.INTER_CUBIC).clip(0, 1) for p in out], -1)


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    clouds = np.stack([cloud(300 + k, s) for k, s in enumerate(SHAPES)])
    np.save(out / "clouds.npy", clouds.astype(np.float32))
    rows = []
    for ground in (0.02, 0.35):
        for light in ((0.05, 0.05, 0.35), (0.9, 0.0, 0.1)):
            lit = (clouds[..., :3] * np.array(light)).sum(-1) * clouds[..., 3] + ground * (1 - clouds[..., 3])
            rows.append(np.concatenate(list(lit), 1))
    cv2.imwrite(str(out / "clouds.png"), (np.concatenate(rows).clip(0, 1) ** (1 / 2.2) * 255).astype(np.uint8))


main()
