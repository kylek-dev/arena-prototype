"""The Drowned Cathedral's floor, and the table of its heights.

A part of `build_arena.py`. The floor is worn slabs of differing sizes over
a bed of silt: dry along the aisles and round the columns, sunk where the
water stands. Half of it is laid out and turned half round for the other,
so both teams fight over the same ground.

The same run writes `assets/arenas/drowned-cathedral/floor-heights.bin`,
which the client draws bodies and ground marks by (`arena_scene/ground.rs`)
and floods the floor by (`flood.rs`): two planes of 353 x 257 bytes, one a
25 cm step, x running first from the west, z from the north.
 1. How high a sole stands, in millimetres, signed: -120 to 30, no steeper
    than 1 in 5, taken from the slabs below.
 2. How deep the water is over the stone, in millimetres, reaching a step
    under the slabs that hold it in, whose own edges draw the shore.

Game metres here (x east, z south); Blender's y is -z.
"""

import math
import random
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector

import build_procedural_building as hub

ROOT = Path(__file__).resolve().parents[2]
HEIGHTS = ROOT / "assets/arenas/drowned-cathedral/floor-heights.bin"

HALF_X, HALF_Z, STEP = 44.0, 32.0, 0.25
# The floor runs this far under the walls.
UNDER = 0.6
SURFACE, BED = -0.03, -0.12
LOWEST, HIGHEST = -0.12, 0.03
STEEPEST = 0.19
# The start rooms' floors: the south one, the north one its half turn.
ROOM = (-26.6, 32.0 + UNDER, -15.4, 43.6)
COLUMNS = [(x, z) for x in (-30.0, -12.0, 12.0, 30.0) for z in (-15.0, 15.0)]
POOLS = [(x, z, 5.0, 4.0) for x in (-38.0, 38.0) for z in (-26.0, 26.0)]

STONE, SILT = hub.FLOOR, hub.CLOTH
# The silt is the fallen bell's too (`cathedral_bell.py`): one file for both.
hub.PALETTES["drowned-floor"] = {**hub.PALETTES["minster"], "cloth": (50, 48, 45)}

# The slabs painted in the `drowned-floor` picture, in its own pixels with it
# 1932 across (left, top, right, bottom; some run over its edge, where it
# carries on). Each modelled slab wears one of them whole, so its painted
# edges lie on its own and the painted joints between them are never seen.
PICTURE = 1932.0
PAINTED = [
    (495, 10, 960, 385), (490, 400, 958, 782), (978, 10, 1750, 632), (978, 652, 1443, 958), (1460, 645, 1752, 797),
    (728, 797, 960, 958), (190, 812, 718, 1678), (735, 975, 1445, 1445), (1465, 815, 2097, 1197), (1460, 1213, 1752, 1400),
    (738, 1462, 1443, 1925), (1458, 1420, 1752, 1920), (1770, 1215, 2097, 1680), (495, 1700, 718, 1925), (1770, 1695, 2402, 2177),
    (1770, 260, 2402, 797),
]
# The slab each stone of the model belongs to: block number -> its rectangle
# (x0, z0, x1, z1 as built), and a number of its own.
WORN = {}


def half(x, z):
    """The same place on the half that is laid out."""
    return (-x, -z) if z < 0 else (x, z)


def lattice(i, j, seed):
    n = (i * 374761393 + j * 668265263 + seed * 2147483647) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFFFF) / 0x7FFFFF - 1.0


def noise(x, z, seed):
    """Smooth, -1 to 1, about one hill a metre."""
    i, j = math.floor(x), math.floor(z)
    u, v = x - i, z - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a = lattice(i, j, seed) * (1 - u) + lattice(i + 1, j, seed) * u
    c = lattice(i, j + 1, seed) * (1 - u) + lattice(i + 1, j + 1, seed) * u
    return a * (1 - v) + c * v


def flooded(x, z):
    """Metres into the water from its shore, less than 0 on dry ground."""
    x, z = half(x, z)
    ragged = 1.1 * noise(x * 0.13, z * 0.13, 1) + 0.8 * noise(x * 0.42, z * 0.42, 2)
    most = 7.2 + ragged - z
    for px, pz, hx, hz in POOLS:
        dx, dz = abs(x - px) - hx + 1.6, abs(z - pz) - hz + 1.6
        out = math.hypot(max(dx, 0), max(dz, 0)) + min(max(dx, dz), 0)
        most = max(most, 1.6 - out + 0.8 * ragged)
    # The ways out of the gates and the columns' feet stay dry.
    for cx, cz in COLUMNS:
        most = min(most, math.hypot(x - cx, z - cz) - 3.4)
    return min(most, math.hypot(max(-26.5 - x, x + 15.5, 0), max(25.0 - z, 0)))


def dry_top(x, z):
    return max(-0.009, min(0.021, 0.006 + 0.012 * noise(x * 0.11, z * 0.11, 3) + 0.006 * noise(x * 0.35, z * 0.35, 4)))


def bed(x, z):
    """The silt the slabs lie in: it shows in their joints, and is the
    floor of the pools."""
    w = flooded(x, z)
    x, z = half(x, z)
    share = max(0.0, min(1.0, (w + 1.1) / 0.9))
    return -0.052 + (BED - 0.004 + 0.052 + 0.004 * noise(x * 0.6, z * 0.6, 5)) * share


