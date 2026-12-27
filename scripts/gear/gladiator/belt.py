"""The belt: a broad brown belt with a steel plate, a leather skirt, hanging strips and a steel plate on each hip."""
from common import *

TOP = 1.12


def parts(dense, b):
    c = b.cloud(["Body_Abdomen", "Trunks"], lambda p: p[:, 2] > .80)
    w = Wrap(c, [[0, .035, TOP], [0, .035, .60]], hull=True, soft=(.02, .12))
    out, hips = [], ["Body_Abdomen", "Trunks"]
    ring = lambda s, t: 2 * np.pi * (t - .5) * .9999
    belt = w.sheet(lambda s, t: .055 + .072 * s, ring, lambda s, t: .0195 + 0 * s)
    out += carried([leather("belt", belt, 3, 33, dense, k.BROWN, thick=.006)], {"pelvis": 1})
    for i, (h, o) in enumerate(((.066, .0232), (.116, .0232))):
        out += carried([k.belt(f"belt_edge_{i}", *w.hoop(h, o), .011, .003, relief=None)], "pelvis")
    plate = w.sheet(lambda s, t: .091 + (s - .5) * (.098 - .026 * (2 * t - 1) ** 2), lambda s, t: (t - .5) * .88, lambda s, t: .030 + 0 * s)
    out += carried(armor("buckle_plate", plate, 5, 9, dense, 21, 10) + studs("buckle_stud", plate, [(.2, .1), (.2, .9), (.8, .1), (.8, .9)], dense), "pelvis")
    fl = lambda h: .012 + .058 * smooth(h, .10, .40)
    skirt = w.sheet(lambda s, t: .10 + s * .235, ring, lambda s, t: fl(.10 + s * .235) + .003 * np.sin(ring(s, t) * 14) * s)
    sk = leather("skirt", skirt, 5, 41, dense)
    seam = marks.Seam(skirt, ("bottom",))
    legs = lambda p: skirt_carry(p.v)
    out.append(k_carry(sk))
    out += [x for x in seam.parts(dense, lambda s: {"pelvis": 1})] and []
    for side, turn in ((1, 0), (-1, np.pi)):
        for i, (at, long) in enumerate(((-.44, .375), (0, .435), (.44, .375))):
            q = w.sheet(lambda s, t, long=long: .105 + s * long, lambda s, t, at=at, turn=turn: turn + at * (1 + .10 * s) + (t - .5) * .33,
                        lambda s, t, i=i: fl(.105 + s * .3) + .0110 + .002 * i)
            out.append(k_carry(leather(f"strip_{side}_{i}", q, 7, 3, dense)))
    for m, n in ((1, "l"), (-1, "r")):
        hip = w.sheet(lambda s, t: .125 + s * (.215 + .045 * (t if m < 0 else 1 - t)), lambda s, t: m * 1.57 + (t - .5) * (1.02 + .16 * s),
                      lambda s, t: fl(.125 + s * .24) + .018)
        p = armor(f"hip_{n}", hip, 6, 9, dense, 23, 10) + studs(f"hip_stud_{n}", hip, [(.08, .1), (.08, .9), (.9, .12), (.9, .88)], dense)
        out += carried(p, {"pelvis": .62, f"thigh_{n}": .38})
    return out


def k_carry(p):
    """What hangs from the belt goes half with the leg beside it, more the lower it hangs."""
    z, x = p.v[:, 2], p.v[:, 0]
    leg = .62 * smooth(1.0 - z, 0, .30)
    left = smooth(x, -.10, .10)
    p.carry = {"pelvis": 1 - leg, "thigh_l": leg * left, "thigh_r": leg * (1 - left)}
    return p
