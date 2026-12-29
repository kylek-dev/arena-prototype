"""The chest: a sleeveless coat of soot-dark mail to the middle of the thigh, a mail collar over the shoulders, and over
the coat the burnt orange tabard with its black sun, front and back."""
from base import *
import reliefs

from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates
from scipy.spatial import cKDTree

HIDES = {"body": ["Body_Chest with:shirt"], "tunic": [":1"], "breeches": [":1"]}
# how far the hammer on her back stands off it; and the one cut whose ends reach into the collar stays inside it
TELLS = {"behind": .025, "tuck": {"what": "Hair_Shag*", "from": .045, "wide": .105, "line": [[1.590, .200], [1.562, .0985], [1.500, .0985]]}}


@lru_cache(None)
def shell():
    """The mail over her trunk: her outline's hollows spanned, its arms cut away at the shoulder."""
    b, t = body(), trunk()

    def keep(p):
        a = np.abs(angle(p))
        neck = np.interp(a, [0, .5, 1.0, 1.6, np.pi], [1.440, 1.455, 1.485, 1.500, 1.490])
        return np.minimum.reduce([p[:, 2] - 1.076, neck - p[:, 2], .184 - np.abs(p[:, 0])])

    def off(p):
        r = p - [0, .055, 0]
        have, a = np.hypot(r[:, 0], r[:, 1]), np.arctan2(r[:, 0], -r[:, 1])
        want = t.w.r(TOP - p[:, 2], a) + belly(p[:, 2])
        lift = np.clip((want - have) * np.interp(np.abs(np.cos(a)), [0, .5], [.92, .97]), .0044, .044)
        x = smooth(p[:, 2], 1.445, 1.40)
        return lift * x + (1 - x) * .0085
    return Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Trunks"], keep, off, ease=3)


# ---- the mantle: mail over the shoulders, above the tabard ----
MID = np.array([0, .045, 1.36])                  # it is measured from here: round her, and up from the level
DROP = ([0, .35, .7, 1.05, 1.5, 2.0, 2.5, 2.85, np.pi], [1.374, 1.379, 1.400, 1.425, 1.430, 1.430, 1.420, 1.408, 1.403])
REACH = .178                                     # and no further out over the shoulder than this
NA, UP = 144, np.radians(np.arange(-24, 86, 2.))


@lru_cache(None)
def mantle():
    """How far from MID its face lies, by angle round her and up; and the angle up at which it ends below and at the neck."""
    import tunic
    g = robe()
    c = [cloud_of(s, lambda p: (p[:, 2] > 1.26) & (np.abs(p[:, 0]) < .22)) for s in (shell(), tunic.shell())]
    for o, back in ((FRONT, False), (BACK, True)):
        x, z = np.meshgrid(np.linspace(-15.4, 15.4, 60), np.linspace(126, 146, 50))
        c.append(g.at(g.by_x(x[0] / 100, np.full(60, 1.34), back)[None] + 0 * z, z / 100, .0094).reshape(-1, 3))
    d = np.concatenate(c) - MID
    r = np.linalg.norm(d, axis=1)
    a = np.linspace(-np.pi, np.pi, NA, endpoint=False)
    u = np.stack([np.sin(a)[:, None] * np.cos(UP), -np.cos(a)[:, None] * np.cos(UP), 0 * a[:, None] + np.sin(UP)], -1)
    t = cKDTree(d / r[:, None])
    R = np.array([[r[i].max() if i else np.nan for i in row] for row in t.query_ball_point(u, .030)])
    for i in range(NA):
        ok = np.isfinite(R[i])
        R[i] = np.interp(UP, UP[ok], R[i][ok])
    R = np.maximum(gaussian_filter(R, (3, 1.6), mode=("wrap", "nearest")), gaussian_filter(R, (1.2, .8), mode=("wrap", "nearest"))) + .0092
    z, out = MID[2] + R * np.sin(UP), R * np.cos(UP)
    low = np.interp(np.abs(a), *DROP)
    lo = np.array([max(UP[np.flatnonzero(z[i] < low[i])[-1]] if (z[i] < low[i]).any() else UP[0], UP[np.flatnonzero(out[i] > REACH)[-1]] if (out[i] > REACH).any() else UP[0]) for i in range(NA)])
    high = np.interp(np.abs(a), [0, .6, 1.4, np.pi], [1.488, 1.500, 1.512, 1.518])
    hi = np.array([UP[np.flatnonzero(z[i] < high[i])[-1]] for i in range(NA)])
    # beside and behind it goes on up to the leather collar inside it: nothing is worn between the two
    c = neck_collar(body()).v
    c = c[(c[:, 2] > 1.50) & (c[:, 2] < 1.54)] - MID
    at = np.arctan2(c[:, 0], -c[:, 1])
    ring = np.array([np.hypot(*c[np.abs((at - x + np.pi) % (2 * np.pi) - np.pi) < .20][:, :2].T).max(initial=0) for x in a])
    for i in np.flatnonzero(np.abs(a) > .75):
        hi[i] = max(hi[i], np.interp(ring[i] + .0010, out[i][::-1], UP[::-1]))
    return R, gaussian_filter(lo, 3.5, mode="wrap"), gaussian_filter(hi, 3, mode="wrap")


