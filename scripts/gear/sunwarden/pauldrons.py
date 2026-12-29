"""The shoulders, uneven on purpose: on her right a steel dome with a high ridge and two plates, on her left one cap of
brown leather. Both follow the arm by shares (follow.json, ADR 0208); a strap round each arm holds them."""
from base import *
import marks
import reliefs
import mantle as _mantle
from matplotlib.path import Path as MplPath
from scipy.spatial import cKDTree
from tunic import STRAP

HERE_ = os.path.join(HERE, "..", "pitwarden")
sys.path.append(HERE_)
import design as d

HIDES = {"tunic": [":3"], "hauberk": [":1"]}                                 # what cover.py found them to hide in every clip
PLATES = ["steel_dome", "steel_plate_1", "steel_plate_2"]
# each bow's highest line (x out, z up), alpha, h, w, reach to the front and the back
_b = np.array([[x - h * np.sin(a), z - h * np.cos(a), a, h, w, f, r] for x, z, a, h, w, f, r in [
    (.172, 1.568, .114, .156, .096, 1.42, 1.66),
    (.179, 1.523, .193, .138, .096, 1.24, 1.62),
    (.238, 1.516, .480, .106, .097, 1.50, 1.58),
    (.306, 1.414, 1.010, .112, .099, 1.40, 1.46),
    (.318, 1.370, 1.170, .114, .093, 1.20, 1.26),
    (.326, 1.328, 1.310, .115, .087, 1.12, 1.16)]])
FORM = d.Form(_b, wane=(.60, .40, 2.0))
CAP = [(1.12, .070), (1.24, .120), (1.18, .168), (.60, .214), (0, .247), (-.60, .216), (-1.20, .172), (-1.28, .120), (-1.10, .070), (-.5, .058), (0, .056), (.5, .058)]


def cap_off(u, v):
    return .0230 + .0020 * np.cos(u / _mantle.R) + .0045 * smooth(v, .100, .060) + .0190 * smooth(v, .130, .245)


@lru_cache(None)
def _cap_face():
    """The leather's outer face as points, and how far in from its edge each lies."""
    s, q = _mantle.droop(), np.array(CAP) * [_mantle.R, 1]
    u, v = [x.ravel() for x in np.meshgrid(np.linspace(-1.35, 1.35, 70) * _mantle.R, np.linspace(-.01, .26, 80))]
    a, b = q, np.roll(q, -1, 0)
    p = np.c_[u, v][:, None]
    t = np.clip(((p - a) * (b - a)).sum(-1) / ((b - a) ** 2).sum(-1), 0, 1)
    d = np.linalg.norm(p - a - t[..., None] * (b - a), axis=-1).min(1)
    return cKDTree(s.at(u, v, cap_off(u, v)).reshape(-1, 3)), np.where(MplPath(q).contains_points(np.c_[u, v]), d, -d)


def beside_cap(p):
    """0 to 1, how surely a point of the sleeve lies under the leather or at its edge."""
    tree, inside = _cap_face()
    d, i = tree.query(p)
    return smooth(inside[i], -.022, -.004) * smooth(d, .055, .040) * (p[:, 0] > 0)


def under_cap(p, carry):
    """The sleeve under the leather goes with the leather, the more the farther in from its edge: it cannot come up through
    it then, whatever the arm does (ADR 0208)."""
    tree, inside = _cap_face()
    d, i = tree.query(p)
    g = smooth(inside[i], -.010, .014) * smooth(d, .055, .040) * (p[:, 0] > 0)
    x = smooth(p[:, 0], .175, .245)
    return {n: w * (1 - g) for n, w in carry.items()} | {"leather_top": g * (1 - x), "leather_low": g * x}


