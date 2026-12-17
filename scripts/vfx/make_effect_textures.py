#!/usr/bin/env python3
"""Paint the spell effect sprite layers (ADR 0130) by code.

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        python scripts/vfx/make_effect_textures.py [--out assets/vfx/effects.png] [--sheet PATH]

Writes one PNG: LAYER_SIZE-pixel square layers stacked top to bottom, in the
order of `LAYERS` (which must match `[fx_assets].layers` in
assets/data/visuals.toml; the client's tests compare them). The PNG is data,
not colour (the client loads it linear):

- red: heat, where the effect's hot colour shows through its body colour;
- green: an erosion map, where it burns away first as it dissolves
  (low erodes first);
- blue: unused (0), except in `noise`;
- alpha: coverage.

`noise` is layer 0 and tiles: red smooth noise, green cells, blue ridges.
The shader scrolls it under every sprite to bend and erode it.

Everything is deterministic (fixed seeds). The look aims at the painted
ability icons: soft-edged shapes broken by brush-like streaks and a few
flat tonal steps, never photographic.

Painted elements replace some layers: greyscale-on-black masters in
`assets/vfx/source/` (gitignored; made with Meshy's image editor from
this script's own layers, provenance and hashes in assets/README.md),
their brightness becoming coverage and their brightest parts heat. A
master that is missing falls back to the procedural layer, with a
warning. `--paint NAME=PATH` names another master for a layer.
"""
from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np
from PIL import Image

LAYER_SIZE = 256
LAYERS = [
    "noise",
    "glow",
    "flare",
    "spark",
    "ember",
    "smoke",
    "wisp",
    "crack",
    "ring",
    "streak",
    "energy",
    "shard",
    "circle",
    "flame",
    "burst",
    "mote",
]

N = LAYER_SIZE

# Layers painted from a master in assets/vfx/source/ when it is there.
PAINTED = ["smoke", "burst", "wisp", "crack"]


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


def painted(x: np.ndarray, steps: int = 4, softness: float = 0.35) -> np.ndarray:
    """A few flat tonal steps with soft joins: the painted look."""
    x = np.clip(x, 0, 1)
    q = np.floor(x * steps) / steps
    frac = x * steps - np.floor(x * steps)
    blend = smoothstep(1 - softness, 1.0, frac) / steps
    return np.clip(q + blend, 0, 1)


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
    return layer(painted(heat, 5, 0.6), erosion, alpha)


def make_flare() -> np.ndarray:
    x, y = warp(31, 0.06)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    rng = np.random.default_rng(32)
    rays = np.zeros_like(r)
    for k in range(7):
        angle = k / 7 * np.pi * 2 + rng.uniform(-0.25, 0.25)
        length = rng.uniform(0.55, 0.98)
        width = rng.uniform(0.05, 0.11)
        d = np.angle(np.exp(1j * (a - angle)))
        ray = np.clip(1 - np.abs(d) / (width * (1.2 - r / length)), 0, 1)
        ray *= np.clip(1 - r / length, 0, 1)
        rays = np.maximum(rays, ray)
    core = np.clip(1 - r / 0.3, 0, 1) ** 1.5
    alpha = np.clip(rays * 1.3 + core, 0, 1)
    heat = np.clip(core * 1.2 + rays * 0.35, 0, 1)
    erosion = fbm(33, 5, 4) * 0.5 + (1 - r) * 0.5
    return layer(painted(heat, 4), erosion, painted(alpha, 5, 0.5))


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


def make_ember() -> np.ndarray:
    x, y = warp(51, 0.35)
    r = np.hypot(x * 1.1, y * 0.95)
    alpha = painted(np.clip(1 - r / 0.62, 0, 1) ** 0.9, 4, 0.4)
    heat = painted(np.clip(1 - r / 0.38, 0, 1), 3, 0.5)
    erosion = fbm(52, 6, 4)
    return layer(heat, erosion, alpha)


def make_smoke() -> np.ndarray:
    x, y = warp(61, 0.25)
    rng = np.random.default_rng(62)
    puff = np.zeros_like(x)
    for _ in range(9):
        cx, cy = rng.uniform(-0.35, 0.35, 2)
        rr = rng.uniform(0.25, 0.45)
        puff = np.maximum(puff, np.clip(1 - np.hypot(x - cx, y - cy) / rr, 0, 1))
    detail = fbm(63, 6, 5)
    alpha = painted(np.clip(puff * 1.6 - 0.15 + (detail - 0.5) * 0.5, 0, 1), 4, 0.6)
    heat = np.clip(puff - 0.6, 0, 1) * 0.6
    erosion = detail
    return layer(heat, erosion, alpha * 0.85)