# The silt's net (m): between its knots it runs straight.
CELL = 1.6


def net(x, z):
    """The silt as it is modelled, at a place on the floor."""
    if abs(z) > HALF_Z + UNDER:
        return -0.052
    knots = []
    for at, far in ((x, HALF_X + UNDER), (z, HALF_Z + UNDER)):
        n = math.ceil(2 * far / CELL)
        t = max(0.0, min(n - 1e-6, (at + far) / (2 * far) * n))
        knots.append((int(t), t - int(t), 2 * far / n, far))
    (i, u, dx, fx), (j, v, dz, fz) = knots
    corner = lambda a, c: bed((i + a) * dx - fx, (j + c) * dz - fz)
    # The higher of its two ways to be cut in triangles.
    a, b, c, d = corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)
    one = a + (b - a) * u + (d - b) * v if u > v else a + (c - a) * v + (d - c) * u
    two = a + (b - a) * u + (c - a) * v if u + v < 1 else d + (c - d) * (1 - u) + (b - d) * (1 - v)
    return max(one, two)


class Slab:
    """A slab: its rectangle, the height of its middle and how it leans."""

    def __init__(self, rect, top, lean, fate, deep, wet, breaks=None):
        self.rect, self.top, self.lean, self.fate, self.deep, self.wet = rect, top, lean, fate, deep, wet
        # "shore": in pieces, dry to sunk; "puddle": its middle fallen in.
        self.breaks = breaks

    def height(self, x, z):
        x0, z0, x1, z1 = self.rect
        return self.top + self.lean[0] * (x - (x0 + x1) / 2) + self.lean[1] * (z - (z0 + z1) / 2)


def laid():
    """The slabs of the southern half; a missing one is left out."""
    rng = random.Random(1931)
    slabs = []

    def lay(x0, z0, x1, z1):
        x, z = (x0 + x1) / 2, (z0 + z1) / 2
        w = flooded(x, z)
        near = max(flooded(*p) for p in ((x0, z0), (x1, z0), (x1, z1), (x0, z1), (x, z)))
        draw, fate = rng.random(), rng.random()
        lean = [rng.uniform(-1, 1), rng.uniform(-1, 1)]
        reach = max(x1 - x0, z1 - z0)
        doorway = z > 29.5 and -28 < x < -14
        if doorway:
            top, most = -0.004 + rng.uniform(-0.002, 0.002), 0.001
        elif near > -0.45 and min(flooded(*p) for p in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))) < 0.7:
            slabs.append(Slab((x0, z0, x1, z1), dry_top(x, z), (0.0, 0.0), fate, True, False, "shore"))
            return
        elif w > 0:
            if draw > 0.9 and w < 2.8:
                slabs.append(Slab((x0, z0, x1, z1), -0.03, (0.0, 0.0), fate, True, False, "shore"))
                return
            if draw < 0.3:
                return
            top, most = rng.uniform(-0.108, -0.096), 0.005
        elif near > -0.9 and draw < 0.4:
            top, most = rng.uniform(-0.034, -0.022), 0.007
        elif draw > 0.973 and foot(x, z) > 1.2:
            slabs.append(Slab((x0, z0, x1, z1), dry_top(x, z), (0.0, 0.0), fate, True, False, "puddle"))
            return
        else:
            top, most = dry_top(x, z) + rng.uniform(-0.004, 0.004), 0.004 if draw > 0.12 else 0.011
        lean = [2 * most * g / reach for g in lean]
        spare = HIGHEST - 0.001 - top - abs(lean[0]) * (x1 - x0) / 2 - abs(lean[1]) * (z1 - z0) / 2
        slabs.append(Slab((x0, z0, x1, z1), top + min(0.0, spare), lean, fate, near > -1.6, w > 0))

    def courses(x_from, z_from, x_to, z_to):
        z = z_from
        while z < z_to - 0.01:
            end = z + rng.uniform(1.15, 2.15)
            if z_to - end < 1.0:
                end = z_to
            x = x_from
            while x < x_to - 0.01:
                far = x + rng.uniform(1.35, 3.0) * (0.7 if x == x_from else 1.0)
                if x_to - far < 0.9:
                    far = x_to
                if rng.random() < 0.2 and end - z > 1.5:
                    cut = z + (end - z) * rng.uniform(0.38, 0.62)
                    lay(x, z, far, cut)
                    lay(x, cut, far, end)
                else:
                    lay(x, z, far, end)
                x = far
            z = end

    courses(-HALF_X - UNDER, 0.0, HALF_X + UNDER, HALF_Z + UNDER)
    courses(*ROOM)
    return slabs


