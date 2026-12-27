"""The smith's kit: the parts every piece of the Gladiator's armour is made of (ADR 0129, SET-RULES-gladiator.md).

Plates, bronze rims, domed rivets, stitched leather, straps, an iron buckle and staples, each made twice from the same
numbers: a game mesh with its texture charts laid out in centimetres, and a dense one with the smith's marks in the
surface. `bake.py` carries the dense one onto the game mesh; `paint.py` gives the materials.
Needs numpy and scipy. Metres; every part is a closed surface of its own."""
import numpy as np
from scipy.spatial import cKDTree

# ---- the set's fixed sizes (metres) ----
RIM_WIDTH = 0.009        # bronze band, on every piece
RIM_PROUD = 0.0022       # how far it stands off the plate
RIVET_SMALL = 0.0134     # rivet head across
RIVET_LARGE = 0.0160
PLATE = 0.0020           # steel
LEATHER = 0.0036
STRAP = (0.030, 0.0036)  # width, thickness
STITCH_STEP = 0.0145     # from one whip stitch to the next
THREAD = 0.0014          # thread's half thickness
STEEL, BRONZE, OXBLOOD, BROWN, IRON, THREADS, CLOTH = range(7)


# ---- noise, in metres of real space, the same scale on every piece ----
def _hash(i, seed):
    h = (i[..., 0] * 374761393 + i[..., 1] * 668265263 + i[..., 2] * 2147483647 + seed * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return (h ^ (h >> 16)).astype(np.uint32)


def noise(p, size, seed=0):
    """Smooth gradient noise, about -1 to 1, features `size` metres across (a number, or one per axis)."""
    q = np.asarray(p, np.float32) / np.asarray(size, np.float32)
    i = np.floor(q).astype(np.int64)
    f = (q - i).astype(np.float32)
    u = f * f * f * (f * (f * 6 - 15) + 10)
    out = np.zeros(q.shape[:-1], np.float32)
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                d = np.array([dx, dy, dz])
                h = _hash(i + d, seed)
                g = f - d
                a = (h & 1023).astype(np.float32) * (2 * np.pi / 1024)
                z = ((h >> 10) & 1023).astype(np.float32) / 511.5 - 1
                r = np.sqrt(np.maximum(0, 1 - z * z))
                v = r * np.cos(a) * g[..., 0] + r * np.sin(a) * g[..., 1] + z * g[..., 2]
                out += v * np.abs(1 - dx - u[..., 0]) * np.abs(1 - dy - u[..., 1]) * np.abs(1 - dz - u[..., 2])
    return out * 1.6


def fbm(p, size, seed=0, octaves=4, gain=0.5):
    out, a, n = 0, 1.0, 0
    for k in range(octaves):
        out = out + a * noise(p, np.asarray(size) / 2 ** k, seed + 17 * k)
        n += a
        a *= gain
    return out / n


def dishes(p, size, seed=0):
    """Hammer blows: 0 in the bottom of a dish, 1 on the ridge between two; and which blow it was (0 to 1)."""
    shape = np.shape(p)[:-1]
    p = np.asarray(p, float).reshape(-1, 3)
    key = np.unique(np.floor(p / size).astype(np.int64), axis=0)
    near = np.unique((key[:, None] + np.stack(np.meshgrid(*[[-1, 0, 1]] * 3), -1).reshape(-1, 3)).reshape(-1, 3), axis=0)
    # one blow a cell, its place fixed by the cell so that every part and body agrees
    r = np.stack([_hash(near, seed + k) / 2 ** 32 for k in range(3)], -1)
    c = (near + r) * size
    d, i = cKDTree(c).query(p, 2)
    e = np.clip(d[:, 0] / np.maximum(d[:, 1], 1e-9), 0, 1)
    return (e ** 2).reshape(shape), (_hash(near[i[:, 0]], seed + 9) / 2 ** 32).reshape(shape)


def dents(p, size, seed=0):
    """Soft hammer blows that run into each other, as in steel dressed with a broad face: 0 deepest, 1 untouched."""
    shape = np.shape(p)[:-1]
    p = np.asarray(p, float).reshape(-1, 3)
    key = np.unique(np.floor(p / size).astype(np.int64), axis=0)
    near = np.unique((key[:, None] + np.stack(np.meshgrid(*[[-1, 0, 1]] * 3), -1).reshape(-1, 3)).reshape(-1, 3), axis=0)
    c = (near + np.stack([_hash(near, seed + k) / 2 ** 32 for k in range(3)], -1)) * size
    hard = (_hash(near, seed + 9) / 2 ** 32) ** 1.6
    d, i = cKDTree(c).query(p, 8)
    deep = (hard[i] * np.exp(-(d / (.42 * size)) ** 2)).sum(1)
    return np.clip(1 - deep, 0, 1).reshape(shape)


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---- parts ----
class Part:
    """A closed surface. `uv` (per face corner) is in metres of texture, `chart` numbers a part's charts and `scale`
    says how dense each is painted against the rest; `carry` is what each vertex rides: {joint: weights}."""

    def __init__(self, name, mat, v, f, uv=None, chart=None, scale=None, carry=None, attr=None, group=None):
        self.name, self.mat = name, mat
        self.v = np.asarray(v, float)
        self.f = np.asarray(f, int)          # (m, 4), a triangle repeats its last corner
        self.uv, self.chart, self.scale = uv, chart, scale or {}
        self.carry = carry or {}
        self.attr = attr or {}
        self.group = group or name

    def triangles(self):
        t = np.concatenate([self.f[:, [0, 1, 2]], self.f[:, [0, 2, 3]]])
        return t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]


