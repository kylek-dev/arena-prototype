"""The belt: one wide strap of black leather, level at the waist, with one large iron buckle and nothing on it."""
from base import *
import wear

HIDES = {}


def parts(dense, b):
    w = waist()
    F = .0046
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * w.R, np.full(np.shape(x), GRIP)]
    x0 = float(w.by_x(-.004, GRIP))
    pierced = w.at(x0 + np.array([-.052, -.078, .042]), GRIP, F)

    def strap_(p, n, d):
        h, a = wear.strap(p, n, d)
        hole = 1 - smooth(np.min([np.linalg.norm(p - q, axis=-1) for q in pierced], 0), .0022, .0032)
        return h - .0024 * hole, dict(a, hole=np.maximum(a["hole"], hole))
    out = [ribbon("belt", w, ring, BELT_HIGH, dense, LEATHER, F, thick=.0040, low=44, across=3, closed=True, pieces=3, relief=strap_)]
    # its end comes through the buckle and lies over it on her left, cut to a point
    u = lambda x: float(w.by_x(x, GRIP))
    h = BELT_HIGH / 2 - .0026
    e = [(u(-.020), GRIP - h), (u(.092), GRIP - h), (u(.118), GRIP), (u(.092), GRIP + h), (u(-.020), GRIP + h)]
    out.append(panel("belt_end", w, e, dense, LEATHER, F + .0042, thick=.0040, r=.005, step=.026, relief=strap_))
    x0 = u(-.006)
    # the buckle's frame, rounded, as high as the belt and a little more
    a = np.linspace(0, 2 * np.pi, 160 if dense else 20, endpoint=False)
    bend = lambda c, p: np.sign(c) * np.abs(c) ** p
    du, dv = .035 * bend(np.cos(a), .62), .0465 * bend(np.sin(a), .62) * .88
    P, N = w.frame(x0 + du, GRIP + dv, F + .0072)
    out.append(k.ring_bar("buckle", P, N, (.0060, .0046), DARK_IRON, sides=20 if dense else 6, relief=marks.iron_relief if dense else None))
    y = np.linspace(-.036, .034, 40 if dense else 5)
    P, N = w.frame(x0 + y, 0 * y + GRIP, F + .0108 + .0030 * np.cos(y / .036 * np.pi / 2))
    out.append(k.tube("buckle_pin", P, N, (.0042, .0034), DARK_IRON, sides=16 if dense else 5, relief=marks.iron_relief if dense else None))
    x1 = u(.062)                                                         # one iron keeper holds the end
    out.append(ribbon("keeper", w, np.array([(x1, GRIP - h - .006), (x1, GRIP + h + .006)]), .013, dense, DARK_IRON, F + .0078, thick=.0070, low=5, pieces=1))
    return ride(out, {"pelvis": 1.})
