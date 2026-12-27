"""What the smith leaves on every piece of the set (SET-RULES-gladiator.md): the dense meshes' hammer blows, nicks and
grain, whip stitches along a leather's edge, and the strap with the one iron buckle. Used with smithkit.py's parts.
Metres; needs numpy and scipy. A piece passes these as `relief=` when it builds its dense twin."""
import numpy as np
from scipy.interpolate import interp1d
from scipy.ndimage import gaussian_filter1d
from scipy.spatial import cKDTree

import smithkit as k
from smithkit import dents, dishes, fbm, noise, smooth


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


def steel_relief(seed, marks, cuts=()):
    """Hammered steel's dense face. `cuts`: open cuts as (points, place along 0 to 1), the first the wide one."""
    def relief(p, n, s, t):
        big = fbm(p, .055, 3, 3)
        e = .65 * dents(p, .024, 5) + .35 * dents(p, .011, 6)
        h = .0011 * big + .0015 * (e - .6) + .00016 * (dents(p, .0068, 8) - .6) + .00016 * fbm(p, .009, 7, 3)
        nick, fresh = gouges(p, n, seed, marks)
        h = h + nick
        a = dict(nick=fresh, dish=e, cut=np.zeros(h.shape), lip=np.zeros(h.shape))
        if cuts:
            q = p.reshape(-1, 3)
            for i, (line, u) in enumerate(cuts):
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
    h = .00046 * (e - .45) + .00012 * (f - .45) + .00035 * noise(P, .02, 13)
    # `edge`: the band's outer side, where hands and blades rub it (q: 0 there, 1 at the inner side)
    return h, dict(dish=e, edge=np.exp(-(np.clip(np.asarray(q, float), 0, 1) / .20) ** 2))


def rivet_relief(P, d, q):
    e, _ = dishes(P, .0052, 14)
    return .00034 * (e - .5) * (1 - .3 * np.asarray(q)) + .0001 * noise(P, .003, 15), dict(dish=e)


def iron_relief(P, d, a, b):
    e, _ = dishes(P, .0062, 16)
    return .0003 * (e - .5) + .00022 * fbm(P, .004, 17, 3), dict(dish=e)


# ---- whip stitches along a leather's edge ----
class Seam:
    """Stitches along edges of a leather Sheet: `sides` of 'back' (t 0), 'bottom' (s 1), 'front' (t 1), 'top' (s 0)."""

    def __init__(self, sheet, sides=("back", "bottom", "front"), ends=(.010, .010), gaps=None):
        self.sheet, self.sides, self.places = sheet, sides, []
        for side in sides:
            u = np.linspace(0, 1, 400)
            a = np.r_[0, np.cumsum(np.linalg.norm(np.diff(sheet.at(*self._st(side, u)), axis=0), axis=1))]
            e = (gaps or {}).get(side, ends)
            n = max(int(round((a[-1] - sum(e)) / k.STITCH_STEP)), 2)
            self.places += [(side, np.interp(x, a, u)) for x in np.linspace(e[0], a[-1] - e[1], n)]

    @staticmethod
    def _st(side, u):
        u = np.asarray(u, float)
        return {"back": (u, 0 * u), "bottom": (0 * u + 1, u), "front": (1 - u, 0 * u + 1), "top": (0 * u, 1 - u)}[side]

    def point(self, side, u, d, h, slide=0.0):
        """A point `d` in from the edge and `h` off the face, `slide` metres further along; its normal and s."""
        s, t = self._st(side, u)
        _, _, ls, lt = self.sheet.frame(s, t)
        ds, dt = {"back": (slide / ls, d / lt), "bottom": (-d / ls, slide / lt), "front": (-slide / ls, -d / lt),
                  "top": (d / ls, -slide / lt)}[side]
        p, n, *_ = self.sheet.frame(np.clip(s + ds, -.02, 1.02), t + dt)
        return p + n * h, n, s

    def parts(self, dense, carry_at, name="stitch", seed=4):
        """The threads. `carry_at(s)`: {joint: weight} of the leather at a height."""
        out, rng = [], np.random.default_rng(seed)
        for i, (side, u) in enumerate(self.places):
            lean = .0075 * rng.uniform(.75, 1.3)
            run = [(.0078, -.0006, 0), (.0058, .0012, .25), (.0002, .0012, .85), (-.0010, -.0018, 1.), (.0012, -.0046, 1.1)]
            if not dense:
                run = [run[0], run[1], (-.0004, .0009, .9), run[4]]
            pts = [self.point(side, u, d, h, lean * (x - .5)) for d, h, x in run]
            path, up = np.array([p[0] for p in pts]), np.array([p[1] for p in pts])
            edge_out = path[-2 if dense else 2] - path[0]
            up = up + edge_out / np.linalg.norm(edge_out) * np.array([0, 0, .3, 3, 1] if dense else [0, 0, .8, 1])[:, None]
            thick = k.THREAD * rng.uniform(.9, 1.2)
            if dense:
                x, y = np.linspace(0, 1, len(path)), np.linspace(0, 1, 42)
                path = gaussian_filter1d(interp1d(x, path, axis=0)(y), 1.6, axis=0, mode="nearest")
                up = interp1d(x, up, axis=0)(y)
            part = k.tube(f"{name}_{i}", path, up, (thick * 1.15, thick), k.THREADS, sides=14 if dense else 3,
                          relief=twist if dense else None, group="stitches", turn=np.pi / 2)
            part.carry = {n: np.full(len(part.v), float(w)) for n, w in carry_at(float(pts[1][2])).items() if w > 0}
            out.append(part)
        return out

    def relief(self, p, n, s, t):
        """The dense leather's face: puckered and pierced at the stitches, thinned towards the stitched edges."""
        holes = np.array([self.point(side, u, .0070, 0, -.0075 * .45)[0] for side, u in self.places])
        d, _ = cKDTree(holes).query(p.reshape(-1, 3))
        d = d.reshape(p.shape[:-1])
        pull = np.exp(-(d / .0034) ** 2)
        h = .0007 * fbm(p, .02, 31, 3) - .0011 * pull - .0014 * np.exp(-(d / .0011) ** 2)
        _, _, ls, lt = self.sheet.frame(s, t)
        far = {"back": t * lt, "front": (1 - t) * lt, "bottom": np.where(s > .5, (1 - s) * ls, 1), "top": np.where(s < .5, s * ls, 1)}
        edge = np.minimum.reduce([far[x] for x in self.sides])
        h = h - .0011 * np.exp(-(edge / .0014) ** 2)
        return h, dict(hole=np.exp(-(d / .0012) ** 2), pull=pull, edge=np.exp(-(edge / .003) ** 2))


