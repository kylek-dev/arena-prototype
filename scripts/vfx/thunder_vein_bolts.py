#!/usr/bin/env python3
"""Grow Thunder Vein's lightning (ADR 0200): its cards' atlas, the small
discharges on its edges and the arcs that crawl on its steel.

    uv run --no-project --with numpy --with opencv-python-headless python -I \
        scripts/vfx/thunder_vein_bolts.py OUTDIR [--install]

Each bolt is grown by dielectric breakdown, as in make_bolts.py: it creeps
into the cells beside it, the likelier the stronger the field there. Here one
end after another pulls, so that a bolt has a few long limbs, each with its
own forks. What a limb carries sets how thick and bright it is. Seeds are fixed.

thunder-vein-air.png, 2048 x 2048, RGBA. Three rows of two great bolts
(1024 x 512, from the left middle to the right), two long ones (1024 x 256)
and eight small ones (512 x 128): out of the steel and home again. The colour
is sRGB, so the numbers in it are stored through its curve: R the channel's
core, G the light round it, B when the leader gets there (0 the root, 1 the
end); A (linear) how much of the current runs here, 1 the main channel.

thunder-vein-fringe.png, 2048 x 256: small bolts standing on the bottom row; R
core, G light, B a number for each bolt.

OUTDIR/crawl.npy, 2400 x 768: arcs along the steel, for the strip's packer.
"""
import argparse
from pathlib import Path

import cv2
import numpy as np

ROOT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
OVER = 3


def grow(rng, w, h, start, goals, eta=4.0, spread=1.6, extra=0, trunk=1):
    """Cells (x, y) and each one's parent, in the order they grew."""
    X, Y = np.meshgrid(np.arange(w), np.arange(h))
    phi = np.zeros((h, w))
    beside = np.zeros((h, w), bool)
    taken = np.zeros((h, w), bool)
    root = np.zeros((h, w), int)
    cells, parent, ends = [], [], []

    def take(x, y, k):
        nonlocal phi
        cells.append((x, y))
        parent.append(k)
        taken[y, x] = True
        beside[y, x] = False
        phi += 1 - 0.5 / np.maximum(np.hypot(X - x, Y - y), 0.5)
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                a, b = x + dx, y + dy
                if 2 <= a < w - 2 and 2 <= b < h - 2 and not taken[b, a] and not beside[b, a]:
                    beside[b, a] = True
                    root[b, a] = len(cells) - 1

    take(*start, -1)
    # Limbs leave it on the way, not all at its root.
    late = np.clip((X - start[0]) / (0.22 * w), 0.02, 1.0) ** 2
    for rank, goal in enumerate(goals):
        pull = 1 / (np.hypot(X - goal[0], Y - goal[1]) + 3.0) ** (spread * 2.2)
        pull = pull if rank < trunk else pull * late
        for _ in range(2500):
            ys, xs = np.nonzero(beside)
            f = phi[ys, xs]
            f = (f - f.min()) / max(np.ptp(f), 1e-9) + 1e-3
            p = f**eta * pull[ys, xs]
            c = rng.choice(len(p), p=p / p.sum())
            take(xs[c], ys[c], root[ys[c], xs[c]])
            if np.hypot(xs[c] - goal[0], ys[c] - goal[1]) < 2.5:
                break
        ends.append(len(cells) - 1)
    for _ in range(extra):  # fine twigs anywhere
        ys, xs = np.nonzero(beside)
        f = phi[ys, xs]
        f = (f - f.min()) / max(np.ptp(f), 1e-9) + 1e-3
        p = f**2.5 * late[ys, xs]
        c = rng.choice(len(p), p=p / p.sum())
        take(xs[c], ys[c], root[ys[c], xs[c]])
    return np.array(cells, float), np.array(parent), ends


