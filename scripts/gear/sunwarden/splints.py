"""The bracers: a brown cuff wound with slanting wraps, one riveted steel splint down its outer side. Rides the forearm."""
from base import *
import reliefs
from vambraces import OUT, R, arm

HIDES = {"tunic": [":2"]}
FACE = .0186


def splint(u, v):
    a = u / R - OUT
    return FACE + .0028 * np.cos(a * 1.3) + .0050 * smooth(v, .075, .020)


def parts(dense, b):
    s = arm()
    line = lambda z, t=0., ph=0.: (lambda x: np.c_[(OUT + 2 * np.pi * np.asarray(x, float)) * R, z + t * np.cos(2 * np.pi * np.asarray(x, float) + ph)])

    def cuff(x, y):
        z = .122 + y * .098
        return .0098 + .0042 * smooth(z, .070, .024) + .0012 * np.sin(z / .021 * 2 * np.pi + 1.4 * np.sin(2 * np.pi * x))
    out = [ribbon("cuff", s, line(.122, .004), .196, dense, LEATHER, cuff, thick=.0030, low=16, across=9, closed=True, pieces=1)]
    for i, (z, t, ph, w) in enumerate(((.086, .017, .6, .026), (.124, -.017, .4, .026), (.158, .014, .7, .026), (.190, -.009, .2, .024))):
        out.append(ribbon(f"wrap_{i}", s, line(z, t, ph), w, dense, LEATHER, .0132 + .0004 * i, thick=.0026, low=16, closed=True, pieces=1))
    q = np.array([(-.80, .018), (.80, .018), (.84, .10), (.72, .196), (-.72, .196), (-.84, .10)]) * [R, 1] + [OUT * R, 0]
    out.append(panel("splint", s, q, dense, STEEL, splint, thick=.0024, r=.006, step=.020, relief=reliefs.blows(41)))
    out += studs("splint_stud", s, [(OUT * R + d * R, z) for d, z in ((0, .034), (0, .108), (0, .181))], dense, splint, .0100)
    e = line(.052, .003)
    out.append(ribbon("strap", s, lambda x: np.c_[(OUT + .88 + (2 * np.pi - 1.76) * np.asarray(x, float)) * R, .056 + 0 * np.asarray(x, float)], .022, dense, LEATHER,
                      lambda x, y: .0172 - .0050 * (1 - smooth(np.minimum(x, 1 - x), .0, .07)), low=12, pieces=1))

    def at(x, y):
        u = (OUT + 4.75) * R + y
        return s.frame(u, .056 + x, .0186)
    out += frame_buckle("strap_buckle", at, dense, (.0145, .0120), (.0021, .0018))
    out = ride(out, {"lowerarm_l": 1.})
    return out + mirrored(out)
