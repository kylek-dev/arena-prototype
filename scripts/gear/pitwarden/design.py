"""The Pitwarden: the Gladiator's large shoulder guard, right shoulder, from the smith's kit (concept 1, ADR 0129).

`parts(dense, body)` gives the whole piece: `dense` False is the game mesh, True the one with the smith's marks.
Space: +X outward (the right shoulder mirrored), -Y front, Z up, metres; `build.py` mirrors it onto the right."""
import os
import sys

import numpy as np
from scipy.interpolate import PchipInterpolator, interp1d
from scipy.ndimage import gaussian_filter1d
from scipy.spatial import ConvexHull, cKDTree

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import smithkit as k
from smithkit import dents, dishes, fbm, noise, smooth

import form

BOWS, SHARED, CAMERA = form.load()
_rows = PchipInterpolator(np.arange(1, 8), np.vstack([BOWS[1:], 2 * BOWS[6] - BOWS[5]]), axis=0)
_behind = PchipInterpolator(np.arange(1, 8), np.r_[form.BEHIND[1:], 2 * form.BEHIND[6] - form.BEHIND[5]])
DOME, PLATES = "guard_dome", ["guard_plate_1", "guard_plate_2", "guard_plate_3"]
GAP = .0062                   # from a plate's face down to the face of the plate it covers
TUCK = .0024                  # and its hidden top lies this much deeper, to stay under when the plates slide


def rows(sig):
    """The bow at a place down the guard: 0 ridge top, 1 valley, 3 dome's rim, 4 to 6 the plates' rims."""
    sig = np.asarray(sig, float)
    ridge = BOWS[0] + sig[..., None] * (BOWS[1] - BOWS[0])
    # a hollow flare up to the ridge
    ridge = ridge + (np.array([0, 0, 0, -.006, 0, 0, 0]) * (4 * sig * (1 - sig))[..., None])
    return np.where((sig < 1)[..., None], ridge, _rows(np.maximum(sig, 1)))


def surface(sig, t, pad=0.0):
    """The guard's own face. `t` -1 back end to 1 front end; `pad` metres more beyond both ends."""
    sig, t = np.broadcast_arrays(np.asarray(sig, float), np.asarray(t, float))
    soft = .16 * smooth(sig, .0, .5) * (1 - smooth(sig, 1.6, 2.2))         # the valley is a hollow, not a crease
    out = 0
    for off, w in ((-1, .25), (0, .5), (1, .25)):
        r = rows(sig + off * soft)
        turn = pad / r[..., 4]
        a = np.where(t >= 0, t * (r[..., 5] + turn), t * (r[..., 6] + turn))
        cy, p, yaw, droop = SHARED
        e = np.stack([np.sin(r[..., 2]), 0 * a, np.cos(r[..., 2])], -1)
        f = np.array([yaw, -1.0, droop]) / np.linalg.norm([yaw, -1.0, droop])
        q = lambda v: np.sign(v) * np.maximum(np.abs(v), 1e-9) ** p
        c = np.stack([r[..., 0], cy + _behind(np.maximum(sig + off * soft, 1)), r[..., 1]], -1)
        out = out + w * (c + (r[..., 3] * q(np.cos(a)))[..., None] * e + (r[..., 4] * q(np.sin(a)))[..., None] * f)
    return out


def sunk(sig, t, depth, pad=0.0):
    e = 2e-3
    n = np.cross(surface(sig, t + e, pad) - surface(sig, t - e, pad), surface(sig + e, t, pad) - surface(sig - e, t, pad))
    n /= np.linalg.norm(n, axis=-1)[..., None]
    return surface(sig, t, pad) - n * np.asarray(depth)[..., None]


# the concept's lines run down the middle of the bronze: the plates reach half a rim further
HALF = k.RIM_WIDTH / 2
# and the dome's front and back edges run straight from the ridge to the corner, not hollow
STRAIGHT = .013