def outlines(rng, slab):
    """The pieces a slab is in, each a ring of (x, z), and how much lower
    each lies: whole, cracked across, a corner gone, its edges chipped."""
    gap = 0.008
    x0, z0, x1, z1 = slab.rect
    x0, z0, x1, z1 = x0 + gap, z0 + gap, x1 - gap, z1 - gap
    if slab.fate < 0.15:
        a, c, kink, g = rng.uniform(0.28, 0.72), rng.uniform(0.28, 0.72), rng.uniform(-0.12, 0.12), 0.006
        # Across its length.
        turn = z1 - z0 > x1 - x0
        if turn:
            x0, z0, x1, z1 = z0, x0, z1, x1
        u, v = x0 + (x1 - x0) * a, x0 + (x1 - x0) * c
        m = ((u + v) / 2 + kink, (z0 + z1) / 2 + rng.uniform(-0.15, 0.15))
        pieces = [[(x0, z0), (u - g, z0), (m[0] - g, m[1]), (v - g, z1), (x0, z1)], [(u + g, z0), (x1, z0), (x1, z1), (v + g, z1), (m[0] + g, m[1])]]
        if turn:
            pieces = [[(z, x) for x, z in p] for p in pieces]
        return [(pieces[0], 0.0), (pieces[1], rng.uniform(0.002, 0.007))]
    ring = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    if slab.fate < 0.3:
        k, c, d = rng.randrange(4), rng.uniform(0.12, 0.4), rng.uniform(0.12, 0.4)
        p, before, after = ring[k], ring[k - 1], ring[(k + 1) % 4]
        toward = lambda q, by: tuple(a + (b - a) * by / math.dist(p, q) for a, b in zip(p, q))
        a, e = toward(before, c), toward(after, d)
        middle = tuple((s + t) / 2 + 0.25 * (o - (s + t) / 2) * rng.uniform(-1, 1) for s, t, o in zip(a, e, p))
        ring[k:k + 1] = [a, middle, e]
    elif slab.fate < 0.42:
        # A bite out of an edge or two.
        cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
        for k in sorted(rng.sample(range(4), rng.randrange(1, 3)), reverse=True):
            p, q = ring[k], ring[(k + 1) % 4]
            s, wide, bite = rng.uniform(0.25, 0.75), rng.uniform(0.06, 0.16), rng.uniform(0.02, 0.07)
            on = lambda t, b: tuple(a + (e - a) * t + (c - (a + e) / 2) * b / math.dist(((p[0] + q[0]) / 2, (p[1] + q[1]) / 2), (cx, cz))
                                    for a, e, c in zip(p, q, (cx, cz)))
            ring[k + 1:k + 1] = [on(s - wide, 0), on(s + wide * rng.uniform(-0.6, 0.6), bite), on(s + wide, 0)]
    return [(ring, 0.0)]


def cut(ring, at, way, gap):
    """A convex ring's two sides of a line, `gap` apart."""
    out = []
    for side in (1, -1):
        nx, nz = -way[1] * side, way[0] * side
        far = lambda p: (p[0] - at[0]) * nx + (p[1] - at[1]) * nz - gap / 2
        kept = []
        for p, q in zip(ring, ring[1:] + ring[:1]):
            a, c = far(p), far(q)
            if a >= 0:
                kept.append(p)
            if (a >= 0) != (c >= 0):
                t = a / (a - c)
                kept.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
        out.append(tidy(kept))
    return [k for k in map(blunted, out) if stout(k)]


def stout(ring):
    """Not a splinter: those have washed away."""
    if len(ring) < 3:
        return False
    round_it = sum(math.dist(p, q) for p, q in zip(ring, ring[1:] + ring[:1]))
    return abs(area_of(ring)) > max(0.06, 0.036 * round_it ** 2)


def blunted(ring):
    """Its points broken off: no corner sharper than about 55 degrees."""
    out = []
    for k, p in enumerate(ring):
        a, c = ring[k - 1], ring[(k + 1) % len(ring)]
        la, lc = math.dist(a, p), math.dist(c, p)
        if min(la, lc) > 0.01 and ((a[0] - p[0]) * (c[0] - p[0]) + (a[1] - p[1]) * (c[1] - p[1])) / (la * lc) > 0.57:
            back = min(0.16, la * 0.45, lc * 0.45)
            out += [(p[0] + (q[0] - p[0]) * back / l, p[1] + (q[1] - p[1]) * back / l) for q, l in ((a, la), (c, lc))]
        else:
            out.append(p)
    return tidy(out)


def tidy(ring):
    """Without corners a few centimetres from the last."""
    out = []
    for p in ring:
        if not out or math.dist(p, out[-1]) > 0.06:
            out.append(p)
    while len(out) > 1 and math.dist(out[0], out[-1]) <= 0.06:
        out.pop()
    return out


def area_of(ring):
    return sum(ring[i - 1][0] * ring[i][1] - ring[i][0] * ring[i - 1][1] for i in range(len(ring))) / 2


