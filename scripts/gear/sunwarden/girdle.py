"""The belt: one plain brown strap, and over it a rope wound twice round and knotted in front, its two ends hanging."""
from base import *

HIDES = {}
HIGH = .076
R_ = .0078


def parts(dense, b):
    w = waist()
    g = robe()
    import hauberk

    def face(u, v):
        """The belt's face: close on her, but always over the tabard."""
        a = u / w.R
        return np.maximum(BELTED, g.w.r(TOPZ - v, a) + hauberk.tabard_off(a * g.R, v) + .0036 - w.w.r(1.20 - v, a))
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * w.R, GRIP + .004 * np.cos(2 * np.pi * np.asarray(x, float))]
    out = [ribbon("belt", w, ring, HIGH, dense, LEATHER, lambda x, y: face(2 * np.pi * x * w.R, GRIP + .004 * np.cos(2 * np.pi * x) + y * HIGH / 2), thick=.0036, low=40, across=4, closed=True, pieces=3)]
    # its end, laid over in front
    u = w.by_x(np.array([-.026, .042]), np.array([GRIP, GRIP]))
    out.append(panel("belt_end", w, [(u[0], GRIP - .030), (u[1], GRIP - .034), (u[1], GRIP + .040), (u[0], GRIP + .036), (u[0] - .012, GRIP + .004)], dense, LEATHER,
                     lambda u, v: face(u, v) + .0034, thick=.0036, r=.006, step=.03))
    a = np.linspace(-np.pi, np.pi, 73)
    o = face(a * w.R, GRIP) + R_ * .45
    x0 = float(w.by_x(-.050, GRIP - .006))
    out += [cord(n, w.at(a * w.R, z + t * np.sin(a - x0 / w.R) , o + l * np.exp(-((a - x0 / w.R) / .16) ** 2)), R_, dense, closed=False)
            for n, z, t, l in (("rope_up", GRIP + .0085, .004, .002), ("rope_low", GRIP - .0085, -.003, .002))]
    at = lambda dx, dz, d: w.at(np.array(x0 + dx), np.array(GRIP + dz), face(np.array(x0), np.array(GRIP)) + R_ * .45 + d)
    # the knot: a loop round both strands, and the tucked bight
    out.append(cord("knot_a", [at(-.022, .010, .004), at(-.010, .018, .013), at(.008, .014, .017), at(.016, -.004, .017), at(.004, -.018, .016), at(-.014, -.022, .012), at(-.022, -.030, .008)], R_ * 1.05, dense))
    out.append(cord("knot_b", [at(.026, -.012, .004), at(.014, -.018, .010), at(-.004, -.006, .021), at(-.016, .006, .016), at(-.024, -.002, .010), at(-.020, -.016, .009), at(.002, -.030, .012)], R_ * 1.05, dense))
    for q in out:
        rigid(q, "pelvis")
    # the ends hang over the tabard
    for i, (x1, x2, top, end) in enumerate(((-.071, -.086, GRIP - .030, .862), (-.048, -.045, GRIP - .030, .744))):
        z = np.linspace(top, end, 12)
        x = np.interp(z, [end, top], [x2, x1]) + .003 * np.sin((z - end) * 40 + i)
        u = g.by_x(x, z)
        p = g.at(u, z, hauberk.tabard_off(u, z) + R_ + np.interp(z, [end, .98, top], [.0024, .0034, .0100]))
        q = cord(f"rope_end_{i}", p, R_, dense)
        t = cord(f"rope_tip_{i}", [p[-1] + [0, 0, .016], p[-1] + [0, 0, .008], p[-1] + [0, 0, 0]], R_ * 1.28, dense)
        for c in (q, t):
            c.carry = drape(c.v * [1, 0, 1] + [0, p[:, 1].mean(), 0], 1.03, .90)
            out.append(c)
    return out