def _dome(s, t):
    """The ridge runs down to nothing at both its ends, so its rim meets the one of the front (and back) edge there."""
    s, t = np.broadcast_arrays(np.asarray(s, float), np.asarray(t, float))
    u = 2 * t - 1
    s0 = .31 * np.clip((np.abs(u) - .70) / .30, 0, 1.1) ** 2.4
    sig = 3 * (s0 + (1 - s0) * s)
    return surface(sig, u, STRAIGHT * np.sin(np.pi * np.clip((sig - 1) / 2, 0, 1) ** 1.7))


dome = k.grown(k.Sheet(_dome), HALF)


def _plate(i):
    top, end = 1.70 + i, 3.0 + i
    lap = (2.0 + i - top) / (end - top)

    def at(s, t):
        sig = top + s * (end - top)
        wide = .95 + .05 * smooth(s, lap, 1)
        return sunk(sig, (2 * t - 1) * wide, GAP * (1 - np.clip((s - lap) / (1 - lap), 0, None)) + TUCK * np.clip(1 - s / lap, 0, 1))
    sh = k.grown(k.Sheet(at), HALF, top=False)
    sh.lap = lap
    return sh


plates = [_plate(i) for i in (1, 2, 3)]
LEATHER_FROM, LEATHER_TO = 1.95, 6.62
_leather_depth = lambda sig: np.interp(sig, [1.95, 2.6, 2.8, 5.6, 6.0, 6.6], [.0066, .0124, .0128, .0128, .0098, .0080])


def _backing(s, t):
    sig = LEATHER_FROM + s * (LEATHER_TO - LEATHER_FROM)
    pad = .0225
    return sunk(sig, 2 * t - 1, _leather_depth(sig), pad)


backing = k.Sheet(_backing)


def carried(sig):
    """Which plate the leather rides at a height: it bends between them."""
    w = np.stack([np.interp(sig, [2.9, 3.6], [1, 0]), np.interp(sig, [2.9, 3.6, 4.6], [0, 1, 0]),
                  np.interp(sig, [3.6, 4.6, 5.6], [0, 1, 0]), np.interp(sig, [4.6, 5.6], [0, 1])], -1)
    return {n: w[..., i].ravel() for i, n in enumerate([DOME] + PLATES)}


# ---- things placed where the concept draws them ----
def _camera():
    az, el, _, dist, *_, tx, ty, tz = CAMERA
    d = np.array([-np.sin(az) * np.cos(el), -np.cos(az) * np.cos(el), np.sin(el)])
    return (np.array([tx, ty, tz]) + d * dist) * [-1, 1, 1]


_seen = {}


def pick(sheet, px):
    """The (s, t) of a sheet that the concept shows at a pixel."""
    if id(sheet) not in _seen:
        _seen[id(sheet)] = _look(sheet)
    S, T, at, depth = _seen[id(sheet)]
    d = np.linalg.norm(at - np.asarray(px), axis=-1)
    front = np.where(d < d.min() + 3, depth + d * 1e-5, 1e9)          # the nearer face where two lie on one line
    i = np.unravel_index(front.argmin(), d.shape)
    return S[i], T[i]


def _look(sheet):
    S, T = np.meshgrid(np.linspace(0, 1, 500), np.linspace(0, 1, 500), indexing="ij")
    p, n, *_ = sheet.frame(S, T)
    at = form.project(p, CAMERA)
    at[((_camera() - p) * n).sum(-1) < 0] = 1e9
    return S, T, at, np.linalg.norm(p - _camera(), axis=-1)


L, S = k.RIVET_LARGE, k.RIVET_SMALL
RIVETS = [(None, (655, 558), L, True), (None, (758, 467), L, True), (None, (257, 378), S, False),
          (0, (541, 618), L, True), (0, (210, 510), S, False), (1, (447, 721), L, True), (1, (169, 648), S, False),
          (2, (395, 837), L, True), (2, (142, 797), S, False)]
