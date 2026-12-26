#!/usr/bin/env python3
"""Sheets and torn ropes of blood adrift in the air, for Crimson Oath (ADR 0200).

    uv run --no-project --with torch --with numpy --with pillow --with scipy \\
        python scripts/vfx/crimson_oath_sheets.py sim OUTDIR [SEED]
    ... python scripts/vfx/crimson_oath_sheets.py pack OUTDIR_A OUTDIR_B

`sim`: thick ropes and clots of liquid, carried by a slow whirling flow that
draws them out to sheets and threads. Each frame the body is then softened and
made sharp again a few times, which is what the skin of a liquid does: thin
sheets tear open, their rims gather to ropes, ropes break to drops, drops that
touch run together. On the processor, about a minute.
`pack` writes assets/textures/infusions/crimson-oath-air.png, 2048 square:
eight frames of 512 of each of two such films (R how thick, G and B the way the
skin faces, 0.5 is straight to the eye).
"""
import math
import os
import sys
from pathlib import Path

os.environ["CUDA_VISIBLE_DEVICES"] = ""
import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image
from scipy.ndimage import gaussian_filter

torch.set_num_threads(6)
OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/crimson-oath-air.png"
NX, NY, NZ = 208, 208, 72
FRAMES, EVERY, FIRST = 8, 9, 30
# How far its skin draws together at a time (cells).
SKIN = 1.35


def swirl(rng, size, much, box):
    """A flow without sources: the curl of soft noise, in cells a step."""
    nz, ny, nx = (max(3, round(n / size) + 2) for n in box)
    a = F.interpolate(torch.randn(1, 3, nz, ny, nx, generator=rng), size=box, mode="trilinear", align_corners=True)[0]
    a = F.avg_pool3d(a[None], 9, 1, 4)[0]
    d = lambda f, axis: torch.gradient(f, dim=axis)[0]
    v = torch.stack([d(a[2], 1) - d(a[1], 0), d(a[0], 0) - d(a[2], 2), d(a[1], 2) - d(a[0], 1)])
    return v / v.pow(2).sum(0).mean().sqrt() * much


def blur(f, s):
    r = max(1, round(3 * s))
    k = torch.exp(-0.5 * (torch.arange(-r, r + 1) / s) ** 2)
    k = k / k.sum()
    f = f[None, None]
    for shape in ((-1, 1, 1), (1, -1, 1), (1, 1, -1)):
        pad = [0 if n == 1 else r for n in shape]
        f = F.conv3d(f, k.view(1, 1, *shape), padding=pad)
    return f[0, 0]


def sim(out, seed):
    out.mkdir(parents=True, exist_ok=True)
    rng = torch.Generator().manual_seed(seed)
    box = (NZ, NY, NX)
    # In cells of the finest grid, whatever the grid.
    z, y, x = torch.meshgrid(*(torch.arange(n, dtype=torch.float32) for n in box), indexing="ij")
    u = 256 / NX
    # Two thick bent ropes and some clots: (x, y, z, radius).
    balls = []
    for k in range(2):
        turn = torch.rand(6, generator=rng) * 6.3
        for t in torch.linspace(0, 1, 70).tolist():
            balls.append((128 + (k - 0.5) * 50 + 30 * math.sin(3.2 * t + turn[0]) + 12 * math.sin(8 * t + turn[1]),
                          46 + 164 * t, 44 + 14 * math.sin(4.5 * t + turn[2]), max(6.5 + 5 * math.sin(9 * t + turn[3]), 2.2)))
    for k in range(12):
        c = torch.rand(4, generator=rng).tolist()
        balls.append((56 + 144 * c[0], 44 + 168 * c[1], 22 + 44 * c[2], 3 + 7 * c[3] ** 2))
    flows = [[swirl(rng, size / u, 1.0, box) * much for _ in range(2)] for size, much in ((95, 1.5), (46, 1.0), (26, 0.5))]
    wall = 1.0
    for axis, n, edge in ((x, NX, 24), (y, NY, 24), (z, NZ, 9)):
        wall = wall * ((axis * u / edge).clamp(0, 1) * ((n - 1 - axis) * u / edge).clamp(0, 1))
    # Where the matter that is here now was at first.
    was = torch.stack([x, y, z])
    size = torch.tensor([NX - 1, NY - 1, NZ - 1.0]).view(3, 1, 1, 1)
    here = was.clone()
    shot = 0
    for step in range(FIRST + EVERY * (FRAMES - 1) + 1):
        if step >= FIRST and (step - FIRST) % EVERY == 0:
            body = torch.full(box, 1e3)
            for bx, by, bz, r in balls:
                body = torch.minimum(body, ((was[0] * u - bx) ** 2 + (was[1] * u - by) ** 2 + (was[2] * u - bz) ** 2).sqrt() - r)
            full = torch.sigmoid(-body * 1.2)
            for _ in range(3):
                full = torch.sigmoid((blur(full, SKIN / u) - 0.36) * 9)
            full = torch.where(full < 0.06, 0.0, full)
            np.save(out / f"{shot:02}.npy", look(full))
            shot += 1
            print(step, float(full.mean()), flush=True)
        t = step / 90
        v = sum(a * math.cos(t * 2.2) + b * math.sin(t * 2.2) for a, b in flows) * wall / u
        v = v * (1.0 if step < FIRST else 0.55)
        at = ((here - v) / size * 2 - 1).permute(1, 2, 3, 0)[None]
        # The way back, not the place: that stays exact at the borders.
        was = here - v + F.grid_sample((was - here)[None], at, align_corners=True, padding_mode="border")[0]


def look(full):
    """[3, 512, 512]: thickness in cells, the front skin's lean across and down."""
    big = F.interpolate(full[None], size=(512, 512), mode="bicubic", align_corners=False)[0].clamp(0, 1)
    through = torch.cumprod(1 - big * 0.8, 0)
    before = torch.cat([torch.ones_like(through[:1]), through[:-1]])
    weight = before * big * 0.8
    nx = -torch.gradient(big, dim=2)[0]
    ny = -torch.gradient(big, dim=1)[0]
    nz = torch.gradient(big, dim=0)[0] * 0.5
    size = torch.sqrt(nx**2 + ny**2 + nz**2 + 1e-5)
    # The skin is where the filling changes: count it by that.
    skin = weight * size
    total = skin.sum(0) + 1e-4
    return torch.stack([big.sum(0) * 256 / NX, (skin * nx / size).sum(0) / total, (skin * ny / size).sum(0) / total]).numpy().astype(np.float32)


def srgb(v):
    v = np.clip(v, 0, 1)
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)


def pack(dirs):
    page = np.zeros((2048, 2048, 3), np.float32)
    y, x = np.mgrid[0:512, 0:512].astype(np.float32) / 256 - 1
    window = np.clip((1 - np.maximum(np.abs(x), np.abs(y))) / 0.12, 0, 1)
    for d, folder in enumerate(dirs):
        for k in range(FRAMES):
            thick, lean, fall = np.load(folder / f"{k:02}.npy")
            thick = gaussian_filter(thick, 0.7) * window
            n = d * FRAMES + k
            top, left = n // 4 * 512, n % 4 * 512
            page[top : top + 512, left : left + 512] = np.dstack(
                [np.clip(thick / 24, 0, 1) ** 0.5, 0.5 + 0.5 * gaussian_filter(lean, 0.7), 0.5 + 0.5 * gaussian_filter(fall, 0.7)])
    Image.fromarray((srgb(page) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)


if __name__ == "__main__":
    if sys.argv[1] == "sim":
        sim(Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    else:
        pack([Path(p) for p in sys.argv[2:4]])
