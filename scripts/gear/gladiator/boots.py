"""The boots: a brown foot with a toe box and a heeled sole, a brown shaft over it, a steel greave round the shin and a
domed knee cup that sits on the greave's top edge, all held by straps. Made left, mirrored.

Everything is drawn on one surface, `Last`: level outlines from the sole to above the knee, u round them (0 and 1 the back,
.5 the front, growing towards her left). The toes never show: below the ankle the outline is the footprint's, its front
drawn back with height along TOE."""
from scipy.interpolate import PchipInterpolator
from scipy.optimize import linprog
from scipy.ndimage import gaussian_filter, map_coordinates, spline_filter

from common import *

# the shaft and the sole cover these whole
HIDES = {"body": ["Body_Feet", "Body_Shins"], "pants": [":1"]}
# height, the boot's front (y), its width against the footprint's
TOE = np.array([(0, -.160, 1), (.012, -.164, 1), (.024, -.165, .98), (.036, -.157, .97), (.047, -.138, .93), (.057, -.111, .88), (.069, -.081, .81),
                (.082, -.053, .73), (.098, -.026, .64), (.116, -.006, .56), (.130, .005, .5), (.150, .012, .45), (.17, .02, .4)])
TOP = .432                                      # the shaft's top
CALM = .85                                      # the greaves' large steel: quiet, long scratches
KNEE = .6                                       # the thigh's share of the cup, the rest the calf's
CUP = dict(z=.534, u=.515, x=.060, y=.071)      # the knee cup: height, place round the leg, half width, half height


def outline(p, c, n=360):
    """The convex outline of points as radius over angle about `c` (angle 0 to the front, growing to her left)."""
    from scipy.spatial import ConvexHull
    q = p - c
    q = q[ConvexHull(q).vertices]
    r = np.roll(q, -1, 0)
    nn = np.c_[r[:, 1] - q[:, 1], q[:, 0] - r[:, 0]]
    d = (nn * q).sum(1)
    a = np.linspace(-np.pi, np.pi, n, endpoint=False)
    den = np.c_[np.sin(a), -np.cos(a)] @ nn.T
    return np.where(den > 1e-9, d / np.where(den > 1e-9, den, 1), 9).min(1)


