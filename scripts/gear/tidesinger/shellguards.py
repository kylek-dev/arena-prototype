"""The shoulders: a matching pair, each a bronze dome with a low flange at the neck and a seashell raised on it, and two
ribbed plates below it over the arm. They follow the arm by shares (follow.json, ADR 0208); a strap round the arm holds them."""
from tide import *

TELLS = {"behind": .018}         # a raised arm brings the guards to the staff on her back
import marks
from pauldrons import arm_strap, d
from tunic import STRAP

HIDES = {}
PLATES = ["shell_dome_l", "shell_plate_1_l", "shell_plate_2_l"]
# each bow's highest line (x out, z up), alpha, h, w, reach to the front and the back
_b = np.array([[x - h * np.sin(a), z - h * np.cos(a), a, h, w, f, r] for x, z, a, h, w, f, r in [
    (.150, 1.534, .114, .140, .094, 1.38, 1.60),
    (.166, 1.514, .193, .130, .094, 1.24, 1.60),
    (.214, 1.506, .480, .104, .096, 1.48, 1.56),
    (.272, 1.400, 1.010, .108, .099, 1.40, 1.46),
    (.298, 1.346, 1.170, .112, .094, 1.24, 1.30),
    (.318, 1.291, 1.310, .114, .088, 1.14, 1.18)]])
FORM = d.Form(_b, wane=(.60, .40, 2.0))
RIBS = 9


def ribbed(sh, ribs=9, high=.0060):
    """A lower plate with round ridges running down it, strongest at its edge."""
    u = np.linspace(0, 1, 400)
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(sh.at(.85 + 0 * u, u), axis=0), axis=1))]
    run /= run[-1]                                               # even along the edge, not in t

    def at(s, t):
        p, n, *_ = sh.frame(s, t)
        s, t = np.broadcast_arrays(np.asarray(s, float), np.asarray(t, float))
        c = np.abs(np.sin(np.pi * ribs * np.interp(t, u, run))) ** .75
        return p + n * (high * (c - .3) * smooth(s, sh.lap * .8, 1) * smooth(np.minimum(t, 1 - t), .0, .05))[..., None]
    q = k.Sheet(at)
    q.lap, q.cols = sh.lap, np.interp(np.linspace(0, 1, 4 * ribs + 1), run, u)
    return q


def on_dome(hinge=.90):
    """Metres beside and up from a hinge at the middle of the dome's rim -> the dome's face."""
    sh = FORM.dome
    s = np.linspace(.18, 1, 60)
    *_, ls, _ = sh.frame(s, .5 + 0 * s)
    up = np.r_[0, np.cumsum((ls[1:] + ls[:-1]) / 2 * np.diff(s))]
    y0 = np.interp(hinge, s, up)

    def at(x, y, off):
        s_ = np.interp(y0 - y, up, s)
        *_, lt = sh.frame(s_, .5 + 0 * s_)
        p, n, *_ = sh.frame(s_, .5 + x / lt)
        return p + n * np.asarray(off)[..., None]
    return at, y0


def metal(dense):
    out = []

    def one(name, sheet, r, c, ri, sides, joint, shown=None):
        if dense:
            r, c, ri = lin(300) if name == "dome" else lin(150), lin(480), lin(40)
        a = k.plate(name, sheet, r, c, inner_rows=ri, shown=shown, mat=BRONZE, relief=marks.steel_relief(71 + len(name) + len(out), 10) if dense else None)
        e = k.rim(name + "_rim", sheet, sides, r if len(sides) == 4 or dense else r[1:], c, d.CORNER_DENSE if dense else d.CORNER_LOW, mat=BRIGHT, pieces=1 if dense else 3,
                  around=40 if dense else None, relief=marks.bronze_relief if dense else None, width=.0075, proud=.0024)
        out.extend(rigid(p, joint) for p in (a, e))
    one("dome", FORM.dome, np.array([0, .14, .26, .34, .42, .52, .64, .76, .88, 1.]), np.r_[0, .02, lin(23)[1:-1], .98, 1], np.array([0, .26, .5, .76, 1.]), ("back", "bottom", "front", "top"), PLATES[0])
    at, y0 = on_dome()
    out.append(rigid(fan("dome_shell", at, y0 * .90, 1.36, RIBS, dense, rib=.0085, crown=.0075, scallop=.06, short=.08), PLATES[0]))
    p, n, *_ = FORM.dome.frame(.90, .5)
    out.append(rigid(stud("dome_knob", p + n * .003, n, dense, .022), PLATES[0]))
    out[-1].mat = BRIGHT
    for i, sh in enumerate(FORM.plates):
        sh = ribbed(sh)
        one(f"plate_{i + 1}", sh, np.array([0, sh.lap, 1.]), sh.cols, np.array([0, 1.]), ("back", "bottom", "front"), PLATES[i + 1], (sh.lap * .75, 1))
    return out


def parts(dense, b):
    out = metal(dense) + [arm_strap(b, "arm_strap", STRAP, dense)]
    out[-1].mat = EDGE
    return out + mirrored(out)
