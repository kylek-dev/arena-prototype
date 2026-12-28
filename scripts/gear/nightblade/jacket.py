"""The jacket: charcoal leather wrapped aslant over the breast and closed on her right by three flat buckles, its collar
open at the throat, the hood lying on her shoulders, its tails over the hips."""
from scipy.interpolate import PchipInterpolator

from forms import *

HIDES = {"shirt": [":1"], "trousers": [":3"]}
# the hood holds the hair: heights and how deep behind her it reaches there; and how far the daggers on her back stand off it
TELLS = {"tuck": {"what": "Hair_*", "from": .045, "wide": .170, "line": [[1.600, .400], [1.512, .162], [1.490, .146], [1.478, .136], [1.455, .118]]}, "behind": .038}
# the closure: the over flap's edge, down her right side (centimetres, as read off the concept)
CLOSE = [(-11.9, 145.5), (-10.6, 137), (-9.6, 131), (-7.7, 123.5), (-5.2, 115.5), (-4.0, 110.5)]
# where the wrapped panels end over one another: front (x, height), then behind
FOLDS = [[(-8.5, 135.0), (-2, 137.3), (5, 141), (12.5, 145)], [(-6, 126.0), (0, 128.8), (7, 133.5), (13.5, 138.8), (16, 142)],
         [(-3, 118.5), (3, 121), (9, 124.5), (14.5, 129)]]
BEHIND = [[(15.5, 141), (11, 135.5), (5, 130.2), (0, 127), (-6, 123.8), (-9.6, 122.5)], [(14.5, 129), (9, 124.5), (2, 120), (-4, 117.5), (-8.8, 116.6)],
          [(-3, 134), (-7.5, 131.5), (-12.0, 129.5)]]
BUCKLES = [((-10.9, 134.6), .36), ((-8.5, 125.7), .34), ((-6.3, 118.6), .27)]      # where, and how steep the strap runs there


def neckline(p):
    a = np.abs(np.arctan2(p[:, 0], .045 - p[:, 1]))
    return np.interp(a, [0, .16, .36, .60, .95, 1.6, np.pi], [1.468, 1.484, 1.507, 1.536, 1.553, 1.558, 1.553])


def shell(b):
    t = trunk()

    def keep(p):
        return np.minimum.reduce([p[:, 2] - 1.062, neckline(p) - p[:, 2], .181 - np.abs(p[:, 0])])

    def off(p):
        r = p - [0, .055, 0]
        have = np.hypot(r[:, 0], r[:, 1])
        a = np.arctan2(r[:, 0], -r[:, 1])
        want = t.w.r(TOP - p[:, 2], a) + JACKET
        lift = np.clip((want - have) * np.interp(np.abs(np.cos(a)), [0, .5], [.92, .97]), JACKET, .030)
        x = smooth(p[:, 2], 1.445, 1.40)
        neck = smooth(p[:, 2], 1.49, 1.53)
        z = p[:, 2]
        lift = lift + .0030 * smooth(z, 1.155, 1.19) * smooth(z, 1.30, 1.24) - (lift - .0042) * smooth(z, 1.150, 1.115)      # thin under the sash
        return lift * x + (1 - x) * (.0090 + .0035 * neck)
    return Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Trunks"], keep, off, ease=3)


@lru_cache(None)
def coat():
    """The jacket's own face as a form to lay the closure and the straps on."""
    s = shell(body())
    c = cloud_of(s, lambda p: (p[:, 2] < 1.50) & (np.abs(p[:, 0]) < .178))
    return Round(Wrap(c, [[0, .055, TOP], [0, .055, 1.06]], soft=(.004, .05)), .14, TOP)


SLEEVE = ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Trunks"]


def goes(b):
    """What the cloth at her trunk rides, jacket and shirt alike, so that neither comes through the other: the skin under it,
    evened out at the shoulder, where the arm takes it along."""
    return lambda p: b.carry(p, SLEEVE, near=30, keep=5)


