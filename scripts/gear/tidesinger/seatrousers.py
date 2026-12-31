"""The trousers: sea-dark wool, close on the thigh and gathered above the boots; on each knee a rimmed bronze plate, held by
one strap behind."""
from tide import *
import reliefs

HIDES = {"body": ["Trunks", "Body_Knees", "Body_Calves with:feet"]}
KNEE, END = .6, .395


def rolls(p):
    x, y, z = np.abs(p[:, 0]) - .118, p[:, 1] - .04, p[:, 2]
    a = np.arctan2(x, -y)
    return (np.exp(-((z - .482) / .030) ** 2) + .6 * np.exp(-((z - .620) / .035) ** 2)) * np.sin((z + .012 * np.sin(a + .6) + .010 * noise(p, .07, 811)) / .036 * np.pi * 2)


def split(p):
    """The inner thigh behind the coat's rear split: loose, it came through the panel beside it in the strafes and the landing."""
    return smooth(np.abs(p[:, 0]), .100, .065) * smooth(p[:, 1], .030, .065) * smooth(p[:, 2], .600, .650) * smooth(p[:, 2], .850, .790)


def hip(p):
    """The outer hip, the lap and the seat's top, always under the coat: loose, they came through it in the run and the left strafe."""
    x = np.abs(p[:, 0])
    seat = smooth(p[:, 1], .030, .070) * smooth(p[:, 2], .930, .970) * smooth(p[:, 2], 1.068, 1.045)
    return np.maximum(1.1 * seat, smooth(p[:, 2], .800, .860) * smooth(p[:, 2], 1.010, .980) * np.maximum(smooth(x, .140, .175), smooth(x, .030, .050) * smooth(p[:, 1], -.050, -.080) * smooth(p[:, 2], .900, .940)))


@lru_cache(None)
def shell():
    keep = lambda p: np.minimum(p[:, 2] - END, 1.070 - p[:, 2])
    off = lambda p: np.interp(p[:, 2], [END, .440, .455, .480, .515, .55, .60, .66, .74, .90, .97, 1.07], [.0022, .0024, .0110, .0165, .0120, .0085, .0095, .0085, .0050, .0036, .0026, .0014])
    return Shell(body(), ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves"], keep, off, ease=3).fold(lambda p: .0036 * rolls(p) - .012 * split(p) - .008 * hip(p))


@lru_cache(None)
def cloth():
    c = cloud_of(shell(), lambda p: (p[:, 0] > .010) & (p[:, 2] < .90))
    m = [[.112, .045, .90], [.112, .045, .80], [.114, .036, .68], [.115, .024, .56], [.128, .036, .44], [.130, .040, .39]]
    return Round(Wrap(c, m, hull=True, soft=(.010, .10)), .085, .90)


KC = np.array([12.6, 50.2])                                      # the plate's middle: x, height (centimetres)
PLATE = np.array([(0, 8.4), (3.2, 7.0), (5.6, 5.9), (6.0, 2.5), (5.9, -2.0), (5.2, -5.2), (3.0, -7.2), (0, -8.6), (-3.0, -7.2), (-5.2, -5.2), (-5.9, -2.0), (-6.0, 2.5), (-5.6, 5.9), (-3.2, 7.0)])


def knee(u, v):
    c = cloth().trace([KC], off=.006)[0]
    return .0110 + .0120 * np.clip(1 - ((u - c[0]) / .070) ** 2 - ((v - c[1]) / .092) ** 2, 0, 1) + .012 * smooth(v, .462, .42)


def parts(dense, b):
    s, g = shell(), cloth()
    worn = lambda p, n: (lambda h, a: (h, dict(edge=a["edge"], pull=np.clip(a["pull"] + .7 * np.clip(-rolls(p), 0, 1), 0, 1), hole=0 * h)))(*reliefs.wool(p, n, seed=611, size=.055, deep=.0024))
    out = [s.dense("trousers", WOOL, worn, 4) if dense else s.part("trousers", WOOL)]
    q = g.trace(KC + PLATE, off=.008)
    r = [.004, .02, .010, .02, .02, .02, .02, .004, .02, .02, .02, .02, .010, .02]
    rides = {"calf_l": 1 - KNEE, "thigh_l": KNEE}
    side = ride([panel("knee", g, q, dense, BRONZE, knee, thick=.0030, r=r, step=.020, relief=reliefs.blows(61, 12)),
                 hard(binding("knee_rim", g, q, dense, knee, thick=.0036, r=r, step=.022, width=.0075, proud=.0024, pieces=2), BRIGHT)], rides)
    near = lambda p: smooth(np.hypot((np.abs(p[:, 0]) - .126) / .078, (p[:, 2] - .502) / .092), 1.5, 1.05) * smooth(p[:, 1], .075, .020)
    for s_, sg in (("l", 1), ("r", -1)):                         # cloth at the plate's edge goes with it
        held(out[0], {f"calf_{s_}": 1 - KNEE, f"thigh_{s_}": KNEE}, lambda p, sg=sg: near(p) * (p[:, 0] * sg > 0))
        held(out[0], {f"calf_{s_}": 1.}, lambda p, sg=sg: smooth(p[:, 2], .462, .438) * (p[:, 0] * sg > 0))      # in the boot it goes with the shin
    z = .540
    a, e = g.by_x(.178, z), g.by_x(.070, z) + 2 * np.pi * g.R
    side += ride([ribbon("knee_strap", g, lambda x: np.c_[a + (e - a) * np.asarray(x, float), z - .006 * np.sin(np.pi * np.asarray(x, float))], .030, dense, EDGE, .0076, low=13, pieces=1, relief=strap_relief)],
                 lambda p: held(skinned(p, b, ["Trunks", "Body_Knees", "Body_Calves"]), rides, near))
    return out + side + mirrored(side)
