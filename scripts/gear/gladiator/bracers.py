"""The bracers: a brown leather cuff, a steel plate on its outer half, two straps. Made left, mirrored."""
from common import *


def arm(b, hull=True):
    e, h = b.rest["lowerarm_l"], b.rest["hand_l"]
    c = b.cloud(["Body_Forearms", "Body_Hands"], lambda p: (p[:, 0] > 0) & (p[:, 2] > .955))
    return Wrap(c, [e, h], hull=hull, soft=(.012, .10))


OUT = 1.45                    # the way the plate looks: her left, a little back


def parts(dense, b):
    w = arm(b)
    L = w.len
    out = []
    cuff = w.sheet(lambda s, t: L * (.20 + .74 * s), lambda s, t: OUT + 2 * np.pi * (t - .5) * .9999,
                   lambda s, t: .0095 + .010 * smooth(1 - s, .72, 1.) + 0 * t)
    out.append(leather("cuff", cuff, 6, 19, dense, k.BROWN))
    plate = w.sheet(lambda s, t: L * (.17 + .72 * s), lambda s, t: OUT + (2 * t - 1) * (1.02 - .22 * s),
                    lambda s, t: .0155 + .012 * smooth(1 - s, .70, 1.) + .004 * np.cos((2 * t - 1) * 1.2))
    out += armor("plate", plate, 6, 9, dense, 31, 12) + studs("stud", plate, [(.10, .12), (.10, .88), (.90, .14), (.90, .86)], dense)
    for i, (h, at) in enumerate(((.38, .055), (.76, None))):
        out += strap(f"band_{i}", w.hoop(L * h, .0140, (OUT + .85, OUT + 2 * np.pi - .85), 40), dense, at=at, low=12, pieces=1)
    out = carried(out, "lowerarm_l")
    return out + mirrored(out)
