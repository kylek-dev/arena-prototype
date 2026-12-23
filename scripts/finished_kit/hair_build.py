"""Builds the female's hair pieces (ADR 0182) from the busts in the art workspace, for hair_edges.py to install.

    ../with-lock.sh --mem 8G --timeout 1800 -- ~/dev/warrior/.venv/bin/python hair_build.py [Braid Bob ...] [--to DIR]

Every style is a function below that returns its dense surface and says how its edge runs (hair_rim.py); the rest is the
same for all: reduced in Blender, its edge finished, unwrapped and given its normal map (hair_low.py), its paint moved
across and made grey. -> DIR/<Style>.npz (V, N, F, UV, the painted hairline, weights' kind), <Style>.png, <Style>_n.png.
DIR is $PITBORN_ART/hair-work/pieces. The kit is only read, for her head."""
import os
import subprocess
import sys

import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.spatial import cKDTree

import igl
from bodies import ART
from hair_rim import (HIGH, PX, ROUND, WIDE, ZTOP, Bust, Head, by_ear, compact, cut, finish, look, outer, outline, parts_of, plane, smooth, space, strip,
                      take)

HERE = os.path.dirname(os.path.abspath(__file__))
KIT = os.path.join(HERE, '../../assets/characters/kits/meshy-human-female/meshy-human-female.glb')
BLENDER = os.environ.get('BLENDER', os.path.expanduser('~/dev/blender-5.3/blender'))
WORK = ART + '/hair-work/work/'
FULL = lambda p: np.kron(p, np.ones((5, 5)))              # Head.picture at the size of the others
GREY = np.array([.78, .78, .76])                      # hairAtlas in web/src/domain/appearance.ts
RAW = ART + '/human-female-hair/'
BUDGET = 8000


def bust(name):
    return Bust(RAW + f'build/work/{name}_fit.npz', RAW + f'{name}/2026-12-17_model_a_base_color.png')


def old_cut(name):
    return np.load(RAW + f'build/work/{name}_dense.npz')


def between(uz, a, b, soft=.4):
    """1 where the distance round the head lies between a and b (cm)."""
    u = uz[:, 0] * 100
    return smooth(u, a - soft, a + soft) * (1 - smooth(u, b - soft, b + soft))


def soften(b, rounds):
    """A bust's hair paint, evened over its surface."""
    h, F = b.hair.copy(), b.F
    n = np.maximum(np.bincount(F.ravel(), minlength=len(h)), 1)
    for _ in range(rounds):
        h = np.bincount(F.ravel(), np.repeat(h[F].mean(1), 3), len(h)) / n
    return h


class Style:
    res, tris, hang, layer = 1024, 6300, None, 0
    width = 8.0
    free = None

    def slick(self, uz):
        return np.ones(len(uz))

    def drawn(self, uz):
        return self.slick(uz)

    def tail(self, V):
        """The corners of a hanging braid."""
        return np.zeros(len(V), bool)

    def two(self, b, locks, combed, **how):
        """The outline: close to the paint round free locks, a long even line where the hair is combed flat."""
        f, dep = outline(b, soft=locks, **how)
        g, _ = outline(b, soft=combed, **how)
        w = self.slick(places()).reshape(f.shape)
        return f * (1 - w) + g * w, dep


def standing(head, b, gap=7):
    """Millimetres (over 0) for what stands well off her face, forehead and temples: that is hair whatever its paint
    says (the shade in a fold reads as skin, and a slit would be cut into the lock)."""
    uz, rad = plane(b.V)
    u, z = uz[:, 0] * 100, b.V[:, 2]
    there = (u > -11.6) & (u < 10) & (z > 1.60) & (z < 1.765) & ((np.abs(u) > 3.4) | (z > 1.660))
    off = np.full(len(u), -9.)
    off[there] = (rad[there] - np.nan_to_num(head.radius(uz[there]), nan=1)) * 1000 - gap
    return off


def fringe(head, b, dep, left, right, low, high):
    """`keep` for take(): what stands off the face is hair, and in a window of the plane the locks, which are closed
    bodies in the bust, are taken whole down to the skin."""
    off = standing(head, b, 3)
    uz, _ = plane(b.V)
    u, z = uz[:, 0] * 100, b.V[:, 2]
    keep = np.where((off > 0) & (u < right), 6, np.nan)
    there = (u > left) & (u < right) & (z > low) & (z < high) & (off > -8)
    keep[there] = np.clip((off[there] + 1.8) * 2, -5, 6)
    keep[there & (soften(b, 4) < .6) & (plane(b.V)[1] > look(dep, uz) - .001) & (off < 1)] = -5   # her forehead itself
    as_hair(b, there & (keep > 0))
    return keep