def make_wisp() -> np.ndarray:
    x, y = grid()
    # An S-curved stroke from left to right, tapering at both ends.
    t = (x + 0.95) / 1.9
    centre = 0.28 * np.sin(t * np.pi * 1.6 - 0.3) * np.sin(t * np.pi)
    width = 0.13 * np.sin(np.clip(t, 0, 1) * np.pi) ** 0.8 + 0.005
    d = np.abs(y - centre) / width
    stroke = np.clip(1 - d, 0, 1) ** 0.8
    brush = streaks(71, 0.0, 22)
    alpha = painted(np.clip(stroke * (0.7 + brush * 0.6), 0, 1), 4, 0.5)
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
    alpha = painted(np.clip(core * 1.2 + halo ** 1.5 * 0.7, 0, 1), 4, 0.5)
    heat = np.clip(core * 1.3, 0, 1)
    _, y = grid()
    erosion = (y + 1) / 2 * 0.6 + fbm(82, 6, 3) * 0.4
    return layer(heat, erosion, alpha)


def make_ring() -> np.ndarray:
    x, y = warp(91, 0.05)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    wobble = 0.03 * np.sin(a * 5 + 1.3) + 0.02 * np.sin(a * 11)
    band = np.clip(1 - np.abs(r - 0.82 - wobble) / 0.08, 0, 1) ** 1.2
    brush = streaks(92, a + np.pi / 2, 30)
    alpha = painted(np.clip(band * (0.65 + brush * 0.6), 0, 1), 4, 0.5)
    heat = np.clip(band - 0.5, 0, 1) * 2
    erosion = (np.cos(a * 3) * 0.5 + 0.5) * 0.4 + brush * 0.6
    return layer(heat, erosion, alpha)


def make_streak() -> np.ndarray:
    x, y = grid()
    t = (x + 1) / 2
    across = np.clip(1 - np.abs(y) / 0.42, 0, 1) ** 1.3
    brush = streaks(101, 0.0, 26)
    alpha = painted(np.clip(across * (0.55 + brush * 0.6) * (0.15 + 0.85 * t), 0, 1), 4, 0.5)
    heat = np.clip(across ** 2 * t ** 1.5 * 1.3, 0, 1)
    erosion = 1 - t * 0.7 + brush * 0.2
    return layer(heat, erosion, alpha)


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


def make_energy() -> np.ndarray:
    # Tiles along U (x): noise stretched along it; V fades at the edges.
    rng = np.random.default_rng(111)
    stretched = np.zeros((N, N))
    total = 0.0
    for cu, cv, amp in [(3, 9, 1.0), (6, 18, 0.5), (12, 36, 0.25), (24, 72, 0.12)]:
        stretched += periodic_noise2(rng, cu, cv) * amp
        total += amp
    stretched /= total
    stretched = (stretched - stretched.min()) / np.ptp(stretched)
    _, y = grid()
    edge = np.clip(1 - np.abs(y) / 0.85, 0, 1) ** 0.8
    flow = painted(np.clip((stretched - 0.35) * 2.0, 0, 1), 4, 0.55)
    alpha = np.clip(edge * (0.3 + flow * 0.9), 0, 1)
    heat = np.clip(flow * edge ** 2 * 1.2, 0, 1)
    erosion = stretched
    out = np.stack([heat, erosion, np.zeros((N, N)), alpha], axis=-1)
    out[:2, :, 3] = out[-2:, :, 3] = 0
    return np.clip(out, 0, 1)


