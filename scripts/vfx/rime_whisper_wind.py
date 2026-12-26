#!/usr/bin/env python3
"""Rime Whisper's blizzard (ADR 0200): powder snow torn along by hard wind.

    uv run --no-project --with numpy --with scipy --with opencv-python-headless python -I \
        scripts/vfx/rime_whisper_wind.py OUTDIR [--install]

Bands of powder in a wind that blows here faster, there slower: where the two
rub, the air curls up and draws the powder out into veils, sheets and threads.
A small flow of our own in the plane (vorticity, solved by Fourier transform)
that goes round on both sides, so the picture has no join. Drawn out along the
wind it is spindrift. Seed fixed, the processor only, about a minute.

rime-whisper-air.png, 2048 x 1024, linear numbers: across is with the wind.
R how much powder, G single grains and short streaks, each as bright as its
rank, B the light on it from above through itself, A the powder as seen from
afar, with nothing fine in it.
"""
import argparse
from pathlib import Path

import cv2
import numpy as np
from scipy import ndimage

ROOT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
W, H = 1024, 1024


def blurred(p, sx, sy=None):
    return ndimage.gaussian_filter(p, (sy if sy is not None else sx, sx), mode="wrap")


def noise(rng, sx, sy=None):
    p = blurred(rng.standard_normal((H, W)), sx, sy)
    return p / p.std()


def flow(rng, steps):
    """The powder after `steps`, in a box that goes round."""
    kx = np.fft.rfftfreq(W) * 2 * np.pi
    ky = np.fft.fftfreq(H)[:, None] * 2 * np.pi
    k2 = kx**2 + ky**2
    k2[0, 0] = 1
    y, x = np.mgrid[:H, :W].astype(np.float64)
    # Jets of unlike width beside each other, and what disturbs them.
    jets = sum(a * np.sin(2 * np.pi * (n * y / H + rng.random())) for n, a in ((2, 1.0), (3, 0.8), (5, 0.7), (9, 0.35)))
    speed = 2.6 * jets / np.abs(jets).max()
    spin = -np.gradient(speed, axis=0)
    spin += 0.020 * noise(rng, 34) + 0.030 * noise(rng, 12) + 0.030 * noise(rng, 5)
    powder = np.clip(0.5 + 0.55 * noise(rng, 90, 16), 0, 1.4) * np.clip(0.75 + 0.35 * noise(rng, 30, 5), 0.1, 1.6)
    calm = np.exp(-((k2 / (0.55 * np.pi) ** 2) ** 4))
    for n in range(steps):
        f = np.fft.rfft2(spin) * calm
        stream = f / k2
        stream[0, 0] = 0
        u, v = np.fft.irfft2(1j * ky * stream, s=(H, W)), np.fft.irfft2(-1j * kx * stream, s=(H, W))
        # Half a step back, and from there the whole.
        at = [y - v / 2, x - u / 2]
        um, vm = (ndimage.map_coordinates(p, at, order=1, mode="grid-wrap") for p in (u, v))
        at = [y - vm, x - um]
        spin = ndimage.map_coordinates(np.fft.irfft2(f, s=(H, W)), at, order=3, mode="grid-wrap")
        powder = ndimage.map_coordinates(powder, at, order=3, mode="grid-wrap").clip(0, 2)
        if n % 6 == 5:  # powder drifts apart
            powder = blurred(powder, 1.1)
    return powder


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out", type=Path)
    p.add_argument("--install", action="store_true")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(41)
    # Several sheets of it one behind the other: seen through, they are soft.
    powder = sum(much * flow(rng, steps) for much, steps in ((1.0, 34), (0.8, 52), (0.6, 74), (0.5, 100)))
    low, high = np.percentile(powder, (30, 99))
    veil = ((powder - low) / (high - low)).clip(0, 1.15) / 1.15
    # Drawn out along the wind: two texels for each.
    veil = cv2.resize(np.concatenate([veil, veil], 1), (4096, H), interpolation=cv2.INTER_CUBIC)[:, 1024:3072].clip(0, 1)
    veil = np.roll(veil, 1024, 1)
    wide = lambda q, sx, sy: ndimage.gaussian_filter(q, (sy, sx), mode="wrap")
    # The light comes from above: the under side of a thick fold is darker.
    above = sum(np.roll(wide(veil, 3, 2), k, 0) * np.exp(-k / 26) for k in range(2, 70, 4))
    light = np.exp(-0.16 * above)
    light = ((light - light.min()) / np.ptp(light)).clip(0, 1)
    # Grains: many small ones, few large, drawn a little along the wind.
    grain = np.zeros((H, 2048), np.float32)
    for many, sx, sy, top in ((5200, 1.5, 0.75, 0.7), (1500, 3.6, 1.0, 0.9), (420, 6.0, 1.4, 1.0)):
        layer = np.zeros_like(grain)
        ys, xs = rng.integers(0, H, many), rng.integers(0, 2048, many)
        layer[ys, xs] = rng.uniform(0.15, 1.0, many)
        layer = wide(layer, sx, sy) * (2 * np.pi * sx * sy)
        grain = np.maximum(grain, layer.clip(0, 1) * top)
    far = wide(veil, 16, 7)
    far = ((far - far.min()) / np.ptp(far)).clip(0, 1)
    out = np.stack([light, grain, veil, far], -1)  # as OpenCV wants it: B G R A
    to = ROOT if a.install else a.out
    # The game reads the colours through the sRGB curve.
    curve = lambda q: np.where(q <= 0.0031308, q * 12.92, 1.055 * np.maximum(q, 1e-9) ** (1 / 2.4) - 0.055)
    out[..., :3] = curve(out[..., :3])
    cv2.imwrite(str(to / "rime-whisper-air.png"), (out * 255 + 0.5).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 9])
    look = np.concatenate([veil * (0.25 + 0.75 * light), grain, light, far])
    cv2.imwrite(str(a.out / "wind.png"), (look ** (1 / 1.5) * 255).astype(np.uint8)[::2, ::2])


main()
