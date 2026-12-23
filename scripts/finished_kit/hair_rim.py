"""Hair pieces with deliberate edges (ADR 0182), cut from the generated busts that hair_fit.py fitted to her head.

The head is unwrapped to a plane (`plane`: distance round the head from the middle of the face, height), where the
hair painted on a bust is a picture and its outline a line. That line, smoothed, is where the piece is cut, so
the edge is one flowing curve however the triangles lie. In the last millimetres before it the hair is drawn down to
the skin (`ramp`), except where locks hang free over the face: those keep their thickness. After the reduction the edge
gets short, even sections, each corner laid on the head's own triangles, and a skirt that goes into the head, so the
line you see is the edge itself and never the crossing of two coarse surfaces. `strip` is the painted part of the
hairline: a ribbon of fine strokes on the skin that starts under the edge and fades out in front of it.

hair_build.py puts the pieces together; hair_edges.py installs them."""

import igl
import numpy as np
from PIL import Image
from scipy import ndimage, sparse
from scipy.sparse.csgraph import connected_components

from gltfkit import accessor, read_glb

ROUND, AXIS_Y = .078, .01              # the plane: metres of radius that turn angle into distance, where the axis stands
PX, ZTOP, ZLOW = .0004, 1.80, 1.48     # its picture: metres per pixel, heights
WIDE, HIGH = int(round(2 * np.pi * ROUND / PX)), int(round((ZTOP - ZLOW) / PX))
LIFT = .0008                           # the edge lies this far above the skin


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def work(p):
    """glTF -> work space (z up, she faces -y)."""
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def plane(P):
    return np.stack([np.arctan2(P[:, 0], -(P[:, 1] - AXIS_Y)) * ROUND, P[:, 2]], 1), np.hypot(P[:, 0], P[:, 1] - AXIS_Y)


def space(uz, r):
    t = uz[:, 0] / ROUND
    return np.stack([np.sin(t) * r, AXIS_Y - np.cos(t) * r, uz[:, 1]], 1)


def pixel(uz):
    return (uz[:, 0] / (2 * np.pi * ROUND) + .5) * WIDE - .5, (ZTOP - uz[:, 1]) / PX - .5


def look(img, uz):
    x, y = pixel(uz)
    return ndimage.map_coordinates(np.pad(img, ((0, 0), (8, 8)), 'wrap'), [np.clip(y, 0, HIGH - 1), x % WIDE + 8], order=1, mode='nearest')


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


class Bust:
    """A fitted bust with its paint: V, F, CUV (corner UVs), hair (per vertex, 0 to 1 by its paint)."""

    def __init__(self, fit, paint, zmin=1.12):
        d = np.load(fit)
        V, F, ok = weld(d['V'], d['F'], 1e-7)
        cuv = d['UV'][d['F'][ok]]
        self.V, self.F, self.CUV = V, F, cuv
        self.tex = np.asarray(Image.open(paint).convert('RGB'), np.float32) / 255
        lum = self.sample(cuv.reshape(-1, 2)) @ np.array([.2126, .7152, .0722])
        v = np.bincount(F.ravel(), lum, len(V)) / np.maximum(np.bincount(F.ravel(), minlength=len(V)), 1)
        top = v[V[:, 2] > 1.58]
        hist, edges = np.histogram(top, 256, (0, 1))
        w0 = np.cumsum(hist)
        w1 = w0[-1] - w0
        s = np.cumsum(hist * edges[:-1])
        self.cut = edges[np.argmax(w0 * w1 * (s / np.maximum(w0, 1) - (s[-1] - s) / np.maximum(w1, 1)) ** 2)]
        self.hair = smooth(self.cut - v, -.06, .06)

    def sample(self, uv):
        h, w = self.tex.shape[:2]
        return self.tex[(uv[:, 1] % 1 * h).astype(int) % h, (uv[:, 0] % 1 * w).astype(int) % w]

    def mirrored(self):
        import copy
        b = copy.copy(self)
        b.V, b.F, b.CUV = self.V * [-1, 1, 1], self.F[:, ::-1], self.CUV[:, ::-1]
        return b


