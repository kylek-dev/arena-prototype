"""The chest: a sleeveless coat of fine dark bronze mail to just below the belt, cut away in front, edged in brown leather,
closed down the front by a leather placket and at the collar by a seashell clasp."""
from tide import *
import reliefs

HIDES = {"body": ["Body_Chest with:shirt"], "seacoat": [":2"]}
ARM = .174


def belly(v):
    """How far the mail stands off her: straight over the waist, close under the belt."""
    return np.interp(v, [1.04, 1.095, 1.125, 1.15, 1.185, 1.24, 1.30, 1.40], [.0045, .0048, .0100, .0135, .0150, .0110, .0080, .0085])


@lru_cache(None)
def shell():
    b, t = body(), trunk()

    def keep(p):
        a = np.abs(angle(p))
        neck = np.interp(a, [0, .5, 1.0, 1.6, np.pi], [1.448, 1.462, 1.490, 1.502, 1.500])
        return np.minimum.reduce([p[:, 2] - 1.076, neck - p[:, 2], ARM - np.abs(p[:, 0])])

    def off(p):
        r = p - [0, .055, 0]
        have, a = np.hypot(r[:, 0], r[:, 1]), np.arctan2(r[:, 0], -r[:, 1])
        want = t.w.r(TOP - p[:, 2], a) + belly(p[:, 2])
        lift = np.clip((want - have) * np.interp(np.abs(np.cos(a)), [0, .5], [.92, .97]), .0050, .044)
        x = smooth(p[:, 2], 1.445, 1.40)
        return lift * x + (1 - x) * .0085
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Trunks"], keep, off, ease=3)
    for r in s.rims():
        evened(s, r, 6)
    return s


@lru_cache(None)
def face():
    """The mail's own face, to lay leather and clasp on."""
    c = cloud_of(shell(), lambda p: (np.abs(p[:, 0]) < ARM) & (p[:, 2] < 1.50))
    return Round(Wrap(c, [[0, .045, TOPZ], [0, .045, 1.08]], hull=True, soft=(.006, .07)), .15, TOPZ)


def edge_z(a):
    """The mail's hem, by angle: level behind and at the sides, up to the belt in front."""
    return np.interp(np.abs(a), [0, .48, .62, .85, 1.15, 1.5, np.pi], [1.056, 1.054, 1.040, 1.022, 1.012, 1.008, 1.008])


CLASP = (1.468, .098)                                            # its hinge's height, how far the shell reaches below


def clasp(dense):
    g = face()

    def at(x, y, off):
        z = CLASP[0] - y
        return g.at(x / .150 * g.R * 1.05, z, .0075 + off)
    out = [fan("clasp", at, CLASP[1], 1.42, 9, dense, mat=BRONZE, rib=.0062, crown=.0110, first=.13, scallop=.07, wide=.74, short=.30)]
    q = np.array([(-.031, 1.459), (.031, 1.459), (.026, 1.479), (-.026, 1.479)]) * [g.R / .150 * 1.05, 1]
    out.append(panel("clasp_hinge", g, q, dense, BRONZE, .0125, thick=.006, r=.003, step=.02, relief=reliefs.blows(91, 3)))
    return out


def parts(dense, b):
    s, f, g = shell(), fall(), face()
    out = [s.dense("mail", RINGS, reliefs.EVEN, 3) if dense else s.part("mail", RINGS)]
    # below the belt: one panel round her, open in front
    a = np.linspace(.42, 2 * np.pi - .42, 61)
    q = np.r_[np.c_[a * f.R, edge_z((a + np.pi) % (2 * np.pi) - np.pi)], [(a[-1] * f.R, 1.100), (a[0] * f.R, 1.100)]]
    lie = lambda u, v: PEPLUM - .0014 * smooth(v, 1.05, 1.09) + folds(u, v)
    out.append(panel("mail_hem", f, q, dense, RINGS, lie, thick=.0028, r=0, step=.030, relief=reliefs.EVEN))
    out.append(hard(binding("hem_edge", f, q, dense, lie, thick=.0028, r=0, step=.030, width=.0125, proud=.0014, span=(0, 60), pieces=4), EDGE))
    for i, r in enumerate(s.rims()):
        m = s.v[r].mean(0)
        if m[2] > 1.2:
            out.append(hard(bind_edge("neckline" if abs(m[0]) < .1 else f"armhole_{i}", s, r, dense, .013, .0016), EDGE))
    # the second band round the neck, the placket and the side seams
    n = np.linspace(-2.6, 2.6, 60)
    low = np.interp(np.abs(n), [0, .5, .9, 1.3, 1.8, 2.6], [1.405, 1.425, 1.452, 1.470, 1.474, 1.474])
    for dx in (-.0068, .0068):
        z = np.linspace(1.085, 1.392, 14)
        out.append(ribbon(f"placket_{'l' if dx > 0 else 'r'}", g, np.c_[g.by_x(np.full(14, dx), z), z], .0132, dense, EDGE, .0030, thick=.0034, low=14, pieces=1))
    for sg in (1, -1):
        z = np.linspace(1.085, 1.30, 10)
        out.append(ribbon(f"side_{'l' if sg > 0 else 'r'}", g, np.c_[np.full(10, sg * np.pi / 2 * g.R), z], .013, dense, EDGE, .0026, thick=.0034, low=8, pieces=1))
    out = [p if dense else robed(p) for p in out]
    c = clasp(dense)
    if not dense:                                                # one stiff piece on the breastbone
        w = trunk_ride(np.array([[0, -.09, 1.42]]))
        c = [rigid(p, {n_: float(x[0]) for n_, x in w.items() if x[0] > .01}) for p in c]
    return out + c