def tri_count(parts):
    return sum(len(p.triangles()) for p in parts)


class Mesh:
    """Collects vertices, faces and charts for one part."""

    def __init__(self):
        self.v, self.f, self.uv, self.chart, self.n, self.extra = [], [], [], [], 0, {}

    def add(self, v, **attr):
        v = np.asarray(v, float).reshape(-1, 3)
        i = np.arange(self.n, self.n + len(v))
        self.v.append(v)
        for k, a in attr.items():
            self.extra.setdefault(k, []).append((i, np.broadcast_to(np.asarray(a, float), (len(v),))))
        self.n += len(v)
        return i

    def quads(self, idx, uv, chart, flip=False, close=(False, False)):
        """Faces over a grid of vertex numbers (rows, columns); `uv` (rows, columns, 2). A closed direction needs one
        more uv row or column than vertices."""
        idx = np.asarray(idx)
        if close[0]:
            idx = np.concatenate([idx, idx[:1]], 0)
        if close[1]:
            idx = np.concatenate([idx, idx[:, :1]], 1)
        q = np.stack([idx[:-1, :-1], idx[:-1, 1:], idx[1:, 1:], idx[1:, :-1]], -1).reshape(-1, 4)
        u = np.stack([uv[:-1, :-1], uv[:-1, 1:], uv[1:, 1:], uv[1:, :-1]], 2).reshape(-1, 4, 2)
        if flip:
            q, u = q[:, ::-1], u[:, ::-1]
        self.f.append(q); self.uv.append(u); self.chart.append(np.full(len(q), chart))

    def tris(self, t, uv, chart, flip=False):
        t, uv = np.asarray(t, int).reshape(-1, 3), np.asarray(uv, float).reshape(-1, 3, 2)
        if flip:
            t, uv = t[:, ::-1], uv[:, ::-1]
        self.f.append(np.c_[t, t[:, 2]]); self.uv.append(np.concatenate([uv, uv[:, 2:]], 1))
        self.chart.append(np.full(len(t), chart))

    def zip(self, a, b, ua, ub, chart, flip=False):
        """Triangles between two runs of vertices that start and end side by side."""
        A, B = np.concatenate(self.v)[a], np.concatenate(self.v)[b]
        i = j = 0
        t, u = [], []
        while i < len(a) - 1 or j < len(b) - 1:
            step = j == len(b) - 1 or (i < len(a) - 1 and
                                       np.linalg.norm(A[i + 1] - B[j]) <= np.linalg.norm(A[i] - B[j + 1]))
            if step:
                t.append([a[i], b[j], a[i + 1]]); u.append([ua[i], ub[j], ua[i + 1]]); i += 1
            else:
                t.append([a[i], b[j], b[j + 1]]); u.append([ua[i], ub[j], ub[j + 1]]); j += 1
        self.tris(t, u, chart, flip)

    def part(self, name, mat, scale=None, carry=None, group=None):
        attr = {}
        for k, runs in self.extra.items():
            a = np.zeros(self.n)
            for i, x in runs:
                a[i] = x
            attr[k] = a
        return Part(name, mat, np.concatenate(self.v), np.concatenate(self.f), np.concatenate(self.uv),
                    np.concatenate(self.chart), scale, carry, attr, group)


