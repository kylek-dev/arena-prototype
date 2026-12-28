"""Surfaces taken from the body itself, for pieces that lie on it: a Wrap round a limb or the trunk (plates, straps, boot
shafts are drawn on it by height and angle) and a Shell, the skin pushed outward (cloth, gloves). Space: Blender's, Z up,
metres, the character facing -Y, her left at +X; make the left piece and mirror it (`mirrored`). Needs numpy, scipy."""
import copy

import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates
from scipy.spatial import ConvexHull, QhullError, cKDTree

import smithkit as k
from kitpose import G2B, Kit, REGIONS, accessor

ALL = [r for r in REGIONS]


class Body:
    def __init__(self, name="human-female"):
        self.kit = kit = Kit(name)
        self.rest = {n: (G2B @ m)[:3, 3] for n, m in kit.rest_world().items()}
        self.V, self.T, self.W, self.UV = {}, {}, {}, {}
        for r in ALL:
            v, t, j, w, _ = kit.mesh(r)
            a = np.zeros((len(v), len(kit.joints)))
            np.add.at(a, (np.arange(len(v))[:, None], j), w)
            self.V[r], self.T[r], self.W[r] = v @ G2B[:3, :3].T, t, a
            self.UV[r] = np.concatenate([accessor(kit.doc, kit.blob, p["attributes"]["TEXCOORD_0"]).astype(float)
                                         for p in kit.doc["meshes"][kit.nodes[kit.at[r]]["mesh"]]["primitives"]])

    def cloud(self, regions, keep=None):
        """Points all over the skin of some regions."""
        out = []
        for r in regions:
            q = self.V[r][self.T[r]]
            if keep:
                q = q[keep(q.mean(1))]
            out += [q[:, 0] * a + q[:, 1] * b + q[:, 2] * (1 - a - b)
                    for a, b in ((1, 0), (0, 1), (0, 0), (.5, .5), (.5, 0), (0, .5), (1 / 3, 1 / 3))]
        return np.concatenate(out)

    def carry(self, p, regions=None, near=10, keep=4):
        """What the skin under each point rides: {joint: weights}, at most `keep` a point."""
        if not hasattr(self, "_all"):
            self._all = {}
        key = tuple(regions or ALL)
        if key not in self._all:
            self._all[key] = cKDTree(np.concatenate([self.V[r] for r in key])), np.concatenate([self.W[r] for r in key])
        tree, W = self._all[key]
        d, i = tree.query(p, near)
        x = 1 / np.maximum(d, .004) ** 2
        w = np.einsum("nk,nkj->nj", x / x.sum(1, keepdims=True), W[i])
        cut = np.sort(w, 1)[:, -keep][:, None]
        w = np.where(w >= np.maximum(cut, .02), w, 0)
        w /= w.sum(1, keepdims=True)
        return {self.kit.joints[j]: w[:, j] for j in np.flatnonzero(w.max(0) > 0)}


def turned(at):
    """A Sheet from `at(s, t)` whose t grows towards her left: smithkit wants it the other way for a face outward."""
    return k.Sheet(lambda s, t: at(s, 1 - np.asarray(t, float)))