def as_hair(b, lock):
    """Vertices of a lock that was painted as light as skin: they count as hair, in the hair's own tones."""
    from kitlib import raster
    F = lock[b.F].all(1)
    m = ndimage.binary_dilation(raster(b.CUV[F], b.tex.shape[0])[0] >= 0, iterations=2)
    lum = b.tex[m] @ np.array([.2126, .7152, .0722])
    tone = np.where(lum < .28, lum, .28 + (lum - .28) * .35)
    b.tex = b.tex.copy()
    b.tex[m] *= (tone / np.maximum(lum, 1e-3))[:, None]
    b.hair = np.where(lock, 1, b.hair)


def places():
    """The plane's coordinates of every pixel of its picture."""
    x, y = np.meshgrid(np.arange(WIDE), np.arange(HIGH))
    return np.stack([((x + .5) / WIDE - .5) * 2 * np.pi * ROUND, ZTOP - (y + .5) * PX], -1).reshape(-1, 2)


class Braid(Style):
    res, tris, hang = 2048, 6700, dict(blend=.04, back=True)

    def dense(self, head):
        b = bust('braid')
        self.field, dep = outline(b, soft=3.2, erase=[[(-24.6, 1.45), (-24.6, 1.594), (24.6, 1.594), (24.6, 1.45)]],
                                  paint=[[(-25, 1.594), (-21, 1.594), (-21, 1.75), (-25, 1.75)], [(25, 1.594), (21, 1.594), (21, 1.75), (25, 1.75)]])
        old = old_cut('braid')
        tail = old['V'][old['hang']]
        keep = (cKDTree(tail).query(b.V)[0] < .0008) & (b.V[:, 2] < 1.66)
        uz, rad = plane(b.V)
        round_back = (np.abs(uz[:, 0]) > .2) & (b.V[:, 2] < 1.66) & (b.V[:, 2] > 1.5)
        off = np.zeros(len(b.V), bool)
        off[round_back] = rad[round_back] > np.nan_to_num(head.radius(uz[round_back]), nan=1) + .006
        keep |= off & (b.hair > .1) & (b.V[:, 1] > .075)
        # the scraps of the bust's back under the braid (braid.py)
        from braid import CUT
        y = np.interp(b.V[:, 2], CUT[:, 0], CUT[:, 1])
        keep &= ~((b.V[:, 2] > 1.385) & (b.V[:, 2] < 1.495) & (-b.V[:, 1] > y))
        self.braid = b.V[keep], b.V[~keep & (b.hair > .1)]                    # and the hair combed to the head
        return take(head, b, self.field, dep, self.slick, keep=np.where(keep, 5, np.nan))

    def tail(self, V):
        near = cKDTree(self.braid[0]).query(V)[0] < cKDTree(self.braid[1]).query(V)[0]
        return near & (np.abs(V[:, 0]) < .036) | (V[:, 2] < 1.585)


class Pixie(Style):
    tris = 6500

    def slick(self, uz):
        return 1 - between(uz, -10.2, 8.8)

    def dense(self, head):
        b = bust('pixie')
        self.field, dep = self.two(b, 1.2, 2.6, erase=[[(-10.7, 1.645), (-8.4, 1.645), (-7.4, 1.682), (-9.2, 1.679), (-10.2, 1.672)]])
        keep = fringe(head, b, dep, -10, 6, 1.650, 1.715)
        return take(head, b, self.field, dep, self.slick, width=6, keep=keep)


class Bun(Style):
    tris, layer = 6300, 1

    def slick(self, uz):
        return 1 - between(uz, -12.9, 11.2)

    def dense(self, head):
        b = bust('bun')
        self.field, dep = self.two(b, 1.4, 4.0, erase=[[(-5, 1.655), (-1, 1.655), (-1, 1.690), (-2.6, 1.6865), (-5, 1.679)],
                                                       [(10.6, 1.630), (13.2, 1.630), (13.2, 1.664), (10.6, 1.664)]])
        keep = fringe(head, b, dep, -5, 3.4, 1.668, 1.726)
        uz, _ = plane(b.V)                                                    # without the stump of a lock below the fringe
        u, z = uz[:, 0] * 100, b.V[:, 2]
        fold = np.interp(z, [1.685, 1.695, 1.705, 1.715, 1.7215, 1.729], [-2.0, -.65, .45, 1.6, 2.4, 3.3])
        stump = (u > -3) & (u < 4) & (z > 1.668) & (z < 1.729)
        keep[stump] = np.fmin(keep[stump], np.clip((fold - u)[stump] * 8, -5, 6))
        return take(head, b, self.field, dep, self.slick, keep=keep)


