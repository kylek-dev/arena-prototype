"""The boots: worn black leather to below the knee, two straps, and before each shin one long plate of old bone."""
from base import *
import wear
import footwear as _foot

HIDES = {"body": ["Body_Feet", "Body_Shins"], "leggings": []}
C = _foot.C
TOP_ = .412
slouch = lambda v: .0075 * np.exp(-((v - .148) / .012) ** 2) + .0050 * np.exp(-((v - .118) / .010) ** 2) + .0045 * np.exp(-((v - .182) / .012) ** 2) - .0014 * np.exp(-((v - .133) / .006) ** 2)


def off(u, v):
    a = 2 * np.pi * u / C
    return .0042 + np.interp(v, [.15, .22, .33, TOP_], [.0010, .0040, .0050, .0095]) + slouch(v) * (1 + .35 * np.sin(2 * a + 1))


def shin(u, v):
    x = (u / C - .5) * 2 * np.pi
    return off(u, v) * smooth(v, .17, .21) + .0120 * (1 - smooth(v, .17, .21)) + .0070 + .0045 * np.cos(np.clip(x, -1.2, 1.2) * 1.2) + .0030 * np.exp(-(x / .16) ** 2) + .0050 * smooth(v, .345, .425)


def parts(dense, b):
    s = last()
    w = s.last
    gb = __import__("boots")
    Z = np.array([.176, .158, .142, .127, .114, .101, .088, .074, .061, .049, .038, .027, .016, .005])
    y = lin(len(Z))

    def leaf(x, t):
        z = np.interp(x, y, Z)
        return w.at(z, gb.once(t), (.0040 + slouch(z)) * (.12 + .88 * smooth(z, .06, .125)) - .0015 * smooth(z, .012, .005))
    out = [gb.hide("foot", leaf, y, 19, dense, lambda p, n, x, t: _foot.worn(p, n), every=True), gb.sole(w, dense)]
    e, n = .0006, 200 if dense else 17
    us = np.linspace(e, C - e, n)
    q = np.r_[np.c_[us, np.full(n, .166)], np.c_[us[::-1], np.full(n, TOP_)]]
    out.append(panel("shaft", s, q, dense, LEATHER, off, thick=.0034, r=0, step=.022, fine=.0012))
    out.append(binding("shaft_top", s, q, dense, off, thick=.0034, r=0, step=.03, width=.0100, proud=.0012, span=(n, 2 * n - 1), pieces=2))
    for p in out:
        p.mat = LEATHER
        gb.bend(p, b)
    calf = {"calf_l": 1.}
    for i, z in enumerate((.352, .205)):
        out += ride([ribbon(f"strap_{i}", s, lambda x, z=z: np.c_[C * np.asarray(x, float), np.full(np.shape(x), z)], .026, dense, LEATHER, lambda x, y, z=z: off(C * x, z + y * .013) + .0040, thick=.0036, low=20, closed=True, pieces=2)], calf)
    m = C / 2 + .004                                                      # the shin looks a little outward
    q = np.array([(-.030, .426), (0, .432), (.030, .426), (.040, .400), (.037, .350), (.028, .290), (.026, .230), (.033, .185), (.029, .158), (.012, .148), (-.012, .148), (-.029, .158), (-.033, .185), (-.026, .230), (-.028, .290), (-.037, .350), (-.040, .400)]) + [m, 0]
    out += ride([panel("bone", s, q, dense, BONE, shin, thick=.0060, r=.010, step=.020, relief=wear.old_bone(611))]
                + studs("bone_rivet", s, [(m - .020, .176), (m + .020, .176), (m - .024, .395), (m + .024, .395)], dense, shin, .0105), calf)
    return out + mirrored(out)
