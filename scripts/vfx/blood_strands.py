#!/usr/bin/env python3
"""Ropes of thick blood that sag, neck, bead and snap (ADR 0200).

    python scripts/vfx/blood_strands.py [--out target/vfx-cache]

Needs NumPy and SciPy (made with numpy 1.26.4, scipy 1.15.3). A thread of
liquid hanging from a small wet patch is solved as a stack of slices that keep
their volume (the slender thread of Eggers and Dupont, moving with the
liquid): surface tension pulls its skin tight, its thickness resists the
stretch, its weight draws it down. Necks, beads, the snap and the thread
drawing back up are what the equations do; nothing is keyed by hand. Lengths are in capillary
lengths, density, gravity and surface tension are 1. The profiles of every
frame go to strands.npz; pack_infusions.py packs them.
"""
from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np
from scipy.linalg import solve_banded
from scipy.ndimage import gaussian_filter1d

FRAMES = 64
LONG = 13.0  # how far down a frame sees


def skin(z, v, gone, foot):
    """The pull of the skin on every node: minus the slope of its area."""
    l = np.diff(z)
    r = np.sqrt(v / (np.pi * l))
    r[gone] = 0.0
    slope = np.where(gone, 0.0, -r / (2 * l))  # dr/dl
    n = len(l)
    dl = np.zeros(n)  # dE/dl
    a, b = r[:-1], r[1:]
    d = 0.5 * (l[:-1] + l[1:])
    s = np.sqrt((a - b) ** 2 + d * d)
    both = ~gone[:-1] & ~gone[1:]
    da = np.pi * (s + (a + b) * (a - b) / s) * both
    db = np.pi * (s - (a + b) * (a - b) / s) * both
    dd = np.pi * (a + b) * d / s * both
    dl[:-1] += da * slope[:-1] + 0.5 * dd
    dl[1:] += db * slope[1:] + 0.5 * dd
    # Ends: half a slice of side, and a round cap.
    top_end = np.concatenate([[False], gone[:-1]]) & ~gone
    low_end = np.concatenate([gone[1:], [True]]) & ~gone
    for end in (top_end, low_end):
        dl += end * (np.pi * (r + l * slope) + 2.6 * np.pi * r * slope)
    # The first slice hangs on a patch of its own width.
    if not gone[0]:
        s = np.hypot(r[0] - foot, l[0] / 2)
        dl[0] += np.pi * ((s + (r[0] + foot) * (r[0] - foot) / s) * slope[0] + (r[0] + foot) * l[0] / 4 / s)
    pull = np.zeros(n + 1)
    pull[1:] -= dl
    pull[:-1] += dl
    return pull, r


def strand(seed, foot, goo, feed, start, snap=0.035):
    rng = np.random.default_rng(seed)
    n = 46
    z = np.linspace(0, start, n + 1)
    shape = foot * np.sqrt(np.clip(1 - (0.5 * (z[1:] + z[:-1]) / start) ** 4, 0.05, 1))
    shape *= 1 + 0.07 * rng.normal(size=n)
    v = np.pi * shape**2 * np.diff(z)
    gone = np.zeros(n, bool)
    u = np.zeros(n + 1)
    beat = rng.uniform(0.7, 1.6)
    kept, t, dt, since, snapped = [], 0.0, 1.2e-3, 0, None
    while True:
        l = np.diff(z)
        # A slice drawn long is cut in two; one squeezed flat joins its neighbour.
        r_now = np.sqrt(v / (np.pi * l))
        long = ~gone & (l > np.clip(0.45 * r_now, 0.03, 0.14) * 1.9)
        if since % 12 == 0 and long.any() and len(l) < 420:
            k = np.flatnonzero(long)
            z = np.insert(z, k + 1, z[k] + l[k] / 2)
            u = np.insert(u, k + 1, (u[k] + u[k + 1]) / 2)
            # Halves keep the lean of their neighbours, so no steps are made.
            v = np.insert(v, k, v[k] / 2)
            v[k + np.arange(len(k)) + 1] /= 2
            gone = np.insert(gone, k, gone[k])
            l = np.diff(z)
        if since % 12 == 6:
            k = np.flatnonzero(l < 0.012)
            k = k[(k > 0) & (k < len(l) - 1)]
            if len(k):
                k = k[0]
                if not gone[k] and not gone[k - 1]:
                    v[k - 1] += v[k]
                    v, gone = np.delete(v, k), np.delete(gone, k)
                    z, u = np.delete(z, k), np.delete(u, k)
                    l = np.diff(z)
        since += 1
        if not gone[0]:
            # It comes in clots, not evenly.
            v[0] += feed * dt * (snapped is None) * (0.35 + 1.3 * (np.sin(t * beat + seed) > 0.1))
        pull, r = skin(z, v, gone, foot)
        mass = np.zeros(len(z))
        live = np.where(gone, 0.0, v)
        mass[1:] += live / 2
        mass[:-1] += live / 2
        mass = np.maximum(mass, 2e-5)
        force = pull + mass * 1.0
        # Thickness, solved forward so that it stays calm.
        k = np.where(gone, 0.0, 3 * goo * v / np.maximum(l, 1e-4) ** 2)
        diag = mass / dt
        diag[1:] += k
        diag[:-1] += k
        band = np.zeros((3, len(z)))
        band[1] = diag
        band[0, 1:] = -k
        band[2, :-1] = -k
        rhs = mass / dt * u + force
        band[1, 0], band[0, 1], rhs[0] = 1.0, 0.0, 0.0
        u = solve_banded((1, 1), band, rhs)
        step = np.diff(u) * dt
        if (step[~gone] < -0.3 * l[~gone]).any():
            u *= 0.5
        z = z + u * dt
        if gone.any():
            # Nothing lies in a gap: its nodes are strung between its ends.
            held = np.concatenate([[True], ~gone]) | np.concatenate([~gone, [True]])
            z = np.interp(np.arange(len(z)), np.flatnonzero(held), z[held])
        z[1:] = np.maximum.accumulate(np.maximum(z[1:], z[:-1] + 2e-3))
        t += dt
        thin = ~gone & (r < snap)
        thin[:2] = False
        if thin.any():
            j = int(np.argmin(np.where(thin, r, 9)))
            gone[max(j - 1, 1):j + 2] = True
            snapped = snapped or t
        if len(kept) * 0.01 <= t:
            kept.append((t, z.copy(), np.where(gone, 0.0, np.sqrt(v / (np.pi * np.diff(z))))))
        tip = z[:-1][~gone].max()
        if t > 160 or (snapped and (t > snapped + 5.0)):
            return kept, snapped or t