class Wrap:
    """A limb as radius over height and angle. `axis`: points down the limb's middle; heights run 0 to its length from the
    first. Angle 0 looks along `ref`, to the front (-Y), growing towards her left (+X). `hull` takes the convex outline of each
    slice (a plate spans hollows), `soft` evens the surface (metres along, radians round)."""

    def __init__(self, cloud, axis, hull=False, soft=(.006, .06), nz=None, na=144, ref=(0, -1., 0)):
        a, b = np.asarray(axis[0], float), np.asarray(axis[-1], float)
        self.a, self.len = a, np.linalg.norm(b - a)
        self.d = (b - a) / self.len
        e = np.array(ref, float) - self.d * (np.array(ref, float) @ self.d)
        self.e = e / np.linalg.norm(e)                       # to the front
        self.f = np.cross(self.d, self.e)
        self.f *= np.sign(self.f[0]) or 1                    # to her left
        mid = np.asarray(axis, float)
        self.mh, self.mo = (mid - a) @ self.d, (mid - a) - ((mid - a) @ self.d)[:, None] * self.d
        self.na, self.nz = na, nz or max(int(self.len / .004), 8)
        q = cloud - a
        h = q @ self.d
        ok = (h > -.02) & (h < self.len + .02)
        q, h = q[ok], h[ok]
        q = q - h[:, None] * self.d - self._mid(h)
        x, y = q @ self.e, q @ self.f
        R = np.zeros((self.nz, na))
        H = np.linspace(0, self.len, self.nz)
        ang = np.linspace(-np.pi, np.pi, na, endpoint=False)
        D = np.c_[np.cos(ang), np.sin(ang)]
        for i, z in enumerate(H):
            s = np.abs(h - z) < .0065
            if s.sum() < 6 or min(np.ptp(x[s]), np.ptp(y[s])) < .004:
                R[i] = np.nan
                continue
            p = np.c_[x[s], y[s]]
            if hull:
                try:
                    p = p[ConvexHull(p).vertices]
                except QhullError:                       # a slice with no width
                    R[i] = np.nan
                    continue
                p2 = np.roll(p, -1, 0)
                # ray against each side
                n = np.c_[p2[:, 1] - p[:, 1], p[:, 0] - p2[:, 0]]
                c = (n * p).sum(1)
                den = D @ n.T
                R[i] = np.where(den > 1e-9, c / np.where(den > 1e-9, den, 1), 9).min(1)
            else:
                g = np.arctan2(p[:, 1], p[:, 0])
                r = np.hypot(p[:, 0], p[:, 1])
                b_ = np.round((g + np.pi) / (2 * np.pi) * na).astype(int) % na
                np.maximum.at(R[i], b_, r)
                z0 = R[i] == 0
                if z0.any():
                    good = np.flatnonzero(~z0)
                    R[i] = np.interp(np.arange(na), good, R[i][good], period=na)
        bad = np.isnan(R[:, 0])
        good = np.flatnonzero(~bad)
        for i in np.flatnonzero(bad):
            R[i] = R[good[np.abs(good - i).argmin()]]
        self.R = gaussian_filter(R, (soft[0] / (self.len / self.nz), soft[1] / (2 * np.pi / na)), mode=("nearest", "wrap"))

    def _mid(self, h):
        return np.stack([np.interp(h, self.mh, self.mo[:, i]) for i in range(3)], -1)

    def r(self, h, ang):
        i = np.clip(np.asarray(h) / self.len * (self.nz - 1), 0, self.nz - 1)
        j = (np.asarray(ang) + np.pi) / (2 * np.pi) * self.na
        i, j = np.broadcast_arrays(i, j)
        R = np.concatenate([self.R, self.R[:, :3]], 1)
        return map_coordinates(R, [i.ravel(), (j % self.na).ravel()], order=1, mode="nearest").reshape(i.shape)

    def at(self, h, ang, off=0.0, r=None):
        h, ang, off = np.broadcast_arrays(np.asarray(h, float), np.asarray(ang, float), np.asarray(off, float))
        r = self.r(h, ang) if r is None else r
        return (self.a + h[..., None] * self.d + self._mid(h)
                + ((r + off) * np.cos(ang))[..., None] * self.e + ((r + off) * np.sin(ang))[..., None] * self.f)

    def sheet(self, h, ang, off):
        """A smithkit Sheet: h, ang and off are functions of (s, t). s runs down the limb, t round it (growing angle).
        The Sheet itself counts t the other way, which turns its face outward (see `turned`)."""
        return turned(lambda s, t: self.at(h(s, t), ang(s, t), off(s, t)))

    def hoop(self, h, off, ang=None, n=60, tilt=0.0):
        """A strap's line round the limb: points and outward ways. `ang` (from, to), or all round."""
        a = np.linspace(*(ang or (-np.pi, np.pi)), n)
        z = h + tilt * np.sin(a) if np.isscalar(h) else h(a)
        p = self.at(z, a, off)
        o = self.at(z, a, off + .01) - p
        return p, o / np.linalg.norm(o, axis=1)[:, None]


def cut(V, W, U, T, x):
    """Keeps the part of a mesh where `x` (a number a vertex) is above zero; faces on the line are split along it."""
    x = np.where(np.abs(x) < 2e-4, 2e-4, x)
    out, new, n = [], [], len(V)
    made = {}

    def mid(a, b):
        nonlocal n
        key = (min(a, b), max(a, b))
        if key not in made:
            new.append(key); made[key] = n; n += 1
        return made[key]
    for t in T:
        up = x[t] > 0
        c = up.sum()
        if c == 3:
            out.append(t)
        elif c in (1, 2):
            i = int(np.flatnonzero(up if c == 1 else ~up)[0])
            a, b, d = t[i], t[(i + 1) % 3], t[(i + 2) % 3]
            p, q = mid(a, b), mid(a, d)
            out += [[a, p, q]] if c == 1 else [[p, b, d], [p, d, q]]
    e = np.array(new)
    f = (x[e[:, 0]] / (x[e[:, 0]] - x[e[:, 1]]))[:, None]
    mix = lambda A: np.concatenate([A, A[e[:, 0]] * (1 - f) + A[e[:, 1]] * f])
    return mix(V), mix(W), mix(U), np.array(out)


