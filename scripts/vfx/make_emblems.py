#!/usr/bin/env python3
"""The Necromancer's two stance emblems, each a picture turned into a thing.

Usage: uv run --no-project --with numpy==2.4.6 --with pillow==12.3.0 \\
        --with scipy==1.17.1 python scripts/vfx/make_emblems.py [--look DIR]

The pictures (`assets/vfx/source/emblem-eye.jpg` and `emblem-shield.jpg`,
gitignored; provenance in assets/provenance/spell-effects.md) stand on a grey
ground with a black line drawn round them. Each is cut out inside that line, and
a height is worked out for every point of it: a rounded rim, a domed middle, what
is drawn as sunk (enamel, leather, a crack) sunk, and every painted line a
groove. Two such reliefs back to back are the solid: the same picture on both
sides, the right way round from behind, where its bearer's player stands.

Writes `target/vfx-cache/told/NAME.npy`, the picture as a layer for
make_effect_textures.py (red, green, blue as the eye sees them; alpha how much
of it glows), and `NAME.json`, the solid for build_vfx_shapes.py.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as nd
from scipy.spatial import Delaunay

N = 512
SOURCE = Path("assets/vfx/source")
CACHE = Path("target/vfx-cache/told")
# How much of the height worked out below is kept: more, and from a camera high
# up what stands out hides the picture under it.
DEPTH = 0.55
# Points of one side: on its rim, and within it at most.
RIM, INSIDE = 110, 480


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def hsv(rgb):
    top, low = rgb.max(-1), rgb.min(-1)
    span = np.maximum(top - low, 1e-6)
    r, g, b = np.moveaxis(rgb, -1, 0)
    hue = np.where(top == r, (g - b) / span % 6, np.where(top == g, (b - r) / span + 2, (r - g) / span + 4)) / 6
    return hue, (top - low) / np.maximum(top, 1e-6), top


def cut_out(name, line):
    """The picture in a square of its own, N a side, and what of it is the
    thing: all within the drawn line, `line` of the source's pixels wide."""
    rgb = np.asarray(Image.open(SOURCE / f"{name}.jpg").convert("RGB")).astype(float) / 255
    ground = np.median(np.concatenate([rgb[:60].reshape(-1, 3), rgb[-60:].reshape(-1, 3)]), axis=0)
    like = nd.gaussian_filter(np.abs(rgb - ground).max(-1), 1.5) < 0.13
    marks, _ = nd.label(like)
    thing = nd.binary_fill_holes(marks != marks[5, 5])
    marks, count = nd.label(thing)
    thing = marks == 1 + np.argmax(nd.sum(thing, marks, range(1, count + 1)))
    deep = nd.distance_transform_edt(thing)
    inside = nd.gaussian_filter((deep > line).astype(float), 5) > 0.5
    # Past its edge it goes on in its own colour: no ground or line bleeds in.
    near = nd.distance_transform_edt(nd.distance_transform_edt(inside) < 3, return_distances=False, return_indices=True)
    rgb = rgb[tuple(near)]
    ys, xs = np.nonzero(inside)
    side = 1.06 * max(np.ptp(xs), np.ptp(ys))
    cx, cy = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2
    box = (cx - side / 2, cy - side / 2, cx + side / 2, cy + side / 2)
    small = Image.fromarray((rgb * 255).astype(np.uint8)).resize((N, N), Image.Resampling.LANCZOS, box=box)
    mask = Image.fromarray((inside * 255).astype(np.uint8)).resize((N, N), Image.Resampling.BILINEAR, box=box)
    return np.asarray(small).astype(float) / 255, np.asarray(mask).astype(float) / 255, lambda x, y: ((x - box[0]) / side * N, (y - box[1]) / side * N)


def rounded(mask, rim):
    """A rim as round as a finger: nothing at the edge, all of it `rim` in."""
    deep = nd.distance_transform_edt(mask > 0.5) / N
    return np.sqrt(1 - (1 - np.clip(deep / rim, 0, 1)) ** 2)


def grooves(rgb):
    """What the painted light says of the small shapes: dark is low."""
    light = rgb @ [0.3, 0.6, 0.1]
    return nd.gaussian_filter(light, 2.2) - nd.gaussian_filter(light, 16)