def outer(V, F, value, per_px=3):
    """What the plane shows of a mesh from outside: `value` (per vertex) and the distance from the axis, as pictures."""
    F = F[(V[F][:, :, 2] > ZLOW).any(1)]
    rng = np.random.default_rng(0)
    area = np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1) / 2
    n = np.clip((area / PX ** 2 * per_px).astype(int), 1, 4000)
    f = np.repeat(np.arange(len(F)), n)
    r = rng.random((len(f), 2))
    s = np.sqrt(r[:, 0])
    L = np.stack([1 - s, s * (1 - r[:, 1]), s * r[:, 1]], 1)
    P = np.einsum('nk,nkj->nj', L, V[F[f]])
    c = (L * value[F[f]]).sum(1)
    uz, rad = plane(P)
    x, y = pixel(uz)
    x, y = np.round(x).astype(int) % WIDE, np.round(y).astype(int)
    ok = (y >= 0) & (y < HIGH)
    o = np.argsort(rad[ok])
    img, dep = np.full((HIGH, WIDE), np.nan), np.full((HIGH, WIDE), np.nan)
    img[y[ok][o], x[ok][o]] = c[ok][o]
    dep[y[ok][o], x[ok][o]] = rad[ok][o]
    gap = np.isnan(img)
    i = ndimage.distance_transform_edt(gap, return_distances=False, return_indices=True)
    return img[i[0], i[1]], dep[i[0], i[1]]


def blur(img, mm):
    s = mm / 1000 / PX
    p = int(4 * s) + 2
    return ndimage.gaussian_filter(np.pad(np.pad(img, ((0, 0), (p, p)), 'wrap'), ((p, p), (0, 0)), 'edge'), s)[p:-p, p:-p]


def signed(mask):
    """Millimetres inside (+) or outside (-) a mask, round the seam at her back."""
    m = np.pad(mask, ((0, 0), (300, 300)), 'wrap')
    d = np.where(m, ndimage.distance_transform_edt(m) - .5, .5 - ndimage.distance_transform_edt(~m))
    return d[:, 300:-300] * PX * 1000


