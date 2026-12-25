#!/usr/bin/env python3
"""Make the rock of the hub's crag and its puddles (ADR 0195) from noise alone:

    python3 scripts/hub/make_close_textures.py      # needs numpy and Pillow

`crag-rock`: split, bedded stone, seamless by construction (noise shaped in
the frequency domain repeats exactly), written with its normal map (+y up)
to `assets/hub/textures/buildings/`, where `sets.json` lists it. The palette
of the model that wears it sets its colour. `close-puddles`: four thin pools of
rain, dark and smooth, their shores fading into wet stone (alpha).
"""

import json
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "assets/hub/textures/buildings"
SIZE = 1024


def field(rng, power, low=1, high=SIZE / 2, stretch=(1.0, 1.0)):
    """Periodic noise whose strength falls with frequency, 0 mean, 1 spread."""
    fy = np.fft.fftfreq(SIZE)[:, None] * SIZE * stretch[1]
    fx = np.fft.fftfreq(SIZE)[None, :] * SIZE * stretch[0]
    f = np.hypot(fx, fy)
    shape = np.where((f >= low) & (f <= high), np.maximum(f, 1) ** -power, 0)
    noise = np.fft.ifft2(np.fft.fft2(rng.normal(size=(SIZE, SIZE))) * shape).real
    return (noise - noise.mean()) / noise.std()


def save(name, colour, height, relief):
    """`height` in metres over a repeat `relief` metres wide."""
    step = relief / SIZE
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * step)
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * step)
    n = np.dstack([-dx, dy, np.ones_like(dx)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    Image.fromarray(np.uint8(np.clip(colour, 0, 1) * 255)).save(OUT / f"{name}.jpg", quality=88)
    Image.fromarray(np.uint8((n * 0.5 + 0.5) * 255)).save(OUT / f"{name}-normal.jpg", quality=88)
    print(name)


def facets(rng, count, warp, tilt):
    """Broken faces: cells round scattered points, each a plane tipped its
    own way. Height, and the distance to the nearest edge between two."""
    y, x = np.mgrid[0:SIZE, 0:SIZE] / SIZE
    x, y = x + warp * field(rng, 1.5, 2, 90), y + warp * field(rng, 1.5, 2, 90)
    first, second = np.full((SIZE, SIZE), 9.0), np.full((SIZE, SIZE), 9.0)
    height = np.zeros((SIZE, SIZE))
    for px, py in rng.random((count, 2)):
        dx, dy = (x - px + 0.5) % 1 - 0.5, ((y - py + 0.5) % 1 - 0.5) * 1.5
        d = np.hypot(dx, dy)
        a, c, rise = rng.normal(size=3)
        nearer = d < first
        second = np.where(nearer, first, np.minimum(second, d))
        height = np.where(nearer, tilt * (a * dx + c * dy) + 0.012 * rise, height)
        first = np.where(nearer, d, first)
    return height, second - first


def rock():
    rng = np.random.default_rng(7)
    big, edge = facets(rng, 26, 0.022, 0.55)
    small, chip = facets(rng, 170, 0.012, 0.4)
    mass, grain = field(rng, 1.8, 1, 60), field(rng, 0.6, 40, 300)
    crack = np.exp(-(edge / 0.006) ** 2)
    nick = np.exp(-(chip / 0.003) ** 2)
    height = 3.2 * (0.6 * big + 0.28 * small) + 0.05 * mass - 0.05 * crack - 0.012 * nick + 0.0022 * grain
    shade = big / big.std()
    tone = 0.46 + 0.045 * shade + 0.03 * small / small.std() + 0.04 * mass + 0.03 * grain - 0.2 * crack - 0.07 * nick
    cool = 0.5 + 0.5 * np.tanh(field(rng, 1.5, 1, 16))
    colour = np.dstack([tone * (1.02 - 0.05 * cool), tone, tone * (0.96 + 0.09 * cool)])
    save("crag-rock", colour, height, 6.0)


def puddles():
    half = SIZE // 2
    out = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    out[..., :3] = (17, 18, 21)
    y, x = (np.mgrid[0:half, 0:half] / half - 0.5) * 2
    pieces = {}
    for k in range(4):
        rng = np.random.default_rng(60 + k)
        noise = field(rng, 1.6, 2, 60)[:half, :half]
        depth = 0.6 - np.hypot(x / 1.0, y / 0.62) + 0.17 * noise
        deep = np.clip(depth / 0.05, 0, 1)
        wet = np.clip((depth + 0.2) / 0.27, 0, 1)
        rim = np.clip((1 - np.maximum(abs(x), abs(y))) / 0.08, 0, 1)
        y0, x0 = k // 2 * half, k % 2 * half
        out[y0:y0 + half, x0:x0 + half, 3] = np.uint8(255 * rim * np.maximum(0.86 * deep, 0.5 * wet))
        pieces[f"puddle-{k + 1}"] = {"rect": [x0, y0, x0 + half, y0 + half], "soft": True, "width": 2.6}
    Image.fromarray(out).save(OUT / "close-puddles.png", optimize=True)
    listed = json.loads((OUT / "sets.json").read_text())
    listed["close-puddles"] = {"colour": "close-puddles.png", "kind": "decals", "size": [SIZE, SIZE], "pieces": pieces,
                               "note": "rain standing on the close's floor (make_close_textures.py)", "roughness": 0.12, "metallic": 0.0, "specular": 0.26}
    (OUT / "sets.json").write_text(json.dumps(listed, indent=2) + "\n")
    print("close-puddles")


if __name__ == "__main__":
    rock()
    puddles()