CUT = [(424, 452), (455, 425), (490, 398), (520, 377), (548, 354), (585, 335), (620, 312), (645, 293), (669, 277)]
CRACKS = [[(548, 352), (520, 347), (503, 341)], [(590, 330), (580, 312), (573, 299)], [(540, 365), (548, 385), (554, 402)],
          [(605, 322), (618, 330), (625, 338)]]
STAPLES = [((455, 377), (515, 437)), ((533, 313), (595, 376)), ((597, 272), (653, 328))]


def _line(px, step=.0003):
    """A drawn line laid on the dome: dense points and their place along it, 0 to 1."""
    st = np.array([pick(dome, q) for q in px])
    st = interp1d(np.linspace(0, 1, len(st)), st, axis=0)(np.linspace(0, 1, 60))
    st = gaussian_filter1d(st, 1.0, axis=0, mode="nearest")
    p = dome.at(st[:, 0], st[:, 1])
    a = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    u = np.linspace(0, a[-1], int(a[-1] / step))
    return interp1d(a, p, axis=0)(u), u / a[-1], interp1d(a, st, axis=0)(u)


_cache = {}


def lines():
    if not _cache:
        _cache["cut"] = _line(CUT)
        _cache["cracks"] = [_line(c) for c in CRACKS]
    return _cache


def gouges(p, n, seed, count, long=(.003, .011), wide=.0004, deep=.0003):
    """Short sharp strokes left by blades: metres of depth, and how fresh the metal in them is."""
    rng = np.random.default_rng(seed)
    q = p.reshape(-1, 3)
    m = n.reshape(-1, 3)
    h, a = np.zeros(len(q)), np.zeros(len(q))
    tree = cKDTree(q)
    for _ in range(count):
        i = rng.integers(len(q))
        d = rng.normal(size=3) * [1, 1, .6]
        d -= m[i] * (d @ m[i])
        d /= np.linalg.norm(d)
        l, w = rng.uniform(*long), wide * rng.uniform(.6, 1.5)
        j = np.array(tree.query_ball_point(q[i], l), int)
        r = q[j] - q[i]
        x = r @ d / l
        y = np.linalg.norm(r - (r @ d)[:, None] * d - (r @ m[i])[:, None] * m[i], axis=1)
        ww = w * np.sqrt(np.clip(1 - x * x, 0, 1)) + 1e-9
        g = np.clip(1 - (y / ww) ** 2, 0, 1) * (np.abs(x) < 1)
        lip = np.exp(-((y - ww * 1.5) / (ww * .7)) ** 2) * (np.abs(x) < 1) * .35
        h[j] += -deep * g + deep * lip
        a[j] = np.maximum(a[j], np.maximum(g, lip))
    return h.reshape(p.shape[:-1]), a.reshape(p.shape[:-1])


def steel_relief(seed, marks, cut=False):
    def relief(p, n, s, t):
        big = fbm(p, .055, 3, 3)
        e = .65 * dents(p, .024, 5) + .35 * dents(p, .011, 6)
        h = .0011 * big + .0015 * (e - .6) + .00016 * (dents(p, .0068, 8) - .6) + .00016 * fbm(p, .009, 7, 3)
        nick, fresh = gouges(p, n, seed, marks)
        h = h + nick
        a = dict(nick=fresh, dish=e, cut=np.zeros(h.shape), lip=np.zeros(h.shape))
        if cut:
            q = p.reshape(-1, 3)
            for i, (line, u, _) in enumerate([lines()["cut"]] + lines()["cracks"]):
                d, j = cKDTree(line).query(q, distance_upper_bound=.03)
                ok = np.isfinite(d)
                uu = u[np.minimum(j, len(u) - 1)]
                w = (.0021 if i == 0 else .0007) * np.sin(np.pi * np.clip(uu, .015, .985)) ** (.55 if i == 0 else .8)
                w = w * (1 + .55 * noise(q, .006, 21) + .3 * noise(q, .0022, 22))
                d = np.where(ok, d, 1)
                open_ = 1 - smooth(d, w * .72, w * 1.12)
                lip = np.exp(-((d - w * 1.45) / (.0009 if i == 0 else .0004)) ** 2) * np.clip(.65 + .8 * noise(q, .0045, 23), .1, 1.6)
                dent = np.exp(-(d / .013) ** 2) * (.0011 if i == 0 else 0) * np.sin(np.pi * uu)
                b = (-.0023 if i == 0 else -.0009) * open_ + (.0010 if i == 0 else .00045) * lip * (1 - open_) - dent
                h = h + np.where(ok, b, 0).reshape(h.shape)
                a["cut"] = np.maximum(a["cut"], np.where(ok, open_ * (1 if i == 0 else .7), 0).reshape(h.shape))
                a["lip"] = np.maximum(a["lip"], np.where(ok, lip * (1 - open_), 0).reshape(h.shape))
        return h, a
    return relief