class Bob(Style):
    res, tris, hang, layer = 2048, 6500, dict(blend=.04, tube=False), 1
    width, behind = 5.0, .176                                                 # her left ear is in front of the lining

    def slick(self, uz):
        return between(uz, 4.0, 12.9)

    def dense(self, head):
        b = bust('bob')
        self.field, dep = outline(b, soft=1.4, erase=[[(-4.6, 1.64), (-1, 1.64), (-1, 1.70), (-4.6, 1.70)]])
        uz, _ = plane(b.V)
        u, z = uz[:, 0] * 100, b.V[:, 2]
        hangs = ~((u > -5.2) & (u < 12.9)) & (z < 1.75) | (z < 1.62)          # round the face and neck: by its own paint
        clothes = cKDTree(old_cut('bob')['V']).query(b.V)[0] > .004
        keep = np.where(hangs, np.where(clothes & (z < 1.57), -3, soften(b, 6) * 8 - 4), np.nan)
        off = np.where(u < -3.2, standing(head, b), -9)
        keep = np.where(off > 0, np.fmax(keep, np.minimum(off * 2, 5)), keep)
        V, F, CUV = take(head, b, self.field, dep, self.slick, width=self.width, keep=keep)
        return join((V, F, (b, CUV)), self.lining(head, dep))

    def lining(self, head, dep, n=120, m=50):
        """A dark sheet close behind the hanging locks, so nothing shows between them."""
        half = np.pi * ROUND
        u, z = np.meshgrid(np.linspace(self.behind, 2 * half - .092, n), np.linspace(1.573, 1.735, m), indexing='ij')
        u, z = u.ravel(), z.ravel()
        uz = np.stack([np.where(u > half, u - 2 * half, u), z], 1)
        low = ndimage.minimum_filter(dep, 25)
        r = np.maximum(look(ndimage.gaussian_filter(np.pad(low, ((0, 0), (200, 200)), 'wrap'), 15)[:, 200:-200], uz) - .006,
                       np.nan_to_num(head.radius(uz)) + .003)
        return grid(space(uz, r), n, m, space(uz, r * 0), .17, around=False)

    def drawn(self, uz):
        return between(uz, -3.4, 12.9) * (uz[:, 1] > 1.605)


def braid_cap(head, st):
    """The braid's swept-back hair without the braid: what lay beside it is drawn over the bare strip to the middle."""
    b = bust('braid')
    st.field, dep = outline(b, soft=3.2, erase=[[(-24.6, 1.45), (-24.6, 1.594), (24.6, 1.594), (24.6, 1.45)]],
                            paint=[[(-25, 1.597), (-21, 1.597), (-21, 1.75), (-25, 1.75)], [(25, 1.597), (21, 1.597), (21, 1.75), (25, 1.75)]])
    uz, rad = plane(b.V)
    low = b.V[:, 2] < 1.742
    tail = low & (np.abs(uz[:, 0]) > .2235)
    ok = ~tail[b.F].any(1)
    b.F, b.CUV = b.F[ok], b.CUV[ok]
    side, u = np.sign(uz[:, 0]), np.abs(uz[:, 0])
    s = 1 - smooth(b.V[:, 2], 1.738, 1.757)
    half = np.pi * ROUND
    grow = (half - .17) / (.2175 - .17)
    u = np.where(u > .17, .17 + (u - .17) * (1 + (grow - 1) * s), u)
    ok = (np.ptp(uz[b.F][:, :, 0], 1) < .2) | (b.V[b.F][:, :, 2].min(1) > 1.756)   # no triangle across the seam of the plane
    b.F, b.CUV = b.F[ok], b.CUV[ok]
    _, _, _, *kept = cut(b.V, b.F, b.CUV, half - u + 1e-5, u, side, s, rad, b.V[:, 2], b.hair)
    _, b.F, b.CUV = cut(b.V, b.F, b.CUV, half - u + 1e-5)
    u, side, s, rad, z, b.hair = kept
    uz = np.stack([side * np.minimum(u, half - 1e-6), z], 1)
    mid = smooth(u, half - .012, half) * s                                    # a shallow furrow where the sides meet
    b.V = space(uz, rad - .0015 * mid)
    _, dep = outer(b.V, b.F, b.hair)
    V, F, CUV = take(head, b, st.field, dep, st.slick)
    return V, F, (b, CUV)


def along(points, n=400):
    """A smooth curve through points at even steps: positions, directions, distance."""
    from scipy.interpolate import CubicSpline
    p = np.array(points, float)
    t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    q = CubicSpline(t, p)(np.linspace(0, t[-1], 4000))
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
    g = np.linspace(0, s[-1], n)
    q = np.stack([np.interp(g, s, q[:, k]) for k in range(3)], 1)
    d = np.gradient(q, axis=0)
    return q, d / np.linalg.norm(d, axis=1, keepdims=True), g


def on(table, g, s):
    return np.stack([np.interp(s, g, table[:, k]) for k in range(table.shape[1])], 1)


def join(*pieces):
    """Dense surfaces, each (V, F, (bust, corner uvs)), as one."""
    at = np.cumsum([0] + [len(p[0]) for p in pieces])
    first = np.cumsum([0] + [len(p[1]) for p in pieces])
    return (np.concatenate([p[0] for p in pieces]), np.concatenate([p[1] + a for p, a in zip(pieces, at)]),
            [(p[2][0], f, p[2][1]) for p, f in zip(pieces, first)])


