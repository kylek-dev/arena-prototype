"""What the Nightblade's set "Hushed Hide" is sewn from, on top of the smith's kit (smithkit.py, bodywrap.py, marks.py).

A `Surf` is a surface to draw on in metres (u round, v along). On it lie: a `panel` (leather cut to any outline), its gray
`binding`, a `ribbon` (a strap, belt or sash that follows the surface over its whole width). `bind_edge` binds the open edge
of a Shell. Every part comes twice from the same numbers, as the game mesh and as its dense twin for the bake.
Space as in bodywrap.py. Her left is made, `mirrored` gives her right."""
import os
import sys

import numpy as np
from scipy.interpolate import CubicSpline
from scipy.spatial import Delaunay, cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE]
sys.path.append(os.path.join(HERE, "..", "gladiator"))          # its boots, gloves and belt lend their tools
sys.path.append(os.path.join(HERE, ".."))
import marks
import smithkit as k
from bodywrap import Body, Shell, Wrap, covered, held, mirrored, rigid, skinned
from smithkit import fbm, noise, smooth

# the smith's kit's seven material numbers, worn differently here (paint_hide.py paints them), and an eighth
SILVER, BINDING, CHARCOAL, PLUM, BLACK, THREAD, SASH, TROUSER = range(8)
BIND = .0072                                     # the gray binding's width, on every edge
PROUD = .0009                                    # how far it stands off
STUD = .0090                                     # the one stud
lin = lambda n: np.linspace(0, 1, n)


# ---- surfaces to draw on ----
class Surf:
    """`at(u, v, off)` -> points, u and v in metres."""

    def __init__(self, at):
        self._at = at

    def at(self, u, v, off=0.):
        u, v, off = np.broadcast_arrays(*(np.asarray(x, float) for x in (u, v, off)))
        return self._at(u, v, off)

    def frame(self, u, v, off=0.):
        e = 1.5e-3
        p = self.at(u, v, off)
        n = self.at(u, v, np.asarray(off) + .004) - p
        du, dv = self.at(np.asarray(u) + e, v, off) - self.at(np.asarray(u) - e, v, off), self.at(u, np.asarray(v) + e, off) - self.at(u, np.asarray(v) - e, off)
        c = np.cross(du, dv)
        c *= np.sign((c * n).sum(-1))[..., None]
        return p, c / np.linalg.norm(c, axis=-1)[..., None]


class Round(Surf):
    """A Wrap as a Surf: u = angle x R (0 to the front, growing to her left), v = world height, or metres down the limb."""

    def __init__(self, wrap, R, top=None):
        self.w, self.R, self.top = wrap, R, top
        h = (lambda v: top - v) if top is not None else (lambda v: v)
        self.h = h
        super().__init__(lambda u, v, off: wrap.at(h(v), u / R, off))

    def by_x(self, x, v, back=False, off=0.):
        """The u whose point has this world x, on the front or the back half."""
        a = np.linspace(-1.52, 1.52, 241) + (np.pi if back else 0)
        x, v = np.broadcast_arrays(np.asarray(x, float), np.asarray(v, float))
        out = np.zeros(x.shape)
        for i in np.ndindex(x.shape):
            q = self.w.at(self.h(v[i]), a, off(a * self.R, np.full(a.shape, v[i])) if callable(off) else off)[:, 0]
            out[i] = np.interp(x[i], q, a) if not back else np.interp(-x[i], -q, a)
        return out * self.R

    def trace(self, pts, back=False, off=0.):
        """An outline read off the concept as (x, height) in centimetres -> (u, v)."""
        p = np.asarray(pts, float) / 100
        return np.c_[self.by_x(p[:, 0], p[:, 1], back, off), p[:, 1]]