def coat_part(b):
    """The jacket's own game mesh, with what it rides."""
    p = shell(b).part("jacket", CHARCOAL)
    w, g = goes(b)(p.v), smooth(np.abs(p.v[:, 0]), .09, .13) * smooth(p.v[:, 2], 1.16, 1.22)
    p.carry = {n: p.carry.get(n, 0) * (1 - g) + g * w.get(n, 0) for n in set(w) | set(p.carry)}
    return p


def over(b, part):
    """What of the shirt the jacket always hides."""
    arm = sum(part.carry.get(f"upperarm_{x}", 0) for x in "lr") > .04
    return lambda p: (np.abs(p[:, 0]) < .160) & (p[:, 2] > 1.085) & (neckline(p) - p[:, 2] > .016) & ~arm


def steps(b):
    """The panels' edges on the jacket's face: metres outward and what the paint needs."""
    t = trunk()
    lines = [t.trace(np.c_[curve(l, 160)], False) for l in FOLDS] + [t.trace(np.c_[curve(l, 160)], True) for l in BEHIND]
    period = 2 * np.pi * t.R
    seams = [t.trace(np.c_[curve([(8.2, 128), (8.6, 120), (8.4, 112)], 60)]), t.trace(np.c_[curve([(9.5, 122), (9.2, 112)], 60)], True),
             t.trace(curve([(-12.4, 138), (-10.9, 129), (-9.4, 120), (-8.9, 112)], 90), True)]
    trees = [cKDTree(l) for l in lines]
    close = t.trace(curve(CLOSE, 200))

    def f(p, n):
        a = np.arctan2(p[:, 0], .055 - p[:, 1])
        q = np.c_[a * t.R, p[:, 2]]
        h, edge, pull = np.zeros(len(p)), np.zeros(len(p)), np.zeros(len(p))
        for i, (l, tr) in enumerate(zip(lines, trees)):
            best, end = np.full(len(p), .05), np.zeros(len(p))
            side = np.zeros(len(p))
            for s in (0, period, -period):
                d, j = tr.query(q + [s, 0], distance_upper_bound=.05)
                ok = d < best
                j = np.clip(j, 1, len(l) - 2)
                tan = l[j + 1] - l[j - 1]
                r = q + [s, 0] - l[j]
                up = (tan[:, 0] * r[:, 1] - tan[:, 1] * r[:, 0]) * np.sign(tan[:, 0])      # above the line is the overlapping panel
                best, side = np.where(ok, d, best), np.where(ok, np.sign(up), side)
                end = np.where(ok, smooth(np.minimum(j, len(l) - 1 - j), 1, 9), end)      # it dies out at both ends
            x = best * side
            lie = smooth(x, -.0006, .0010)
            fade = np.exp(-(np.clip(x, 0, 1) / .030) ** 2) * smooth(best, .046, .030)
            h += end * (.0054 * lie * fade - .0026 * np.exp(-((x + .0012) / .0016) ** 2))
            row = np.exp(-((x - .0075) / .0009) ** 2) + .8 * np.exp(-((x - .0135) / .0009) ** 2)
            row = row * end
            h -= .0009 * row
            edge = np.maximum(edge, 1.5 * end * np.exp(-((x - .0022) / .0030) ** 2))
            pull = np.maximum(pull, np.clip(1.0 * end * np.exp(-((x + .0022) / .0036) ** 2) + .6 * row, 0, 1))
        for l in seams:
            d = cKDTree(l).query(q, distance_upper_bound=.03)[0]
            d = np.minimum(d, .03)
            h -= .0013 * np.exp(-(d / .0014) ** 2)
            pull = np.maximum(pull, np.exp(-(d / .0018) ** 2))
            edge = np.maximum(edge, .5 * np.exp(-((d - .0045) / .002) ** 2))
        return h, dict(edge=edge, pull=pull)
    return f