def lengths(P, axis):
    """Mean running length along a grid's axis."""
    d = np.linalg.norm(np.diff(P, axis=axis), axis=-1).mean(1 - axis)
    return np.r_[0, np.cumsum(d)]


class Sheet:
    """A plate's face as a function of (s, t), both 0 to 1: s down the plate, t from the back end to the front end."""

    def __init__(self, at):
        self.at = at            # (s, t) -> points

    def frame(self, s, t):
        """Point, outward normal and the lengths of one unit of s and of t."""
        e = 1e-3
        s, t = np.broadcast_arrays(np.asarray(s, float), np.asarray(t, float))
        p = self.at(s, t)
        ds = (self.at(s + e, t) - self.at(s - e, t)) / (2 * e)
        dt = (self.at(s, t + e) - self.at(s, t - e)) / (2 * e)
        n = np.cross(dt, ds)
        return (p, n / np.linalg.norm(n, axis=-1)[..., None], np.linalg.norm(ds, axis=-1), np.linalg.norm(dt, axis=-1))


def grown(sheet, m, top=True):
    """The same sheet with every edge `m` metres further out (its top only if asked)."""
    q = np.linspace(0, 1, 41)
    _, _, ls, _ = sheet.frame(q, .5 + 0 * q)
    a = m / ls.mean()
    up = a if top else 0.0

    def at(s, t):
        s2 = -up + s * (1 + up + a)
        _, _, _, lt = Sheet.frame(sheet, np.clip(s2, 0, 1), .5)
        b = m / lt
        return sheet.at(s2, -b + t * (1 + 2 * b))
    return Sheet(at)


def squeezed(u, keep, dense=0.25):
    """Running lengths with the part outside `keep` (from, to) drawn smaller: it lies hidden under another plate."""
    mid = (u[1:] + u[:-1]) / 2
    w = np.where((mid >= keep[0]) & (mid <= keep[1]), 1.0, dense)
    return np.r_[0, np.cumsum(np.diff(u) * w)]


def plate(name, sheet, rows, cols, thick=PLATE, mat=STEEL, carry=None, shown=None, inner_rows=None, relief=None,
          inner_scale=0.35, shown_t=None):
    """A shell under a sheet's face: outside, inside and the walls between. `relief(p, n, s, t)` moves the dense one's
    face and returns (metres outward, attributes)."""
    m = Mesh()
    S, T = np.meshgrid(rows, cols, indexing="ij")
    p, n, *_ = sheet.frame(S, T)
    attr = {}
    if relief:
        h, attr = relief(p, n, S, T)
        P = p + n * h[..., None]
    else:
        P = p
    o = m.add(P, **{k: np.ravel(a) for k, a in attr.items()}).reshape(S.shape)
    us, ut = lengths(p, 0), lengths(p, 1)
    vs = squeezed(us, (shown[0] * us[-1], shown[1] * us[-1])) if shown else us
    vt = ut
    if shown_t:                                      # the middle is hidden, the border shows
        a, b = shown_t * ut[-1], (1 - shown_t) * ut[-1]
        w = np.where(((ut[1:] + ut[:-1]) / 2 > a) & ((ut[1:] + ut[:-1]) / 2 < b), .2, 1.0)
        vt = np.r_[0, np.cumsum(np.diff(ut) * w)]
    uv = np.stack(np.meshgrid(vt, -vs)[::1], -1)
    m.quads(o, uv, 0, flip=True)
    ri = rows if inner_rows is None else inner_rows
    S2, T2 = np.meshgrid(ri, cols, indexing="ij")
    p2, n2, *_ = sheet.frame(S2, T2)
    i = m.add(p2 - n2 * thick).reshape(S2.shape)
    u2 = np.stack(np.meshgrid(-lengths(p2, 1), -lengths(p2, 0)), -1)
    m.quads(i, u2, 1)
    wall = 2
    for a, b, flip in ((o[0], i[0], False), (o[-1], i[-1], True), (o[:, 0], i[:, 0], True), (o[:, -1], i[:, -1], False)):
        v = np.concatenate(m.v)
        la = np.r_[0, np.cumsum(np.linalg.norm(np.diff(v[a], axis=0), axis=1))]
        lb = np.r_[0, np.cumsum(np.linalg.norm(np.diff(v[b], axis=0), axis=1))]
        m.zip(a, b, np.c_[la, la * 0], np.c_[lb, lb * 0 - thick], wall, not flip)
        wall += 1
    return outward(m.part(name, mat, {1: inner_scale, 2: .5, 3: .5, 4: .5, 5: .5}, carry))