def kinks(line, rng, rough):
    line = np.asarray(line, float)
    for _ in range(2):
        if len(line) > 2:
            line = np.concatenate([line[:1], (line[:-1] + line[1:]) / 2, line[-1:]])
    if len(line) > 6:
        line = np.concatenate([line[:1], line[1:-1][::3], line[-1:]])
    for turn in range(4):
        along = line[1:] - line[:-1]
        side = np.stack([-along[:, 1], along[:, 0]], -1)
        off = np.clip(rng.standard_t(3, len(along)), -3, 3)[:, None] * rough * 0.72**turn
        mid = (line[:-1] + line[1:]) / 2 + side * off + along * rng.uniform(-0.15, 0.15, (len(along), 1))
        out = np.empty((len(line) + len(mid), 2))
        out[0::2], out[1::2] = line, mid
        line = out
    return line


def tree(rng, wide, high, cell, start, goals, thick, taper=0.55, eta=4.0, extra=0, rough=0.12, home=False, trunk=1):
    """One bolt drawn on `wide` x `high` texels, grid cells `cell` texels
    large: core, light, when, current. Places are shares of the picture. The
    first `trunk` goals are stations of the main limb."""
    w, h = round(wide / cell), round(high / cell)
    at = lambda p: (int(np.clip(p[0] * w, 3, w - 4)), int(np.clip(p[1] * h, 3, h - 4)))
    cells, parent, ends = grow(rng, w, h, at(start), [at(g) for g in goals], eta=eta, extra=extra, trunk=trunk)
    n = len(cells)
    kids = [[] for _ in range(n)]
    steps = np.zeros(n)
    for k in range(1, n):
        kids[parent[k]].append(k)
        steps[k] = steps[parent[k]] + np.linalg.norm(cells[k] - cells[parent[k]])
    # How strong each cell's limb is: the first goal's way 1, the next less.
    strong = np.zeros(n)
    for rank, end in reversed(list(enumerate(ends))):
        k = end
        while k >= 0:
            strong[k] = max(strong[k], 1.0 if (rank < trunk or home) else (0.62 if trunk == 1 else 0.8) * 0.88 ** (rank - trunk + 1))
            k = parent[k]
    size = np.ones(n)
    for k in range(n - 1, 0, -1):
        size[parent[k]] += size[k]
    last = max(steps[ends])
    paths, heads = [], [(None, 0)]
    while heads:
        base, c = heads.pop()
        line = [c] if base is None else [base, c]
        while kids[line[-1]]:
            nexts = sorted(kids[line[-1]], key=lambda j: (-strong[j], -size[j]))
            heads += [(line[-1], j) for j in nexts[1:]]
            line.append(nexts[0])
        if len(line) >= 4:
            paths.append(line)
    S = (high * OVER, wide * OVER)
    light, carried, when = (np.zeros(S, np.float32) for _ in range(3))
    mark = np.zeros(S, np.uint8)
    scale = np.array([wide * OVER / w, high * OVER / h])
    drawn = []
    for line in paths:
        pts = kinks((cells[line] + 0.5) * scale, rng, rough)
        u, v = np.linspace(0, 1, len(pts)), np.linspace(0, 1, len(line))
        s = np.interp(u, v, strong[line])
        s = cv2.GaussianBlur(s.astype(np.float32).reshape(-1, 1), (1, 0), 0.1, sigmaY=5).ravel() if len(s) > 9 else s
        long = np.clip(len(line) / 30, 0.25, 1.0)
        twig = 0.34 * long * (1 - u) ** 0.8
        far = np.interp(u, v, steps[line]) / last
        end = np.clip((1 - u) * 3, 0, 1) if not home else np.ones_like(u)
        power = np.maximum(s * (1 - taper * np.clip(far, 0, 1)) * (0.25 + 0.75 * end), twig)
        drawn.append((s.max(), pts, power, far))
    for _, pts, power, far in sorted(drawn, key=lambda d: d[0]):
        for k in range(len(pts) - 1):
            a, b = (tuple(int(v * 16) for v in pts[j]) for j in (k, k + 1))
            e = float(power[k])
            # It comes out of the steel as thin as a crack, and goes home so.
            root = min(1.0, 0.12 + float(far[k]) / 0.10)
            if home:
                root = min(root, 0.12 + max(1 - float(far[k]), 0) / 0.10)
            t = max(1, round(thick * OVER * (e * root) ** 1.15))
            cv2.line(light, a, b, float(0.18 + 0.82 * min(1, e * root * 1.5)), t, cv2.LINE_8, 4)
            for picture, value in ((carried, min(e, 1)), (when, min(float(far[k]), 1)), (mark, 255)):
                cv2.line(picture, a, b, value, t + 2, cv2.LINE_8, 4)
    down = lambda x: cv2.resize(x, (wide, high), interpolation=cv2.INTER_AREA)
    _, near = cv2.distanceTransformWithLabels(255 - mark, cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
    ys, xs = np.nonzero(mark)

    def spread_out(x, soft):
        table = np.zeros(near.max() + 1, np.float32)
        table[near[ys, xs]] = x[ys, xs]
        return down(cv2.GaussianBlur(table[near], (0, 0), soft * OVER))

    when, carried = spread_out(when, 3), spread_out(carried, 5)
    core = down(light)
    halo = np.zeros_like(core)
    for sigma, much in ((0.4, 1.0), (1.3, 1.3), (4.5, 1.9)):
        halo += much * cv2.GaussianBlur(core, (0, 0), sigma * thick)
    halo = 1 - np.exp(-1.0 * halo)
    return np.stack([np.clip(core * 1.1, 0, 1), halo, when, carried], -1)


def closed(picture, left=10, rest=22):
    """Nothing at the picture's border."""
    h, w = picture.shape[:2]
    x, y = np.meshgrid(np.arange(w), np.arange(h))
    e = np.minimum(np.minimum(x / left, (w - 1 - x) / rest), np.minimum(y, h - 1 - y) / rest).clip(0, 1)
    picture[..., :2] *= (e * e * (3 - 2 * e))[..., None]
    return picture


def encode(x):
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * np.maximum(x, 0) ** (1 / 2.4) - 0.055)