def make_shard() -> np.ndarray:
    x, y = grid()
    rng = np.random.default_rng(121)
    # A long, uneven quadrilateral blade of glass with two facets.
    tip, butt = np.array([0.0, -0.9]), np.array([0.05, 0.88])
    left, right = np.array([-0.3, 0.15]), np.array([0.26, -0.05])
    def side(a, b):
        return (x - a[0]) * (b[1] - a[1]) - (y - a[1]) * (b[0] - a[0])
    inside = (side(tip, right) <= 0) & (side(right, butt) <= 0) & (side(butt, left) <= 0) & (side(left, tip) <= 0)
    inside = inside.astype(float)
    facet = np.where(side(tip, butt) > 0, 0.85, 0.45)
    edge = np.zeros((N, N))
    draw_polyline(edge, [tip, right, butt, left, tip], 0.03)
    draw_polyline(edge, [tip, butt], 0.02, 0.7)
    alpha = np.clip(inside * 0.75 + edge * 0.6, 0, 1)
    heat = np.clip(edge * 1.2 + inside * facet * 0.3, 0, 1)
    erosion = fbm(122, 5, 3) * 0.5 + (y + 1) / 4
    del rng
    return layer(heat, erosion, alpha)


def make_circle() -> np.ndarray:
    x, y = warp(131, 0.04)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    rim = np.clip(1 - np.abs(r - 0.9) / 0.05, 0, 1)
    inner = np.clip(1 - np.abs(r - 0.78) / 0.015, 0, 1) * 0.55
    rng = np.random.default_rng(132)
    web = np.zeros((N, N))
    for k in range(9):
        angle = k / 9 * 2 * np.pi + rng.uniform(-0.2, 0.2)
        start = np.array([np.cos(angle), np.sin(angle)]) * 0.88
        end = np.array([np.cos(angle), np.sin(angle)]) * rng.uniform(0.25, 0.55)
        draw_polyline(web, jagged_line(rng, start, end, 4, 0.25), 0.012, 0.6)
    fill = np.clip(1 - r / 0.9, 0, 1) ** 0.5 * 0.18 * (r < 0.9)
    alpha = painted(np.clip(rim + inner + web + fill, 0, 1), 4, 0.5)
    heat = np.clip(rim * 0.9 + web * 0.5, 0, 1)
    erosion = (np.sin(a * 4) * 0.5 + 0.5) * 0.3 + fbm(133, 5, 4) * 0.7
    return layer(heat, erosion, alpha)


