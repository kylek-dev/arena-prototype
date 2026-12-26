"""Simulate Geodeheart's air (ADR 0200): ground crystal in a slow swirl.

    uv run --no-project --with torch --with pillow --with numpy --with scipy \
        --index-url https://download.pytorch.org/whl/cpu \
        --extra-index-url https://pypi.org/simple python -I \
        scripts/vfx/geodeheart_dust.py WORK_DIR [flow] [pack]

Mineral dust wells up in heaps beside the blade and is drawn out into arms that
curl round it and climb (`fluid.py`, going round along the blade); 90,000 grains ride in it, each
with facets that catch the sun as it tumbles. Always on the processor, about
four minutes.

geodeheart-air.png, 2048 x 2048, all but the last rows 8 pictures that go
round, 256 wide each, the blade up the middle: rows 0 to 1023 the half of the
swirl behind the blade, 1024 to 1791 the half before it. R how thick, G the
light on it, B and alpha how far it goes until the next picture (right and up;
0.5 is still, all of the range is 0.25 of the breadth). The outer 16 rows go on
round. Rows 1792 to 2047: eight crumbs of broken geode: R and G which way the
surface looks (right, up), B 0.2 rock to 1 crystal, alpha whole or nothing.
"""
import sys
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/geodeheart-air.png"
# Along the blade, across it, away from the eye.
NX, NY, NZ = 256, 96, 96
FRAMES, LAP, STEPS, SPIN = 8, 4, 5, 60
RANGE = 0.25
GRAINS = 90_000
CPU = torch.device("cpu")