class Stone:
    """A piece of a slab as it lies: its ring of (x, z) and its plane."""

    def __init__(self, slab, own, ring, top, lean, middle, wet):
        self.slab, self.own, self.ring, self.top, self.lean, self.middle, self.wet = slab, own, ring, top, lean, middle, wet
        self.deep = slab.deep and not wet
        self.low = min(p[0] for p in ring), min(p[1] for p in ring)
        self.high = max(p[0] for p in ring), max(p[1] for p in ring)

    def height(self, x, z):
        return self.top + self.lean[0] * (x - self.middle[0]) + self.lean[1] * (z - self.middle[1])

    def under(self, xs, zs):
        """Which places are on it, or in the joint about it."""
        found = np.zeros(np.broadcast(xs, zs).shape, dtype=bool)
        for ox, oz in ((0, 0), (0.035, 0), (-0.035, 0), (0, 0.035), (0, -0.035)):
            x, z = xs + ox, zs + oz
            inside = np.zeros(found.shape, dtype=bool)
            for p, q in zip(self.ring, self.ring[1:] + self.ring[:1]):
                if p[1] != q[1]:
                    inside ^= ((p[1] > z) != (q[1] > z)) & (x < (q[0] - p[0]) * (z - p[1]) / (q[1] - p[1]) + p[0])
            found |= inside
        return found


def shards(rng, slab):
    """A slab that has broken: rings with how far each lies from level
    (its top, its lean) and whether it is drowned."""
    gap = 0.008
    x0, z0, x1, z1 = slab.rect
    ring = [(x0 + gap, z0 + gap), (x1 - gap, z0 + gap), (x1 - gap, z1 - gap), (x0 + gap, z1 - gap)]
    pieces = []
    if slab.breaks == "puddle":
        # Its middle has fallen in, more to one side; its rim is in pieces.
        cx, cz = x0 + (x1 - x0) * rng.uniform(0.35, 0.65), z0 + (z1 - z0) * rng.uniform(0.35, 0.65)
        n, first = 7, rng.uniform(0, 1)
        turns = [2 * math.pi * (k + first + rng.uniform(-0.25, 0.25)) / n for k in range(n)]
        lopsided = rng.uniform(0, 2 * math.pi)
        def out(a, share):
            dx, dz = math.cos(a), math.sin(a)
            far = min((x1 - gap - cx) / dx if dx > 0 else (x0 + gap - cx) / dx if dx < 0 else 9, (z1 - gap - cz) / dz if dz > 0 else (z0 + gap - cz) / dz if dz < 0 else 9)
            return cx + dx * far * share, cz + dz * far * share
        rims = [min(0.86, rng.uniform(0.42, 0.72) + 0.16 * math.cos(a - lopsided)) for a in turns]
        for k in range(n):
            a, c = turns[k], turns[(k + 1) % n] + (2 * math.pi if k == n - 1 else 0)
            corners = [q for q in ring if a < (math.atan2(q[1] - cz, q[0] - cx) - a) % (2 * math.pi) + a < c]
            corners.sort(key=lambda q: (math.atan2(q[1] - cz, q[0] - cx) - a) % (2 * math.pi))
            piece = tidy([out(a, rims[k]), out(a + 0.012, 1.0), *corners, out(c - 0.012, 1.0), out(c, rims[(k + 1) % n])])
            if len(piece) > 2 and abs(area_of(piece)) > 0.02 and rng.random() > 0.12:
                pieces.append(piece)
        return [(p, slab.top - rng.choice((0.0, 0.004, 0.012, 0.03)), rng.uniform(-0.02, 0.02), rng.uniform(-0.02, 0.02), False) for p in pieces]
    pieces = [ring]
    size = max(x1 - x0, z1 - z0)
    for _ in range(rng.choice((1, 1, 2, 2)) if size > 1.4 else rng.choice((1, 1, 2))):
        k = max(range(len(pieces)), key=lambda k: abs(area_of(pieces[k])))
        big = pieces.pop(k)
        mx, mz = (sum(p[a] for p in big) / len(big) for a in (0, 1))
        for _ in range(8):
            a = rng.uniform(0, math.pi)
            both = cut(big, (mx + rng.uniform(-0.2, 0.2), mz + rng.uniform(-0.2, 0.2)), (math.cos(a), math.sin(a)), rng.uniform(0.01, 0.045))
            if len(both) == 2:
                break
        else:
            both = [big]
        pieces += both
    laid = []
    for piece in pieces:
        mx, mz = (sum(p[a] for p in piece) / len(piece) for a in (0, 1))
        if rng.random() < 0.55:
            # A corner gone.
            k = rng.randrange(len(piece))
            p, a, c = piece[k], piece[k - 1], piece[(k + 1) % len(piece)]
            t, u = rng.uniform(0.2, 0.5), rng.uniform(0.2, 0.5)
            piece = piece[:k] + [(p[0] + (a[0] - p[0]) * t, p[1] + (a[1] - p[1]) * t), (p[0] + (c[0] - p[0]) * u, p[1] + (c[1] - p[1]) * u)] + piece[k + 1:]
            piece = tidy(piece)
        w = flooded(mx, mz) + rng.uniform(-0.35, 0.35)
        if w > 0.9 and rng.random() < 0.45:
            continue
        # Dry ones hold together; toward the water they turn, tip and sink.
        loose = max(0.0, min(1.0, (w + 0.7) / 0.9))
        turn, small = math.radians(rng.uniform(-9, 9)) * loose, 1.0 - 0.05 * loose
        c, q = math.cos(turn) * small, math.sin(turn) * small
        drift = rng.uniform(-0.04, 0.04) * loose, rng.uniform(-0.04, 0.04) * loose
        piece = [(mx + drift[0] + (x - mx) * c - (z - mz) * q, mz + drift[1] + (x - mx) * q + (z - mz) * c) for x, z in piece]
        if len(piece) < 3:
            continue
        reach = max(math.dist(p, (mx, mz)) for p in piece)
        tip = rng.uniform(0.3, 1.0) * (0.004 + 0.022 * loose) / reach
        way = rng.uniform(0, 2 * math.pi)
        if w > 0.75:
            top, tip, wet = rng.uniform(-0.106, -0.092), tip * 0.3, True
        else:
            top, wet = dry_top(mx, mz) - loose * rng.uniform(0.012, 0.052), False
        laid.append((piece, top, tip * math.cos(way), tip * math.sin(way), wet))
    return laid


