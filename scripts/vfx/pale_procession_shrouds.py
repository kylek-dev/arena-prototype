"""Simulate Pale Procession's crowd (ADR 0200): great veils of ghost mist.

    uv run --no-project --with torch --with pillow --with numpy --with scipy \
        --index-url https://download.pytorch.org/whl/cpu \
        --extra-index-url https://pypi.org/simple python -I \
        scripts/vfx/pale_procession_shrouds.py WORK_DIR [FIGURE ...]

Each is one shroud hung over nobody: a bowed hood, a fold at the neck, shoulders
and a long hem trailing behind, with dark hollows in it and nothing else. It gives off cold mist all the time, which a stirred flow (`fluid.py`)
draws down and back in strands that tear by themselves. It is dense only where
the eye looks along a fold. Always on the processor, about three minutes a
figure (0 and 1; none: only pack).

pale-procession-air.png, 2048 x 2048, 8 x 2 cells of 256 x 1024: a row a figure,
eight pictures that go round. R how thick, G the light on it, B and alpha how
far the mist goes until the next picture (right and down; 0.5 is still, all of
the range is a quarter of the cell).
"""
import sys
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, composite, light, smoothstep  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/pale-procession-air.png"
NX, NY, NZ = 128, 448, 56
FRAMES, LAP, STEPS, SPIN = 8, 4, 7, 50
RANGE = 0.25
# The middle of the hood (cells), its half breadth and height, how far it leans,
# half the breadth of neck, shoulders and hem, how far the hem trails, the folds'
# turn, the wind (cells a step), and the hollows: across, down, half breadth,
# half height, lean, how dark.
FIGURES = [
    ((42, 60), (17, 28), 0.3, (15, 31, 40), 26, 0.6, (0.12, 0.7),
     [(34, 67, 7.5, 16, 0.2, 0.97), (50, 178, 5, 48, -0.12, 0.8), (72, 262, 6, 62, -0.16, 0.75)]),
    ((38, 72), (18, 27), 0.55, (15, 29, 37), 34, 2.9, (0.16, 0.6),
     [(27, 86, 6, 13, 0.5, 0.92), (61, 170, 5.5, 44, -0.2, 0.8), (56, 290, 5, 54, -0.14, 0.7)]),
]


def veil(sim, build):
    """How much mist each place of the shroud gives off, 0 to 1."""
    (hx, hy), (rx, ry), lean, (neck, shoulder, hem), trail, turn, _, _ = build
    z = (sim.z - NZ * 0.5) * 1.5
    # The hood: an egg, its crown leaning into the walk (left).
    down = sim.y - hy
    across = sim.x - hx - lean * down * 0.45
    crown = (torch.sqrt((across / rx) ** 2 + (down / ry) ** 2 + (z / rx) ** 2) - 1) * rx
    # The rest: from the neck over the shoulders to the hem, in long folds.
    start = hy + ry * 0.72
    g = (sim.y - start) / (NY - start)
    at = np.arange(-0.2, 1.4, 0.002)
    line = gaussian_filter1d(np.interp(at, [-0.03, 0.0, 0.035, 0.075, 0.13, 0.3, 0.6, 1.0], [neck * 0.8, neck, neck * 1.25, shoulder * 0.8, shoulder, shoulder * 0.98, hem * 0.95, hem]), 7)
    wide = torch.from_numpy(np.interp(g.flatten().numpy(), at, line).astype(np.float32)).view(g.shape)
    h = g.clamp_min(0)
    x = sim.x - hx - lean * ry * 0.33 - 6 * smoothstep(0.0, 0.12, g) - trail * h ** 1.4 - 4 * torch.sin(5 * h + turn) * smoothstep(0.1, 0.5, h)
    angle = torch.atan2(z, x)
    deep = smoothstep(0.03, 0.3, g)
    folds = 1 + deep * (0.13 * torch.cos(4 * angle + turn + 2.2 * h) + 0.12 * torch.cos(7 * angle - 2 * turn - 3.1 * h) + 0.07 * torch.cos(12 * angle + 3 * turn + 2 * h))
    cloak = torch.sqrt(x * x + z * z) - wide * folds
    cloak = cloak + 90 * smoothstep(0.02, -0.1, g)
    # The one runs into the other, most at the nape.
    crown = crown.expand(cloak.shape)
    near = (0.5 + 0.5 * (cloak - crown) / 15).clamp(0, 1)
    off = cloak + (crown - cloak) * near - 15 * near * (1 - near)
    return torch.exp(-((off / 1.8) ** 2)) + 0.05 * smoothstep(0.0, -5.0, off)