# the rim's section: (distance in from the plate's edge / width, height off the face / proud, below the plate's back)
RIM_LOW = [(1.0, None), (.88, 1.0), (.14, 1.0), (-.20, .35), (-.14, None)]


def rim_path(sheet, sides, s_at, t_at, corner):
    """Stations along a plate's edge. `sides` in walking order from 'back', 'bottom', 'front', 'top' (four: a ring).
    Each station is (side, along, corner angle or None)."""
    out = []
    for k, side in enumerate(sides):
        along = {"front": s_at[::-1], "back": s_at, "bottom": t_at, "top": t_at[::-1]}[side]
        ring = len(sides) == 4
        first, last = (ring or k > 0), (ring or k < len(sides) - 1)
        out += [(side, a, None) for a in along[1 if first else 0: -1 if last else None]]
        if last:
            out += [(side, along[-1], c) for c in corner]
    return out


def rim_point(sheet, station, d, width, sides):
    """Where in (s, t) a station lies `d` metres in from the edge (d per profile point)."""
    side, along, ang = station
    order = ["back", "bottom", "front", "top"]
    unit = {"back": (0, 1), "bottom": (-1, 0), "front": (0, -1), "top": (1, 0)}      # inward, in (s, t)
    s, t = {"front": (along, 1.), "back": (along, 0.), "bottom": (1., along), "top": (0., along)}[side]
    _, _, ls, lt = sheet.frame(s, t)
    d = np.asarray(d, float)
    a = np.array(unit[side], float)
    if ang is None:
        return s + a[0] * d / ls, t + a[1] * d / lt
    b = np.array(unit[order[(order.index(side) + 1) % 4]], float)
    r = .55 * width
    reach = np.maximum(r - d, 2e-5 * (1 - d / (3 * width)))
    off = np.maximum(d, r)
    # from the rounding's centre towards the edge, turning from this side to the next
    ca, cb = off - reach * np.cos(ang), off - reach * np.sin(ang)
    return s + (a[0] * ca + b[0] * cb) / ls, t + (a[1] * ca + b[1] * cb) / lt


def rim(name, sheet, sides, s_at, t_at, corner, section=None, around=None, thick=PLATE, width=RIM_WIDTH,
        proud=RIM_PROUD, carry=None, relief=None, mat=BRONZE, pieces=1):
    """The bronze band over a plate's edge: `section` low (RIM_LOW), or `around` points of a rounded one."""
    st = rim_path(sheet, sides, s_at, t_at, corner)
    ring = len(sides) == 4
    under = -thick - .0018
    if around is None:
        prof = np.array([(a * width, under if b is None else b * proud) for a, b in RIM_LOW])
    else:
        a = np.linspace(0, 2 * np.pi, around, endpoint=False) + np.pi * .75
        c, s = np.cos(a), np.sin(a)
        e = .42                                                     # a squared oval: flat face, soft edges
        x, y = np.sign(c) * np.abs(c) ** e, np.sign(s) * np.abs(s) ** e
        prof = np.c_[width * (.41 + .59 * x), (proud + under) / 2 + (proud - under) / 2 * y]
    P, N, Q = [], [], []
    for q in st:
        s, t = rim_point(sheet, q, prof[:, 0], width, sides)
        p, n, *_ = sheet.frame(s, t)
        P.append(p + n * prof[:, 1:]); N.append(n)
    P, N = np.array(P), np.array(N)
    k = len(prof)
    m = Mesh()
    along = np.linalg.norm(np.diff(P, axis=0, append=P[:1]), axis=2).max(1)
    along = np.r_[0, np.cumsum(along)][:len(st) + (1 if ring else 0)]
    girth = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[prof, prof[:1]], axis=0), axis=1))]
    attr = {}
    if relief:
        ctr = P.mean(1, keepdims=True)
        out = np.gradient(P, axis=1)
        tan = np.gradient(P, axis=0)
        nn = np.cross(out, tan)
        nn /= np.maximum(np.linalg.norm(nn, axis=-1), 1e-12)[..., None]
        nn *= np.sign(((P - ctr) * nn).sum(-1).mean())
        h, attr = relief(P, nn, np.broadcast_to(along[:len(st), None], P.shape[:2]), np.broadcast_to(prof[:, 0] / width, P.shape[:2]))
        P = P + nn * h[..., None]
    i = m.add(P, **{q: np.ravel(a) for q, a in attr.items()}).reshape(len(st), k)
    uv = np.stack(np.meshgrid(girth, along), -1)
    if ring:
        i = np.concatenate([i, i[:1]])
    cut = np.unique(np.linspace(0, len(i) - 1, pieces + 1).astype(int))
    for c, (a, b) in enumerate(zip(cut[:-1], cut[1:])):
        m.quads(i[a:b + 1], uv[a:b + 1], 10 + c, close=(False, True))
    if not ring:
        for row, f in ((0, False), (len(st) - 1, True)):
            c = m.add(P[row].mean(0))[0]
            t = [(c, i[row, (j + 1) % k], i[row, j]) for j in range(k)]
            u = [((0, 0), prof[(j + 1) % k], prof[j]) for j in range(k)]
            m.tris(t, u, 1 + f, flip=f)
    part = m.part(name, mat, {1: .3, 2: .3}, carry)
    return outward(part)


