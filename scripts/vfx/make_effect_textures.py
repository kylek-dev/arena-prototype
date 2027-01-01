#!/usr/bin/env python3
"""Make the spell effect sprite layers (ADR 0130) by code.

    python scripts/vfx/layer_fluids.py
    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        --with pyoxipng==9.1.1 \
        python scripts/vfx/make_effect_textures.py [--out assets/vfx/effects.png]

Writes one PNG: LAYER_SIZE-pixel square layers stacked top to bottom, in the
order of `LAYERS` (which must match `[fx_assets].layers` in
assets/data/visuals/shared.toml; the client's tests compare them). The PNG is data,
not colour (the client loads it linear):

- red: heat, where the effect's hot colour shows through its body colour;
- green: an erosion map, where it burns away first as it dissolves
  (low erodes first);
- blue: unused (0), except in `noise`, `smoke` (the light on it) and `glass`;
- alpha: coverage, the solid outline of the thing.

`noise` is layer 0 and tiles: red smooth noise, green cells, blue ridges.
The shader scrolls it under every sprite to bend and erode it. `glass` tiles
too: red and green are how far it bends what is behind it (0.5 for not at
all), blue its height, alpha the thin lines where it catches the light. `rough-glass`
(tiles) and `broken-pane` (tiles, with real holes) cover the surface of glass
that must look broken.

`ink` (rooted at the bottom, dragged upward), `ribbon-ink` (tiles along U)
and `blade-cut` (a stroke from left to right, its edge on the outside) are
the Nightblade's: dark that is lit only along its torn edge, to be painted
(`blend = "alpha"`), and the cut of a small blade. `coal-ring` lies on the floor round a body: a bed
of coals raked into a loose whirl, black lumps with fire in the gaps.

A layer no look names any more is taken out: every one is downloaded and
held in video memory. The
fiery and streaked ones come from simulated fluid (`layer_fluids.py` and the
flipbooks of `make_flipbooks.py`, cached under target/vfx-cache); the cracks,
scorches, rings and glass are drawn here from seeded noise. No flat tonal
steps and no outlines: the user judged those cartoony.

Two layers (`wisp`, `crack`) are still painted: greyscale-on-black masters in
`assets/vfx/source/` (gitignored; made with Meshy's image editor, provenance
and hashes in assets/provenance/spell-effects.md), their brightness becoming coverage and their
brightest parts heat. A master that is missing falls back to the procedural
layer, with a warning. `--paint NAME=PATH` names another master for a layer.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np
import oxipng
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_channels  # noqa: E402
import fx_preview  # noqa: E402

LAYER_SIZE = 512
LAYERS = [
    "noise", "glow", "spark", "ember", "smoke", "wisp", "crack", "ring", "streak",
    "shard", "flame", "mote", "ribbon-fire", "ribbon-energy", "rift-cut", "seam-line",
    "scorch-line", "scorch-round", "glass", "spark-streak", "flash", "shockwave",
    "bolt-head", "burst-streaks", "flame-scrap", "fleck", "rough-glass", "broken-pane", "ink",
    "ribbon-ink", "blade-cut",
    # Stone, steel and torn matter (render_told.py).
    "rubble", "stones", "crater", "wound", "pour", "gobs", "cleft", "scar",
    "verdict", "word", "crossed", "reel", "drag",
    "coal-ring",
    # The stance emblems' pictures (make_emblems.py).
    "emblem-eye", "emblem-shield",
]
# Layers that repeat both ways and fill their square.
TILING = ("noise", "glass", "rough-glass", "broken-pane")

N = LAYER_SIZE
CACHE = Path("target/vfx-cache")

# Layers painted from a master in assets/vfx/source/ when it is there.
PAINTED = ["wisp", "crack"]


def grid() -> tuple[np.ndarray, np.ndarray]:
    """Centred coordinates from -1 to 1 (x right, y down)."""
    c = (np.arange(N) + 0.5) / N * 2.0 - 1.0
    return np.meshgrid(c, c)


def periodic_noise(rng: np.random.Generator, cells: int, size: int = N) -> np.ndarray:
    """Smooth value noise tiling over `size` with `cells` lattice cells."""
    lattice = rng.random((cells, cells))
    t = np.arange(size) / size * cells
    i0 = np.floor(t).astype(int) % cells
    i1 = (i0 + 1) % cells
    f = t - np.floor(t)
    f = f * f * (3 - 2 * f)
    a = lattice[np.ix_(i0, i0)]
    b = lattice[np.ix_(i0, i1)]
    c = lattice[np.ix_(i1, i0)]
    d = lattice[np.ix_(i1, i1)]
    fy = f[:, None]
    fx = f[None, :]
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def fbm(seed: int, base: int = 4, octaves: int = 5, size: int = N) -> np.ndarray:
    rng = np.random.default_rng(seed)
    out = np.zeros((size, size))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        out += periodic_noise(rng, base * 2**o, size) * amp
        total += amp
        amp *= 0.5
    return out / total


def cells(seed: int, count: int = 12) -> np.ndarray:
    """Tiling Worley distance (0 at a cell's centre, about 1 at its edge)."""
    rng = np.random.default_rng(seed)
    points = rng.random((count * count, 2))
    ys, xs = np.mgrid[0:N, 0:N] / N
    best = np.full((N, N), 9.0)
    for px, py in points:
        for ox in (-1, 0, 1):
            for oy in (-1, 0, 1):
                d = np.hypot(xs - (px + ox), ys - (py + oy))
                best = np.minimum(best, d)
    return np.clip(best * count / 0.75, 0, 1)


def smoothstep(e0: float, e1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def streaks(seed: int, angle: np.ndarray | float, scale: float = 18.0) -> np.ndarray:
    """Brush streaks: noise stretched along `angle` (radians, per pixel)."""
    x, y = grid()
    along = x * np.cos(angle) + y * np.sin(angle)
    across = -x * np.sin(angle) + y * np.cos(angle)
    rng = np.random.default_rng(seed)
    lattice = rng.random((64, 64))
    u = (across * scale * 0.5 + 32) % 63
    v = (along * scale * 0.08 + 32) % 63
    i, j = u.astype(int), v.astype(int)
    fu, fv = u - i, v - j
    a = lattice[i, j]
    b = lattice[(i + 1) % 64, j]
    c = lattice[i, (j + 1) % 64]
    d = lattice[(i + 1) % 64, (j + 1) % 64]
    return (a * (1 - fu) + b * fu) * (1 - fv) + (c * (1 - fu) + d * fu) * fv


def warp(seed: int, amount: float) -> tuple[np.ndarray, np.ndarray]:
    """Coordinates bent by noise, for wobbly painted edges."""
    x, y = grid()
    nx = fbm(seed, 3, 4) - 0.5
    ny = fbm(seed + 1, 3, 4) - 0.5
    return x + nx * amount, y + ny * amount


def layer(heat: np.ndarray, erosion: np.ndarray, alpha: np.ndarray, blue=None) -> np.ndarray:
    blue = np.zeros_like(heat) if blue is None else blue
    out = np.stack([heat, erosion, blue, alpha], axis=-1)
    # Clear the border, so clamped and mipmapped samples never bleed.
    edge = np.ones((N, N))
    edge[:2, :] = edge[-2:, :] = edge[:, :2] = edge[:, -2:] = 0
    if blue is None:
        out[..., 3] *= edge
    return np.clip(out, 0, 1)


def make_noise() -> np.ndarray:
    smooth = fbm(11, 4, 5)
    smooth = (smooth - smooth.min()) / np.ptp(smooth)
    worley = cells(12, 6)
    ridge = 1 - np.abs(fbm(13, 3, 5) * 2 - 1)
    ridge = (ridge - ridge.min()) / np.ptp(ridge)
    return np.stack([smooth, worley, ridge, np.ones((N, N))], axis=-1)


def make_glow() -> np.ndarray:
    x, y = warp(21, 0.12)
    r = np.hypot(x, y)
    alpha = np.clip(1 - r, 0, 1) ** 2.2
    heat = np.clip(1 - r / 0.45, 0, 1) ** 1.6
    erosion = fbm(22, 4, 4) * 0.6 + (1 - r) * 0.4
    return layer((heat), erosion, alpha)


def make_spark() -> np.ndarray:
    x, y = grid()
    # Head at the right (+u is the direction of travel), tail to the left.
    t = (x + 0.9) / 1.75
    width = 0.03 + 0.11 * np.clip(t, 0, 1) ** 1.5
    body = np.clip(1 - np.abs(y) / width, 0, 1) ** 1.4
    body *= smoothstep(0.0, 0.55, t) * smoothstep(1.0, 0.86, t)
    alpha = np.clip(body * 1.4, 0, 1)
    heat = np.clip(body * smoothstep(0.35, 0.9, t) * 1.3, 0, 1)
    erosion = 1 - np.clip(t, 0, 1) * 0.8
    return layer(heat, erosion, alpha)


def make_wisp() -> np.ndarray:
    x, y = grid()
    # An S-curved stroke from left to right, tapering at both ends.
    t = (x + 0.95) / 1.9
    centre = 0.28 * np.sin(t * np.pi * 1.6 - 0.3) * np.sin(t * np.pi)
    width = 0.13 * np.sin(np.clip(t, 0, 1) * np.pi) ** 0.8 + 0.005
    d = np.abs(y - centre) / width
    stroke = np.clip(1 - d, 0, 1) ** 0.8
    brush = streaks(71, 0.0, 22)
    alpha = (np.clip(stroke * (0.7 + brush * 0.6), 0, 1))
    alpha *= smoothstep(0.0, 0.12, t) * smoothstep(1.0, 0.8, t)
    heat = np.clip(stroke - 0.45, 0, 1) * 1.6 * smoothstep(0.1, 0.6, t)
    erosion = np.clip(t, 0, 1) * 0.5 + brush * 0.5
    return layer(np.clip(heat, 0, 1), erosion, alpha)


def jagged_line(rng, start, end, depth, rough):
    points = [np.array(start, float), np.array(end, float)]
    for level in range(depth):
        new = [points[0]]
        for a, b in zip(points, points[1:]):
            mid = (a + b) / 2
            d = b - a
            normal = np.array([-d[1], d[0]])
            mid = mid + normal * rng.uniform(-rough, rough) / (level + 1) ** 0.6
            new += [mid, b]
        points = new
    return points


def draw_polyline(canvas, points, width, strength=1.0):
    x, y = grid()
    for a, b in zip(points, points[1:]):
        d = b - a
        length2 = max(float(d @ d), 1e-9)
        t = np.clip(((x - a[0]) * d[0] + (y - a[1]) * d[1]) / length2, 0, 1)
        dist = np.hypot(x - (a[0] + t * d[0]), y - (a[1] + t * d[1]))
        canvas[:] = np.maximum(canvas, np.clip(1 - dist / width, 0, 1) * strength)


def make_crack() -> np.ndarray:
    rng = np.random.default_rng(81)
    core = np.zeros((N, N))
    halo = np.zeros((N, N))
    main = jagged_line(rng, (0.02, -0.92), (-0.03, 0.92), 6, 0.35)
    draw_polyline(core, main, 0.035)
    draw_polyline(halo, main, 0.16, 0.8)
    for _ in range(5):
        i = rng.integers(4, len(main) - 4)
        start = main[i]
        direction = rng.choice([-1, 1])
        end = start + np.array([direction * rng.uniform(0.25, 0.55), rng.uniform(-0.3, 0.3)])
        branch = jagged_line(rng, start, end, 4, 0.3)
        draw_polyline(core, branch, 0.02, 0.8)
        draw_polyline(halo, branch, 0.09, 0.5)
    alpha = (np.clip(core * 1.2 + halo ** 1.5 * 0.7, 0, 1))
    heat = np.clip(core * 1.3, 0, 1)
    _, y = grid()
    erosion = (y + 1) / 2 * 0.6 + fbm(82, 6, 3) * 0.4
    return layer(heat, erosion, alpha)


def make_ring() -> np.ndarray:
    # A hoop spun from many fine threads that part and cross, thick on some
    # sides and nearly gone on others.
    x, y = grid()
    rng = np.random.default_rng(91)
    r, a = np.hypot(x, y), np.arctan2(y, x)

    def about(waves: int, rough: float) -> np.ndarray:
        n = np.arange(1, waves + 1)
        amp = rng.normal(0, 1, waves) / n**rough
        turn = rng.uniform(0, 2 * np.pi, waves)
        return sum(m * np.sin(k * a + t) for k, m, t in zip(n, amp, turn)) / np.sqrt((amp**2).sum() / 2)

    middle = 0.80 + 0.012 * about(4, 0.6)
    loose = 0.020 * (1 + 0.6 * np.tanh(about(5, 0.5)))
    light = np.zeros((N, N))
    for _ in range(46):
        path = middle + loose * (rng.normal(0, 0.9) + 0.7 * about(9, 0.7))
        lit = np.clip(0.35 + 0.75 * about(7, 0.4), 0, 1.8)
        light += np.exp(-(((r - path) / rng.uniform(0.0025, 0.006)) ** 2)) * lit * rng.uniform(0.3, 1.1)
    glow = np.exp(-np.abs(r - middle) / 0.035) * 0.22
    solid = 1 - np.exp(-1.1 * light)
    alpha = np.clip(1 - (1 - solid) * (1 - glow), 0, 1) * EDGE
    heat = np.clip(solid * (0.45 + 0.28 * light), 0, 1)
    return layer(heat, ranks(light + 0.2 * field(92, 60, 60, 1.3), alpha), alpha)


def periodic_noise2(rng: np.random.Generator, cu: int, cv: int) -> np.ndarray:
    """Smooth value noise tiling both ways, `cu` cells along U, `cv` along V."""
    lattice = rng.random((cv, cu))
    def axis(cells):
        t = np.arange(N) / N * cells
        i0 = np.floor(t).astype(int) % cells
        f = t - np.floor(t)
        return i0, (i0 + 1) % cells, f * f * (3 - 2 * f)
    v0, v1, fv = axis(cv)
    u0, u1, fu = axis(cu)
    fy, fx = fv[:, None], fu[None, :]
    a = lattice[np.ix_(v0, u0)]
    b = lattice[np.ix_(v0, u1)]
    c = lattice[np.ix_(v1, u0)]
    d = lattice[np.ix_(v1, u1)]
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def make_shard() -> np.ndarray:
    # A long splinter of dark glass: chipped outline, see-through faces of
    # uneven tone, and light caught along some of its edges only.
    x, y = grid()
    x = x + 0.0025 * field(121, 60, 40, 1.3)
    corners = [np.array(p) for p in [(0.0, -0.92), (0.17, -0.38), (0.25, -0.02), (0.13, 0.46), (0.05, 0.90),
                                     (-0.08, 0.52), (-0.29, 0.17), (-0.15, -0.36)]]
    ridge = [np.array(p) for p in [(0.0, -0.92), (0.05, -0.30), (-0.04, 0.22), (0.05, 0.90)]]
    deep = np.full((N, N), 9.0)
    for a, b in zip(corners, corners[1:] + corners[:1]):
        d = (b - a) / np.hypot(*(b - a))
        deep = np.minimum(deep, -(x - a[0]) * d[1] + (y - a[1]) * d[0])
    inside = smoothstep(-0.002, 0.008, deep)
    middle = np.interp(y[:, 0], [p[1] for p in ridge], [p[0] for p in ridge])[:, None]
    face = np.where(x > middle, 0.30, 0.10) + 0.10 * field(122, 60, 240, 1.6) + 0.10 * np.exp(-((x + 0.35 * y - 0.06) / 0.05) ** 2)
    caught = np.clip(0.50 + 0.55 * field(123, 110, 110, 1.7), 0.06, 1.2)
    rim = np.exp(-np.abs(deep) / 0.011) * caught
    line = np.exp(-((x - middle) / 0.007) ** 2) * np.clip(0.2 + 0.6 * field(124, 4000, 120, 1.5), 0, 1)
    heat = np.clip(face * 0.9 + rim * 1.2 + line, 0, 1)
    alpha = inside * np.clip(0.55 + 0.25 * face + rim + line * 0.6, 0, 1)
    return layer(heat, ranks(rim + 0.5 * field(125, 70, 70, 1.4) * 0.5 + 0.4 * (y + 1) / 2, alpha), alpha)


def make_mote() -> np.ndarray:
    # A glinting speck: a hard point in an uneven glow, a few hairs of light.
    x, y = grid()
    rays = 1 - np.exp(-1.6 * fine_streaks(164, 34, (0.10, 0.40), (0.004, 0.011)))
    r = np.hypot(*warp(161, 0.16))
    core = np.exp(-((r / 0.12) ** 2.2)) * 1.2
    halo = np.exp(-((r / 0.24) ** 1.3)) * 0.55
    alpha = np.clip(1 - (1 - rays * 0.75) * (1 - np.clip(core + halo, 0, 1)), 0, 1) * EDGE
    heat = np.clip(np.maximum(core, rays * 0.6), 0, 1)
    return layer(heat, ranks((1 - r) + 0.4 * rays, alpha), alpha)


def field(seed: int, size_x: float, size_y: float, rough: float = 1.6, wrap: bool = True) -> np.ndarray:
    """Tiling noise about 0 (deviation 1): features of `size_x` by `size_y`
    pixels, with finer ones fading as `rough` (higher is smoother)."""
    rng = np.random.default_rng(seed)
    fx = np.fft.rfftfreq(N)[None, :] * size_x
    fy = np.fft.fftfreq(N)[:, None] * size_y
    f = np.hypot(fx, fy)
    spectrum = np.fft.rfft2(rng.normal(0, 1, (N, N))) * np.where(f < 0.5, f * 2, 1) / (1 + f**2) ** rough
    out = np.fft.irfft2(spectrum, (N, N))
    return out / out.std()


def simulated(name: str) -> np.ndarray:
    path = CACHE / "layers" / f"{name}.npy"
    if not path.exists():
        raise SystemExit(f"{path} is missing: run scripts/vfx/layer_fluids.py first")
    return np.load(path).astype(np.float32)


def sequence(name: str) -> np.ndarray:
    path = CACHE / f"{name}.npy"
    if not path.exists():
        raise SystemExit(f"{path} is missing: run scripts/vfx/make_flipbooks.py --sim {name} first")
    return np.load(path).astype(np.float32)


def fitted(raw: np.ndarray, weight: np.ndarray, fill: float, centre: bool = True) -> np.ndarray:
    """Scales pictures so what `weight` covers fills `fill` of the layer."""
    share = weight / weight.sum()
    c = (np.arange(N) + 0.5) / N
    cx, cy = (share.sum(0) * c).sum(), (share.sum(1) * c).sum()
    if not centre:
        cx = cy = 0.5
    far = np.maximum(np.abs(c[None, :] - cx), np.abs(c[:, None] - cy))
    order = np.argsort(far, axis=None)
    reach = far.flat[order[np.searchsorted(np.cumsum(share.flat[order]), 0.992)]]
    half = reach / fill
    box = ((cx - half) * N, (cy - half) * N, (cx + half) * N, (cy + half) * N)
    return np.stack([np.asarray(Image.fromarray(raw[..., i].astype(np.float32)).transform(
        (N, N), Image.Transform.EXTENT, box, Image.Resampling.BICUBIC)) for i in range(raw.shape[-1])], -1).clip(0)


EDGE = fx_channels.window(N, 4, 26)


def fine_streaks(seed: int, count: int, reach: tuple, fine: tuple) -> np.ndarray:
    """Light flung outward from the middle: hair-thin streaks of very uneven
    length in uneven sheaves, none pointing quite at the same spot."""
    x, y = grid()
    rng = np.random.default_rng(seed)
    sheaves = rng.uniform(0, 2 * np.pi, 13)
    weight = rng.dirichlet(np.full(13, 1.1))
    total = np.zeros((N, N))
    for _ in range(count):
        k = rng.choice(13, p=weight)
        loose = rng.random() < 0.25
        angle = rng.uniform(0, 2 * np.pi) if loose else sheaves[k] + rng.normal(0, 0.16)
        far = min(reach[0] + reach[1] * rng.gamma(1.6, 0.5) * (0.6 if loose else 0.6 + 4 * weight[k]), 0.93)
        long = far * rng.uniform(0.25, 0.8)
        cx, cy = rng.normal(0, 0.035, 2)
        dx, dy = np.cos(angle), np.sin(angle)
        along = (x - cx) * dx + (y - cy) * dy
        bend = rng.normal(0, 0.10)
        off = -(x - cx) * dy + (y - cy) * dx - bend * along * np.abs(along)
        t = (along - (far - long)) / long  # 0 at the inner end, 1 at the tip
        shape = np.where((t > 0) & (t < 1), np.clip(t, 0, 1) ** 0.5 * np.clip(1 - t, 0, 1) ** 0.8, 0) * 1.5
        wide = rng.uniform(*fine) * (0.35 + shape)
        total += np.exp(-((off / wide) ** 2)) * shape * rng.uniform(0.35, 1.5)
    return total


def blob(x, y, seed: int, rough: float) -> np.ndarray:
    """A torn scrap: 1 deep inside, 0 at its ragged edge, below 0 outside."""
    return 1 - np.hypot(x, y) + rough * (0.7 * field(seed, 90, 90, 1.5) + 0.5 * field(seed + 1, 34, 34, 1.4))


def make_ember() -> np.ndarray:
    # A torn flake of something burning: white inside, dark ragged rim.
    x, y = grid()
    body = blob(x / 0.60, y / 0.48, 52, 0.17)
    alpha = smoothstep(0.02, 0.14, body)
    veins = np.exp(-np.abs(field(54, 60, 60, 1.5)) * 2.2)
    heat = np.clip(smoothstep(0.1, 0.75, body) * (0.62 + 0.5 * veins), 0, 1)
    halo = np.exp(-((np.hypot(x, y) / 0.42) ** 2)) * 0.18
    erosion = ranks(body + 0.25 * field(55, 40, 40, 1.4), alpha)
    return layer(heat, erosion, np.maximum(alpha, halo) * EDGE)


def ranks(x: np.ndarray, alpha: np.ndarray) -> np.ndarray:
    return fx_channels.ranked(x, alpha > 0.03)


def make_smoke() -> np.ndarray:
    raw = sequence("smoke")[6]
    raw = fitted(raw[..., :2], raw[..., 0], 0.92)
    out = fx_channels.smoke(raw[..., 0], raw[..., 1], EDGE)
    return out


def make_streak() -> np.ndarray:
    # A band of threads, faint at the left, bright and full at the right edge.
    data = fx_channels.fire(simulated("ribbon-energy"), 0.2, wrap="x")
    x, y = grid()
    t = (x + 1) / 2
    reach = 0.30 + 0.16 * t
    across = np.exp(-(np.abs(y / reach) ** 2.4))
    fray = np.clip(t * 1.5 - 0.12 + 0.55 * (data[..., 1] - 0.5), 0, 1)
    alpha = data[..., 3] * across * smoothstep(0.0, 0.7, fray)
    heat = np.clip(data[..., 0] * across * (0.25 + t * 1.0), 0, 1)
    return layer(heat, np.clip(data[..., 1] * 0.5 + t * 0.5, 0, 1), alpha)


def make_flame() -> np.ndarray:
    # Four moments of the looping flame, 2x2, turned to lick upward.
    half = N // 2
    out = np.zeros((N, N, 4), np.float32)
    raw = sequence("fire-lick")
    data = fx_channels.fire(raw, 0.14, edge=fx_channels.window(raw.shape[1], 5, 14))
    for k, frame in enumerate((3, 19, 35, 51)):
        tile = np.rot90(data[frame])
        side = tile.shape[1] // 5  # the flame is slim: let it fill its cell
        tile = tile[:, side:-side]
        cell = np.asarray([np.asarray(Image.fromarray(tile[..., i]).resize((half, half), Image.Resampling.LANCZOS))
                           for i in range(4)]).transpose(1, 2, 0).clip(0, 1).copy()
        cell[..., 2] = 0
        oy, ox = (k // 2) * half, (k % 2) * half
        out[oy:oy + half, ox:ox + half] = cell
    return out


def plain(data: np.ndarray) -> np.ndarray:
    data = data.copy()
    data[..., 2] = 0
    return data


def make_ribbon_fire() -> np.ndarray:
    data = plain(fx_channels.fire(simulated("ribbon-fire"), 0.13, wrap="x"))
    _, y = grid()
    data[..., 3] *= 1 - smoothstep(0.72, 0.96, np.abs(y))
    return data


def make_ribbon_energy() -> np.ndarray:
    data = plain(fx_channels.fire(simulated("ribbon-energy"), 0.16, gas=0.0, wrap="x"))
    _, y = grid()
    data[..., 3] *= 1 - smoothstep(0.72, 0.96, np.abs(y))
    return data


def make_rift_cut() -> np.ndarray:
    # A short slit torn in the air along X: razor thin, one edge lifted.
    x, y = grid()
    bend = 0.030 * field(301, 420, 4000, 1.8)[0] + 0.006 * field(302, 46, 4000, 1.2)[0]
    t = np.clip((x + 0.80) / 1.62, 0, 1)
    open_ = 0.020 * np.sin(np.pi * t**0.8) ** 1.4 * (1 + 0.28 * field(303, 70, 4000, 1.3)[0])
    d = (y - bend[None, :] * np.sin(np.pi * t)) / np.maximum(open_, 1e-4)
    core = np.exp(-(np.abs(d) ** 2.2)) * (open_ > 0.0012)
    # Splinters of light lifting off the slit at a low angle.
    rng = np.random.default_rng(304)
    slivers = np.zeros((N, N))
    for _ in range(15):
        at = rng.uniform(-0.6, 0.55)
        side = rng.choice([-1, 1])
        long = rng.uniform(0.08, 0.30)
        rise = side * rng.uniform(0.10, 0.42) * long
        base = np.interp(at, x[0], bend)
        draw_taper(slivers, (at, base + side * 0.004), (at + long, base + rise), rng.uniform(0.005, 0.010), rng.uniform(0.5, 1.0))
    halo = np.exp(-np.abs(y - bend[None, :]) / 0.035) * np.sin(np.pi * t) ** 2 * 0.22
    alpha = np.clip(np.maximum(core, slivers) + halo, 0, 1) * EDGE
    heat = np.clip(np.maximum(core * 1.1, slivers * 0.75), 0, 1)
    return layer(heat, ranks(0.6 * core + 0.5 * slivers + 0.15 * field(305, 60, 20, 1.3), alpha), alpha)


def draw_taper(canvas, a, b, width, strength=1.0, curve=0.0) -> None:
    """A sliver thickest near its root and thin at both ends."""
    x, y = grid()
    a, b = np.array(a, float), np.array(b, float)
    d = b - a
    long = float(np.hypot(*d))
    t = ((x - a[0]) * d[0] + (y - a[1]) * d[1]) / long**2
    off = ((x - a[0]) * -d[1] + (y - a[1]) * d[0]) / long - curve * long * t * (1 - t) * 4
    inside = (t > 0) & (t < 1)
    tt = np.clip(t, 0, 1)
    w = width * np.sin(np.pi * tt**0.55) + 1e-4
    canvas[:] = np.maximum(canvas, np.where(inside, np.exp(-((off / w) ** 2)) * np.sin(np.pi * tt**0.55) ** 0.5, 0) * strength)


def make_seam_line() -> np.ndarray:
    # A tall hairline of white heat, torn filaments hanging about it.
    x, y = grid()
    t = np.clip((y + 0.97) / 1.94, 0, 1)
    ends = np.clip(np.sin(np.pi * t), 0, 1) ** 0.45
    bend = 0.010 * field(311, 4000, 300, 1.8)[:, 0] + 0.0025 * field(312, 4000, 40, 1.3)[:, 0]
    off = x - (bend * np.sin(np.pi * t[:, 0]))[:, None]
    wide = 0.0085 * ends * (1 + 0.30 * field(313, 4000, 90, 1.4)[:, :1]) + 1e-4
    core = np.exp(-(np.abs(off / wide) ** 2.0)) * ends
    # Filaments: the simulated threads, turned upright and drawn in close.
    raw = np.rot90(simulated("ribbon-energy"))
    at = np.clip(((off / 0.30) * 0.5 + 0.5) * N, 0, N - 1)
    i = at.astype(int)
    rows = np.arange(N)[:, None]
    thread = raw[rows, i, 2]
    thread = fx_channels.smoothstep(0.18, 0.95, 1 - np.exp(-0.17 * thread))
    veil = thread * np.exp(-((off / 0.10) ** 2)) * ends**2
    halo = np.exp(-np.abs(off) / 0.03) * ends * 0.28
    alpha = np.clip(1 - (1 - core) * (1 - 0.8 * veil) * (1 - halo), 0, 1) * EDGE
    heat = np.clip(np.maximum(core * 1.15, veil * 0.6 + halo * 0.4), 0, 1)
    return layer(heat, ranks(core + 0.6 * veil + 0.1 * field(314, 30, 90, 1.3), alpha), alpha)


def broken(seed: int, count: int, warp_by: float, stretch=(1.0, 1.0)) -> np.ndarray:
    """Cracks of broken stone, tiling: the gap (0 on a crack) between the two
    nearest of `count`-a-side scattered points."""
    rng = np.random.default_rng(seed)
    nx, ny = max(2, round(count / stretch[0])), max(2, round(count / stretch[1]))
    px = (np.arange(nx)[None, :] + rng.uniform(0.08, 0.92, (ny, nx))) / nx
    py = (np.arange(ny)[:, None] + rng.uniform(0.08, 0.92, (ny, nx))) / ny
    c = (np.arange(N) + 0.5) / N
    xs, ys = np.meshgrid(c, c)
    xs = xs + warp_by * field(seed + 1, 60, 60, 1.4)
    ys = ys + warp_by * field(seed + 2, 60, 60, 1.4)
    first, second = np.full((N, N), 9.0), np.full((N, N), 9.0)
    for a, b in zip(px.flat, py.flat):
        dx = (xs - a + 0.5) % 1 - 0.5
        dy = (ys - b + 0.5) % 1 - 0.5
        d = np.hypot(dx * nx, dy * ny)
        second = np.minimum(np.maximum(d, first), second)
        first = np.minimum(first, d)
    return second - first


def crack_path(rng, start, end, bends: int, wander: float) -> list[np.ndarray]:
    """A crack through stone: straight runs of uneven length with sharp turns."""
    start, end = np.array(start, float), np.array(end, float)
    along = np.concatenate([[0], np.sort(rng.uniform(0.02, 0.98, bends)), [1]])
    way = end - start
    side = np.array([-way[1], way[0]])
    off = rng.uniform(-wander, wander, len(along)) * np.sin(np.pi * along) ** 0.4
    return [start + way * t + side * o for t, o in zip(along, off)]


def make_scorch_line() -> np.ndarray:
    x, y = grid()
    rng = np.random.default_rng(321)
    t = np.clip((x + 0.96) / 1.92, 0, 1)
    ends = np.clip(np.sin(np.pi * t), 0, 1)
    # The groove: one long split that wanders a little, with side cracks, over
    # broken stone. Sharp turns in it read as lightning once it is laid out.
    main = crack_path(rng, (-0.95, 0.01), (0.95, 0.01), 18, 0.008)
    core, glow, side = (np.zeros((N, N)) for _ in range(3))
    for p, q in zip(main, main[1:]):
        draw_polyline(core, [p, q], rng.uniform(0.010, 0.022))
    draw_polyline(glow, main, 0.14)
    for _ in range(26):
        i = int(rng.integers(3, len(main) - 3))
        way = rng.choice([-1, 1])
        long = rng.uniform(0.08, 0.32) * ends[0, int((main[i][0] + 1) / 2 * N)] ** 0.5
        end = main[i] + np.array([rng.uniform(-0.16, 0.16), way * long])
        path = crack_path(rng, main[i], end, 4, 0.2)
        for k, (p, q) in enumerate(zip(path, path[1:])):
            draw_polyline(side, [p, q], 0.014 * (1 - k / 6), 1 - k / 6.5)
    gap = broken(322, 13, 0.003)
    near = np.exp(-((np.abs(y) / (0.17 + 0.05 * field(323, 120, 4000, 1.5)[:1])) ** 2)) * ends**0.6
    net = np.exp(-((gap / 0.05) ** 2)) * near
    # Hot spots along it: white where it is deepest, ember between.
    spots = np.clip(0.72 + 0.34 * field(324, 70, 4000, 1.3)[:1], 0.35, 1.2)
    hot = np.clip(core * 1.7, 0, 1) * ends**0.35
    heat = np.clip(hot * spots + side * 0.55 * ends**0.4 + net * 0.36 + glow**2 * 0.22 * ends, 0, 1)
    soot = np.clip(near * 1.3 - 0.22 + 0.14 * field(325, 70, 50, 1.3), 0, 1) * smoothstep(0.02, 0.3, near) * 0.8
    alpha = np.clip(np.maximum(soot, np.maximum(hot, np.maximum(side * ends**0.4, net))), 0, 1) * EDGE
    return layer(heat, ranks(heat * 0.8 + soot * 0.4 + 0.1 * field(326, 40, 40, 1.3), alpha), alpha)


def make_scorch_round() -> np.ndarray:
    x, y = grid()
    r = np.hypot(x, y)
    rng = np.random.default_rng(331)
    # Stone broken round a struck point: slabs, with longer splits through them.
    ragged = r + 0.11 * field(333, 190, 190, 1.5) + 0.05 * field(334, 50, 50, 1.3)
    near = 1 - smoothstep(0.10, 0.80, ragged)
    splits = np.zeros((N, N))
    count = 7
    for k in range(count):
        a = (k + rng.uniform(-0.42, 0.42)) / count * 2 * np.pi
        way = np.array([np.cos(a), np.sin(a)])
        path = crack_path(rng, way * rng.uniform(-0.05, 0.08), way * rng.uniform(0.35, 0.9), 8, 0.10)
        for i, (p, q) in enumerate(zip(path, path[1:])):
            draw_polyline(splits, [p, q], 0.022 * (1 - i / 10), 1 - i / 11)
    slabs = np.exp(-((broken(332, 9, 0.003) / 0.075) ** 2))
    chips = np.exp(-((broken(337, 21, 0.003) / 0.11) ** 2)) * (1 - smoothstep(0.1, 0.42, ragged))
    inner = np.exp(-((ragged / 0.30) ** 2))
    fade = 1 - smoothstep(0.15, 0.85, r)
    cracks = np.maximum(np.maximum(slabs * near, chips), splits)
    heat = np.clip(cracks * (0.10 + 0.78 * fade**2) + inner * 0.16, 0, 1)
    soot = np.clip(near * 1.3 - 0.06 + 0.12 * field(335, 60, 60, 1.3), 0, 1) * smoothstep(0.0, 0.25, near) * 0.85
    alpha = np.clip(np.maximum(soot, cracks * (0.35 + 0.65 * fade)), 0, 1) * EDGE
    return layer(heat, ranks(heat * 0.8 + soot * 0.4 + 0.1 * field(336, 40, 40, 1.3), alpha), alpha)


def make_glass() -> np.ndarray:
    # Bent glass: long smooth folds with creases; red and green its slope.
    fold = field(341, 230, 150, 2.4)
    crease = 1 - np.abs(np.tanh(field(342, 190, 260, 2.4) * 1.3))
    height = 0.55 * fold + 0.9 * crease**2
    slope_x = np.roll(height, -1, 1) - np.roll(height, 1, 1)
    slope_y = np.roll(height, -1, 0) - np.roll(height, 1, 0)
    most = np.percentile(np.hypot(slope_x, slope_y), 99)
    red = np.clip(0.5 + 0.5 * slope_x / most, 0, 1)
    green = np.clip(0.5 + 0.5 * slope_y / most, 0, 1)
    blue = (height - height.min()) / np.ptp(height)
    glint = np.clip((slope_x * 0.8 - slope_y * 0.6) / most, 0, 1)
    return np.stack([red, green, blue, np.clip(0.06 + smoothstep(0.35, 0.95, glint) * 0.94, 0, 1)], -1)


def make_spark_streak() -> np.ndarray:
    x, y = grid()
    t = np.clip((x + 0.95) / 1.88, 0, 1)
    bend = 0.012 * np.sin(t * 2.6 + 0.4) + 0.0025 * field(351, 70, 4000, 1.5)[:1]
    wide = (0.005 + 0.030 * t**2.2) * smoothstep(1.0, 0.94, t) * (1 + 0.12 * field(352, 60, 4000, 1.4)[:1]) + 1e-4
    body = np.exp(-(np.abs((y - bend) / wide) ** 2))
    along = smoothstep(0.0, 0.45, t) * smoothstep(1.0, 0.96, t)
    halo = np.exp(-np.abs(y - bend) / 0.05) * t**2 * along * 0.25
    alpha = np.clip(body * along * 1.1 + halo, 0, 1) * EDGE
    heat = np.clip(body * along * (0.2 + 1.1 * t**1.2), 0, 1)
    return layer(heat, np.clip(0.15 + 0.85 * t, 0, 1), alpha)


def make_flash() -> np.ndarray:
    # A bloom of white with a torn, uneven edge: soft, but never round.
    raw = simulated("flash")
    raw = fitted(raw, raw[..., 2] + raw[..., 0] * 4, 0.60, centre=False)
    light = fx_channels.blur(raw[..., 2], 3) * 0.10 + raw[..., 0] * 1.2
    near = 1 - np.exp(-1.7 * fx_channels.blur(light, 20))
    wide = 1 - np.exp(-2.6 * fx_channels.blur(light, 46))
    x, y = grid()
    way = np.arctan2(y, x)
    uneven = 0.5 + 0.5 * np.tanh(0.9 * field(361, 220, 220, 2.2))
    rays = 1 - np.exp(-1.2 * fine_streaks(363, 120, (0.25, 0.42), (0.004, 0.010)))
    alpha = np.clip(near * 1.15 + wide * (0.35 + 0.65 * uneven) * 0.75 + rays * 0.45, 0, 1)
    alpha = alpha * (1 - smoothstep(0.62, 0.99, np.hypot(x, y) + 0.05 * np.sin(way * 3 + 1)))
    heat = np.clip(near**1.4 * 1.25 + rays * 0.35, 0, 1)
    return layer(heat, ranks(alpha + 0.12 * field(362, 70, 70, 1.5), alpha), alpha)


def make_shockwave() -> np.ndarray:
    # A thin shell of pressed air seen edge on: uneven, broken, streaked.
    x, y = grid()
    r, a = np.hypot(x, y), np.arctan2(y, x) / (2 * np.pi) % 1.0

    def about(seed, size, rough=1.6):  # noise by angle and, weakly, radius
        f = field(seed, size, 150, rough)
        return sample(f, a * N, r * N * 0.5)

    edge = 0.80 + 0.018 * about(371, 260, 2.2) + 0.006 * about(372, 60)
    off = r - edge
    strong = np.clip(0.72 + 0.36 * about(373, 130, 1.8), 0.05, 1) ** 1.2
    thin = 0.010 + 0.006 * np.clip(about(374, 110), -1, 2)
    front = np.where(off > 0, np.exp(-((off / thin) ** 2)), np.exp(-np.abs(off) / (thin * 2.6)))
    streak = np.clip(0.5 + 0.5 * about(375, 7, 1.0), 0, 1)
    veil = np.where(off < 0, np.exp(off / 0.085), 0) * streak**1.5 * 0.5
    second = np.exp(-(((r - edge + 0.055 + 0.01 * about(376, 90)) / 0.006) ** 2)) * np.clip(about(377, 70), 0, 1) * 0.45
    alpha = np.clip((front + veil + second) * strong, 0, 1) * EDGE
    heat = np.clip(front * strong**1.6 * 0.95 + second * strong * 0.4, 0, 1)
    return layer(heat, ranks(strong + 0.5 * front + 0.3 * streak, alpha), alpha)


def sample(f: np.ndarray, u: np.ndarray, v: np.ndarray) -> np.ndarray:
    """`f` at column `u`, row `v`, wrapping both ways."""
    u0, v0 = np.floor(u).astype(int), np.floor(v).astype(int)
    fu, fv = u - u0, v - v0
    g = lambda j, i: f[j % N, i % N]
    return (g(v0, u0) * (1 - fu) + g(v0, u0 + 1) * fu) * (1 - fv) + (g(v0 + 1, u0) * (1 - fu) + g(v0 + 1, u0 + 1) * fu) * fv


def make_bolt_head() -> np.ndarray:
    data = plain(fx_channels.fire(simulated("bolt-head"), 0.12, edge=EDGE))
    # The bullet itself: smooth and white, hottest just behind the nose.
    x, y = grid()
    back = (0.745 - x) / 0.62
    b = np.clip(back, 0, 1)
    girth = 0.150 * b**0.72 * (1 - 0.55 * b)
    core = np.exp(-(np.abs(y) / np.maximum(girth, 1e-4)) ** 2.4) * (back > 0) * (1 - smoothstep(0.35, 1.0, b))
    data[..., 0] = np.clip(np.maximum(data[..., 0], core * 1.1), 0, 1)
    data[..., 3] = np.clip(np.maximum(data[..., 3], np.clip(core * 1.3, 0, 1)), 0, 1)
    data[..., 1] = np.clip(np.maximum(data[..., 1], core), 0, 1)
    return data


def make_burst_streaks() -> np.ndarray:
    x, y = grid()
    light = fine_streaks(371, 230, (0.14, 0.62), (0.0035, 0.0085))
    solid = 1 - np.exp(-2.4 * light)
    near = np.exp(-((np.hypot(x, y) / 0.42) ** 2))
    heat = np.clip(solid * (0.45 + 0.75 * near) + 0.12 * np.minimum(light, 2), 0, 1) * solid**0.3
    alpha = np.clip(solid * 1.1, 0, 1) * EDGE
    return layer(heat, ranks(light + near * 0.6 + 0.2 * field(372, 60, 60, 1.3), alpha), alpha)


def make_flame_scrap() -> np.ndarray:
    raw = simulated("flame-scrap")
    raw = fitted(raw, raw[..., 2] + raw[..., 0] * 4, 0.92)
    return plain(fx_channels.fire(raw, 0.13, edge=EDGE))


def make_fleck() -> np.ndarray:
    # Torn bits of char, a few large, the rest crumbs: solid and crisp.
    x, y = grid()
    rng = np.random.default_rng(381)
    alpha, heat, deep = (np.zeros((N, N)) for _ in range(3))
    spots = []
    for k, size in enumerate([0.25, 0.19, 0.15, 0.12, 0.10, 0.08, 0.07, 0.055, 0.05, 0.045, 0.04]):
        for _ in range(400):
            p = rng.uniform(-0.74, 0.74, 2)
            if all(np.hypot(*(p - q)) > 1.05 * (size + s) for q, s in spots):
                break
        spots.append((p, size))
        turn = rng.uniform(0, np.pi)
        u = (x - p[0]) * np.cos(turn) + (y - p[1]) * np.sin(turn)
        v = -(x - p[0]) * np.sin(turn) + (y - p[1]) * np.cos(turn)
        body = blob(u / size, v / (size * rng.uniform(0.35, 0.7)), 382 + 2 * k, 0.24)
        body = np.where(np.hypot(u, v) < size * 1.7, body, -1)
        piece = smoothstep(0.02, 0.02 + 0.016 / size, body)
        alpha = np.maximum(alpha, piece)
        veins = np.exp(-np.abs(field(420 + k, 46, 46, 1.4)) * 2.6)
        heat = np.maximum(heat, piece * np.clip(smoothstep(0.15, 0.9, body) * 0.5 + veins * 0.65 * smoothstep(0.05, 0.3, body), 0, 1))
        deep = np.maximum(deep, body + rng.uniform(-0.2, 0.2))
    return layer(heat, ranks(deep, alpha), alpha * EDGE)


def breaks(seed: int, lines: int, wander: float) -> tuple[np.ndarray, np.ndarray]:
    """Broken plates tiling both ways: each pixel's plate (a number below
    4096) and how far it is from the nearest break, in tiles. Breaks run long
    and nearly straight and stop at older ones, as cracks do."""
    rng = np.random.default_rng(seed)
    ys, xs = np.mgrid[0:N, 0:N] / N
    xs = xs + wander * field(seed + 1, 300, 300, 2.0) + 0.0016 * field(seed + 3, 30, 30, 1.4)
    ys = ys + wander * field(seed + 2, 300, 300, 2.0) + 0.0016 * field(seed + 4, 30, 30, 1.4)
    ways = [(1, 2), (2, -1), (1, -1), (3, 1), (0, 1), (1, -3), (2, 3), (1, 0), (3, -2), (1, 1), (1, -2), (2, 1)]
    border, sides = np.full((N, N), 9.0), []
    plate = np.zeros((N, N), int)
    for k in range(lines):
        p, q = ways[k % len(ways)]
        run = p * xs + q * ys + rng.random()
        cut = rng.uniform(0.3, 0.7)
        f = run - np.floor(run)
        away = np.minimum(np.minimum(np.abs(f), np.abs(1 - f)), np.abs(f - cut)) / np.hypot(p, q)
        side = f < cut
        # It runs only on one side of two older breaks.
        lives = np.ones((N, N), bool)
        for older in rng.permutation(len(sides))[:min(2, len(sides))] if k > 1 else []:
            lives &= sides[older] == (rng.random() < 0.5)
        border = np.where(lives, np.minimum(border, away), border)
        plate = plate * 5 + np.where(lives, 1 + side, 0)
        sides.append(side)
    return (plate * 2654435761 >> 7) % 4096, border


def shells(seed: int, plate: np.ndarray, waves: float) -> tuple[np.ndarray, np.ndarray]:
    """The slopes of broken glass: every plate tipped its own way, hollowed
    like a shell and rippled in arcs round the point it was struck."""
    rng = np.random.default_rng(seed)
    ys, xs = np.mgrid[0:N, 0:N] / N
    way, tip = rng.uniform(0, 2 * np.pi, 4096)[plate], rng.uniform(0.05, 0.75, 4096)[plate]
    cx, cy = rng.random(4096)[plate], rng.random(4096)[plate]
    strength, late = rng.random(4096)[plate] ** 1.5, rng.uniform(0, 6, 4096)[plate]
    ox, oy = (xs - cx + 0.5) % 1 - 0.5, (ys - cy + 0.5) % 1 - 0.5
    ox, oy = ox + 0.012 * field(seed + 1, 120, 120, 1.8), oy + 0.012 * field(seed + 2, 120, 120, 1.8)
    # Measured round the tile, so nothing jumps half a tile away.
    reach = np.hypot(np.sin(np.pi * ox), np.sin(np.pi * oy)) / np.pi + 1e-4
    ox, oy = np.sin(2 * np.pi * ox) / (2 * np.pi), np.sin(2 * np.pi * oy) / (2 * np.pi)
    push = 1.7 * reach + strength * 0.55 * np.cos(reach * waves * (1 + 0.5 * reach) + late) * np.exp(-reach * 2.2)
    return np.cos(way) * tip + ox / reach * push, np.sin(way) * tip + oy / reach * push


def scratches(seed: int, count: int, long: tuple[float, float], wide: float) -> np.ndarray:
    """Fine scratches, wrapping at the edges."""
    rng = np.random.default_rng(seed)
    ys, xs = np.mgrid[0:N, 0:N] / N
    out = np.zeros((N, N))
    for _ in range(count):
        a, way = rng.random(2), rng.normal(0.9, 0.5)
        d = np.array([np.cos(way), np.sin(way)])
        length = rng.uniform(*long)
        ox, oy = (xs - a[0] + 0.5) % 1 - 0.5, (ys - a[1] + 0.5) % 1 - 0.5
        t = ox * d[0] + oy * d[1]
        off = -ox * d[1] + oy * d[0] + 0.05 * rng.normal() * t * t
        line = np.exp(-((off / wide) ** 2)) * smoothstep(length / 2, length / 5, np.abs(t))
        out = np.maximum(out, line * rng.uniform(0.25, 1.0))
    return out


def make_rough_glass() -> np.ndarray:
    # Black glass as it breaks: shell-shaped hollows with ripples in them,
    # chips along the breaks, scratches, and pale dust caught in the cracks.
    plate, edge = breaks(501, 6, 0.030)
    flake, chip = breaks(521, 12, 0.045)
    gx, gy = shells(503, plate, 105.0)
    hx, hy = shells(523, flake, 150.0)
    # Chips crowd along the breaks and in a few worn patches.
    worn = np.clip(np.exp(-edge / 0.022) * (0.5 + 0.7 * field(531, 90, 90, 1.6)) + 0.8 * smoothstep(0.9, 2.0, field(532, 150, 150, 1.8)), 0, 1)
    sx = gx * (1 - 0.6 * worn) + worn * hx * 1.3 + 0.07 * field(533, 22, 22, 1.3)
    sy = gy * (1 - 0.6 * worn) + worn * hy * 1.3 + 0.07 * field(534, 22, 22, 1.3)
    facing = np.clip((-sx * 0.60 - sy * 0.70 + 0.42) / np.sqrt(sx**2 + sy**2 + 1), 0, 1)
    sheen = smoothstep(0.25, 1.0, facing)
    grime = np.clip(0.5 + 0.5 * field(535, 120, 160, 1.5), 0, 1)
    # Light caught by a break's lip: along parts of it, never all round.
    lip = np.exp(-edge / 0.0026) * smoothstep(0.0, 1.5, field(536, 70, 70, 1.6))
    nick = worn * np.exp(-chip / 0.0024) * smoothstep(-0.2, 1.4, field(537, 40, 40, 1.5))
    dust = np.exp(-edge / 0.010) * smoothstep(-0.4, 1.4, field(538, 30, 30, 1.1)) * 0.45
    speck = smoothstep(2.2, 2.9, field(539, 9, 9, 1.1)) * 0.5
    lines = scratches(540, 46, (0.10, 0.55), 0.0012) * smoothstep(-0.6, 1.0, field(541, 80, 80, 1.6))
    heat = np.clip(0.06 + 0.66 * sheen * (0.35 + 0.65 * grime) + 0.8 * lip + 0.5 * nick + 0.40 * dust + 0.3 * speck + 0.32 * lines, 0, 1)
    alpha = np.clip(0.74 + 0.14 * grime + 0.3 * dust + 0.2 * worn + 0.3 * lip - 0.18 * smoothstep(0.5, 1.6, field(542, 110, 110, 1.8)), 0, 1)
    burns = fx_channels.ranked(edge * 12 + 0.25 * field(543, 60, 60, 1.6), np.ones((N, N), bool))
    return np.stack([heat, burns, np.zeros((N, N)), alpha], axis=-1)


def make_broken_pane() -> np.ndarray:
    # A pane somebody put a fist through: long cracks with dust in them, dirt
    # in patches, and real holes where pieces fell out. Repeats both ways.
    plate, edge = breaks(561, 9, 0.012)
    _, finer = breaks(566, 12, 0.030)
    rng = np.random.default_rng(571)
    tone = rng.random(4096)[plate]
    hole = (rng.random(4096) < 0.24)[plate]
    # A hole keeps slivers of its piece along part of its edge.
    left = 0.004 + 0.010 * np.clip(field(572, 60, 60, 1.6), 0, 2)
    solid = np.where(hole, smoothstep(left + 0.003, left, edge), 1.0)
    dirt = np.clip(0.45 + 0.45 * field(573, 150, 190, 1.4), 0, 1)
    caught = smoothstep(-0.5, 1.4, field(575, 60, 60, 1.6))
    crack = np.exp(-edge / (0.0018 + 0.0030 * caught))
    dust = np.exp(-edge / 0.014) * smoothstep(-0.2, 1.4, field(577, 34, 34, 1.2))
    hair = np.exp(-finer / 0.0018) * smoothstep(0.5, 1.6, field(574, 150, 150, 1.9))
    lip = np.where(hole, np.exp(-np.abs(edge - left) / 0.0022), 0) * caught
    lines = scratches(576, 34, (0.08, 0.4), 0.0012)
    heat = np.clip(0.06 + 0.34 * tone**2 + 0.22 * dirt**2 + crack * (0.12 + 0.75 * caught) + 0.25 * dust + 0.4 * hair + lip + 0.22 * lines, 0, 1)
    alpha = np.clip(solid * (0.22 + 0.22 * tone + 0.32 * dirt**1.6 + 0.5 * crack + 0.28 * dust + 0.4 * hair + 0.8 * lip + 0.18 * lines), 0, 1)
    burns = fx_channels.ranked(tone * 0.6 + edge * 6 + 0.2 * dirt, np.ones((N, N), bool))
    return np.stack([heat, burns, np.zeros((N, N)), alpha], axis=-1)


def carried(u: np.ndarray, v: np.ndarray, seed: int, drift, steps: int, push: float, wrap: bool):
    """Where the dye at each pixel came from: traced back through a curling
    flow (pixels), so shapes are drawn out into fine filaments that never
    blur. `drift(u, v)` is the steady flow laid under the curls."""
    flows = []
    for k, (size, share) in enumerate(((230, 1.0), (105, 0.75), (46, 0.42))):
        stream = field(seed + k, size, size, 1.9)
        # Along the lines of the stream function: no sources, no sinks.
        flows.append((share * size / 9 * (np.roll(stream, -1, 0) - np.roll(stream, 1, 0)),
                      -share * size / 9 * (np.roll(stream, -1, 1) - np.roll(stream, 1, 1))))
    for _ in range(steps):
        du, dv = drift(u, v)
        for fu, fv in flows:
            du, dv = du + push * sample(fu, u, v), dv + push * sample(fv, u, v)
        u, v = u - du, v - dv
        if not wrap:
            u, v = np.clip(u, -N, 2 * N), np.clip(v, -N, 2 * N)
    return u, v


def inked(dye: np.ndarray, seed: int, window: np.ndarray) -> np.ndarray:
    """Dye as ink: opaque and unlit inside, light only along its torn edge."""
    alpha = smoothstep(0.10, 0.52, dye) * window
    thin = smoothstep(0.04, 0.30, dye) * (1 - smoothstep(0.34, 0.80, dye))
    caught = smoothstep(-0.6, 1.3, field(seed, 80, 80, 1.6))
    heat = np.clip(thin * (0.25 + 0.75 * caught), 0, 1) * window
    return layer(heat, ranks(dye + 0.16 * field(seed + 1, 44, 44, 1.5), alpha), alpha)


def make_ink() -> np.ndarray:
    # A tuft of torn dark, rooted at the bottom and dragged up into threads.
    v, u = np.mgrid[0:N, 0:N].astype(float)

    def drift(u, v):
        up = np.clip((N * 0.95 - v) / (N * 0.95), 0, 1)
        return (u / N - 0.5) * 1.1 * up, -(0.9 + 6.2 * up)
    a, b = carried(u, v, 901, drift, 64, 0.46, False)
    x, y = a / N * 2 - 1, b / N * 2 - 1
    at = np.clip(b, 0, N - 1).astype(int), np.clip(a, 0, N - 1).astype(int)
    # Torn along the pull: the root is many uneven roots, not one lump.
    root = 1.05 - np.hypot(x / 0.46, (y - 0.70) / 0.20) + 0.42 * field(907, 34, 160, 1.5)[at] + 0.22 * field(908, 70, 70, 1.6)[at]
    return inked(np.clip(root, 0, 1), 911, EDGE * smoothstep(1.0, 0.84, y_of(v)))


def y_of(v: np.ndarray) -> np.ndarray:
    return (v + 0.5) / N * 2 - 1


def make_ribbon_ink() -> np.ndarray:
    # A band of the same, tiling along U, its edges pulled into threads.
    v, u = np.mgrid[0:N, 0:N].astype(float)
    a, b = carried(u, v, 921, lambda u, v: (3.4, 0.0), 44, 0.42, True)
    y = np.abs(b / N * 2 - 1)
    grain = 0.36 * sample(field(927, 200, 22, 1.4), a, b) + 0.16 * sample(field(928, 60, 60, 1.6), a, b)
    dye = np.clip(1.02 - y / 0.34 + grain, 0, 1)
    return inked(dye, 931, 1 - smoothstep(0.74, 0.97, np.abs(y_of(v))))


def make_blade_cut() -> np.ndarray:
    # One stroke of an edge from left to right, bowed upward: a razor line
    # along its outside, the light it drags fraying away inside it.
    x, y = grid()
    cy, big = 0.86, 1.30
    far = np.hypot(x, y - cy)
    way = np.arctan2(x, cy - y)  # 0 at the top of the bow
    reach = 0.78
    t = np.clip((way + reach) / (2 * reach), 0, 1)
    # Thin where the stroke starts, deepest late, gone to a point at its end.
    body = np.where(np.abs(way) < reach, np.clip(np.sin(np.pi * t**1.7), 0, 1) ** 0.8, 0)
    inward = big - far + 0.006 * field(941, 300, 300, 1.8)
    fine = sample(field(942, 900, 7, 1.15), t * N * 0.55, inward * N * 0.62)
    coarse = sample(field(943, 600, 26, 1.4), t * N * 0.55, inward * N * 0.62)
    deep = 0.52 * body * (1 + 0.16 * sample(field(944, 120, 120, 1.6), t * N, np.full((N, N), 40.0))) + 1e-4
    within = np.where(inward > 0, np.clip(inward / deep, 0, 1), 1)
    near = 1 - within
    strands = smoothstep(-0.2, 1.5, 0.75 * fine + 0.75 * coarse + 1.5 * near - 0.45)
    drag = strands * near**0.9 * body**0.5
    wide = 0.012 * body + 1e-4
    edge = np.exp(-(((inward - 0.012) / wide) ** 2)) * body
    halo = np.exp(-np.abs(inward) / 0.025) * body * 0.2
    alpha = np.clip(np.maximum(edge * 1.2, drag) + halo, 0, 1) * EDGE
    heat = np.clip(edge * 1.2 + drag * near**2 * 0.85, 0, 1)
    # It goes from its tail and its inside first; the edge stays longest.
    return layer(heat, ranks(0.7 * t + 0.9 * edge + 0.8 * near + 0.12 * fine, alpha), alpha)


# What of a render's light is full heat: the rest of its range is the body
# colour's shades. Matter that is black by itself is lit from less.
TOLD = {"rubble": 0.62, "stones": 0.52, "crater": 0.42, "wound": 0.30, "pour": 0.34, "gobs": 0.34,
        "cleft": 0.26, "scar": 0.26, "verdict": 0.26, "word": 1.0, "crossed": 1.0, "reel": 0.30,
        "drag": 0.30}


def told(name: str) -> np.ndarray:
    """A picture of render_told.py's: its light as heat (the shader squares
    it back), its cover as alpha."""
    path = Path("target/vfx-cache/told") / f"{name}.npy"
    if not path.exists():
        sys.exit(f"{path} is missing: run scripts/vfx/render_told.py {name} first")
    raw = np.nan_to_num(np.load(path)).astype(np.float64)
    step = len(raw) // N
    small = raw.reshape(N, step, N, step, 2).mean(axis=(1, 3))
    light, cover = small[..., 0], np.clip(small[..., 1], 0, 1)
    light = light / np.maximum(cover, 1e-3)
    heat = np.sqrt(np.clip(light / TOLD[name], 0, 1))
    # It breaks up in lumps, thin parts first.
    solid = fx_channels.blur(cover.astype(np.float32), 9)
    erosion = 0.55 * fbm(97 + LAYERS.index(name), 7, 2) + 0.45 * solid
    out = layer(heat, np.clip(erosion, 0, 1), cover, blue=np.zeros_like(heat))
    if name != "pour":  # it runs on from its end to its start
        out[..., 3] *= fx_channels.window(N, 1, 3)
    return out


def make_coal_ring() -> np.ndarray:
    # Coals raked round a body: lumps of every size crowded along two torn,
    # uneven arms that wind inward, stray ones between and outside, fire in
    # the gaps and drawn out along the whirl. Never an even ring. Coarse and
    # hot, over a bed of dark ash: from the game's camera it is some sixty
    # pixels across, where small coals blur into brown.
    x, y = grid()
    r, way = np.hypot(x, y), np.arctan2(y, x)
    rng = np.random.default_rng(951)
    wind = way + 1.9 * np.log(np.maximum(r, 0.05))
    around = (wind / (2 * np.pi)) % 1.0
    # How thick the bed lies: a function of the way round and of the radius.
    def bed(radius, turned):
        arm = 0.55 + 0.33 * np.cos(2 * turned + 0.4) + 0.24 * np.cos(3 * turned + 2.1) + 0.14 * np.cos(7 * turned)
        mid = 0.60 + 0.07 * np.cos(turned + 1.0) + 0.04 * np.cos(5 * turned)
        return np.exp(-(((radius - mid) / 0.17) ** 2)) * np.clip(arm, 0.05, 1)

    lumps, heat, depth = (np.zeros((N, N)) for _ in range(3))
    placed = []
    for _ in range(9000):
        radius, angle = rng.uniform(0.2, 0.9), rng.uniform(-np.pi, np.pi)
        thick = bed(radius, angle + 1.9 * np.log(radius))
        if rng.uniform() > thick**1.3 + 0.012:
            continue
        size = 0.017 + 0.088 * rng.uniform() ** 1.9 * (0.3 + thick)
        px, py = radius * np.cos(angle), radius * np.sin(angle)
        if any((px - a) ** 2 + (py - b) ** 2 < (0.86 * (size + c)) ** 2 for a, b, c in placed):
            continue
        placed.append((px, py, size))
        x0, x1 = (int((px + d * size * 1.8 + 1) * N / 2) for d in (-1, 1))
        y0, y1 = (int((py + d * size * 1.8 + 1) * N / 2) for d in (-1, 1))
        box = (slice(max(y0, 0), y1 + 2), slice(max(x0, 0), x1 + 2))
        turn = angle + 1.2 + rng.uniform(-0.5, 0.5)
        u = ((x[box] - px) * np.cos(turn) + (y[box] - py) * np.sin(turn)) / size
        v = (-(x[box] - px) * np.sin(turn) + (y[box] - py) * np.cos(turn)) / (size * rng.uniform(0.6, 0.95))
        # Facets: a lump is the inside of a few straight cuts.
        cuts = rng.uniform(0, 2 * np.pi, 6)
        off = max(1e-3, 1.0) * rng.uniform(0.72, 1.05, 6)
        inside = np.min([o - (u * np.cos(c) + v * np.sin(c)) for c, o in zip(cuts, off)], axis=0)
        inside = np.minimum(inside, 1.15 - np.hypot(u, v))
        piece = smoothstep(0.0, 0.10, inside)
        burning = rng.uniform() ** 0.9 * (0.3 + 1.1 * thick)
        rim = np.exp(-((inside / 0.24) ** 2)) * (0.4 + 0.7 * burning) + burning**2 * smoothstep(0.1, 0.6, inside) * 0.5
        lumps[box] = np.maximum(lumps[box], piece)
        heat[box] = np.where(piece > 0.3, rim * piece, heat[box])
        depth[box] = np.maximum(depth[box], piece * (0.35 + 0.6 * burning))
    thick = bed(r, wind)
    # Fire along the whirl, licking and torn, brightest under the thick bed.
    torn = r + 0.035 * field(954, 70, 70, 1.7) + 0.016 * field(955, 24, 24, 1.5)
    curl = around * N + 34 * field(956, 90, 90, 1.7)
    fine = sample(field(952, 90, 13, 1.35), curl, torn * N * 0.95)
    wide = sample(field(953, 70, 46, 1.6), curl, torn * N * 0.95)
    fire = smoothstep(0.1, 1.2, 0.5 * fine + 0.7 * wide + 1.7 * thick - 0.45) * smoothstep(0.08, 0.45, thick)
    glow = fire * (1 - lumps)
    ash = np.clip(thick * 1.5 + 0.3 * wide * thick, 0, 1) * 0.85
    heat = np.clip(np.maximum(heat, glow * (0.35 + 0.65 * thick)), 0, 1)
    alpha = np.clip(np.maximum(np.maximum(lumps, glow * 0.95), ash), 0, 1) * EDGE
    return layer(heat, ranks(depth * 0.7 + thick * 0.5 + 0.4 * glow, alpha), alpha)


MAKERS = {
    "noise": make_noise,
    "glow": make_glow,
    "spark": make_spark,
    "ember": make_ember,
    "smoke": make_smoke,
    "wisp": make_wisp,
    "crack": make_crack,
    "ring": make_ring,
    "streak": make_streak,
    "shard": make_shard,
    "flame": make_flame,
    "mote": make_mote,
    "ribbon-fire": make_ribbon_fire,
    "ribbon-energy": make_ribbon_energy,
    "rift-cut": make_rift_cut,
    "seam-line": make_seam_line,
    "scorch-line": make_scorch_line,
    "scorch-round": make_scorch_round,
    "glass": make_glass,
    "spark-streak": make_spark_streak,
    "flash": make_flash,
    "shockwave": make_shockwave,
    "bolt-head": make_bolt_head,
    "burst-streaks": make_burst_streaks,
    "flame-scrap": make_flame_scrap,
    "fleck": make_fleck,
    "rough-glass": make_rough_glass,
    "broken-pane": make_broken_pane,
    "ink": make_ink,
    "ribbon-ink": make_ribbon_ink,
    "blade-cut": make_blade_cut,
    "coal-ring": make_coal_ring,
}

MAKERS |= {name: (lambda name=name: told(name)) for name in TOLD}

# How the review sheet draws the layers that are not fire.
LOOKS = {"smoke": "smoke", "ribbon-energy": "energy", "rift-cut": "energy", "seam-line": "energy",
         "shockwave": "energy", "crack": "energy", "wisp": "energy", "shard": "energy",
         "scorch-line": "scorch", "scorch-round": "scorch", "fleck": "scorch",
         "rough-glass": "energy", "broken-pane": "energy",
         "ink": "scorch", "ribbon-ink": "scorch", "blade-cut": "energy",
         "coal-ring": "scorch", **dict.fromkeys(TOLD, "glass")}


def emblem(name: str) -> np.ndarray:
    """A picture of make_emblems.py's in its own colours, its shine as alpha."""
    path = Path("target/vfx-cache/told") / f"{name}.npy"
    if not path.exists():
        sys.exit(f"{path} is missing: run scripts/vfx/make_emblems.py first")
    return np.load(path).astype(np.float64)


EMBLEMS = ("emblem-eye", "emblem-shield")
MAKERS |= {name: (lambda name=name: emblem(name)) for name in EMBLEMS}


def from_painting(path: Path) -> np.ndarray:
    """A painted element on black: brightness is coverage, its top heat."""
    image = Image.open(path).convert("RGB").resize((N, N), Image.Resampling.LANCZOS)
    rgb = np.asarray(image).astype(float) / 255.0
    value = rgb.max(axis=-1)
    alpha = smoothstep(0.06, 0.55, value)
    heat = smoothstep(0.55, 0.95, value)
    erosion = 1 - value * 0.6 + fbm(7, 6, 3) * 0.4
    return layer(heat, np.clip(erosion, 0, 1), alpha)


def review(layers: list[np.ndarray], folder: Path) -> None:
    """The layers as the game draws them, on a dark and on a pale ground."""
    folder.mkdir(parents=True, exist_ok=True)
    for ground, colour in (("dark", fx_preview.DARK), ("pale", fx_preview.PALE)):
        tiles = []
        for name, data in zip(LAYERS, layers):
            if name in ("noise", "glass"):
                tiles.append((data[..., :3] * 255).astype(np.uint8))
            else:
                tiles.append(fx_preview.draw(data, LOOKS.get(name, "fire"), ground=colour))
        fx_preview.contact(tiles, 6, 320).save(folder / f"layers-{ground}.png")
        fx_preview.contact(tiles, 10, 100).save(folder / f"layers-{ground}-small.png")


def stored(name: str, data: np.ndarray) -> np.ndarray:
    """Bytes as small as looks the same: seven bits where the eye reads a
    ramp, five for where it burns away, all eight for wide soft glows."""
    if name in EMBLEMS:
        steps = (63, 63, 63, 15)
    elif name in ("noise", "glass"):
        steps = (127, 127, 127, 127)
    elif name in ("glow", "flash", "mote"):
        steps = (127, 31, 31, 255)
    elif name in TOLD:
        steps = (31, 7, 1, 31)  # grainy matter: it hides the steps
    elif name in TILING:
        steps = (63, 15, 15, 31)  # busy all over: coarser, or it packs badly
    else:
        steps = (127, 31, 63, 127)
    steps = np.array(steps)
    out = (np.round(data * steps) / steps * 255 + 0.5).astype(np.uint8)
    if name not in ("noise", "glass", *EMBLEMS):
        out[out[..., 3] == 0] = 0  # nothing there: nothing stored
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/vfx/effects.png")
    parser.add_argument("--review", default="target/vfx-review", help="folder for the review sheets")
    parser.add_argument("--only", nargs="+", metavar="NAME", choices=LAYERS,
                        help="draw these alone and keep the rest of --out as they are (for a machine without the caches)")
    parser.add_argument("--paint", action="append", default=[], help="NAME=PATH")
    args = parser.parse_args()
    paints = {name: f"assets/vfx/source/{name}.png" for name in PAINTED
              if Path(f"assets/vfx/source/{name}.png").exists()}
    kept = {}
    if args.only:
        old = np.asarray(Image.open(args.out))
        kept = {name: old[k * N:(k + 1) * N] for k, name in enumerate(LAYERS)
                if name not in args.only and (k + 1) * N <= len(old)}
        missing = [name for name in LAYERS if name not in kept and name not in args.only]
        if missing:
            sys.exit(f"{args.out} does not hold {missing}")
    for name in PAINTED:
        if name not in paints and name not in kept:
            print(f"warning: no master for {name}; drawing it procedurally")
    paints.update(dict(item.split("=", 1) for item in args.paint))
    layers = []
    for name in LAYERS:
        if name in kept:
            layers.append(kept[name])
            continue
        data = from_painting(Path(paints[name])) if name in paints else MAKERS[name]()
        layers.append(stored(name, np.clip(np.nan_to_num(data), 0, 1)))
    stacked = np.concatenate(layers, axis=0)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(stacked).save(out, optimize=True)
    # Packed again without touching a pixel: some 11% less to download.
    oxipng.optimize(out, level=6, optimize_alpha=False)
    print(f"{out}: {len(LAYERS)} layers of {N} px, {out.stat().st_size:,} bytes")
    review([data / 255.0 for data in layers], Path(args.review))


if __name__ == "__main__":
    main()
