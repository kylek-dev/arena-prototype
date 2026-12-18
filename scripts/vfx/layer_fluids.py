#!/usr/bin/env python3
"""Simulate the fluid pictures the single sprites are made from (ADR 0130).

Writes `target/vfx-cache/layers/<name>.npy` ([y, x, 4]: gas coverage, gas
heat, thread light, thread warmth), read by `make_effect_textures.py`. Run
with the same Python as `make_flipbooks.py`:

    python scripts/vfx/layer_fluids.py [NAME ...]
"""
from __future__ import annotations

import math
import sys
import time
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fluid import Fluid, Strands, device, picture, smoothstep  # noqa: E402
from make_flipbooks import CACHE, bundles, fire_look, pace, ragged, spread, to  # noqa: E402

OUT = CACHE / "layers"
N = 512


def keep(name: str, sim: Fluid, threads: Strands, age: float, tail: float, samples: int = 400) -> None:
    """Saves the box as it stands; the box is `nx` square."""
    nx, ny = sim.n[2], sim.n[1]
    assert nx == ny
    cover, seen = fire_look(sim.fields["heat"], 0.11, 0.14, 0.62)
    much, warm = threads.draw(age, tail, (2 * N, 2 * N), 2 * N / nx, samples=samples)
    warm = picture(warm * much, N) / picture(much, N).clamp_min(1e-6)
    out = torch.stack([picture(cover, N), picture(seen, N), picture(much, N), warm], -1)
    OUT.mkdir(parents=True, exist_ok=True)
    np.save(OUT / f"{name}.npy", out.clamp_min(0).cpu().numpy().astype(np.float32))
    print(f"{name}: thread light {float(much.mean()):.3f}, gas {float(cover.mean()):.3f}", flush=True)


def stream(dev, name: str, seed: int, height: float, speed: float, rough: float,
           fine: float, ropes: int, each: int, tail: float, width) -> None:
    """A band of gas and threads running along +X that tiles along X."""
    n, nz = 256, 96
    sim = Fluid(n, n, nz, dev, seed=seed, wrap_x=True)
    sides = sim.sponge(12, "yz")
    off = (sim.y - n / 2) / height
    deep = (sim.z - nz / 2) / (nz * 0.4)
    band = torch.exp(-(off**2) * 1.1 - deep**2)
    torn = sim.noise(30, 3, 0.6)
    sim.fields["heat"] = (smoothstep(0.25, 0.8, band + 0.2 * torn) * 1.1).clamp(0, 1.1)
    sim.v[0] += speed * band
    sim.stir(60, rough * 5, band)
    sim.stir(26, rough * 2.4, band)
    sim.project()
    rng = np.random.default_rng(seed)

    def place(r):
        y = np.clip(r.normal(0, 0.42), -1, 1) * height
        return r.uniform(0, n), n / 2 + y, nz / 2 + r.normal(0, 0.22) * nz * 0.5

    at, weight, group = bundles(rng, ropes, each, place, width)
    # A bundle is born strung out along the flow, so the threads overlap.
    at[:, 0] += rng.uniform(-26, 26, len(at))
    threads = Strands(sim, to(dev, at), torch.zeros(len(at), device=dev),
                      to(dev, rng.uniform(1.2, 3.2, ropes)[group] * tail), to(dev, weight))
    age, end = 0.0, tail * 1.05
    step = 0
    while age < end - 1e-6:
        dt = pace(sim, end - age, 0.14)
        if step % 4 == 0:
            sim.stir(34, rough * 0.9, band)
            sim.stir(14, rough * fine, band)
        sim.confine(0.9 * rough, dt)
        sim.v = [c * sides for c in sim.v]
        sim.project()
        threads.step(dt, age)
        sim.advect(dt)
        heat = sim.fields["heat"]
        sim.fields["heat"] = ((heat - 0.05 * dt * (0.4 + 1.2 * (1 - heat).clamp(0, 1))) * sides).clamp(0, 1.1)
        age += dt
        step += 1
    keep(name, sim, threads, age, tail, samples=1100)