def stones(slabs):
    """Every piece of the southern half's slabs."""
    rng, laid = random.Random(77), []
    for own, slab in enumerate(slabs):
        x0, z0, x1, z1 = slab.rect
        if slab.breaks is None:
            laid += [Stone(slab, own, ring, slab.top - lower, slab.lean, ((x0 + x1) / 2, (z0 + z1) / 2), slab.wet) for ring, lower in outlines(rng, slab)]
            continue
        for ring, top, a, c, wet in shards(rng, slab):
            middle = tuple(sum(p[k] for p in ring) / len(ring) for k in (0, 1))
            most = max(abs(a * (p[0] - middle[0]) + c * (p[1] - middle[1])) for p in ring)
            laid.append(Stone(slab, own, ring, min(top, HIGHEST - 0.001 - most), (a, c), middle, wet))
    for piece in laid:
        # Clear of the silt all over: level with it, the two would flicker.
        clear = max(net(*p) - piece.height(*p) for p in [*piece.ring, piece.middle, *(((p[0] + q[0]) / 2, (p[1] + q[1]) / 2) for p, q in zip(piece.ring, piece.ring[1:] + piece.ring[:1]))])
        piece.top += max(0.0, clear + 0.008)
    return laid


def stone(b, ring, height, deep, wet, turned):
    """A slab's piece: its top, the worn slope round it, and where it holds
    water in, its side down to the bed."""
    n = len(ring)
    area = sum(ring[i - 1][0] * ring[i][1] - ring[i][0] * ring[i - 1][1] for i in range(n))
    if area < 0:
        ring = ring[::-1]
    edge = 0.02
    inner = []
    for i, p in enumerate(ring):
        a, d = ring[i - 1], ring[(i + 1) % n]
        e = ((p[0] - a[0]), (p[1] - a[1]))
        f = ((d[0] - p[0]), (d[1] - p[1]))
        le, lf = math.hypot(*e), math.hypot(*f)
        # Inward of each side, the ring going round with its middle on the left.
        ne, nf = (-e[1] / le, e[0] / le), (-f[1] / lf, f[0] / lf)
        s = edge / max(0.4, 1 + ne[0] * nf[0] + ne[1] * nf[1])
        inner.append((p[0] + (ne[0] + nf[0]) * s, p[1] + (ne[1] + nf[1]) * s))
    s = -1 if turned else 1
    bm = b.bm
    b.count += 1
    at = lambda p, y: bm.verts.new((s * p[0], -s * p[1], y))
    # What is drowned shows its top alone.
    rings = [[at(p, height(*p)) for p in (ring if wet else inner)]]
    if deep and not wet:
        rings.append([at(p, height(*p) - 0.013) for p in ring])
        rings.append([at(p, BED - 0.03) for p in ring])
    elif not wet:
        rings.append([at(p, height(*p) - 0.065) for p in ring])
    faces = [bm.faces.new(rings[0])]
    for upper, lower in zip(rings, rings[1:]):
        faces += [bm.faces.new((upper[i], upper[(i + 1) % n], lower[(i + 1) % n], lower[i])) for i in range(n)]
    middle = [sum(p[k] for p in ring) / n * (s if k == 0 else -s) for k in (0, 1)]
    for k, face in enumerate(faces):
        face.normal_update()
        c = face.calc_center_median()
        out = face.normal.z if k == 0 or abs(face.normal.z) > 0.05 else face.normal.x * (c.x - middle[0]) + face.normal.y * (c.y - middle[1])
        if out < 0:
            face.normal_flip()
    b.tag(faces, STONE)


