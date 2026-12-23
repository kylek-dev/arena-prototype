"""Her head as the kit has it, and mesh helpers for her hair (hair_bust.py, hair_build.py, hair_install.py). Work space: z up, she
faces -y. `plane` unrolls the head round its axis: distance round it from the middle of the face, height."""

import igl
import numpy as np
from scipy import sparse
from scipy.sparse.csgraph import connected_components

from gltfkit import accessor, read_glb

ROUND, AXIS_Y = .078, .01              # the plane: metres of radius that turn angle into distance, where the axis stands


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def work(p):
    """glTF -> work space (z up, she faces -y)."""
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def plane(P):
    return np.stack([np.arctan2(P[:, 0], -(P[:, 1] - AXIS_Y)) * ROUND, P[:, 2]], 1), np.hypot(P[:, 0], P[:, 1] - AXIS_Y)


class Head:
    """Her head and neck as the kit has them."""

    def __init__(self, path):
        self.doc, self.bin = doc, blob = read_glb(path)
        parts = {}
        for name in ('Body_Head', 'Body_Neck', 'Body_Chest', 'Body_Shoulders'):
            node = next(n for n in doc['nodes'] if n.get('name') == name)
            V, F, N, J, W, D, at = [], [], [], [], [], [], 0
            for p in doc['meshes'][node['mesh']]['primitives']:
                if doc['materials'][p['material']]['name'] == 'Mouth_Dark':
                    continue
                get = lambda k: accessor(doc, blob, p['attributes'][k])
                V.append(work(get('POSITION')))
                N.append(work(get('NORMAL')))
                J.append(get('JOINTS_0').astype(int))
                W.append(get('WEIGHTS_0').astype(float))
                names = doc['meshes'][node['mesh']].get('extras', {}).get('targetNames', [])
                D.append(np.stack([work(accessor(doc, blob, p['targets'][names.index(k)]['POSITION'])) if k in names
                                   else np.zeros((len(V[-1]), 3)) for k in ('Broad', 'Lean', 'Rugged')], 1))
                F.append(accessor(doc, blob, p['indices']).reshape(-1, 3).astype(int) + at)
                at += len(V[-1])
            parts[name] = [np.concatenate(x) for x in (V, F, N, J, W, D)]
        join = lambda names: self._join([parts[n] for n in names])
        self.head = parts['Body_Head']
        self.skull = join(['Body_Head', 'Body_Neck'])
        self.body = join(['Body_Neck', 'Body_Chest', 'Body_Shoulders'])
        self.all = join(parts)
        self.joints = [doc['nodes'][j]['name'] for j in doc['skins'][0]['joints']]
        V, F = self.skull[:2]
        T = V[F] - [0, AXIS_Y, 0]
        self._z = T[:, :, 2]
        self._t = T

    @staticmethod
    def _join(parts):
        at = np.cumsum([0] + [len(p[0]) for p in parts])
        return [np.concatenate([p[k] + (a if k == 1 else 0) for p, a in zip(parts, at)]) for k in range(6)]

    def radius(self, uz):
        """How far the skin (the skull behind an ear) is from the axis, at points of the plane."""
        d = np.stack([np.sin(uz[:, 0] / ROUND), -np.cos(uz[:, 0] / ROUND)], 1)
        out = np.full(len(uz), np.nan)
        if not len(uz):
            return out
        lo, hi = self._z.min(1), self._z.max(1)
        order = np.argsort(uz[:, 1])
        for idx in np.array_split(order, max(1, len(order) // 400)):
            z = uz[idx, 1]
            t = self._t[(hi >= z.min()) & (lo <= z.max())]
            if not len(t):
                continue
            a, e1, e2 = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
            dv = np.concatenate([d[idx], np.zeros((len(idx), 1))], 1)
            p = np.cross(dv[:, None], e2[None])
            det = (e1[None] * p).sum(-1)
            ok = np.abs(det) > 1e-14
            inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
            s = np.stack([np.zeros(len(idx)), np.zeros(len(idx)), z], 1)[:, None] - a[None]
            u = (s * p).sum(-1) * inv
            q = np.cross(s, np.broadcast_to(e1[None], s.shape))
            v = (dv[:, None] * q).sum(-1) * inv
            r = (e2[None] * q).sum(-1) * inv
            r[~(ok & (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6) & (r > .028))] = np.inf
            m = r.min(1)
            out[idx] = np.where(np.isfinite(m), m, np.nan)
        return out

    def nearest(self, P, which='skull'):
        """Closest point on the skin: its triangle, weights in it, position and outward normal."""
        V, F, N = getattr(self, which)[:3]
        _, f, C = igl.point_mesh_squared_distance(P, V, F)
        L = igl.barycentric_coordinates_tri(C, V[F[f, 0]], V[F[f, 1]], V[F[f, 2]])
        L[~np.isfinite(L).all(1)] = 1 / 3
        n = np.einsum('nk,nkj->nj', L, N[F[f]])
        return f, L, C, n / np.linalg.norm(n, axis=1, keepdims=True)


def weld(V, F, tol=1e-6):
    _, first, inv = np.unique(np.round(V / tol).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    F = inv.ravel()[F]
    ok = (F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])
    return V[first], F[ok], ok


def parts_of(F, n):
    A = sparse.coo_matrix((np.ones(2 * len(F)), (np.r_[F[:, 0], F[:, 1]], np.r_[F[:, 1], F[:, 2]])), shape=(n, n))
    return connected_components(A, directed=False)[1][F[:, 0]]


def compact(V, F, *more):
    used = np.unique(F)
    to = -np.ones(len(V), int)
    to[used] = np.arange(len(used))
    return (V[used], to[F], *[m[used] for m in more])


def cut(V, F, CUV, g, *more):
    """The part of a mesh where g > 0, its triangles cut along g = 0; `more` are per-vertex values carried along."""
    g = np.where(np.abs(g) < 1e-6, 1e-6, g)
    pos = g > 0
    n = pos[F].sum(1)
    E = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
    E = np.unique(np.sort(E[pos[E[:, 0]] != pos[E[:, 1]]], 1), axis=0)
    t = np.clip(g[E[:, 0]] / (g[E[:, 0]] - g[E[:, 1]]), .02, .98)
    mid = lambda a: a[E[:, 0]] + (t.reshape(-1, *[1] * (a.ndim - 1))) * (a[E[:, 1]] - a[E[:, 0]])
    key = E[:, 0] * len(V) + E[:, 1]

    def cross(i, j):
        k = np.searchsorted(key, np.minimum(i, j) * len(V) + np.maximum(i, j))
        return len(V) + k, np.where(i < j, t[k], 1 - t[k])
    c = np.where((n == 1) | (n == 2))[0]
    own = pos[F[c]] != (n[c] == 2)[:, None]
    a = own.argmax(1)
    r = np.arange(len(c))
    A, B, C = F[c, a], F[c, (a + 1) % 3], F[c, (a + 2) % 3]
    uA, uB, uC = CUV[c, a], CUV[c, (a + 1) % 3], CUV[c, (a + 2) % 3]
    ab, tb = cross(A, B)
    ac, tc = cross(A, C)
    uab, uac = uA + tb[:, None] * (uB - uA), uA + tc[:, None] * (uC - uA)
    one = n[c] == 1
    st = lambda *x: np.stack(x, 1)
    F2 = np.concatenate([F[n == 3], st(A, ab, ac)[one], st(ab, B, C)[~one], st(ab, C, ac)[~one]])
    U2 = np.concatenate([CUV[n == 3], st(uA, uab, uac)[one], st(uab, uB, uC)[~one], st(uab, uC, uac)[~one]])
    V2 = np.concatenate([V, mid(V)])
    out = [np.concatenate([m, mid(m)]) for m in more]
    used = np.unique(F2)
    to = -np.ones(len(V2), int)
    to[used] = np.arange(len(used))
    return (V2[used], to[F2], U2, *[m[used] for m in out])


def seen(V, F, blockers=None, views=150, cell=.0009, margin=2):
    """Which triangles can be seen from outside, over a sphere of directions, with `margin` rings round them."""
    rng = np.random.default_rng(1)
    BV, BF = blockers or (np.zeros((0, 3)), np.zeros((0, 3), int))
    AV, AF = np.concatenate([V, BV]), np.concatenate([F, BF + len(V)])
    area = np.linalg.norm(np.cross(AV[AF[:, 1]] - AV[AF[:, 0]], AV[AF[:, 2]] - AV[AF[:, 0]]), axis=1) / 2
    n = np.clip(np.ceil(area / cell ** 2 * 1.5).astype(int), 1, 400)
    f = np.repeat(np.arange(len(AF)), n)
    r = rng.random((len(f), 2))
    q = np.sqrt(r[:, 0])
    P = np.einsum('nk,nkj->nj', np.stack([1 - q, q * (1 - r[:, 1]), q * r[:, 1]], 1), AV[AF[f]]).astype(np.float32)
    k = np.arange(views) + .5
    z, a = 1 - 2 * k / views, np.pi * (1 + 5 ** .5) * k
    dirs = np.stack([np.sqrt(1 - z * z) * np.cos(a), np.sqrt(1 - z * z) * np.sin(a), z], 1)
    ok = np.zeros(len(AF), bool)
    for d in dirs[dirs[:, 2] > -.75]:
        x = np.cross(d, [0, 0, 1.0] if abs(d[2]) < .9 else [1.0, 0, 0])
        x /= np.linalg.norm(x)
        y = np.cross(d, x)
        i, j, h = np.floor(P @ x / cell).astype(int), np.floor(P @ y / cell).astype(int), P @ d
        i -= i.min()
        j -= j.min()
        key = i * (j.max() + 1) + j
        top = np.full(key.max() + 1, -np.inf, np.float32)
        np.maximum.at(top, key, h)
        ok[f[h > top[key] - .0012]] = True
    return tidied(ok[:len(F)], F, len(V), margin)


def tidied(ok, F, n, margin=2, small=250):
    """A choice of triangles without crumbs: grown by `margin` rings, and what it leaves out in small patches stays in
    (every hole splits the texture into more pieces)."""
    for _ in range(margin):
        v = np.zeros(n, bool)
        v[F[ok]] = True
        ok = v[F].any(1)
    out = np.where(~ok)[0]
    if len(out):
        lab = parts_of(F[out], n)
        ok[out[np.bincount(lab)[lab] < small]] = True
    return ok


def normals(V, F):
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    N = np.zeros_like(V)
    for k in range(3):
        np.add.at(N, F[:, k], n)
    none = np.linalg.norm(N, axis=1) < 1e-14                                  # two faces back to back
    N[none] = V[none] - [0, AXIS_Y, 1.65]
    return N / np.linalg.norm(N, axis=1, keepdims=True)


def rims(F):
    """Directed boundary edges."""
    E = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
    n = F.max() + 1
    k, r = E[:, 0] * n + E[:, 1], E[:, 1] * n + E[:, 0]
    return E[~np.isin(k, r)]


def flipped(V, F, thin=.08):
    """Needles (a corner lying on the opposite edge) given away by turning that edge: they are drawn as dark lines."""
    F = F.copy()

    def shape(t):
        p = V[list(t)]
        long = max(np.linalg.norm(p[i] - p[i - 1]) for i in range(3))
        n = np.cross(p[1] - p[0], p[2] - p[0])
        return np.linalg.norm(n) / long ** 2, n / max(np.linalg.norm(n), 1e-20)
    for _ in range(4):
        edge = {(int(t[k]), int(t[(k + 1) % 3])): i for i, t in enumerate(F) for k in range(3)}
        done, touched = 0, set()
        P = V[F]
        L = np.linalg.norm(P[:, [1, 2, 0]] - P, axis=2)
        h = np.linalg.norm(np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0]), axis=1) / np.maximum(L.max(1), 1e-12) ** 2
        for i in np.where(h < thin)[0]:
            k = L[i].argmax()
            a, b, c = (int(F[i, (k + j) % 3]) for j in range(3))
            j = edge.get((b, a))
            if j is None or i in touched or j in touched:
                continue
            d = next(int(v) for v in F[j] if v not in (a, b))
            if c == d or (c, d) in edge or (d, c) in edge:
                continue
            old, one, two = shape((b, a, d)), shape((a, d, c)), shape((d, b, c))
            if min(one[0], two[0]) > h[i] and one[1] @ old[1] > .5 and two[1] @ old[1] > .5:
                F[i], F[j] = (a, d, c), (d, b, c)
                touched |= {i, j}
                done += 1
        if not done:
            break
    return F


def by_ear(uz):
    """Above 1 outside her ears, as the plane shows them."""
    x, z = np.abs(uz[:, 0]) * 100 - 14.25, (uz[:, 1] - 1.645) * 100
    x = x - .16 * z
    return np.hypot(x / 1.85, z / 3.05)