def curve(pts, n=200, closed=False):
    """A smooth line through points, evenly spaced."""
    p = np.asarray(pts, float)
    if closed:
        p = np.r_[p, p[:1]]
    t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    q = CubicSpline(t, p, bc_type="periodic" if closed else "natural")(np.linspace(0, t[-1], n * 4))
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
    return np.stack([np.interp(np.linspace(0, s[-1], n), s, q[:, i]) for i in range(p.shape[1])], 1)


def rounded(pts, r, step, arc=3):
    """A closed outline with its corners rounded (`r`: one radius or one a corner), split to at most `step`."""
    p = np.asarray(pts, float)
    r = np.broadcast_to(np.asarray(r, float), (len(p),))
    out = []
    for i in range(len(p)):
        a, b, c = p[i - 1], p[i], p[(i + 1) % len(p)]
        x, y = a - b, c - b
        lx, ly = np.linalg.norm(x), np.linalg.norm(y)
        x, y = x / lx, y / ly
        half = np.arccos(np.clip(x @ y, -1, 1)) / 2
        if r[i] < 1e-5 or half > 1.52:
            out.append(b[None])
            continue
        cut = min(r[i] / np.tan(half), .48 * lx, .48 * ly)
        s = np.linspace(0, 1, arc)[:, None]
        out.append((1 - s) ** 2 * (b + x * cut) + 2 * s * (1 - s) * b + s ** 2 * (b + y * cut))
    q = np.concatenate(out)
    full = []
    for a, b in zip(q, np.roll(q, -1, 0)):
        n = max(int(np.ceil(np.linalg.norm(b - a) / step - 1e-6)), 1)
        full.append(a + (b - a) * (np.arange(n) / n)[:, None])
    q = np.concatenate(full)
    q = q[np.linalg.norm(q - np.roll(q, 1, 0), axis=1) > 1e-5]
    return q if area(q) > 0 else q[::-1]


area = lambda q: .5 * float(np.sum(q[:, 0] * np.roll(q[:, 1], -1) - q[:, 1] * np.roll(q[:, 0], -1)))


def within(q, p):
    """Which points lie inside a closed outline."""
    a, b = q, np.roll(q, -1, 0)
    out = np.zeros(len(p), bool)
    for (x0, y0), (x1, y1) in zip(a, b):
        hit = (y0 > p[:, 1]) != (y1 > p[:, 1])
        if hit.any():
            x = x0 + (p[:, 1] - y0) / (y1 - y0 if y1 != y0 else 1e-12) * (x1 - x0)
            out ^= hit & (p[:, 0] < x)
    return out


def edge_far(q, p):
    """Metres to the outline."""
    d = np.full(len(p), 9.)
    for a, b in zip(q, np.roll(q, -1, 0)):
        t = np.clip(((p - a) @ (b - a)) / max((b - a) @ (b - a), 1e-14), 0, 1)
        d = np.minimum(d, np.linalg.norm(p - a - t[:, None] * (b - a), axis=1))
    return d


def filled(q, step):
    """Points and triangles over an outline; the outline's own points come first."""
    lo, hi = q.min(0), q.max(0)
    for _ in range(6):
        xs, ys = np.arange(lo[0], hi[0] + step, step), np.arange(lo[1], hi[1] + step, step * .866)
        g = np.stack(np.meshgrid(xs, ys), -1)
        g[1::2, :, 0] += step / 2
        g = g.reshape(-1, 2) + (hi - lo - (np.ceil((hi - lo) / [step, step * .866])) * [step, step * .866]) / 2
        g = g[within(q, g)]
        if len(g):
            g = g[edge_far(q, g) > .52 * step] if len(q) < 400 else g[cKDTree(q).query(g)[0] > .52 * step]
        p = np.r_[q, g]
        t = Delaunay(p).simplices
        t = t[within(q, p[t].mean(1))]
        a = np.cross(np.c_[p[t[:, 1]] - p[t[:, 0]], np.zeros(len(t))], np.c_[p[t[:, 2]] - p[t[:, 0]], np.zeros(len(t))])[:, 2]
        t = np.where(a[:, None] > 0, t, t[:, ::-1])[np.abs(a) > 1e-12]
        e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
        have = set(map(tuple, e.tolist()))
        rim = {x for x in have if x[::-1] not in have}
        n = len(q)
        bad = [i for i in range(n) if (i, (i + 1) % n) not in rim]
        if not bad and len(rim) == n:
            return p, t
        q = np.concatenate([np.r_[q[i:i + 1], ((q[i] + q[(i + 1) % n]) / 2)[None]] if i in set(bad) else q[i:i + 1] for i in range(n)])
    raise ValueError("outline cannot be filled")