def eye():
    rgb, mask, at = cut_out("emblem-eye", 16)
    y, x = np.mgrid[0:N, 0:N]
    hue, full, bright = hsv(rgb)
    (cx, cy), (ix, iy) = at(1035, 1095), at(1027, 1080)
    unit = at(1100, 0)[0] - at(1000, 0)[0]  # a hundred of the source's pixels
    far = np.hypot((x - cx) / (6.6 * unit), (y - cy) / (3.5 * unit))
    lid = np.hypot((x - cx) / (5.6 * unit), (y - cy) / (2.9 * unit))
    ball = np.hypot((x - ix) / (4.1 * unit), (y - iy) / (2.0 * unit))
    enamel = nd.gaussian_filter(((hue > 0.58) & (hue < 0.86) & (full > 0.28) & (far > 0.9)).astype(float), 2.5)
    high = 0.062 * rounded(mask, 0.055) + 0.030 * np.sqrt(np.clip(1 - np.hypot((x - N / 2) / (0.55 * N), (y - N / 2) / (0.45 * N)) ** 2, 0, 1))
    high -= 0.034 * (1 - smooth(0.86, 1.06, far))
    high += 0.046 * np.sqrt(np.clip(1 - lid ** 2, 0, 1)) + 0.016 * np.sqrt(np.clip(1 - ball ** 2, 0, 1))
    high += 0.075 * grooves(rgb) - 0.013 * enamel
    iris = np.hypot(x - ix, y - iy) / (1.9 * unit)
    blue = smooth(0.46, 0.50, hue) * (1 - smooth(0.60, 0.64, hue)) * smooth(0.25, 0.5, full)
    glow = (1 - smooth(0.90, 1.06, iris)) * np.maximum(blue, 0.8 * smooth(0.5, 0.8, bright)) * smooth(0.12, 0.45, bright)
    frost = smooth(0.52, 0.8, bright) * (1 - smooth(0.85, 1.0, far)) * (iris > 1.02) * (np.abs(y - iy) > 0.6 * unit) * smooth(0.02, 0.10, rgb[..., 2] - rgb[..., 0])
    return rgb, mask, high, np.clip(glow + 0.35 * frost, 0, 1)


def shield():
    rgb, mask, at = cut_out("emblem-shield", 15)
    y, x = np.mgrid[0:N, 0:N]
    hue, full, bright = hsv(rgb)
    red = ((hue > 0.94) | (hue < 0.025)) & (full > 0.42) & (bright < 0.68)
    leather = nd.gaussian_filter(nd.binary_opening(red, iterations=2).astype(float), 3.0)
    bone = nd.gaussian_filter(((hue > 0.07) & (hue < 0.16) & (bright > 0.5) & (full < 0.62)).astype(float), 3.5)
    glow = smooth(0.70, 0.88, full) * smooth(0.5, 0.8, bright) * (hue < 0.17)
    glow *= nd.gaussian_filter((glow > 0.5).astype(float), 3) > 0.12
    crack = nd.gaussian_filter((glow > 0.3).astype(float), 3.0)
    out = np.hypot(x - N / 2, y - N / 2) / (0.5 * N)
    high = 0.046 * rounded(mask, 0.045) + 0.048 * np.sqrt(np.clip(1 - (out / 1.06) ** 2, 0, 1))
    high += 0.026 * bone + 0.085 * grooves(rgb) - 0.026 * leather - 0.030 * np.clip(crack * 1.6, 0, 1)
    return rgb, mask, high, np.clip(glow + 0.25 * nd.gaussian_filter(glow, 5), 0, 1)


def rim_of(mask):
    """Points all along the edge, evenly, in pixels."""
    marks = nd.gaussian_filter(mask, 1.2)
    edge = []
    inside = marks > 0.5
    ys, xs = np.nonzero(inside & ~nd.binary_erosion(inside))
    left = {(int(a), int(b)) for a, b in zip(xs, ys)}
    here = min(left)
    while here:  # walk it, always to the nearest not yet walked
        edge.append(here)
        left.discard(here)
        near = [(a * a + b * b, (here[0] + a, here[1] + b)) for a in range(-3, 4) for b in range(-3, 4) if (here[0] + a, here[1] + b) in left]
        here = min(near)[1] if near else None
    edge = nd.gaussian_filter1d(np.array(edge, float), 2.0, axis=0, mode="wrap")
    gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.vstack([edge, edge[:1]]), axis=0).T))])
    at = np.linspace(0, gone[-1], RIM, endpoint=False)
    ring = np.vstack([edge, edge[:1]])
    return np.stack([np.interp(at, gone, ring[:, k]) for k in (0, 1)], axis=1)


