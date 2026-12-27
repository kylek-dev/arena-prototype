"""The belt: a broad brown belt tight on the waist, a steel plate in front, a leather skirt and three strips before and
behind that hang straight from the hips, a flat steel plate on each hip. Every layer lies as close as the one below lets it."""
from common import *

TOP = 1.16
BELT = 1.110                  # its middle: where her waist is still narrow
H = lambda z: TOP - z
ring = lambda t: 2 * np.pi * (np.asarray(t) - .5) * .9999


def wraps(b):
    """The waist as it is, and the hips as cloth hangs from them: never coming back in below the widest place."""
    c = b.cloud(["Body_Abdomen", "Trunks"], lambda p: p[:, 2] > .78)
    w = Wrap(c, [[0, .035, TOP], [0, .035, .58]], hull=True, soft=(.010, .10))
    fall = Wrap(c, [[0, .035, TOP], [0, .035, .58]], hull=True, soft=(.012, .10))
    fall.R = np.maximum.accumulate(fall.R, 0)
    return w, fall


def hang(p):
    """What hangs goes with the leg beside it, more the lower it hangs."""
    z, x = p.v[:, 2], p.v[:, 0]
    leg = .62 * smooth(1.02 - z, 0, .32)
    left = smooth(x, -.10, .10)
    p.carry = {"pelvis": 1 - leg, "thigh_l": leg * left, "thigh_r": leg * (1 - left)}
    return p


def parts(dense, b):
    w, fall = wraps(b)
    out = []
    front = lambda a: np.exp(-(np.angle(np.exp(1j * np.asarray(a))) / .50) ** 2)
    broad = w.sheet(lambda s, t: H(BELT) + (s - .5) * (.084 + .040 * front(ring(t))), lambda s, t: ring(t), lambda s, t: .0095 + 0 * s)
    out.append(leather("belt", broad, 4, 41, dense, k.BROWN, thick=.0040))
    over = w.sheet(lambda s, t: H(BELT) + (s - .5) * .050, lambda s, t: ring(t), lambda s, t: .0135 + 0 * s)
    out.append(leather("belt_over", over, 3, 41, dense, k.BROWN, thick=.0030))
    rr = float(w.r(H(BELT), 0))
    plate = w.sheet(lambda s, t: H(BELT) + (s - .5) * (.112 - .020 * (2 * t - 1) ** 2), lambda s, t: (2 * t - 1) * .074 / rr, lambda s, t: .0190 + .003 * np.cos((2 * t - 1) * 1.4))
    out += armor("belt_plate", plate, 5, 9, dense, 21, 10, sides=None)
    out += studs("belt_stud", plate, [(.17, .10), (.17, .90), (.83, .10), (.83, .90)], dense)
    out = carried(out, "pelvis")
    skirt = fall.sheet(lambda s, t: H(1.085) + s * (1.085 - .852), lambda s, t: ring(t), lambda s, t: .0085 + 0 * s)
    out.append(hang(leather("skirt", skirt, 7, 41, dense, thick=.0030)))
    for m, turn in ((1, 0), (-1, np.pi)):
        for i, (x, low) in enumerate(((-.071, .665), (0, .620), (.071, .665))):
            r = float(fall.r(H(.80), turn))
            q = fall.sheet(lambda s, t, low=low: H(1.085) + s * (1.085 - low), lambda s, t, x=x, r=r, turn=turn: turn + (x + (t - .5) * .050) / r,
                           lambda s, t: .0128 + .0010 * np.sin(s * 9 + 2 * x * 14) * smooth(s, .4, .8))
            out.append(hang(leather(f"strip_{m}_{i}", q, 9, 3, dense, thick=.0030)))
    for m, n in ((1, "l"), (-1, "r")):
        def off(s, t):
            z = 1.030 - s * .262
            line = np.interp(z, [.77, 1.0], [.234, .190])              # the picture's straight outline
            have = fall.r(H(z), np.pi / 2 * m)
            return np.maximum(.0135, (line - have) * np.cos((2 * t - 1) * .5)) + .004 * smooth(s, .86, 1)
        # its front edge slants outward and down, as drawn
        hip = fall.sheet(lambda s, t: H(1.030) + s * (.215 + .047 * np.sin(np.pi * np.clip(t, 0, 1)) ** .8),
                         lambda s, t: m * (np.pi / 2 - .02) + (2 * t - 1) * (.60 + .04 * s - .16 * smooth(s, .55, 1)), off)
        p = armor(f"hip_{n}", hip, 7, 9, dense, 23, 10) + studs(f"hip_stud_{n}", hip, [(.10, .13), (.10, .87), (.84, .16), (.84, .84)], dense)
        out += carried(p, {"pelvis": .62, f"thigh_{n}": .38})
        for j, g in enumerate((-.42, .42)):                             # the straps it hangs from
            a = np.pi / 2 * m + g
            z = np.linspace(1.146, 1.000, 12)
            o = np.interp(z, [1.0, 1.045, 1.062, 1.16], [.0118, .0140, .0163, .0163])
            pts = np.where((z > 1.062)[:, None], w.at(H(z), a, o), fall.at(H(z), a, o))
            nn = w.at(H(z), a, o + .01) - w.at(H(z), a, o)
            q = k.belt(f"hanger_{n}_{j}", pts, nn, .026, .0030, k.OXBLOOD, relief=None)
            out += carried([q], "pelvis")
    return out