def mantle_at(a, up, off=0.):
    a, up = np.broadcast_arrays(np.asarray(a, float), np.asarray(up, float))
    i = (a + np.pi) / (2 * np.pi) * NA % NA
    R = mantle()[0]
    r = map_coordinates(np.r_[R, R[:2]], [i.ravel(), ((up - UP[0]) / (UP[1] - UP[0])).ravel()], order=1, mode="nearest").reshape(a.shape) + off
    return MID + r[..., None] * np.stack([np.sin(a) * np.cos(up), -np.cos(a) * np.cos(up), np.sin(up)], -1)


def seen(p):
    """Points as the mantle measures them: round, up, out; and the angle up at which it ends there."""
    d = p - MID
    r = np.linalg.norm(d, axis=-1)
    a, up = np.arctan2(d[..., 0], -d[..., 1]), np.arcsin(np.clip(d[..., 2] / r, -1, 1))
    lo = mantle()[1]
    return a, up, r, np.interp((a + np.pi) / (2 * np.pi) * NA, np.arange(NA + 1), np.r_[lo, lo[:1]])


def under_mantle(p, margin=.020):
    a, up, r, lo = seen(p)
    return (up - lo) * r > margin


def bound_edge(P, n, *_):
    h, a = strap_relief(P, n, np.full(P.shape[:2], .02))
    st = np.exp(-((np.arange(P.shape[1]) / P.shape[1] - .02) / .025) ** 2) * np.ones(P.shape[:2])       # sewn on along its upper side
    return h - .0005 * st, dict(edge=np.clip(.35 + fbm(P, .03, 531, 3), 0, 1), pull=.6 * st, hole=0 * h)


def mantle_parts(b, dense=False):
    n, rows = (900, 160) if dense else (60, 9)
    a = np.linspace(-np.pi, np.pi, n, endpoint=False)
    _, lo, hi = mantle()
    g = lambda q: np.interp((a + np.pi) / (2 * np.pi) * NA, np.arange(NA + 1), np.r_[q, q[:1]])
    lo, hi = g(lo), g(hi)
    y = np.linspace(0, 1, rows)[:, None]
    P = mantle_at(a[None], lo + (hi - lo) * y)
    in_ = np.linspace(0, .25, 3)[:, None]
    I = mantle_at(a[None], lo + (hi - lo) * in_, -.0042)
    m = k.Mesh()
    o, i = m.add(P).reshape(rows, n), m.add(I).reshape(3, n)
    ring = lambda q, L: np.stack(np.meshgrid(np.linspace(0, 1.05, n + 1), L), -1)
    c = lambda q: np.c_[q, q[:, :1]]
    m.quads(c(o), ring(P, k.lengths(P, 0)[:, 0] if np.ndim(k.lengths(P, 0)) > 1 else k.lengths(P, 0)), 0)
    m.quads(c(i), ring(I, np.linspace(0, .04, 3)), 1, flip=True)
    m.quads(c(np.stack([i[0], o[0]])), ring(None, [0, .0042]), 2)
    face = m.part("collar", MAIL, {1: .2, 2: .5})
    v = face.v[face.f]
    if (np.cross(v[:, 2] - v[:, 0], v[:, 3] - v[:, 1]) * (v.mean(1) - MID)).sum(1)[:n * 4].mean() < 0:
        face.f, face.uv = face.f[:, ::-1], face.uv[:, ::-1]
    # its hem behind, bound in leather; in front the last row of rings is the edge
    from helmet import loop_bar
    sec = np.array([(.0120, .0006), (.0105, .0022), (-.0016, .0014), (-.0016, -.0056), (.0080, -.0056)])
    if dense:                                                           # the same section, its corners rounded
        t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[sec, sec[:1]], axis=0), axis=1))]
        sec = np.stack([gaussian_filter1d(np.interp(np.linspace(0, t[-1], 40, endpoint=False), t, np.r_[sec, sec[:1]][:, c]), 1.0, mode="wrap") for c in (0, 1)], 1)
    r = np.linalg.norm(P[0] - MID, axis=1)
    Q = np.stack([mantle_at(a, lo + x / r, y_) for x, y_ in sec], 1)
    e = loop_bar("collar_edge", Q, sec, dense, 1 if dense else 3, mat=LEATHER, relief=bound_edge)
    e = without(e, lambda p: p[:, 1] < .020)
    out = [face, e]
    for p in [] if dense else out:
        # along its edge it goes with the tabard under it, higher up with her shoulders
        _, up, r, low = seen(p.v)
        x = smooth((up - low) * r, .055, .010)
        own, robe_ = b.carry(p.v, SLEEVED, near=90, keep=4), trunk_ride(p.v)
        p.carry = {n: own.get(n, 0) * (1 - x) + robe_.get(n, 0) * x for n in set(own) | set(robe_)}
    return out