class Shell:
    """The skin of some regions pushed outward: cloth and gloves. `keep(p)`: which skin; `off(p)`: metres off it;
    `ease`: rounds of evening out, for cloth that does not cling."""

    def __init__(self, body, regions, keep=None, off=lambda p: .005, ease=0):
        V, T, W, U, n = [], [], [], [], 0
        for r in regions:
            V.append(body.V[r]); T.append(body.T[r] + n); W.append(body.W[r]); U.append(body.UV[r]); n += len(body.V[r])
        V, T, W, U = map(np.concatenate, (V, T, W, U))
        if keep is not None:
            x = np.asarray(keep(V))
            if x.dtype == bool:
                T = T[x[T].all(1)]
            else:                                                   # metres inside: cut clean along its zero line
                V, W, U, T = cut(V, W, U, T, x)
        _, first, weld = np.unique(np.round(V / 2e-5).astype(np.int64), axis=0, return_index=True, return_inverse=True)
        weld = weld.reshape(-1)
        uvt, t = U[T], weld[T]
        ok = (t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])
        t, uvt = t[ok], uvt[ok]
        used, inv = np.unique(t, return_inverse=True)
        self.t, self.v, self.w = inv.reshape(-1, 3), V[first][used], W[first][used]
        self.uv = uvt
        self.joints = body.kit.joints
        e = np.concatenate([self.t[:, [0, 1]], self.t[:, [1, 2]], self.t[:, [2, 0]]])
        e = np.concatenate([e, e[:, ::-1]])
        self.edges = np.unique(e, axis=0)
        self.push(off, ease)

    def even(self, x):
        out, c = np.zeros_like(x), np.zeros(len(x))
        np.add.at(out, self.edges[:, 0], x[self.edges[:, 1]]); np.add.at(c, self.edges[:, 0], 1)
        return out / c.reshape(-1, *[1] * (x.ndim - 1))

    def normals(self, v):
        n = np.zeros_like(v)
        c = np.cross(v[self.t[:, 1]] - v[self.t[:, 0]], v[self.t[:, 2]] - v[self.t[:, 0]])
        for i in range(3):
            np.add.at(n, self.t[:, i], c)
        return n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]

    def push(self, off, ease):
        skin, n = self.v, self.normals(self.v)
        for _ in range(3):
            n = self.even(n)
        n /= np.linalg.norm(n, axis=1)[:, None]
        o = np.broadcast_to(np.asarray(off(skin), float), (len(skin),))
        v = skin + n * o[:, None]
        for _ in range(ease):
            v = .5 * v + .5 * self.even(v)
            lack = np.clip(o - ((v - skin) * n).sum(1), 0, None)       # never nearer than asked
            v = v + n * lack[:, None]
        self.skin, self.n, self.v = skin, n, v

    def fold(self, height):
        """Moves the surface out by `height(p)` metres (folds big enough to show in the outline)."""
        self.v = self.v + self.n * np.asarray(height(self.v))[:, None]
        return self

    def dense(self, name, mat, relief, levels=3, group=None):
        """The same surface split finer and rounded, with `relief(p, n)` -> (metres outward, attributes) on it."""
        v, t = self.v, self.t
        for _ in range(levels):
            e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
            u, inv, cnt = np.unique(e, axis=0, return_inverse=True, return_counts=True)
            inv = inv.reshape(3, -1) + len(v)
            old = np.full(len(v) + len(u), False)
            old[u[cnt == 1].ravel()] = True                                 # open edges stay where they are
            old[len(v) + np.flatnonzero(cnt == 1)] = True
            v = np.concatenate([v, v[u].mean(1)])
            a, b, c = t.T
            x, y, z = inv
            t = np.concatenate([np.c_[a, x, z], np.c_[x, b, y], np.c_[z, y, c], np.c_[x, y, z]])
            s = copy.copy(self)
            s.v, s.t = v, t
            q = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
            s.edges = np.unique(np.concatenate([q, q[:, ::-1]]), axis=0)
            for k_ in (.5, -.52):                                           # rounded, without shrinking
                v = np.where(old[:, None], v, v + k_ * (s.even(v) - v))
                s.v = v
        n = s.normals(v)
        h, attr = relief(v, n)
        p = k.Part(name, mat, v + n * np.asarray(h)[:, None], np.c_[t, t[:, 2]], attr=attr, group=group)
        return p

    def rims(self):
        """Its open edges, each a ring of vertex numbers in face order."""
        e = np.concatenate([self.t[:, [0, 1]], self.t[:, [1, 2]], self.t[:, [2, 0]]])
        have = set(map(tuple, e.tolist()))
        nxt = {a: b for a, b in have if (b, a) not in have}
        out = []
        while nxt:
            a, b = nxt.popitem()
            ring = [a, b]
            while ring[-1] in nxt:
                ring.append(nxt.pop(ring[-1]))
            out.append(np.array(ring[:-1] if ring[0] == ring[-1] else ring))
        return out

    def part(self, name, mat, group=None, tuck=.004, scale=1.0):
        """One surface whose open edges are turned in towards the skin and closed by a narrow inside."""
        m = k.Mesh()
        o = m.add(self.v)
        # charts: the body's own, by its texture islands
        key = np.unique(np.round(self.uv.reshape(-1, 2) * 8192).astype(np.int64), axis=0, return_inverse=True)[1].reshape(-1, 3)
        of = np.arange(key.max() + 1)
        while True:
            low = np.minimum.reduce([of[key[:, i]] for i in range(3)])
            new = of.copy()
            for i in range(3):
                np.minimum.at(new, key[:, i], low)
            if (new == of).all():
                break
            of = new
        isle = np.unique(of[key[:, 0]], return_inverse=True)[1]
        p = self.v[self.t]
        A = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
        u1, u2 = self.uv[:, 1] - self.uv[:, 0], self.uv[:, 2] - self.uv[:, 0]
        B = np.abs(u1[:, 0] * u2[:, 1] - u1[:, 1] * u2[:, 0])
        for c in range(isle.max() + 1):
            s = isle == c
            m.tris(o[self.t[s]], self.uv[s] * np.sqrt(A[s].sum() / max(B[s].sum(), 1e-12)), c)
        n = isle.max() + 1
        for r in self.rims():
            back = m.add(self.skin[r] + self.n[r] * .0008)
            deep = m.add(self.skin[r] - self.n[r] * tuck)
            q = np.stack([o[r], back, deep])
            L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(self.v[np.r_[r, r[:1]]], axis=0), axis=1))]
            m.quads(q, np.stack(np.meshgrid(L, [0, .005, .009]), -1), n, close=(False, True), flip=True)
            c = m.add(self.skin[r].mean(0))[0]                            # a lid inside the limb closes it
            j = np.arange(len(r))
            m.tris(np.c_[np.full(len(r), c), deep[(j + 1) % len(r)], deep], np.zeros((len(r), 3, 2)) + [[0, 0], [.004, 0], [0, .004]], n + 1)
            n += 2
        part = m.part(name, mat, {i: .15 for i in range(isle.max() + 1, n)}, group=group)
        part.scale.update({i: scale for i in range(isle.max() + 1)})
        tree = cKDTree(self.v)
        _, i = tree.query(part.v)
        i[:len(self.v)] = np.arange(len(self.v))
        part.carry = {self.joints[j]: self.w[i, j] for j in np.flatnonzero(self.w.max(0) > .01)}
        return part