def outline(bust, soft=1.6, inward=.6, erase=(), paint=(), top=1.752):
    """The field of a bust's hair: millimetres inside its smoothed outline, a picture over the plane. `erase` and
    `paint` are polygons (centimetres round, metres high) taken out of or put into the mask first."""
    from PIL import ImageDraw
    m, dep = outer(bust.V, bust.F, bust.hair)
    m = ndimage.median_filter(m, 5) > .5
    z = ZTOP - (np.arange(HIGH) + .5) * PX
    m[z > top] = True
    for polys, value in ((erase, 0), (paint, 1)):
        for poly in polys:
            xy = np.stack(pixel(np.array(poly, float) * [.01, 1]), 1)
            im = Image.fromarray(m.astype(np.uint8))
            ImageDraw.Draw(im).polygon([tuple(p) for p in xy], fill=value)
            m = np.asarray(im) > 0
    wrap = np.pad(m, ((0, 0), (WIDE // 2, WIDE // 2)), 'wrap')
    lab, n = ndimage.label(wrap)                                 # the hair is what hangs together with the crown
    wrap = lab == lab[0, WIDE]
    holes, n = ndimage.label(~wrap)
    sizes = np.bincount(holes.ravel())
    wrap |= (holes > 0) & (sizes[holes] < 2.5e-5 / PX ** 2)       # gaps under a quarter of a square centimetre
    m = wrap[:, WIDE // 2:-(WIDE // 2)][:, :WIDE]
    d = np.clip(signed(m), -12, 12)
    f = np.minimum(blur(signed(blur(d, soft) > inward), .5), round_ears())    # the ears stay free
    return blur(signed(blur(np.clip(f, -6, 6), .8) > 0), .5), dep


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


def lifted(head, depth, uz, rad, clear=.0024):
    """How much further out hair must lie at points of the plane where a bust's own skull was smaller than hers: even
    over a few millimetres, so its relief stays."""
    if not hasattr(head, 'picture'):
        x, y = np.meshgrid(np.arange(0, WIDE, 5), np.arange(0, HIGH, 5))
        g = np.stack([((x + .5) / WIDE - .5) * 2 * np.pi * ROUND, ZTOP - (y + .5) * PX], -1)
        r = head.radius(g.reshape(-1, 2)).reshape(x.shape)
        i = ndimage.distance_transform_edt(np.isnan(r), return_distances=False, return_indices=True)
        head.picture = r[i[0], i[1]]
    lack = np.clip(head.picture + clear - depth[::5, ::5], 0, .009)
    lack[(ZTOP - np.arange(0, HIGH, 5) * PX) > 1.768] = 0
    lack = np.pad(lack, ((0, 0), (20, 20)), 'wrap')
    lack = ndimage.gaussian_filter(ndimage.maximum_filter(lack, 5), 1.6)[:, 20:-20]
    x, y = pixel(uz)
    at = [np.clip(y / 5, 0, lack.shape[0] - 1), np.clip(x / 5, 0, lack.shape[1] - 1)]
    skin = ndimage.map_coordinates(head.picture, at, order=1)
    return ndimage.map_coordinates(lack, at, order=1) * (1 - smooth(rad - skin, .004, .020))   # what stands off stays


def take(head, bust, field, depth, slick, width=8.0, keep=None, drop_small=.004, min_gap=.0016):
    """The bust's hair inside `field`, drawn down to the skin at its edge. `slick(uz)` is 1 where the hair is combed
    flat (the edge is drawn down over `width` mm) and 0 where locks hang free. `keep` holds, for vertices that do not
    go by the field (a braid below the hairline, hair hanging round the neck), their own millimetres inside, else nan.
    What cannot be seen from outside goes. -> V, F, CUV."""
    V, F, CUV = bust.V, bust.F, bust.CUV
    low = V[keep > 0, 2].min() if keep is not None and (keep > 0).any() else 9.
    near = V[F][:, :, 2].min(1) > min(low - .01, ZLOW + .01)
    F, CUV = F[near], CUV[near]
    uz, rad = plane(V)
    g = np.where(V[:, 2] > ZTOP - .02, 12., look(field, uz))
    hidden = rad < look(depth, uz) - .002
    g = np.where(hidden & (V[:, 2] < 1.76) & (bust.hair < .5), -5., g)        # skin under a lock
    if keep is not None:
        g = np.where(np.isfinite(keep), keep, np.where((V[:, 2] < 1.57) & (low < 1.57), -5, g))
    gone = np.where((g[F] < 0).all(1))[0]                                    # specks of skin paint between locks stay in
    if len(gone):
        lab = parts_of(F[gone], len(V))
        few = gone[(np.bincount(lab)[lab] < 400)]
        few = few[(uz[F[few]][:, :, 1].min(1) > 1.60) & (look(field, uz[F[few]].mean(1)) > 1)]
        g[F[few]] = 1
    k = np.zeros(len(V)) if keep is None else np.isfinite(keep).astype(float)
    V, F, CUV, g, k = cut(V, F, CUV, g, g, k)
    lab = parts_of(F, len(V))
    size = np.bincount(lab)
    ok = size[lab] > drop_small * len(F)
    CUV = CUV[ok]
    V, F, g, k = compact(V, F[ok], g, k)
    uz, rad = plane(V)
    edge = (g < width + 2) & (V[:, 2] < 1.765) & (k < .5)
    skin = head.radius(uz[edge])
    s = slick(uz[edge])
    r = rad[edge] + lifted(head, depth, uz[edge], rad[edge])
    t = smooth(g[edge], -.8, width)
    drawn = skin + LIFT + np.maximum(r - skin - LIFT, 0) * (1 - s * (1 - t))
    r = np.where(np.isfinite(skin), np.maximum(drawn, skin + LIFT), r)
    P = V.copy()
    P[edge] = space(uz[edge], r)
    deep = ~edge & (k < .5) & (V[:, 2] < 1.765)
    P[deep] = space(uz[deep], rad[deep] + lifted(head, depth, uz[deep], rad[deep]))
    rest = ~edge & (k < .5)                                                   # nowhere else into the scalp either
    _, _, C, N = head.nearest(P[rest])
    h = ((P[rest] - C) * N).sum(1)
    P[rest] += N * np.maximum(min_gap - h, 0)[:, None] * (np.abs(h) < .02)[:, None]
    ok = seen(P, F, head.all[:2])
    P, F = compact(P, F[ok])
    CUV = CUV[ok]
    lab = parts_of(F, len(P))
    ok = np.bincount(lab)[lab] > drop_small * len(F)
    return (*compact(P, F[ok]), CUV[ok])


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


def finish(head, V, F, field, slick, section=.004, free=None, zmin=1.565, reach=.007):
    """Edge work on the reduced piece: short sections, corners on the outline and on the skin, a skirt into the head.
    `free(P)` marks boundary corners that stay as they are (a tail's own holes). -> V, F, normals."""
    uz, rad = plane(V)                                                        # no membranes from the nape to a braid
    skin = head.radius(uz)
    off = np.where(np.isfinite(skin) & (V[:, 2] > zmin), rad - skin, np.nan)[F]
    T = V[F]
    size = np.linalg.norm(T - np.roll(T, 1, 1), axis=2).max(1)
    with np.errstate(invalid='ignore'):
        F = F[~((size > .016) & (off.min(1) < .004) & (off.max(1) > .016) & (T[:, :, 2].max(1) < 1.70))]
    V, F = compact(V, flipped(V, F))
    for _ in range(4):                                                        # long sections halved
        E = rims(F)
        E = E[(V[E][:, :, 2] > zmin).all(1) & (np.abs(look(field, plane(V[E].mean(1))[0])) < 2.5)]
        long = E[np.linalg.norm(V[E[:, 0]] - V[E[:, 1]], axis=1) > section * 1.5]
        if not len(long):
            break
        at = {}
        new = []
        for a, b in long:
            at[(a, b)] = len(V) + len(new)
            new.append((V[a] + V[b]) / 2)
        V = np.concatenate([V, new])
        out = []
        for tri in F.tolist():
            for i in range(3):
                m = at.get((tri[i], tri[(i + 1) % 3]))
                if m is not None:                                              # one split a round for each triangle
                    out += [[tri[i], m, tri[(i + 2) % 3]], [m, tri[(i + 1) % 3], tri[(i + 2) % 3]]]
                    del at[(tri[i], tri[(i + 1) % 3])]
                    break
            else:
                out.append(tri)
        F = np.array(out)
        V, F = compact(V, F)
    E = rims(F)
    b = np.unique(E)
    uz, rad = plane(V[b])
    ok = V[b, 2] > zmin
    if free is not None:
        ok &= ~free(V[b])
    b, uz, rad = b[ok], uz[ok], rad[ok]
    gy, gx = np.gradient(blur(field, .4))
    slope = lambda uz: (lambda s: s / np.maximum(np.linalg.norm(s, axis=1, keepdims=True), 1e-9))(np.stack([look(gx, uz), -look(gy, uz)], 1))
    s = slick(uz)
    skin = head.radius(uz)
    near = np.isfinite(skin) & (np.abs(look(field, uz)) < 3) & (rad - np.nan_to_num(skin) < .012)
    for _ in range(4):                                                        # onto the outline
        d = np.clip(look(field, uz), -1.5, 1.5) / 1000
        uz = uz - slope(uz) * (d * near * (s > .5))[:, None]
    skin = head.radius(uz)
    has = np.isfinite(skin)
    on = has & (s > .5) & near
    V[b[on]] = space(uz[on], skin[on] + LIFT)
    # lift what lies under the skin between its corners
    L = np.array([(i, j, 5 - i - j) for i in range(6) for j in range(6 - i)]) / 5
    for _ in range(12):
        z = V[F][:, :, 2]
        cand = np.where((z.min(1) > zmin) & (z.max(1) < 1.768))[0]
        P = np.einsum('lk,nkj->nlj', L, V[F[cand]]).reshape(-1, 3)
        puz, pr = plane(P)
        c = pr < .14
        lack = np.zeros(len(P))
        sk = head.radius(puz[c])
        lack[c] = np.where(np.isfinite(sk), sk + .0004 - pr[c], 0)
        lack = np.where((lack > 0) & (lack < .012), lack, 0).reshape(len(cand), -1)
        push = np.zeros(len(V))
        want = lack.max(1)
        for k in range(3):
            np.maximum.at(push, F[cand][:, k], (lack * (L[:, k] > .15)).max(1))
        if want.max() < 5e-5:
            break
        vuz, vr = plane(V)
        m = push > 0
        V[m] = space(vuz[m], vr[m] + push[m] * .8)
    F = flipped(V, F)
    N = normals(V, F)
    n = head.nearest(V[b[on]])[3] + N[b[on]]                                  # the edge is lit halfway like the skin beside it
    N[b[on]] = n / np.linalg.norm(n, axis=1, keepdims=True)
    # the skirt
    to = -np.ones(len(V), int)
    gap = plane(V[b])[1] - skin
    use = has & (gap < reach) & (near | (s < .5))
    out = np.where(s > .5, -.0007, .0006)                                      # combed: out and in; a lock: straight in
    suz = uz + slope(uz) * out[:, None]
    sr = head.radius(suz)
    use &= np.isfinite(sr)
    to[b[use]] = len(V) + np.arange(use.sum())
    V = np.concatenate([V, space(suz[use], sr[use] - .0010)])
    N = np.concatenate([N, N[b[use]]])
    E = rims(F)
    E = E[(to[E] >= 0).all(1)]
    F = np.concatenate([F, np.stack([E[:, 1], E[:, 0], to[E[:, 0]]], 1), np.stack([E[:, 1], to[E[:, 0]], to[E[:, 1]]], 1)])
    return V, F, N


def round_ears(gap=1.03):
    """Millimetres from her ears, about, as a picture."""
    x, y = np.meshgrid(np.arange(WIDE), np.arange(HIGH))
    uz = np.stack([((x + .5) / WIDE - .5) * 2 * np.pi * ROUND, ZTOP - (y + .5) * PX], -1).reshape(-1, 2)
    return ((by_ear(uz) - gap) * 22).reshape(HIGH, WIDE)


def by_ear(uz):
    """Above 1 outside her ears, as the plane shows them."""
    x, z = np.abs(uz[:, 0]) * 100 - 14.25, (uz[:, 1] - 1.645) * 100
    x = x - .16 * z
    return np.hypot(x / 1.85, z / 3.05)


def strip(head, field, drawn, rows=((3.2, 1.), (.2, .84), (-2.2, .42), (-4.8, 0.)), section=.0055, tile=.04, lift=.0004, zmin=1.57):
    """The painted hairline: a ribbon along the outline. rows: (mm inside the outline, v from 0 clear to 1 full).
    `drawn(uz)` is 1 where the hairline has strokes and 0 where it has none. -> V, F, UV (v over the strokes' half)."""
    from skimage import measure
    f = blur(field, 1.0)
    gy, gx = np.gradient(blur(field, 2.0))
    Vs, Fs, Us, at = [], [], [], 0
    pad = np.pad(f, ((0, 0), (100, 100)), 'wrap')
    done = np.zeros((HIGH, WIDE), bool)
    for line in measure.find_contours(pad, 0.):
        line = line - [0, 100]
        line = line[(line[:, 1] >= 0) & (line[:, 1] < WIDE)] if not np.allclose(line[0], line[-1]) else line
        if len(line) < .03 / PX:
            continue
        uz = np.stack([((line[:, 1] + .5) / WIDE - .5) * 2 * np.pi * ROUND, ZTOP - (line[:, 0] + .5) * PX], 1)
        s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(uz, axis=0), axis=1))]
        n = int(round(s[-1] / section))
        q = np.linspace(0, s[-1], n + 1)
        c = np.stack([np.interp(q, s, uz[:, k]) for k in (0, 1)], 1)
        d = np.stack([look(gx, c), -look(gy, c)], 1)
        d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
        want = drawn(c) * (c[:, 1] > zmin) * (np.stack([by_ear(c + d * mm / 1000) for mm in (0, 1.6, 3.2)]).min(0) > .97)
        pts, uvs = [], []
        reach = np.ones(len(c))                                               # it stops where the ear leaves the head
        for part in (.8, .6, .45, .3, .2, .1, .04):
            far = np.stack([by_ear(c + d * mm / 1000 * reach[:, None]) for mm, _ in rows if mm < 0]).min(0)
            reach = np.where(far < 1.08, part, reach)
        for mm, v in rows:
            w = c + d * (mm / 1000 * np.where(mm < 0, reach, 1))[:, None]
            r = head.radius(w)
            pts.append(space(w, r + lift))
            uvs.append(np.stack([q / tile, np.minimum(v, 1) * np.maximum(want, 0)], 1) if v < 1 else np.stack([q / tile, want], 1))
        pts, uvs = np.stack(pts, 1), np.stack(uvs, 1)
        good = np.isfinite(pts).all((1, 2)) & (want > .02)
        k = len(rows)
        idx = at + np.arange(len(q) * k).reshape(-1, k)
        for i in range(n):
            if not (good[i] and good[i + 1]):
                continue
            for j in range(k - 1):
                a, b, e, h = idx[i, j], idx[i + 1, j], idx[i + 1, j + 1], idx[i, j + 1]
                Fs += [[a, b, e], [a, e, h]]
        Vs.append(pts.reshape(-1, 3))
        Us.append(uvs.reshape(-1, 2))
        at += len(q) * k
    V, F, U = np.concatenate(Vs), np.array(Fs), np.concatenate(Us)
    V, F, U = compact(V, F, U)
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    c = V[F].mean(1) - [0, AXIS_Y, 0]
    back = (n[:, :2] * c[:, :2]).sum(1) < 0
    F[back] = F[back][:, ::-1]
    L = np.array([(1, 1, 0), (1, 0, 1), (0, 1, 1), (2 / 3, 2 / 3, 2 / 3)]) / 2
    for _ in range(8):                                                        # and never under the skin
        P = np.einsum('lk,nkj->nlj', L, V[F]).reshape(-1, 3)
        uz, r = plane(P)
        lack = np.nan_to_num(head.radius(uz) + .00025 - r).reshape(len(F), -1).max(1)
        push = np.zeros(len(V))
        for k in range(3):
            np.maximum.at(push, F[:, k], np.where(lack < .004, lack, 0))
        if push.max() < 2e-5:
            break
        uz, r = plane(V)
        V = space(uz, r + push)
    return V, F, U
