#!/usr/bin/env python3
"""Whetstone Gleam's metal dust (ADR 0200): what hangs in a grinder's shop.

    uv run --no-project --with numpy --with scipy --with opencv-python-headless python -I \
        scripts/vfx/whetstone_gleam_dust.py OUTDIR [--install]

Some 2,000 flat filings, each 1.5 to 4.5 mm long, strewn in drifts: thick where slow air has swept them
together, bare elsewhere. The drifts are noise carried along by its own
eddies, so they lie in sheets and bends. Goes round both ways, seed fixed.

whetstone-gleam-air.png, 1024 x 1024, linear numbers: R the haze, all the dust
too fine to see singly, with its grain in it; G filings, each as bright as its
size; B when each of them turns its flat side to the light (0 to 1, one number
a filing); A the haze from afar, without grain.
"""
import argparse
from pathlib import Path

import cv2
import numpy as np
from scipy import ndimage

ROOT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
N = 1024


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out", type=Path)
    p.add_argument("--install", action="store_true")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(77)
    soft = lambda q, s: ndimage.gaussian_filter(q, s, mode="wrap")

    def noise(s):
        q = soft(rng.standard_normal((N, N)), s)
        return q / q.std()

    drift = 0.6 * noise(70) + 0.45 * noise(34) + 0.3 * noise(15) + 0.2 * noise(7)
    y, x = np.mgrid[:N, :N].astype(np.float64)
    for size, much in ((64, 4.0), (28, 1.6)):
        stream = noise(size) * size * much
        v, u = np.gradient(stream)
        for _ in range(4):
            drift = ndimage.map_coordinates(drift, [y + u, x - v], order=3, mode="grid-wrap")
    far = np.clip((drift - np.percentile(drift, 18)) / np.ptp(np.percentile(drift, (18, 99))), 0, 1)
    far = soft(far, 2.5)

    filings = np.zeros((N, N), np.float32)
    turn = np.zeros((N, N), np.float32)
    for many, low, high, bright in ((1300, 1.6, 2.6, 0.8), (800, 2.6, 4.0, 0.95), (260, 4.0, 5.6, 1.0)):
        xs, ys = rng.integers(0, N, (2, many * 2))
        there = rng.random(many * 2) < 0.12 + far[ys, xs] ** 1.3
        for cx, cy in zip(xs[there][:many], ys[there][:many]):
            r = rng.uniform(low, high)
            slant, flat = rng.uniform(0, np.pi), rng.uniform(0.25, 0.7)
            k = int(np.ceil(r + 3.5))
            dy, dx = np.mgrid[-k : k + 1, -k : k + 1]
            s = dx * np.cos(slant) + dy * np.sin(slant)
            t = (dy * np.cos(slant) - dx * np.sin(slant)) / flat
            mark = np.clip(r + 0.5 - (np.abs(s) + np.maximum(np.abs(s), np.abs(t))) * 0.6 - np.abs(t) * 0.4, 0, 1) * bright * rng.uniform(0.6, 1)
            rows, cols = (cy + dy) % N, (cx + dx) % N
            over = mark > filings[rows, cols]
            filings[rows[over], cols[over]] = mark[over]
            around = np.hypot(dx, dy) < r + 3
            around &= over | (filings[rows, cols] == 0)
            turn[rows[around], cols[around]] = rng.random()
    # The finest of it is still metal: a harsh grain.
    grain = np.clip(0.5 + 0.30 * noise(1.0) + 0.25 * noise(2.2) + 0.15 * noise(5), 0.1, 1.6)
    haze = np.clip(far * grain, 0, 1)
    curve = lambda q: np.where(q <= 0.0031308, q * 12.92, 1.055 * np.maximum(q, 1e-9) ** (1 / 2.4) - 0.055)
    out = np.stack([curve(turn), curve(filings), curve(haze), far], -1)
    cv2.imwrite(str((ROOT if a.install else a.out) / "whetstone-gleam-air.png"), (out * 255 + 0.5).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 9])
    cv2.imwrite(str(a.out / "dust.png"), (np.concatenate([haze, filings, far], 1).clip(0, 1) ** (1 / 1.8) * 255).astype(np.uint8))


main()
