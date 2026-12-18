#!/usr/bin/env python3
"""Simulate and pack the effect flipbooks, `assets/vfx/sheets.png` (ADR 0130).

    python scripts/vfx/make_flipbooks.py --sim NAME ...   # fluid, on the GPU
    blender -b --factory-startup -P scripts/vfx/render_shatter.py   # the glass
    python scripts/vfx/make_flipbooks.py --pack             # channels, PNG

Needs PyTorch, NumPy, OpenCV and Pillow (made with torch 2.7.1+cu128, numpy 1.26.4,
opencv 4.11.0, pillow 12.3.0, on the Python of ~/dev/Hunyuan3D-2/.venv). Simulations are kept
under target/vfx-cache; `--pack` only turns them into channels, so a look can
be tuned without simulating again. Review pictures, drawn as the game draws
them on a dark and on a pale floor, go to target/vfx-review.

The PNG is a stack of SHEET-pixel square sheets in the order of `SCENES`, each
a grid of frames in reading order from the top left. It is data, not colour:
red heat, green erosion map, blue the light on smoke (1 for the rest), alpha
coverage; every frame is empty for at least 8 pixels at its edge.

Fire and energy are gas from a 3D fluid simulation, carrying tens of thousands
of motes; each mote is drawn as the last stretch of its path, so the light lies
in fine threads along the motion with dark between them. Seeds are fixed.
"""
from __future__ import annotations

import argparse
import math
import sys
import time
from pathlib import Path

import cv2
import numpy as np
import torch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_channels  # noqa: E402
import fx_preview  # noqa: E402
from fluid import Fluid, Strands, composite, device, light, picture, smoothstep  # noqa: E402

CACHE = Path("target/vfx-cache")
REVIEW = Path("target/vfx-review")


def near(sim: Fluid, at, radii) -> torch.Tensor:
    """Distance from `at` in units of `radii`: 1 on the ellipsoid."""
    return torch.sqrt(sum(((c - a) / r) ** 2 for c, a, r in zip((sim.x, sim.y, sim.z), at, radii)))


def ragged(sim: Fluid, at, radii, scale: float, rough: float = 0.45) -> torch.Tensor:
    """A lump of stuff with a torn outline and an uneven inside."""
    r = near(sim, at, radii) + sim.noise(scale, 4, 0.6) * rough * 0.5
    return (1 - smoothstep(0.45, 1.05, r)) * (0.62 + 0.38 * torch.tanh(sim.noise(scale * 0.6, 3, 0.7)))


def spread(sim: Fluid, centre, rate: float, uneven=1.0, aim=(1.0, 1.0, 1.0)):
    """The drift of a blast that stretches everything away from `centre`,
    `rate` of its distance a frame, more one way than another by `uneven`."""
    return [(c - o) * (rate * a) * uneven for c, o, a in zip((sim.x, sim.y, sim.z), centre, aim)]


def pace(sim: Fluid, left: float, most: float = 0.14) -> float:
    """A step that moves nothing more than five cells."""
    fast = max(float(c.abs().max()) for c in sim.v)
    return min(left, most, 5.0 / max(fast, 1e-3))


def fire_look(heat: torch.Tensor, opacity: float, lo: float, hi: float):
    """Flame seen through the box: (coverage, heat) pictures. The thin cool
    skin of a flame is see-through and dark, its hot inside white."""
    body = smoothstep(lo, hi, heat)
    alpha = 1 - torch.exp(-opacity * body)
    cover, seen = composite(alpha, heat)
    return cover, seen


def bundles(rng: np.random.Generator, count: int, each: int, place, spread=(0.4, 3.0)):
    """Where threads are born: `count` bundles of up to `each`, about the
    points `place(rng)` gives, a few bright and tight, most faint."""
    at, weight, group = [], [], []
    for k in range(count):
        centre = np.asarray(place(rng), float)
        wide = rng.uniform(*spread)
        n = int(each * rng.uniform(0.25, 1.0))
        offsets = rng.normal(0, 1, (n, 3)) * wide
        at.append(centre + offsets)
        weight.append(rng.pareto(2.2, n).clip(0.05, 6) * rng.uniform(0.25, 1.0) ** 2 * 1.6)
        group.append(np.full(n, k))
    return np.concatenate(at), np.concatenate(weight), np.concatenate(group)


def to(dev, x) -> torch.Tensor:
    return torch.as_tensor(np.asarray(x), dtype=torch.float32, device=dev)