def bronze_relief(P, nn, along, q):
    e, _ = dishes(P, .0078, 11)
    f, _ = dishes(P, .0046, 12)
    h = .00062 * (e - .45) + .00016 * (f - .45) + .00035 * noise(P, .02, 13)
    return h, dict(dish=e)


def rivet_relief(P, d, q):
    e, _ = dishes(P, .0052, 14)
    return .00034 * (e - .5) * (1 - .3 * np.asarray(q)) + .0001 * noise(P, .003, 15), dict(dish=e)


def iron_relief(P, d, a, b):
    e, _ = dishes(P, .0062, 16)
    return .0003 * (e - .5) + .00022 * fbm(P, .004, 17, 3), dict(dish=e)


# ---- the leather's stitching ----
def stitch_places():
    """Along the leather's free edge, back end down, round the bottom, up the front: (side, along)."""
    out = []
    for side in ("back", "bottom", "front"):
        u = np.linspace(0, 1, 400)
        s, t = {"back": (u, 0 * u), "bottom": (0 * u + 1, u), "front": (1 - u, 0 * u + 1)}[side]
        a = np.r_[0, np.cumsum(np.linalg.norm(np.diff(backing.at(s, t), axis=0), axis=1))]
        ends = (.013, .010) if side == "back" else (.010, .013) if side == "front" else (.010, .010)
        n = max(int(round((a[-1] - sum(ends)) / k.STITCH_STEP)), 2)
        out += [(side, np.interp(x, a, u)) for x in np.linspace(ends[0], a[-1] - ends[1], n)]
    return out


def edge_point(side, u, d, h, slide=0.0):
    """A point `d` in from the leather's edge and `h` off its face, `slide` metres further along."""
    s, t = {"back": (u, 0.), "bottom": (1., u), "front": (1 - u, 1.)}[side]
    _, _, ls, lt = backing.frame(s, t)
    ds, dt = {"back": (slide / ls, d / lt), "bottom": (-d / ls, slide / lt), "front": (-slide / ls, -d / lt)}[side]
    p, n, *_ = backing.frame(np.clip(s + ds, -.02, 1.02), t + dt)
    return p + n * h, n, s