def save(path, rgb, alpha=None):
    out = [encode(np.clip(rgb[..., k], 0, 1)) for k in (2, 1, 0)]
    if alpha is not None:
        out.append(np.clip(alpha, 0, 1))
    cv2.imwrite(str(path), (np.stack(out, -1) * 255 + 0.5).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 9])


# Three stations of a great bolt's main limb, then where its forks end.
GREAT = [
    [(0.24, 0.52), (0.55, 0.42), (0.96, 0.34), (0.72, 0.90), (0.50, 0.08), (0.94, 0.70), (0.34, 0.86), (0.78, 0.08)],
    [(0.26, 0.46), (0.52, 0.58), (0.95, 0.66), (0.80, 0.12), (0.48, 0.94), (0.96, 0.34), (0.36, 0.10), (0.76, 0.93)],
    [(0.22, 0.50), (0.58, 0.50), (0.97, 0.52), (0.66, 0.08), (0.70, 0.92), (0.92, 0.16), (0.38, 0.90), (0.94, 0.84)],
    [(0.25, 0.55), (0.50, 0.46), (0.94, 0.24), (0.92, 0.80), (0.42, 0.10), (0.60, 0.93), (0.70, 0.08), (0.28, 0.88)],
    [(0.23, 0.47), (0.54, 0.54), (0.94, 0.78), (0.95, 0.24), (0.56, 0.08), (0.40, 0.92), (0.74, 0.10), (0.68, 0.94)],
    [(0.27, 0.50), (0.56, 0.60), (0.96, 0.46), (0.86, 0.92), (0.58, 0.10), (0.88, 0.12), (0.44, 0.93), (0.32, 0.12)],
]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out", type=Path)
    p.add_argument("--install", action="store_true")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    to = ROOT if a.install else a.out

    atlas = np.zeros((2048, 2048, 4), np.float32)
    for k, goals in enumerate(GREAT):
        rng = np.random.default_rng(100 + k)
        y, x = k // 2 * 512, k % 2 * 1024
        atlas[y : y + 512, x : x + 1024] = closed(tree(rng, 1024, 512, 7.0, (0.0, 0.5), goals, 7.0, extra=420, trunk=3))
    for k in range(2):  # along the blade, weaving across it
        rng = np.random.default_rng(140 + k)
        side = 1 if k else -1  # stations of its way, then its forks
        goals = [(0.14, 0.5 + 0.04 * side), (0.38, 0.5 + 0.2 * side), (0.68, 0.5 - 0.2 * side), (0.98, 0.5 + 0.06 * side),
                 (0.3, 0.12), (0.52, 0.9), (0.84, 0.1), (0.76, 0.92)]
        picture = tree(rng, 1024, 256, 6.0, (0.0, 0.5), goals, 5.0, taper=0.3, eta=3.0, extra=160, rough=0.15, trunk=4)
        atlas[1536:1792, k * 1024 : (k + 1) * 1024] = closed(picture)
    for k in range(8):  # out and home
        rng = np.random.default_rng(160 + k)
        top = 0.12 + 0.2 * rng.random()
        goals = [(0.35 + 0.3 * rng.random(), top), (0.97, 0.9)] if k % 2 else [(0.96, 0.55), (0.5, 0.12)]
        start = (0.02, 0.9 if k % 2 else 0.5)
        picture = tree(rng, 512, 128, 4.0, start, goals, 3.4, taper=0.2, eta=3.5, extra=45, rough=0.15, home=k % 2 == 1)
        y, x = 1792 + k // 4 * 128, k % 4 * 512
        atlas[y : y + 128, x : x + 512] = closed(picture, 8, 9)
    save(to / "thunder-vein-air.png", atlas[..., :3], atlas[..., 3])

    # Small ones on the edges.
    fringe = np.zeros((256, 2048, 3), np.float32)
    rng = np.random.default_rng(7)
    x = 0
    for k in range(17):
        wide = 120
        tall = int(rng.choice([110, 150, 200, 250]))
        lean = rng.uniform(0.15, 0.85)
        # Grown to the right, then stood up.
        goals = [(0.95, lean), (0.6, 1 - lean), (0.8, 0.5)]
        t = tree(rng, tall, wide, 4.0, (0.0, 0.5), goals, 2.6, taper=0.75, eta=3.5, extra=25, rough=0.15)
        t = np.rot90(closed(t, 1, 12))
        # The bottom row is the root.
        place = fringe[256 - tall :, x : x + wide]
        place[..., :2] = np.maximum(place[..., :2], t[..., :2])
        fringe[:, x : x + 120, 2] = (k * 7 % 17 + 0.5) / 17
        x += 120
    fringe[:, x:, 2] = 0.5 / 17
    save(to / "thunder-vein-fringe.png", fringe)

    # Arcs along the steel, going round lengthwise; kept off its edges.
    crawl = np.zeros((2400, 768), np.float32)
    rng = np.random.default_rng(23)
    for k in range(5):
        long = 1500 + 100 * k
        side = [0.45, 0.62, 0.35, 0.55, 0.4][k]
        goals = [(0.98, 1 - side), (0.35, 0.12), (0.6, 0.88), (0.85, 0.15), (0.2, 0.85)]
        t = closed(tree(rng, long, 640, 11.0, (0.0, side), goals, 4.6, taper=0.15, eta=2.6, extra=150, rough=0.16), 60, 24)
        rows = (np.arange(long) + k * 480) % 2400
        light = 0.62 * t[..., 0] + 0.38 * t[..., 1] ** 1.3
        crawl[rows, 64:704] = np.maximum(crawl[rows, 64:704], light.T)
    np.save(a.out / "crawl.npy", crawl)
    cv2.imwrite(str(a.out / "crawl.png"), (crawl * 255).astype(np.uint8))


main()