# ---- reliefs: `d` metres from the cut edge ----
def hide_relief(seed=0, creases=1., size=.045, stretch=(1, 1, 1), edge=.0055, extra=None):
    """Leather that has been worn: soft swells, creases that run together, a pressed line inside its edge."""
    def relief(p, n, d):
        q = p * np.asarray(stretch) + .012 * noise(p, .05, seed + 1)[..., None]
        swell = fbm(p, .06, seed + 2, 3)
        c = np.clip(1 - np.abs(noise(q, size, seed + 3)) * 1.9, 0, 1) ** 2 * smooth(noise(p, .08, seed + 4), -.35, .35)
        f = np.clip(1 - np.abs(noise(q, size * .42, seed + 5)) * 2.2, 0, 1) ** 2 * smooth(noise(p, .05, seed + 6), -.1, .5)
        h = .0011 * swell - creases * (.0014 * c + .0006 * f) + .0005 * fbm(p, .014, 31, 3)
        rub = np.clip(.5 * swell + .25, 0, 1) * .4
        a = dict(edge=rub, pull=np.clip(creases * (.40 * c + .22 * f), 0, 1), hole=0 * h)
        if edge:
            line = np.exp(-((d - edge) / .0009) ** 2)
            h = h - .0008 * line - .0011 * np.exp(-(d / .0016) ** 2)
            a["edge"] = np.clip(a["edge"] + np.exp(-(d / .0030) ** 2), 0, 1)
            a["pull"] = np.clip(a["pull"] + .5 * line, 0, 1)
        if extra:
            e, b = extra(p, n, d)
            h = h + e
            for x, y in b.items():
                a[x] = np.clip(a.get(x, 0) + y, 0, 1)
        return h, a
    return relief


def binding_relief(P, n, along, q):
    """The gray edging: pinched between its stitches, rubbed pale outside. `q` 0 at the edge, 1 at its inner side."""
    q = np.clip(q, -.2, 1.05)
    step = .0062
    st = np.exp(-((q - .80) / .075) ** 2)
    hole = st * np.exp(-((((along / step) % 1) - .5) / .13) ** 2)
    pinch = np.exp(-((((along / step) % 1) - .5) / .30) ** 2) * smooth(q, .2, .8)
    h = .00045 * fbm(P, .010, 41, 3) - .00022 * pinch - .0005 * hole + .00045 * noise(P, .03, 42)
    rub = .35 + .9 * smooth(noise(P, .045, 43) + .5 * noise(P, .014, 44), -.25, .55)          # by stretches, not evenly
    return h, dict(edge=rub * np.exp(-((q - .12) / .30) ** 2), hole=.8 * hole, pull=.5 * st + .4 * np.exp(-((q - 1) / .1) ** 2))


