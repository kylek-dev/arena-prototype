"""Draws blood the way the game's shader does (ADR 0200), for review: from
which way its face points, how thick it is and how much of the pixel it fills,
or from the width of its ropes. NumPy only."""
from __future__ import annotations

import numpy as np

from fx_preview import to_srgb


def noise(x, y, seed):
    """Smooth noise, 0 to 1."""
    def lattice(i, j):
        h = np.sin(i * 127.1 + j * 311.7 + seed * 74.7) * 43758.5453
        return h - np.floor(h)
    i, j = np.floor(x), np.floor(y)
    f, g = x - i, y - j
    f, g = f * f * (3 - 2 * f), g * g * (3 - 2 * g)
    top = lattice(i, j) * (1 - f) + lattice(i + 1, j) * f
    low = lattice(i, j + 1) * (1 - f) + lattice(i + 1, j + 1) * f
    return top * (1 - g) + low * g


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def room(rx, ry, rz, wobble):
    """What a wet face mirrors: a dark room, one tall window to the left, torn
    by whatever stands before it, and a low far light on the right."""
    window = step(0.34, 0.44, -rx) * step(0.86, 0.72, -rx) * step(-0.35, 0.0, ry) * step(0.95, 0.7, ry) * step(0.32, 0.5, wobble)
    far = step(0.62, 0.95, rx) * step(-0.7, 0.2, ry) * 0.3
    above = step(0.55, 1.0, ry) * 0.16
    return window * 2.6 + far + above


def wet(nx, ny, thick, cover, ground, wobble, lit=0.0):
    """`thick` in units of how deep light gets. `lit`: the infusion's own."""
    up = np.sqrt(np.clip(1 - nx * nx - ny * ny, 0.0, 1))
    red = np.array([0.30, 0.004, 0.006])
    through = np.exp(-thick[..., None] * np.array([2.1, 13.0, 11.0]))
    light = 0.5 + 0.35 * ny - 0.25 * nx + 0.25 * up
    body = red * 0.10 * light[..., None]
    # Light that came through it: only thin places let it, and only red.
    body = body + np.array([0.85, 0.05, 0.04]) * through * (0.45 + 0.55 * light[..., None]) * 0.55
    body = body + np.array([0.9, 0.05, 0.02]) * lit * (0.25 + through[..., :1])
    # Mirrored: r = reflection of the look (0,0,1) in the face.
    rx, ry, rz = 2 * up * nx, 2 * up * ny, 2 * up * up - 1
    fresnel = 0.05 + 0.95 * (1 - up) ** 4
    shine = room(rx, ry, rz, wobble) * (0.22 + 0.78 * np.clip(fresnel * 2.2, 0, 1))
    body = body + shine[..., None] * np.array([1.0, 0.86, 0.84])
    solid = cover * (0.86 + 0.14 * (1 - through[..., 0]))
    return to_srgb(ground * (1 - solid[..., None]) + body * cover[..., None] * 1.25)


def rope(width, long, ropes, size, view, seed):
    """Ropes of `width` [kind, time, along]: `ropes` lists (kind, time 0 to 1,
    across, scale, sway). `view`: how wide the picture is. Returns nx, ny,
    thickness, coverage, wobble."""
    w, h = size
    over = 3
    x, y = np.meshgrid((np.arange(w * over) + 0.5) / over / w * view - view / 2, (np.arange(h * over) + 0.5) / over / w * view - 0.35)
    gap = np.full_like(x, 9.0)
    broad = np.zeros_like(x)
    weight = np.full_like(x, 1e-9)
    for n, (kind, t, at, scale, sway) in enumerate(ropes):
        profile = width[kind, int(round(t * (width.shape[1] - 1)))]
        grid = np.linspace(0, long, profile.size) * scale
        line = at + sway * scale * (0.55 * np.sin(y * 0.55 + n * 2 + seed) * np.clip(y * 0.3, 0, 1)
                                    + 0.22 * (noise(y * 1.5 / scale, n * 3.0, seed) - 0.5) * np.clip(y, 0, 1))
        r = np.interp(np.clip(y, 0, None), grid, profile * scale, right=0)
        r = np.where(y < 0, r * 0.9, r)
        # Clots: it is never even.
        side = (x - line) / scale
        r = r * (0.80 + 0.42 * noise(y * 1.05 / scale + side * 0.7 - t * 2, side * 0.9 + n * 5.0, seed + 1))
        skew = 1 + 0.35 * (noise(y * 1.2, n * 9.0, seed + 4) - 0.5) * np.sign(x - line)
        d = np.abs(x - line) / skew - r
        d = np.where(r < 1e-4, 9.0, d)
        k = np.exp(-d * 9.0)
        broad += r * k
        weight += k
    # Wet steel along the top: a ragged film they hang from.
    film = 0.16 + 0.24 * noise(x * 1.7, 0.0, seed + 5) + 0.1 * noise(x * 5, y * 2, seed + 6)
    d = np.abs(y + 0.12) - film
    k = np.exp(-d * 9.0)
    broad += film * 0.7 * k
    weight += k
    gap = -np.log(weight) / 9.0
    broad = np.maximum(broad / weight, 1e-3)
    inside = np.clip(-gap / broad, 0, 1)
    high = broad * np.sqrt(np.clip(1 - (1 - inside) ** 2, 0, 1))
    high = high * (0.90 + 0.14 * noise(x * 2.6 + y, y * 1.5, seed + 8) + 0.05 * noise(x * 6, y * 4 + x * 3, seed + 3)
                   + 0.5 * np.exp(-np.abs(y) * 5) * (noise(x * 2.2, y * 5 + x, seed + 7) - 0.5))
    pix = view / w / over
    gy, gx = np.gradient(high, pix)
    ln = np.sqrt(gx * gx + gy * gy + 1)
    cover = (gap < 0).astype(np.float32)
    down = lambda a: a.reshape(h, over, w, over).mean((1, 3))
    c = down(cover)
    part = lambda a: down(a * cover) / np.maximum(c, 1e-3)
    wob = noise(x * 1.6 + 5, y * 1.1, seed + 9)
    return part(-gx / ln), part(gy / ln), part(2 * high), c, down(wob)