def fire_burst(dev):
    """A violent burst of fire thrown along +X from the left third."""
    n, nz = 320, 176
    sim = Fluid(n, n, nz, dev, seed=41)
    origin = (n * 0.2, n * 0.5, nz * 0.5)
    open_sides = sim.sponge(16)
    sim.fields["heat"] = (ragged(sim, origin, (27, 19, 19), 22) * 1.35).clamp(0, 1.2)
    fingers = (0.75 + 0.6 * sim.noise(30, 2)).clamp(0.05, 2.4)
    cone = smoothstep(-40, 30, sim.x - origin[0])
    aside = [(c - o) / n for c, o in ((sim.y, origin[1]), (sim.z, origin[2]))]
    rng = np.random.default_rng(17)

    def mouth(r):
        tilt, turn = math.sqrt(r.uniform(0, 1)), r.uniform(0, 2 * math.pi)
        return (origin[0] + r.uniform(-18, 30), origin[1] + 22 * tilt * math.cos(turn), origin[2] + 20 * tilt * math.sin(turn))

    at, weight, group = bundles(rng, 170, 300, mouth, (0.25, 2.2))
    # Most are there as it goes off; the rest follow from the mouth.
    start = (rng.uniform(-0.8, 1.0, 170)[group]).clip(0) + rng.uniform(0, 0.12, len(at))
    life = rng.uniform(3.5, 15.5, 170)[group] * rng.uniform(0.75, 1.15, len(at))
    life = np.minimum(life, 11.1 - start)
    spot = (origin[0] - 16, origin[1], origin[2])
    threads = Strands(sim, to(dev, at), to(dev, start), to(dev, life), to(dev, weight))
    times = np.cumsum([0.16, 0.22, 0.3, 0.4, 0.5, 0.62, 0.75, 0.85, 0.95, 1.0, 1.05, 1.1, 1.15, 1.2, 1.2, 1.2]) * 0.88
    far = smoothstep(n * 0.72, n * 0.97, torch.sqrt((sim.x - n / 2) ** 2 + (sim.y - n / 2) ** 2) + n / 2)
    age, frames = 0.0, []
    for frame, until in enumerate(times):
        step = 0
        while age < until - 1e-6:
            rate = 0.95 * math.exp(-age / 1.25)
            dt = min(pace(sim, until - age, 0.09), 0.05 / max(rate, 0.05) * 0.9)
            drift = spread(sim, spot, rate, 0.55 + 0.45 * fingers.clamp(0, 2), (1.02, 0.8, 0.8))
            hot = sim.fields["heat"]
            fierce = hot.clamp(0, 1)
            blast = math.exp(-age / 0.8)
            sim.v[0] += fierce * fingers * cone * 125 * blast * dt
            for axis, off in zip((1, 2), aside):
                sim.v[axis] += fierce * fingers * off * 420 * blast * dt
            if step % 2 == 0:
                mask = smoothstep(0.03, 0.4, hot)
                sim.stir(48, 1.5 * math.exp(-age / 5), mask)
                sim.stir(22, 0.9 * math.exp(-age / 4), mask)
            sim.v[1] -= hot * 1.0 * dt * min(1, age / 4)
            sim.confine(1.2, dt)
            drag = math.exp(-dt * 0.2)
            sim.v = [c * open_sides * drag for c in sim.v]
            sim.project(smoothstep(0.4, 0.9, hot) * 3.1 * math.exp(-age / 0.75))
            threads.step(dt, age, drift)
            sim.advect(dt, drift)
            h = sim.fields["heat"]
            cool = 0.02 + 0.04 * smooth(2.0, 11.0, age) + 0.22 * far  # gone before the edge of the box
            sim.fields["heat"] = ((h - cool * dt * (0.5 + 1.3 * (1 - h).clamp(0, 1))) * open_sides).clamp(0, 1.2)
            age += dt
            step += 1
        cover, seen = fire_look(sim.fields["heat"], 0.1, 0.14, 0.62)
        much, warm = threads.draw(age, 0.75 + 0.22 * age, (1024, 1024), 1024 / n)
        frames.append({"cover": cover, "value": seen, "much": much, "warm": warm})
        print("fire-burst", frame, round(age, 2), step, float(hot.max()), float(cover.mean()), flush=True)
    return frames


