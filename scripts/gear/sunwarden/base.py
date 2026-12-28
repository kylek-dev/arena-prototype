"""What the Sunwarden's set "Ashen Penitent" is made from: the smith's kit and the Nightblade's leather tools with this
set's eight materials, the forms its layers hang on, and how what hangs below the belt moves.

Layers at the trunk, metres off her outline: shirt, mail, tabard, belt, rope. Each lies on the one before (`mail_face`,
`robe`), and mail and tabard take their motion from the same functions of the place (`trunk_ride`, `drape`), so neither
comes through the other. Space as in bodywrap.py: Z up, metres, she faces -Y, her left is +X."""
import os
import sys

from scipy.ndimage import gaussian_filter, map_coordinates

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, "..", "nightblade"))
from forms import *                                              # noqa: F401,F403  (puts the shared folders on the path)

HERE = os.path.dirname(os.path.abspath(__file__))                # (leather.py brings its own)
sys.path.insert(0, HERE)                                         # this folder's own ship.py and make_set.py come first
STEEL, RIM, CLOTH, LEATHER, IRON, ROPE, TABARD, MAIL = range(8)
RIVET = .0125
SHIRT, MAILED, BELTED = .0016, .0032, .0066                      # the faces at the waist, off her outline
TOPZ, HEM = 1.60, .712                                           # where heights count from; the mail skirt's hem
GRIP = 1.088                                                     # the belt's middle


def angle(p, y=.045):
    """Round the trunk: 0 in front, growing to her left."""
    return np.arctan2(p[..., 0], y - p[..., 1])


# ---- the mail skirt's form: her hips' widest outline falling straight, flared to the picture's hem ----
@lru_cache(None)
def fall():
    b = body()
    c = b.cloud(["Body_Abdomen", "Trunks", "Body_Knees"], lambda p: p[:, 2] > .56)
    w = Wrap(c, [[0, .035, TOPZ - .40], [0, .035, .56]], hull=True, soft=(.012, .10))
    z = 1.20 - np.linspace(0, w.len, w.nz)
    R = w.R.copy()
    i = z < 1.02
    R[i] = np.maximum.accumulate(R[i], 0)
    a = np.linspace(-np.pi, np.pi, w.na, endpoint=False)
    side = np.sin(a) ** 2
    flare = np.interp(-z, [-1.03, -.95, -.88, -.71, -.56], [0, .004, .013, .037, .046])
    front = np.interp(-z, [-1.03, -.95, -.88, -.71, -.56], [0, .006, .010, .022, .028])
    w.R = R + flare[:, None] * side + front[:, None] * (1 - side)
    return Round(w, .17, 1.20)


def belly(v):
    """How far the mail stands off her at a height: blousing over the belt, close under it."""
    return np.interp(v, [1.04, 1.138, 1.160, 1.20, 1.30, 1.40], [MAILED, MAILED, .0345, .0350, .0215, .0125])


def skirt_off(u, v):
    """The mail's face off `fall`, with a few soft folds towards the hem."""
    a = u / .17
    f = smooth(v, 1.00, .78)
    return MAILED - .0010 + .0040 * smooth(v, 1.062, 1.018) + f * (.0050 * np.sin(8 * a + .8) * np.sin(a) ** 2)


# ---- motion ----
KNOTS = [("hang_f", 0.), ("hang_fl", .52), ("hang_sl", 1.50), ("hang_bl", 2.60), ("hang_b", np.pi)]


def drape(p, top=1.030, full=.900):
    """What hangs from the belt: the pelvis above, below it eight joints in a ring that the thighs push out (follow.json)."""
    a = angle(p, .040)
    x = smooth(p[..., 2], top, full)
    out = {"pelvis": 1 - x}
    at = np.array([k_[1] for k_ in KNOTS])
    for i, (n, _) in enumerate(KNOTS):
        w = np.interp(np.abs(a), at, np.eye(len(at))[i])
        w = w * w * (3 - 2 * w)
        if n in ("hang_f", "hang_b"):
            out[n] = w
        else:
            out[n], out[n[:-1] + "r"] = w * (a > 0), w * (a <= 0)
    s = sum(v for n, v in out.items() if n != "pelvis")
    return {n: v if n == "pelvis" else v / s * x for n, v in out.items()}


SLEEVED = ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Trunks"]