def covered(part, by):
    """Marks faces another piece always hides: `by` = {number: test of points}. HIDES names them as ':number'."""
    part.under = np.zeros(len(part.f), int)
    for n, test in by.items():
        part.under[test(part.v)[part.f].all(1)] = n
    return part


def held(part, joints, amount):
    """Makes soft cloth go with a hard plate on it: `amount(points)` 0-1 of the plate's own ride."""
    g = np.asarray(amount(part.v), float)
    names = set(part.carry) | set(joints)
    part.carry = {j: part.carry.get(j, 0) * (1 - g) + g * joints.get(j, 0) for j in names}
    return part


def region_ride(part, body, keep, regions):
    """A rigid plate on what the skin beneath it rides on the average."""
    V, W = np.concatenate([body.V[r] for r in regions]), np.concatenate([body.W[r] for r in regions])
    w = W[keep(V)].mean(0)
    w = np.where(w > .04, w, 0)
    return rigid(part, {body.kit.joints[j]: w[j] / w.sum() for j in np.flatnonzero(w)})


def rigid(part, joints):
    part.carry = {j: np.full(len(part.v), float(w)) for j, w in (joints if isinstance(joints, dict) else {joints: 1}).items()}
    return part


def skinned(part, body, regions=None):
    part.carry = body.carry(part.v, regions)
    return part


def mirrored(parts):
    """The other side's twins."""
    out = []
    for p in parts:
        q = copy.deepcopy(p)
        q.v = q.v * [-1, 1, 1]
        q.name += "_r"
        side = lambda j: j[:-2] + "_r" if j.endswith("_l") else j[:-2] + "_l" if j.endswith("_r") else j.replace("_l_", "_r_")
        q.carry = {side(j): w for j, w in q.carry.items()}
        out.append(k.outward(q))
    return out