def hollows(build):
    """Where it is dark inside, across and down, 0 to 1."""
    y, x = np.mgrid[0:NY, 0:NX].astype(np.float32)
    dark = np.ones((NY, NX), np.float32)
    for hx, hy, rx, ry, lean, much in build[-1]:
        far = np.hypot((x - hx + lean * (y - hy)) / rx, (y - hy) / ry)
        dark *= 1 - much * np.clip(1.35 - far, 0, 1) ** 0.8
    return gaussian_filter(dark, 1.5)


def simulate(k, work):
    sim = Fluid(NX, NY, NZ, torch.device("cpu"), seed=60 + k)
    source = veil(sim, FIGURES[k]).expand(sim.n).contiguous()
    h = (sim.y - 40) / (NY - 60)
    # Worn through in long streaks, more and more toward its hem.
    streaks = F.interpolate(sim.noise(15, 3, 0.5)[None, None, :, : NY // 5], size=sim.n, mode="trilinear", align_corners=False)[0, 0]
    low = smoothstep(0.15, 0.75, h)
    source = source * smoothstep(-0.5, 0.9, streaks + 1.7 - 2.3 * low)
    wx, wy = FIGURES[k][6]
    dark = torch.from_numpy(hollows(FIGURES[k]))
    fall = smoothstep(0.02, 0.5, h)
    wind = [(wx * fall).expand(sim.n), (0.12 + wy * fall).expand(sim.n), torch.zeros(sim.n)]
    wall = sim.sponge(12, "xz") * sim.sponge(8, "y")
    sim.fields["d"] = source.clone()
    fades = (0.994 - 0.03 * smoothstep(0.45, 1.0, h)) * wall
    hold = 0.35 * smoothstep(0.8, 0.2, h) + 0.03
    kept = []
    for step in range(SPIN + (FRAMES + LAP) * STEPS):
        sim.stir(70, 0.05, 0.05 + h.clamp(0, 1))
        sim.stir(34, 0.02, 0.05 + h.clamp(0, 1))
        sim.v = [v * 0.97 for v in sim.v]
        sim.project()
        sim.advect(1.0, wind)
        d = sim.fields["d"] * fades
        sim.fields["d"] = d + (source - d).clamp_min(0) * hold
        if step >= SPIN and (step - SPIN) % STEPS == 0:
            d = sim.fields["d"]
            seen = light(d, (-0.55, -0.75, -0.35), 0.09)
            alpha = 1 - torch.exp(-d * 0.085)
            cover, lit = composite(alpha, seen)
            lit = lit * dark
            flow = [composite(alpha, v + w)[1] * STEPS for v, w in zip(sim.v[:2], wind[:2])]
            kept.append(torch.stack([cover, lit, flow[0] / NX, flow[1] / NY]).numpy())
            print(k, step, float(cover.max()), float(cover.mean()), flush=True)
    np.save(work / f"shroud-{k}.npy", np.stack(kept))


def pack(work):
    page = np.zeros((2048, 2048, 4), np.float32)
    page[..., 2:] = 0.5
    for k in range(2):
        all_ = np.load(work / f"shroud-{k}.npy")
        pictures = all_[:FRAMES].copy()
        # The last ones go over into what came before the first.
        for j in range(LAP):
            share = (j + 1) / (LAP + 1)
            pictures[j] = all_[FRAMES + j] * (1 - share) + all_[j] * share
        top = np.percentile(pictures[:, 0], 99.8)
        for f, (cover, lit, right, down) in enumerate(pictures):
            big = [np.asarray(Image.fromarray(p).resize((256, 1024), Image.BICUBIC)) for p in (cover / top, lit)]
            slow = [np.asarray(Image.fromarray(gaussian_filter(p, 6)).resize((256, 1024), Image.BICUBIC)) for p in (right, down)]
            x, y = np.arange(256)[None], np.arange(1024)[:, None]
            edge = np.clip(np.minimum(x, 255 - x) / 24 - 0.1, 0, 1) * np.clip(np.minimum(y / 20, (1023 - y) / 260) - 0.1, 0, 1)
            cell = np.dstack([np.clip(big[0], 0, 1) * edge, big[1], 0.5 + slow[0] / RANGE, 0.5 + slow[1] / RANGE])
            page[k * 1024 : (k + 1) * 1024, f * 256 : (f + 1) * 256] = cell
    page = page.clip(0, 1)
    # The engine reads it as sRGB (not its alpha).
    rgb = page[..., :3]
    page[..., :3] = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    Image.fromarray((page * 255 + 0.5).astype(np.uint8), "RGBA").save(OUT, optimize=True)


if __name__ == "__main__":
    torch.set_num_threads(4)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for figure in map(int, sys.argv[2:]):
        simulate(figure, folder)
    if len(list(folder.glob("shroud-*.npy"))) == 2:
        pack(folder)
