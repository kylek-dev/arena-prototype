#!/usr/bin/env python3
"""The burning skins an infused blade wears (ADR 0200).

    python scripts/vfx/make_skins.py blood storm [--out target/vfx-cache]

Needs PyTorch, NumPy and OpenCV (made with torch 2.7.1+cu128, numpy 1.26.4,
opencv 4.11.0). A skin is a strip that tiles along the blade: the steel's
middle at its bottom, the steel's edge at EDGE of its height, open air above.
It is the matter itself, seen close: `blood` a hot liquid from a fluid
simulation that wells out of the steel, is drawn out in threads and torn;
`storm` arcs grown by dielectric breakdown (make_bolts.py) that crawl along it
and snap outward. FRAMES frames, linear data. Blood, like all the blood art: red
and blue which way its face points, green how thick it is, alpha coverage.
Storm: red heat, green its light, alpha coverage. Seeds are fixed.
"""
from __future__ import annotations

import argparse
import math
from pathlib import Path

import cv2
import numpy as np

WIDE, HIGH, FRAMES = 512, 128, 16
EDGE = 0.25


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def soft(x, sigma):
    """Blurred, tiling across."""
    n = int(4 * sigma) + 1
    y = np.concatenate([x[:, -n:], x, x[:, :n]], 1).astype(np.float32)
    return cv2.GaussianBlur(y, (0, 0), sigma)[:, n:-n]


def blood(seed=4):
    import torch
    from fluid import Fluid, Strands, composite, device, smoothstep

    dev = device()
    nx, ny, nz = 320, 96, 40
    steel = ny * (1 - EDGE)
    sim = Fluid(nx, ny, nz, dev, seed=seed, wrap_x=True)
    sim.fields["ink"] = torch.zeros(sim.n, device=dev)
    sim.fields["hot"] = torch.zeros(sim.n, device=dev)
    rough = [sim.noise(s, 2, 0.6) for s in (46, 20, 11, 30, 26)]
    middle = torch.exp(-(((sim.z - nz / 2) / (nz * 0.2)) ** 2))
    out = steel - sim.y  # cells out from the edge
    inside = smoothstep(-3, 3, -out)
    open_side = smoothstep(3, 16, sim.y)
    gen = torch.Generator().manual_seed(seed)
    count = 26000

    def birth():
        # Threads come in bundles: born close together, they run together.
        root = torch.rand(260, generator=gen) * nx
        k = torch.randint(0, 260, (count,), generator=gen)
        x = root[k] + torch.randn(count, generator=gen) * 1.5
        y = steel + 1 + torch.rand(count, generator=gen) * 23
        z = nz / 2 + torch.randn(count, generator=gen) * 4
        return torch.stack([x.remainder(nx), y, z], -1).to(dev)

    life = (9 + 20 * torch.rand(count, generator=gen)).to(dev)
    born = (torch.rand(count, generator=gen) * 29 - 29).to(dev)
    motes = Strands(sim, birth(), born, life, (0.4 + torch.rand(count, generator=gen)).to(dev), keep=30)
    warm, lap, parts = 40, 6, 2
    raws = []
    for frame in range(warm + FRAMES + lap):
        for part in range(parts):
            t = frame + part / parts
            ink, hot = sim.fields["ink"], sim.fields["hot"]
            # Where it wells up wanders along the blade.
            shift = int(t * 0.9)
            well = torch.roll(rough[0], shift, 2) + 0.7 * torch.roll(rough[1], -int(t * 1.6), 2)
            gust = torch.clamp(torch.roll(rough[3], -int(t * 2.0), 2) + 0.6 * torch.roll(rough[4], int(t * 1.2), 2), min=-0.4)
            pull = torch.relu(gust - 0.35) ** 1.3
            source = inside * middle * (0.62 + 0.38 * torch.tanh(well))
            ink = torch.maximum(ink * (1 - 0.060 * smoothstep(-2, 24, out)), source)
            hot = torch.maximum(hot * 0.90, inside * middle * smoothstep(0.1, 1.5, torch.roll(rough[2], shift, 2) + 0.6 * well))
            sim.fields["ink"], sim.fields["hot"] = ink * open_side, hot * open_side
            near = smoothstep(-8, 1, out) * smoothstep(46, 4, out)
            # Thrown out in gusts, held back by its own stickiness.
            sim.v[1] -= ink * near * (0.16 + 3.3 * pull)
            sim.v[1] += 0.022 * torch.relu(out) * ink * (1 - torch.clamp(pull, max=0.8))
            sim.v[0] += 0.10 * ink * near
            # In the steel it streams toward the point, faster here than there.
            sim.v[0] += inside * (0.42 + 0.30 * torch.tanh(torch.roll(rough[1], shift, 2)))
            sim.confine(0.12, 1.0)
            if part == 0:
                sim.stir(22, 0.20, ink)
                sim.stir(9, 0.10, ink)
            sim.v = [c * 0.90 * (0.3 + 0.7 * open_side) for c in sim.v]
            sim.v[1] = torch.where(sim.y > ny - 4, torch.clamp(sim.v[1], max=0.0), sim.v[1])
            # Thick: small eddies die at once, long pulls stay.
            sim.v = [torch.fft.irfftn(torch.fft.rfftn(c) * torch.exp(-1.1 * sim.k2), s=sim.n) for c in sim.v]
            sim.project()
            sim.advect(1 / parts)
            motes.step(1 / parts, t)
        dead = (frame + 1) >= motes.born + motes.life
        motes.renew(dead, birth())
        if frame >= warm:
            cover, heat = composite(1 - torch.exp(-0.16 * sim.fields["ink"].clamp(0, 1.4)), sim.fields["hot"])
            much, warmth = motes.draw(frame + 1.0, 11.0, (ny * 2, nx * 2), 2.0, samples=90)
            up = lambda a: cv2.resize(a.cpu().numpy().astype(np.float32), (WIDE, HIGH), interpolation=cv2.INTER_CUBIC)
            raws.append(np.stack([up(cover), up(heat), up(much), up(warmth)]))
    raws = np.stack(raws)
    # The end runs into the beginning, before anything is cut to shape.
    for k in range(lap):
        w = (k + 1) / (lap + 1)
        raws[k] = raws[k] * w + raws[FRAMES + k] * (1 - w)
    return raws[:FRAMES]