def silt(b, x0, z0, x1, z1, cell):
    nx, nz = math.ceil((x1 - x0) / cell), math.ceil((z1 - z0) / cell)
    b.count += 1
    points = [[b.bm.verts.new((x, -z, bed(x, z) if abs(z) < HALF_Z + UNDER else -0.052))
               for x in np.linspace(x0, x1, nx + 1)] for z in np.linspace(z0, z1, nz + 1)]
    faces = [b.bm.faces.new((points[j][i], points[j + 1][i], points[j + 1][i + 1], points[j][i + 1])) for j in range(nz) for i in range(nx)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
        face.smooth = True
    b.tag(faces, SILT)


# ------------------------------------------------------------- the table


def heights(laid):
    """The two planes of the table, from the stones as they are laid."""
    fine = 0.125
    xs = np.arange(-HALF_X, HALF_X + fine / 2, fine)
    zs = np.arange(-HALF_Z, HALF_Z + fine / 2, fine)
    raw = np.array([[bed(x, z) for x in xs] for z in zs])
    on_stone = np.zeros(raw.shape, dtype=bool)
    for piece in laid:
        for s in (1, -1):
            # The northern half is this one turned; along z = 0 they meet.
            i = np.flatnonzero((s * xs >= piece.low[0] - 0.04) & (s * xs <= piece.high[0] + 0.04))
            j = np.flatnonzero((s * zs >= piece.low[1] - 0.04) & (s * zs <= piece.high[1] + 0.04))
            if len(i) and len(j):
                x, z = s * xs[i][None, :], s * zs[j][:, None]
                on = piece.under(x, z)
                spot = np.ix_(j, i)
                raw[spot] = np.where(on, np.maximum(raw[spot], piece.height(x, z)), raw[spot])
                on_stone[spot] |= on & (not piece.wet)
    # Half a turn leaves it as it is, to the last bit.
    raw = np.maximum(raw, raw[::-1, ::-1])

    def spread(values, reach, how):
        padded = np.pad(values, reach, mode="edge")
        views = [padded[reach + dj:reach + dj + values.shape[0], reach + di:reach + di + values.shape[1]]
                 for dj in range(-reach, reach + 1) for di in range(-reach, reach + 1)]
        return how(np.stack(views), axis=0)

    # A sole meets the slabs about it, not one point of them.
    dry = raw > SURFACE - 0.004
    share = spread(dry.astype(float), 2, np.mean)
    level = np.where(dry, spread(np.where(dry, raw, 0.0), 2, np.mean) / np.maximum(share, 1e-6), raw)
    level = level[::2, ::2]
    table = level.copy()
    reach = 4
    padded = np.pad(level, reach, mode="constant", constant_values=-1.0)
    for dj in range(-reach, reach + 1):
        for di in range(-reach, reach + 1):
            moved = padded[reach + dj:reach + dj + level.shape[0], reach + di:reach + di + level.shape[1]]
            table = np.maximum(table, moved - STEEPEST * STEP * math.hypot(di, dj))
    table = np.clip(table, LOWEST, HIGHEST)
    depth = spread(np.maximum(SURFACE - raw, 0.0), 2, np.max)[::2, ::2]
    wet = raw < SURFACE
    off = (np.repeat(np.repeat(table, 2, 0), 2, 1)[:raw.shape[0], :raw.shape[1]] - raw)[on_stone & dry]
    print(f"FLOOR water covers {100 * wet.mean():.1f} % of it; a sole on dry stone is off by"
          f" {1000 * np.percentile(off, 1):.0f} to {1000 * np.percentile(off, 99):.0f} mm (98 in 100)")
    return np.round(table * 1000).astype(np.int8), np.round(np.minimum(depth, 0.25) * 1000).astype(np.uint8)


def foot(x, z):
    """Metres to the nearest wall, column or bell: what stands on the floor."""
    def hexagon(cx, cz, flat):
        # Corners east and west; `flat` from its middle to a side.
        dx, dz = abs(x - cx), abs(z - cz)
        return max(dz, 0.8660254 * dx + 0.5 * dz) - flat

    gate = -26 < math.copysign(1, z) * x < -16
    if abs(z) > HALF_Z:
        # In a start room.
        side = math.copysign(1, z) * x
        return min(side + 26, -16 - side, 43.0 - abs(z))
    return min(HALF_X - abs(x), HALF_Z - abs(z) if not gate else 9.0, hexagon(0, 0, 3.3),
               *(hexagon(cx, cz, 2.165) for cx, cz in COLUMNS))


def tone(x, y):
    """How light the floor is at a place (Blender x, y): dark where it is
    wet, under the walls and at the columns' feet."""
    z = -y
    w = flooded(x, z) if abs(z) < HALF_Z + UNDER else -9.0
    grain = 0.5 * noise(x * 0.9, z * 0.9, 6) + 0.5 * noise(x * 2.3, z * 2.3, 7)
    damp = max(0.0, min(1.0, (w + 1.7 + 0.8 * grain) / 1.3))
    light = 1.0 - 0.5 * damp + 0.1 * noise(x * 0.12, z * 0.12, 8)
    # Soft shade in the corner of floor and wall, in sun as in shadow.
    out = max(0.0, min(1.0, foot(x, z) / 1.7))
    return 0.92 * light * (0.4 + 0.6 * (1.0 - (1.0 - out) ** 2.2))


def shaded_cells(b):
    """Cuts the slabs near what stands on the floor finer, for the shade in
    their corners' colours to be soft."""
    bm = b.bm
    near = lambda f: f.material_index == STONE and f.normal.z > 0.9 and foot(f.calc_center_median().x, -f.calc_center_median().y) < 1.4
    for axis, most in ((0, HALF_X), (1, 43.6)):
        for k in range(-round(most), round(most) + 1):
            at = k + 0.013
            faces = [f for f in bm.faces if near(f) and min(v.co[axis] for v in f.verts) < at - 0.2 and max(v.co[axis] for v in f.verts) > at + 0.2]
            if not faces:
                continue
            point, way = Vector((0, 0, 0)), Vector((0, 0, 0))
            point[axis], way[axis] = at, 1.0
            geom = list({e for f in faces for e in f.edges} | {v for f in faces for v in f.verts} | set(faces))
            bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-4, plane_co=point, plane_no=way)
    bm.normal_update()