class Drawn:
    """Paint for a surface made here: luminance at the corners, in place of a bust's picture."""
    cut = 9.0

    def sample(self, uv):
        return np.repeat(uv[:, :1], 3, 1)


def grid(V, n, m, inside, lum, around=True):
    """A plain sheet over n by m points in one tone, facing away from `inside`; `around` closes it."""
    i = np.arange(n * m).reshape(n, m)
    A, B = (i, np.roll(i, -1, 0)) if around else (i[:-1], i[1:])
    F = np.concatenate([np.stack([A[:, :-1], B[:, :-1], B[:, 1:]], -1).reshape(-1, 3), np.stack([A[:, :-1], B[:, 1:], A[:, 1:]], -1).reshape(-1, 3)])
    T = V[F]
    if (np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]) * (T.mean(1) - inside[F].mean(1))).sum() < 0:
        F = F[:, ::-1]
    return V, F, (Drawn(), np.full((len(F), 3, 2), lum))


class Ponytail(Style):
    """The braid's swept-back hair, gathered high, and the bob's locks drawn out into a tail."""
    hang, tris = dict(blend=.05, tube=True, back=True), 6600
    path = [(0, .088, 1.735), (0, .110, 1.746), (0, .134, 1.750), (0, .156, 1.732), (0, .169, 1.685), (0, .172, 1.62),
            (0, .172, 1.54), (0, .175, 1.46), (0, .180, 1.38), (0, .181, 1.33)]

    def dense(self, head):
        cap = braid_cap(head, self)
        b = bust('bob')
        _, dep = outer(b.V, b.F, b.hair)
        even = ndimage.gaussian_filter(np.pad(dep, ((0, 0), (200, 200)), 'wrap'), 34)[:, 200:-200]
        uz, rad = plane(b.V)
        u, z = uz[:, 0], b.V[:, 2]
        first, last, wide = 1.752, 1.546, .122
        keep = (np.abs(u) > wide) & (z < first) & (z > last - .012) & (rad > look(dep, uz) - .014)
        F = b.F[keep[b.F].all(1) & (np.ptp(u[b.F], 1) < .1)]
        F = np.concatenate([F, b.F[keep[b.F].all(1) & (np.ptp(u[b.F], 1) >= .1)]])
        half = np.pi * ROUND
        turn = np.pi * np.sign(u) * (half - np.abs(u)) / (half - wide) * 1.06    # 0 at the outside of the tail
        q, d, g = along(self.path)
        s = np.clip((first - z) / (first - last), 0, 1.06)
        r = np.interp(s, [0, .05, .16, .35, .6, .8, .92, 1.0, 1.06], [.0200, .0138, .024, .0325, .034, .028, .018, .009, .006])
        r = r + np.clip(rad - look(even, uz), -.007, .007) * smooth(s, .02, .2) * .8
        r = r * (1 - .28 * smooth(np.abs(turn), .75 * np.pi, 1.06 * np.pi))       # the edges tuck in where they meet
        c, t = on(q, g, s * g[-1]), on(d, g, s * g[-1])
        n = np.stack([np.zeros(len(t)), -t[:, 2], t[:, 1]], 1)
        wave = .010 * np.sin(s * 7.5) * smooth(s, .2, .6)
        V = c + n * (np.cos(turn) * r * .86)[:, None] + np.array([1., 0, 0]) * (np.sin(turn) * r * 1.08 + wave)[:, None]
        CUV = np.concatenate([b.CUV[keep[b.F].all(1) & (np.ptp(u[b.F], 1) < .1)], b.CUV[keep[b.F].all(1) & (np.ptp(u[b.F], 1) >= .1)]])
        lab = parts_of(F, len(V))
        ok = np.bincount(lab)[lab] > .01 * len(F)
        F, CUV = F[ok], CUV[ok]
        V, F = compact(V, F)
        T = V[F]
        if (np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]) * (T.mean(1) - on(q, g, np.interp(T.mean(1)[:, 2], [1.36, 1.7], [g[-1], g[-1] * .25])))).sum() < 0:
            F, CUV = F[:, ::-1], CUV[:, ::-1]
        # a dark core, so no light shows between the locks
        a, e = np.meshgrid(np.linspace(0, 2 * np.pi, 48, endpoint=False), np.linspace(.03, .93, 60), indexing='ij')
        r = np.interp(e, [0, .05, .16, .35, .6, .8, .93], [.014, .009, .016, .0235, .025, .018, .008])
        c, t = on(q, g, e.ravel() * g[-1]), on(d, g, e.ravel() * g[-1])
        n = np.stack([np.zeros(len(t)), -t[:, 2], t[:, 1]], 1)
        core = grid(c + n * (np.cos(a) * r).reshape(-1, 1) * .86 + np.array([1., 0, 0]) * (np.sin(a) * r).reshape(-1, 1) * 1.08, 48, 60, c, .16)
        return join(cap, (V, F, (b, CUV)), core, self.tie(q, d, g))

    @staticmethod
    def tie(q, d, g, at=.025, big=.0135, small=.0062):
        """A lock wound round the root of the tail."""
        n, m = 260, 40
        a, e = np.meshgrid(np.linspace(0, 2 * np.pi, n, endpoint=False), np.linspace(0, 2 * np.pi, m, endpoint=False), indexing='ij')
        rng = np.random.default_rng(3)
        ph = rng.uniform(0, 6.3, 5)
        fold = sum(np.sin(k * e + a * j + p) / k ** .5 for k, j, p in zip((3, 5, 8, 11, 15), (1, -1, 1, 0, 1), ph)) / 2.4
        r = small + .0007 * fold
        c, t = on(q, g, np.array([at]))[0], on(d, g, np.array([at]))[0]
        nn = np.array([0, -t[2], t[1]])
        out = np.cos(a)[..., None] * nn + np.sin(a)[..., None] * np.array([1., 0, 0])
        V = (c + out * (big + r * np.cos(e))[..., None] + t * (1.5 * r * np.sin(e))[..., None]).reshape(-1, 3)
        i = np.arange(n * m).reshape(n, m)
        A, B, C, D = i, np.roll(i, -1, 0), np.roll(np.roll(i, -1, 0), -1, 1), np.roll(i, -1, 1)
        F = np.concatenate([np.stack([A, B, C], -1).reshape(-1, 3), np.stack([A, C, D], -1).reshape(-1, 3)])
        T = V[F]
        mid = c + out.reshape(-1, 3)[F].mean(1) * big
        if (np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]) * (T.mean(1) - mid)).sum() < 0:
            F = F[:, ::-1]
        lum = np.clip(.21 + .07 * fold, .08, .4).ravel()
        return V, F, (Drawn(), np.repeat(lum[F][..., None], 2, 2))