def outward(part):
    """Turns a closed part's faces outward (by its signed volume)."""
    t = part.triangles()
    a, b, c = part.v[t[:, 0]], part.v[t[:, 1]], part.v[t[:, 2]]
    if np.einsum("ij,ij->", a - part.v.mean(0), np.cross(b - part.v.mean(0), c - part.v.mean(0))) < 0:
        part.f = part.f[:, ::-1].copy()
        if part.uv is not None:
            part.uv = part.uv[:, ::-1].copy()
        tri = part.f[:, 0] == part.f[:, 1]
        if tri.any():                                    # a triangle repeats its last corner, not its first
            part.f[tri] = part.f[tri][:, [1, 2, 3, 3]]
            if part.uv is not None:
                part.uv[tri] = part.uv[tri][:, [1, 2, 3, 3]]
    return part


def basis(n, up=(0, 0, 1)):
    n = np.asarray(n, float) / np.linalg.norm(n)
    x = np.cross(up, n)
    x = x / np.linalg.norm(x) if np.linalg.norm(x) > 1e-6 else np.array([1., 0, 0])
    return x, np.cross(n, x), n


def rivet(name, p, n, across, sides=10, rings=None, carry=None, relief=None, mat=BRONZE):
    """A domed rivet head standing on a face."""
    r = across / 2
    prof = [(1.0, -.10), (.95, .22), (.62, .50)] if rings is None else \
        [(1.0, -.10)] + [(np.cos(a) ** .8, .04 + .54 * np.sin(a)) for a in np.linspace(0, np.pi / 2, rings)[:-1]]
    x, y, n = basis(n)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    m = Mesh()
    P = np.array([[p + r * q * (np.cos(b) * x + np.sin(b) * y) + n * r * h for b in a] for q, h in prof])
    top = p + n * r * .58
    attr = {}
    if relief:
        allp = np.concatenate([P.reshape(-1, 3), top[None]])
        d = allp - (p - n * r * .3)
        d /= np.linalg.norm(d, axis=1)[:, None]
        h, attr = relief(allp, d, np.r_[np.repeat([q for q, _ in prof], sides), 0.])
        allp = allp + d * h[:, None]
        P, top = allp[:-1].reshape(P.shape), allp[-1]
    i = m.add(P, **{k: v[:-1] for k, v in attr.items()}).reshape(len(prof), sides)
    c = m.add(top, **{k: v[-1:] for k, v in attr.items()})[0]
    b = m.add(p - n * .0009)[0]                   # its foot ends inside the plate
    flat = r * np.r_[1.25, 1.05, [q for q, _ in prof[2:]]]
    A = np.r_[a, 2 * np.pi]
    uv = flat[:, None, None] * np.stack([np.cos(A), np.sin(A)], -1)
    m.quads(i, uv, 0, close=(False, True))
    j = np.arange(sides)
    m.tris(np.c_[np.full(sides, c), i[-1], i[-1][(j + 1) % sides]],
           [((0, 0), uv[-1, k], uv[-1, k + 1]) for k in j], 0)
    m.tris(np.c_[np.full(sides, b), i[0][(j + 1) % sides], i[0]],
           [((0, 0), uv[0, k + 1] * .2, uv[0, k] * .2) for k in j], 1)
    return outward(m.part(name, mat, {1: .3}, carry))