def neck_collar(b, dense=False):
    """The low standing collar of brown leather inside the mantle, open a little in front."""
    from helmet import loop_bar
    c = b.cloud(["Body_Neck", "Body_Chest", "Body_Shoulders", "Body_Head"], lambda p: (p[:, 2] > 1.44) & (p[:, 2] < 1.60) & (np.abs(p[:, 0]) < .13))
    c = c[(c[:, 1] > -.045) | (c[:, 2] < 1.53)]                           # not the chin
    y0 = .035
    ring = np.linspace(-np.pi, np.pi, 120, endpoint=False)
    way = np.c_[np.sin(ring), -np.cos(ring)]

    def neck(z):
        q = c[np.abs(c[:, 2] - z) < .006][:, :2] - [0, y0]
        i = np.argmax(way @ (q / np.linalg.norm(q, axis=1)[:, None]).T, 0)
        r = np.zeros(120)
        np.maximum.at(r, i, np.linalg.norm(q, axis=1))
        ok = r > 0
        return gaussian_filter1d(np.interp(ring, ring[ok], r[ok], period=2 * np.pi), 3, mode="wrap")
    stand = neck(1.525)
    zs = np.linspace(1.47, 1.565, 12)
    R = np.array([np.maximum(np.minimum(neck(min(z, 1.55)) + .0035, stand + .016), stand + .0060) for z in zs])
    R = gaussian_filter1d(R, 1.5, axis=0)
    n = 700 if dense else 34
    a = np.linspace(.115, 2 * np.pi - .115, n)
    far = np.pi - np.abs(a - np.pi)
    top, low = np.interp(far, [0, .5, 1.3, np.pi], [1.512, 1.530, 1.548, 1.556]), np.interp(far, [0, .6, 1.4, np.pi], [1.474, 1.484, 1.496, 1.502])
    t = .0032
    sec = np.array([(0, t), (.5, t), (.93, t), (1, t * .55), (.93, 0), (.5, 0), (0, 0)])
    if dense:
        L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[sec, sec[:1]] * [.05, 1], axis=0), axis=1))]
        sec = np.stack([gaussian_filter1d(np.interp(np.linspace(0, L[-1], 90, endpoint=False), L, np.r_[sec, sec[:1]][:, i]), 1.0, mode="wrap") for i in (0, 1)], 1)
    z = low[:, None] + (top - low)[:, None] * sec[None, :, 0]
    grid = np.concatenate([R, R[:, :1]], 1)
    r = map_coordinates(grid, [(z - zs[0]) / (zs[-1] - zs[0]) * 11, np.broadcast_to(((a + np.pi) % (2 * np.pi) / (2 * np.pi) * 120)[:, None], z.shape)], order=1, mode="nearest") + sec[None, :, 1]
    P = np.stack([r * np.sin(a)[:, None], y0 - r * np.cos(a)[:, None], z], -1)

    def worn(p, n_, *_):
        h, at = strap_relief(p, n_, np.minimum(sec[None, :, 0] * .045, (1 - sec[None, :, 0]) * .045) * np.ones(p.shape[:2]) + .001)
        return h + .0008 * fbm(p, .025, 951, 3), at
    q = loop_bar("neck_collar", P, sec * [.05, 1], dense, 1 if dense else 3, ring=False, mat=LEATHER, relief=worn)
    q.carry = {} if dense else b.carry(q.v, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=60, keep=4)
    return q