def stitches(dense):
    out = []
    rng = np.random.default_rng(4)
    for i, (side, u) in enumerate(stitch_places()):
        lean = .0075 * rng.uniform(.75, 1.3)
        run = [(.0078, -.0006, 0), (.0058, .0012, .25), (.0002, .0012, .85), (-.0010, -.0018, 1.), (.0012, -.0046, 1.1)]
        if not dense:
            run = [run[0], run[1], run[2], run[4]]
            run[2] = (-.0004, .0009, .9)
        pts = [edge_point(side, u, d, h, lean * (x - .5)) for d, h, x in run]
        path, up = np.array([p[0] for p in pts]), np.array([p[1] for p in pts])
        edge_out = path[-2 if dense else 2] - path[0]
        up = up + edge_out / np.linalg.norm(edge_out) * np.array([0, 0, .3, 3, 1] if dense else [0, 0, .8, 1])[:, None]
        thick = k.THREAD * rng.uniform(.9, 1.2)
        if dense:
            x = np.linspace(0, 1, len(path))
            y = np.linspace(0, 1, 42)
            path = gaussian_filter1d(interp1d(x, path, axis=0)(y), 1.6, axis=0, mode="nearest")
            up = interp1d(x, up, axis=0)(y)
        sig = LEATHER_FROM + pts[1][2] * (LEATHER_TO - LEATHER_FROM)
        carry = {n: np.repeat(w, 1) for n, w in carried(np.array([sig])).items()}

        def twist(P, d, a, b):
            ply = np.abs(np.sin(b * 1.0 + a / .0052 * np.pi))                 # two plies laid round each other
            return .00034 * (ply - .6), dict(dish=ply)
        part = k.tube(f"stitch_{i}", path, up, (thick * 1.15, thick), k.THREADS, sides=14 if dense else 3,
                      relief=twist if dense else None, group="stitches", turn=np.pi / 2)
        part.carry = {n: np.full(len(part.v), w[0]) for n, w in carry.items() if w[0] > 0}
        out.append(part)
    return out


def leather_relief(p, n, s, t):
    holes = np.array([edge_point(side, u, .0070, 0, -.0075 * .45)[0] for side, u in stitch_places()])
    d, _ = cKDTree(holes).query(p.reshape(-1, 3))
    d = d.reshape(p.shape[:-1])
    pull = np.exp(-(d / .0034) ** 2)
    h = .0007 * fbm(p, .02, 31, 3) - .0011 * pull - .0014 * np.exp(-(d / .0011) ** 2)
    _, _, ls, lt = backing.frame(s, t)
    edge = np.minimum(np.minimum(t, 1 - t) * lt, np.where(s > .5, (1 - s) * ls, 1))
    h = h - .0011 * np.exp(-(edge / .0014) ** 2)
    return h, dict(hole=np.exp(-(d / .0012) ** 2), pull=pull, edge=np.exp(-(edge / .003) ** 2))