def make_flame() -> np.ndarray:
    # Four frames, 2x2, of a flame tongue licking upward.
    half = N // 2
    out = np.zeros((N, N, 4))
    c = (np.arange(half) + 0.5) / half * 2 - 1
    x, y = np.meshgrid(c, c)
    for frame in range(4):
        noise = fbm(141 + frame, 3, 4, half) - 0.5
        sway = 0.18 * np.sin(frame * 1.6 + (1 - y) * 2.5)
        xx = x - sway * (1 - y) * 0.5 + noise * 0.35
        height = (1 - y) / 2  # 0 at the bottom, 1 at the top
        width = 0.55 * (1 - height) ** 0.8 * smoothstep(0.0, 0.15, height + 0.05)
        body = np.clip(1 - np.abs(xx) / np.maximum(width, 1e-3), 0, 1)
        body *= smoothstep(1.0, 0.7 + 0.05 * frame, height)
        alpha = painted(np.clip(body * 1.3, 0, 1), 4, 0.5)
        heat = painted(np.clip(body * (1 - height) * 1.5 - 0.2, 0, 1), 3, 0.5)
        erosion = height * 0.5 + (noise + 0.5) * 0.5
        tile = np.stack([heat, 1 - erosion, np.zeros_like(heat), alpha], axis=-1)
        tile[:2] = tile[-2:] = 0
        tile[:, :2] = tile[:, -2:] = 0
        oy, ox = (frame // 2) * half, (frame % 2) * half
        out[oy : oy + half, ox : ox + half] = tile
    return np.clip(out, 0, 1)


def make_burst() -> np.ndarray:
    x, y = warp(151, 0.08)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    rng = np.random.default_rng(152)
    spikes = np.zeros_like(r)
    for _ in range(16):
        angle = rng.uniform(0, 2 * np.pi)
        length = rng.uniform(0.45, 0.95)
        width = rng.uniform(0.06, 0.16)
        d = np.angle(np.exp(1j * (a - angle)))
        spike = np.clip(1 - np.abs(d) / (width * np.clip(1 - r / length, 0, 1) + 1e-3), 0, 1)
        spike *= r < length
        spikes = np.maximum(spikes, spike)
    blob = np.clip(1 - r / (0.42 + 0.08 * np.sin(a * 6)), 0, 1)
    alpha = painted(np.clip(spikes + blob * 1.4, 0, 1), 4, 0.45)
    heat = painted(np.clip(blob * 1.5 - 0.15, 0, 1), 3, 0.5)
    erosion = (1 - r) * 0.5 + fbm(153, 5, 4) * 0.5
    return layer(heat, erosion, alpha)


def make_mote() -> np.ndarray:
    x, y = grid()
    r = np.hypot(x, y)
    cross = np.maximum(
        np.clip(1 - np.abs(x) / 0.05, 0, 1) * np.clip(1 - np.abs(y) / 0.85, 0, 1),
        np.clip(1 - np.abs(y) / 0.05, 0, 1) * np.clip(1 - np.abs(x) / 0.6, 0, 1),
    )
    halo = np.clip(1 - r / 0.55, 0, 1) ** 2
    core = np.clip(1 - r / 0.18, 0, 1)
    alpha = np.clip(cross + halo * 0.6 + core, 0, 1)
    heat = np.clip(core * 1.4 + cross * 0.5, 0, 1)
    return layer(heat, 1 - r * 0.5, alpha)


MAKERS = {
    "noise": make_noise,
    "glow": make_glow,
    "flare": make_flare,
    "spark": make_spark,
    "ember": make_ember,
    "smoke": make_smoke,
    "wisp": make_wisp,
    "crack": make_crack,
    "ring": make_ring,
    "streak": make_streak,
    "energy": make_energy,
    "shard": make_shard,
    "circle": make_circle,
    "flame": make_flame,
    "burst": make_burst,
    "mote": make_mote,
}


def from_painting(path: Path) -> np.ndarray:
    """A painted element on black: brightness is coverage, its top heat."""
    image = Image.open(path).convert("RGB").resize((N, N), Image.Resampling.LANCZOS)
    rgb = np.asarray(image).astype(float) / 255.0
    value = rgb.max(axis=-1)
    alpha = smoothstep(0.06, 0.55, value)
    heat = smoothstep(0.55, 0.95, value)
    erosion = 1 - value * 0.6 + fbm(7, 6, 3) * 0.4
    return layer(heat, np.clip(erosion, 0, 1), alpha)


def contact_sheet(layers: list[np.ndarray], path: Path) -> None:
    """The layers over a dark ground, coverage as brightness and heat as
    warmth, in a 4-wide grid, for review."""
    cols = 4
    rows = (len(layers) + cols - 1) // cols
    sheet = np.zeros((rows * N, cols * N, 3))
    for i, data in enumerate(layers):
        heat, alpha = data[..., 0], data[..., 3]
        body = np.stack([0.35 * alpha, 0.55 * alpha, 0.95 * alpha], axis=-1)
        hot = np.stack([alpha, 0.85 * alpha, 0.6 * alpha], axis=-1)
        rgb = body * (1 - heat[..., None]) + hot * heat[..., None]
        if LAYERS[i] == "noise":
            rgb = data[..., :3]
        r, c = divmod(i, cols)
        sheet[r * N : (r + 1) * N, c * N : (c + 1) * N] = rgb
    Image.fromarray((np.clip(sheet, 0, 1) * 255).astype(np.uint8)).save(path)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default="assets/vfx/effects.png")
    parser.add_argument("--sheet", default=None, help="also write a review sheet here")
    parser.add_argument("--paint", action="append", default=[], help="NAME=PATH")
    args = parser.parse_args()
    paints = {
        name: f"assets/vfx/source/{name}.png"
        for name in PAINTED
        if Path(f"assets/vfx/source/{name}.png").exists()
    }
    for name in PAINTED:
        if name not in paints:
            print(f"warning: no master for {name}; drawing it procedurally")
    paints.update(dict(item.split("=", 1) for item in args.paint))
    layers = []
    for name in LAYERS:
        if name in paints:
            layers.append(from_painting(Path(paints[name])))
        else:
            layers.append(MAKERS[name]())
    stacked = np.concatenate(layers, axis=0)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((np.clip(stacked, 0, 1) * 255 + 0.5).astype(np.uint8)).save(
        out, optimize=True
    )
    print(f"{out}: {len(LAYERS)} layers of {N} px, {out.stat().st_size:,} bytes")
    if args.sheet:
        Path(args.sheet).parent.mkdir(parents=True, exist_ok=True)
        contact_sheet(layers, Path(args.sheet))
        print(f"review sheet: {args.sheet}")


if __name__ == "__main__":
    main()