FRONT = [(-15.2, 145.8), (-15.6, 134), (-15.0, 124), (-12.9, 113), (-12.6, 104), (-13.4, 85), (-14.0, 59.4), (-9.0, 58.9), (-6.7, 60.3), (-5.7, 59.0),
         (-4.7, 62.6), (-3.5, 59.6), (-2.2, 61.2), (0, 58.7), (4.2, 58.4), (5.2, 59.4), (8.5, 58.6), (14.0, 58.9), (13.4, 85), (12.7, 104), (12.9, 113), (15.2, 124), (15.8, 134), (15.2, 145.8), (9, 142.8), (0, 141.5), (-9, 142.8)]
BACK = [(-15.4, 147.0), (-15.8, 134), (-14.6, 122), (-12.8, 112), (-12.8, 104), (-14.6, 84), (-16.6, 60.6), (-8, 60.0), (0, 60.2), (8, 59.9), (16.6, 60.6),
        (14.6, 84), (12.8, 104), (12.8, 112), (14.6, 122), (15.8, 134), (15.4, 147.0), (8, 145.0), (0, 144.6), (-8, 145.0)]


def tabard_off(u, v):
    """The cloth lies on the mail; below the belt it hangs in a few long folds."""
    a = u / .15
    f = smooth(v, 1.03, .80)
    return .0056 + .0030 * smooth(v, 1.16, 1.24) + f * (.0040 + .0036 * np.sin(11 * a + .5)) - .0034 * smooth(np.abs(v - GRIP), .062, .044)


def beneath():
    """Which points of the mail lie under the tabard, well inside its edges: never seen, so not there at all."""
    def test(p):
        back = p[:, 1] > .045
        x, z = np.abs(p[:, 0]), p[:, 2]
        wide = np.where(back, np.interp(z, [1.04, 1.12, 1.22, 1.34], [.128, .128, .146, .158]), np.interp(z, [1.04, 1.13, 1.24, 1.34], [.126, .129, .150, .155]))
        return (x < wide - np.where(back & (z > 1.26), -.006, .006)) & (z < 1.415) | under_mantle(p)
    return test


def under_tabard(p):
    """The skirt's front and back under the tabard, which swing with it."""
    x, z = np.abs(p[:, 0]), p[:, 2]
    wide = np.where(p[:, 1] > .045, np.interp(z, [.60, .84, 1.04], [.166, .146, .128]), np.interp(z, [.59, .85, 1.04], [.140, .134, .126]))
    return x < wide - .022


def without(part, gone):
    """The part less the faces whose corners all lie where `gone` says."""
    keep = ~gone(part.v)[part.f].all(1)
    part.f, part.uv, part.chart = part.f[keep], part.uv[keep], part.chart[keep]
    return part


def parts(dense, b):
    out = []
    s, f = shell(), fall()
    out.append(s.dense("mail", MAIL, reliefs.EVEN, 3) if dense else robed(without(s.part("mail", MAIL), beneath())))
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * f.R, np.full(np.shape(x), (1.102 + HEM) / 2)]
    skirt = ribbon("mail_skirt", f, ring, 1.102 - HEM, dense, MAIL, lambda x, y: skirt_off(2 * np.pi * x * f.R, (1.102 + HEM) / 2 + y * (1.102 - HEM) / 2),
                   thick=.0030, low=40, across=9, closed=True, pieces=2, relief=reliefs.EVEN)
    out.append(robed(skirt if dense else without(skirt, under_tabard)))
    for i, r in enumerate(s.rims()):
        if abs(s.v[r][:, 0].mean()) > .1:
            q = bind_edge(f"armhole_{i}", s, r, dense, .012, .0014)
            q.mat = LEATHER
            out.append(robed(q))
    out += mantle_parts(b, dense)
    out.append(neck_collar(b, dense))
    g = robe()
    for n, o, back in (("tabard", FRONT, False), ("tabard_back", BACK, True)):
        o = g.trace(o, back)
        wide = .183 / abs(np.diff(g.trace([(-9, 118), (9, 118)], back)[:, 0])[0])          # as wide on the sheet as it is
        out.append(robed(without(panel(n, g, o, dense, TABARD, tabard_off, thick=.0022, r=0, step=.019, inner=.35, uv=lambda q, w=wide: q * [w, 1], relief=reliefs.tabard(back)), lambda p: under_mantle(p, .013))))
    return out