class Crown(Style):
    """The braid laid round the head over its own swept-back hair."""
    tris = 6700

    def dense(self, head):
        cap = braid_cap(head, self)
        b = bust('braid')
        V, z = b.V, b.V[:, 2]
        lo, hi = 1.365, 1.690
        uz, rad = plane(V)
        off = rad - np.nan_to_num(head.radius(np.stack([uz[:, 0], np.maximum(z, 1.6)], 1)), nan=1)
        floor = np.interp(z, [1.36, 1.44, 1.5, 1.56, 1.6], [.124, .127, .119, .110, .10])
        keep = (np.abs(V[:, 0]) < .036) & (z > lo - .004) & (z < hi + .004) & (V[:, 1] > floor) & ((z < 1.585) | (off > .007) & (np.abs(V[:, 0]) < .030))
        F, CUV = b.F[keep[b.F].all(1)], b.CUV[keep[b.F].all(1)]
        V, F, CUV = cut(V, F, CUV, np.minimum(z - lo, hi - z))
        lab = parts_of(F, len(V))
        ok = np.bincount(lab)[lab] > .05 * len(F)
        V, F = compact(V, F[ok])
        CUV = CUV[ok]
        zs = np.arange(lo, hi + .001, .004)
        band = [V[np.abs(V[:, 2] - k) < .014] for k in zs]
        mid = np.array([[(p[:, 0].min() + p[:, 0].max()) / 2, np.quantile(p[:, 1], .995)] for p in band])   # middle, outside
        mid = ndimage.gaussian_filter1d(mid, 3, axis=0, mode='nearest')
        off = V[:, :2] - np.stack([np.interp(V[:, 2], zs, mid[:, k]) for k in (0, 1)], 1)
        s = (V[:, 2] - lo) / (hi - lo)
        # the ring: where a tilted plane meets the head
        front, back = np.array([0, -.036, 1.770]), np.array([0, .113, 1.706])
        o, f = (front + back) / 2, (front - back) / np.linalg.norm(front - back)
        o = o - [0, 0, .004]
        a = np.linspace(0, 2 * np.pi, 361)
        ray = np.cos(a)[:, None] * f + np.sin(a)[:, None] * np.array([1., 0, 0])
        r = np.full(len(a), .02)
        for _ in range(60):
            sd = igl.signed_distance(o + ray * r[:, None], *head.skull[:2])[0]
            r += np.abs(sd) * .9
        ring = o + ray * ndimage.gaussian_filter1d(r[:-1], 6, mode='wrap')[np.r_[0:360, 0]][:, None]
        g = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))]
        out = head.nearest(ring)[3]
        out = ndimage.gaussian_filter1d(out[:-1], 10, axis=0, mode='wrap')[np.r_[0:360, 0]]
        d = np.gradient(ring, axis=0)
        d[0] = d[-1] = (ring[1] - ring[-2]) / 2
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        out -= (out * d).sum(1, keepdims=True) * d
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        across = np.cross(d, out)
        got = [cap]
        for turn in (1, -1):                                                  # two halves that mirror each other
            at = (s if turn > 0 else 2 - s) * g[-1] / 2
            c, o_, x = on(ring, g, at), on(out, g, at), on(across, g, at)
            W = c + o_ * (off[:, 1] * .58 + .0175)[:, None] + x * (off[:, 0] * .62)[:, None]
            got.append((W, F if turn > 0 else F[:, ::-1], (b, CUV if turn > 0 else CUV[:, ::-1])))
        return join(*self.outward(got))

    @staticmethod
    def outward(parts):
        for i, (V, F, (b, C)) in enumerate(parts):
            if i:
                T = V[F]
                n = np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0])
                c = T.mean(1) - [0, .02, 1.68]
                if (n * c).sum() < 0:
                    parts[i] = (V, F[:, ::-1], (b, C[:, ::-1]))
        return parts


