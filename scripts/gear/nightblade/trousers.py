"""The trousers: dark close cloth, and on them the plum thigh guards with their straps and the knee guards."""
from forms import *

HIDES = {"body": ["Trunks", "Body_Knees"]}
KNEE = .6                                        # the thigh's share of the knee guard, the rest the calf's
GUARD = .0066                                    # the thigh guard's face off the trousers


def shell(b):
    keep = lambda p: np.minimum(p[:, 2] - .385, 1.070 - p[:, 2])

    def off(p):
        z = p[:, 2]
        return np.interp(z, [.385, .43, .47, .505, .535, .575, .61, .66, .80, .88, .95, 1.07], [.0030, .0030, .0055, .0145, .0065, .0125, .0170, .0112, .0092, .0060, .0036, .0028])
    s = Shell(b, ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves"], keep, off, ease=2)
    return s.fold(lambda p: .0042 * wave(p)[0])


@lru_cache(None)
def cloth():
    """The left trouser leg's own face, as a form to lay the guards and straps on."""
    c = cloud_of(shell(body()), lambda p: (p[:, 0] > .010) & (p[:, 2] < .90))
    m = [[.112, .045, .90], [.112, .045, .80], [.114, .036, .68], [.115, .024, .56], [.128, .036, .44], [.112, .045, .40]]
    return Round(Wrap(c, m, hull=True, soft=(.008, .09)), .085, .90)


def wave(p):
    """Soft rolls above and below the knee."""
    x, y, z = np.abs(p[:, 0]) - .112, p[:, 1] - .04, p[:, 2]
    a = np.arctan2(x, -y)
    band = np.exp(-((z - .612) / .030) ** 2) + .9 * np.exp(-((z - .495) / .020) ** 2)
    u = (z + .012 * np.sin(a + .6) + .010 * noise(p, .06, 811)) / .030 * np.pi * 2
    return band * np.sin(u), band


def relief(p, n):
    w, band = wave(p)
    t = np.stack([p[:, 0] * .8, p[:, 1] * .8, p[:, 2] * 1.7 + .5 * p[:, 1]], -1)
    m = noise(t + .010 * noise(p, .04, 812)[:, None], .046, 813) + .45 * noise(t, .021, 814)
    r = np.clip(1 - np.abs(m) * 1.9, 0, 1) ** 2 * smooth(noise(p, .09, 815), -.45, .35)
    r = r * (.45 + .6 * np.clip(band, 0, 1))
    # pulled folds fanning out from the crotch
    c = np.exp(-(np.hypot(np.abs(p[:, 0]) - .02, (p[:, 2] - .86) * .8) / .075) ** 2) * np.abs(np.sin(9 * np.arctan2(p[:, 2] - .90, np.abs(p[:, 0]) + .01)))
    seam = np.exp(-((p[:, 1] - .052) / .0015) ** 2) * (np.abs(np.abs(p[:, 0]) - .11) > .035) * (p[:, 2] < .95)
    h = .0030 * r + .0012 * c - .0011 * seam + .0008 * fbm(p, .02, 816, 3)
    return h, dict(edge=np.clip(.8 * r + .5 * np.clip(w, 0, 1), 0, 1), pull=np.clip(.9 * np.clip(-w, 0, 1) + .5 * seam + .3 * (1 - r) * np.clip(band, 0, 1), 0, 1), hole=0 * r)


def guard_outline():
    s = cloth()
    f = s.trace([(12.8, 84.6), (5.3, 78.3), (5.0, 75.5), (6.5, 67.4), (8.6, 64.4), (15.5, 61.2)], off=GUARD)
    r = s.trace([(18.4, 60.4), (16.6, 64.8), (16.3, 67), (17.3, 76), (17.9, 80), (18.4, 84.6)], back=True, off=GUARD)
    return np.r_[f, r]


def knee_outline(n=28):
    s = cloth()
    c, h = np.array([12.75, 52.6]), np.array([5.75, 7.7])
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    x, y = np.cos(a), np.sin(a)
    r = (np.abs(x) ** 3 + np.abs(y) ** 3) ** (-1 / 3)
    return s.trace(c + h * np.c_[r * x * (1 + .05 * y), r * y], off=.006)


def dome(q, up):
    """Bulges a plate drawn to an outline."""
    c = q.mean(0)
    w = np.abs(q - c).max(0)
    return lambda u, v: up * np.clip(1 - ((u - c[0]) / w[0]) ** 2 - ((v - c[1]) / w[1]) ** 2, 0, 1)


def scars(p, n, d):
    """Old shallow cuts in the plum leather."""
    h, a = marks.gouges(p, n, 77, 26, long=(.010, .032), wide=.0006, deep=.0007)
    return h, dict(edge=.8 * a)


def parts(dense, b):
    s = shell(b)
    if dense:
        out = [s.dense("trousers", TROUSER, relief, 4)]
    else:
        out = [covered(s.part("trousers", TROUSER), {1: lambda p: p[:, 2] < .425, 2: lambda p: p[:, 2] > 1.035, 3: lambda p: (p[:, 2] > .960) & (p[:, 1] > .045)})]
    side, g = [], cloth()
    thigh = {"thigh_l": 1.}
    q = guard_outline()
    swell = lambda u, v: GUARD + .0030 * smooth(v, .66, .61) + .0025 * np.exp(-((v - .73) / .06) ** 2)
    side += ride([panel("thigh_guard", g, q, dense, PLUM, swell, relief=hide_relief(3, .8, .055, extra=scars), r=.012, step=.032),
                  binding("thigh_guard_bind", g, q, dense, swell, r=.012, step=.032, pieces=3)]
                 + studs("thigh_stud", g, [g.trace([p], off=GUARD)[0] for p in ((6.6, 75.4), (8.5, 66.9))] + [g.trace([p], True, GUARD)[0] for p in ((18.9, 76.6), (18.0, 67.6))], dense, swell), thigh)
    u0, u1 = g.by_x(.062, .755), g.by_x(.176, .77, True)
    for i, (z, zo) in enumerate(((.752, .772), (.664, .680))):
        a, e = g.by_x(.075, z), g.by_x(.170, zo, True) - 2 * np.pi * g.R
        side += ride([ribbon(f"thigh_strap_{i}", g, lambda x, a=a, e=e, z=z, zo=zo: np.c_[a + (e - a) * x, z + (zo - z) * smooth(x, .25, 1)], .030, dense, PLUM, .0046, low=13, pieces=1)], lambda p: skinned(p, b, ["Trunks", "Body_Knees"]))
    q = knee_outline(56 if dense else 18)
    d = dome(q, .008)
    k_ = lambda u, v: .0056 + d(u, v) - .0060 * smooth(v, .485, .462)
    joint = {"calf_l": 1 - KNEE, "thigh_l": KNEE}
    side += ride([panel("knee", g, q, dense, PLUM, k_, relief=hide_relief(5, .8, .05, extra=scars), r=0, step=.026),
                  binding("knee_bind", g, q, dense, k_, r=0, step=.026, proud=.0013)], joint)
    a, e = g.by_x(.165, .535), g.by_x(.090, .535) + 2 * np.pi * g.R
    side += ride([ribbon("knee_strap", g, lambda x: np.c_[a + (e - a) * x, .540 - .010 * np.sin(np.pi * x)], .026, dense, PLUM, .0046, low=13, pieces=1)], lambda p: skinned(p, b, ["Trunks", "Body_Knees", "Body_Calves"]))
    return out + side + mirrored(side)
