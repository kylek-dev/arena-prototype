"""The gloves: the hand's own skin pushed outward, brown leather, a cuff and a small steel plate on the back of the hand."""
from common import *


def parts(dense, b):
    e, h = b.rest["lowerarm_l"], b.rest["hand_l"]
    d = (h - e) / np.linalg.norm(h - e)
    keep = lambda p: (p[:, 0] > 0) & (((p - h) @ d) > -.055)
    s = Shell(b, ["Body_Forearms", "Body_Hands"], keep, lambda p: .0030 + .0015 * smooth(-((p - h) @ d), -.02, .03), ease=1)
    out = [s.part("glove", k.BROWN)]
    c = b.cloud(["Body_Hands", "Body_Forearms"], lambda p: (p[:, 0] > 0) & (p[:, 2] > .87))
    m = b.rest["middle_01_l"]
    w = Wrap(c, [h - d * .03, m], hull=True, soft=(.008, .12))
    plate = w.sheet(lambda s, t: w.len * (.16 + .62 * s), lambda s, t: 1.75 + (2 * t - 1) * (.78 + .1 * s), lambda s, t: .0085 + 0 * s)
    out += carried(armor("hand_plate", plate, 4, 6, dense, 41, 4) + studs("stud", plate, [(.2, .5)], dense), "hand_l")
    return out + mirrored(out)