# ---- the strap over the body ----
STRAP_LEAVES = (772, 556)     # where the concept shows it come from under the dome
HELD = .045                   # metres of it hidden under the dome, at both ends
STRAP_LOW = 1.215             # how high it passes under the other arm
def strap_line(body, clear=.0115, step=.004):
    """The taut way from under the dome's front edge across the chest, under the other arm and up the back: on the
    plane through its three holds, the torso's hull, `clear` metres off the skin. `body`: vertices of the torso (this
    module's space) and triangles."""
    v, tri = body
    q = np.linspace(1.2, 2.9, 200)
    seen = form.project(surface(q, 0 * q + 1), CAMERA)
    sig = q[np.linalg.norm(seen - STRAP_LEAVES, axis=1).argmin()]          # where the concept's strap comes out
    under = np.linspace(.70, 1.04, 30)
    hold = [sunk(0 * under + sig, m * under, 0 * under + .0070) for m in (1, -1)]
    p1, p2 = hold[0][-1], hold[1][-1]
    low = np.array([-.17, .055, STRAP_LOW])
    n = np.cross(p1 - low, p2 - low)
    n /= np.linalg.norm(n)
    x = (p1 + p2) / 2 - low
    x /= np.linalg.norm(x)
    y = np.cross(n, x)
    d = (v - low) @ n
    pts = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        i, j = tri[:, a], tri[:, b]
        c = d[i] * d[j] < 0
        i, j = i[c], j[c]
        w = (d[i] / (d[i] - d[j]))[:, None]
        pts.append(v[i] * (1 - w) + v[j] * w)
    q = np.concatenate(pts)
    q2 = np.c_[(q - low) @ x, (q - low) @ y]
    ctr = q2.mean(0)
    h = q2[ConvexHull(q2).vertices]
    # off the skin by `clear`, then taut with both holds
    ang = np.linspace(0, 2 * np.pi, 24, endpoint=False)
    h = (h[:, None] + clear * np.c_[np.cos(ang), np.sin(ang)]).reshape(-1, 2)
    a, b = [np.array([(p - low) @ x, (p - low) @ y]) for p in (p1, p2)]
    h = np.vstack([h[h[:, 0] < min(a[0], b[0]) - .004], a, b])
    loop = h[ConvexHull(h).vertices]
    ia, ib = [int(np.argmin(np.linalg.norm(loop - e, axis=1))) for e in (a, b)]
    m = len(loop)
    fwd = [loop[(ia + i) % m] for i in range((ib - ia) % m + 1)]
    back = [loop[(ia - i) % m] for i in range((ia - ib) % m + 1)]
    run = np.array(max((fwd, back), key=len))
    run = np.concatenate([hold[0][:-1], low + run[:, :1] * x + run[:, 1:] * y, hold[1][::-1][1:]])
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(run, axis=0), axis=1))]
    u = np.linspace(0, al[-1], int(al[-1] / step))
    path = gaussian_filter1d(interp1d(al, run, axis=0)(u), 3.5, axis=0, mode="nearest")
    t3 = np.gradient(path, axis=0)
    t3 /= np.linalg.norm(t3, axis=1)[:, None]
    out = np.cross(t3, n)
    out *= np.sign((out * (path - v.mean(0))).sum(1))[:, None]
    held = [np.linalg.norm(np.diff(e, axis=0), axis=1).sum() for e in hold]
    out[u < held[0]] = np.cross(surface(sig, 1.01) - surface(sig, .99), surface(sig + .01, 1.) - surface(sig - .01, 1.))
    out[u > al[-1] - held[1]] = np.cross(surface(sig, -.99) - surface(sig, -1.01), surface(sig + .01, -1.) - surface(sig - .01, -1.))
    out /= np.linalg.norm(out, axis=1)[:, None]
    free = (u > held[0] + .03) & (u < al[-1] - held[1] - .03)
    # lean its face to the skin's
    fn = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    fc = v[tri].mean(1)
    near = cKDTree(fc).query_ball_point(path, .035)
    lean = np.array([fn[i].sum(0) if i else out[j] for j, i in enumerate(near)])
    lean /= np.maximum(np.linalg.norm(lean, axis=1), 1e-9)[:, None]
    lean = np.where((((lean * out).sum(1) > .2) & free)[:, None], lean, out)
    out = gaussian_filter1d(.35 * out + .65 * lean, 6, axis=0, mode="nearest")
    t3 = np.gradient(path, axis=0)
    t3 /= np.linalg.norm(t3, axis=1)[:, None]
    out -= (out * t3).sum(1)[:, None] * t3
    out /= np.linalg.norm(out, axis=1)[:, None]
    # keep both of its edges off the skin
    normals = np.zeros_like(v)
    for c in range(3):
        np.add.at(normals, tri[:, c], fn)
    normals /= np.maximum(np.linalg.norm(normals, axis=1), 1e-12)[:, None]
    tree = cKDTree(v)
    side = np.cross(t3, out)
    for _ in range(40):
        lack = np.zeros(len(path))
        for x_ in (-1, -.5, 0, .5, 1):
            e = path + side * x_ * k.STRAP[0] / 2 - out * k.STRAP[1] / 2
            d_, i = tree.query(e, 4)
            gap = np.einsum("nkj,nkj->nk", e[:, None] - v[i], normals[i]).min(1)
            lack = np.maximum(lack, np.where((d_[:, 0] < .06) & (u > held[0]) & (u < al[-1] - held[1]), clear * .62 - gap, 0))
        if lack.max() < 2e-4:
            break
        path = path + out * gaussian_filter1d(np.clip(lack, 0, .004), 5, mode="nearest")[:, None]
    return path, out


BUCKLE_AT = .124              # metres along the strap from its hidden front end


