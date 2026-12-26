"""Simulate and pack the low flames on Ember Temper's hot edge (ADR 0200).

    ~/dev/Hunyuan3D-2/.venv/bin/python scripts/vfx/ember_flames.py OUTDIR

Gas from the fluid solver of the effect flipbooks (fluid.py), over a long bed
that burns in places and dies down in others, wrapped round from end to end.
Hot gas rises and is drawn thin; what cools goes out. 32 frames that loop: the
bed's fuel goes round, and the end is laid over the beginning along a front
that rises with the gas, so nothing shows twice.

ember-temper-fringe.png  2048 x 2048, two columns of 16 rows of frames, down
the first and then the second; each frame 1024 x 128, across is along the edge
and goes round, its bottom row the edge. sRGB file used as numbers: R how hot,
G how much flame there is, B 0. OUTDIR gets a picture to look at.
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, device, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/ember-temper-fringe.png"
NX, NY, NZ = 768, 128, 40
FRAMES, LEAD, OVER, STEPS = 32, 40, 14, 5
DRAFT = 4.0
TALL = 96  # what of the box's height is kept, its foot at the bed


def main():
    dev = device()
    sim = Fluid(NX, NY, NZ, dev, seed=31, wrap_x=True)
    up = NY - 1 - sim.y - 16  # how high over the bed
    sides = sim.sponge(8, "yz")
    sim.v[1] -= DRAFT
    sim.fields["heat"] = torch.zeros(sim.n, device=dev)
    dt = 1.0 / STEPS
    # Where along it the bed burns: long waves that go round in space and time.
    rng = np.random.default_rng(8)
    waves = [(int(rng.integers(2, 24)), int(rng.integers(-2, 3)), rng.uniform(0, 6.283), rng.uniform(0.4, 1)) for _ in range(16)]
    torn = [sim.noise(9, 3, 0.6) for _ in range(2)]
    frames = []
    for frame in range(LEAD + FRAMES + OVER):
        for s in range(STEPS):
            t = (frame - LEAD + s * dt) / FRAMES * 2 * math.pi
            fuel = sum(a * torch.sin(k * sim.x / NX * 2 * math.pi + w * t + p) for k, w, p, a in waves) / 3.2
            burns = 0.22 + 0.78 * smoothstep(-0.5, 0.9, fuel)
            grain = torn[0] * math.cos(2 * t) + torn[1] * math.sin(2 * t)
            depth = ((sim.z - NZ / 2) / 5.5) ** 2
            bed = smoothstep(1.0, 0.2, (up / 5.0) ** 2 + depth + 0.5 * grain - 0.6 * burns + 0.3) * burns
            heat = sim.fields["heat"]
            sim.fields["heat"] = torch.maximum(heat, heat + (bed * 1.1 - heat) * 0.5)
            heat = sim.fields["heat"]
            # y runs down: hot gas goes up.
            sim.v[1] -= heat * 0.9 * dt
            mask = smoothstep(0.03, 0.3, heat)
            if s % 2 == 0:
                sim.stir(26, 0.34, mask)
                sim.stir(11, 0.12, mask)
            sim.confine(0.45, dt, mask)
            hold = math.exp(-dt * 0.05)
            # A draft upward through all of it pulls the flames out thin.
            sim.v[0] = sim.v[0] * hold * sides
            sim.v[1] = -DRAFT + (sim.v[1] + DRAFT) * hold * sides
            sim.v[2] = sim.v[2] * hold * sides
            sim.project()
            sim.advect(dt)
            heat = sim.fields["heat"]
            cool = 0.05 + 0.045 * smoothstep(20, 80, up)
            sim.fields["heat"] = ((heat - cool * dt * (0.4 + 1.2 * (1 - heat).clamp(0, 1))) * sides).clamp(0, 1.2)
        if frame >= LEAD:
            heat = sim.fields["heat"]
            # Flame is a sheet where the gas burns, clear inside where it is
            # not mixed yet: brightest at a middling heat.
            sheet = smoothstep(0.12, 0.34, heat) * (1 - 0.55 * smoothstep(0.7, 1.0, heat))
            much = 1 - torch.exp(-sheet.sum(0) * 0.17)
            warm = (sheet * heat).sum(0) / sheet.sum(0).clamp(min=1e-4)
            foot = NY - 16
            frames.append(torch.stack([warm, much])[:, foot - TALL : foot].cpu())
            if frame % 10 == 0:
                print(frame, float(sim.v[1].min()), float(much.mean()), flush=True)
    rows = (TALL - 1 - torch.arange(TALL, dtype=torch.float32))[None, :, None]
    for i in range(OVER):
        front = -14 + (TALL + 34) * (i + 0.5) / OVER
        old = 1 - smoothstep(front - 14, front + 14, rows)
        frames[i] = frames[i] * old + frames[i + FRAMES] * (1 - old)
    sheet = np.zeros((2048, 2048, 3), np.uint8)
    for i in range(FRAMES):
        f = torch.nn.functional.interpolate(frames[i][None], size=(128, 1024), mode="bicubic", align_corners=False)[0].clamp(0, 1).numpy()
        f[1] = np.clip((f[1] - 0.03) / 0.9, 0, 1)
        # Nothing at the top of a frame: its neighbor must not show.
        f[1] *= np.clip(np.arange(128) / 26, 0, 1)[:, None] ** 1.3
        y, x = (i % 16) * 128, (i // 16) * 1024
        sheet[y : y + 128, x : x + 1024, 0] = f[0] * (f[1] > 0) * 255 + 0.5
        sheet[y : y + 128, x : x + 1024, 1] = f[1] * 255 + 0.5
    Image.fromarray(sheet).save(OUT, optimize=True)
    # As the shader colors it, every fourth frame.
    d = sheet.astype(np.float32) / 255
    h, m = d[..., :1], d[..., 1:2]
    fire = np.concatenate([np.clip(2.2 * h, 0, 2), 1.5 * h**2, 0.45 * h**4], 2) * m * 1.6
    fire = np.clip(fire / (1 + 0.5 * fire), 0, 1) ** (1 / 2.2)
    look = np.vstack([fire[(k % 16) * 128 : (k % 16) * 128 + 128, (k // 16) * 1024 : (k // 16) * 1024 + 1024] for k in range(0, 32, 4)])
    Image.fromarray((look * 255).astype(np.uint8)).save(Path(sys.argv[1]) / "ember-flames.png")


main()