class Last:
    dz, nu, z0 = .002, 240, .002

    def __init__(self, b):
        c = []
        g = [(i / 9, j / 9) for i in range(10) for j in range(10 - i)]
        for r in ("Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet"):
            q = b.V[r][b.T[r]]
            q = q[q[:, :, 0].mean(1) > 0]
            c += [q[:, 0] * x + q[:, 1] * y + q[:, 2] * (1 - x - y) for x, y in g]
        c = np.concatenate(c)
        self.Z = Z = np.arange(self.z0, .625, self.dz)
        a = np.linspace(-np.pi, np.pi, 360, endpoint=False)
        D = np.c_[np.sin(a), -np.cos(a)]
        low = c[c[:, 2] < .05][:, :2]
        mid = (low.min(0) + low.max(0)) / 2
        F = mid + D * (gaussian_filter(outline(low, mid), 5, mode="wrap") + .007)[:, None]
        # a narrower toe than her bare foot's: it is hidden inside
        slim = 1 - .24 * smooth(-F[:, 1], -.05, .03) - .06 * smooth(-F[:, 1], .05, .13)
        F[:, 0] = mid[0] + .006 * smooth(-F[:, 1], .02, .14) + (F[:, 0] - mid[0]) * slim * .97
        lo, hi = F.min(0), F.max(0)
        front, wide = PchipInterpolator(TOE[:, 0], TOE[:, 1]), PchipInterpolator(TOE[:, 0], TOE[:, 2])
        R, C = np.zeros((len(Z), 360)), np.zeros((len(Z), 2))
        for i, z in enumerate(Z):
            s = c[np.abs(c[:, 2] - z) < .005][:, :2]
            C[i] = (s.min(0) + s.max(0)) / 2
            if z < .17:
                yb = s[:, 1].max() + .008
                yf = float(front(z))
                C[i, 1] = (yb + yf) / 2
                xm = np.interp(z, [0, .08, .17], [mid[0], mid[0], C[i, 0]])
                q = np.c_[xm + (F[:, 0] - mid[0]) * float(wide(z)), yf + (F[:, 1] - lo[1]) * (yb - yf) / (hi[1] - lo[1])]
                C[i, 0] = xm
                k_ = smooth(z, .17, .11)
                R[i] = outline(q, C[i]) * k_
                keep = s[s[:, 1] > max(yf + .008, np.interp(z, [.055, .12], [.015, -.09]))] if z < .15 else s           # the toes: not followed
                if len(keep) > 9:
                    try:
                        R[i] = np.maximum(R[i], np.where(np.ptp(keep, 0).min() > .01, outline(np.r_[keep, C[i:i + 1]], C[i]) + .007, 0))
                    except Exception:
                        pass
            else:
                R[i] = outline(s, C[i]) + .007
        leg = smooth(Z, .11, .17)[:, None]
        R = gaussian_filter(R, (2, 5), mode=("nearest", "wrap")) * (1 - leg) + gaussian_filter(R, (8, 10), mode=("nearest", "wrap")) * leg
        C = gaussian_filter(C, (2, 0), mode="nearest") * (1 - leg) + gaussian_filter(C, (8, 0), mode="nearest") * leg
        self.G = np.zeros((len(Z), self.nu + 1, 3))
        for i, z in enumerate(Z):
            p = C[i] + D * R[i][:, None]
            p = np.r_[p, p[:1]]
            l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
            u = np.interp(l, [0, l[180], l[-1]], [0, .5, 1])
            for x in range(2):
                self.G[i, :, x] = np.interp(np.linspace(0, 1, self.nu + 1), u, p[:, x])
            self.G[i, :, 2] = z
        pad = 12
        g = np.concatenate([self.G[:, -1 - pad:-1], self.G, self.G[:, 1:1 + pad]], 1)
        self.pad = pad
        dz_, du = np.gradient(g, axis=0), np.gradient(g, axis=1)
        n = np.cross(du, dz_)
        n /= np.linalg.norm(n, axis=-1)[..., None]
        if (n[len(Z) // 2, pad + self.nu // 2] @ [0, -1, 0]) < 0:
            n = -n
        self.S = [spline_filter(g[..., i], 3) for i in range(3)] + [spline_filter(n[..., i], 3) for i in range(3)]

    def at(self, z, u, off=0.):
        z, u, off = np.broadcast_arrays(*(np.asarray(x, float) for x in (z, u, off)))
        i, j = (z - self.z0) / self.dz, (u % 1.0) * self.nu + self.pad
        q = [map_coordinates(s, [i.ravel(), j.ravel()], order=3, prefilter=False, mode="nearest").reshape(z.shape) for s in self.S]
        n = np.stack(q[3:], -1)
        return np.stack(q[:3], -1) + n / np.linalg.norm(n, axis=-1)[..., None] * off[..., None]

    def line(self, z, u0, u1, off, n=60):
        """A strap's line round the leg: points and outward ways."""
        u = np.linspace(u0, u1, n)
        p = self.at(z, u, off)
        o = self.at(z, u, off + .01) - p
        return p, o / np.linalg.norm(o, axis=1)[:, None]


loose = lambda z: .005 * smooth(z, .33, .40)                       # room for the pants gathered inside
SHAFT = .0055                                                      # the shaft's face over the foot's
once = lambda t: .00005 + .9999 * t


def bend(part, b):
    """The boot's soft parts: calf above the ankle, foot below it, toes past the ball."""
    p = part.v
    x = smooth(p[:, 2], .085, .165)
    y = smooth(b.rest["ball_l"][1] - p[:, 1], -.030, .022) * (1 - x)
    part.carry = {"calf_l": x, "foot_l": 1 - x - y, "ball_l": y}
    return part


def worn_leather(w, hem=None, fold=False, seam=True):
    """Relief of the boot's leather: grain, the pressed seam up the back, the thinned hem, creases at the ankle."""
    def relief(p, n, s, t):
        h = .0007 * k.fbm(p, .02, 31, 3)
        ls = np.linalg.norm(np.diff(p, axis=1), axis=-1).sum(1)[:, None]
        d = np.minimum(t, 1 - t) * ls
        a = dict(edge=np.zeros(h.shape), pull=np.zeros(h.shape))
        if seam:
            groove = np.exp(-(d / .0013) ** 2)
            welt = np.exp(-((d - .0042) / .0022) ** 2)
            row = np.exp(-((d - .0068) / .0008) ** 2) * (np.sin(p[..., 2] / .0050 * 2 * np.pi) > -.35)
            h = h - .0017 * groove + .0007 * welt - .0007 * row
            a["pull"] = np.maximum(a["pull"], groove)
            a["edge"] = np.maximum(a["edge"], .5 * welt)
        if fold:
            z = p[..., 2]
            u = t * 2 * np.pi
            y = z + .007 * np.sin(u * 2 + 1.0) + .004 * np.sin(u * 3 + 2.2) + .006 * k.noise(p, .035, 61)
            wave = np.sin(y / .0185 * 2 * np.pi)
            x = .5 + .5 * wave
            f = (x ** .6 - .62) * smooth(z, .095, .115) * (1 - smooth(z, .165, .235)) * (.65 + .6 * k.noise(p, .04, 62))
            h = h + .0030 * f
            a["pull"] = np.maximum(a["pull"], np.clip(-f * 1.6, 0, 1) * .7)
            a["edge"] = np.maximum(a["edge"], np.clip(f * 1.6, 0, 1) * .5)
        if hem is not None:
            lt = np.linalg.norm(np.diff(p, axis=0), axis=-1).sum(0)[None]
            e = np.minimum(*[(1 - s) * lt if "b" in hem else 9 + 0 * s, s * lt if "t" in hem else 9 + 0 * s])
            line = np.exp(-((e - .0055) / .0009) ** 2)
            h = h - .0013 * np.exp(-(e / .0014) ** 2) - .0008 * line
            a["edge"] = np.maximum(a["edge"], np.exp(-(e / .003) ** 2))
            a["pull"] = np.maximum(a["pull"], .7 * line)
        return h, a
    return relief


def inside(sheet, rows, cols, thick):
    """The rows a plate's inside needs: one is skipped where the straight way between two stays under the face."""
    t = np.linspace(0, 1, cols)
    keep, i = [0], 0
    while i < len(rows) - 1:
        for j in range(len(rows) - 1, i, -1):
            a, b = sheet.frame(rows[i], t), sheet.frame(rows[j], t)
            m = rows[i:j + 1][:, None]
            x = (m - rows[i]) / (rows[j] - rows[i])
            q, n, *_ = sheet.frame(np.broadcast_to(m, (len(m), cols)), np.broadcast_to(t, (len(m), cols)))
            chord = (a[0] - a[1] * thick) * (1 - x[..., None]) + (b[0] - b[1] * thick) * x[..., None]
            if j == i + 1 or ((chord - q) * n).sum(-1).max() < -.55 * thick:
                break
        keep.append(j)
        i = j
    return rows[keep]


def steel(name, sheet, rows, cols, dense, seed, nicks, sides, pieces):
    """common.armor with an inside that never comes through its face."""
    out = armor(name, sheet, rows, cols, dense, seed, nicks, sides=sides, pieces=pieces)
    if not dense:
        out[0] = k.plate(name, sheet, np.asarray(rows, float), lin(cols), inner_rows=inside(sheet, np.asarray(rows, float), cols, k.PLATE), inner_scale=.2)
    out[0] = k.outward(out[0])                       # smithkit.plate leaves a plate drawn from `turned` facing inward
    return out


def hide(name, at, rows, cols, dense, relief, inner=.25, every=False):
    r, c = (lin(260), lin(320)) if dense else (np.asarray(rows, float), lin(cols))
    ri = lin(40) if dense else r if every else inside(turned(at), r, cols, k.LEATHER)
    return k.outward(k.plate(name, turned(at), r, c, thick=k.LEATHER, mat=k.BROWN, inner_rows=ri, inner_scale=inner, relief=relief if dense else None))


def sole(w, dense):
    """One slab under the foot, its heel a step lower than the arch."""
    e = w.at(.012, np.linspace(0, 1, 721), 0)[:, 1]
    ys = np.array([.0495, .0465, .005, -.045, -.085])                       # the heel's front edge, the arch, the ball
    right = np.interp(-ys, -e[30:331], np.linspace(0, .5, 361)[30:331])
    left = 1 - np.interp(-ys, -e[::-1][30:331], np.linspace(0, .5, 361)[30:331])
    if dense:
        a = np.linspace(.002, .498, 180)
        right, left = np.sort(np.r_[a, right[:2]]), 1 - np.sort(np.r_[a, 1 - left[:2]])
        prof = [(-.014, 1.), (.0022, 1.), (.0034, .93), (.0038, .8), (.0034, .5), (.0036, .2), (.0030, .07), (.0014, 0)]
    else:
        a, z = np.array([.018, .047, .078]), np.array([.405, .44, .472])
        right, left = np.r_[a, right, z], 1 - np.r_[a, 1 - left, z]
        prof = [(-.014, 1.), (.0036, 1.), (.0036, 0)]
    u = np.r_[0, right, .5, left[::-1]]
    n = len(u)
    c = w.at(.012, u, 0)
    o = w.at(.012, u, .01) - c
    o[:, 2] = 0
    o /= np.linalg.norm(o, axis=1)[:, None]
    y = c[:, 1]
    under = .0065 * smooth(-y, -.048, -.0475) * (1 - smooth(-y, -.02, .055)) + .004 * smooth(-y, .11, .165)
    m = k.Mesh()
    rows = []
    for d, h in prof:
        q = c + o * (d + .0016 * (d > 0))
        q[:, 2] = under + (.0150 - under) * h
        rows.append(m.add(q, edge=.7 * (h in (.93, .07))))
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[c, c[:1]], axis=0), axis=1))]
    P = np.concatenate(m.v).reshape(len(prof), n, 3)
    g = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[:, 0], axis=0), axis=1))]
    m.quads(np.array(rows), np.stack(np.meshgrid(al, -g), -1), 0, close=(False, True))
    for row, chart in ((rows[-1], 1), (rows[0], 2)):                       # across: right side against left
        a, z = np.r_[row[0], row[1:n // 2], row[n // 2]], np.r_[row[0], row[:n // 2:-1], row[n // 2]]
        q = np.concatenate(m.v)
        i = np.stack([a, z], 1)
        m.quads(i, q[i][..., :2] * ([1, 1] if chart == 1 else [-1, 1]), chart, flip=chart == 1)
    return k.outward(m.part("sole", k.BROWN, {1: .35, 2: .1}))


def welded(p, cols):
    """A plate whose sheet runs all round: its two side edges made one, the walls between them gone."""
    v = p.v
    i = np.arange(len(v))
    last = np.flatnonzero(i % cols == cols - 1)
    first = last - (cols - 1)
    same = np.linalg.norm(v[last] - v[first], axis=1) < 2e-4                 # face and inside rows, not the walls'
    i[last[same]] = first[same]
    keep = ~np.isin(p.chart, (4, 5))
    p.f, p.uv, p.chart = i[p.f[keep]], p.uv[keep], p.chart[keep]
    return p


def cup(w, greave):
    """The knee cup's face: a dome on an oval that bends round the knee, clear of the pants and of the greave's top."""
    z, u = CUP["z"], CUP["u"]
    c = w.at(z, u, 0)
    up = w.at(z + .05, u, 0) - w.at(z - .05, u, 0)
    up /= np.linalg.norm(up)
    n = w.at(z, u, .01) - c
    n -= up * (n @ up)
    n /= np.linalg.norm(n)
    left = np.cross(up, n)
    left *= np.sign(left[0])
    zz, uu = np.meshgrid(np.linspace(z - .08, z + .08, 50), np.linspace(u - .27, u + .27, 80), indexing="ij")
    q = w.at(zz, uu, .0125).reshape(-1, 3) - c                                         # over the pants
    st, tt = np.meshgrid(np.linspace(0, .12, 12), np.linspace(.02, .98, 60), indexing="ij")
    g, gn, *_ = greave.frame(st, tt)
    q = np.r_[q, (g + gn * .0070 - c).reshape(-1, 3)]                                  # and over the greave's rim
    x, y, d = q @ left, q @ up, q @ n
    r2 = lambda x, y: (x / CUP["x"]) ** 2 + (y / CUP["y"]) ** 2
    A = lambda x, y: np.stack([1 + 0 * x, x, y, x * x, y * y], -1)
    dome = lambda x, y: .019 * (1 - np.clip(r2(x, y), 0, 1.2))
    ok = r2(x, y) < 1.04
    M, need = A(x, y)[ok], (d - dome(x, y))[ok]
    f = linprog(M.mean(0), -M, -need, bounds=[(None, None), (-.1, .1), (None, None), (-8.5, -3), (-3, 0)]).x      # as near as it may lie


    def at(s, t):
        a, r = 2 * np.pi * once(t) + np.pi, .015 + .985 * np.asarray(s, float)
        x, y = CUP["x"] * r * np.sin(a), CUP["y"] * r * np.cos(a)
        return c + x[..., None] * left + y[..., None] * up + (A(x, y) @ f + dome(x, y))[..., None] * n
    sh = k.Sheet(at)
    if (sh.frame(.5, .3)[1] @ n) < 0:
        sh = k.Sheet(lambda s, t: at(s, 1 - np.asarray(t, float)))
    return sh


def parts(dense, b):
    w, out = Last(b), []
    calf = {"calf_l": 1}
    # the foot, its top end up inside the shaft
    hem = lambda u: .088 + .014 * np.cos(4 * np.pi * u)
    zs = np.array([1, .83, .68, .56, .45, .35, .24, .12, 0])         # from the shaft's inside to the sole
    out.append(bend(hide("foot", lambda s, t: w.at(.005 + (hem(once(t)) + .011 - .005) * (1 - s), once(t), -.0015 * smooth(s, .8, 1)), 1 - zs, 19, dense, worn_leather(w), every=True), b))
    out.append(bend(sole(w, dense), b))
    # the shaft, cut in a wave over the foot, bulging above the ankle
    def shaft(s, t):
        u = once(t)
        z = TOP + (hem(u) - TOP) * s
        return w.at(z, u, SHAFT + loose(z) + .0030 * np.exp(-((z - .148) / .017) ** 2) + (.0012 + .0022 * np.sin(np.pi * u) ** 4) * smooth(s, .84, 1))
    out.append(bend(hide("shaft", shaft, [0, .13, .27, .41, .54, .66, .745, .80, .85, .90, .95, 1], 17, dense, worn_leather(w, "b", True), .2), b))
    # the greave
    x = lambda t: 2 * t - 1

    def shin(s, t):
        q = np.abs(x(t))
        top, low = .4640 + .024 * q ** 2.2, .1390 - .015 * q ** 2
        z = top + (low - top) * s
        o = (.0100 + .0037 * smooth(q, .55, .85) * (1 - smooth(z, .432, .460)) + loose(z) * .9 + .0060 * np.exp(-(x(t) / .30) ** 2) * smooth(s, 0, .22)
             + .008 * (np.clip(.168 - z, 0, .06) / .040) ** 2 * (1 - smooth(q, .35, .9)))
        return w.at(z, .512 + x(t) * (.222 - .026 * s), o)
    greave = turned(shin)
    out += carried(steel("greave", greave, [0, .06, .20, .38, .56, .72, .84, .93, 1], 11, dense, 51, 14, ("back", "bottom", "front", "top"), 3)
                   + studs("stud", greave, [(.225, .085), (.225, .915), (.80, .095), (.80, .905)], dense, sides=7), calf)
    # turned band at the top, between the greave's edges behind; and the straps, their ends under the greave
    def band(s, t):
        u = .738 + .548 * t
        return w.at(TOP + .0025 - .034 * s, u, SHAFT + loose(TOP) + .0051)
    out += carried([hide("cuff", band, [0, 1], 11, dense, worn_leather(w, "bt", seam=False), .2)], calf)
    for name, z in (("band_0", .3735), ("band_1", .1900)):
        out += carried(strap(name, w.line(z, .700, 1.324, SHAFT + loose(z) + .0014), dense, low=12, pieces=1), calf)
    # the knee
    kn = cup(w, greave)
    kp = steel("knee", kn, [0, .27, .54, .8, 1], 19, dense, 52, 6, ("bottom",), 2)
    kp[0] = welded(kp[0], 320 if dense else 19)
    kp += strap("knee_band", w.line(.540, .655, 1.375, .0095), dense, low=12, pieces=1)
    out += carried(kp, {"calf_l": 1 - KNEE, "thigh_l": KNEE})
    return out + mirrored(out)
