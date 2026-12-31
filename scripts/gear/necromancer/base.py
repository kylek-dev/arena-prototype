"""What the Necromancer's set "Gravekeeper" is made from: the smith's kit and the Nightblade's leather tools with this set's
eight materials, and the forms its layers hang on.

Layers at the trunk, metres off her: shirt, coat, belt. The coat is a bodice cut from her own skin and, from the belt down,
two halves drawn on `fall` that hang from the net of drape.py. Space as in bodywrap.py: Z up, metres, she faces -Y, her
left is +X."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, "..", "nightblade"))
from forms import *                                              # noqa: F401,F403  (puts the shared folders on the path)

HERE = os.path.dirname(os.path.abspath(__file__))                # (leather.py brings its own)
sys.path.insert(0, HERE)                                         # this folder's own files come first
from scipy.ndimage import gaussian_filter, gaussian_filter1d     # noqa: E402

# the numbers follow leather.py, whose rivets are 0, bindings 1 and buckles 4
IRON, EDGING, LEATHER, CLOTH, DARK_IRON, BONE, PURPLE, WOOL = range(8)
STEEL = DARK_IRON                                                # what the Sunwarden's band calls it
TOPZ, HEM = 1.60, .365                                           # where heights count from; the coat's lowest point
HINGE = 1.025                                                    # from here down the coat hangs in the net
GRIP, BELT_HIGH = 1.106, .068                                    # the belt's middle and height
CUT = .0032                                                      # the coat's cloth with its lining


def angle(p, y=.045):
    """Round the trunk: 0 in front, growing to her left."""
    return np.arctan2(p[..., 0], y - p[..., 1])


@lru_cache(None)
def fall():
    """The coat's skirt: close over the hips, then falling out to the picture's hem. v = world height, u = angle x R."""
    c = body().cloud(["Body_Abdomen", "Trunks", "Body_Knees"], lambda p: p[:, 2] > .70)
    w = Wrap(c, [[0, .045, 1.20], [0, .045, HEM - .02]], hull=True, soft=(.012, .10))
    z = 1.20 - np.linspace(0, w.len, w.nz)
    a = np.linspace(-np.pi, np.pi, w.na, endpoint=False)
    R = w.R.copy()
    i = z < 1.06
    R[i] = np.maximum.accumulate(R[i], 0)                        # cloth falls from where it last touched
    R = gaussian_filter(R, (5, 2), mode=("nearest", "wrap"))
    # and out to the picture's outline, measured on it (half widths), and as far before and behind as the legs need
    Z = [HEM - .02, .55, .70, .80, .90, .97, 1.03, 1.09, 1.20]
    side, front, back = (np.interp(z, Z, q)[:, None] for q in ([.292, .264, .243, .226, .209, .195, .178, .158, .10], [.224, .204, .192, .183, .174, .168, .160, .10, .05],
                                                              [.190, .172, .150, .137, .125, .118, .100, .05, .05]))
    e = np.where(np.cos(a) > 0, front, back)
    q = ((np.abs(np.sin(a)) / side) ** 2.5 + (np.abs(np.cos(a)) / e) ** 2.5) ** (-1 / 2.5)
    w.R = np.maximum(R + .0060, q)
    w.R = gaussian_filter(w.R, (4, 1.5), mode=("nearest", "wrap"))
    t = waist().w                                                # it starts under the belt
    x = smooth(z, GRIP - BELT_HIGH / 2 - .012, GRIP - BELT_HIGH / 2)[:, None]
    w.R = w.R * (1 - x) + np.minimum(w.R, t.r(1.20 - z[:, None], a[None]) - .0020) * x
    return Round(w, .20, 1.20)


TILT = .0100                                                     # how much the belt's upper edge is drawn in, a side


@lru_cache(None)
def waist():
    """What the belt lies on: her waist drawn in to one even strap, as near her at its lower edge as skin allows. All that
    is worn under it gives way to it (`girded`)."""
    c = body().cloud(["Body_Chest", "Body_Abdomen", "Trunks"], lambda p: (p[:, 2] < 1.24) & (np.abs(p[:, 0]) < .2))
    w = Wrap(c, [[0, .045, 1.20], [0, .045, 1.02]], hull=True, soft=(.004, .10))
    z = 1.20 - np.linspace(0, w.len, w.nz)
    low = GRIP - BELT_HIGH / 2
    edge = w.r(np.full(w.na, 1.20 - low), np.linspace(-np.pi, np.pi, w.na, endpoint=False))
    x = np.clip((z - low) / BELT_HIGH, -.2, 1.2)[:, None]
    w.R = np.maximum(edge - TILT * x, w.R * (np.abs(x - .5) < .5)) + .0005 - .0046      # its face lies .0046 off this
    w.R = gaussian_filter(w.R, (0, 2), mode=("nearest", "wrap"))
    return Round(w, .15, 1.20)


def girded(p, off, room=.0010):
    """An offset `off` at points p, held inside the belt where that lies over it."""
    r = p - [0, .045, 0]
    low, high = GRIP - BELT_HIGH / 2, GRIP + BELT_HIGH / 2
    x = smooth(p[:, 2], low - .010, low) * smooth(p[:, 2], high + .012, high - .002) * (np.abs(p[:, 0]) < .2)
    most = waist().w.r(1.20 - p[:, 2], angle(p)) - room - np.hypot(r[:, 0], r[:, 1])
    return off * (1 - x) + np.minimum(off, most) * x


SLEEVED = ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"]


def settled(p, carry):
    """What a layer on the trunk rides: its own share above, the pelvis whole from the belt down."""
    x = smooth(p[:, 2], 1.165, 1.115) * (np.abs(p[:, 0]) < .22)
    out = {n: w * (1 - x) for n, w in carry.items()}
    out["pelvis"] = out.get("pelvis", 0) + x
    return out


def lined(part, mat):
    """Splits a panel in two: its face, and as another part of its own its inside, of another material."""
    import copy
    inside = np.isin(part.chart, (1,))
    q = copy.deepcopy(part)
    q.name, q.mat, q.group = part.name + "_lining", mat, part.group
    for o, keep in ((part, ~inside), (q, inside)):
        o.f, o.uv, o.chart = o.f[keep], o.uv[keep], o.chart[keep]
        used, back = np.unique(o.f, return_inverse=True)
        o.v, o.f = o.v[used], back.reshape(-1, 4)
        o.attr = {}
        o.carry = {n: w[used] for n, w in o.carry.items()}
    return [part, q]


def old_bone(seed, pits=1.):
    """Old bone: long low swells, fine cracks that run with it, and pits where its skin has worn off."""
    def relief(p, n, d):
        swell = fbm(p, .045, seed, 3)
        c = np.clip(1 - np.abs(noise(p * [1.8, 1.8, .55], .020, seed + 1)) * 3.2, 0, 1) ** 3 * smooth(noise(p, .05, seed + 2), -.1, .4)
        pit = np.clip(noise(p, .0036, seed + 3) - .30, 0, 1) * smooth(noise(p, .03, seed + 4), 0, .5) * pits
        h = .0016 * swell - .0009 * c - .0016 * pit - .0016 * np.exp(-(d / .0022) ** 2)
        return h, dict(edge=np.clip(np.exp(-(d / .004) ** 2) + .4 * swell, 0, 1), cut=c, dish=np.clip(pit * 2, 0, 1))
    return relief
