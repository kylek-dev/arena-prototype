"""The bracers: a plum cuff with two straps, a bound guard over the outer half of the forearm that runs to a point past the
elbow, and a dark channel down its ridge. Rides the forearm whole."""
from forms import *
import bracers as _bracers

HIDES = {"shirt": [":2"], "body": ["Body_Forearms with:shirt,hands"]}
OUT = 1.45                                       # where the guard looks: her left, a little back
R = .040
FACE = .0120


@lru_cache(None)
def arm():
    return Round(_bracers.arm(body()), R)


def outline():
    a = np.array([(0, .012), (-.62, .026), (-1.38, .056), (-1.52, .074), (-1.42, .150), (-1.26, .222), (-1.02, .246), (-.45, .262), (0, .272), (.45, .262), (1.02, .246), (1.26, .222), (1.42, .150), (1.52, .074), (1.38, .056), (.62, .026)])
    return np.c_[(OUT + a[:, 0]) * R, a[:, 1]]


def face(u, v):
    a = u / R - OUT
    return FACE + .0060 * smooth(v, .070, .020) * np.exp(-(a / .8) ** 2) + .0032 * np.exp(-(a / .28) ** 2) + .0014 * np.cos(a) + .0075 * smooth(v, .180, .245)


def beneath():
    """Which points lie under the guard, well inside its edge: the sleeve's folds there are never seen."""
    a, v = np.meshgrid(np.linspace(-1.0, 1.0, 40), np.linspace(.055, .252, 60))
    tree = cKDTree(arm().at((OUT + a * np.where(v > .225, .8, 1.)) * R, v, .008).reshape(-1, 3))
    return lambda p: tree.query(np.abs(p) * [1, 0, 0] + p * [0, 1, 1])[0] < .012


def parts(dense, b):
    s = arm()
    out = []
    ring = lambda z, t=0.: (lambda x: np.c_[(OUT + 2 * np.pi * np.asarray(x, float)) * R, z + t * np.cos(2 * np.pi * np.asarray(x, float))])

    def cuff(x, y):
        z = .168 + y * .084
        wrist = smooth(z, .195, .225)
        a = 2 * np.pi * x
        return .0060 + .0018 * smooth(-y, .8, 1) + wrist * .0016 * np.sin(z / .0125 * 2 * np.pi + 1.2 * np.sin(a + 1))
    out.append(ribbon("cuff", s, ring(.168), .168, dense, PLUM, cuff, thick=.0030, low=16, across=8, closed=True, relief=hide_relief(41, .9, .035), pieces=1))
    q, r = outline(), np.full(16, .010)
    r[[0, 8]] = 0
    out.append(panel("guard", s, q, dense, PLUM, face, relief=hide_relief(43, .7, .045), r=r, step=.017))
    out.append(binding("guard_bind", s, q, dense, face, r=r, step=.017, width=.0066, pieces=2))
    line = lambda x: np.c_[np.full(np.shape(x), OUT * R), .030 + .228 * np.asarray(x, float)]
    out.append(ribbon("channel", s, line, .0135, dense, BLACK, lambda x, y: face(np.full(x.shape, OUT * R), .030 + .228 * x) + .0040 - .0036 * np.abs(2 * x - 1) ** 12, thick=.0075, low=7, across=3, crown=.0014,
                      relief=lambda p, n, d: (.0003 * fbm(p, .008, 17, 3) - .0008 * np.exp(-((d - .0032) / .0008) ** 2), dict(dish=.5 + .5 * noise(p, .004, 18))), pieces=1))
    out += studs("guard_stud", s, [(OUT * R, .0225), (OUT * R, .2635)], dense, face, .0085)
    for i, (z, w, o, g) in enumerate(((.094, .034, .0084, 1.30), (.232, .024, .0090, 1.00))):
        e = lambda x, z=z, g=g: np.c_[(OUT + g + (2 * np.pi - 2 * g) * np.asarray(x, float)) * R, z + .008 * np.cos(2 * np.pi * np.asarray(x, float))]
        out.append(ribbon(f"band_{i}", s, e, w, dense, PLUM, lambda x, y, o=o: o - .0055 * (1 - smooth(np.minimum(x, 1 - x), .02, .09)), low=11, pieces=1))
    out = ride(out, {"lowerarm_l": 1.})
    return out + mirrored(out)