def flow(work):
    sim = Fluid(NX, NY, NZ, CPU, seed=23, wrap_x=True)
    y, z = (sim.y - (NY - 1) / 2) / (NY / 2), (sim.z - (NZ - 1) / 2) / (NZ / 2)
    far = torch.sqrt(y * y + z * z)
    round_ = torch.atan2(z, y)
    along = sim.x / NX * 2 * np.pi
    # A few heaps of it well up beside the blade, on a wide screw round it, of
    # unlike size; each is drawn out into an arm that curls round the blade.
    broad = sim.noise(60, 2)
    ring = smoothstep(0.14, 0.4, far) * smoothstep(0.86, 0.45, far + 0.1 * broad)
    screw = 0.5 + 0.5 * torch.cos(2 * along - round_ + 0.8 * broad)
    heaps = smoothstep(0.55, 1.5, 0.9 * sim.noise(46, 1) + 0.45 * sim.noise(19, 2) + 1.5 * screw - 0.75)
    source = ring * heaps
    # Round the blade, faster nearer to it, and slowly on along it.
    pace = 1.15 * smoothstep(0.0, 0.3, far) / (0.35 + far)
    wind = [torch.full(sim.n, 0.22), (-pace * z / far.clamp_min(0.05)).expand(sim.n).clone(), (pace * y / far.clamp_min(0.05)).expand(sim.n).clone()]
    sim.fields["d"] = source.clone()
    wall = sim.sponge(6, "yz")
    chance = torch.cumsum((source.flatten() + 0.004).double(), 0)
    luck = torch.Generator().manual_seed(3)

    def born(many):
        at = torch.searchsorted(chance, torch.rand(many, generator=luck, dtype=torch.float64) * chance[-1]).clamp_max(len(chance) - 1)
        return torch.stack([at % NX, (at // NX) % NY, at // (NX * NY)], -1).float() + torch.rand((many, 3), generator=luck) - 0.5
    spots = born(GRAINS)
    kept = []
    for step in range(SPIN + (FRAMES + LAP) * STEPS):
        sim.stir(36, 0.085)
        sim.stir(17, 0.045)
        sim.confine(0.1, 1.0)
        sim.v = [v * 0.96 for v in sim.v]
        sim.project()
        sim.advect(1.0, wind)
        grid = torch.stack([spots[:, 0] / (NX - 1) * 2 - 1, spots[:, 1] / (NY - 1) * 2 - 1, spots[:, 2] / (NZ - 1) * 2 - 1], -1)[None, None, None]
        go = torch.stack([F.grid_sample((v + w)[None, None], grid, align_corners=True, padding_mode="border")[0, 0, 0, 0] for v, w in zip(sim.v, wind)], -1)
        spots = spots + go
        spots[:, 0] = spots[:, 0].remainder(NX)
        # None is flung out: what drifts off is drawn in again.
        off = spots[:, 1:] - (NY - 1) / 2
        out = off.norm(dim=-1, keepdim=True)
        spots[:, 1:] = (NY - 1) / 2 + off * torch.where(out > 40, 0.985, 1.0)
        # And each is spent one day, and another wells up.
        spent = torch.rand(GRAINS, generator=luck) < 1 / 45
        spots[spent] = born(int(spent.sum()))
        d = sim.fields["d"] * wall
        sim.fields["d"] = d * 0.958 + source * 0.06
        if step >= SPIN and (step - SPIN) % STEPS == 0:
            kept.append(picture(sim, sim.fields["d"], wind, spots, step))
            print(step, [float(k.max()) for k in kept[-1][:, 0]], flush=True)
    np.save(work / "dust.npy", np.stack(kept))


def picture(sim, d, wind, spots, step):
    """Each half of the swirl: cover, light, way right, way along; 256 across."""
    # Lit through what goes on round the ends, too.
    seen = light(torch.cat([d[..., -64:], d, d[..., :64]], -1), (-0.45, -0.75, -0.3), 0.17)[..., 64:-64]
    rng = np.random.default_rng(77)
    size = rng.random(GRAINS) ** 5
    spin, tilt = rng.uniform(0.05, 0.3, GRAINS), rng.uniform(0, 6.283, GRAINS)
    facet = np.abs(np.cos(tilt + spin * step)) ** 14
    px, py, pz = (spots[:, i].numpy() for i in range(3))
    by = 256 / NY
    halves = []
    for near in (False, True):
        part = slice(0, NZ // 2) if near else slice(NZ // 2, NZ)
        alpha = 1 - torch.exp(-d[part] * 0.13)
        through = torch.cumprod(1 - alpha, 0)
        weight = torch.cat([torch.ones_like(through[:1]), through[:-1]]) * alpha
        cover = weight.sum(0)
        mean = lambda f: (weight * f).sum(0) / cover.clamp_min(1e-4)
        lit = mean(seen[part])
        go = [gaussian_filter(mean((v + w)[part]).numpy() * STEPS / NY, 3, mode=("nearest", "wrap")) for v, w in ((sim.v[1], wind[1]), (sim.v[0], wind[0]))]
        c, l = (zoom(np.pad(p.numpy(), ((0, 0), (4, 4)), mode="wrap"), by, order=1, grid_mode=True, mode="nearest")[:, round(4 * by) : round((NX + 4) * by)] for p in (cover, lit))
        # The grains, each a speck of its own size, behind what is before it.
        on = (pz < NZ / 2) == near
        iz = np.clip(pz[on].round().astype(int), 0, NZ - 1) - (0 if near else NZ // 2)
        iy, ix = np.clip(py[on].round().astype(int), 0, NY - 1), px[on].round().astype(int) % NX
        clear = through.numpy()[np.clip(iz, 0, NZ // 2 - 1), iy, ix]
        sun = seen.numpy()[np.clip(pz[on].round().astype(int), 0, NZ - 1), iy, ix]
        s, f = size[on], facet[on]
        much = (0.12 + 0.85 * s) * clear
        bright = much * sun * (0.45 + 1.6 * f)
        specks = np.zeros((2, *c.shape), np.float32)
        x, y = (px[on] + 0.5) * by - 0.5, (py[on] + 0.5) * by - 0.5
        x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
        for ox in (0, 1):
            for oy in (0, 1):
                share = (1 - np.abs(x - x0 - ox)) * (1 - np.abs(y - y0 - oy))
                spot = (np.clip(y0 + oy, 0, c.shape[0] - 1), (x0 + ox) % c.shape[1])
                np.add.at(specks[0], spot, share * much)
                np.add.at(specks[1], spot, share * bright)
        a = 1 - np.exp(-specks[0] * 0.9)
        whole = 1 - (1 - c) * (1 - a)
        glow = l * c * (1 - a) + specks[1] * 0.9
        halves.append(np.stack([whole, np.where(whole > 1e-3, glow / np.maximum(whole, 0.04), 0), *(zoom(g, by, order=1, grid_mode=True, mode="nearest")[: c.shape[0], : c.shape[1]] for g in go)]))
    return np.stack(halves).astype(np.float32)


def crumbs():
    """Eight broken pieces, each a solid cut by planes, looked at straight on."""
    row = np.zeros((256, 2048, 4), np.float32)
    yy, xx = np.mgrid[0:512, 0:512].astype(np.float32) / 256 - 1
    for k in range(8):
        rng = np.random.default_rng(300 + k)
        planes = []
        slim = 1.15 if k < 5 else 2.2
        turn = rng.uniform(0, 3.14)
        for n in range(rng.integers(20, 28)):
            way = rng.normal(size=3)
            way /= np.linalg.norm(way)
            r = rng.uniform(0.44, 0.66)
            # Splinters are long one way.
            a, b = way[0] * np.cos(turn) + way[1] * np.sin(turn), -way[0] * np.sin(turn) + way[1] * np.cos(turn)
            planes.append((way, r * np.sqrt((a * 1.3) ** 2 + (b / slim) ** 2 * 1.2 + (way[2] / 1.2) ** 2), rng.random() < (0.45 if k % 3 else 0.8)))
        top, which = np.full(xx.shape, 9.0), np.zeros(xx.shape, int)
        under = np.full(xx.shape, -9.0)
        inside = np.ones(xx.shape, bool)
        for n, (way, r, _) in enumerate(planes):
            rest = r - way[0] * xx - way[1] * yy
            if way[2] > 1e-3:
                h = rest / way[2]
                which = np.where(h < top, n, which)
                top = np.minimum(top, h)
            elif way[2] < -1e-3:
                under = np.maximum(under, rest / way[2])
        inside &= (top > under) & (np.hypot(xx, yy) < 0.93) & (top < 5)
        crystal = np.array([p[2] for p in planes], np.float32)[which]
        ways = np.array([p[0] for p in planes])[which]
        # Rock is rough, crystal has a few fine steps.
        rough = gaussian_filter(rng.standard_normal(xx.shape), 5) * 5 + gaussian_filter(rng.standard_normal(xx.shape), 14) * 14
        gy, gx = np.gradient(rough)
        bump = np.where(crystal > 0.5, 0.6, 4.5)
        nx, ny = ways[..., 0] - gx * bump * 1.2, -(ways[..., 1] - gy * bump * 1.2)
        kind = np.where(crystal > 0.5, 1.0, 0.2)
        cell = np.dstack([nx * 0.5 + 0.5, ny * 0.5 + 0.5, kind]).clip(0, 1)
        cell = np.dstack([cell * inside[..., None] + (1 - inside[..., None]) * np.array([0.5, 0.5, 0.2]), inside.astype(np.float32)])
        row[:, k * 256 : (k + 1) * 256] = cell.reshape(256, 2, 256, 2, 4).mean((1, 3))
    return row


def pack(work):
    all_ = np.load(work / "dust.npy")
    for j in range(LAP):
        share = (j + 1) / (LAP + 1)
        all_[j] = all_[FRAMES + j] * (1 - share) + all_[j] * share
    all_ = all_[:FRAMES]
    print("cover", np.percentile(all_[:, :, 0], [50, 90, 99, 99.8]), "light", np.percentile(all_[:, :, 1], [50, 90, 99, 99.8]))
    top_l = np.percentile(all_[:, :, 1], 99.6)
    sheet = np.zeros((2048, 2048, 4), np.float32)
    x = (np.arange(256) + 0.5) / 128 - 1
    edge = np.clip((1 - np.abs(x)) / 0.12 - 0.15, 0, 1)[None]
    for f in range(FRAMES):
        for half, (first, rows) in enumerate([(0, 1024), (1024, 768)]):
            cover, lit, right, up = all_[f, half]
            top_c = np.percentile(all_[:, half, 0], 99.8)

            def upright(p):
                long = p.shape[1]
                gap = round(long * 16 / (rows - 32))
                p = np.hstack([p[:, -gap:], p, p[:, :gap]])
                return np.asarray(Image.fromarray(p.astype(np.float32)).resize((rows, 256), Image.LANCZOS)).T[::-1]
            sheet[first : first + rows, f * 256 : (f + 1) * 256] = np.dstack([
                upright(cover / top_c).clip(0, 1) * edge, upright(lit / top_l), 0.5 + upright(right) / RANGE, 0.5 + upright(up) / RANGE])
    sheet[1792:] = crumbs()
    sheet = sheet.clip(0, 1)
    rgb = sheet[..., :3]
    show = np.dstack([sheet[..., 0] * (0.1 + 0.9 * sheet[..., 1])] * 3)
    show[1792:] = sheet[1792:, :, :3] * sheet[1792:, :, 3:]
    Image.fromarray((show.clip(0, 1) ** (1 / 2.2) * 255).astype(np.uint8)).save(work / "dust.png")
    sheet[..., :3] = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    Image.fromarray((sheet * 255 + 0.5).astype(np.uint8), "RGBA").save(OUT, optimize=True)


if __name__ == "__main__":
    torch.set_num_threads(4)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, do in (("flow", flow), ("pack", pack)):
        if name in sys.argv[2:] or not sys.argv[2:]:
            do(folder)
