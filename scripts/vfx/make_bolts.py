#!/usr/bin/env python3
"""Grow the lightning bolts (ADR 0200); pack_infusions.py packs them into
`assets/textures/infusions/bolts-data.png`.

    python scripts/vfx/make_bolts.py [--out DIR]

Needs NumPy and OpenCV (made with numpy 1.26.4, opencv 4.11.0). Every bolt is
grown by dielectric breakdown: the discharge creeps into the cells beside it,
the likelier the stronger the field there (Kim, Sewall, Sud and Lin's fast
Laplacian growth), with the far end pulling. What reaches it is the main
channel; the rest are its forks. Widths fall from the current each part
carries. Seeds are fixed.

One picture a bolt, not a film: linear data that says when each part burns, so
the shader plays its life at full sharpness (`life` below is that rule):
red, the channel's own light (1 in the core of the main one, less in forks);
green, when the leader gets there, 0 at the root to 1 at the end;
blue, the tight light round it, falling off by distance;
alpha, how much of the current runs here: 1 the main channel, forks less.
"""
from __future__ import annotations

import argparse
from pathlib import Path

import cv2
import numpy as np

WIDE, HIGH = 512, 256
OVER = 4  # drawn this much larger


def grow(rng, eta, home, spread):
    """The tree: cells (x, y), each one's parent, in the order they grew.
    From the left middle to the right end; `home` ends back on the row it
    began on, bowed out between."""
    w, h = 118, 58
    start = (4, h // 2 if not home else h - 7)
    goal = np.array([w - 5, h // 2 + rng.integers(-9, 10) if not home else h - 7], float)
    cells, parent = [start], [-1]
    field = {}
    taken = {start}

    def beside(k):
        x, y = cells[k]
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                c = (x + dx, y + dy)
                if c in taken or not (2 <= c[0] < w - 2 and 2 <= c[1] < h - 2):
                    continue
                if c not in field:
                    d = np.linalg.norm(np.array(cells, float) - c, axis=1)
                    field[c] = [np.sum(1 - 0.5 / d), k]

    beside(0)
    while len(cells) < 1500:
        keys = list(field)
        at = np.array(keys, float)
        phi = np.array([field[k][0] for k in keys])
        lo, hi = phi.min(), phi.max()
        pull = 1 / (np.linalg.norm(at - goal, axis=1) + 5.0) ** spread
        # Forks lean the way the bolt runs, not back along the steel.
        away = np.abs(at[:, 1] - start[1])
        pull = pull * np.where(at[:, 0] < 14 + 0.35 * away, 0.004 if not home else 0.03, 1.0) if len(cells) > 9 else pull
        if home:  # out first, then back
            mid = np.array([w * 0.5, 9.0])
            pull = pull + 0.8 * (at[:, 0] < w * 0.55) / (np.linalg.norm(at - mid, axis=1) + 5.0) ** spread
        p = ((phi - lo) / max(hi - lo, 1e-9) + 1e-3) ** eta * pull
        pick = rng.choice(len(keys), p=p / p.sum())
        c = keys[pick]
        k = field.pop(c)[1]
        taken.add(c)
        cells.append(c)
        parent.append(k)
        for key, val in field.items():
            val[0] += 1 - 0.5 / np.hypot(key[0] - c[0], key[1] - c[1])
        beside(len(cells) - 1)
        if np.linalg.norm(np.array(c) - goal) < 2.5:
            break
    return np.array(cells, float), np.array(parent), (w, h)


def kinks(line, rng, rough):
    """A line through `line` with ever finer kinks, as real channels have."""
    line = np.asarray(line, float)
    for turn in range(2):  # the grid's own steps rounded off
        if len(line) > 2:
            mid = (line[:-1] + line[1:]) / 2
            line = np.concatenate([line[:1], mid, line[-1:]])
    if len(line) > 6:
        line = np.concatenate([line[:1], line[1:-1][::3], line[-1:]])
    for turn in range(4):
        a, b = line[:-1], line[1:]
        along = b - a
        side = np.stack([-along[:, 1], along[:, 0]], -1)
        # Few sharp turns among many slight ones.
        off = np.clip(rng.standard_t(3, len(a)), -3.2, 3.2)[:, None] * rough * 0.72**turn
        mid = (a + b) / 2 + side * off + along * rng.uniform(-0.15, 0.15, (len(a), 1))
        out = np.empty((len(line) + len(mid), 2))
        out[0::2], out[1::2] = line, mid
        line = out
    return line


def bolt(seed, home=False, eta=5.0, spread=1.6, rough=0.13):
    rng = np.random.default_rng(seed)
    cells, parent, (w, h) = grow(rng, eta, home, spread)
    n = len(cells)
    kids = [[] for _ in range(n)]
    for k in range(1, n):
        kids[parent[k]].append(k)
    size = np.ones(n)
    for k in range(n - 1, 0, -1):
        size[parent[k]] += size[k]
    main = set()
    k = n - 1
    while k >= 0:
        main.add(k)
        k = parent[k]
    scale = np.array([WIDE * OVER / w, HIGH * OVER / h])
    # Paths: the main channel whole, then each fork from where it leaves.
    paths = [(sorted(main), 1.0, 0)]
    heads = [(k, c) for k in sorted(main) for c in kids[k] if c not in main]
    while heads:
        root, c = heads.pop()
        line = [root, c]
        while kids[line[-1]]:
            nexts = sorted(kids[line[-1]], key=lambda j: -size[j])
            heads += [(line[-1], j) for j in nexts[1:]]
            line.append(nexts[0])
        if len(line) >= 5:
            paths.append((line, None, 1))
    light = np.zeros((HIGH * OVER, WIDE * OVER), np.float32)
    current = np.zeros_like(light)
    order = np.zeros_like(light)
    mark = np.zeros(light.shape, np.uint8)
    steps = np.zeros(n)
    for k in range(1, n):
        steps[k] = steps[parent[k]] + np.linalg.norm(cells[k] - cells[parent[k]])
    steps /= steps[max(main)]
    longest = max((len(p[0]) for p in paths[1:]), default=1)
    for line, _, fork in sorted(paths, key=lambda p: -p[2]):
        pts = kinks(cells[line] * scale, rng, rough * (1.0 if not fork else 1.25))
        u = np.linspace(0, 1, len(pts))
        when = np.interp(u, np.linspace(0, 1, len(line)), steps[line])
        if fork:
            carries = 0.22 + 0.5 * (len(line) / longest) ** 0.7
        for k in range(len(pts) - 1):
            taper = 1.0 if not fork else (1 - u[k]) ** 0.75
            swell = 1.0 if fork else 0.8 + 0.4 * np.sin(u[k] * 37 + seed) * np.sin(u[k] * 11)
            broad = (6.2 * swell if not fork else 0.7 + 3.4 * carries * taper)
            glow = 1.0 if not fork else (0.12 + 0.62 * carries) * (0.35 + 0.65 * taper)
            a = tuple(int(v * 16) for v in pts[k])
            b = tuple(int(v * 16) for v in pts[k + 1])
            t = max(1, round(broad))
            cv2.line(light, a, b, float(glow), t, cv2.LINE_8, 4)
            cv2.line(current, a, b, 1.0 if not fork else float(0.55 * carries * taper), t + 2, cv2.LINE_8, 4)
            cv2.line(order, a, b, float(min(when[k], 1)), t + 2, cv2.LINE_8, 4)
            cv2.line(mark, a, b, 255, t + 2, cv2.LINE_8, 4)
    down = lambda x: cv2.resize(x, (WIDE, HIGH), interpolation=cv2.INTER_AREA)
    # What lies nearest a place says when and how much it is lit.
    _, near = cv2.distanceTransformWithLabels(255 - mark, cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
    ys, xs = np.nonzero(mark)
    table_o = np.zeros(near.max() + 1, np.float32)
    table_c = np.zeros_like(table_o)
    table_o[near[ys, xs]] = order[ys, xs]
    table_c[near[ys, xs]] = current[ys, xs]
    when = down(cv2.GaussianBlur(table_o[near], (0, 0), 2 * OVER))
    carried = down(cv2.GaussianBlur(table_c[near], (0, 0), 1.2 * OVER))
    core = down(light)
    halo = np.zeros_like(core)
    for sigma, much in ((1.6, 2.2), (4.5, 2.6), (15.0, 3.6)):
        halo += much * cv2.GaussianBlur(core, (0, 0), sigma)
    halo = 1 - np.exp(-0.85 * halo)
    # Nothing at the picture's edge.
    x, y = np.meshgrid(np.arange(WIDE), np.arange(HIGH))
    edge = np.minimum(np.minimum(x, WIDE - 1 - x) / 14, np.minimum(y, HIGH - 1 - y) / 14).clip(0, 1)
    edge = edge * edge * (3 - 2 * edge)
    return np.stack([np.clip(core * 1.15, 0, 1) * edge, when, halo * edge, carried], -1)


# Four that run across, four that leap out and come home. Chosen by eye.
SHAPES = [dict(seed=k, eta=5.5) for k in (60, 64, 68, 69)] + [dict(seed=k, home=True) for k in (42, 44, 45, 46)]


def noise(shape, cell, seed):
    rng = np.random.default_rng(seed)
    small = rng.random((shape[0] // cell + 3, shape[1] // cell + 3)).astype(np.float32)
    return cv2.resize(small, (shape[1], shape[0]), interpolation=cv2.INTER_CUBIC)


def life(data, t, seed=0):
    """What a bolt shows `t` of the way through its life (0 to 1): how bright
    its core is, and its light. The shader's rule, here for the review.

    A leader feels its way out, dim, bright at its tip; the flash, all of it
    at once; dark; one or two strokes again down the main channel alone; then
    the channel cools and breaks into beads."""
    core, when, halo, carried = (data[..., i] for i in range(4))
    step = lambda a, b, x: (lambda q: q * q * (3 - 2 * q))(np.clip((x - a) / (b - a), 0, 1))
    reach = t / 0.2
    lead = (when < reach) * (0.1 + 0.9 * step(0.13, 0.0, reach - when)) * (t < 0.2)
    flash = step(0.2, 0.21, t) * np.exp(-np.maximum(t - 0.21, 0) * 26)
    again = sum(much * (t >= at) * np.exp(-max(t - at, 0) * fall) for at, much, fall in ((0.4, 0.8, 17), (0.55, 0.45, 13)))
    main = step(0.45, 0.85, carried)
    beads = 0.62 * noise(core.shape, 22, seed + 5) + 0.38 * noise(core.shape, 8, seed + 6)
    cool = step(0.3, 0.45, t) * (1 - step(0.75, 1.0, t))
    ember = cool * 0.34 * main * step(0.0, 0.16, beads - 0.18 - 0.62 * step(0.42, 1.0, t))
    power = lead * 0.4 + flash * (0.45 + 0.55 * step(0.1, 0.6, carried)) * 1.25 + again * main + ember
    return core * power, halo * (lead * 0.22 + flash * 1.15 + again * main * 0.9 + ember * 0.35)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/vfx-cache")
    args = parser.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    np.save(out / "bolts.npy", np.stack([bolt(**s) for s in SHAPES]).astype(np.float32))


if __name__ == "__main__":
    main()
