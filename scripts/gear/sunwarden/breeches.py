"""The trousers: ash gray wool, full over the thigh and gathered above the boots, and on each knee a steel frame filled with
mail, held by two straps behind."""
from matplotlib.path import Path as MplPath

from base import *
import reliefs

HIDES = {"body": ["Trunks", "Body_Knees", "Body_Calves"]}
KNEE = .6
END = .285


def rolls(p):
    x, y, z = np.abs(p[:, 0]) - .118, p[:, 1] - .04, p[:, 2]
    a = np.arctan2(x, -y)
    band = np.exp(-((z - .418) / .038) ** 2) + .7 * np.exp(-((z - .628) / .035) ** 2)
    u = (z + .014 * np.sin(a + .6) + .012 * noise(p, .07, 811)) / .036 * np.pi * 2
    return band * np.sin(u)


@lru_cache(None)
def shell():
    keep = lambda p: np.minimum(p[:, 2] - END, 1.070 - p[:, 2])

    def off(p):
        return np.interp(p[:, 2], [END, .345, .362, .385, .42, .455, .49, .54, .585, .635, .68, .72, .80, .90, .97, 1.07],
                         [.0024, .0024, .0110, .0205, .0215, .0200, .0180, .0170, .0190, .0175, .0080, .0055, .0045, .0040, .0036, .0028])
    return Shell(body(), ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves", "Body_Shins"], keep, off, ease=3).fold(lambda p: .0050 * rolls(p))


@lru_cache(None)
def cloth():
    """The left leg's own face, to lay the knee on."""
    c = cloud_of(shell(), lambda p: (p[:, 0] > .010) & (p[:, 2] < .90))
    m = [[.112, .045, .90], [.112, .045, .80], [.114, .036, .68], [.115, .024, .56], [.128, .036, .44], [.130, .040, .30]]
    return Round(Wrap(c, m, hull=True, soft=(.010, .10)), .085, .90)


KC = np.array([12.4, 50.6])                      # the guard's middle: x, height (centimetres)
SHIELD = [1.20, 1.03] * np.array([(0, 8.3), (3.6, 7.3), (5.9, 6.2), (6.5, 3.2), (6.6, -1.5), (6.1, -4.6), (3.4, -6.9), (0, -8.1), (-3.4, -6.9), (-6.1, -4.6), (-6.6, -1.5), (-6.5, 3.2), (-5.9, 6.2), (-3.6, 7.3)])


def knee_face(u, v):
    s = cloth()
    c = s.trace([KC], off=.006)[0]
    r = ((u - c[0]) / .070) ** 2 + ((v - c[1]) / .088) ** 2
    return .0060 + .0100 * np.clip(1 - r, 0, 1)


def worn(p, n):
    w = rolls(p)
    h, a = reliefs.wool(p, n, seed=511, size=.055, deep=.0026, way=(1, 1, 1.6))
    seam = np.exp(-((p[:, 1] - .052) / .0014) ** 2) * (np.abs(np.abs(p[:, 0]) - .115) > .030)
    return h - .0011 * seam, dict(edge=np.clip(a["edge"] + .5 * np.clip(w, 0, 1), 0, 1), pull=np.clip(a["pull"] + .8 * np.clip(-w, 0, 1) + .5 * seam, 0, 1), hole=0 * h)


def parts(dense, b):
    s, g = shell(), cloth()
    from hauberk import without
    q = g.trace(KC + SHIELD, off=.008)
    inside = MplPath(g.trace(KC + SHIELD * [.80, .82], off=.008))

    def behind(p):                                                       # never seen, and it would come through when she kneels
        l = np.c_[np.abs(p[:, 0]), p[:, 1:]]
        a = np.arctan2(l[:, 0] - np.interp(l[:, 2], [.40, .44, .56, .68], [.129, .128, .115, .114]), -(l[:, 1] - .030))
        return inside.contains_points(np.c_[a * g.R, l[:, 2]])
    out = [s.dense("trousers", CLOTH, worn, 4) if dense else covered(without(s.part("trousers", CLOTH), behind), {1: lambda p: p[:, 2] > .710})]
    knee = {"calf_l": 1 - KNEE, "thigh_l": KNEE}
    r = [.006, .02, .012, .02, .02, .02, .02, .006, .02, .02, .02, .02, .012, .02]
    f = binding("knee_frame", g, q, dense, knee_face, thick=.0040, r=r, step=.022, width=.0135, proud=.0026, pieces=2)
    f.mat = RIM
    f.attr["hole"] = 0 * f.v[:, 0]                                       # steel: hammered on, not sewn
    side = [panel("knee_mail", g, q, dense, MAIL, knee_face, thick=.0040, r=r, step=.022, relief=reliefs.EVEN), f]
    side += studs("knee_stud", g, [g.trace([KC + p], off=.008)[0] for p in ((0, 7.55), (0, -7.4))], dense, lambda u, v: knee_face(u, v) + .0022, .0095)
    side = ride(side, knee)
    near = lambda p: smooth(np.hypot((np.abs(p[:, 0]) - .124) / .080, (p[:, 2] - .506) / .088), 1.55, 1.05) * smooth(p[:, 1], .075, .020)
    for s_, sg in (("l", 1), ("r", -1)):                                 # cloth and straps at the guard's edge go with it
        held(out[0], {f"calf_{s_}": 1 - KNEE, f"thigh_{s_}": KNEE}, lambda p, sg=sg: near(p) * (p[:, 0] * sg > 0))
    for i, z in enumerate((.548, .478)):
        a, e = g.by_x(.188, z), g.by_x(.060, z) + 2 * np.pi * g.R
        side += ride([ribbon(f"knee_strap_{i}", g, lambda x, a=a, e=e, z=z: np.c_[a + (e - a) * np.asarray(x, float), z - .008 * np.sin(np.pi * np.asarray(x, float))], .024, dense, LEATHER, .0066, low=13, pieces=1, relief=strap_relief)],
                     lambda p: held(skinned(p, b, ["Trunks", "Body_Knees", "Body_Calves"]), knee, near))
    return out + side + mirrored(side)