def tube(name, path, up, half, mat, sides=4, carry=None, relief=None, group=None, turn=np.pi / 4, taper=None):
    """A bar along a path: `half` = (half width, half height), `up` the way its height points at each station."""
    path, up = np.asarray(path, float), np.asarray(up, float)
    tan = np.gradient(path, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    up = up - (up * tan).sum(1)[:, None] * tan
    up /= np.linalg.norm(up, axis=1)[:, None]
    side = np.cross(tan, up)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False) + turn
    k = np.ones(len(path)) if taper is None else np.asarray(taper)
    P = (path[:, None] + (half[0] * k)[:, None, None] * np.cos(a)[None, :, None] * side[:, None]
         + (half[1] * k)[:, None, None] * np.sin(a)[None, :, None] * up[:, None])
    attr = {}
    m = Mesh()
    along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    if relief:
        d = P - path[:, None]
        d /= np.linalg.norm(d, axis=-1)[..., None]
        h, attr = relief(P, d, np.broadcast_to(along[:, None], P.shape[:2]), np.broadcast_to(a, P.shape[:2]))
        P = P + d * h[..., None]
    i = m.add(P, **{q: np.ravel(v) for q, v in attr.items()}).reshape(len(path), sides)
    g = np.linalg.norm(np.array([half[0] * (np.cos(a[1]) - np.cos(a[0])), half[1] * (np.sin(a[1]) - np.sin(a[0]))]))
    uv = np.stack(np.meshgrid(np.arange(sides + 1) * g, along), -1)
    m.quads(i, uv, 0, close=(False, True))
    for row, f in ((0, False), (len(path) - 1, True)):
        c = m.add(path[row])[0]
        t = [(c, i[row, (j + 1) % sides], i[row, j]) for j in range(sides)]
        m.tris(t, [((0, 0), (g, 0), (0, g))] * sides, 1, flip=f)
    return outward(m.part(name, mat, {1: .3}, carry, group))


def ring_bar(name, path, up, half, mat, sides=5, carry=None, relief=None):
    """A closed loop of bar (a buckle's frame)."""
    path, up = np.asarray(path, float), np.asarray(up, float)
    tan = np.roll(path, -1, 0) - np.roll(path, 1, 0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    up = up - (up * tan).sum(1)[:, None] * tan
    up /= np.linalg.norm(up, axis=1)[:, None]
    side = np.cross(tan, up)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False) + np.pi / 2
    P = (path[:, None] + half[0] * np.cos(a)[None, :, None] * side[:, None]
         + half[1] * np.sin(a)[None, :, None] * up[:, None])
    along = np.r_[0, np.cumsum(np.linalg.norm(np.roll(path, -1, 0) - path, axis=1))]
    attr = {}
    m = Mesh()
    if relief:
        d = P - path[:, None]
        d /= np.linalg.norm(d, axis=-1)[..., None]
        h, attr = relief(P, d, np.broadcast_to(along[:-1, None], P.shape[:2]), np.broadcast_to(a, P.shape[:2]))
        P = P + d * h[..., None]
    i = m.add(P, **{q: np.ravel(v) for q, v in attr.items()}).reshape(len(path), sides)
    g = np.linalg.norm(P[0, 1] - P[0, 0])
    uv = np.stack(np.meshgrid(np.arange(sides + 1) * g, along), -1)
    m.quads(i, uv, 0, close=(True, True))
    return outward(m.part(name, mat, carry=carry))