# ---- parts ----
def panel(name, surf, outline, dense, mat=PLUM, off=.004, thick=k.LEATHER, step=.030, relief=None, r=.006, fine=.0011, inner=.25, uv=None, group=None):
    """Leather cut to `outline` ((u, v), rounded by `r`), its face `off` metres (a number or f(u, v)) off the surface."""
    o = off if callable(off) else (lambda u, v: np.full(np.shape(u), float(off)))
    q = rounded(outline, r, fine if dense else step, 24 if dense else 3)
    if not dense:
        q = np.concatenate([q[i:i + 1] for i in range(len(q)) if np.linalg.norm(q[i] - q[i - 1]) > 2e-4])
    n0 = len(q)
    p, t = filled(q, fine if dense else step)
    q = p[:n0] if np.allclose(p[:n0], q) else None
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    have = set(map(tuple, e.tolist()))
    nxt = {a: b for a, b in have if (b, a) not in have}
    ring = [next(iter(nxt))]
    while nxt[ring[-1]] != ring[0]:
        ring.append(nxt[ring[-1]])
    ring = np.array(ring)
    m = k.Mesh()
    P, N = surf.frame(p[:, 0], p[:, 1], o(p[:, 0], p[:, 1]))
    attr = {}
    if dense:
        d = cKDTree(p[ring]).query(p)[0]
        h, attr = (relief or hide_relief(len(name)))(P, N, d)
        P = P + N * h[:, None]
    a = m.add(P, **attr)
    st = p if uv is None else uv(p)
    m.tris(a[t], st[t], 0)
    B = surf.at(p[:, 0], p[:, 1], o(p[:, 0], p[:, 1]) - thick)
    if dense:
        b = m.add(B[ring]); wall = b
        c = m.add(B[ring].mean(0))[0]
        j = np.arange(len(ring))
        m.tris(np.c_[np.full(len(ring), c), b[j], b[(j + 1) % len(ring)]], np.zeros((len(ring), 3, 2)), 1, flip=True)
    else:
        b = m.add(B); wall = b[ring]
        m.tris(b[t], st[t], 1, flip=True)
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[np.r_[ring, ring[:1]]], axis=0), axis=1))]
    m.quads(np.stack([a[ring], wall]), np.stack(np.meshgrid(L, [0, thick]), -1), 2, close=(False, True), flip=True)
    return k.outward(m.part(name, mat, {1: inner, 2: .5}, group=group))


def section(width, proud, thick, dense):
    """The binding's section: (metres in from the edge, metres off the face), going round."""
    under = -thick - .0010
    if not dense:
        return np.array([(width, -.0004), (width * .88, proud), (-.0012, proud * .5), (width * .35, under - .0006)])
    a = np.linspace(0, 2 * np.pi, 40, endpoint=False) + .3
    c, s = np.cos(a), np.sin(a)
    x, y = np.sign(c) * np.abs(c) ** .5, np.sign(s) * np.abs(s) ** .32          # flat, its edges only broken
    x = width / 2 * (1 + x) * (1 + .0012 / width) - .0012
    return np.c_[np.where(y < 0, np.minimum(x, width * .8), x), np.where(y > 0, y * proud, -y * under)]


def bound(name, P, N, E, dense, thick=k.LEATHER, width=BIND, proud=PROUD, closed=True, pieces=2, mat=BINDING, group=None):
    """A binding along an edge given by points, outward ways and ways inward along the leather."""
    prof = section(width, proud, thick, dense)
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[P, P[:1]] if closed else P, axis=0), axis=1))]
    Q = P[:, None] + prof[None, :, :1] * E[:, None] + prof[None, :, 1:] * N[:, None]
    m = k.Mesh()
    attr = {}
    if dense:
        nn = np.cross(np.roll(Q, -1, 1) - np.roll(Q, 1, 1), np.gradient(Q, axis=0) if not closed else np.roll(Q, -1, 0) - np.roll(Q, 1, 0))
        nn /= np.maximum(np.linalg.norm(nn, axis=-1), 1e-12)[..., None]
        nn *= np.sign(((Q - Q.mean(1, keepdims=True)) * nn).sum(-1).mean())
        h, attr = binding_relief(Q, nn, np.broadcast_to(al[:len(P), None], Q.shape[:2]), np.broadcast_to(prof[:, 0] / width, Q.shape[:2]))
        Q = Q + nn * (h * (prof[:, 1] > -.001))[..., None]
    i = m.add(Q, **{x: np.ravel(y) for x, y in attr.items()}).reshape(Q.shape[:2])
    girth = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[prof, prof[:1]], axis=0), axis=1))]
    if closed:
        i = np.concatenate([i, i[:1]])
    uv = np.stack(np.meshgrid(girth, al), -1)
    cut = np.unique(np.linspace(0, len(i) - 1, (1 if dense else pieces) + 1).astype(int))
    for c, (a, b) in enumerate(zip(cut[:-1], cut[1:])):
        m.quads(i[a:b + 1], uv[a:b + 1], 10 + c, close=(False, True))
    if not closed:
        for row, f in ((0, False), (len(P) - 1, True)):
            c = m.add(Q[row].mean(0))[0]
            j = np.arange(len(prof))
            m.tris(np.c_[np.full(len(prof), c), i[row, (j + 1) % len(prof)], i[row, j]], np.zeros((len(prof), 3, 2)) + [[0, 0], [.002, 0], [0, .002]], 1 + f, flip=f)
    return k.outward(m.part(name, mat, {1: .3, 2: .3}, group=group))


