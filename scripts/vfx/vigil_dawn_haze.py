"""Simulate Vigil Dawn's air (ADR 0200): morning light in turning dust.

    uv run --no-project --with torch --with pillow --with numpy --with scipy \
        --index-url https://download.pytorch.org/whl/cpu \
        --extra-index-url https://pypi.org/simple python -I \
        scripts/vfx/vigil_dawn_haze.py WORK_DIR [flow] [light] [pack]

A long body of dust round the blade, stirred by a slow flow (`fluid.py`) that
goes round along the blade, so it can be laid on one of any length. Light
comes out of eight cracks in the middle, each through its own ragged gap, and is
followed through the dust: the shafts and their breaks are the dust's own
shadows. Always on the processor; `flow` about three minutes, `light` two.

vigil-dawn-air.png, 2048 x 2048: the upper quarter is as vigil_dawn_pack.py
made it (its scraps are drawn, its rays no longer); under it 8 pictures that go
round, 256 x 1536 each, the blade up the middle: R how thick the dust, G the
light in it, B and alpha how far it goes until the next picture (right and up;
0.5 is still, all of the range is 0.25 of the breadth). The outer 16 rows go on
round.
"""
import math
import sys
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image
from scipy.ndimage import gaussian_filter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, composite, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/vigil-dawn-air.png"
# Along the blade, across it, away from the eye.
NX, NY, NZ = 384, 128, 72
FRAMES, LAP, STEPS, SPIN = 8, 4, 6, 50
RANGE = 0.25
CPU = torch.device("cpu")


def flow(work):
    sim = Fluid(NX, NY, NZ, CPU, seed=71, wrap_x=True)
    y, z = (sim.y - (NY - 1) / 2) / (NY / 2), (sim.z - (NZ - 1) / 2) / (NZ / 2)
    far = torch.sqrt(y * y + z * z)
    # It hangs in banks of unlike size, broad in places, drawn in at others.
    bulge = sim.noise(70, 2)
    body = smoothstep(0.72, 0.22, far + 0.22 * bulge)

    def banks():
        return smoothstep(0.25, 1.5, 0.95 * sim.noise(56, 2) + 0.55 * sim.noise(20, 2)) + 0.03
    clots = banks()
    sim.fields["d"] = body * clots
    wall = sim.sponge(9, "yz")
    drift = [torch.full(sim.n, 0.35), torch.zeros(sim.n), torch.zeros(sim.n)]
    kept = []
    for step in range(SPIN + (FRAMES + LAP) * STEPS):
        sim.stir(48, 0.1)
        sim.stir(20, 0.055)
        sim.confine(0.12, 1.0)
        # It turns slowly about the blade.
        turn = 0.02 * smoothstep(1.0, 0.4, far)
        sim.v[1] -= turn * z
        sim.v[2] += turn * y
        sim.v = [v * 0.97 for v in sim.v]
        sim.project()
        sim.advect(1.0, drift)
        if step % 8 == 0:
            # They change slowly: a little of a new lot each time.
            clots = clots * 0.75 + 0.25 * banks()
        d = sim.fields["d"] * wall
        sim.fields["d"] = d * 0.955 + body * clots * 0.075
        if step >= SPIN and (step - SPIN) % STEPS == 0:
            d = sim.fields["d"]
            alpha = 1 - torch.exp(-d * 0.16)
            go = [composite(alpha, v + w)[1] * STEPS / NY for v, w in zip(sim.v[:2], drift[:2])]
            kept.append((d.numpy().astype(np.float16), torch.stack(go).numpy()))
            print(step, float(d.max()), float(d.mean()), flush=True)
    np.savez(work / "haze.npz", d=np.stack([k[0] for k in kept]), go=np.stack([k[1] for k in kept]))


