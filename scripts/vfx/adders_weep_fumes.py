#!/usr/bin/env python3
"""Heavy fumes that boil off slime and pour down, for Adder's Weep (ADR 0200).

    uv run --no-project --with torch --with numpy --with pillow --with scipy \\
        python scripts/vfx/adders_weep_fumes.py sim OUTDIR [SEED]
    ... python scripts/vfx/adders_weep_fumes.py pack OUTDIR

The same flow and grains as scrivened_steel_ink.py, on the processor, with
other forces: a gas much heavier than air wells out of a few places near the
top in thrusts, rolls over and falls in lobes that swell and wind up. `pack` writes
assets/textures/infusions/adders-weep-air.png, 2048 square: 16 frames of 512
(R how thick, G light from above, B light from the slime it came from).
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scrivened_steel_ink as ink  # noqa: E402
from fluid import Fluid, smoothstep  # noqa: E402

OUT = ink.OUT.with_name("adders-weep-air.png")
NX, NY, NZ, CELL, GRAINS = ink.NX, ink.NY, ink.NZ, ink.CELL, ink.GRAINS
STEPS, FRAMES, FIRST, EVERY = 112, 16, 14, 6
TOP = 28


def sim(out: Path, seed: int) -> None:
    out.mkdir(parents=True, exist_ok=True)
    ink.LAMP = (72.0, float(TOP + 6), 34.0)
    ink.VIEW = (0.10, 0.10, 0.80)
    s = Fluid(NX, NY, NZ, torch.device("cpu"), seed)
    rng = torch.Generator().manual_seed(seed)
    s.fields["gas"] = torch.zeros(s.n)
    wall = s.sponge(12)
    s.stir(60, 0.26)
    s.stir(26, 0.18)
    # Where it wells out: (x, z, how wide, from when, how long, how strong, lean).
    wells = [(66, 40, 8, 0, 60, 1.5, -0.22), (82, 36, 6.5, 6, 60, 1.8, 0.28), (74, 46, 5, 20, 54, 2.0, 0.05),
             (58, 34, 4.5, 14, 44, 1.6, -0.6), (90, 44, 4, 30, 46, 1.8, 0.55)]
    share = torch.tensor([w[2] ** 2 * w[4] for w in wells], dtype=torch.float32)
    of = torch.multinomial(share / share.sum(), GRAINS, True, generator=rng)
    w = torch.tensor(wells, dtype=torch.float32)[of]
    u = torch.rand(GRAINS, 4, generator=rng)
    turn, r = u[:, 0] * 2 * math.pi, w[:, 2] * u[:, 1].sqrt()
    at = torch.stack([w[:, 0] + r * turn.cos(), TOP + (u[:, 2] - 0.5) * 9, w[:, 1] + r * turn.sin()], -1)
    born = w[:, 3] + u[:, 3] * w[:, 4]
    shot = 0
    for step in range(STEPS):
        for x, z, wide, start, long, strong, lean in wells:
            if start <= step < start + long:
                far = torch.sqrt((s.x - x) ** 2 + (s.z - z) ** 2 + (s.y - TOP) ** 2 * 1.2)
                here = 1 - smoothstep(wide * 0.6, wide * 1.2, far)
                # In thrusts.
                thrust = 0.65 + 0.35 * math.sin(step * 0.3 + x)
                s.v[1] += (strong * thrust - s.v[1]) * here * 0.5
                s.v[0] += ((lean + 0.3 * math.sin(step * 0.16 + x)) * strong - s.v[0]) * here * 0.4
                s.fields["gas"] = torch.maximum(s.fields["gas"], here)
        s.v[1] += s.fields["gas"] * 0.05
        if step % 9 == 4:
            s.stir(17, 0.13, s.fields["gas"].clamp(0, 1))
        s.confine(0.09, 1.0)
        s.v = [torch.fft.irfftn(torch.fft.rfftn(c * wall) * torch.exp(-0.05 * s.k2), s=s.n) for c in s.v]
        s.project()
        live = torch.nonzero(born <= step)[:, 0]
        p = at[live]

        def flow(q):
            grid = torch.stack([q[:, 0] / (NX - 1), q[:, 1] / (NY - 1), q[:, 2] / (NZ - 1)], -1)[None, None, None] * 2 - 1
            return torch.stack([F.grid_sample(c[None, None], grid, align_corners=True)[0, 0, 0, 0] for c in s.v], -1)

        at[live] = p + flow(p + flow(p) * 0.5)
        s.advect(1.0)
        s.fields["gas"] *= 0.996
        if step >= FIRST and (step - FIRST) % EVERY == 0 and shot < FRAMES:
            np.save(out / f"{shot:02}.npy", ink.draw(at[live], len(live)))
            shot += 1
            print(step, shot, float(s.v[1].max()), flush=True)


def pack(out: Path) -> None:
    page = np.zeros((2048, 2048, 3), np.float32)
    y, x = np.mgrid[0:CELL, 0:CELL].astype(np.float32) / CELL * 2 - 1
    window = np.clip((1 - np.maximum(np.abs(x), np.abs(y))) / 0.2, 0, 1)
    window = window * window * (3 - 2 * window)
    for k in range(FRAMES):
        thick, above, lamp = np.load(out / f"{k:02}.npy")
        # Where it wells out it has no edge.
        body = (1 - np.exp(-np.maximum(thick, 0) * 0.6)) ** 1.2 * window * np.clip((y + 0.86) / 0.26, 0, 1) ** 1.5
        top, left = k // 4 * CELL, k % 4 * CELL
        page[top : top + CELL, left : left + CELL] = np.dstack([body, above * (body > 0.004), lamp * (body > 0.004)])
    Image.fromarray((ink.srgb(page) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)


if __name__ == "__main__":
    if sys.argv[1] == "sim":
        sim(Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 5)
    else:
        pack(Path(sys.argv[2]))
