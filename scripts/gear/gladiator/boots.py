"""The boots: brown shafts and feet, a steel greave on the shin and a round knee plate, held by straps. Made left."""
from common import *


def leg(b):
    c = b.cloud(["Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet"], lambda p: (p[:, 0] > 0) & ((p[:, 2] > .10) | (p[:, 1] > .035)))
    kn, f = b.rest["calf_l"], b.rest["foot_l"]
    return Wrap(c, [kn + [0, .03, .10], kn + [0, .035, 0], [*(f[:2] * .45 + kn[:2] * .55), .36], [f[0], f[1] - .012, .10], [f[0], f[1] - .012, 0.]], hull=True, soft=(.014, .10))


def foot(b):
    """The foot from heel to toe as one last: slices across it, its underside flat."""
    c = b.cloud(["Body_Feet"], lambda p: (p[:, 0] > 0) & (p[:, 2] < .125))
    t = b.rest["ball_leaf_l"]
    h = b.rest["foot_l"]
    d = np.array([.10, -1, 0]) / np.linalg.norm([.10, -1, 0])
    a = np.array([h[0] - .006, .118, .045])
    return Wrap(c, [a, a + d * .16 - [0, 0, .018], a + d * .275 - [0, 0, .034]], hull=True, soft=(.012, .16), ref=(0, 0, 1))


def parts(dense, b):
    w, out = leg(b), []
    top = b.rest["calf_l"][2] + .10
    H = lambda z: (top - z)
    calf = {"calf_l": 1}
    ring = lambda t: 2 * np.pi * (t - .5) * .9999
    shaft = w.sheet(lambda s, t: H(.455 - s * .395), lambda s, t: np.pi + ring(t),
                    lambda s, t: .0105 + .006 * smooth(1 - s, .85, 1) + .0015 * np.sin(s * 34) * smooth(s, .62, .8))
    sh = leather("shaft", shaft, 11, 19, dense, k.BROWN)
    z = sh.v[:, 2]
    x = smooth(z, .10, .17)
    sh.carry = {"calf_l": x, "foot_l": 1 - x}
    out.append(sh)
    # the foot
    q = foot(b)
    Lf = q.len

    def shoe(s, t):
        a = ring(t) + np.pi                                                      # seam under the sole
        h = -.026 + (Lf + .050) * s
        near = np.clip(np.minimum(h + .0275, Lf + .0255 - h) / .046, .02, 1)
        p = q.at(np.clip(h, 0, Lf), a, .0095)
        mid = q.at(np.clip(h, 0, Lf), 0 * a, 0, r=0 * a)
        p = mid + (p - mid) * np.sqrt(1 - (1 - near) ** 2)[..., None] + (h - np.clip(h, 0, Lf))[..., None] * q.d
        p[..., 2] = np.maximum(p[..., 2], -.004)
        return p
    ft = leather("foot", k.Sheet(shoe), 13, 17, dense, k.BROWN)
    y = smooth((ft.v - b.rest["ball_l"]) @ q.d, -.02, .03)
    up = smooth(ft.v[:, 2], .10, .17)
    ft.carry = {"foot_l": (1 - y), "ball_l": y}
    out.append(ft)
    sole = k.Sheet(lambda s, t: np.stack(np.broadcast_arrays(*(lambda c, wd: (c[..., 0] - (t - .5) * wd, c[..., 1], 0 * s + .006))(
        q.at(np.clip(Lf * (-.02 + 1.04 * s), 0, Lf), 0 * s, 0, r=0 * s) + ((Lf * (-.02 + 1.04 * s)) - np.clip(Lf * (-.02 + 1.04 * s), 0, Lf))[..., None] * q.d,
        2 * (q.r(np.clip(Lf * s, 0, Lf), 0 * s + np.pi / 2) + .010) * np.clip(np.sin(np.pi * np.clip(s * .94 + .03, 0, 1)), 0, 1) ** .30)), -1))
    so = leather("sole", sole, 11, 4, dense, k.BROWN, thick=.012)
    y = smooth((so.v - b.rest["ball_l"]) @ q.d, -.02, .03)
    so.carry = {"foot_l": 1 - y, "ball_l": y}
    out.append(so)
    greave = w.sheet(lambda s, t: H(.475 - s * .325 + .020 * np.cos((2 * t - 1) * 1.5) * (1 - s)), lambda s, t: .10 + (2 * t - 1) * (1.10 - .20 * s),
                     lambda s, t: .0235 + .007 * np.exp(-(((2 * t - 1) * 1.0) / .30) ** 2) + .006 * smooth(s, .85, 1))
    out += carried(armor("greave", greave, 8, 11, dense, 51, 14) + studs("stud", greave, [(.09, .10), (.09, .90), (.92, .12), (.92, .88)], dense), calf)
    for i, (z, at) in enumerate(((.430, None), (.225, None))):
        out += carried(strap(f"band_{i}", w.hoop(H(z), .0195, (.10 + .9, .10 + 2 * np.pi - .9), 40), dense, low=12, pieces=1), calf)
    # the knee: a round shallow dish
    kz = b.rest["calf_l"][2] + .002

    def dish(s, t):
        a = 2 * np.pi * t
        r = .060 * (.02 + .98 * s)
        rr = w.r(H(kz), .06)
        h, g = H(kz) - r * np.cos(a) * 1.06, .06 - r * np.sin(a) / rr
        return w.at(h, g, .018 + .017 * (1 - s ** 2) + 0 * a)
    knee = k.Sheet(lambda s, t: dish(s, 1 - t))
    kp = armor("knee", knee, 5, 17, dense, 52, 6, sides=("bottom",))
    kp += strap("knee_band", w.hoop(H(kz + .004), .024, (.06 + .8, .06 + 2 * np.pi - .8), 40), dense, low=12, pieces=1)
    out += carried(kp, {"calf_l": .5, "thigh_l": .5})
    return out + mirrored(out)