def binding(name, surf, outline, dense, off=.004, thick=k.LEATHER, r=.006, step=.026, width=BIND, proud=PROUD, span=None, pieces=2, group=None, arc=3):
    """The binding round a panel's outline, or along part of it: `span` = (from, to) as corners' numbers of the outline."""
    o = off if callable(off) else (lambda u, v: np.full(np.shape(u), float(off)))
    q = rounded(outline, r, .0012 if dense else step, 24 if dense else arc)
    if not dense:
        q = q[np.linalg.norm(q - np.roll(q, 1, 0), axis=1) > 2e-4]
    p = np.asarray(outline, float)
    tan = np.roll(q, -1, 0) - np.roll(q, 1, 0)
    a, b = q - np.roll(q, 1, 0), np.roll(q, -1, 0) - q
    a, b = a / np.linalg.norm(a, axis=1)[:, None], b / np.linalg.norm(b, axis=1)[:, None]
    tan = a + b
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    e = np.c_[-tan[:, 1], tan[:, 0]] / np.maximum((tan * a).sum(1), .6)[:, None]          # inward, the outline runs with its inside on the left
    closed = True
    if span is not None:
        i, j = (int(np.linalg.norm(q - p[x], axis=1).argmin()) for x in span)
        if area(p) < 0:
            i, j = j, i
        idx = np.arange(i, j + 1 if j >= i else j + 1 + len(q)) % len(q)
        q, e, closed = q[idx], e[idx], False
    P, N = surf.frame(q[:, 0], q[:, 1], o(q[:, 0], q[:, 1]))
    Q = surf.at(*(q + .004 * e).T, o(*(q + .004 * e).T)) - P
    Q = Q / .004
    N = N - Q * ((N * Q).sum(1) / (Q * Q).sum(1))[:, None]
    N /= np.linalg.norm(N, axis=1)[:, None]
    return bound(name, P, N, Q, dense, thick, width, proud, closed, pieces, group=group)


