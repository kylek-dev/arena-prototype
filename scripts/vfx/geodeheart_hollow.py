"""The lining of Geodeheart's hollow (ADR 0200), for geodeheart_strip.py.

Some thousand amethysts, each a six-sided prism cut to a point by six more
planes, stand on the walls and the floor of the opening, as they grow: away
from the wall, crowded, of very unlike size. Seen from above, each place keeps
the highest of them. So their height, their facets and their shadows agree, and
the shader can look down into it from any side.
"""
import numpy as np
from scipy.ndimage import gaussian_filter

# How deep the hollow is, in texels across the blade (the shader's DEEP), and
# how much longer a texel is along the blade than across it.
DEPTH = 200.0
LONG = 1.38


def floor_of(d, start):
    """How far down the wall and the floor are, by how far in from the rim."""
    t = np.clip((d - start + 6) / 125, 0, 1)
    return -DEPTH * (0.06 + 0.86 * np.sqrt(1 - (1 - t) ** 2.0)) * (d > start - 6)


def lining(d, start, rng):
    """Height (texels, 0 the rock), way of each facet (across, along, out), its
    own number, how far up its crystal a place is, and its crystal's number."""
    h, w = d.shape
    ground = gaussian_filter(floor_of(d, np.broadcast_to(start, d.shape)), 3)
    gy, gx = np.gradient(ground)
    gy = gaussian_filter(gy, 6) / LONG
    gx = gaussian_filter(gx, 6)
    high = ground.copy()
    way = np.dstack([-gx, -gy, np.ones_like(gx)])
    way /= np.linalg.norm(way, axis=2, keepdims=True)
    facet, up, whose = np.zeros((h, w)), np.zeros((h, w)), np.zeros((h, w))
    open_ = d > np.broadcast_to(start, d.shape) - 2
    ys, xs = np.nonzero(open_)
    #        how many a place, how thick, how long for its thickness
    kinds = [(1 / 260, (6, 11), (1.2, 2.4)), (1 / 620, (12, 22), (1.4, 2.8)), (1 / 7000, (24, 38), (1.4, 2.3))]
    spots = [(k, spot) for k, (share, *_) in enumerate(kinds) for spot in rng.integers(0, len(ys), int(len(ys) * share * 1.9))]
    # And groups of large ones, each about one that is the largest.
    for spot in rng.integers(0, len(ys), int(len(ys) / 26000)):
        for m in range(rng.integers(4, 9)):
            y, x = ys[spot] + rng.normal() * 34 / LONG * (m > 0), xs[spot] + rng.normal() * 34 * (m > 0)
            if 0 <= y < h and 0 <= x < w and open_[int(y), int(x)]:
                spots.append((3 if m else 4, (int(y), int(x))))
    kinds += [(0, (24, 40), (1.9, 3.0)), (0, (44, 60), (2.0, 2.7))]
    for kind, spot in spots:
        _, (thin, thick), (short, tall) = kinds[kind]
        cy, cx = spot if isinstance(spot, tuple) else (ys[spot], xs[spot])
        r = rng.uniform(thin, thick)
        wall = way0(gx[cy, cx], gy[cy, cx])
        axis = 0.62 * wall + np.array([0, 0, 0.4]) + rng.normal(size=3) * 0.3
        axis /= np.linalg.norm(axis)
        u = np.cross(axis, [0.3, 1.0, 0.1])
        u /= np.linalg.norm(u)
        v = np.cross(axis, u)
        long = r * rng.uniform(short, tall)
        turn = rng.uniform(0, 6.283)
        planes = []
        for k in range(6):
            a = turn + k * np.pi / 3 + rng.normal() * 0.05
            n = np.cos(a) * u + np.sin(a) * v
            planes.append((n, r * rng.uniform(0.82, 1.12)))
            # Two or three of the point's faces are far larger than the rest.
            m = 0.78 * n + 0.63 * axis
            m /= np.linalg.norm(m)
            planes.append((m, m @ (axis * long) + r * (rng.uniform(0, 0.42) if k % 2 else rng.uniform(-0.14, 0.05))))
        planes.append((-axis, r * 3.0))
        reach = int(max(long, r) + r * 1.2) + 2
        y0, y1 = max(cy - int(reach / LONG) - 1, 0), min(cy + int(reach / LONG) + 2, h)
        x0, x1 = max(cx - reach, 0), min(cx + reach + 1, w)
        X, Y = np.meshgrid(np.arange(x0, x1) - cx, (np.arange(y0, y1) - cy) * LONG)
        top, low, which = np.full(X.shape, 1e6), np.full(X.shape, -1e6), np.zeros(X.shape, int)
        for k, (n, far) in enumerate(planes):
            rest = far - n[0] * X - n[1] * Y
            if n[2] > 1e-3:
                z = rest / n[2]
                which = np.where(z < top, k, which)
                top = np.minimum(top, z)
            elif n[2] < -1e-3:
                low = np.maximum(low, rest / n[2])
            else:
                low = np.where(rest < 0, 1e6, low)
        z = top + ground[cy, cx] - r * 0.3
        box = (slice(y0, y1), slice(x0, x1))
        # None stands out of the hollow.
        z = np.minimum(z, -6.0)
        win = (top > low) & (z > high[box]) & open_[box]
        high[box] = np.where(win, z, high[box])
        ways = np.array([p[0] for p in planes])[which]
        way[box] = np.where(win[..., None], ways, way[box])
        facet[box] = np.where(win, rng.uniform(0, 1, len(planes))[which], facet[box])
        along = X * axis[0] + Y * axis[1] + top * axis[2]
        up[box] = np.where(win, np.clip(along / long, 0, 1), up[box])
        whose[box] = np.where(win, rng.random(), whose[box])
    return high, way, facet, up, whose


def way0(gx, gy):
    n = np.array([-gx, -gy, 1.0])
    return n / np.linalg.norm(n)


def stone(high, up, whose, facet):
    """The crystals' own color, linear to the eye (sRGB): pale and cloudy at the
    foot, deep violet toward the point, no two alike; dark where they crowd."""
    foot, body, smoke = (np.array(c) for c in ((0.62, 0.55, 0.68), (0.36, 0.20, 0.54), (0.17, 0.10, 0.22)))
    deep = np.clip(up * 1.5 - 0.15 + 0.5 * (whose - 0.5), 0, 1)[..., None]
    color = foot * (1 - deep) + body * deep
    dark = np.clip(whose * 2.4 - 1.5, 0, 1)[..., None]
    color = color * (1 - 0.7 * dark) + smoke * 0.7 * dark
    color = color * (0.82 + 0.36 * facet[..., None])
    close = sum(np.clip((gaussian_filter(high, (s / LONG, s)) - high) / (s * 1.5), 0, 1) * a for s, a in ((6, 0.45), (18, 0.4), (40, 0.25)))
    # Near black at the bottom: only what stands up out of it is seen.
    bottom = np.clip((-high / DEPTH - 0.42) / 0.45, 0, 1)
    color = color * (1 - 0.82 * bottom ** 0.8)[..., None]
    return color * (1 - 0.85 * np.clip(close, 0, 1))[..., None]

