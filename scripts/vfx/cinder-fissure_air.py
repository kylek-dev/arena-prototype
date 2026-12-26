"""Simulate and pack the ash cloud round Cinder Fissure (ADR 0200).

    ~/dev/Hunyuan3D-2/.venv/bin/python scripts/vfx/cinder-fissure_air.py OUTDIR CRUMBS.png

One burst of black ash out of a hot crack, solved with the fluid solver of the
effect flipbooks (fluid.py): it wells up, rolls over on itself, and frays.
Its hot heart lights it from inside, so the creases between its lobes glow and
its skin stays black. The shader draws many such clouds, each at another age.

cinder-fissure-air.png  2040 x 2040 RGBA, 5 x 5 cells of 408: 24 pictures of
the cloud's life, along the rows; R the light from inside, G daylight on it, B
the light of the melt below it, A how much of it hides what is behind. sRGB file used
as numbers. The last cell is CRUMBS.png (scripts/vfx/cinder_crumbs.py), the
sixteen crumbs of rock, as colors, with their own cover. OUTDIR gets a picture.
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, composite, device, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/cinder-fissure-air.png"
N, NZ = 176, 144
FRAMES, CELL, STEPS = 24, 408, 7
LONG = 3.5  # time from picture to picture


def blur(f, cells):
    spectrum = torch.fft.rfftn(f)
    kz = torch.fft.fftfreq(f.shape[0], device=f.device)[:, None, None]
    ky = torch.fft.fftfreq(f.shape[1], device=f.device)[None, :, None]
    kx = torch.fft.rfftfreq(f.shape[2], device=f.device)[None, None]
    return torch.fft.irfftn(spectrum * torch.exp(-2 * (math.pi * cells) ** 2 * (kx**2 + ky**2 + kz**2)), s=f.shape).clamp(min=0)


def main():
    dev = device()
    sim = Fluid(N, N, NZ, dev, seed=17)
    sides = sim.sponge(12)
    for name in ("ash", "heat"):
        sim.fields[name] = torch.zeros(sim.n, device=dev)
    x, y, z = sim.x - N / 2, sim.y - N * 0.62, sim.z - NZ / 2
    rng = np.random.default_rng(4)
    # Several mouths of one crack, that do not give at once.
    mouths = [(rng.uniform(-30, 30), rng.uniform(-10, 14), rng.uniform(-20, 20), rng.uniform(13, 21), rng.uniform(0, 5)) for _ in range(7)]
    rough = sim.noise(13, 3, 0.6)
    dt = LONG / STEPS
    went = 0.0
    frames = []
    for frame in range(FRAMES + 2):
        for s in range(STEPS):
            t = frame * LONG + s * dt
            fresh = torch.zeros(sim.n, device=dev)
            for mx, my, mz, girth, late in mouths:
                strong = math.exp(-(((t - late * 3 - 5) / 7) ** 2)) if t < 34 else 0.0
                far = torch.sqrt((x - mx) ** 2 + ((y - my) * 1.2) ** 2 + (z - mz) ** 2) / girth + 0.28 * rough
                fresh = torch.maximum(fresh, smoothstep(1.0, 0.55, far) * strong)
            sim.fields["ash"] = torch.maximum(sim.fields["ash"], fresh)
            sim.fields["heat"] = torch.maximum(sim.fields["heat"], fresh)
            ash, heat = sim.fields["ash"], sim.fields["heat"]
            sim.v[1] -= (0.30 * heat + 0.05 * ash) * dt
            mask = smoothstep(0.02, 0.3, ash)
            if s % 3 == 0:
                sim.stir(30, 0.38, mask)
                sim.stir(13, 0.22, mask)
            sim.confine(0.42, dt, mask)
            swell = fresh * 0.05
            sim.v = [c * math.exp(-0.03 * dt) * sides for c in sim.v]
            sim.project(swell - swell.mean())
            # The picture rises with the cloud.
            where = float((ash * sim.y).sum() / ash.sum().clamp(min=1))
            went = 0.7 * went + 0.3 * max(0.0, (N * 0.5 - where) * 0.12 - float((ash * sim.v[1]).sum() / ash.sum().clamp(min=1)))
            follow = went * min(1.0, t / 20)
            sim.advect(dt, [torch.zeros_like(ash), torch.full_like(ash, follow), torch.zeros_like(ash)])
            sim.fields["ash"] = (sim.fields["ash"] * (1 - 0.007 * dt) * sides).clamp(0, 1.4)
            # Its skin goes cold first, where it meets the air.
            open_air = (1 - blur(sim.fields["ash"], 2.5)).clamp(0, 1)
            sim.fields["heat"] = (sim.fields["heat"] * (1 - (0.022 + 0.2 * open_air) * dt) * sides).clamp(0, 1.4)
        if frame < 2:
            continue
        age = (frame - 2) / (FRAMES - 1)
        ash, heat = sim.fields["ash"], sim.fields["heat"]
        dense = ash * smoothstep(0.0, 0.16, ash)
        alpha = 1 - torch.exp(-dense * 0.5)
        # The heart's light goes a little way through the ash.
        hot = heat**1.6 * smoothstep(0.1, 0.5, heat)
        inner = (0.5 * blur(hot, 3) + 0.8 * blur(hot, 8) + 0.5 * blur(hot, 18)) 
        day = light(dense, (-0.5, -0.8, -0.45), 0.22, steps=36)
        cover, _ = composite(alpha, day)
        # The eye sees its fire deeper than its skin: light finds a way out.
        seen, glows = composite(1 - torch.exp(-dense * 0.13), inner)
        glows = glows * seen
        _, lit = composite(alpha, day)
        # The melt it came out of shines on its underside and through its rims.
        _, melt = composite(alpha, light(dense, (0.1, 1.0, 0.05), 0.12, steps=36))
        m = N // 12
        frames.append(torch.stack([glows, lit, melt, cover])[:, m : N - m, m : N - m].cpu())
        if frame % 4 == 0:
            print(frame, round(age, 2), float(cover.mean()), float(glows.max()), follow, flush=True)
    top = max(float(f[0].max()) for f in frames)
    sheet = np.zeros((CELL * 5, CELL * 5, 4), np.uint8)
    edge = np.clip(np.minimum(np.arange(CELL), np.arange(CELL)[::-1]) / 34 - 0.15, 0, 1)
    edge = edge[:, None] * edge[None]
    for i, f in enumerate(frames):
        f = torch.nn.functional.interpolate(f[None], size=(CELL, CELL), mode="bicubic", align_corners=False)[0].clamp(min=0).numpy()
        f[0] = (f[0] / top) ** 0.6
        f[3] = np.clip(f[3] * 1.04 - 0.02, 0, 1) * edge
        r, c = divmod(i, 5)
        sheet[r * CELL : (r + 1) * CELL, c * CELL : (c + 1) * CELL] = (np.moveaxis(f.clip(0, 1), 0, 2) * 255 + 0.5).astype(np.uint8)
    crumbs = np.asarray(Image.open(sys.argv[2]).convert("RGB").resize((CELL, CELL), Image.LANCZOS))
    most = crumbs.max(2).astype(np.float32)
    sheet[4 * CELL :, 4 * CELL :, :3] = crumbs
    sheet[4 * CELL :, 4 * CELL :, 3] = np.clip((most - 9) / 10, 0, 1) * 255
    Image.fromarray(sheet).save(OUT, optimize=True)
    d = sheet.astype(np.float32) / 255
    ground = 0.13
    g = d[..., :1] ** 1.6
    look = ground * (1 - d[..., 3:]) + d[..., 3:] * (0.004 + 0.12 * d[..., 1:2] + g * np.array([0.8, 0.15, 0.02]) + d[..., 2:3] ** 1.5 * np.array([0.25, 0.06, 0.01]))
    look = np.clip(look / (1 + 0.3 * look), 0, 1) ** (1 / 2.2)
    Image.fromarray((look * 255).astype(np.uint8)).save(Path(sys.argv[1]) / "cinder-air.png")


main()