class LongLoose(Bob):
    """The bob's locks let down over the back; those before the ears stay short, by the jaw."""
    res, tris, hang, behind = 1024, 6500, dict(blend=.05, tube=False, back=True), .205

    def dense(self, head):
        V, F, parts = super().dense(head)
        uz, rad = plane(V)
        u, z = uz[:, 0], V[:, 2]
        end = np.interp(z, [1.535, 1.570, 1.60, 1.62, 1.64, 1.66, 1.676],     # her left curl would hang on nothing: cut
                        [.1645, .1665, .1735, .1725, .1690, .1640, .1540])     # along the fold behind it
        start = np.interp(z, [1.605, 1.615], [.05, .134])                      # but not what lies before the ear
        over = np.where(z > 1.652, (by_ear(uz) - 1.05) * .022, -1)            # nor what goes over it
        stay = np.maximum.reduce([u - end, start - u, over, (z - 1.70) * 2]) * 1000
        first = [f for _, f, _ in parts] + [len(F)]
        pieces = []
        for k, (b, f, cuv) in enumerate(parts):
            W, G, D = cut(V, F[f:first[k + 1]], cuv, stay)
            pieces.append((W, G, (b, D)))
        V, F, parts = join(*pieces)
        uz, rad = plane(V)
        u, z = uz[:, 0], V[:, 2]
        _, dep = outer(V, F, np.ones(len(V)))
        even = ndimage.gaussian_filter(np.pad(dep, ((0, 0), (300, 300)), 'wrap'), 50)[:, 300:-300]
        depth = np.clip((rad - look(even, uz) + .030) / .030, 0, 1.4)
        a = np.abs(u) * 100
        back = np.where(u > 0, smooth(a, 12, 15.5), smooth(a, 11.5, 17.5))      # 0 before the ear, 1 behind it
        top, end = np.where(u > 0, np.interp(a, [13, 17.5], [1.635, 1.715]), 1.715), 1.545   # nothing slides over the ear
        t = np.clip((top - z) / (top - end), 0, 1.1)
        nz = z - (.02 + back * (.215 + .035 * smooth(a, 17, 24))) * t ** 1.5
        half = np.pi * ROUND * 100
        x = np.sign(u) * .112 * np.clip((half - a) / (half - 13.0), 0, 1.1) ** .9
        BV = head.body[0]
        BV = BV[BV[:, 1] > -.02]
        hx, hz = np.meshgrid(np.linspace(-.16, .16, 65), np.arange(1.24, 1.64, .005), indexing='ij')
        dd, i = cKDTree(BV[:, [0, 2]]).query(np.stack([hx.ravel(), hz.ravel()], 1), k=12)
        w = np.exp(-(dd / .015) ** 2) + 1e-9
        skin = ((BV[:, 1][i] * w).sum(1) / w.sum(1)).reshape(hx.shape)
        hang = .128 - 4.5 * hx ** 2                                             # it falls from the back of the head, not into the neck
        skin = ndimage.gaussian_filter(np.maximum(ndimage.maximum_filter(skin, (5, 7)), hang), (3, 6), mode='nearest')
        by = ndimage.map_coordinates(skin, [(x + .16) / .005, (np.clip(nz, 1.24, 1.63) - 1.24) / .005], order=1, mode='nearest')
        lie = np.stack([x, by + .007 + .027 * depth * (1 - .5 * smooth(t, .55, 1.05)), nz], 1)
        fall = smooth(1.63 - nz, 0, .17) * back
        W = np.stack([V[:, 0], V[:, 1], nz], 1)
        L = W * (1 - fall[:, None]) + lie * fall[:, None]
        # what falls beside the neck would go through the shoulder: it goes behind it
        at = [(L[:, 0] + .16) / .005, (np.clip(L[:, 2], 1.24, 1.63) - 1.24) / .005]
        out = ndimage.map_coordinates(skin, at, order=1, mode='nearest') + .006 + .018 * np.clip(depth, 0, 1)
        need = np.maximum(out - L[:, 1], 0) * smooth(1.545 - L[:, 2], 0, .04) * (L[:, 1] > .0)
        tree = cKDTree(L)
        some = np.where(L[:, 2] < 1.60)[0]
        dd, i = tree.query(L[some], k=40)
        w = np.exp(-(dd / .006) ** 2)
        L[some, 1] += np.maximum((need[i] * w).sum(1) / w.sum(1), need[some])
        for _ in range(4):                                                      # and the last millimetres straight out
            d2, _, C = igl.point_mesh_squared_distance(L, *head.all[:2])
            within = igl.fast_winding_number_for_meshes(*head.all[:2], L) > .5
            d = np.sqrt(d2) * np.where(within, -1, 1)
            push = (C - L) / np.maximum(np.abs(d), 1e-6)[:, None] * np.where(within, 1, -1)[:, None]
            push *= (np.clip(.003 - d, 0, .02) * (L[:, 2] < 1.56) * (np.abs(d) > 2e-4))[:, None]
            far = np.linalg.norm(push[some], axis=1)
            even = (push[i] * w[..., None]).sum(1) / w.sum(1)[:, None]
            L[some] += np.where((far > np.linalg.norm(even, axis=1))[:, None], push[some], even)
        return L, F, parts