def twist(P, d, a, b):
    ply = np.abs(np.sin(b * 1.0 + a / .0052 * np.pi))                     # two plies laid round each other
    return .00034 * (ply - .6), dict(dish=ply)


def leather_relief(p, n, s, t):
    """Plain leather with no stitched edge."""
    return .0007 * fbm(p, .02, 31, 3), {}


# ---- the strap ----
def buckled(line, dense, at, low=46, name="strap", pieces=5):
    """A strap along `line` (points, outward), its loose end through the one iron buckle `at` metres along, frame and pin.
    `low`: stations of the game mesh. Without a buckle give at=None."""
    path, out = line
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    P, O = interp1d(al, path, axis=0), interp1d(al, out, axis=0)
    w, th = k.STRAP
    n = 700 if dense else low
    at_ = at if at is not None else -1

    def worn(holes):
        def relief(p, o, a, x):
            h = .0005 * fbm(p, .025, 41, 3) - .0011 * np.exp(-((1 - np.abs(x)) * w / 2 / .0016) ** 2)
            hole = np.zeros(p.shape[:2])
            for c in holes:
                hole = np.maximum(hole, 1 - smooth(np.hypot(a - c, x * w / 2), .0014, .0022))
            return h - .0022 * hole, dict(hole=hole, edge=np.exp(-((1 - np.abs(x)) * w / 2 / .003) ** 2))
        return relief
    u = np.linspace(0, al[-1], n)
    parts = [k.belt(name, P(u), O(u), w, th, relief=worn([at_ - .034]) if dense else None,
                    across=36 if dense else 1, pieces=1 if dense else pieces)]
    if at is None:
        return parts
    s0, s1 = at_ - .017, at_ + .072
    u = np.linspace(s0, s1, 200 if dense else 9)
    lift = th * 1.02 + .0004
    parts.append(k.belt(name + "_end", P(u) + O(u) * lift, O(u), w * .97, th,
                        relief=worn([.0155, .039]) if dense else None, across=36 if dense else 2, tip=True))
    # the frame: a squared loop lying over both
    m = 160 if dense else 20
    a = np.linspace(0, 2 * np.pi, m, endpoint=False) + np.pi / m
    c, s = np.cos(a), np.sin(a)
    r = (np.abs(c) ** 4.5 + np.abs(s) ** 4.5) ** (-1 / 4.5)
    x, y = .0218 * r * c, .0232 * r * s
    along = at_ + y
    tan = np.gradient(path, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    T = interp1d(al, tan, axis=0)
    lift = th * 1.5 + .0032
    ring = P(along) + np.cross(T(along), O(along)) * x[:, None] + O(along) * lift
    parts.append(k.ring_bar("buckle" if name == "strap" else name + "_buckle", ring, O(along), (.0030, .0026), k.IRON, sides=24 if dense else 5,
                            relief=iron_relief if dense else None))
    v = np.linspace(-.0245, -.0030, 40 if dense else 4)
    h = lift + np.interp(v, [-.0245, -.021, -.012, -.003], [.0030, .0033, -.0002, -.0042])
    parts.append(k.tube("pin" if name == "strap" else name + "_pin", P(at_ + v) + O(at_ + v) * h[:, None], O(at_ + v), (.0022, .0019), k.IRON,
                        sides=16 if dense else 5, relief=iron_relief if dense else None,
                        taper=np.interp(v, [-.0245, -.008, -.003], [1.15, .95, .6])))
    return parts
