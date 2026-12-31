"""What the Tidesinger's set "Tidewarden" is made from: the Sunwarden's tools (sunwarden/base.py) with this set's eight
materials, the form its coat hangs on, and the ridged seashell that shoulders, clasp and circlet share.

Layers at the trunk, metres off her outline: coat, mail, belt. The coat's skirt and the mail's hem lie on one form (`fall`)
and hang on the same joints (`drape`). Space as in bodywrap.py: Z up, metres, she faces -Y, her left is +X."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, "..", "sunwarden"))
import base as _base                                             # noqa: E402
from base import *                                               # noqa: E402,F401,F403

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)                                         # this folder's own ship.py and make_set.py come first
# the smith's kit's eight numbers, worn differently here: aged bronze, its bright rims, navy wool, brown leather edging,
# buckles and rivets, near-black leather, sea-dark wool, bronze mail
BRONZE, BRIGHT, NAVY, EDGE, FITTING, DARK, WOOL, RINGS = range(8)
COAT, PEPLUM, BELT = .0022, .0062, .0100                         # the faces at the waist, off `fall`
GRIP, HIGH = 1.080, .062                                         # the belt's middle and height
HEM = .602                                                       # the coat's hem, just above the knee


@lru_cache(None)
def fall():
    """Her hips' widest outline falling straight, flared to the picture's coat."""
    c = body().cloud(["Body_Abdomen", "Trunks", "Body_Knees"], lambda p: p[:, 2] > .56)
    w = Wrap(c, [[0, .035, TOPZ - .40], [0, .035, .56]], hull=True, soft=(.012, .10))
    z = 1.20 - np.linspace(0, w.len, w.nz)
    i = z < 1.02
    w.R[i] = np.maximum.accumulate(w.R[i], 0)
    a = np.linspace(-np.pi, np.pi, w.na, endpoint=False)
    side = np.sin(a) ** 2
    flare = np.interp(-z, [-1.03, -.98, -.92, -.80, -.73, -.60, -.56], [0, .008, .010, .038, .053, .081, .088])
    front = np.interp(-z, [-1.03, -.95, -.88, -.71, -.56], [0, .006, .010, .020, .028])
    w.R = w.R + flare[:, None] * side + front[:, None] * (1 - side)
    return Round(w, .17, 1.20)


def drape(p, top=1.030, full=.930, middle=False):
    """What hangs from the belt: the pelvis above, below it a joint a panel (follow.json, fit_hang.py): one before each leg, one
    at each side, one behind each leg, so that the splits open; `middle`: the pointed panel in front has its own."""
    a = angle(p, .040)
    x = smooth(p[..., 2], top, full)
    if middle:
        return {"pelvis": 1 - x, "hang_f": x}
    b, left = np.abs(a), a > 0
    front, back = smooth(b, 1.35, .75), smooth(b, 1.75, 2.25)
    out = {"pelvis": 1 - x}
    for n, w in (("hang_f", front), ("hang_s", 1 - front - back), ("hang_b", back)):
        out[n + "l"], out[n + "r"] = w * left * x, w * ~left * x
    return out


def upper_ride(p):
    """The trunk's motion, and round the neck's root the skin's own: coat, mail and collar must agree there."""
    t, s = trunk_ride(p), body().carry(p, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=60, keep=4)
    g = smooth(p[..., 2], 1.455, 1.490)
    return {n: t.get(n, 0) * (1 - g) + s.get(n, 0) * g for n in set(t) | set(s)}


def robed(part, middle=False):
    """A part of mail or skirt, over its whole height."""
    p = part.v
    hi, lo = upper_ride(p), drape(p, middle=middle)
    x = smooth(p[:, 2], 1.06, 1.08)
    part.carry = {n: hi.get(n, 0) * x + lo.get(n, 0) * (1 - x) for n in set(hi) | set(lo)}
    part.carry = {n: w for n, w in part.carry.items() if np.max(w) > .004}
    return part


def folds(u, v):
    """The skirt's long soft folds, growing towards the hem."""
    a = u / .17
    return smooth(v, .98, .66) * (.0052 * np.sin(9 * a + .6) + .0024 * np.sin(17 * a + 2.)) * smooth(np.abs(np.sin(a)), .10, .45)


def fan(name, at, R, spread, ribs, dense, mat=BRONZE, rib=.0040, crown=.0060, base_=-.0020, first=.10, scallop=.05, wide=1., short=0., domed=False):
    """A ridged seashell: `ribs` round ridges fanning out from a hinge, its rim scalloped. `at(x, y, off)` lays it down: metres
    beside and away from the hinge, and out. The game's mesh has columns on every ridge, in every furrow and between, so the ridges
    are shape there too."""
    nt, q = (ribs * 22 + 1, np.linspace(first, 1, 130)) if dense else (ribs * 4 + 1, np.array([first, .28, .55, .82, 1.]))
    t = np.linspace(0, 1, nt)
    c = np.abs(np.sin(np.pi * ribs * t))
    round_ = c ** .75
    th = (2 * t - 1) * spread
    Q, C = np.meshgrid(q, round_, indexing="ij")
    T = np.broadcast_to(th, Q.shape)
    r = R * Q * (1 - scallop * (1 - C) * Q ** 2) * (1 - short * np.abs(T / spread) ** 3)
    side = 1 - .75 * np.abs(T / spread) ** 5
    h = crown * np.clip(1 - .85 * Q ** 5, 0, 1) * side + rib * (C - .35) * smooth(Q, .05, .45) * (1 - .35 * Q ** 6)
    if domed:                                                    # it rises from its hinge as a dome, not as a step
        h = h - crown * (1 - smooth(Q, -.10, .42)) * side
    x, y = r * np.sin(T) * wide, r * np.cos(T)
    P = at(x, y, h)
    attr = {}
    if dense:
        p = P.reshape(-1, 3)
        d, _ = k.dishes(p, .0075, 11)
        attr = dict(dish=d, edge=np.clip(C ** 4 * .7 + smooth(Q, .955, 1).ravel().reshape(Q.shape), 0, 1).ravel(), pull=((1 - C) ** 3 * smooth(Q, .1, .3)).ravel())
    m = k.Mesh()
    o = m.add(P, **attr).reshape(Q.shape)
    uv = np.stack([x, y], -1)
    m.quads(o, uv, 0)
    loop = np.r_[o[0], o[1:, -1], o[-1, ::-1][1:], o[::-1, 0][1:-1]]
    xy = uv.reshape(-1, 2)[np.r_[loop]]
    under = m.add(at(xy[:, 0] * .985, xy[:, 1] * .985 + .01 * R, np.full(len(xy), base_)))
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(xy[np.r_[0:len(xy), 0]], axis=0), axis=1))]
    m.quads(np.stack([loop, under]), np.stack(np.meshgrid(L, [0, .006]), -1), 1, close=(False, True))
    mid = m.add(at(np.array([0.]), np.array([.5 * R]), np.array([base_])))[0]
    j = np.arange(len(loop))
    m.tris(np.c_[np.full(len(j), mid), under, under[(j + 1) % len(j)]], np.stack([0 * xy + [0, .5 * R], xy, xy[(j + 1) % len(j)]], 1), 2)
    return k.outward(m.part(name, mat, {1: .6, 2: .1}))


def hard(q, mat):
    q.mat = mat
    return q