def shine(work):
    all_ = torch.from_numpy(np.load(work / "haze.npz")["d"].astype(np.float32))
    rng = np.random.default_rng(5)
    nz, ny, nx = NZ // 2, NY // 2, NX // 2
    z, y, x = torch.meshgrid(*(torch.arange(n, dtype=torch.float32) for n in (nz, ny, nx)), indexing="ij")
    many = 8
    places = (np.arange(many) + rng.uniform(-0.3, 0.3, many)) / many * nx
    strong = rng.uniform(0.35, 1.0, many) ** 1.2
    out = []
    for d in all_:
        low = F.avg_pool3d(d[None, None], 2)
        lit = torch.zeros(nz, ny, nx)
        for k in range(many):
            root = (float(places[k]), (ny - 1) / 2, (nz - 1) / 2)
            dx = (x - root[0] + nx / 2).remainder(nx) - nx / 2
            dy, dz = y - root[1], z - root[2]
            far = torch.sqrt(dx**2 + dy**2 + dz**2).clamp_min(0.7)
            # What of it the ragged gap lets through, by the way it goes: soft
            # folds of unlike breadth, the same in every picture.
            own = np.random.default_rng(100 + k)
            a, b = torch.atan2(dy, dx), dz / far
            gap = sum(w * torch.sin(n * a + own.uniform(0, 6.3) + own.uniform(-2.5, 2.5) * b * n / 4)
                      for n, w in [(2, 0.5), (3, 0.6), (5, 0.6), (7, 0.45), (11, 0.28), (17, 0.14)])
            # Out to the sides, hardly along the blade: no stars.
            gap = (smoothstep(-0.1, 1.5, gap) + 0.03) * (0.12 + 0.88 * (1 - (dx / far) ** 2) ** 1.5)
            depth = torch.zeros_like(far)
            for s in np.linspace(0.04, 0.96, 26):
                gx = (root[0] + dx * s).remainder(nx) / (nx - 1) * 2 - 1
                grid = torch.stack([gx, (root[1] + dy * s) / (ny - 1) * 2 - 1, (root[2] + dz * s) / (nz - 1) * 2 - 1], -1)[None]
                depth += F.grid_sample(low, grid, align_corners=True, padding_mode="zeros")[0, 0]
            through = torch.exp(-depth * far / 26 * 0.42)
            lit += strong[k] * gap * through * (9 / (far + 9)) ** 1.1
        lit = F.interpolate(lit[None, None], size=d.shape, mode="trilinear", align_corners=False)[0, 0]
        # And the day's own light from above, so that every bank has its dark
        # side; lit through what goes on round the ends, too.
        day = light(torch.cat([d[..., -64:], d, d[..., :64]], -1), (0.7, -0.5, -0.35), 0.16)[..., 64:-64]
        lit = lit * 1.6 + 0.16 * day * day
        alpha = 1 - torch.exp(-d * 0.16)
        cover, seen = composite(alpha, lit)
        out.append(torch.stack([cover, seen]).numpy())
        print(float(cover.max()), float(seen.max()), flush=True)
    np.save(work / "lit.npy", np.stack(out))


def pack(work):
    lit, go = np.load(work / "lit.npy"), np.load(work / "haze.npz")["go"]
    all_ = np.concatenate([lit, go], 1)
    for j in range(LAP):
        share = (j + 1) / (LAP + 1)
        all_[j] = all_[FRAMES + j] * (1 - share) + all_[j] * share
    all_ = all_[:FRAMES]
    # vigil_dawn_pack.py's own picture, kept, for this takes its place.
    if not (work / "before.png").exists():
        (work / "before.png").write_bytes(OUT.read_bytes())
    page = np.asarray(Image.open(work / "before.png").convert("RGB"), np.float32) / 255
    top_c, top_l = np.percentile(all_[:, 0], 99.7), np.percentile(all_[:, 1], 99.5)
    sheet = np.zeros((2048, 2048, 4), np.float32)
    sheet[..., 2:] = 0.5
    for f, (cover, seen, up, right) in enumerate(all_):
        def upright(p, size, soft=0.0):
            p = gaussian_filter(p, soft, mode=("nearest", "wrap")) if soft else p
            p = np.hstack([p[:, -12:], p, p[:, :12]])
            p = np.asarray(Image.fromarray(p.astype(np.float32)).resize((round(size * p.shape[1] / NX), 256), Image.BICUBIC))
            cut = round(size * 12 / NX) - 16
            return p[:, cut : cut + size + 32].T[::-1]
        size = 1504
        x = (np.arange(256) + 0.5) / 128 - 1
        edge = np.clip((1 - np.abs(x)) / 0.12 - 0.15, 0, 1)[None]
        cell = np.dstack([upright(cover / top_c, size).clip(0, 1) * edge, upright(seen / top_l, size),
                          0.5 + upright(right, size, 4) / RANGE, 0.5 + upright(up, size, 4) / RANGE])
        sheet[512:, f * 256 : (f + 1) * 256] = cell
    sheet = sheet.clip(0, 1)
    rgb = sheet[..., :3]
    sheet[..., :3] = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    # The eight scraps, in one row of 256.
    half = page.shape[1] // 4
    for k in range(8):
        r, c = divmod(k, 4)
        cut = Image.fromarray((page[r * half : (r + 1) * half, c * half : (c + 1) * half] * 255).astype(np.uint8)).resize((256, 256), Image.LANCZOS)
        sheet[:256, k * 256 : (k + 1) * 256, :3] = np.asarray(cut, np.float32) / 255
    Image.fromarray((sheet * 255 + 0.5).astype(np.uint8), "RGBA").save(OUT, optimize=True)
    c, g = (np.where(sheet[512:, :1024, i] <= 0.04045, sheet[512:, :1024, i] / 12.92, ((sheet[512:, :1024, i] + 0.055) / 1.055) ** 2.4) for i in (0, 1))
    glow = (c * (0.05 + g))[..., None] * np.array([1.6, 1.0, 0.45]) + (1 - c * 0.5)[..., None] * 0.12
    Image.fromarray((glow.clip(0, 1) ** (1 / 2.2) * 255).astype(np.uint8)).save(work / "haze.png")


if __name__ == "__main__":
    torch.set_num_threads(4)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, do in (("flow", flow), ("light", shine), ("pack", pack)):
        if name in sys.argv[2:] or not sys.argv[2:]:
            do(folder)