STYLES = {c.__name__: c for c in (Braid, Bob, Pixie, Bun, Ponytail, Crown, LongLoose)}


def blender(*args):
    r = subprocess.run([BLENDER, '-b', '--factory-startup', '-P', os.path.join(HERE, 'hair_low.py'), '--', *map(str, args)],
                       capture_output=True, text=True)
    if r.returncode or 'Error' in r.stdout + r.stderr:
        print(r.stdout[-3000:], r.stderr[-3000:])
        raise SystemExit('blender failed')
    return r.stdout


def colour_own(col, f):
    return col.own[np.searchsorted(col.start, f, 'right') - 1]


def paint(V, F, UV, dense, res, field, head):
    """The grey picture of the finished piece: dense's paint by closest point, skin paint replaced by the hair's next to it.
    Also which texels are the piece's."""
    from kitlib import raster
    DV, DF, col, hair = dense
    tid, bary = raster(UV, res)
    m = tid >= 0
    P = np.einsum('nk,nkj->nj', bary[m].astype(float), V[F[tid[m]]])
    _, f, C = igl.point_mesh_squared_distance(P, DV, DF)
    L = igl.barycentric_coordinates_tri(C, DV[DF[f, 0]], DV[DF[f, 1]], DV[DF[f, 2]])
    L[~np.isfinite(L).all(1)] = 1 / 3
    c = col(f, L)
    h = (hair[DF[f]] * L).sum(1)
    def inside(P):
        """Millimetres from the hairline, for hair that lies on the head."""
        uz, rad = plane(P)
        return np.where((P[:, 2] > 1.76) | (rad > look(FULL(head.picture), uz) + .005), 12, look(field, uz))
    good = (hair > .97) & ((inside(DV) > np.where(DV[:, 2] < 1.62, 11, 2)) | (DV[:, 2] < 1.56))
    d, i = cKDTree(DV[good]).query(P, k=8)
    vcol = col.vertex[good]
    w = 1 / np.maximum(d, 1e-4)
    near = (vcol[i] * w).sum(1) / w.sum(1)
    t = smooth(h, .6, .97) * np.where(P[:, 2] < 1.56, 1, smooth(inside(P), np.where(P[:, 2] < 1.62, 6, .5), np.where(P[:, 2] < 1.62, 14, 3)))
    lum = near * (1 - t) + c * t
    lum *= np.where(P[:, 2] < 1.56, 1, 1 - .16 * (1 - smooth(inside(P), 0, 6)))   # roots, towards the painted hairline
    own = colour_own(col, f)                                                  # the dark linings do not count
    g, gain = lum, GREY[0] / lum[own].mean()
    for _ in range(60):
        g = gain * lum
        o = g > .86
        g[o] = .86 + .12 * np.tanh((g[o] - .86) / .12)
        gain *= GREY[0] / g[own].mean()
    g = np.where(g < .46, .33 + (g / .46) ** 1.5 * .13, g)                    # what no light reached is painted near black: not here
    img = np.zeros((res, res))
    img[m] = g
    i = ndimage.distance_transform_edt(~m, return_distances=False, return_indices=True)
    return img[i[0], i[1]], i