def radial(dev) -> None:
    """One blast out of a point, kept as it flashes and as it tears."""
    n, nz = 288, 192
    sim = Fluid(n, n, nz, dev, seed=83)
    centre = (n / 2, n / 2, nz / 2)
    sides = sim.sponge(14)
    sim.fields["heat"] = (ragged(sim, centre, (19, 17, 17), 20, 0.7) * 1.35).clamp(0, 1.2)
    uneven = (0.85 + 0.6 * sim.noise(15, 2)).clamp(0.05, 2.6)
    out = [c - o for c, o in zip((sim.x, sim.y, sim.z), centre)]
    rng = np.random.default_rng(29)
    count = 150
    ways = rng.normal(0, 1, (count, 3)) * (1, 1, 0.75)
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    index = iter(range(count))

    def place(r):
        return np.array(centre) + ways[next(index)] * r.uniform(4, 17)

    at, weight, group = bundles(rng, count, 300, place, (0.2, 1.8))
    start = rng.uniform(0, 0.5, count)[group] + rng.uniform(0, 0.12, len(at))
    life = rng.uniform(1.4, 6.0, count)[group]
    threads = Strands(sim, to(dev, at), to(dev, start), to(dev, life), to(dev, weight))
    age, step = 0.0, 0
    for name, until, tail in (("flash", 0.5, 0.4), ("burst", 1.9, 0.9)):
        while age < until - 1e-6:
            rate = 1.25 * math.exp(-age / 1.0)
            dt = min(pace(sim, until - age, 0.07), 0.045 / rate)
            drift = spread(sim, centre, rate, 0.45 + 0.55 * uneven)
            hot = sim.fields["heat"]
            blast = math.exp(-age / 0.6)
            for axis in range(3):
                sim.v[axis] += out[axis] / 20 * 150 * uneven * hot.clamp(0, 1) * blast * dt
            if step % 2 == 0:
                mask = smoothstep(0.03, 0.4, hot)
                sim.stir(40, 1.6, mask)
                sim.stir(18, 1.0, mask)
            sim.confine(1.3, dt)
            drag = math.exp(-0.25 * dt)
            sim.v = [c * sides * drag for c in sim.v]
            sim.project(smoothstep(0.4, 0.9, hot) * 3.0 * math.exp(-age / 0.6))
            threads.step(dt, age, drift)
            sim.advect(dt, drift)
            hot = sim.fields["heat"]
            sim.fields["heat"] = ((hot - 0.05 * dt * (0.5 + 1.3 * (1 - hot).clamp(0, 1))) * sides).clamp(0, 1.2)
            age += dt
            step += 1
        keep(name, sim, threads, age, tail)


def streaks(dev) -> None:
    """Threads thrown out of a point: every length, no two alike."""
    n, nz = 256, 128
    sim = Fluid(n, n, nz, dev, seed=91)
    centre = (n / 2, n / 2, nz / 2)
    sides = sim.sponge(8)
    sim.fields["heat"] = torch.zeros(sim.n, device=dev)
    sim.stir(26, 5.0)
    sim.project()
    uneven = (0.8 + 0.28 * sim.noise(30, 2)).clamp(0.2, 1.6)
    rng = np.random.default_rng(93)
    count = 420
    # Thicker on some sides than others, like anything that really breaks.
    lean = rng.normal(0, 1, (3, 2))

    def place(r):
        while True:
            way = r.normal(0, 1, 3) * (1, 1, 0.5)
            way /= np.linalg.norm(way)
            if r.uniform() < 0.35 + 0.65 * max(0, max(float(way[:2] @ (v / np.linalg.norm(v))) for v in lean)) ** 4:
                return np.array(centre) + way * (2.0 + 15 * r.beta(1.3, 2.6))

    at, weight, group = bundles(rng, count, 46, place, (0.05, 0.5))
    start = rng.uniform(-0.3, 1.35, count).clip(0)[group] + rng.uniform(0, 0.1, len(at))
    life = rng.uniform(2.6, 6.0, count)[group]
    threads = Strands(sim, to(dev, at), to(dev, start), to(dev, life), to(dev, weight))
    age, until = 0.0, 1.75
    while age < until - 1e-6:
        rate = 2.1 * math.exp(-age / 1.15)
        dt = min(until - age, 0.04)
        drift = spread(sim, centre, rate, uneven)
        sim.v = [c * sides for c in sim.v]
        threads.step(dt, age, drift)
        sim.advect(dt)
        sim.project()
        age += dt
    keep("burst-streaks", sim, threads, age, 1.05)


def scrap(dev) -> None:
    """One torn ribbon of fire dragged along +X, its tail curling over."""
    n, nz = 256, 96
    sim = Fluid(n, n, nz, dev, seed=131)
    sides = sim.sponge(12)
    centre = (n * 0.44, n * 0.52, nz / 2)
    sim.fields["heat"] = (ragged(sim, centre, (74, 15, 13), 22, 0.8) * 1.3).clamp(0, 1.15)

    def curl(x, y, spin, size):
        dx, dy = sim.x - x, sim.y - y
        fall = torch.exp(-(dx**2 + dy**2) / (2 * size**2))
        sim.v[0] += -dy / size * spin * fall
        sim.v[1] += dx / size * spin * fall

    sim.v[0] += 34 * torch.exp(-(((sim.y - n * 0.5) / 22) ** 2)) * smoothstep(n * 0.2, n * 0.6, sim.x)
    curl(n * 0.2, n * 0.41, 15, 20)
    curl(n * 0.5, n * 0.64, -6, 26)
    curl(n * 0.72, n * 0.4, 4, 20)
    sim.project()
    rng = np.random.default_rng(37)

    def place(r):
        x = r.uniform(-1, 1)
        return (centre[0] + 68 * x, centre[1] + r.normal(0, 6.5) * math.sqrt(1 - x * x + 0.05), centre[2] + r.normal(0, 5))

    at, weight, group = bundles(rng, 80, 260, place, (0.3, 2.4))
    at[:, 0] += rng.uniform(-9, 9, len(at))
    threads = Strands(sim, to(dev, at), torch.zeros(len(at), device=dev),
                      to(dev, rng.uniform(5, 13, 80)[group]), to(dev, weight))
    age, step, end = 0.0, 0, 3.4
    while age < end - 1e-6:
        dt = pace(sim, end - age, 0.1)
        hot = sim.fields["heat"]
        if step % 3 == 0:
            mask = smoothstep(0.03, 0.4, hot)
            sim.stir(34, 1.7, mask)
            sim.stir(15, 1.1, mask)
        sim.confine(1.2, dt)
        sim.v = [c * sides for c in sim.v]
        sim.project()
        threads.step(dt, age)
        sim.advect(dt)
        hot = sim.fields["heat"]
        sim.fields["heat"] = ((hot - 0.075 * dt * (0.4 + 1.3 * (1 - hot).clamp(0, 1))) * sides).clamp(0, 1.15)
        age += dt
        step += 1
    keep("flame-scrap", sim, threads, age, 3.2)