def smooth(e0: float, e1: float, x: float) -> float:
    t = min(1.0, max(0.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


def fire_lick(dev):
    """A torn flame streaming along +X in a steady wind, 64 frames that loop.

    What feeds it repeats every 64 frames; the turbulence does not. The loop
    closes along a front that travels with the wind: behind it the new round,
    ahead of it the last of the old one, so nothing double-exposes."""
    nx, ny, nz = 320, 208, 144
    sim = Fluid(nx, ny, nz, dev, seed=77)
    wind = 11.0
    sides = sim.sponge(10, "yz") * smoothstep(0, 10, sim.x) * smoothstep(0, 24, nx - 1 - sim.x)
    sim.v[0] += wind
    sim.fields["heat"] = torch.zeros(sim.n, device=dev)
    torn = [sim.noise(17, 3, 0.65) for _ in range(2)]
    period, lead, over, steps = 64, 40, 40, 6
    dt = 1.0 / steps
    pulse = np.random.default_rng(5)
    waves = [(k, pulse.uniform(0, 2 * math.pi), pulse.uniform(0.5, 1)) for k in (3, 7, 11, 16)]
    rng = np.random.default_rng(19)
    ropes = 90

    def root(r):
        tilt, turn = math.sqrt(r.uniform(0, 1)), r.uniform(0, 2 * math.pi)
        return (34 + r.uniform(-8, 26), ny / 2 + 15 * tilt * math.cos(turn), nz / 2 + 15 * tilt * math.sin(turn))

    at, weight, group = bundles(rng, ropes, 150, root, (0.3, 2.2))
    life = rng.uniform(9, 27, ropes)[group]
    start = rng.uniform(0, 26, ropes)[group] + rng.uniform(0, 2.0, len(at))
    threads = Strands(sim, to(dev, at), to(dev, start), to(dev, life), to(dev, weight), keep=44)
    home = np.stack([at[group == k].mean(0) for k in range(ropes)])
    moves = np.array([[root(rng) for _ in range(32)] for _ in range(ropes)])
    rounds = np.zeros(len(at), int)
    frames = []
    for frame in range(lead + period + over):
        now = float(frame)
        ended = threads.born + threads.life < now
        if bool(ended.any()):
            # A bundle starts again together, somewhere else about the root.
            rounds += ended.cpu().numpy()
            threads.renew(ended, to(dev, at - home[group] + moves[group, rounds % 32]))
        for s in range(steps):
            t = frame - lead + s * dt
            turn = 2 * math.pi * t / period
            beat = sum(a * math.sin(k * turn + p) for k, p, a in waves) / 2.0
            sway = 6 * math.sin(2 * turn + 1.0) + 5 * math.sin(7 * turn)
            rr = near(sim, (44, ny / 2 + sway, nz / 2), (26, 15 + 3 * beat, 15 + 3 * beat))
            grain = torn[0] * math.cos(5 * turn) + torn[1] * math.sin(5 * turn)
            mouth = 1 - smoothstep(0.35, 1.0, rr + 0.42 * grain)
            hot = sim.fields["heat"]
            sim.fields["heat"] = torch.maximum(hot, hot + (mouth * 1.15 - hot) * 0.45)
            sim.v[0] += (wind + 9 + 5 * beat - sim.v[0]) * mouth * 0.3
            mask = smoothstep(0.02, 0.3, hot) * smoothstep(20, 70, sim.x)
            if s % 3 == 0:
                sim.stir(52, 1.7, mask)
                sim.stir(24, 0.95, mask)
            sim.confine(0.8, dt, mask)
            hold = math.exp(-dt * 0.14)
            sim.v[0] = wind + (sim.v[0] - wind) * hold * sides
            sim.v[1] = sim.v[1] * hold * sides
            sim.v[2] = sim.v[2] * hold * sides
            sim.project()
            threads.step(dt, now + s * dt)
            sim.advect(dt)
            h = sim.fields["heat"]
            far = smoothstep(90, 300, sim.x)
            sim.fields["heat"] = ((h - (0.032 + 0.05 * far) * dt * (0.35 + 1.3 * (1 - h).clamp(0, 1))) * sides).clamp(0, 1.2)
        if frame >= lead:
            cover, seen = fire_look(sim.fields["heat"], 0.13, 0.14, 0.62)
            much, warm = threads.draw(now + 1, 4.5, (2 * ny, 2 * nx), 2.0)
            frames.append({"cover": cover, "value": seen, "much": much, "warm": warm})
    x = torch.arange(nx, device=dev, dtype=torch.float32)[None]
    for i in range(over):
        front = 20 + (nx + 60) * (i + 0.5) / over
        for key in frames[i]:
            wide = frames[i][key].shape[1] // nx
            xs = x if wide == 1 else torch.arange(nx * wide, device=dev, dtype=torch.float32)[None] / wide
            old = smoothstep(front - 26, front + 26, xs)
            frames[i][key] = frames[i][key] * (1 - old) + frames[i + period][key] * old
    frames = frames[:period]
    for f in frames:
        for key in f:
            pad = (f[key].shape[1] - f[key].shape[0]) // 2
            f[key] = torch.nn.functional.pad(f[key], (0, 0, pad, pad))
    return frames


LIGHT = (-0.62, -0.74, -0.3)  # from the upper left, a little before the smoke


def smoke_look(density, opacity, absorb):
    lit = light(density, LIGHT, absorb)
    alpha = 1 - torch.exp(-opacity * density)
    return composite(alpha, lit)


def billow(sim: Fluid, name: str, times, sides, swell: float, quick: float, rise: float,
           rough: float, thin: float, opacity: float, floor: bool = False, throw=None,
           blast=None, motes=None):
    """A lump of smoke that swells, curls, thins and comes apart."""
    age, frames = 0.0, []
    last = times[-1]
    for frame, until in enumerate(times):
        step = 0
        while age < until - 1e-6:
            dt = pace(sim, until - age, 0.22)
            drift = None
            if blast is not None:
                centre, rate, uneven, aim = blast
                rate = rate * math.exp(-age / 1.6)
                dt = min(dt, 0.045 / max(rate, 0.05))
                drift = spread(sim, centre, rate, uneven, aim)
            d = sim.fields["smoke"]
            body = d.clamp(0, 1)
            mask = smoothstep(0.0, 0.25, d)
            if throw is not None:
                for axis in range(3):
                    sim.v[axis] += throw[axis] * body * math.exp(-age / quick) * dt
            if step % 2 == 0:
                sim.stir(44, 0.9 * rough * math.exp(-age / 12), mask)
                sim.stir(18, 0.7 * rough * math.exp(-age / 9), mask)
            sim.v[1] -= d * rise * dt
            sim.confine(1.5 * math.exp(-age / 9), dt)
            push = smoothstep(0.15, 0.7, d) * swell * math.exp(-age / quick)
            drag = math.exp(-dt * 0.17)
            for _ in range(2 if floor else 1):
                sim.v = [c * sides for c in sim.v]
                sim.project(push)
            sim.v = [c * drag for c in sim.v]
            if motes is not None:
                motes.step(dt, age, drift)
            sim.advect(dt, drift)
            d = sim.fields["smoke"]
            fade = thin * (0.25 + smooth(0, 0.8 * last, age))
            sim.fields["smoke"] = ((d * math.exp(-fade * 1.2 * dt) - fade * 0.35 * dt) * sides).clamp(0, 1.2)
            age += dt
            step += 1
        done = frame / (len(times) - 1)
        cover, seen = smoke_look(sim.fields["smoke"], opacity * (1 - 0.55 * done), 0.035)
        frames.append({"cover": cover, "value": seen})
        if motes is not None:
            frames[-1]["much"] = motes.draw(age, 0.3, (1024, 1024), 1024 / sim.n[2], 48)[0]
        print(name, frame, round(age, 2), step, float(d.max()), float(cover.max()), float(cover.mean()), flush=True)
    return frames


def smoke(dev):
    """A puff blown out every way that billows, thins and breaks apart."""
    n, nz = 304, 192
    sim = Fluid(n, n, nz, dev, seed=23)
    centre = (n * 0.49, n * 0.55, nz * 0.5)
    sim.fields["smoke"] = ragged(sim, centre, (29, 25, 26), 26, 0.8)
    uneven = (0.85 + 0.45 * sim.noise(26, 2)).clamp(0, 2.0)
    out = torch.sqrt(sum((c - o) ** 2 for c, o in zip((sim.x, sim.y, sim.z), centre))) / (n / 2)
    sides = sim.sponge(16) * (1 - smoothstep(0.74, 1.02, out))  # no square corners
    throw = [(c - o) / 40 * 15 * uneven for c, o in zip((sim.x, sim.y, sim.z), centre)]
    times = np.cumsum([0.25, 0.4, 0.5, 0.62, 0.75, 0.9, 1.05, 1.2, 1.35, 1.5, 1.6, 1.7, 1.8, 1.9, 2.0, 2.0]) * 0.68
    # A few motes of grit fly out with it and glint.
    rng = np.random.default_rng(61)
    ways = rng.normal(0, 1, (95, 3))
    at = np.array(centre) + ways / np.linalg.norm(ways, axis=1, keepdims=True) * rng.uniform(8, 34, (95, 1))
    motes = Strands(sim, to(dev, at), torch.zeros(95, device=dev), to(dev, rng.uniform(4, 20, 95)),
                    to(dev, rng.uniform(0.3, 1.0, 95) ** 2))
    return billow(sim, "smoke", times, sides, 0.9, 1.1, 0.42, 1.0, 0.085, 0.045, throw=throw,
                  blast=(centre, 0.72, 0.6 + 0.4 * uneven, (1.0, 0.9, 1.0)), motes=motes)


def dust(dev):
    """Dust driven low along the ground, curling over as it slows."""
    nx, ny, nz = 320, 208, 192
    sim = Fluid(nx, ny, nz, dev, seed=59)
    floor = ny - 40
    above = smoothstep(-2, 2, floor - sim.y)
    # It thins out raggedly toward its ends, well before the edge of the box.
    ends = 1 - 0.5 * smoothstep(0.45, 0.95, (sim.x - nx / 2).abs() / (nx / 2) + 0.16 * sim.noise(34, 3))
    centre = (nx * 0.5, floor - 6, nz * 0.5)
    sim.fields["smoke"] = ragged(sim, centre, (44, 20, 30), 24, 0.85) * above
    uneven = (0.8 + 0.8 * sim.noise(30, 2)).clamp(0, 2.8)
    throw = [(sim.x - centre[0]) / 50 * 17 * uneven, -13 * uneven, (sim.z - centre[2]) / 50 * 22 * uneven]
    times = np.cumsum([0.22, 0.35, 0.45, 0.55, 0.7, 0.85, 1.0, 1.15, 1.3, 1.45, 1.6, 1.7, 1.8, 1.9, 2.0, 2.0]) * 0.72
    frames = billow(sim, "dust", times, sim.sponge(14) * above * ends, 0.9, 1.0, 0.16, 1.0, 0.095, 0.05, True, throw,
                    ((centre[0], floor, centre[2]), 0.31, 0.5 + 0.5 * uneven, (1.0, 0.75, 0.8)))
    pad = (nx - ny) // 2
    y = torch.arange(ny, device=dev, dtype=torch.float32)[:, None]
    ground = smoothstep(2, 30, floor - y)  # no hard line where it meets the floor
    for f in frames:
        f["cover"] = f["cover"] * ground
        for key in f:
            f[key] = torch.nn.functional.pad(f[key], (0, 0, pad, pad))
    return frames


SHEET = 2048


def glass(dev):
    raise SystemExit("shatter is rendered by scripts/vfx/render_shatter.py in Blender, not simulated")


# The sheets in their order: how each is made, frames a side, how it is drawn.
SCENES = {
    "fire-burst": (fire_burst, 4, "fire"),
    "fire-lick": (fire_lick, 8, "fire"),
    "smoke": (smoke, 4, "smoke"),
    "dust-roll": (dust, 4, "smoke"),
    "shatter": (glass, 4, "glass"),
}


def simulate(name: str, dev) -> None:
    run, grid, _ = SCENES[name]
    cell = 2048 // grid
    frames = run(dev)
    def one(f, k):
        p = f[k]
        if k == "warm":  # averaged by how much light there is
            return (picture(f[k] * f["much"], cell) / picture(f["much"], cell).clamp_min(1e-6)).clamp(0, 1)
        return picture(p, cell).clamp_min(0)

    out = np.stack([np.stack([one(f, k).cpu().numpy() for k in f], -1) for f in frames])
    CACHE.mkdir(parents=True, exist_ok=True)
    np.save(CACHE / f"{name}.npy", out.astype(np.float16))


# How bright a sequence draws its threads.
STRENGTH = {"fire-burst": 0.14, "fire-lick": 0.14}


# How white the gas itself burns, frame by frame: a blast starts as a flash.
FLASH = {"fire-burst": np.array([1, 1, 0.95, 0.8, 0.6, 0.4, 0.22, 0.1] + [0] * 8, np.float32)}


def finish(name: str) -> np.ndarray:
    """A sequence's game channels, [frame, y, x, 4] floats."""
    _, grid, look = SCENES[name]
    if look == "glass":
        return finish_glass(SHEET // grid)
    raw = np.load(CACHE / f"{name}.npy").astype(np.float32)
    size = raw.shape[1]
    edge = fx_channels.window(size, 9, size * 0.05)
    if look == "fire":
        return fx_channels.fire(raw, STRENGTH[name], edge=edge, flash=FLASH.get(name))
    glints = None
    if raw.shape[-1] > 2:  # specks of a few pixels, so they outlive the mipmaps
        specks = raw[..., 2] + 2.2 * fx_channels.blur(raw[..., 2], 1.1)
        glints = np.clip(specks * 0.9, 0, 1) * (specks > 0.05)
    return fx_channels.smoke(raw[..., 0], raw[..., 1], edge, glints)


def finish_glass(size: int) -> np.ndarray:
    """The rendered glass as channels: light is heat, its panes dark and
    half clear; the last frames fade."""
    paths = sorted((CACHE / "shatter").glob("*.png"))
    if len(paths) != 16:
        raise SystemExit("target/vfx-cache/shatter needs 16 frames: run render_shatter.py")
    fade = np.interp(np.arange(16), [0, 10, 13, 15], [1, 1, 0.55, 0.0])
    rng = np.random.default_rng(3)
    edge = fx_channels.window(size, 9, 20)
    out = []
    for k, path in enumerate(paths):
        bgra = cv2.imread(str(path), cv2.IMREAD_UNCHANGED).astype(np.float32) / 65535
        light, cover = bgra[..., 0] * bgra[..., 3], bgra[..., 3]
        light, cover = (cv2.resize(p, (size, size), interpolation=cv2.INTER_AREA) for p in (light, cover))
        alpha = cover * edge * fade[k]
        heat = np.clip(light / np.maximum(cover, 1e-3) * 1.15, 0, 1)
        # Splinters go one after another, their dark panes before their rims.
        coarse = cv2.resize(rng.uniform(0, 1, (14, 14)).astype(np.float32), (size, size), interpolation=cv2.INTER_CUBIC)
        out.append(np.stack([heat, coarse * 0.7 + heat * 0.3, np.ones_like(heat), alpha], -1))
    out = np.stack(out)
    out[..., 1] = fx_channels.ranked(out[..., 1], out[..., 3] > 0.03)
    return out


def pack(sheets: dict[str, np.ndarray], path: Path) -> None:
    """Stacks the sheets into the served PNG."""
    stack = np.zeros((SHEET * len(sheets), SHEET, 4), np.uint8)
    for index, (name, data) in enumerate(sheets.items()):
        grid = SCENES[name][1]
        cell = SHEET // grid
        data = np.nan_to_num(data).clip(0, 1)
        border = np.ones((cell, cell), bool)
        border[8:-8, 8:-8] = False
        assert data[:, border, 3].max() < 0.5 / 255, f"{name}: a frame reaches its edge"
        # The eye never misses the last bits of these; the file does not need them.
        levels = np.array([127, 31, 63, 127], np.float32)
        data = np.round(data * levels) / levels
        data = (data * 255 + 0.5).astype(np.uint8)
        data[data[..., 3] == 0] = 0
        for k, frame in enumerate(data):
            y, x = divmod(k, grid)
            y = index * SHEET + y * cell
            stack[y:y + cell, x * cell:(x + 1) * cell] = frame
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(stack).save(path, optimize=True)
    print(f"{path}: {len(sheets)} sheets of {SHEET} px, {path.stat().st_size:,} bytes")


def review(name: str, data: np.ndarray) -> None:
    _, grid, look = SCENES[name]
    REVIEW.mkdir(parents=True, exist_ok=True)
    pick = data if grid == 4 else data[::4]
    for ground, colour in (("dark", fx_preview.DARK), ("pale", fx_preview.PALE)):
        tiles = [fx_preview.draw(f, look, ground=colour) for f in pick]
        fx_preview.contact(tiles, 4, 384).save(REVIEW / f"{name}-{ground}.png")
        fx_preview.contact(tiles, 8, 120).save(REVIEW / f"{name}-{ground}-small.png")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="*", default=[], help="sequences (default: all)")
    parser.add_argument("--sim", action="store_true", help="simulate (else use the cache)")
    parser.add_argument("--pack", action="store_true", help="write the PNG")
    parser.add_argument("--out", default="assets/vfx/sheets.png")
    args = parser.parse_args()
    sheets = {}
    for name in args.names or SCENES:
        if SCENES[name][2] != "glass" and (args.sim or not (CACHE / f"{name}.npy").exists()):
            start = time.time()
            simulate(name, device())
            print(f"{name}: simulated in {time.time() - start:.0f} s", flush=True)
        sheets[name] = finish(name)
        review(name, sheets[name])
    if args.pack:
        pack(sheets, Path(args.out))


if __name__ == "__main__":
    main()