def solid(mask, high):
    """Both reliefs as one closed thing 1 across: points, ways out, places in
    the picture and faces. Its points are where flat faces would miss most."""
    high = nd.gaussian_filter(np.maximum(high, 0), 1.2) * DEPTH
    rim = rim_of(mask)
    deep = nd.distance_transform_edt(mask > 0.5)
    y, x = np.mgrid[0:N, 0:N]
    # A second ring just inside makes the rim round.
    slope = np.stack([nd.gaussian_filter(deep, 3, order=(0, 1)), nd.gaussian_filter(deep, 3, order=(1, 0))], -1)
    read = lambda field, p: nd.map_coordinates(field, [p[:, 1], p[:, 0]], order=1, mode="nearest")
    way = np.stack([read(slope[..., k], rim) for k in (0, 1)], 1)
    way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-6)
    points = np.vstack([rim, rim + way * 4.5, (rim + way * 13)[::2]])
    level = lambda p, edge: np.where(np.arange(len(p)) < edge, 0.0, read(high, p))
    while len(points) < RIM * 2 + RIM // 2 + INSIDE:
        mesh = Delaunay(points)
        tops = level(points, RIM)
        grid = np.stack([x[::3, ::3].ravel(), y[::3, ::3].ravel()], 1).astype(float)
        grid = grid[read(deep, grid) > 9]
        where = mesh.find_simplex(grid)
        b = np.einsum("nij,nj->ni", mesh.transform[where, :2], grid - mesh.transform[where, 2])
        b = np.c_[b, 1 - b.sum(1)]
        miss = np.abs((b * tops[mesh.simplices[where]]).sum(1) - read(high, grid))
        taken = np.zeros(len(grid), bool)
        fresh = []
        for k in np.argsort(-miss)[:900]:
            if not taken[k] and len(fresh) < 40:
                fresh.append(grid[k])
                taken |= np.hypot(*(grid - grid[k]).T) < 9
        points = np.vstack([points, fresh])
    faces = Delaunay(points).simplices
    heart = points[faces].mean(1)
    faces = faces[read(nd.gaussian_filter(mask, 1.2), heart) > 0.45]
    a, b, c = points[faces].transpose(1, 0, 2)
    faces = faces[np.abs((b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0]) > 0.5]
    tops = level(points, RIM)
    soft = nd.gaussian_filter(high, 1.6)
    gx, gy = nd.sobel(soft, 1) / 8 * N, nd.sobel(soft, 0) / 8 * N
    out = np.stack([-read(gx, points), read(gy, points), np.ones(len(points))], 1)
    out[:RIM] = np.c_[-way[:, 0], way[:, 1], np.zeros(RIM)]
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    place = np.stack([points[:, 0] / N - 0.5, 0.5 - points[:, 1] / N, tops], 1)
    uv = points / N
    # Behind (+Z) the picture is the right way round; in front it is its mirror.
    count = len(points)
    turn = np.array([1, 1, -1])
    p, n = np.vstack([place, place * turn]), np.vstack([out, out * turn])
    near = np.vstack([faces, faces + count])
    # A relief never folds back: seen flat, each side winds one way.
    a, b, c = p[near].transpose(1, 0, 2)
    wrong = np.cross(b - a, c - a)[:, 2] * np.repeat([1, -1], len(faces)) < 0
    near[wrong] = near[wrong][:, ::-1]
    return p, n, np.vstack([uv, uv]), near


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--look", type=Path, help="a folder for pictures of what it made of them")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    for name, make in (("emblem-eye", eye), ("emblem-shield", shield)):
        rgb, mask, high, glow = make()
        np.save(CACHE / f"{name}.npy", np.dstack([rgb, glow * (mask > 0.3)]).astype(np.float32))
        p, n, uv, faces = solid(mask, high)
        (CACHE / f"{name}.json").write_text(json.dumps({"points": p.round(5).tolist(), "normals": n.round(4).tolist(), "uvs": uv.round(5).tolist(), "faces": faces.tolist()}))
        print(f"{name}: {len(p)} points, {len(faces)} faces, {2 * p[:, 2].max():.3f} thick")
        if args.look:
            args.look.mkdir(parents=True, exist_ok=True)
            soft = nd.gaussian_filter(high * mask, 1.6)
            shade = np.stack([-nd.sobel(soft, 1) / 8 * N, nd.sobel(soft, 0) / 8 * N, np.ones_like(soft)], -1)
            shade = np.clip((shade / np.linalg.norm(shade, axis=-1, keepdims=True)) @ np.array([-0.5, 0.6, 0.62]), 0, 1)
            tiles = [rgb * mask[..., None], np.dstack([shade * mask] * 3), np.dstack([glow] * 3)]
            Image.fromarray((np.hstack(tiles) * 255).astype(np.uint8)).save(args.look / f"{name}.png")


if __name__ == "__main__":
    main()