def dress(obj, rows):
    """Each slab wears one painted slab, turned or mirrored, of those nearest
    its own shape; and is a little lighter or darker than the next."""
    mesh = obj.data
    uv, colours = mesh.uv_layers["UVMap"], mesh.color_attributes["Col"]
    blocks = mesh.attributes["block"].data
    chosen, inset = {}, 5
    for poly in mesh.polygons:
        if poly.material_index != STONE or poly.normal.z < 0.3:
            continue
        rect, own = WORN[blocks[poly.index].value]
        x0, z0, x1, z1 = rect
        if own not in chosen:
            rng = random.Random(own * 7919 + 5)
            w, h = x1 - x0, z1 - z0
            fits = []
            for piece in PAINTED:
                a, c = ((piece[2] - piece[0]) * 5 / PICTURE, (piece[3] - piece[1]) * 5 / PICTURE)
                for turned in (False, True):
                    su, sv = (w / c, h / a) if turned else (w / a, h / c)
                    fits.append((abs(math.log(su / sv)) + 0.6 * abs(math.log(su * sv) / 2), piece, turned))
            fits.sort(key=lambda f: f[0])
            fits = [f for f in fits if f[0] < fits[0][0] + 0.3][:7]
            _, piece, turned = rng.choice(fits)
            chosen[own] = piece, turned, rng.random() < 0.5, rng.random() < 0.5, rng.uniform(0.78, 1.0)
        (l, t, r, d), turned, flip_u, flip_v, shade = chosen[own]
        for li in poly.loop_indices:
            co = mesh.vertices[mesh.loops[li].vertex_index].co
            u, v = (co.x - x0) / (x1 - x0), (-co.y - z0) / (z1 - z0)
            if turned:
                u, v = v, u
            u, v = 1 - u if flip_u else u, 1 - v if flip_v else v
            uv.data[li].uv = ((l + inset + (r - l - 2 * inset) * u) / PICTURE, 1 - (t + inset + (d - t - 2 * inset) * v) / PICTURE)
            c = colours.data[li].color
            colours.data[li].color = (c[0] * shade, c[1] * shade, c[2] * shade, 1.0)


def floor():
    LAID[:] = stones(laid())
    planes = heights(LAID)
    HEIGHTS.write_bytes(b"".join(p.tobytes() for p in planes))
    b = hub.Builder()
    WORN.clear()
    for turned in (False, True):
        for piece in LAID:
            x0, z0, x1, z1 = piece.slab.rect
            WORN[b.count + 1] = (-x1, -z1, -x0, -z0) if turned else piece.slab.rect, 2 * piece.own + turned
            stone(b, piece.ring, piece.height, piece.deep, piece.wet, turned)
    silt(b, -HALF_X - UNDER, -HALF_Z - UNDER, HALF_X + UNDER, HALF_Z + UNDER, CELL)
    x0, z0, x1, z1 = ROOM
    silt(b, x0, z0, x1, z1, 4.0)
    silt(b, -x1, -z1, -x0, -z0, 4.0)
    shaded_cells(b)
    return b, [], 0.0, {}


def contact(points):
    """How open the sky is over places (x, z) of the floor, 0 to 1, with the
    columns, the bell and the walls standing on it and what is over two
    metres off let go: the hub's own bake would lay its ground over the
    sunken floor. Each of 48 ways round is shut from the foot of what it
    meets up to that thing's top."""
    x, z = points[..., 0], points[..., 1]
    shut = np.zeros(x.shape)
    ways = 48
    for k in range(ways):
        a = 2 * math.pi * (k + 0.5) / ways
        gx, gz = math.cos(a), math.sin(a)
        room = np.abs(z) > HALF_Z
        # Out to the walls; a gate's way runs on into its room.
        side = np.sign(z) * x
        wide = np.where(gx > 0, HALF_X - x, HALF_X + x) / max(abs(gx), 1e-6)
        deep = np.where(gz > 0, HALF_Z - z, HALF_Z + z) / max(abs(gz), 1e-6)
        across = side + np.sign(z) * gx * deep
        through = (across > -26) & (across < -16) & (np.sign(z) == math.copysign(1, gz))
        met = np.minimum(np.maximum(wide, 0), np.where(through, 99.0, np.maximum(deep, 0)))
        way = np.sign(z) * gx
        jamb = np.where(way > 0, -16 - side, side + 26) / max(abs(gx), 1e-6)
        back = (43.0 - np.abs(z)) / max(abs(gz), 1e-6)
        met = np.where(room, np.minimum(np.maximum(jamb, 0), np.where(np.sign(z) == math.copysign(1, gz), np.maximum(back, 0), 99.0)), met)
        high = np.full(x.shape, 9.0)
        for cx, cz, flat, top in [(cx, cz, 2.165, 36.0) for cx, cz in COLUMNS] + [(0.0, 0.0, 3.3, 6.0)]:
            enter, leave = np.full(x.shape, -1e4), np.full(x.shape, 1e4)
            for nx, nz in ((0.0, 1.0), (0.8660254, 0.5), (0.8660254, -0.5)):
                rate = gx * nx + gz * nz
                rate = math.copysign(max(abs(rate), 1e-6), rate)
                middle = ((cx - x) * nx + (cz - z) * nz) / rate
                enter, leave = np.maximum(enter, middle - flat / abs(rate)), np.minimum(leave, middle + flat / abs(rate))
            hit = (enter < leave) & (leave > 0) & (np.maximum(enter, 0) < met)
            met, high = np.where(hit, np.maximum(enter, 0), met), np.where(hit, top, high)
        shut += high ** 2 / (high ** 2 + met ** 2) * np.exp(-((met / 1.5) ** 1.3))
    return np.clip(1.0 - 1.35 * shut / ways, 0.12, 1.0)