def face(b):
    own, st = hide_relief(71, creases=.9, size=.05, stretch=(.7, .7, 1.5), edge=0), steps(b)

    def f(p, n):
        h, a = own(p, n, np.ones(len(p)))
        g, c = st(p, n)
        # creases gathered at the waist, over the sash
        w = np.clip(1 - np.abs(noise(p * [.5, .5, 2.4], .040, 75)) * 1.7, 0, 1) ** 2 * smooth(p[:, 2], 1.26, 1.17)
        return h + g - .0013 * w, dict(edge=np.clip(a["edge"] + c["edge"], 0, 1), pull=np.clip(a["pull"] + c["pull"] + .3 * w, 0, 1), hole=0 * h)
    return f


TRUNK = ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Trunks"]


# ---- the hood ----
# stations round the neck (0 in front, growing to her left): the rim, the outer face's middle and foot, the lining's low edge
A = np.array([0, .10, .20, .31, .42, .55, .70, .85, .93, 1.0]) * np.pi
RIM = np.array([(0, -.058, 1.4590), (.052, -.056, 1.4730), (.098, -.036, 1.4970), (.138, -.004, 1.5240), (.158, .040, 1.5350), (.1540, .0920, 1.5340), (.1220, .1420, 1.5240), (.0680, .1690, 1.5090), (.0330, .1760, 1.5010), (0, .1780, 1.4970)])
MID = np.array([(0, -.0615, 1.4530), (.055, -.0615, 1.4650), (.104, -.046, 1.4870), (.154, -.010, 1.5130), (.176, .040, 1.5180), (.1680, .1000, 1.4920), (.1300, .1420, 1.4640), (.0740, .1600, 1.4480), (.0360, .1620, 1.4430), (0, .1630, 1.4390)])
FOOT = np.array([(0, -.0600, 1.4470), (.056, -.0600, 1.4570), (.108, -.044, 1.4730), (.158, -.004, 1.5000), (.174, .045, 1.5060), (.1610, .1100, 1.4560), (.1300, .1470, 1.3660), (.0830, .1550, 1.3000), (.0410, .1560, 1.2700), (0, .1570, 1.2580)])
TOE = np.array([(0, -.0520, 1.4460), (.056, -.0490, 1.4540), (.104, -.030, 1.4650), (.148, .002, 1.4930), (.160, .050, 1.5030), (.1480, .1020, 1.4460), (.1170, .1340, 1.3620), (.0760, .1340, 1.3000), (.0370, .1330, 1.2710), (0, .1330, 1.2590)])
IN = np.array([(0, -.0480, 1.4520), (.046, -.0400, 1.4600), (.074, -.012, 1.4920), (.088, .024, 1.5120), (.092, .060, 1.5140), (.0880, .0920, 1.5000), (.0700, .1240, 1.4600), (.0380, .1380, 1.4480), (.0180, .1420, 1.4460), (0, .1430, 1.4450)])


def ring_of(P, a):
    q = np.r_[P, (P * [-1, 1, 1])[-2:0:-1]]
    x = np.r_[A, 2 * np.pi - A[-2:0:-1], 2 * np.pi]
    return CubicSpline(x, np.r_[q, q[:1]], bc_type="periodic")(a % (2 * np.pi))


HOOD_S = np.array([0, .10, .32, .52, .60, .68, .82, .93, 1.0])


def hood_at(a, s):
    """`s` from the lining's low edge (0) over the rim (.5) and down outside to where it turns in on her back (1)."""
    low = ring_of(IN, a)
    rim, mid, foot, toe = (ring_of(x, a) for x in (RIM, MID, FOOT, TOE))
    K = np.stack([low, low * .55 + rim * .45 + [0, 0, -.004], rim * .93 + low * .07 + [0, 0, -.001], rim, rim * .45 + mid * .55 + (mid - low) * .05, mid, mid * .45 + foot * .55 + (foot - low) * .04, foot, toe], 0)
    x = np.array([0, .24, .44, .50, .60, .70, .84, .94, 1.0])
    out = np.zeros(a.shape + (3,))
    # one section a station round
    for j in range(a.shape[1]):
        out[:, j] = PchipInterpolator(x, K[:, 0, j])(s[:, j])
    return out