@lru_cache(None)
def _ridden():
    """What the robe rides, by where on it: the skin beneath, evened over a few centimetres so that no two layers part."""
    g = robe()
    a, z = np.meshgrid(np.linspace(-np.pi, np.pi, 144, endpoint=False), np.arange(1.05, 1.51, .005), indexing="ij")
    c = body().carry(g.at(a * g.R, z, 0.).reshape(-1, 3), SLEEVED, near=30, keep=6)
    return {n: gaussian_filter(w.reshape(a.shape), (6.0, 6.0), mode=("wrap", "nearest")) for n, w in c.items()}


def trunk_ride(p):
    """What every layer on her trunk rides above the belt: the skin beneath, evened out; the pelvis under the belt."""
    i = (np.arctan2(p[:, 0], .045 - p[:, 1]) + np.pi) / (2 * np.pi) * 144
    at = [i % 144, (p[:, 2] - 1.05) / .005]
    c = {n: map_coordinates(np.concatenate([w, w[:2]]), at, order=1, mode="nearest") for n, w in _ridden().items()}
    W = np.stack(list(c.values()), 1)
    W = np.clip(W - np.sort(W, 1)[:, -5][:, None], 0, None)          # at most four, and none that jumps in
    c = dict(zip(c, (W / W.sum(1, keepdims=True)).T))
    x = smooth(p[:, 2], 1.165, 1.115)
    return {n: w * (1 - x) for n, w in c.items()} | {"pelvis": c.get("pelvis", 0) * (1 - x) + x}


def robed(part):
    """A part of mail or tabard, over its whole height."""
    p = part.v
    hi, lo = trunk_ride(p), drape(p)
    x = smooth(p[:, 2], 1.06, 1.08)
    part.carry = {n: hi.get(n, 0) * x + lo.get(n, 0) * (1 - x) for n in set(hi) | set(lo)}
    part.carry = {n: w for n, w in part.carry.items() if np.max(w) > .004}
    return part


@lru_cache(None)
def robe():
    """The mail's own face as one form from the collar to below its hem: the tabard lies on it."""
    import hauberk
    c = [cloud_of(hauberk.shell(), lambda p: (p[:, 2] < 1.50) & (np.abs(p[:, 0]) < .180) & (p[:, 2] > 1.09))]
    f = fall()
    a, z = np.meshgrid(np.linspace(-np.pi, np.pi, 220), np.arange(.565, 1.10, .003))
    c.append(f.at(a * f.R, z, skirt_off(a * f.R, z)).reshape(-1, 3))
    return Round(Wrap(np.concatenate(c), [[0, .045, TOPZ], [0, .045, .575]], hull=True, soft=(.006, .07)), .15, TOPZ)


@lru_cache(None)
def waist():
    """Her waist and hips as the belt and the rope lie on them."""
    c = body().cloud(["Body_Abdomen", "Trunks"], lambda p: p[:, 2] > .78)
    return Round(Wrap(c, [[0, .045, 1.20], [0, .045, .85]], hull=True, soft=(.012, .10)), .15, 1.20)


def evened(s, r, rounds=12):
    """Draws a Shell's open edge smooth: pushed outward, a clean cut runs in waves."""
    for _ in range(rounds):
        s.v[r] = .5 * s.v[r] + .25 * (s.v[np.roll(r, 1)] + s.v[np.roll(r, -1)])
    return s


# ---- parts ----
def cord(name, path, r, dense, joints=None, sides=6, closed=False, step=.020):
    """A laid rope along a path: three strands show as slanting ridges."""
    p = np.asarray(path, float)
    n = max(int(np.linalg.norm(np.diff(p, axis=0), axis=1).sum() / (.0009 if dense else step)), 4)
    p = curve(p, n + 1, closed)
    up = np.tile([0., 0, 1], (len(p), 1))
    t = np.gradient(p, axis=0)
    t /= np.linalg.norm(t, axis=1)[:, None]
    up = np.where((np.abs(t[:, 2]) > .8)[:, None], [0., -1, 0], up)

    def laid(P, d, a, b):
        s = np.abs(np.sin(1.5 * b + a / .024 * np.pi))
        fib = noise(P, .0016, 71)
        return .0020 * (s ** .7 - .75) + .0002 * fib, dict(dish=s, pull=np.clip(1 - 1.8 * s, 0, 1), edge=smooth(s, .75, 1))
    q = k.tube(name, p, up, (r, r), ROPE, sides=26 if dense else sides, relief=laid if dense else None)
    return rigid(q, joints) if joints else q


def mirror_name(n):
    return n[:-2] + "_r" if n.endswith("_l") else n[:-2] + "_l" if n.endswith("_r") else n[:-1] + ("r" if n.endswith("l") else "l") if n in ("hang_fl", "hang_fr", "hang_sl", "hang_sr", "hang_bl", "hang_br") else n