def bolt(dev) -> None:
    """The wind round a bullet flying along +X: threads peel off behind."""
    n, nz = 256, 128
    sim = Fluid(n, n, nz, dev, seed=151)
    sides = sim.sponge(12, "yz") * smoothstep(0, 16, sim.x) * smoothstep(0, 8, n - 1 - sim.x)
    nose, long, wide = n * 0.87, 66.0, 19.0
    back = (nose - sim.x) / long
    across = torch.sqrt((sim.y - n / 2) ** 2 + (sim.z - nz / 2) ** 2)
    girth = 1.25 * wide * back.clamp(0, 1) ** 0.72 * (1 - 0.42 * back.clamp(0, 1))
    shell = torch.exp(-((across - girth) / 5.0) ** 2) * (back > 0) * (back < 1.1)
    inside = 1 - smoothstep(-2.0, 2.0, across - girth)
    inside = inside * smoothstep(0.0, 0.05, back) * (1 - smoothstep(0.8, 1.15, back))
    wind = -15.0
    sim.v[0] += wind
    sim.fields["heat"] = inside * 1.1
    rng = np.random.default_rng(41)

    def skin(r):
        b, turn = r.uniform(0.03, 1.0) ** 0.8, r.uniform(0, 2 * math.pi)
        g = 1.25 * wide * b**0.72 * (1 - 0.42 * b) * r.uniform(0.45, 1.06)
        return nose - b * long, n / 2 + g * math.cos(turn), nz / 2 + g * math.sin(turn)

    ropes, end, tail = 130, 12.0, 5.5
    at, weight, group = bundles(rng, ropes, 220, skin, (0.2, 1.5))
    start = rng.uniform(0, end - 0.8, ropes)[group] + rng.uniform(0, 0.6, len(at))
    threads = Strands(sim, to(dev, at), to(dev, start), to(dev, rng.uniform(5, 12, ropes)[group]), to(dev, weight))
    age, step = 0.0, 0
    while age < end - 1e-6:
        dt = pace(sim, end - age, 0.12)
        hot = sim.fields["heat"]
        behind = smoothstep(0.3, 1.6, back)
        if step % 3 == 0:
            sim.stir(36, 0.9, behind)
            sim.stir(15, 0.7, behind)
        sim.confine(1.0, dt, behind)
        hold = math.exp(-0.15 * dt)
        sim.v[0] = wind + (sim.v[0] - wind) * hold * sides
        sim.v[1], sim.v[2] = sim.v[1] * hold * sides, sim.v[2] * hold * sides
        sim.project()
        threads.step(dt, age)
        sim.advect(dt)
        hot = torch.maximum(sim.fields["heat"], inside * 1.1 + shell * 0.5)
        sim.fields["heat"] = ((hot - 0.085 * dt * (0.4 + 1.3 * (1 - hot).clamp(0, 1))) * sides).clamp(0, 1.1)
        age += dt
        step += 1
    keep("bolt-head", sim, threads, age, tail)


WORK = {
    "ribbon-fire": lambda dev: stream(dev, "ribbon-fire", 201, 56, 17, 1.25, 0.6, 80, 230, 7.5, (0.2, 1.9)),
    "ribbon-energy": lambda dev: stream(dev, "ribbon-energy", 211, 58, 22, 0.85, 0.4, 95, 130, 8.0, (0.1, 1.1)),
    "radial": radial,
    "streaks": streaks,
    "flame-scrap": scrap,
    "bolt-head": bolt,
}


def main() -> None:
    dev = device()
    for name in sys.argv[1:] or WORK:
        start = time.time()
        WORK[name](dev)
        print(f"{name}: {time.time() - start:.0f} s", flush=True)


if __name__ == "__main__":
    main()
