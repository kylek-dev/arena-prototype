"""The forearms: a black leather cuff with two straps, and on its outer side one long plate of old bone."""
from base import *
import wear
from vambraces import OUT, R, arm

HIDES = {"coat": [":2"], "undercoat": [":2"]}
FACE = .0185


def plate(u, v):
    a = u / R - OUT
    return FACE + .0050 * np.cos(np.clip(a, -1.2, 1.2) * 1.25) + .0060 * smooth(v, .085, .020) + .0035 * smooth(v, .175, .215)


def parts(dense, b):
    s = arm()
    line = lambda z, t=0.: (lambda x: np.c_[(OUT + 2 * np.pi * np.asarray(x, float)) * R, z + t * np.cos(2 * np.pi * np.asarray(x, float))])

    def cuff(x, y):
        z = .124 + y * .104
        return .0098 + .0046 * smooth(z, .066, .020) + .0016 * np.sin(z / .026 * 2 * np.pi + 1.3 * np.sin(2 * np.pi * x)) * smooth(z, .10, .16)
    out = [ribbon("cuff", s, line(.124, -.006), .208, dense, LEATHER, cuff, thick=.0034, low=18, across=9, closed=True, pieces=1)]
    for i, (z, w) in enumerate(((.066, .024), (.168, .024))):
        out.append(ribbon(f"strap_{i}", s, line(z, -.004), w, dense, LEATHER, .0142 - .0014 * i, thick=.0040, low=18, closed=True, pieces=1))
    q = np.array([(-.10, .012), (.40, .022), (.80, .034), (.78, .072), (.58, .112), (.54, .150), (.62, .186), (.42, .212), (0, .220), (-.42, .212), (-.62, .186), (-.54, .150), (-.60, .112), (-.80, .070), (-.70, .030)]) * [R, 1] + [OUT * R, 0]
    under = (q - [OUT * R, .115]) * [1.30, 1.09] + [OUT * R, .115]
    out.append(panel("bone_bed", s, under, dense, LEATHER, lambda u, v: np.maximum(plate(u, v) - .0068, .0168), thick=.0040, r=.010, step=.020))
    out.append(binding("bone_bed_edge", s, under, dense, lambda u, v: np.maximum(plate(u, v) - .0068, .0168), thick=.0040, r=.010, step=.020, width=.0050, pieces=2))
    out.append(panel("bone", s, q, dense, BONE, plate, thick=.0058, r=.009, step=.017, relief=wear.old_bone(311)))
    out += studs("bone_rivet", s, [(OUT * R + d * R, z) for d, z in ((0, .038), (0, .196))], dense, plate, .0105)
    out = ride(out, {"lowerarm_l": 1.})
    return out + mirrored(out)