KINDS = [  # patch, thickness, feed, first length
    dict(seed=1, foot=0.46, goo=5.0, feed=0.16, start=1.0),
    dict(seed=2, foot=0.26, goo=7.0, feed=0.08, start=0.8),
    dict(seed=3, foot=0.60, goo=2.6, feed=0.24, start=1.2),
    dict(seed=4, foot=0.36, goo=9.0, feed=0.14, start=1.1),
    dict(seed=5, foot=0.20, goo=3.0, feed=0.05, start=0.6),
    dict(seed=6, foot=0.30, goo=4.0, feed=0.12, start=0.8),
]


def outline(z, r, grid):
    """Half the width at each place of `grid`, with round ends."""
    width = np.zeros_like(grid)
    live = np.concatenate([[False], r > 0, [False]])
    starts, ends = np.flatnonzero(live[1:] & ~live[:-1]), np.flatnonzero(~live[1:] & live[:-1])
    mid = 0.5 * (z[1:] + z[:-1])
    for a, b in zip(starts, ends):
        own = np.interp(grid, mid[a:b], r[a:b])
        for end, way in ((z[a], 1), (z[b], -1)):
            if a == 0 and way == 1:
                continue
            near = np.abs(mid[a:b] - end)
            # The end is as round as the liquid beside it is wide.
            broad = 1.12 * max(np.max(r[a:b] * (near < 1.1 * r[a:b] + 0.05)), 0.02)
            s = (grid - end) * way
            own = np.where(s < broad, np.minimum(own * (1 + (s < 0.35 * broad)), np.sqrt(np.clip(s * (2 * broad - s), 0, None))), own)
        width = np.maximum(width, np.where((grid >= z[a]) & (grid <= z[b]), own, 0))
    return width


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/vfx-cache")
    args = parser.parse_args()
    grid = np.linspace(0, LONG, 1300)
    out = []
    for kind in KINDS:
        kept, snapped = strand(**kind)
        times = np.array([k[0] for k in kept])
        # Most frames for the stretch, the snap and what follows.
        tips = np.array([k[1][-1] for k in kept])
        begin = times[0]
        fall = np.interp(2.6, tips, times) if tips.max() > 2.6 else begin
        print(kind, "snapped", snapped, "drops from", round(float(fall), 2), "slices", len(kept[-1][1]))
        early = np.linspace(begin, fall, 15)[:-1]
        late = np.linspace(fall, snapped + 1.6, FRAMES - 14)
        frames = []
        for t in np.concatenate([early, late]):
            _, z, r = kept[int(np.argmin(np.abs(times - t)))]
            own = outline(z, r, grid)
            # No kink where a round end begins, and none is cut off below.
            own = np.sqrt(np.maximum(gaussian_filter1d(own**2, 7), 0)) * (own > 0)
            frames.append(own * np.clip((LONG - grid) / 2.2, 0, 1) ** 0.5)
        out.append(np.stack(frames))
    Path(args.out).mkdir(parents=True, exist_ok=True)
    np.savez(Path(args.out) / "strands.npz", width=np.stack(out).astype(np.float32), long=LONG,
             foot=np.array([k["foot"] for k in KINDS]))


if __name__ == "__main__":
    main()