def belt(name, path, out, width, thick, mat=BROWN, carry=None, relief=None, across=1, tip=False, pieces=1):
    """A strap: a flat band along a path, `out` the way its face looks. `across` faces over its width; `tip` rounds its
    far end; `pieces` cuts its long chart."""
    path, out = np.asarray(path, float), np.asarray(out, float)
    tan = np.gradient(path, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    out = out - (out * tan).sum(1)[:, None] * tan
    out /= np.linalg.norm(out, axis=1)[:, None]
    side = np.cross(tan, out)
    along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    w = np.full(len(path), width / 2)
    if tip:
        x = np.clip((along[-1] - along) / (width * .42), 0, 1)
        w = w * np.maximum(np.sqrt(1 - (1 - x) ** 2), .34)
    x = np.linspace(-1, 1, across + 1)
    face = path[:, None] + (w[:, None] * x)[..., None] * side[:, None]
    F, B = face + out[:, None] * thick / 2, face - out[:, None] * thick / 2
    attr = {}
    if relief:
        X = np.broadcast_to(x, face.shape[:2])
        h, attr = relief(F, np.broadcast_to(out[:, None], F.shape), np.broadcast_to(along[:, None], X.shape), X)
        F = F + out[:, None] * h[..., None]
    m = Mesh()
    fi = m.add(F, **{q: np.ravel(v) for q, v in attr.items()}).reshape(face.shape[:2])
    bi = m.add(B).reshape(face.shape[:2])
    uv = np.stack(np.meshgrid(x * width / 2, along), -1)
    cut = np.unique(np.linspace(0, len(path) - 1, pieces + 1).astype(int))
    for k, (a, b) in enumerate(zip(cut[:-1], cut[1:])):
        m.quads(fi[a:b + 1], uv[a:b + 1], k)
    n = len(cut) - 1
    m.quads(bi, uv, n, flip=True)
    e = np.stack(np.meshgrid([0, thick], along), -1)
    m.quads(np.c_[bi[:, 0], fi[:, 0]], e, n + 1)
    m.quads(np.c_[fi[:, -1], bi[:, -1]], e, n + 2)
    end = np.stack(np.meshgrid(x * width / 2, [0, thick]), -1)
    m.quads(np.stack([bi[0], fi[0]]), end, n + 3)
    m.quads(np.stack([fi[-1], bi[-1]]), end, n + 4)
    return outward(m.part(name, mat, {n: .3, n + 1: .6, n + 2: .6, n + 3: .5, n + 4: .5}, carry))


# ---- the charts' sheet ----
def pack(parts, size, margin):
    """Lays every chart of every part on one square sheet of `size` pixels, all at one density (times each chart's own
    scale), as dense as fits. Sets part.st (per corner, 0 to 1, v up) and returns pixels per metre."""
    charts = []
    for p in parts:
        for c in np.unique(p.chart):
            sel = p.chart == c
            u = p.uv[sel]
            lo, hi = u.reshape(-1, 2).min(0), u.reshape(-1, 2).max(0)
            charts.append((p, sel, lo, (hi - lo) * p.scale.get(int(c), 1.0), p.scale.get(int(c), 1.0)))

    def attempt(density):
        rects = []
        for k, (_, _, _, wh, _) in enumerate(charts):
            w, h = np.ceil(wh * density) + 2 * margin
            rects.append((k, max(w, h), min(w, h)))                             # lying down
        rects.sort(key=lambda r: (-r[2], -r[1]))
        sky = [(0, 0, size)]                                                    # skyline: x, y, width
        out = {}
        for k, w0, h0 in rects:
            best = None
            for turned, (w, h) in enumerate(((w0, h0), (h0, w0))):
                for i in range(len(sky)):
                    x = sky[i][0]
                    if x + w > size:
                        break
                    y, j, left = 0, i, w
                    while left > 0:
                        y = max(y, sky[j][1]); left -= sky[j][2]; j += 1
                    if y + h <= size and (best is None or (y + h, x) < best[0]):
                        best = ((y + h, x), x, y, w, h, turned)
            if best is None:
                return None
            _, x, y, w, h, turned = best
            out[k] = (x, y, w, h, not turned)             # its long side lies along x
            new = []
            for sx, sy, sw in sky:
                a, b = sx, sx + sw
                if b <= x or a >= x + w:
                    new.append((sx, sy, sw))
                else:
                    if a < x:
                        new.append((a, sy, x - a))
                    if b > x + w:
                        new.append((x + w, sy, b - x - w))
            new.append((x, y + h, w))
            sky = sorted(new)
        return out
    lo, hi = 100., 20000.
    while hi - lo > 5:
        mid = (lo + hi) / 2
        if attempt(mid):
            lo = mid
        else:
            hi = mid
    place = attempt(lo)
    for p in parts:
        p.st = np.zeros_like(p.uv)
    for k, (p, sel, a, wh, sc) in enumerate(charts):
        x, y, w, h, along = place[k]
        u = (p.uv[sel] - a) * sc * lo + margin
        if (wh[0] >= wh[1]) != along:                         # a quarter turn that keeps the chart's hand
            u = np.stack([u[..., 1], wh[0] * lo + 2 * margin - u[..., 0]], -1)
        p.st[sel] = (u + [x, y]) / size
    return lo
