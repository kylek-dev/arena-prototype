"""The chest: a steel front and back plate over an oxblood leather vest, joined by brown straps."""
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d
from scipy.spatial import cKDTree

from common import *

TOP = 1.60
WIDE = PchipInterpolator([-.2, 0, .22, .40, .58, .72, 1, 1.2], [1.12, 1.12, .98, 1.02, 1.28, 1.42, 1.46, 1.46])


CALM = .5
# the skin both plates go with: high on the breast, so the throat never comes through their top edge
UPPER = lambda p: (p[:, 2] > 1.33) & (p[:, 2] < 1.47) & (np.abs(p[:, 0]) < .10)
HIDES = {"shirt": [":1"], "shoulders": ["strap_bare"]}


def laces(vest, b, dense):
    """Whip stitches up the vest's front and its two side seams, crossed laces up its back."""
    out = []

    def thread(name, st, lift, half):
        st = np.array(st, float)
        x = np.linspace(0, 1, len(st))
        y = np.linspace(0, 1, 26 if dense else len(st))
        st, h = np.stack([np.interp(y, x, st[:, i]) for i in (0, 1)], 1), np.interp(y, x, lift)
        p, n, *_ = vest.frame(st[:, 0], st[:, 1])
        q = k.tube(name, p + n * h[:, None], n, (half * 1.15, half), k.THREADS, sides=12 if dense else 3, relief=marks.twist if dense else None,
                   group="stitches", turn=np.pi / 2)
        out.append(skinned(q, b, ["Body_Chest", "Body_Abdomen", "Trunks"]))
    _, _, ls, lt = vest.frame(.5, .5)
    rng = np.random.default_rng(7)
    for j, t0 in enumerate((.5, .5 - .080 / lt, .5 + .080 / lt)):
        for i, s in enumerate(np.arange(.10, .90, .0145 / ls)):
            w = (.0062 if j == 0 else .0042) * rng.uniform(.85, 1.15) / lt
            thread(f"lace_{j}_{i}", [(s, t0 - w), (s + .001 / ls, t0 - w * .5), (s + .004 / ls, t0 + w * .5), (s + .005 / ls, t0 + w)],
                   [-.002, .0014, .0014, -.002], k.THREAD * (1.15 if j == 0 else .8))
    for i, s in enumerate(np.arange(.24, .86, .026 / ls)):
        for m in (1, -1):
            w = .014 / lt * m
            t1 = 1.0 - 1e-4 if False else 1.0
            back = lambda t: t
            thread(f"cross_{i}_{m}", [(s - .010 / ls, t1 - w - 0), (s - .004 / ls, t1 - w * .4), (s + .004 / ls, t1 + w * .4), (s + .010 / ls, t1 + w)],
                   [-.002, .0016 + .0012 * (m > 0), .0016 + .0012 * (m > 0), -.002], k.THREAD * 1.1)
    return out


class Pressed:
    """The vest's face: seams pulled in where the threads run, soft creases across the waist."""

    def __init__(self, sheet):
        self.lt = float(sheet.frame(.5, .5)[3])

    def relief(self, p, n, s, t):
        d = np.minimum.reduce([np.abs(t - x) * self.lt for x in (0, .5 - .080 / self.lt, .5, .5 + .080 / self.lt, 1)])
        g, lip = np.exp(-(d / .0018) ** 2), np.exp(-((d - .0062) / .0032) ** 2)
        q = p * [.55, .55, 2.0] + .010 * k.noise(p, .05, 821)[..., None]
        c = np.clip(1 - np.abs(k.noise(q, .050, 822)) * 1.6, 0, 1) ** 2 * smooth(k.noise(p, .07, 823), -.4, .3)
        return (.0007 * k.fbm(p, .02, 31, 3) - .0016 * g + .0007 * lip - .0009 * c,
                dict(pull=np.clip(g + .18 * c, 0, 1), edge=.6 * lip, hole=0 * g))


def trunk(b, even=.10):
    return Wrap(b.cloud(["Body_Chest", "Body_Abdomen", "Trunks"], lambda p: np.abs(p[:, 0]) < .185), [[0, .055, TOP], [0, .055, .84]],
                hull=True, soft=(.010, even))


def half(w, front):
    """A plate over the breast (or the back): wide below the arms, narrow at the shoulders, its low edge an arch."""
    turn = 0 if front else np.pi

    def at(s, t):
        u = 2 * t - 1
        wide = WIDE(s)
        a = u * wide
        top = np.interp(np.abs(u), [0, .30, .62, .80, 1], [1.430, 1.436, 1.454, 1.461, 1.461] if front else [1.464, 1.466, 1.476, 1.490, 1.490])
        low = np.interp(np.abs(u), [0, .4, .8, 1], [1.274, 1.259, 1.215, 1.198] if front else [1.232, 1.226, 1.212, 1.206])
        z = top + s * (low - top)
        return w.at(TOP - z, a + turn, .0150 - .0035 * smooth(s, .55, 1))
    return turned(at)