def steel(dense):
    out = []

    def one(name, sheet, r, c, ri, sides, joint, shown=None):
        if dense:
            r, c, ri = lin(300) if name == "dome" else lin(150), lin(480), lin(40)
        a = k.plate(name, sheet, r, c, inner_rows=ri, shown=shown, mat=STEEL, relief=marks.steel_relief(31 + len(name) + len(out), 16) if dense else None)
        e = k.rim(name + "_rim", sheet, sides, r if len(sides) == 4 or dense else r[1:], c, d.CORNER_DENSE if dense else d.CORNER_LOW, mat=RIM, pieces=1 if dense else 3,
                  around=40 if dense else None, relief=marks.bronze_relief if dense else None)
        out.extend(rigid(p, joint) for p in (a, e))
    one("dome", FORM.dome, np.array([0, .14, .26, .34, .42, .52, .64, .76, .88, 1.]), np.r_[0, .02, lin(23)[1:-1], .98, 1], np.array([0, .26, .5, .76, 1.]), ("back", "bottom", "front", "top"), PLATES[0])
    for i, sh in enumerate(FORM.plates):
        one(f"plate_{i + 1}", sh, np.array([0, sh.lap, 1.]), lin(19), np.array([0, 1.]), ("back", "bottom", "front"), PLATES[i + 1], (sh.lap * .75, 1))
    for j, (sh, s, t) in enumerate(((FORM.dome, .50, .92), (FORM.dome, .86, .93), (FORM.plates[0], .68, .915), (FORM.plates[1], .68, .905))):
        for m, tt in enumerate((t, 1 - t)):
            p, n, *_ = sh.frame(s, tt)
            q = stud(f"steel_stud_{j}_{m}", p, n, dense, RIVET)
            out.append(rigid(q, PLATES[max(0, j - 1)]))
    return out


def arm_strap(b, name, at, dense):
    import left
    j, e = b.rest["upperarm_l"], b.rest["lowerarm_l"]
    near = lambda p: np.linalg.norm(p - j - np.clip((p - j) @ (e - j) / ((e - j) @ (e - j)), 0, 1)[:, None] * (e - j), axis=1) < .085
    w = Round(Wrap(b.cloud(["Body_UpperArms", "Body_Shoulders"], lambda p: (p[:, 0] > .15) & near(p)), [j, e], hull=True, soft=(.008, .08)), .05)
    return skinned(ribbon(name, w, lambda x: np.c_[2 * np.pi * np.asarray(x, float) * w.R, np.full(np.shape(x), at)], .026, dense, LEATHER, .0185, low=18, closed=True, pieces=2), b, ["Body_UpperArms"])


def parts(dense, b):
    right = [mirrored([p])[0] for p in steel(dense) + [arm_strap(b, "arm_strap", STRAP, dense)]]
    for p in right:
        if p.name.startswith("dome_rim") and not dense:                  # behind, the rim lay flush with the dome for a finger's width
            out = p.v - [-.20, .04, 1.42]
            p.v = p.v + out / np.linalg.norm(out, axis=1)[:, None] * (.0009 * smooth(np.linalg.norm(p.v - [-.174, .156, 1.435], axis=1), .070, .045))[:, None]
    s = _mantle.droop()
    q = np.array(CAP) * [_mantle.R, 1]
    r = [.010, .03, .016, .05, .05, .05, .016, .03, .010, .05, .05, .05]
    cap = [panel("cap", s, q, dense, LEATHER, cap_off, thick=.0044, r=r, step=.015, relief=reliefs.scuffed(33, creased=.7, size=.06)),
           binding("cap_edge", s, q, dense, cap_off, thick=.0044, r=r, step=.015, width=.0085, proud=.0012, pieces=3)]
    cap[1].mat = LEATHER
    cap += studs("cap_stud", s, [(1.00 * _mantle.R, .086), (-1.02 * _mantle.R, .086)], dense, cap_off, .0105)
    for p in cap:
        at = np.tile(p.v.mean(0), (len(p.v), 1)) if p.name.startswith("cap_stud") else p.v
        x = smooth(at[:, 0], .175, .245)
        p.carry = {"leather_top": 1 - x, "leather_low": x}
    return right + cap + [arm_strap(b, "arm_strap_left", STRAP, dense)]
