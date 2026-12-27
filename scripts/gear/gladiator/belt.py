"""The belt: a broad brown belt tight on the waist, a steel plate in front, a leather skirt and three strips before and
behind that hang straight from the hips, a flat steel plate on each hip. Every layer lies as close as the one below lets it."""
from common import *

TOP = 1.16
BELT = 1.075                  # its middle, as the user chose it: 35 mm under her narrowest
H = lambda z: TOP - z
ring = lambda t: 2 * np.pi * (np.asarray(t) - .5) * .9999


CALM = .8
# {part: what hangs before it and swings away}: that must not leave its shade painted there
OPEN = {"skirt": ["belt", "strip", "hip", "hanger", "rivets"], "belt": ["strip", "hip", "hanger"], "strip": ["strip", "hip", "hanger", "rivets"]}
HIDES = {"shirt": [":2"], "pants": [":2"]}


def wraps(b):
    """The waist as it is, and the hips as cloth hangs from them: never coming back in below the widest place."""
    c = b.cloud(["Body_Abdomen", "Trunks"], lambda p: p[:, 2] > .78)
    w = Wrap(c, [[0, .035, TOP], [0, .035, .58]], hull=True, soft=(.010, .10))
    fall = Wrap(c, [[0, .035, TOP], [0, .035, .58]], hull=True, soft=(.012, .10))
    fall.R = np.maximum.accumulate(fall.R, 0)
    return w, fall


def hang(p, b, low=.86, stretch=0., mid=(.012, .085)):
    """What hangs goes with the skin behind it; in the middle with both legs alike, below the crotch with the thighs."""
    q = p.v.copy()
    z = q[:, 2]                                             # stretch: how far down the hip's bend is drawn out
    q[:, 2] = np.maximum(z * (1 - stretch) + stretch * np.interp(z, [.62, BELT], [low, BELT]), low)
    names = b.kit.joints
    w = np.zeros((len(q), len(names)))
    for side in (1, -1):                                    # the point and its mirror twin, evened towards the middle
        c = b.carry(q * [side, 1, 1], ["Trunks", "Body_Abdomen"], near=24, keep=6)
        m = .5 + .5 * smooth(np.abs(q[:, 0]), *mid) if side == 1 else .5 - .5 * smooth(np.abs(q[:, 0]), *mid)
        for n, x in c.items():
            n = n if side == 1 else n[:-2] + "_r" if n.endswith("_l") else n[:-2] + "_l" if n.endswith("_r") else n
            w[:, names.index(n)] += m * x
    p.carry = {names[k_]: w[:, k_] for k_ in np.flatnonzero(w.max(0) > 0)}
    return p


HIP = {"pelvis": .28, "thigh": .72}
share = lambda n: {"pelvis": HIP["pelvis"], f"thigh_{n}": HIP["thigh"]}


class Strip:
    """A strip's face: cut edges worn pale with a pressed line inside them, soft creases across where it bends."""

    def __init__(self, seed):
        self.seed = seed

    def relief(self, p, n, s, t):
        ls, lt = np.linalg.norm(np.diff(p, axis=0), axis=-1).sum(0)[None], np.linalg.norm(np.diff(p, axis=1), axis=-1).sum(1)[:, None]
        d = np.minimum(np.minimum(t, 1 - t) * lt, (1 - s) * ls) + .0008 * k.noise(p, .012, self.seed)
        line = np.exp(-((d - .0062) / .0011) ** 2)
        q = p * [.35, .35, 1.0] + .010 * k.noise(p, .05, self.seed + 1)[..., None]
        c = np.clip(1 - np.abs(k.noise(q, .040, self.seed + 2)) * 1.5, 0, 1) ** 2 * smooth(k.noise(p, .08, self.seed + 3), -.5, .3)
        soft = k.noise(q, .055, self.seed + 4)
        h = .0018 * soft - .0011 * c - .0010 * line - .0016 * np.exp(-(np.clip(d, 0, 1) / .0016) ** 2) + .0005 * k.fbm(p, .02, 31, 3)
        return h, dict(edge=np.clip(np.exp(-(d / .0030) ** 2) + .35 * np.clip(soft, 0, 1), 0, 1),
                       pull=np.clip(.22 * c + .8 * line + .55 * np.exp(-((d - .0085) / .005) ** 2), 0, 1), hole=0 * h)