def bind_edge(name, shell, ring, dense, width=BIND, proud=PROUD, thick=.003, pieces=2, off=.0006, keep=None):
    """The binding on a Shell's open edge. `ring`: vertex numbers; the dense one runs smoothly through the same points."""
    P, N = shell.v[ring], shell.normals(shell.v)[ring]
    for _ in range(3):
        N = .5 * N + .25 * (np.roll(N, 1, 0) + np.roll(N, -1, 0))
    near = shell.v[shell.t].mean(1)
    tree = cKDTree(shell.v)
    inner = np.stack([shell.v[[j for j in tree.query(p, 14)[1]]].mean(0) - p for p in P])
    tan = np.roll(P, -1, 0) - np.roll(P, 1, 0)
    # evened along the edge: the cut crosses triangles of all sizes
    l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[P, P[:1]], axis=0), axis=1))]
    n = max(int(l[-1] / .021), 8)
    x = np.linspace(0, l[-1], n, endpoint=False)
    per = lambda A: np.stack([np.interp(x, l, np.r_[A, A[:1]][:, i]) for i in range(3)], 1)
    P, N, inner = per(P), per(N), per(inner)
    if dense:
        y = np.linspace(0, n, int(l[-1] / .0012), endpoint=False)
        f = lambda A: np.stack([np.interp(y, np.arange(n + 1), np.r_[A, A[:1]][:, i]) for i in range(3)], 1)      # straight, as the game's
        P, N, inner = f(P), f(N), f(inner)
    tan = np.roll(P, -1, 0) - np.roll(P, 1, 0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    N = N - tan * (N * tan).sum(1)[:, None]
    N /= np.linalg.norm(N, axis=1)[:, None]
    E = np.cross(N, tan)
    E *= np.sign((E * inner).sum(1))[:, None]
    return bound(name, P + N * off, N, E, dense, thick, width, proud, True, pieces)


def ribbon(name, surf, line, width, dense, mat=PLUM, off=.006, thick=.0034, low=20, across=1, closed=False, relief=None, pieces=2, group=None, crown=0., inner=.2, taper=None):
    """A strap that follows the surface over its whole width. `line`: (u, v) points, or f(x) for x 0 to 1; `off`: metres
    off the surface of its face, a number or f(x, y) of the place along and across (-1 to 1)."""
    n, c = ((int(np.linalg.norm(np.diff(np.asarray(line(lin(200)) if callable(line) else line), axis=0), axis=1).sum() / .0013) + 2), max(int(width / .0011), 8)) if dense else (low, across)
    x = np.linspace(0, 1, n, endpoint=not closed)
    if callable(line):
        L = np.asarray(line(x))
        T = np.asarray(line(x + 1e-3)) - np.asarray(line(x - 1e-3))
    else:
        q = np.asarray(line, float)
        s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
        f = lambda y: np.stack([np.interp(y * s[-1], s, q[:, i]) for i in (0, 1)], 1)
        L, T = f(x), f(np.clip(x + 4e-3, 0, 1)) - f(np.clip(x - 4e-3, 0, 1))
    T /= np.linalg.norm(T, axis=1)[:, None]
    side = np.c_[-T[:, 1], T[:, 0]]
    y = np.linspace(-1, 1, c + 1)
    w = width / 2 * (np.ones(n) if taper is None else taper(x))
    uv = L[:, None] + side[:, None] * (y[None, :, None] * w[:, None, None])
    X, Y = np.broadcast_to(x[:, None], uv.shape[:2]), np.broadcast_to(y, uv.shape[:2])
    o = (off(X, Y) if callable(off) else np.full(X.shape, off)) + crown * (1 - Y ** 2)
    F, N = surf.frame(uv[..., 0], uv[..., 1], o)
    B = surf.at(uv[..., 0], uv[..., 1], o - thick)
    attr = {}
    if dense:
        d = (1 - np.abs(Y)) * w[:, None]
        h, attr = (relief or strap_relief)(F, N, d)
        F = F + N * h[..., None]
    m = k.Mesh()
    a = m.add(F, **{q: np.ravel(z) for q, z in attr.items()}).reshape(X.shape)
    b = m.add(B[:, [0, -1]] if dense else B).reshape(n, -1)
    G = np.r_[F, F[:1]] if closed else F
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(G, axis=0), axis=-1).mean(1))]
    st = np.stack(np.meshgrid(y * width / 2, al), -1)
    if closed:
        a, b = np.r_[a, a[:1]], np.r_[b, b[:1]]
    cut = np.unique(np.linspace(0, len(a) - 1, (1 if dense else pieces) + 1).astype(int))
    for i, (p, q) in enumerate(zip(cut[:-1], cut[1:])):
        m.quads(a[p:q + 1], st[p:q + 1], 10 + i)
    m.quads(b, st if not dense else st[:, [0, -1]], 1, flip=True)
    e = np.stack(np.meshgrid([0, thick], al), -1)
    m.quads(np.c_[b[:, 0], a[:, 0]], e, 2)
    m.quads(np.c_[a[:, -1], b[:, -1]], e, 3)
    if not closed:
        for row, f, ch in ((0, False, 4), (-1, True, 5)):
            r = np.r_[a[row], b[row][::-1]]
            z = m.add(np.concatenate(m.v)[r].mean(0))[0]
            j = np.arange(len(r))
            m.tris(np.c_[np.full(len(r), z), r[(j + 1) % len(r)], r], np.zeros((len(r), 3, 2)) + [[0, 0], [.002, 0], [0, .002]], ch, flip=f)
    return k.outward(m.part(name, mat, {1: inner, 2: .6, 3: .6, 4: .5, 5: .5}, group=group))


