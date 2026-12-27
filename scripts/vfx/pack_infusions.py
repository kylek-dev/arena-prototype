#!/usr/bin/env python3
"""Packs the infusions' source art into the game's textures (ADR 0200).

    python scripts/vfx/pack_infusions.py [--cache target/vfx-cache] \
        [--out assets/textures/infusions] [--check]

Needs NumPy and OpenCV (made with numpy 1.26.4, opencv 4.11.0). Reads what
make_skins.py, make_bolts.py, blood_strands.py, sim_blood.py and
render_ice.py left in the cache. Everything is linear data, not colour: the
`-data` in the names says so to the texture build. `weapon_glow.wesl` colours
and lights it.

blood-data, storm-data (512 x 2048): 16 frames of a strip that tiles along
the blade, each 128 high, the steel's middle at its bottom, the steel's edge
at a quarter of its height, air above.
ice-data (2048 x 512): one such strip.
bolts-data (1024 x 1024): eight bolts, two across; the first four go out and
are lost, the last four come home.
drops-data (1024 x 1024): eight frames each of two throws of blood (256 x 192
each), and below them the widths of six ropes over their lives.
"""
from __future__ import annotations

import argparse
from pathlib import Path

import cv2
import numpy as np

EDGE = 0.25
# Which of the sixteen simulated frames of a throw are kept, and the part of
# the picture it fills.
THROWN = (0, 1, 3, 5, 7, 9, 11, 13)
CROP = (0.2, 0.13, 0.8, 0.6)
# How deep blood is where the thickness channel is full (m).
DEEP = 0.045


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(shape, cells, seed):
    """Smooth noise 0 to 1 that tiles across."""
    small = np.random.default_rng(seed).random(cells).astype(np.float32)
    small = np.concatenate([small[:, -2:], small, small[:, :2]], 1)
    wide = shape[1] * (cells[1] + 4) // cells[1]
    big = cv2.resize(small, (wide, shape[0]), interpolation=cv2.INTER_CUBIC)
    left = shape[1] * 2 // cells[1]
    return np.clip(big[:, left:left + shape[1]], 0, 1)


def ice(cache):
    """Red: the light inside the blade as it comes out of the ice, fading up
    each shard and gathered in knots; green: the same, even; blue: the room
    in its faces; alpha: where there is ice."""
    inner, outer, cover = (cv2.imread(str(cache / "ice" / f"{n}.png"), cv2.IMREAD_UNCHANGED) for n in ("inner", "outer", "cover"))
    grey = lambda a: a[..., :3].max(-1).astype(np.float32) / (65535 if a.dtype == np.uint16 else 255)
    inner, outer, cover = grey(inner), grey(outer), grey(cover)
    y = (np.arange(inner.shape[0])[:, None] + 0.5) / inner.shape[0]
    out = (1 - EDGE - y) / (1 - EDGE)
    knots = 0.6 * noise(inner.shape, (5, 11), 3) + 0.4 * noise(inner.shape, (12, 37), 4)
    fade = np.exp(-np.clip(out, 0, 1) * 4.2)
    red = inner * fade * (0.35 + 1.1 * step(0.35, 0.72, knots))
    return np.stack([red, inner, outer, cover * step(0.99, 0.93, out)], -1)


def drops(cache):
    sheet = np.zeros((1024, 1024, 4), np.float32)
    x0, y0, wide, high = CROP
    for g, name in enumerate(("gout-a", "gout-b")):
        pictures = np.load(cache / "blood" / f"{name}.npz")["pictures"].astype(np.float32)
        n = pictures.shape[1]
        for k, frame in enumerate(THROWN):
            p = pictures[frame][int(y0 * n):int((y0 + high) * n), int(x0 * n):int((x0 + wide) * n)]
            h, w = p.shape[:2]
            # Late in its life the thin of it tears first.
            late = step(0.5, 1.0, k / (len(THROWN) - 1))
            thick = p[..., 2]
            torn = step(0.0, 0.006, thick - 0.016 * late * (0.4 + 1.2 * noise((h, w), (9, 12), 7 + g)))
            yy, xx = np.mgrid[:h, :w]
            near = np.minimum(np.minimum(xx, w - 1 - xx) / w, np.minimum(yy, h - 1 - yy) / h)
            cover = p[..., 3] * (torn if late > 0 else 1) * step(0.0, 0.05, near)
            weight = np.maximum(p[..., 3:4], 1e-3)
            q = np.stack([0.5 + 0.5 * p[..., 0], np.clip(thick / DEEP, 0, 1), 0.5 + 0.5 * p[..., 1], cover], -1)
            # Shrunk by what is there, or the empty round it would flatten it.
            q[..., :3] *= weight
            q = cv2.resize(q, (256, 192), interpolation=cv2.INTER_AREA)
            solid = cv2.resize(weight[..., 0], (256, 192), interpolation=cv2.INTER_AREA)[..., None]
            q[..., :3] /= solid
            q[..., :3] = np.where(solid > 0.01, q[..., :3], [0.5, 0, 0.5])
            y, x = 192 * (2 * g + k // 4), 256 * (k % 4)
            sheet[y:y + 192, x:x + 256] = q
    width = np.load(cache / "strands.npz")["width"]
    for k, rope in enumerate(width):
        small = cv2.resize(rope.astype(np.float32), (256, 64), interpolation=cv2.INTER_AREA)
        y, x = 768 + 64 * (k // 4), 256 * (k % 4)
        sheet[y:y + 64, x:x + 256] = np.sqrt(np.clip(small / 1.1, 0, 1))[..., None]
    sheet[768:, :, 3] = 1
    return sheet


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", default="target/vfx-cache")
    parser.add_argument("--out", default="assets/textures/infusions")
    parser.add_argument("--check", action="store_true", help="only say whether the files are what this would write")
    args = parser.parse_args()
    cache, out = Path(args.cache), Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    skin = lambda name: np.load(cache / f"skin-{name}.npy").reshape(16 * 128, 512, 4)
    bolts = np.load(cache / "bolts.npy")
    made = {
        "blood": skin("blood"),
        "storm": skin("storm"),
        "ice": ice(cache),
        "bolts": np.concatenate([np.concatenate([bolts[2 * k], bolts[2 * k + 1]], 1) for k in range(4)], 0),
        "drops": drops(cache),
    }
    for name, data in made.items():
        path = out / f"{name}-data.png"
        pixels = np.round(np.clip(data, 0, 1) * 255).astype(np.uint8)[..., [2, 1, 0, 3]]
        if args.check:
            same = path.is_file() and np.array_equal(cv2.imread(str(path), cv2.IMREAD_UNCHANGED), pixels)
            print(name, "same" if same else "DIFFERENT")
        else:
            cv2.imwrite(str(path), pixels, [cv2.IMWRITE_PNG_COMPRESSION, 9])
            print(path, pixels.shape, path.stat().st_size)


if __name__ == "__main__":
    main()