def plate_ride(b):
    """What both plates ride: the breast's skin on the average."""
    q = k.Part("", 0, np.zeros((1, 3)), np.zeros((0, 4), int))
    region_ride(q, b, UPPER, ["Body_Chest", "Body_Abdomen", "Body_Neck"])
    return {n: float(x[0]) for n, x in q.carry.items()}


def shoulder_line(b, sheets, x0):
    """A strap's line from the front plate over the shoulder to the back plate, lying on whatever is highest there."""
    c = b.cloud(["Body_Chest", "Body_Neck", "Body_Shoulders"], lambda q: np.abs(q[:, 0] - x0) < .03)
    g = np.stack(np.meshgrid(lin(70), lin(140)), -1).reshape(-1, 2)
    steel = np.concatenate([s.at(g[:, 0], g[:, 1]) for s in sheets])
    mid = np.array([.045, 1.40])
    th = np.linspace(-1.12, 1.12, 40)                                            # 0 is straight up, minus the front

    def reach(x):
        r = np.zeros(len(th))
        for q, add in ((c, .0085), (steel, .0045)):
            q = q[np.abs(q[:, 0] - x) < .006]
            d = q[:, 1:] - mid
            a, l = np.arctan2(d[:, 0], d[:, 1]), np.hypot(*d.T) + add
            r = np.maximum(r, [l[np.abs(a - t) < .05].max(initial=0) for t in th])
        return gaussian_filter1d(np.maximum(r, r[r > 0].min()), 1.6, mode="nearest")
    at = lambda x: np.c_[np.full(len(th), x), mid[0] + reach(x) * np.sin(th), mid[1] + reach(x) * np.cos(th)]
    p = at(x0)
    o = np.cross(np.gradient(p, axis=0), at(x0 + .013) - at(x0 - .013))
    o *= np.sign((o[:, 1:] * (p[:, 1:] - mid)).sum(1))[:, None]
    return p, o / np.linalg.norm(o, axis=1)[:, None]


def parts(dense, b):
    w = trunk(b)
    out = []
    z = lambda s: 1.297 - s * (1.297 - 1.075 + .010)
    vest = w.sheet(lambda s, t: TOP - z(s), lambda s, t: 2 * np.pi * (t - .5) * .9999, lambda s, t: .0072 + 0 * s)
    v = leather("vest", vest, 9, 41, dense, seam=Pressed(vest), thick=.0030)
    out += laces(vest, b, dense)
    out.append(skinned(v, b, ["Body_Chest", "Body_Abdomen", "Trunks"]))
    soft = list(out)
    front, back = half(w, True), half(w, False)
    f = armor("front", front, 13, 27, dense, 11, 22, fine=(420, 460)) + studs("front_stud", front, [(.07, .10), (.07, .90), (.93, .05), (.93, .95)], dense)
    r = armor("rear", back, 9, 19, dense, 12, 16, fine=(420, 460)) + studs("rear_stud", back, [(.07, .10), (.07, .90), (.93, .05), (.93, .95)], dense)
    R = ["Body_Chest", "Body_Abdomen", "Body_Neck"]
    for q in f + r:
        region_ride(q, b, UPPER, R)
    ride = f[0].carry
    out += f + r
    g = np.stack(np.meshgrid(lin(40), lin(60)), -1).reshape(-1, 2)
    near = cKDTree(np.concatenate([x.at(g[:, 0], g[:, 1]) for x in (front, back)]))
    for q in soft:                                                            # the vest's top stays under the plates
        held(q, plate_ride(b), lambda p: smooth(near.query(p)[0], .050, .014))
        held(q, {"pelvis": 1.}, lambda p: .9 * smooth(p[:, 2], 1.165, 1.115))      # and its hem under the belt, as the shirt's
    # over the shoulders, front plate to back plate
    for m, n in ((1, "l"), (-1, "r")):
        p, o = shoulder_line(b, (front, back), .104 * m)
        out += carried(strap(f"over_{n}", (p, o), dense, low=10, pieces=1), {n_: float(x[0]) for n_, x in ride.items()})
        for i, h in enumerate((1.315, 1.232)):                                    # and at the side
            q = w.hoop(TOP - h, .0175, (np.pi / 2 * m - .34, np.pi / 2 * m + .34), 24)
            out += carried(strap(f"side_{n}_{i}", q, dense, low=6, pieces=1), {n_: float(x[0]) for n_, x in ride.items()})
    return out
