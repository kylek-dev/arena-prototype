"""Simulate and pack the fire in the air round Ember Temper (ADR 0200).

    ~/dev/Hunyuan3D-2/.venv/bin/python scripts/vfx/ember-temper_air.py OUTDIR [DRAFT]

One free-standing fire from the fluid solver of the effect flipbooks
(fluid.py): gas burns off a short bed, rises, is drawn out,
tears loose and goes out; what has burnt goes on as thin smoke. 32 pictures
that loop, the end laid over the beginning along a front that rises with the
gas. The shader sets several round the blade, each at another age and girth.

ember-temper-air.png  2048 x 2048 RGBA, 8 x 4 frames of 256 x 512, along the
rows; the bed is an eighth above a frame's foot. sRGB file used as numbers:
R how hot, G how much flame, B light on the smoke, A how much smoke. DRAFT (a
number over 1) solves it that many times coarser. OUTDIR gets a picture.
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, device, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/ember-temper-air.png"
COARSE = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
NX, NY, NZ = (int(n / COARSE / 8) * 8 for n in (160, 320, 72))
U = NY / 320  # a cell of the full solve, in cells of this one
FRAMES, LEAD, OVER, STEPS = 32, 30, 12, 4
LIFT = 10 * U
# The air drawn in from the sides pulls the fire out long: how fast (a frame).
DRAWN = 0.035


def main():
    torch.set_num_threads(6)
    dev = device()
    sim = Fluid(NX, NY, NZ, dev, seed=5)
    foot = NY * 7 / 8
    up = foot - sim.y
    sides = sim.sponge(int(9 * U) + 2)
    for name in ("heat", "smoke"):
        sim.fields[name] = torch.zeros(sim.n, device=dev)
    dt = 1.0 / STEPS
    torn = [sim.noise(12 * U, 3, 0.6) for _ in range(2)]
    x, z = (sim.x - NX / 2) / U, (sim.z - NZ / 2) / U
    drawn = [-DRAWN * x * U, -DRAWN * up.clamp(min=0), -DRAWN * 0.5 * z * U]
    drawn = [d.expand(sim.n) for d in drawn]
    frames = []
    for frame in range(LEAD + FRAMES + OVER):
        for s in range(STEPS):
            t = (frame - LEAD + s * dt) / FRAMES * 2 * math.pi
            # Four beds that flare in turn and shift: the tongues.
            fuel = torch.zeros(1, device=dev)
            for k, (at, deep, girth) in enumerate([(-30, 4, 11), (-9, -5, 14), (12, 5, 12), (32, -3, 10)]):
                flares = 0.62 + 0.38 * math.sin((1 + k % 2) * t + k * 2.4)
                far = ((x - at - 4 * math.sin(t + k)) / girth) ** 2 + ((z - deep) / 9) ** 2 + (up / U / 9) ** 2
                fuel = fuel + flares * torch.exp(-far * 1.3)
            grain = torn[0] * math.cos(2 * t) + torn[1] * math.sin(2 * t)
            bed = smoothstep(0.3, 0.62, fuel * (1 + 0.3 * grain))
            heat = sim.fields["heat"]
            sim.fields["heat"] = heat = torch.maximum(heat, heat + (bed * 1.15 - heat) * 0.6)
            smoke = sim.fields["smoke"]
            # Smoke is what the fire turns into as it cools.
            sim.fields["smoke"] = smoke = smoke + dt * 0.35 * smoothstep(0.05, 0.16, heat) * smoothstep(0.36, 0.2, heat)
            sim.v[1] -= (heat * 0.42 + smoke * 0.05) * U * dt
            mask = smoothstep(0.03, 0.3, heat + smoke * 0.4)
            if s % 2 == 0:
                # The air it burns in is never still: that tears it.
                calm = 0.35 + 0.65 * mask
                sim.stir(56 * U, 0.85 * U, calm)
                sim.stir(26 * U, 0.6 * U, calm)
                sim.stir(12 * U, 0.25 * U, calm)
            sim.confine(0.22 * U, dt, mask)
            hold = math.exp(-dt * 0.04)
            sim.v[0] = sim.v[0] * hold * sides
            sim.v[1] = -LIFT + (sim.v[1] + LIFT) * hold * sides
            sim.v[2] = sim.v[2] * hold * sides
            sim.project()
            sim.advect(dt, drawn)
            heat = sim.fields["heat"]
            cool = 0.055 + 0.03 * smoothstep(60 * U, 230 * U, up)
            sim.fields["heat"] = ((heat - cool * dt * (0.45 + 1.1 * (1 - heat).clamp(0, 1))) * sides).clamp(0, 1.3)
            sim.fields["smoke"] = (sim.fields["smoke"] * (1 - 0.035 * dt) * sides).clamp(0, 2)
        if frame >= LEAD:
            heat, smoke = sim.fields["heat"], sim.fields["smoke"]
            # Flame is a sheet where the gas burns, thinner inside.
            sheet = smoothstep(0.1, 0.3, heat) * (1 - 0.6 * smoothstep(0.65, 1.0, heat))
            much = 1 - torch.exp(-sheet.sum(0) * 0.085 / U)
            warm = (sheet * heat).sum(0) / sheet.sum(0).clamp(min=1e-4)
            dark = 1 - torch.exp(-smoke.sum(0) * 0.09 / U)
            lit = light(smoke, (-0.5, -0.8, -0.5), 0.12 / U, steps=20)
            lit = (lit * smoke).sum(0) / smoke.sum(0).clamp(min=1e-4)
            frames.append(torch.stack([warm, much, lit, dark]).cpu())
            if frame % 8 == 0:
                print(frame, float(sim.v[1].min()) / U, float(much.mean()), float(dark.mean()), flush=True)
    rows = up[0, :, 0].cpu()[None, :, None] / U
    for i in range(OVER):
        front = -30 + 340 * (i + 0.5) / OVER
        old = 1 - smoothstep(front - 26, front + 26, rows)
        frames[i] = frames[i] * old + frames[i + FRAMES] * (1 - old)
    sheet = np.zeros((2048, 2048, 4), np.uint8)
    foot_soft = np.clip((452 - np.arange(512)) / 95, 0, 1)[:, None] ** 1.5
    soft = np.minimum(np.clip(np.arange(256) / 30, 0, 1), np.clip(np.arange(256)[::-1] / 30, 0, 1))[None] * np.clip(np.arange(512) / 90, 0, 1)[:, None]
    for i in range(FRAMES):
        f = torch.nn.functional.interpolate(frames[i][None, :, :, NX // 8 : -NX // 8], size=(512, 256), mode="bicubic", align_corners=False)[0].clamp(0, 1).numpy()
        f[1] = np.clip((f[1] - 0.02) / 0.95, 0, 1) * soft * foot_soft
        f[3] = np.clip((f[3] - 0.015) / 0.95, 0, 1) * soft
        y, x0 = (i // 8) * 512, (i % 8) * 256
        sheet[y : y + 512, x0 : x0 + 256] = (np.moveaxis(f, 0, 2) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(sheet).save(OUT, optimize=True)
    d = sheet.astype(np.float32) / 255
    h, m, s = d[..., :1], d[..., 1:2], d[..., 3:]
    fire = np.concatenate([2.4 * h * h + 0.35 * h, 1.7 * h**3.6, 0.6 * h**7], 2) * m * 2
    ground = np.full_like(fire, 0.13)
    look = ground * (1 - 0.6 * s) * (1 - 0.5 * m) + s * 0.6 * (0.02 + 0.06 * d[..., 2:3]) + fire
    look = np.clip(look / (1 + 0.4 * look), 0, 1) ** (1 / 2.2)
    Image.fromarray((look * 255).astype(np.uint8)).save(Path(sys.argv[1]) / "ember-air.png")


main()
