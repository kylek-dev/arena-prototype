"""Simulate and pack the storm of ash round Ashen Shroud (ADR 0200).

    ~/dev/Hunyuan3D-2/.venv/bin/python scripts/vfx/ashen-shroud_air.py OUTDIR FLAKES.png

Charcoal smoke that turns round the blade, solved with the fluid solver of the
effect flipbooks (fluid.py): it is fed in rags all round, and as the inside
turns faster than the outside they are drawn out into bands and torn. The half
behind the blade and the half before it are seen apart, so the shader can draw
one behind the steel and one, thin, before it. 24 pictures that loop.

ashen-shroud-air.png  2048 x 2048 RGBA. Above, 8 x 3 frames of 256 x 512, the
blade's axis up the middle: R light on the half behind, G its cover, B light on
the half before, A its cover. Below, FLAKES.png (scripts/vfx/ashen_flakes.py),
sixteen flakes of ash, 8 x 2 of 256, as colors, with their own cover. sRGB file
used as numbers above. OUTDIR gets a picture.
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, composite, device, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/ashen-shroud-air.png"
NX, NY = 160, 320
FRAMES, LEAD, OVER, STEPS = 24, 34, 12, 4
TURN = 0.17  # how far it turns from picture to picture near the blade (rad)


def main():
    dev = device()
    sim = Fluid(NX, NY, NX, dev, seed=23)
    sides = sim.sponge(9, "xz") * sim.sponge(18, "y")
    x, z = (sim.x - NX / 2).expand(sim.n), (sim.z - NX / 2).expand(sim.n)
    y = sim.y.expand(sim.n)
    far = torch.sqrt(x**2 + z**2)
    turn = TURN * (0.35 + 0.9 * torch.exp(-((far / 46) ** 2)))
    # Its own turning, that the flow need not make up; and a slow way up.
    swirl = [-turn * z, torch.full_like(x, -0.9), turn * x]
    sim.fields["ash"] = torch.zeros(sim.n, device=dev)
    rags = [sim.noise(34, 3, 0.62) for _ in range(2)]
    # Fed in a wall round the blade, wider and nearer by turns along it.
    wall = 34 + 11 * torch.sin(y / 320 * 6.283 * 1.5 + 1.0) + 5 * torch.sin(y / 320 * 6.283 * 3.7)
    ring = torch.exp(-(((far - wall) / 13) ** 2)) * smoothstep(4, 90, y) * smoothstep(NY - 4, NY - 90, y)
    # In two arms that wind up round it, the one fuller than the other.
    around = torch.atan2(z, x)
    dt = 1.0 / STEPS
    frames = []
    for frame in range(LEAD + FRAMES + OVER):
        for s in range(STEPS):
            t = (frame - LEAD + s * dt) / FRAMES * 2 * math.pi
            grain = rags[0] * math.cos(t) + rags[1] * math.sin(t)
            arms = torch.cos(around - y / 320 * 6.283 * 1.6 - t) + 0.7 * torch.cos(2 * around + y / 320 * 6.283 * 1.1 - 2 * t)
            feed = ring * smoothstep(0.55, 1.2, 0.8 * grain + 0.75 * arms)
            sim.fields["ash"] = sim.fields["ash"] + (feed - sim.fields["ash"]).clamp(min=0) * 0.5 * dt
            ash = sim.fields["ash"]
            mask = smoothstep(0.02, 0.25, ash)
            if s % 2 == 0:
                sim.stir(44, 0.26)
                sim.stir(20, 0.26)
                sim.stir(9, 0.05)
            sim.confine(0.6, dt, mask)
            sim.v = [c * math.exp(-0.05 * dt) * sides for c in sim.v]
            sim.project()
            sim.advect(dt, swirl)
            sim.fields["ash"] = (sim.fields["ash"] * (1 - 0.055 * dt) * sides).clamp(0, 1.2)
        if frame < LEAD:
            continue
        ash = sim.fields["ash"]
        dense = ash * smoothstep(0.05, 0.3, ash)
        day = light(dense, (-0.6, -0.75, -0.55), 0.3, steps=30)
        alpha = 1 - torch.exp(-dense * 0.75)
        parts = []
        for half in (z > 0, z <= 0):  # z goes away from the eye
            cover, lit = composite(alpha * half, day)
            parts += [lit, cover]
        frames.append(torch.stack(parts).cpu())
        if frame % 6 == 0:
            print(frame, [round(float(p.mean()), 3) for p in parts], flush=True)
    for i in range(OVER):
        old = 1 - smoothstep(0, 1, torch.tensor((i + 0.5) / OVER))
        frames[i] = frames[i + FRAMES] * old + frames[i] * (1 - old)
    sheet = np.zeros((2048, 2048, 4), np.uint8)
    soft = np.clip(np.minimum(np.arange(256), np.arange(256)[::-1]) / 36, 0, 1)[None] * np.clip(np.minimum(np.arange(512), np.arange(512)[::-1]) / 60, 0, 1)[:, None]
    for i in range(FRAMES):
        f = torch.nn.functional.interpolate(frames[i][None], size=(512, 256), mode="bicubic", align_corners=False)[0].clamp(0, 1).numpy()
        f[1] = np.clip(f[1] * 1.05 - 0.02, 0, 1) * soft
        f[3] = np.clip(f[3] * 1.05 - 0.02, 0, 1) * soft
        r, c = divmod(i, 8)
        sheet[r * 512 : (r + 1) * 512, c * 256 : (c + 1) * 256] = (np.moveaxis(f, 0, 2) * 255 + 0.5).astype(np.uint8)
    flakes = np.asarray(Image.open(sys.argv[2]).convert("RGB"))
    for k in range(16):
        one = flakes[k // 4 * 256 : k // 4 * 256 + 256, k % 4 * 256 : k % 4 * 256 + 256]
        r, c = 1536 + k // 8 * 256, k % 8 * 256
        sheet[r : r + 256, c : c + 256, :3] = one
        sheet[r : r + 256, c : c + 256, 3] = np.clip((one.max(2).astype(np.float32) - 12) / 26, 0, 1) * 255
    Image.fromarray(sheet).save(OUT, optimize=True)
    d = sheet[:1536].astype(np.float32) / 255
    look = np.full(d.shape[:2], 0.2, np.float32)
    for lit, cover in ((d[..., 0], d[..., 1]), (d[..., 2], d[..., 3] * 0.35)):
        look = look * (1 - cover) + cover * (0.01 + 0.4 * lit**1.4)
    Image.fromarray((np.clip(look, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)).save(Path(sys.argv[1]) / "ashen-air.png")


main()