def parts(dense, b):
    w, fall = wraps(b)
    out = []
    front = lambda a: np.exp(-(np.angle(np.exp(1j * np.asarray(a))) / .50) ** 2)
    broad = w.sheet(lambda s, t: H(BELT) + (s - .5) * (.084 + .040 * front(ring(t))), lambda s, t: ring(t), lambda s, t: .0095 + 0 * s)
    out.append(leather("belt", broad, 5, 41, dense, k.BROWN, thick=.0040))
    over = w.sheet(lambda s, t: H(BELT) + (s - .5) * .050, lambda s, t: ring(t), lambda s, t: .0135 + 0 * s)
    out.append(leather("belt_over", over, 3, 41, dense, k.BROWN, thick=.0030))
    rr = float(w.r(H(BELT), 0))
    plate = w.sheet(lambda s, t: H(BELT) + (s - .5) * (.112 - .020 * (2 * t - 1) ** 2), lambda s, t: (2 * t - 1) * .074 / rr, lambda s, t: .0190 + .003 * np.cos((2 * t - 1) * 1.4))
    out += armor("belt_plate", plate, 5, 9, dense, 21, 10, sides=None)
    out += studs("belt_stud", plate, [(.17, .10), (.17, .90), (.83, .10), (.83, .90)], dense)
    out = carried(out, "pelvis")

    def with_plate(p, top=1.045, full=1.01, much=1.):
        """Leather behind a hip plate swings with the plate, so neither cuts the other."""
        a = np.arctan2(p.v[:, 0], .035 - p.v[:, 1])
        for m, n in ((1, "l"), (-1, "r")):
            d = np.abs(np.angle(np.exp(1j * (a - m * (np.pi / 2 - .02)))))
            held(p, share(n), lambda v: smooth(d, .95, .66) * smooth(v[:, 2], top, full) * much)
        return p
    with_plate(out[0], 1.066, 1.036, .25)                                      # the belt's lower edge gives way to it a little

    # its top row is tucked in behind the belt: level with the belt's face the two would flicker
    skirt = fall.sheet(lambda s, t: H(BELT - .025) + s * (BELT - .025 - .852), lambda s, t: ring(t), lambda s, t: .0085 - .0030 * smooth(s, .12, .0))
    seam = marks.Seam(skirt, ("bottom",))
    out.append(with_plate(hang(leather("skirt", skirt, 7, 41, dense, seam=seam, thick=.0030), b)))
    for m, turn in ((1, 0), (-1, np.pi)):
        for i, (x, low) in enumerate(((-.071, .665), (0, .620), (.071, .665))):
            r = float(fall.r(H(.80), turn))
            sway = lambda s, i=i, m=m: .0045 * np.sin(s * 7.5 + 2.1 * i + m) * smooth(s, .35, .75)
            q = fall.sheet(lambda s, t, low=low: H(BELT - .025) + s * (BELT - .025 - low) + .003 * np.sin(5 * t + 2 * i) * smooth(s, .9, 1),
                           lambda s, t, x=x, r=r, turn=turn, sway=sway: turn + (x + (t - .5) * (.050 - .003 * smooth(s, .3, .7)) + sway(s)) / r,
                           lambda s, t, i=i, x=x: .0136 + (.0022 * np.sin(s * 10 + 1.9 * i) + .0030 * (x != 0)) * smooth(s, .35, .75) + .0016 * (1 - (2 * t - 1) ** 2))
            q = leather(f"strip_{m}_{i}", q, 12, 4, dense, seam=Strip(840 + 10 * i + 40 * (m > 0)), thick=.0046, inner=.2)
            x = smooth(q.v[:, 2], .99, .86)                         # held by the belt; below it swings on a joint of its own (follow.json)
            q.carry = {"pelvis": 1 - x, q.name: x}
            out.append(q)
    out += [with_plate(hang(p, b)) for p in seam.parts(dense, lambda s: {"pelvis": 1})]
    for m, n in ((1, "l"), (-1, "r")):
        def off(s, t):
            z = 1.020 - s * .252
            line = np.interp(z, [.77, 1.0], [.234, .190])              # the picture's straight outline
            have = fall.r(H(z), np.pi / 2 * m)
            return np.maximum(.0170, (line - have) * np.cos((2 * t - 1) * .5)) + .004 * smooth(s, .86, 1)
        # its front edge slants outward and down, as drawn
        hip = fall.sheet(lambda s, t: H(1.020) + s * (.205 + .047 * np.sin(np.pi * np.clip(t, 0, 1)) ** .8),
                         lambda s, t: m * (np.pi / 2 - .02) + (2 * t - 1) * (.60 + .04 * s - .16 * smooth(s, .55, 1)), off)
        p = armor(f"hip_{n}", hip, 7, 9, dense, 23, 10) + studs(f"hip_stud_{n}", hip, [(.10, .13), (.10, .87), (.84, .16), (.84, .84)], dense)
        out += carried(p, share(n))
        for j, g in enumerate((-.42, .42)):                             # the straps it hangs from
            a = np.pi / 2 * m + g
            z = np.linspace(BELT + .036, 1.007, 12)
            o = np.interp(z, [1.0, BELT - .065, BELT - .048, 1.16], [.0118, .0140, .0163, .0163])
            pts = np.where((z > BELT - .048)[:, None], w.at(H(z), a, o), fall.at(H(z), a, o))
            nn = w.at(H(z), a, o + .01) - w.at(H(z), a, o)
            q = k.belt(f"hanger_{n}_{j}", pts, nn, .026, .0030, k.OXBLOOD, relief=(lambda p, o, a, x: marks.leather_relief(p, o, a, x)) if dense else None, across=12 if dense else 1)
            x = HIP["thigh"] * smooth(1.065 - q.v[:, 2], 0, .05)
            q.carry = {"pelvis": 1 - x, f"thigh_{n}": x}
            out.append(q)
    return out