def hood_folds(p, a, s):
    """Cloth that sags behind her: rolls that run down from both shoulders and meet in the middle, deeper towards the point,
    and a crease where its two halves are sewn."""
    back = smooth(np.cos(a), .45, -.55) * smooth(s, .53, .66) * (1 - smooth(s, .93, 1.0))
    x = p[..., 0]
    z = p[..., 2] - .80 * (np.sqrt(x ** 2 + .035 ** 2) - .035) + .010 * noise(p, .10, 91) + .05 * x * smooth(p[..., 2], 1.36, 1.46)
    y = z + .016 * noise(p * [.5, .5, 1], .085, 93)
    # rolls that hang from shoulder to shoulder with a sharp crease between them, each a little different, dying out sideways
    y = y + .012 * noise(p * [.6, .6, 1], .12, 95)
    k_ = (1.478 - y) / .050
    n_ = np.floor(k_)
    size = np.array([.55, 1., .75, 1.05, .8, .6, .5])[np.clip(n_, 0, 6).astype(int)]
    roll = np.sqrt(np.abs(np.sin(np.pi * k_)) + 1e-6)
    w = (roll - .55) * size * np.clip(.75 + .8 * noise(p, .11, 92), .25, 1.2) * smooth(k_, -.3, .3)
    fan = (np.abs(x) + .30 * (1.50 - p[..., 2]) + .010 * noise(p, .06, 94)) / .030
    w = w + .40 * (np.sqrt(np.abs(np.sin(np.pi * fan)) + 1e-6) - .6) * smooth(np.abs(x), .02, .05) * smooth(p[..., 2], 1.43, 1.475)
    return back * w, back * np.exp(-(x / .011) ** 2)


def back_of(a, s):
    """How far a place is on the hood's lying part, behind her: there it keeps off the jacket."""
    return smooth(np.cos(a), .25, -.45) * smooth(s, .55, .66) * (1 - smooth(s, .93, 1.0))


