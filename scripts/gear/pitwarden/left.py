"""The Pitwarden's smaller twin for the left shoulder: a dome with a low ridge and two plates (three steel plates), no
cut, no leather, its own strap round the upper arm, which rides the skin. One item with the large one. Space: her left is
+X already, the design's own space, so nothing is mirrored."""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import marks
import smithkit as k
from bodywrap import Wrap, skinned

import design as d

NAMES = ["guard_l_dome", "guard_l_plate_1", "guard_l_plate_2"]
# the highest line of each bow (x out, z up), then alpha, h, w and how far it reaches round to the front and the back
_b = np.array([[x - h * np.sin(a), z - h * np.cos(a), a, h, w, f, r] for x, z, a, h, w, f, r in [
    (.160, 1.550, .114, .145, .082, 1.36, 1.66),              # a low collar
    (.168, 1.515, .193, .128, .085, 1.20, 1.62),
    (.224, 1.511, .480, .099, .083, 1.45, 1.55),
    (.283, 1.449, .980, .103, .087, 1.38, 1.42),
    (.301, 1.408, 1.150, .106, .085, 1.26, 1.28),             # open in front and behind: the arm shows, as drawn
    (.316, 1.360, 1.320, .108, .081, 1.18, 1.20)]])
_b[1:4, 4] += .006                                          # room for the shirt behind when the arm swings forward
_b[1:4, 6] -= .12
FORM = d.Form(_b, wane=(.60, .40, 2.1))


STRAP_AT, STRAP_CLEAR = .099, .0122       # metres down the arm from the shoulder joint; its middle off the skin (shirt: .0085)


def arm_strap(body, dense):
    """Round the arm itself, on the skin; its two ends meet unseen under the last plate."""
    j, e = body.rest["upperarm_l"], body.rest["lowerarm_l"]
    near = lambda p: np.linalg.norm(p - j - np.clip((p - j) @ (e - j) / ((e - j) @ (e - j)), 0, 1)[:, None] * (e - j), axis=1) < .085
    arm = Wrap(body.cloud(["Body_UpperArms", "Body_Shoulders"], lambda p: (p[:, 0] > .15) & near(p)), [j, e], hull=True, soft=(.008, .08))
    line = arm.hoop(STRAP_AT, STRAP_CLEAR, (np.pi / 2 + .12, np.pi * 2.5 - .12), 80)
    return [skinned(p, body, ["Body_UpperArms"]) for p in marks.buckled(line, dense, None, 22, "arm_strap", 2)]


def guard(dense, body):
    lin = lambda n: np.linspace(0, 1, n)
    out = []

    def steel(name, sheet, r, c, ri, sides, joint, seed, shown=None):
        a = k.plate(name, sheet, r, c, inner_rows=ri, shown=shown, relief=marks.steel_relief(seed, 9) if dense else None)
        b = k.rim(name + "_rim", sheet, sides, r if len(sides) == 4 or dense else r[1:], c, d.CORNER_DENSE if dense else d.CORNER_LOW,
                  around=48 if dense else None, relief=marks.bronze_relief if dense else None, pieces=1 if dense else 3)
        for p in (a, b):
            p.carry = {joint: np.ones(len(p.v))}
        out.extend((a, b))
    steel("dome_l", FORM.dome, lin(420) if dense else np.array([0, .16, .29, .37, .46, .57, .69, .84, 1.]), lin(480) if dense else np.r_[0, .02, lin(19)[1:-1], .98, 1],
          lin(60) if dense else np.array([0, .28, .55, 1.]), ("back", "bottom", "front", "top"), NAMES[0], 61)
    for i, sh in enumerate(FORM.plates):
        steel(f"plate_l_{i + 1}", sh, lin(150) if dense else np.array([0, sh.lap, 1.]), lin(420) if dense else lin(15),
              lin(30) if dense else np.array([0, 1.]), ("back", "bottom", "front"), NAMES[i + 1], 62 + i, (sh.lap * .75, 1))
    for j, (sh, s, t, size) in enumerate([(FORM.dome, .54, .915, k.RIVET_SMALL), (FORM.dome, .88, .93, k.RIVET_LARGE),
                                          (FORM.plates[0], .68, .915, k.RIVET_SMALL), (FORM.plates[1], .68, .905, k.RIVET_SMALL)]):
        for m, tt in enumerate((t, 1 - t)):
            p, n, *_ = sh.frame(s, tt)
            r = k.rivet(f"rivet_l_{j}_{m}", p, n, size, sides=60 if dense else 8, rings=22 if dense else None,
                        relief=marks.rivet_relief if dense else None)
            r.carry, r.group = {NAMES[max(0, j - 1)]: np.ones(len(r.v))}, "rivets"
            out.append(r)
    return [k.outward(p) for p in out] + arm_strap(body, dense)


if __name__ == "__main__":
    import forge
    from bodywrap import Body
    forge.save_low(guard(False, Body()), sys.argv[1], 2048)
