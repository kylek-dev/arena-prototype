"""The Pitwarden's smaller twin for the left shoulder: a dome with a low ridge and two plates (three steel plates), no
cut, no leather, its own strap round the upper arm. One item with the large one. Space: her left is +X already, the
design's own space, so nothing is mirrored."""
import os
import sys

import numpy as np
from scipy.spatial import ConvexHull

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import marks
import smithkit as k

import design as d

NAMES = ["guard_l_dome", "guard_l_plate_1", "guard_l_plate_2"]
_b = np.array(d.BOWS[:6])
_b[0, 1] -= .008; _b[0, 3] -= .002; _b[0, 4] -= .010        # a low ridge
_b[:, 4] *= .95
_b[1, 3] -= .002
_b[3:, 1] += [.004, .007, .012]                             # the plates sit closer together
_b[3:, 5] = [1.36, 1.14, 1.02]                               # open in front and behind: the arm shows, as drawn
_b[3:, 6] = [1.38, 1.14, 1.02]
_b[2, 5:] = [1.45, 1.55]
FORM = d.Form(_b)


def arm_strap(body, dense):
    """Round the upper arm from under the last plate's front corner to its back corner."""
    q = 4.55
    f, r = FORM.sunk(q, .80, .0085), FORM.sunk(q, -.80, .0085)
    j, e = body.rest["upperarm_l"], body.rest["lowerarm_l"]
    way = (e - j) / np.linalg.norm(e - j)
    mid = (f + r) / 2
    n = np.cross(f - r, way); n /= np.linalg.norm(n)                     # out of the arm, to the plate's middle
    n *= np.sign(n[0])
    ax = np.cross(f - r, n); ax /= np.linalg.norm(ax)                    # the strap's plane holds both ends
    x = (f - r) / np.linalg.norm(f - r)
    c = body.cloud(["Body_UpperArms", "Body_Shoulders", "Body_Chest"], lambda p: p[:, 0] > .19) - mid
    c = c[np.abs(c @ ax) < .012]
    p = np.c_[c @ x, c @ n]
    p = p[p[:, 1] < .03]
    p = p[ConvexHull(p).vertices]
    a = np.linspace(0, 2 * np.pi, 20, endpoint=False)
    p = (p[:, None] + .0085 * np.c_[np.cos(a), np.sin(a)]).reshape(-1, 2)
    h = np.linalg.norm(f - r) / 2
    p = np.vstack([p[p[:, 1] < -.004], [[h, 0], [-h, 0]]])
    loop = p[ConvexHull(p).vertices]
    i, o = [int(np.argmin(np.linalg.norm(loop - e_, axis=1))) for e_ in ([h, 0], [-h, 0])]
    m = len(loop)
    runs = [loop[[(i + s * u) % m for u in range((s * (o - i)) % m + 1)]] for s in (1, -1)]
    run = max(runs, key=len)
    P = mid + run[:, :1] * x + run[:, 1:] * n
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]
    u = np.linspace(0, al[-1], 60)
    P = np.stack([np.interp(u, al, P[:, z]) for z in range(3)], 1)
    P = d.gaussian_filter1d(P, 2, axis=0, mode="nearest")
    t = np.gradient(P, axis=0)
    O = np.cross(t, ax)
    O *= np.sign((O * (P - (mid - n * .05))).sum(1).mean())
    return marks.buckled((P, O / np.linalg.norm(O, axis=1)[:, None]), dense, None, 14, "arm_strap", 1)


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
    steel("dome_l", FORM.dome, lin(420) if dense else np.array([0, .15, .28, .36, .48, .64, .82, 1.]), lin(480) if dense else np.r_[0, .02, lin(19)[1:-1], .98, 1],
          lin(60) if dense else np.array([0, .28, .55, 1.]), ("back", "bottom", "front", "top"), NAMES[0], 61)
    for i, sh in enumerate(FORM.plates):
        steel(f"plate_l_{i + 1}", sh, lin(150) if dense else np.array([0, sh.lap, 1.]), lin(420) if dense else lin(15),
              lin(30) if dense else np.array([0, 1.]), ("back", "bottom", "front"), NAMES[i + 1], 62 + i, (sh.lap * .75, 1))
    for j, (sh, s, t, size) in enumerate([(FORM.dome, .52, .945, k.RIVET_SMALL), (FORM.dome, .88, .93, k.RIVET_LARGE),
                                          (FORM.plates[0], .68, .915, k.RIVET_SMALL), (FORM.plates[1], .68, .905, k.RIVET_SMALL)]):
        for m, tt in enumerate((t, 1 - t)):
            p, n, *_ = sh.frame(s, tt)
            r = k.rivet(f"rivet_l_{j}_{m}", p, n, size, sides=60 if dense else 8, rings=22 if dense else None,
                        relief=marks.rivet_relief if dense else None)
            r.carry, r.group = {NAMES[max(0, j - 1)]: np.ones(len(r.v))}, "rivets"
            out.append(r)
    for p in arm_strap(body, dense):
        p.carry = {NAMES[2]: np.ones(len(p.v))}
        out.append(p)
    return out


if __name__ == "__main__":
    import forge
    from bodywrap import Body
    forge.save_low(guard(False, Body()), sys.argv[1], 2048)