def blood_channels(raws):
    """The simulated liquid as a wet body: which way its face points (red
    across, blue up, 0.5 is none), green how thick it is, alpha coverage."""
    y = (np.arange(HIGH)[:, None] + 0.5) / HIGH
    out = (1 - EDGE - y) / (1 - EDGE)  # 0 at the steel's edge, 1 at the top
    threads = raws[:, 2] / np.percentile(raws[:, 2], 99)
    frames = []
    for (cover, heat, _, _), thread in zip(raws, threads):
        fine = np.clip(thread, 0, 2.5)
        close, wide = soft(fine, 1.6), soft(fine, 7)
        stand = np.clip(1.6 * close / (close + 0.7 * wide + 0.04), 0, 1)
        field = cover + 0.20 * (stand - 0.45) - 0.12 * np.clip(out, 0, 1)
        big = cv2.resize(np.concatenate([field[:, -32:], field, field[:, :32]], 1).astype(np.float32), None, fx=4, fy=4, interpolation=cv2.INTER_CUBIC)
        shape = (big > 0.215).astype(np.uint8)
        shape[-1] = 1
        deep = cv2.distanceTransform(shape, cv2.DIST_L2, 5) / 4
        # Round at its rim like any liquid, thick where the simulation has much.
        rim = np.clip(deep / 7.0, 0, 1)
        high = 7.0 * np.sqrt(1 - (1 - rim) ** 2)
        alpha = cv2.resize(shape.astype(np.float32), None, fx=0.25, fy=0.25, interpolation=cv2.INTER_AREA)[:, 32:-32]
        high = cv2.resize(high.astype(np.float32), None, fx=0.25, fy=0.25, interpolation=cv2.INTER_AREA)[:, 32:-32]
        flow = soft(np.clip(cover, 0, 1.2), 1.5) * 5 + 13 * soft(stand, 1.8) + 9 * soft(heat, 2.2)
        high = soft(high * 0.9 + flow * np.clip(high / 5, 0, 1), 0.7)
        # On the steel it streams: smooth along, so that light lies on it in
        # streaks and not in dots.
        inner = step(0.04, -0.08, out)
        long = cv2.GaussianBlur(np.concatenate([high] * 3, 1), (0, 0), sigmaX=5, sigmaY=1.1)[:, WIDE:2 * WIDE]
        high = high * (1 - inner) + long * inner
        wrap = np.concatenate([high[:, -1:], high, high[:, :1]], 1)
        gy, gx = np.gradient(wrap)
        gx, gy = gx[:, 1:-1] * 0.85, gy[:, 1:-1] * 0.85
        gy = gy * step(0.0, 0.07, 1 - y)  # no ridge down the middle of the blade
        ln = np.sqrt(gx * gx + gy * gy + 1)
        thick = np.clip(high / 26, 0, 1)
        alpha = alpha * step(0.99, 0.9, out)
        frames.append(np.stack([0.5 - 0.5 * gx / ln, thick, 0.5 + 0.5 * gy / ln, alpha], -1))
    return np.stack(frames).astype(np.float32)


