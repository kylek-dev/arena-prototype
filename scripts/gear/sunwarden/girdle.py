"""The belt: one plain brown strap, and over it a rope wound twice round and knotted in front, its two ends hanging."""
from base import *

HIDES = {}
HIGH = .076
R_ = .0100


def parts(dense, b):
    w = waist()
    g = robe()
    import hauberk

    def face(u, v):
        """The belt's face: close on her, but always over the tabard."""
        a = u / w.R
        on = np.where(np.abs(w.at(u, v, 0 * np.asarray(u, float))[..., 0]) < .135, 1, .15)          # the tabard is not at her sides
        return np.maximum(BELTED, g.w.r(TOPZ - v, a) + on * hauberk.tabard_off(a * g.R, v) + .0034 - w.w.r(1.20 - v, a))
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * w.R, GRIP + .004 * np.cos(2 * np.pi * np.asarray(x, float))]
    out = [ribbon("belt", w, ring, HIGH, dense, LEATHER, lambda x, y: face(2 * np.pi * x * w.R, GRIP + .004 * np.cos(2 * np.pi * x) + y * HIGH / 2), thick=.0036, low=40, across=4, closed=True, pieces=3, relief=strap_relief)]
    # its end, laid over in front
    u = w.by_x(np.array([-.022, .024]), np.array([GRIP, GRIP]))
    out.append(panel("belt_end", w, [(u[0], GRIP - .030), (u[1], GRIP - .034), (u[1], GRIP + .040), (u[0], GRIP + .036), (u[0] - .012, GRIP + .004)], dense, LEATHER,
                     lambda u, v: face(u, v) + .0034, thick=.0036, r=.006, step=.03))
    x0 = float(w.by_x(-.060, GRIP - .006))
    k0 = x0 / w.R
    # two strands from the knot round her right side and back; the lower goes under the upper at her left, one comes to the front
    a = np.linspace(k0, k0 + 2 * np.pi, 73)
    z = GRIP + np.interp(a - k0, [0, .5, 1.5, 2.6, 4.2, 6.0, 2 * np.pi], [-.004, 0, .014, .012, .013, .012, .008])
    lay = face(a * w.R, z) + R_ * .35
    out.append(cord("rope_up", w.at(a * w.R, z, lay), R_, dense, sides=7))
    a = np.linspace(k0 + 1.75, k0 + 2 * np.pi, 56)
    x = a - k0
    z = GRIP + np.interp(x, [1.75, 2.1, 2.9, 4.2, 6.0, 2 * np.pi], [.010, .004, -.009, -.009, -.010, -.008])
    out.append(cord("rope_low", w.at(a * w.R, z, face(a * w.R, z) + R_ * np.interp(x, [1.75, 2.3], [-.5, .35])), R_, dense, sides=7))
    at = lambda dx, dz, d: w.at(np.array(x0 + dx), np.array(GRIP + dz), face(np.array(x0), np.array(GRIP)) + R_ * .35 + d)
    # the knot: a bight that comes down over both strands, and the one it is drawn through
    out.append(cord("knot_a", [at(-.040, .010, .002), at(-.022, .024, .012), at(-.002, .020, .021), at(.006, .002, .024), at(-.004, -.018, .022), at(-.022, -.030, .014), at(-.026, -.046, .008)], R_, dense, sides=7, step=.010))
    out.append(cord("knot_b", [at(.036, .000, .003), at(.026, .022, .008), at(.014, .012, .017), at(.022, -.012, .021), at(.006, -.024, .026), at(-.022, -.028, .021), at(-.036, -.014, .012), at(-.026, .004, .010)], R_, dense, sides=7, step=.010))
    for q in out:
        rigid(q, "pelvis")
    # the ends hang over the tabard
    for i, (x1, x2, top, end) in enumerate(((-.080, -.087, GRIP - .026, .858), (-.052, -.044, GRIP - .026, .738))):
        z = np.linspace(top, end, 12)
        x = np.interp(z, [end, top], [x2, x1]) + .003 * np.sin((z - end) * 40 + i)
        u = g.by_x(x, z)
        p = g.at(u, z, hauberk.tabard_off(u, z) + R_ + np.interp(z, [end, .98, top], [.0024, .0034, .0140]))
        q = cord(f"rope_end_{i}", p, R_, dense, sides=7)
        t = cord(f"rope_tip_{i}", [p[-1] + [0, 0, .016], p[-1] + [0, 0, .008], p[-1] + [0, 0, 0]], R_ * 1.22, dense, sides=7)
        for c in (q, t):
            c.carry = drape(c.v * [1, 0, 1] + [0, p[:, 1].mean(), 0], 1.03, .90)
            out.append(c)
    return out