def strap_parts(line, dense):
    """The strap, its loose end through the buckle, the frame and the pin."""
    path, out = line
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    P, O = interp1d(al, path, axis=0), interp1d(al, out, axis=0)
    w, th = k.STRAP
    n = 700 if dense else 46

    def worn(holes):
        def relief(p, o, a, x):
            h = .0005 * fbm(p, .025, 41, 3) - .0011 * np.exp(-((1 - np.abs(x)) * w / 2 / .0016) ** 2)
            hole = np.zeros(p.shape[:2])
            for c in holes:
                hole = np.maximum(hole, 1 - smooth(np.hypot(a - c, x * w / 2), .0014, .0022))
            return h - .0022 * hole, dict(hole=hole, edge=np.exp(-((1 - np.abs(x)) * w / 2 / .003) ** 2))
        return relief
    u = np.linspace(0, al[-1], n)
    parts = [k.belt("strap", P(u), O(u), w, th, relief=worn([BUCKLE_AT - .034]) if dense else None,
                    across=36 if dense else 1, pieces=1 if dense else 5)]
    s0, s1 = BUCKLE_AT - .017, BUCKLE_AT + .072
    u = np.linspace(s0, s1, 200 if dense else 9)
    lift = th * 1.02 + .0004
    parts.append(k.belt("strap_end", P(u) + O(u) * lift, O(u), w * .97, th,
                        relief=worn([.0155, .039]) if dense else None, across=36 if dense else 2, tip=True))
    # the frame: a squared loop lying over both
    m = 160 if dense else 20
    a = np.linspace(0, 2 * np.pi, m, endpoint=False) + np.pi / m
    c, s = np.cos(a), np.sin(a)
    r = (np.abs(c) ** 4.5 + np.abs(s) ** 4.5) ** (-1 / 4.5)
    x, y = .0218 * r * c, .0232 * r * s
    at = BUCKLE_AT + y
    tan = np.gradient(path, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    T = interp1d(al, tan, axis=0)
    lift = th * 1.5 + .0032
    ring = P(at) + np.cross(T(at), O(at)) * x[:, None] + O(at) * lift
    parts.append(k.ring_bar("buckle", ring, O(at), (.0030, .0026), k.IRON, sides=24 if dense else 5,
                            relief=iron_relief if dense else None))
    v = np.linspace(-.0245, -.0030, 40 if dense else 4)
    h = lift + np.interp(v, [-.0245, -.021, -.012, -.003], [.0030, .0033, -.0002, -.0042])
    parts.append(k.tube("pin", P(BUCKLE_AT + v) + O(BUCKLE_AT + v) * h[:, None], O(BUCKLE_AT + v), (.0022, .0019), k.IRON,
                        sides=16 if dense else 5, relief=iron_relief if dense else None,
                        taper=np.interp(v, [-.0245, -.008, -.003], [1.15, .95, .6])))
    return parts


# ---- all of it ----
CORNER_LOW, CORNER_DENSE = [np.pi / 4], np.linspace(0, np.pi / 2, 14)


def guard(dense):
    """Everything but the strap."""
    out = []
    lin = lambda n: np.linspace(0, 1, n)
    if dense:
        rows_, cols = lin(560), lin(640)
    else:
        rows_, cols = np.array([0, .14, .26, .33, .40, .49, .58, .67, .76, .85, .93, 1.]), np.r_[0, .012, .035, lin(31)[2:-2], .965, .988, 1]
    out.append(k.plate("dome", dome, rows_, cols, relief=steel_relief(1, 26, True) if dense else None,
                       inner_rows=lin(80) if dense else np.array([0, .14, .26, .33, .40, .55, .76, 1.])))
    out.append(k.rim("dome_rim", dome, ("back", "bottom", "front", "top"), lin(380) if dense else rows_[[0, 2, 3, 4, 6, 8, 9, 10, 11]],
                     lin(440) if dense else cols, CORNER_DENSE if dense else CORNER_LOW, around=56 if dense else None,
                     relief=bronze_relief if dense else None, pieces=1 if dense else 4))
    for p in out:
        p.carry = {DOME: np.ones(len(p.v))}
    for i, sh in enumerate(plates):
        r = lin(170) if dense else np.array([0, sh.lap, (1 + sh.lap) / 2, 1.])
        c = lin(620) if dense else lin(25)
        a = k.plate(f"plate_{i + 1}", sh, r, c, relief=steel_relief(5 + i, 7) if dense else None,
                    inner_rows=lin(30) if dense else np.array([0, 1.]), shown=(sh.lap * .75, 1))
        b = k.rim(f"plate_{i + 1}_rim", sh, ("back", "bottom", "front"), lin(160) if dense else r[1:] * 1.0, lin(430) if dense else c,
                  CORNER_DENSE if dense else CORNER_LOW, around=56 if dense else None,
                  relief=bronze_relief if dense else None)
        for p in (a, b):
            p.carry = {PLATES[i]: np.ones(len(p.v))}
        out += [a, b]
    for j, (on, px, size, both) in enumerate(RIVETS):
        sh = dome if on is None else plates[on]
        s, t = pick(sh, px)
        for m, tt in enumerate((t, 1 - t) if both else (t,)):
            p, n, *_ = sh.frame(s, tt)
            r = k.rivet(f"rivet_{j}_{m}", p, n, size, sides=72 if dense else 9, rings=26 if dense else None,
                        relief=rivet_relief if dense else None)
            r.carry = {DOME if on is None else PLATES[on]: np.ones(len(r.v))}
            r.group = "rivets"
            out.append(r)
    # one behind the ridge, half hidden, as drawn
    p, n, *_ = dome.frame(.365, .47)
    r = k.rivet("rivet_v", p, n, S, sides=72 if dense else 9, rings=26 if dense else None,
                relief=rivet_relief if dense else None)
    r.carry, r.group = {DOME: np.ones(len(r.v))}, "rivets"
    out.append(r)
    # staples over the cut
    for j, (a, b) in enumerate(STAPLES):
        sa, sb = np.array(pick(dome, a)), np.array(pick(dome, b))
        u = np.linspace(0, 1, 60 if dense else 6)
        x = np.linspace(-.02, 1.02, len(u)) if dense else np.array([-.01, .015, .33, .67, .985, 1.01])
        st = sa + (sb - sa) * x[:, None]
        p, n, *_ = dome.frame(st[:, 0], st[:, 1])
        h = np.interp(x, [-.02, -.005, .06, .35, .65, .94, 1.005, 1.02], np.array([-2.6, -.6, 1.3, 1.9, 1.9, 1.3, -.6, -2.6]) * 1e-3)
        t = k.tube(f"staple_{j}", p + n * h[:, None], n, (.0019, .00145), k.IRON, sides=18 if dense else 4,
                   relief=iron_relief if dense else None, group="staples",
                   taper=np.interp(x, [0, .1, .9, 1], [1.25, 1., 1., 1.25]))
        t.carry = {DOME: np.ones(len(t.v))}
        out.append(t)
    # the leather
    r = lin(560) if dense else np.array([0, .22, .39, .50, .60, .70, .80, .90, .955, 1.])
    c = lin(640) if dense else np.r_[0, .045, np.linspace(.11, .89, 17), .955, 1]
    inner = lin(90) if dense else r[[0, 1, 2, 4, 6, 7, 9]]
    b = k.plate("backing", backing, r, c, thick=k.LEATHER, mat=k.OXBLOOD, inner_rows=inner,
                relief=leather_relief if dense else None, shown=(.88, 1), shown_t=.15, inner_scale=.42)
    sig = np.r_[np.repeat(LEATHER_FROM + r * (LEATHER_TO - LEATHER_FROM), len(c)),
                np.repeat(LEATHER_FROM + inner * (LEATHER_TO - LEATHER_FROM), len(c))]
    b.carry = carried(sig)
    out.append(b)
    return out + stitches(dense)
