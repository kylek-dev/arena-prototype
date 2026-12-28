"""The boots: plain brown leather to below the calf's middle, slouched at the ankle, a seam behind."""
from base import *
import footwear as _foot

HIDES = {"body": ["Body_Feet", "Body_Shins"], "breeches": []}
TOP_ = .352
C = _foot.C


def slouch(v):
    return .0085 * np.exp(-((v - .150) / .013) ** 2) + .0060 * np.exp(-((v - .118) / .011) ** 2) + .0060 * np.exp(-((v - .192) / .013) ** 2) - .0016 * np.exp(-((v - .133) / .006) ** 2)


def off(u, v):
    a = 2 * np.pi * u / C
    return .0036 + np.interp(v, [.15, .22, .30, .352], [.0010, .0070, .0070, .0095]) + slouch(v) * (1 + .35 * np.sin(2 * a + 1))


class Wide:
    """The last with a rounder, broader toe, as drawn."""

    def __init__(self, last_):
        self.last = last_
        self.__dict__.update({n: v for n, v in last_.__dict__.items() if n not in self.__dict__})

    def at(self, z, u, off=0.):
        p = self.last.at(z, u, off)
        x = .15 * smooth(p[..., 2], .11, .05) * smooth(-p[..., 1], -.09, .02)
        p[..., 0] = .156 + (p[..., 0] - .156) * (1 + x)
        return p


def parts(dense, b):
    s = last()
    w = Wide(s.last)
    s = Surf(lambda u, v, o: w.at(v, u / C, o))
    gb = __import__("boots")
    Z = np.array([.176, .158, .142, .127, .114, .101, .088, .074, .061, .049, .038, .027, .016, .005])
    y = lin(len(Z))

    def leaf(x, t):
        z = np.interp(x, y, Z)
        return w.at(z, gb.once(t), (.0036 + slouch(z)) * (.12 + .88 * smooth(z, .06, .125)) - .0015 * smooth(z, .012, .005))
    foot = gb.hide("foot", leaf, y, 19, dense, lambda p, n, x, t: _foot.worn(p, n), every=True)
    out = [foot, gb.sole(w, dense)]
    e = .0006
    n = 200 if dense else 17
    us = np.linspace(e, C - e, n)
    q = np.r_[np.c_[us, np.full(n, .166)], np.c_[us[::-1], TOP_ + .004 * np.cos(2 * np.pi * us / C)]]
    out.append(panel("shaft", s, q, dense, LEATHER, off, thick=.0034, r=0, step=.020, fine=.0012))
    t = binding("shaft_top", s, q, dense, off, thick=.0034, r=0, step=.03, width=.0090, proud=.0010, span=(n, 2 * n - 1), pieces=2)
    out.append(t)
    for p in out:
        p.mat = LEATHER
        gb.bend(p, b)
    return out + mirrored(out)