def storm(seed=12):
    """Arcs that crawl on the steel and snap out of it. Each keeps its road for
    a few frames and is drawn anew along it, as a real channel flickers."""
    def kinks(pts, rng, rough):
        """The road bent smoothly, then broken finer and finer."""
        line = np.asarray(pts, float)
        for _ in range(1):  # corners cut
            a, b = line[:-1], line[1:]
            cut = np.empty((2 * len(a), 2))
            cut[0::2], cut[1::2] = a * 0.75 + b * 0.25, a * 0.25 + b * 0.75
            line = np.concatenate([line[:1], cut[1:-1], line[-1:]])
        long = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
        while long / len(line) > 7:
            a, b = line[:-1], line[1:]
            along = b - a
            off = np.clip(rng.standard_t(3, len(a)), -3, 3)[:, None] * min(rough * (np.linalg.norm(along, axis=1).mean() / 16) ** 0.25, 0.3)
            mid = (a + b) / 2 + np.stack([-along[:, 1], along[:, 0]], -1) * off
            out = np.empty((2 * len(line) - 1, 2))
            out[0::2], out[1::2] = line, mid
            line = out
        return line

    over = 4
    w, h = WIDE * over, HIGH * over
    edge = h * (1 - EDGE)
    rng = np.random.default_rng(seed)
    roads = []  # first frame, frames, points, strength, forks
    for k in range(3):  # always some on the steel, end to end
        for start in range(k, FRAMES + k, 4):
            x = np.linspace(0, w, 9)
            y = edge + (0.12 + 0.76 * rng.random(9)) * (h - edge)
            y[-1] = y[0]
            roads.append((start % FRAMES, 4 + (k < 2), np.stack([x, y], -1), (1.0, 0.75, 0.6)[k], 5))
    for k in range(30):  # out of it and home again, or out and lost
        x0 = rng.uniform(0, w)
        far = rng.uniform(0.2, 1.0) ** 1.8 * edge * 0.9
        span = rng.uniform(0.05, 0.24) * w * rng.choice([-1, 1])
        home = rng.random() < 0.5
        if home:
            u = np.sort(rng.uniform(0.06, 0.94, 5))
            high = far * np.sin(math.pi * u ** rng.uniform(0.6, 1.8)) * rng.uniform(0.35, 1.0, 5)
            pts = [(x0, edge + 14), *((x0 + v * span, edge - f) for v, f in zip(u, high)), (x0 + span, edge + 14)]
        else:
            pts = [(x0, edge + 14), (x0 + rng.uniform(-0.1, 0.4) * span, edge - 0.4 * far), (x0 + rng.uniform(0.1, 0.5) * span, edge - 0.62 * far), (x0 + 0.6 * span, edge - far)]
        roads.append((rng.integers(0, FRAMES), rng.integers(2, 4), np.array(pts), rng.uniform(0.4, 1.0), 5))
    frames = []
    for frame in range(FRAMES):
        rng = np.random.default_rng(seed * 100 + frame)
        light = np.zeros((h, w), np.float32)

        def draw(pts, wide, bright, taper):
            u = np.linspace(0, 1, len(pts))
            for k in range(len(pts) - 1):
                fall = (1 - u[k]) ** 0.8 if taper else 1.0
                t = max(1, int(round(wide * (0.35 + 0.65 * fall) * (0.8 + 0.4 * math.sin(u[k] * 23 + wide)))))
                for shift in (-w, 0, w):
                    a, b = pts[k] + (shift, 0), pts[k + 1] + (shift, 0)
                    if max(a[0], b[0]) < -20 or min(a[0], b[0]) > w + 20:
                        continue
                    v = float(bright * (0.3 + 0.7 * fall))
                    cv2.line(light, tuple(int(c * 16) for c in a), tuple(int(c * 16) for c in b), v, t, cv2.LINE_8, 4)

        for start, last, pts, strength, forks in roads:
            age = (frame - start) % FRAMES
            if age >= last:
                continue
            power = strength * (1.0, 0.72, 0.9, 0.6, 0.35)[age]
            mid = pts + rng.normal(0, 5, pts.shape) * (np.arange(len(pts))[:, None] % len(pts) > 0)
            if pts[-1][0] - pts[0][0] > w - 1:
                mid[0], mid[-1] = pts[0], pts[-1]
            line = kinks(mid, rng, 0.17)
            for _ in range(rng.integers(1, forks + 1)):
                k = rng.integers(len(line) // 8, len(line) - 2)
                way = line[min(k + 6, len(line) - 1)] - line[k]
                way = way / (np.linalg.norm(way) + 1e-6)
                turn = rng.uniform(0.4, 1.1) * rng.choice([-1, 1])
                way = np.array([way[0] * math.cos(turn) - way[1] * math.sin(turn), way[0] * math.sin(turn) + way[1] * math.cos(turn)])
                long = rng.uniform(40, 210)
                twig = np.array([line[k], line[k] + way * long * 0.5 + rng.normal(0, 9, 2), line[k] + way * long])
                draw(kinks(twig, rng, 0.2), 3.0 * power, 0.5 * power, True)
            draw(line, 7.5 * power + 1, power, False)
        core = cv2.resize(light, (WIDE, HIGH), interpolation=cv2.INTER_AREA)
        near, wide = soft(core, 2.0), soft(core, 7.0)
        y = (np.arange(HIGH)[:, None] + 0.5) / HIGH
        out = (1 - EDGE - y) / (1 - EDGE)
        # The steel itself is charged: uneven, veined, never even.
        grain = sum(cv2.resize(np.concatenate([g, g[:, :1]], 1), (WIDE, HIGH), interpolation=cv2.INTER_CUBIC) * a
                    for g, a in ((np.random.default_rng(seed + 50 + frame // 4 * 0).random((6, 14)).astype(np.float32), 0.6),
                                 (np.random.default_rng(seed + 80 + frame).random((14, 40)).astype(np.float32), 0.4)))
        # Fine cracks of light all over it, that wake where an arc is near.
        crack = soft(np.random.default_rng(seed + 7).random((HIGH, WIDE)).astype(np.float32), 2.6)
        crack = np.roll(crack, 3 * frame, 1) - np.roll(soft(np.random.default_rng(seed + 9).random((HIGH, WIDE)).astype(np.float32), 2.6), -5 * frame, 1)
        crack = np.exp(-np.abs(crack) / 0.010) * step(0.3, 0.7, grain)
        steel = step(0.04, -0.05, out) * (0.06 + 0.16 * step(0.35, 0.8, grain) + 0.62 * crack * (0.45 + 0.55 * step(0.02, 0.4, wide)))
        halo = 1 - np.exp(-(1.9 * near + 2.3 * wide))
        value = np.maximum(np.clip(core * 1.5, 0, 1), np.clip(0.50 * halo + steel, 0, 0.72))
        alpha = np.clip(1 - (1 - np.clip(core * 1.6, 0, 1)) * (1 - 0.85 * halo**1.25) * (1 - np.clip(step(0.03, -0.04, out) * 0.8, 0, 1)), 0, 1)
        alpha *= step(0.99, 0.9, out)
        frames.append(np.stack([value, halo, np.zeros_like(value), alpha], -1))
    frames = np.stack(frames)
    return frames.astype(np.float32)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("skins", nargs="*", default=["blood"])
    parser.add_argument("--out", default="target/vfx-cache")
    parser.add_argument("--channels-only", action="store_true")
    args = parser.parse_args()
    out = Path(args.out)
    if "blood" in args.skins:
        if not args.channels_only:
            np.save(out / "skin-blood-raw.npy", blood())
        np.save(out / "skin-blood.npy", blood_channels(np.load(out / "skin-blood-raw.npy")))
    if "storm" in args.skins:
        np.save(out / "skin-storm.npy", storm())


if __name__ == "__main__":
    main()