# How the loose weed lies: a hair over the stone or silt under it.
WEED_LIFT = 0.006


def weed():
    """Loose weed, roots and leaves: washed up in a line along the shores,
    thick in the pools' outer corners and at the feet of walls, a leaf here
    and there in the open where it is fought over. Laid out on the southern
    half and turned for the northern."""
    pieces = hub.LIBRARY_SETS["weed"]["pieces"]
    kinds = {}
    for name in sorted(pieces):
        kinds.setdefault(name.split("-")[0], []).append(name)
    rng = random.Random(4127)
    placed, spots = [], []
    tries = 0
    while len(spots) < 180 and tries < 60000:
        tries += 1
        x, z = rng.uniform(-HALF_X + 0.4, HALF_X - 0.4), rng.uniform(0.3, HALF_Z - 0.4)
        w, near = flooded(x, z), foot(x, z)
        if near < 0.3 or (z > 24 and -27 < x < -15):
            continue
        corner = z > 20 and abs(x) > 33
        likely = 0.012
        if -0.9 < w < 0.25:
            likely = 0.8 if corner else 0.3
        elif corner and w > 0:
            likely = 0.3 if near < 2.0 else 0.06
        elif near < 0.9:
            likely = 0.12
        # In drifts, bare between.
        likely *= max(0.0, 0.5 + 1.3 * noise(x * 0.3, z * 0.3, 9))
        if rng.random() > likely or any(math.dist((x, z), o) < 0.35 for o in spots):
            continue
        spots.append((x, z))
        kind = rng.choices(("leaf", "strand", "root", "moss"), (5, 4, 3, 2) if likely > 0.03 else (8, 1, 1, 0))[0]
        name, turn = rng.choice(kinds[kind]), rng.uniform(0, 2 * math.pi)
        x0, y0, x1, y1 = pieces[name]["rect"]
        long = rng.uniform(0.2, 0.4) * (1.25 if corner else 1.0)
        size = [long * side / max(x1 - x0, y1 - y0) for side in (x1 - x0, y1 - y0)]
        for half_turn in (0.0, math.pi):
            s = -1 if half_turn else 1
            a = turn + half_turn
            right, up = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            placed.append((name, Vector((s * x, -s * z, 0)), Vector((0, 0, 1)), right, up, *size))
    return placed


LAID = []


def lies(x, y):
    """How high a piece of weed lies at a place (Blender x, y)."""
    x, z = half(x, -y)
    top = bed(x, z)
    for piece in LAID:
        if piece.low[0] - 0.04 < x < piece.high[0] + 0.04 and piece.low[1] - 0.04 < z < piece.high[1] + 0.04 and piece.under(np.array(x), np.array(z)):
            top = max(top, piece.height(x, z))
    return top + WEED_LIFT


def finish():
    """After the bake: the floor's occlusion is one picture seen from above,
    `contact`, in place of the bake's. Returns the loose weed, for the hub's
    `decal_layer`."""
    wide, deep = HALF_X + UNDER, 43.7
    for image in bpy.data.images:
        if image.name.endswith("-occlusion"):
            w, h = image.size
            x = ((np.arange(w) + 0.5) / w * 2 - 1) * wide
            # Its rows run from the foot, which is south.
            z = (1 - (np.arange(h) + 0.5) / h * 2) * deep
            open_sky = contact(np.stack(np.meshgrid(x, z), axis=-1))
            pixels = np.repeat(open_sky[..., None], 4, axis=2).astype(np.float32)
            pixels[..., 3] = 1.0
            image.pixels.foreach_set(pixels.ravel())
            image.pack()
    for mesh in bpy.data.meshes:
        if "AO" in mesh.uv_layers and "block" in mesh.attributes:
            layer = mesh.uv_layers["AO"].data
            for loop in mesh.loops:
                co = mesh.vertices[loop.vertex_index].co
                layer[loop.index].uv = (0.5 + 0.5 * co.x / wide, 0.5 + 0.5 * co.y / deep)
    return [("weed", weed())]


PARTS = {
    "floor": {
        "design": floor,
        "palette": "drowned-floor",
        "sets": {"floor": "drowned-floor", "cloth": "yard-ground"},
        "wear": tone,
        "after": dress,
        "occlusion_size": 1024,
        "scatter": finish,
        "drape": lies,
    },
}