def strap_relief(p, n, d):
    line = np.exp(-((d - .0042) / .0008) ** 2)
    c = np.clip(1 - np.abs(noise(p, .020, 52)) * 2.2, 0, 1) ** 2 * smooth(noise(p, .05, 53), -.2, .5)
    h = .0006 * fbm(p, .025, 41, 3) - .0011 * np.exp(-(d / .0014) ** 2) - .0006 * line - .0006 * c
    return h, dict(edge=np.exp(-(d / .0028) ** 2), pull=np.clip(.55 * line + .4 * c, 0, 1), hole=0 * h)


def stud(name, p, n, dense, across=STUD):
    q = k.rivet(name, p, n, across, sides=48 if dense else 7, rings=16 if dense else None, relief=marks.rivet_relief if dense else None, mat=SILVER)
    q.group = "rivets"
    return q


def studs(name, surf, uv, dense, off=.0, across=STUD):
    out = []
    for i, (u, v) in enumerate(uv):
        o = off(np.array(u), np.array(v)) if callable(off) else off
        p, n = surf.frame(np.array(u), np.array(v), o)
        out.append(stud(f"{name}_{i}", p, n, dense, across))
    return out


def frame_buckle(name, at, dense, size=(.0218, .0232), bar=(.0026, .0023), pin=True):
    """A squared iron frame with its pin. `at(x, y)` -> point and outward way, x across the strap, y along it (metres)."""
    a, b = size
    q = rounded([(-a, -b), (a, -b), (a, b), (-a, b)], .0062, .0009 if dense else 1, 12 if dense else 3)
    if not dense:
        q = np.concatenate([[x, (x + y) / 2] if np.linalg.norm(y - x) > .02 else [x] for x, y in zip(q, np.roll(q, -1, 0))])
    P, O = at(q[:, 0], q[:, 1])
    out = [k.ring_bar(name, P, O, bar, BLACK, sides=20 if dense else 5, relief=marks.iron_relief if dense else None)]
    if pin:
        y = np.linspace(-size[1], .0, 30 if dense else 3)
        P, O = at(0 * y, y)
        lift = np.interp(y, [-size[1], -.6 * size[1], 0], [.0030, .0022, -.0030])
        out.append(k.tube(name + "_pin", P + O * lift[:, None], O, (.0018, .0016), BLACK, sides=14 if dense else 4, relief=marks.iron_relief if dense else None))
    return out


def cloud_of(s, keep=None):
    """Points all over a Shell, to lay the next layer on."""
    q = s.v[s.t]
    if keep is not None:
        q = q[keep(q.mean(1))]
    return np.concatenate([q[:, 0] * x + q[:, 1] * y + q[:, 2] * (1 - x - y) for x, y in [(i / 5, j / 5) for i in range(6) for j in range(6 - i)]])


def ride(parts, how):
    """`how`: joints for a stiff part, or f(part)."""
    for p in parts:
        how(p) if callable(how) else rigid(p, how)
    return parts
