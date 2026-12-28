"""The chest: a sleeveless coat of soot-dark mail to the middle of the thigh, a mail collar over the shoulders, and over
the coat the burnt orange tabard with its black sun, front and back."""
from base import *

HIDES = {"body": ["Body_Chest with:shirt"], "tunic": [":1"], "breeches": [":1"]}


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


@lru_cache(None)
def collar_shell():
    def keep(p):
        a = np.abs(angle(p))
        low = np.interp(a, [0, .35, .7, 1.1, 1.5, 2.2, 2.7, np.pi], [1.378, 1.384, 1.402, 1.425, 1.430, 1.425, 1.408, 1.398])
        high = np.interp(a, [0, .6, 1.4, np.pi], [1.490, 1.505, 1.520, 1.522])
        return np.minimum.reduce([p[:, 2] - low, high - p[:, 2], .176 - np.abs(p[:, 0])])

    g = robe()

    def off(p):                                                          # over the tabard's shoulders, close at the neck
        r = p - [0, .045, 0]
        have, a = np.hypot(r[:, 0], r[:, 1]), np.arctan2(r[:, 0], -r[:, 1])
        lift = (g.w.r(TOPZ - p[:, 2], a) + .0145 - have) * .92
        x = smooth(p[:, 2], 1.468, 1.435)
        return np.clip(lift, .0155, .045) * x + (1 - x) * (.0165 + .0030 * smooth(p[:, 2], 1.49, 1.52))
    s = Shell(body(), ["Body_Neck", "Body_Chest", "Body_Shoulders"], keep, off, ease=8)
    return evened(s, min(s.rims(), key=lambda r: s.v[r][:, 2].mean()), 40)


def ring_ride(p):
    return body().carry(p, SLEEVED, near=30, keep=4)


FRONT = [(-15.2, 145.8), (-15.6, 134), (-15.0, 124), (-12.9, 113), (-12.6, 104), (-13.4, 85), (-14.0, 59.4), (-9.0, 58.9), (-6.7, 60.3), (-5.7, 59.0),
         (-4.7, 62.6), (-3.5, 59.6), (-2.2, 61.2), (0, 58.7), (4.2, 58.4), (5.2, 59.4), (8.5, 58.6), (14.0, 58.9), (13.4, 85), (12.7, 104), (12.9, 113), (15.2, 124), (15.8, 134), (15.2, 145.8), (9, 142.8), (0, 141.5), (-9, 142.8)]
BACK = [(-15.4, 147.0), (-15.8, 134), (-14.6, 122), (-12.8, 112), (-12.8, 104), (-14.6, 84), (-16.6, 60.6), (-8, 60.0), (0, 60.2), (8, 59.9), (16.6, 60.6),
        (14.6, 84), (12.8, 104), (12.8, 112), (14.6, 122), (15.8, 134), (15.4, 147.0), (8, 145.0), (0, 144.6), (-8, 145.0)]


def tabard_off(u, v):
    """The cloth lies on the mail; below the belt it hangs in a few long folds."""
    a = u / .15
    f = smooth(v, 1.03, .80)
    return .0056 + f * (.0040 + .0036 * np.sin(11 * a + .5)) - .0034 * smooth(np.abs(v - GRIP), .062, .044)


def beneath():
    """Which points of the mail lie under the tabard, well inside its edges: never seen, so not there at all."""
    def test(p):
        back = p[:, 1] > .045
        x, z = np.abs(p[:, 0]), p[:, 2]
        wide = np.where(back, np.interp(z, [1.04, 1.12, 1.22, 1.34], [.128, .128, .146, .158]), np.interp(z, [1.04, 1.13, 1.24, 1.34], [.126, .129, .150, .155]))
        return (x < wide - .022) & (z < 1.415)
    return test


def without(part, gone):
    """The part less the faces whose corners all lie where `gone` says."""
    keep = ~gone(part.v)[part.f].all(1)
    part.f, part.uv, part.chart = part.f[keep], part.uv[keep], part.chart[keep]
    return part


def parts(dense, b):
    out = []
    s, f = shell(), fall()
    if dense:
        raise NotImplementedError
    m = s.part("mail", MAIL)
    out.append(robed(without(m, beneath())))
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * f.R, np.full(np.shape(x), (1.102 + HEM) / 2)]
    skirt = ribbon("mail_skirt", f, ring, 1.102 - HEM, dense, MAIL, lambda x, y: skirt_off(2 * np.pi * x * f.R, (1.102 + HEM) / 2 + y * (1.102 - HEM) / 2),
                   thick=.0030, low=40, across=9, closed=True, pieces=2)
    out.append(robed(skirt))
    for i, r in enumerate(s.rims()):
        if abs(s.v[r][:, 0].mean()) > .1:
            q = bind_edge(f"armhole_{i}", s, r, dense, .012, .0014)
            q.mat = LEATHER
            out.append(robed(q))
    c = collar_shell()
    q = [c.part("collar", MAIL)] + [bind_edge(f"collar_edge_{i}", c, r, dense, .0100, .0016, off=.0030) for i, r in enumerate(sorted(c.rims(), key=lambda r: c.v[r][:, 2].mean())[:1])]
    for p in q:
        p.mat = MAIL
        p.carry = ring_ride(p.v)
    out += q
    g = robe()
    for n, o, back in (("tabard", FRONT, False), ("tabard_back", BACK, True)):
        o = g.trace(o, back)
        r = [.004] * len(o)
        out.append(robed(panel(n, g, o, dense, TABARD, tabard_off, thick=.0022, r=0, step=.026, inner=.35)))
    return out