class Colour:
    """Luminance of a dense piece at (face, weights), from its bust's paint; and of each vertex."""

    def __init__(self, parts, F, n):
        self.parts = parts                                  # (bust, first face, corner uvs) in order
        self.start = np.array([p[1] for p in parts])
        self.own = np.array([isinstance(p[0], Bust) for p in parts])
        self.scale = np.ones(len(parts))
        for k, (b, first, cuv) in enumerate(parts):         # one bust's hair as light as another's
            if self.own[k]:
                lum = b.sample(cuv.mean(1)) @ np.array([.2126, .7152, .0722])
                self.scale[k] = .33 / lum[lum < b.cut].mean()
        lum = self(np.repeat(np.arange(len(F)), 3), np.tile(np.eye(3), (len(F), 1)))
        self.vertex = np.bincount(F.ravel(), lum, n) / np.maximum(np.bincount(F.ravel(), minlength=n), 1)

    def __call__(self, f, L):
        out = np.zeros(len(f))
        which = np.searchsorted(self.start, f, 'right') - 1
        for k, (b, first, cuv) in enumerate(self.parts):
            s = which == k
            uv = (cuv[f[s] - first] * L[s][:, :, None]).sum(1)
            out[s] = b.sample(uv) @ np.array([.2126, .7152, .0722]) * self.scale[k]
        return out


def build(name, to):
    st = STYLES[name]()
    st.name = name
    head = Head(KIT)
    got = st.dense(head)
    V, F, parts = got if isinstance(got[2], list) else (got[0], got[1], [(bust(name.lower()), 0, got[2])])
    colour = Colour(parts, F, len(V))
    cutoff = [b.cut * k for (b, _, _), k in zip(parts, colour.scale)]
    limit = np.array(cutoff)[np.searchsorted(colour.start, np.arange(len(F)), 'right') - 1]
    vlimit = np.full(len(V), cutoff[0])
    vlimit[F.ravel()] = np.repeat(limit, 3)
    hair = smooth(vlimit - colour.vertex, -.05, .05)
    print(f'{name}: dense {len(F)} triangles')
    os.makedirs(WORK, exist_ok=True)
    os.makedirs(to, exist_ok=True)
    w = WORK + name
    np.savez(w + '_dense.npz', V=V, F=F, **({'hang': V[:, 2] < 1.565} if st.hang and st.hang.get('tube', True) else {}))
    from hair_edges import roots
    layer = len(roots(head, st.field)[3]) if st.layer else 0
    sv, sf, su = strip(head, st.field, st.drawn)
    tris = st.tris
    for _ in range(4):
        blender(w + '_dense.npz', w + '_red.npz', '-', '--reduce', '--tris', tris, '--clean', '.1')
        r = np.load(w + '_red.npz')
        lab = parts_of(r['F'], len(r['V']))
        LV, LF, N = finish(head, *compact(r['V'], r['F'][np.bincount(lab)[lab] >= 40]), st.field, st.slick, free=st.free)
        spare = BUDGET - len(sf) - len(LF) - layer
        print(f'  {tris} asked, {len(LF)} with the edge, hairline {len(sf)}, spare {spare}')
        if spare >= 0:
            break
        tris += spare - 40
    np.savez(w + '_low0.npz', V=LV, F=LF, N=N)
    print('  ' + ' | '.join(l for l in blender(w + '_dense.npz', w + '_low.npz', w + '_normal.png', '--low', w + '_low0.npz', '--res', st.res, '--gutter', 12 if st.res > 1024 else 5,
                                               '--centre', '0,0,1.65').splitlines() if l.startswith(('charts', 'uv', 'low'))))
    low = np.load(w + '_low.npz')
    assert len(low['V']) == len(LV)
    img, fill = paint(low['V'], low['F'], low['UV'], (V, F, colour, hair), st.res, st.field, head)
    Image.fromarray((np.clip(img[..., None] * GREY / GREY[0], 0, 1) * 255 + .5).astype(np.uint8)).save(f'{to}/{name}.png')
    n = np.array(Image.open(w + '_normal.png').convert('RGB'))
    n[(np.linalg.norm(n / 127.5 - 1, axis=2) < .5) | (n[..., 2] < 90)] = 128, 128, 255     # where the bake met nothing
    Image.fromarray(n[fill[0], fill[1]]).save(f'{to}/{name}_n.png')
    np.savez_compressed(f'{to}/{name}.npz', V=low['V'], N=N, F=low['F'], UV=low['UV'], strip_v=sv, strip_f=sf, strip_uv=su,
                        field=st.field.astype(np.float16), layer=st.layer,
                        tail=st.tail(low['V']),
                        hang=np.array([st.hang['blend'], st.hang.get('tube', True), st.hang.get('back', False)] if st.hang else []))
    print(f'  {name}: {len(LF)} triangles, {len(sf)} of painted hairline')


if __name__ == '__main__':
    a = sys.argv[1:]
    to = ART + '/hair-work/pieces'
    if '--to' in a:
        i = a.index('--to')
        to = a[i + 1]
        del a[i:i + 2]
    for name in a or STYLES:
        build(name, to)
