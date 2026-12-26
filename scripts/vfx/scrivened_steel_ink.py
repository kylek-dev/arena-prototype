#!/usr/bin/env python3
"""Ink let into water, for the air round Scrivened Steel (ADR 0200).

    uv run --no-project --with torch --with numpy --with pillow --with scipy \\
        python scripts/vfx/scrivened_steel_ink.py sim OUTDIR [SEED]
    ... python scripts/vfx/scrivened_steel_ink.py pack OUTDIR

`sim`: a 3D flow (fluid.py, on the processor) carries some millions of grains
of ink. They leave the bottom as thin-walled tubes, rise, roll over into caps
and fold into veils, as ink does in water. Each frame is a picture of how many
grains lie behind each other, how much light from above the front ones get, and
how much they get from a lamp in the middle of the cloud.
`pack` writes assets/textures/infusions/scrivened-steel-air.png, 2048 square:
12 frames of 512 (R how thick, G light from above, B light from the lamp),
in the lowest row 8 signs of 256.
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

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, light, smoothstep  # noqa: E402

torch.set_num_threads(6)
OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/scrivened-steel-air.png"
NX, NY, NZ = 144, 144, 80
STEPS, FRAMES, CELL = 108, 12, 512
GRAINS = 5_000_000


def sim(out: Path, seed: int) -> None:
    out.mkdir(parents=True, exist_ok=True)
    s = Fluid(NX, NY, NZ, torch.device("cpu"), seed)
    rng = torch.Generator().manual_seed(seed)
    s.fields["ink"] = torch.zeros(s.n)
    wall = s.sponge(12)
    s.stir(70, 0.34)
    s.stir(34, 0.22)
    s.stir(17, 0.16)
    # Where ink comes in: (x, z, how wide, from when, how long, how strong, lean).
    jets = [(67, 38, 4.6, 0, 60, 1.7, -0.30), (77, 44, 3.6, 5, 66, 2.0, 0.34), (72, 34, 3.0, 22, 60, 2.2, 0.05),
            (62, 45, 2.2, 10, 50, 1.9, -0.75), (83, 38, 2.0, 28, 54, 2.0, 0.80), (70, 48, 2.4, 34, 50, 2.3, -0.15)]
    share = torch.tensor([j[2] * j[4] for j in jets])
    of = torch.multinomial(share / share.sum(), GRAINS, True, generator=rng)
    j = torch.tensor(jets, dtype=torch.float32)[of]
    u = torch.rand(GRAINS, 4, generator=rng)
    turn = u[:, 0] * 2 * math.pi
    # Mostly in the tube's wall: that is what folds into veils.
    r = j[:, 2] * torch.where(u[:, 1] < 0.94, 0.93 + 0.07 * u[:, 2], u[:, 2].sqrt())
    at = torch.stack([j[:, 0] + r * turn.cos(), 122 + 4 * u[:, 1], j[:, 1] + r * turn.sin()], -1)
    born = j[:, 3] + u[:, 3] * j[:, 4]
    # Let go between two steps, it has already gone a part of the way.
    at[:, 1] -= (born.ceil() - born) * j[:, 5]
    age = 0
    shot = 0
    for step in range(STEPS):
        for x, z, wide, start, long, strong, lean in jets:
            if start <= step < start + long:
                far = torch.sqrt((s.x - x) ** 2 + (s.z - z) ** 2 + ((s.y - 124) * 0.8) ** 2)
                here = 1 - smoothstep(wide * 0.8, wide * 1.3, far)
                fade = min(1, (start + long - step) / 14)
                wob = 0.3 * math.sin(step * 0.13 + x)
                s.v[1] += (-strong * fade - s.v[1]) * here * 0.6
                s.v[0] += ((lean + wob) * strong - s.v[0]) * here * 0.4
                s.fields["ink"] = torch.maximum(s.fields["ink"], here * fade)
        s.v[1] -= s.fields["ink"] * 0.045
        # Its own turns, fine ones too: caps tear and wind up before they are round.
        if step % 9 == 5:
            s.stir(15, 0.13, s.fields["ink"].clamp(0, 1))
        s.confine(0.07, 1.0)
        # Calm water still: the sheets stay whole.
        s.v = [torch.fft.irfftn(torch.fft.rfftn(c * wall) * torch.exp(-0.05 * s.k2), s=s.n) for c in s.v]
        s.project()
        live = torch.nonzero(born <= step)[:, 0]
        p = at[live]
        flow = lambda q: torch.stack([F.grid_sample(
            c[None, None], torch.stack([q[:, 0] / (NX - 1), q[:, 1] / (NY - 1), q[:, 2] / (NZ - 1)], -1)[None, None, None] * 2 - 1,
            align_corners=True)[0, 0, 0, 0] for c in s.v], -1)
        at[live] = p + flow(p + flow(p) * 0.5)
        s.advect(1.0)
        s.fields["ink"] *= 0.994
        if step >= 18 and (step - 18) % ((STEPS - 19) // (FRAMES - 1)) == 0 and shot < FRAMES:
            np.save(out / f"{shot:02}.npy", draw(at[live], len(live)))
            shot += 1
            print(step, shot, float(s.v[1].abs().max()), flush=True)


def draw(p, n):
    """[3, CELL, CELL]: thickness, light from above, light from the lamp."""
    i = p.round().long()
    ok = ((i >= 0) & (i < torch.tensor([NX, NY, NZ]))).all(1)
    p, i = p[ok], i[ok]
    k = (i[:, 2] * NY + i[:, 1]) * NX + i[:, 0]
    grid = torch.bincount(k, minlength=NX * NY * NZ).float().view(NZ, NY, NX) * (NX * NY * NZ / GRAINS / 40)
    grid = F.avg_pool3d(grid[None, None], 3, 1, 1)[0, 0]
    above = light(grid, (-0.45, -1, -0.5), 0.10, reduce=1, steps=30, stride=2)
    front = light(grid, (0, 0, -1), 0.10, reduce=1, steps=30, stride=2)
    # The lamp: 24 stops from each cell to it.
    z, y, x = torch.meshgrid(*(torch.arange(m, dtype=torch.float32) for m in s_shape()), indexing="ij")
    lamp = LAMP
    way = torch.stack([lamp[0] - x, lamp[1] - y, lamp[2] - z], -1)
    far = way.norm(dim=-1)
    deep = torch.zeros_like(grid)
    for t in torch.linspace(0.04, 0.96, 24):
        q = torch.stack([(x + way[..., 0] * t) / (NX - 1), (y + way[..., 1] * t) / (NY - 1), (z + way[..., 2] * t) / (NZ - 1)], -1)
        deep += F.grid_sample(grid[None, None], q[None] * 2 - 1, align_corners=True)[0, 0]
    glow = torch.exp(-deep / 24 * far * 0.06) / (1 + (far / 13) ** 2)
    # The square of the picture: a part of the flow's own.
    left, top, part = VIEW
    sx, sy = (p[:, 0] / NX - left) * CELL / part, (p[:, 1] / NY - top) * CELL / part
    seen = (sx > 1) & (sx < CELL - 2) & (sy > 1) & (sy < CELL - 2)
    sx, sy, k = sx[seen], sy[seen], k[seen]
    x0, y0 = sx.floor().long().clamp(0, CELL - 2), sy.floor().long().clamp(0, CELL - 2)
    fx, fy = sx - x0, sy - y0
    see = front.flatten()[k]
    page = torch.zeros(4, CELL * CELL)
    for ox in (0, 1):
        for oy in (0, 1):
            w = (fx if ox else 1 - fx) * (fy if oy else 1 - fy)
            spot = (y0 + oy) * CELL + x0 + ox
            for c, value in enumerate((w, w * see, w * see * above.flatten()[k], w * see * glow.flatten()[k])):
                page[c].index_add_(0, spot, value)
    page = page.view(4, CELL, CELL).numpy() * (CELL * CELL / GRAINS / part**2)
    page = np.stack([0.7 * gaussian_filter(c, 0.8) + 0.3 * gaussian_filter(c, 2.4) for c in page])
    seen = np.maximum(page[1], 1e-4)
    return np.stack([page[0], page[2] / seen, page[3] / seen]).astype(np.float32)


LAMP = (70.6, 71.1, 38.0)
VIEW = (0.14, 0.20, 0.70)


def s_shape():
    return NZ, NY, NX


def srgb(v):
    v = np.clip(v, 0, 1)
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)


def pack(out: Path) -> None:
    from scrivened_steel_pack import SIGNS, strokes
    page = np.zeros((2048, 2048, 3), np.float32)
    y, x = np.mgrid[0:CELL, 0:CELL].astype(np.float32) / CELL * 2 - 1
    window = np.clip((1 - np.maximum(np.abs(x), np.abs(y))) / 0.2, 0, 1)
    window = window * window * (3 - 2 * window)
    for k in range(FRAMES):
        thick, above, lamp = np.load(out / f"{k:02}.npy")
        # Where it comes in it has no edge.
        body = (1 - np.exp(-np.maximum(thick, 0) * 0.5)) ** 1.25 * window * np.clip((0.84 - y) / 0.6, 0, 1) ** 1.5
        top, left = k // 4 * CELL, k % 4 * CELL
        page[top : top + CELL, left : left + CELL] = np.dstack([body, above * (body > 0.004), lamp * (body > 0.004)])
    # Signs: R the burning core, G the light round it, B how early the pen was there.
    rng = np.random.default_rng(7)
    y, x = np.mgrid[0:256, 0:256].astype(np.float32) / 255 - 0.5
    from scipy.spatial import cKDTree
    for k, which in enumerate((1, 4, 9, 13, 16, 18, 20, 24)):
        p, wide, when = strokes(SIGNS[which], rng)
        p = (p - (0, 0.5)) * 0.62
        far, near = cKDTree(p).query(np.dstack([x, -y]).reshape(-1, 2))
        far, near = far.reshape(256, 256), near.reshape(256, 256)
        rough = gaussian_filter(rng.standard_normal((256, 256)), 3) * 0.05
        core = np.clip(0.5 - (far - wide[near] * 0.75 + rough * 0.25) * 90, 0, 1)
        halo = np.exp(-far / 0.05) * np.clip((0.5 - np.maximum(np.abs(x), np.abs(y))) / 0.12, 0, 1)
        page[1792:, k * 256 : k * 256 + 256] = np.dstack([core, halo, when[near] * (halo > 0.01)])
    Image.fromarray((srgb(page) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)


if __name__ == "__main__":
    if sys.argv[1] == "sim":
        sim(Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 3)
    else:
        pack(Path(sys.argv[2]))