def hood(dense):
    na, ns = (1000, 320) if dense else (46, 16)
    a = np.linspace(0, 2 * np.pi, na, endpoint=False)
    a = a + .18 * np.sin(a)                                            # closer together behind, where it folds
    s = lin(ns) if dense else np.array([0, .30, .46, .50, .55, .60, .645, .69, .735, .78, .82, .86, .90, .935, .97, 1.0])
    AA, SS = np.meshgrid(a, s)
    P = hood_at(AA, SS)
    N = np.cross(np.gradient(np.concatenate([P[:, -1:], P, P[:, :1]], 1), axis=1)[:, 1:-1], np.gradient(P, axis=0))
    N /= np.maximum(np.linalg.norm(N, axis=-1), 1e-12)[..., None]
    w, crease = hood_folds(P, AA, SS)
    outer = SS > .5
    if (N[-ns // 4, na // 2] @ [0, 1, 0]) < 0:
        N = -N
    P = P + N * (.0150 * w + .0062 * back_of(AA, SS) - .0050 * crease)[..., None]
    m = k.Mesh()
    attr = {}
    if dense:
        e = 1 - smooth(np.abs(SS - .5), 0, .03)
        h, attr = hide_relief(81, creases=1., size=.05, edge=0)(P.reshape(-1, 3), N.reshape(-1, 3), np.ones(P[..., 0].size))
        h = h.reshape(SS.shape)
        seam = np.exp(-(np.abs(np.angle(np.exp(1j * (AA - np.pi)))) * .2 / .0014) ** 2) * outer
        P = P + N * (h - .0016 * seam)[..., None]
        attr = {x: y.reshape(SS.shape) for x, y in attr.items()}
        attr["pull"] = np.clip(attr["pull"] + .7 * seam + .22 * outer + .50 * np.clip(-w, 0, 1), 0, 1)
        attr["edge"] = np.clip(attr["edge"] + .40 * np.clip(w, 0, 1), 0, 1)
    i = m.add(P, **{x: np.ravel(y) for x, y in attr.items()}).reshape(SS.shape)
    ls = k.lengths(P, 0)
    la = k.lengths(np.concatenate([P, P[:, :1]], 1), 1)
    uv = np.stack(np.meshgrid(la, ls), -1)
    half = ns // 2 if dense else 3
    lining = m.quads(i[:half + 1], uv[:half + 1], 0, close=(False, True))
    m.quads(i[half:], uv[half:], 1, close=(False, True))
    # closed below, against the jacket: never seen
    m.quads(np.stack([i[-1], i[0]]), np.stack(np.meshgrid(la, [0, .03]), -1), 2, close=(False, True))
    whole = k.outward(m.part("hood", CHARCOAL, {}, group="hood"))
    p = []
    for name, mat, c, scale in (("hood_lining", PLUM, (0,), {0: .55}), ("hood", CHARCOAL, (1, 2), {2: .05})):
        keep = np.isin(whole.chart, c)
        used, inv = np.unique(whole.f[keep], return_inverse=True)
        p.append(k.Part(name, mat, whole.v[used], inv.reshape(-1, 4), whole.uv[keep], whole.chart[keep], scale, attr={x: y[used] for x, y in whole.attr.items()}, group=name))
    # the binding along its rim
    a = np.linspace(0, 2 * np.pi, 1400 if dense else 40, endpoint=False)
    R, O, D = (hood_at(a[None], np.full((1, len(a)), x))[0] for x in (.50, .555, .45))
    out = O - R
    E = out / np.linalg.norm(out, axis=1)[:, None]                     # down its outer face
    tan = np.roll(R, -1, 0) - np.roll(R, 1, 0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    E = E - tan * (E * tan).sum(1)[:, None]
    E /= np.linalg.norm(E, axis=1)[:, None]
    n = np.cross(tan, E)
    n *= np.sign((n * (R - ring_of(IN, a))).sum(1))[:, None]
    q = bound("hood_bind", R, n, E, dense, thick=.004, width=.0085, proud=.0012, pieces=3, group="hood_bind")
    return p + [q]


GIVE = .7


def hood_ride(p, b):
    """It lies on her back and shoulders; its rim gives a little with the neck, as the hair in it does."""
    c = b.carry(p.v, ["Body_Chest", "Body_Shoulders"], near=24, keep=6)
    x = p.v
    side = smooth(np.abs(x[:, 0]), .095, .160) * smooth(x[:, 2], 1.40, 1.46)
    up = .30 * smooth(x[:, 2], 1.47, 1.54) * smooth(np.hypot(x[:, 0], x[:, 1] - .05), .19, .09)
    q = {"spine_03": (1 - up) * (1 - .45 * side), "neck_01": up}
    for n in ("clavicle_l", "clavicle_r"):
        q[n] = (1 - up) * .45 * side * (np.sign(x[:, 0]) == (1 if n.endswith("l") else -1))
    # in front it lies on the breast
    f = smooth(-x[:, 1], .0, .035)
    for n in set(q) | set(c):
        q[n] = q.get(n, 0) * (1 - f) + c.get(n, 0) * f
    # and where it lies on the shoulder plates it goes a good part of their way, so they do not come out through it
    g = GIVE * smooth(__import__("mantle").over_shoulder().query(x)[0], .050, .010)
    # less so at the rim behind her neck: pulled down there in a shrug, it let the hair through
    g *= smooth(x[:, 2], 1.530, 1.505) * (1 - smooth(np.abs(x[:, 0]), .140, .100) * smooth(x[:, 1], .02, .05))
    q = {n: w * (1 - g) for n, w in q.items()} | {f"guard_top_{s}": g * (x[:, 0] * w > 0) for s, w in (("l", 1), ("r", -1))}
    p.carry = {n: w for n, w in q.items() if np.max(w) > .004}
    return p


def lifted(p):
    """Laid a little higher where it lies on the shoulder plates."""
    x = p.v
    n = x - np.stack([np.sign(x[:, 0]) * np.clip(np.abs(x[:, 0]), .06, .20), 0 * x[:, 0] + .045, 0 * x[:, 0] + 1.40], 1)
    n /= np.linalg.norm(n, axis=1)[:, None]
    p.v = x + n * (.003 * smooth(__import__("mantle").over_shoulder().query(x)[0], .060, .010))[:, None]
    return p


# ---- the tails ----
def flare(u, v):
    a = u / hips()[1].R
    side = np.interp(v, [.79, .845, .90, .95, .995, 1.02], [.0560, .0440, .0270, .0165, .0112, .0040])
    level = .78 + .22 * np.sin(np.clip(np.abs(a), 0, np.pi)) ** 2
    return side * level + (.0052 * np.sin(7 * a + .8 + .9 * np.sin(2 * a)) + .0024 * np.sin(13 * a + 2)) * smooth(v, .99, .82) ** 1.3


def tails():
    f = hips()[1]
    r = f.trace([(8.6, 105.5), (8.9, 101), (11.2, 91), (14.3, 79.6)], off=flare)
    s = f.trace([(19, 81.8), (23.0, 84.0)], off=flare)
    h = f.trace([(22.5, 84.5), (13, 85.6), (6, 86.2)], True, flare)
    l = np.r_[r, s, h]
    m = l[::-1] * [-1, 1]
    m[:, 0] += 2 * np.pi * f.R
    return np.r_[l, m]


def swing(p):
    """Lower down the tails go with the thigh under them, as its guard does: a lifted knee takes the front along. Behind
    they hang, and give way to both legs alike."""
    x, y, z = p.v.T
    front = smooth(y, .135, .055)
    w = smooth(z, .985, .875) * smooth(np.abs(x), .015, .075) * front
    b = (1 - front) * .55 * smooth(z, 1.0, .82)
    both = {n: p.carry.get(f"thigh_{n}", 0) for n in "lr"}
    m = .5 + .5 * np.sign(x) * smooth(np.abs(x), 0, .17)
    rest = 1 - sum(both.values())
    p.carry["pelvis"] = p.carry.get("pelvis", 0) * front + (1 - front) * (1 - b)
    for n in list(p.carry):
        if n != "pelvis":
            p.carry[n] = p.carry[n] * front + (1 - front) * b * ({"thigh_l": m, "thigh_r": 1 - m}.get(n, 0))
    for n in p.carry:
        p.carry[n] = p.carry[n] * (1 - w)
    for n, m in (("thigh_l", x > 0), ("thigh_r", x < 0)):
        p.carry[n] = p.carry.get(n, 0) + w * m
    return p


def tail_seams(p, n, d):
    x = np.abs(p[..., 0])
    line = np.where(p[..., 1] > .03, np.abs(x - np.interp(p[..., 2], [.86, 1.03], [.146, .112])), 1)
    g = np.exp(-(line / .0014) ** 2)
    lip = np.exp(-((line - .0046) / .0022) ** 2)
    return -.0014 * g + .0006 * lip, dict(pull=g, edge=.5 * lip)


def parts(dense, b):
    s, t = shell(b), trunk()
    out = [s.dense("jacket", CHARCOAL, face(b), 4) if dense else coat_part(b)]
    for r in s.rims():
        c = s.v[r].mean(0)
        if c[2] > 1.45:
            out.append(skinned(bind_edge("collar", s, r, dense, .0070, .0014, off=.0018), b, ["Body_Neck", "Body_Chest", "Body_Shoulders"]))
        elif abs(c[0]) > .12:
            out.append(skinned(bind_edge("armhole" + ("_l" if c[0] > 0 else "_r"), s, r, dense, .008, .0006, pieces=1, off=.0012), b, TRUNK))
            out[-1].carry = goes(b)(out[-1].v)
            out[-1].mat = CHARCOAL
    # the over flap's edge
    skin = lambda q: skinned(q, b, ["Body_Chest", "Body_Abdomen", "Trunks"])
    t = coat()
    line = t.trace(curve(CLOSE, 60))
    out.append(skin(ribbon("closure", t, line, .0088, dense, BINDING, .0022, thick=.0056, low=16, across=2, relief=flat_binding, pieces=1)))
    for i, ((x, z), slope) in enumerate(BUCKLES):
        u, z = float(t.by_x(x / 100, z / 100)), z / 100
        # level at her side, rising to the buckle
        run = lambda a, u=u, z=z, slope=slope: np.c_[u + a, z + slope * (.045 * (1 - np.exp(-np.clip(-a, 0, 1) / .045)) * -1 + np.clip(a, 0, 1))]
        end = float(t.by_x(-(.126, .101, .091)[i], z - .004, True)) - 2 * np.pi * t.R - u      # to the seam behind
        q = [ribbon(f"strap_{i}", t, lambda s_, run=run, end=end: run(end + (.010 - end) * np.asarray(s_, float)), .031, dense, PLUM, .0058, thick=.0052, low=15, pieces=1),
             ribbon(f"strap_end_{i}", t, lambda s_, run=run: run(-.012 + .072 * np.asarray(s_, float)), .027, dense, PLUM, lambda s_, y: .0088 - .0032 * smooth(s_, .35, 1.), thick=.0036, low=7, across=2, pieces=1,
                    taper=lambda s_: np.maximum(np.sqrt(np.clip(1 - np.clip((s_ - .80) / .20, 0, 1) ** 2, 0, 1)), .30))]

        def at(a, y, run=run, z=z, slope=slope):
            p = run(np.asarray(y, float))
            c = 1 / np.hypot(1, slope)
            return t.frame(p[:, 0] - a * slope * c, p[:, 1] + a * c, .0106)
        q += frame_buckle(f"buckle_{i}", at, dense, (.0205, .0180), (.0025, .0021))
        c = run(np.array([.047]))[0]
        q.append(stud(f"strap_stud_{i}", *t.frame(np.array(c[0]), np.array(c[1]), .0056), dense))
        p = t.frame(*run(np.array([.01])).T)[0]
        ride_ = skin(k.Part("", 0, p, np.zeros((0, 4), int))).carry
        for w in q:
            skin(w)
            held(w, {n_: float(y[0]) for n_, y in ride_.items()}, lambda v_, c=p[0]: smooth(np.linalg.norm(v_ - c, axis=1), .075, .045))
        out += q
    if not dense:
        import mantle
        for p in out:
            # not the trunk's side below the armhole: the strap there stays with her ribs
            own, up = p.carry, smooth(p.v[:, 2], 1.340, 1.375)
            new = mantle.under(p.v, own)
            p.carry = {n: own.get(n, 0) * (1 - up) + new.get(n, 0) * up for n in set(own) | set(new)}
    out += [hood_ride(lifted(p), b) for p in hood(dense)]
    f, q = hips()[1], tails()
    _belt_hang = lambda p: swing(__import__("belt").hang(p, b))
    out.append(_belt_hang(panel("tails", f, q, dense, CHARCOAL, flare, thick=.0034, step=.044, relief=hide_relief(91, 1., .055, extra=tail_seams), r=.010, fine=.0013)))
    out.append(_belt_hang(binding("tails_bind", f, q, dense, flare, thick=.0034, r=.010, width=.0090, step=.044, span=(0, len(q) - 1), pieces=5)))
    under = f.trace([(-6.4, 105), (-6.9, 93.6), (11.6, 99.2), (11.6, 105)], off=.009)
    in_ = f.by_x(.082, .99, off=.009)
    low = lambda u, v: .0038 + .0045 * smooth(v, 1.025, 1.0) + .012 * smooth(v, 1.0, .93) - .0055 * smooth(u, in_, in_ + .016)              # its end lies under the left tail
    out.append(_belt_hang(panel("flap", f, under, dense, CHARCOAL, low, thick=.0030, relief=hide_relief(93, .8), r=.007, step=.04)))
    out.append(_belt_hang(binding("flap_bind", f, under, dense, low, thick=.0030, r=.007, width=.0082, step=.04, span=(0, 2), pieces=1)))
    return out


def flat_binding(P, N, d):
    al = np.broadcast_to(np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[:, P.shape[1] // 2], axis=0), axis=1))][:, None], d.shape)
    return binding_relief(P, N, al, np.clip(d / .0044, 0, 1))
