"""The shoulder guards, a matching pair: three plates of old bone, each lapping the next, riveted on black leather. They
follow shares of the arm's swing (follow.json), as the Nightblade's do (ADR 0208)."""
from base import *
import mantle as _m
from scipy.spatial import cKDTree

HIDES = {}
R = _m.R
LEATHERS = [(1.00, .000), (1.22, .050), (1.28, .110), (1.14, .160), (1.00, .200), (.86, .246), (.40, .262), (0, .272), (-.40, .262), (-.86, .246), (-1.02, .200), (-1.18, .160), (-1.30, .110), (-1.20, .050), (-.96, .002), (-.4, .022), (0, .034), (.4, .022)]
# each plate's edge, angle and metres outward: its upper edge smooth, its lower one a few blunt points with a notch between
TOPS = [
    [(-.90, .058), (-.45, .044), (0, .052), (.45, .044), (.90, .054), (1.08, .092), (1.00, .128), (.74, .150), (.46, .146), (.40, .130), (.32, .148), (.12, .160), (-.14, .152), (-.22, .134), (-.30, .152), (-.60, .154), (-.92, .134), (-1.08, .096)],
    [(-.80, .112), (-.40, .110), (0, .112), (.40, .110), (.80, .112), (.98, .142), (.92, .172), (.62, .196), (.36, .190), (.12, .204), (.02, .180), (-.08, .202), (-.38, .192), (-.64, .194), (-.92, .170), (-.98, .142)],
    [(-.72, .162), (-.36, .160), (0, .162), (.36, .160), (.72, .162), (.90, .188), (.84, .214), (.60, .236), (.34, .232), (.28, .214), (.20, .234), (-.06, .246), (-.36, .234), (-.60, .236), (-.86, .212), (-.90, .188)],
]
SPANS = [(.045, .158), (.110, .203), (.160, .244)]


@lru_cache(None)
def form():
    """The coat from the shoulder's top down the upper arm as one round form: v metres outward and down, angle 0 up,
    growing to the front."""
    import coat
    b = body()
    j, e = b.rest["upperarm_l"], b.rest["lowerarm_l"]
    end = j + (e - j) * .72
    c = cloud_of(coat.bodice(), lambda p: (p[:, 0] > .055) & (p[:, 2] > 1.10))
    w = Wrap(c, [[.070, .048, 1.425], [end[0] + .01, end[1], end[2] + .01]], hull=True, soft=(.016, .14), ref=(0, 0, 1.))
    if w.f[1] > 0:                                                           # to the front
        w.f, w.R = -w.f, np.roll(w.R[:, ::-1], 1, 1)
    return Round(w, R)


def leather_off(u, v):
    return .0040 + .0015 * np.cos(u / R) + .0070 * smooth(v, .20, .270)


def bone_off(i):
    """Each plate springs from close on the leather and rises off it to its lower edge: the next one starts under that."""
    a, b = SPANS[i]

    def off(u, v):
        x = np.clip((v - a) / (b - a), 0, 1.1)
        return .0040 + .0015 * np.cos(u / R) + .0072 + .0060 * np.sin(np.pi * np.clip(x, 0, 1)) + .0165 * x ** 1.6 * (.6 + .4 * np.cos(u / R)) - .0010 * i
    return off


@lru_cache(None)
def _face():
    q = np.array(LEATHERS) * [R, 1]
    from matplotlib.path import Path
    u, v = [x.ravel() for x in np.meshgrid(np.linspace(-1.4, 1.4, 80) * R, np.linspace(-.01, .27, 80))]
    a, b = q, np.roll(q, -1, 0)
    p = np.c_[u, v][:, None]
    t = np.clip(((p - a) * (b - a)).sum(-1) / ((b - a) ** 2).sum(-1), 0, 1)
    d = np.linalg.norm(p - a - t[..., None] * (b - a), axis=-1).min(1)
    return cKDTree(form().at(u, v, leather_off(u, v)).reshape(-1, 3)), np.where(Path(q).contains_points(np.c_[u, v]), d, -d)


def rides(p, side="l"):
    x = smooth(np.abs(p[:, 0]), .165, .225)
    return {f"guard_top_{side}": 1 - x, f"guard_low_{side}": x}


def under(p, carry):
    """The sleeve under a guard goes with it, the more the farther in from its edge: it cannot come up through it then."""
    tree, inside = _face()
    d, i = tree.query(np.abs(p) * [1, 0, 0] + p * [0, 1, 1])
    g = smooth(inside[i], -.012, .016) * smooth(d, .055, .040)
    out = {n: w * (1 - g) for n, w in carry.items()}
    for s, on in (("l", p[:, 0] > 0), ("r", p[:, 0] <= 0)):
        for n, w in rides(p, s).items():
            out[n] = g * w * on
    return {n: w for n, w in out.items() if np.max(w) > .004}


def parts(dense, b):
    s = form()
    q = np.array(LEATHERS) * [R, 1]
    base = [panel("guard", s, q, dense, LEATHER, leather_off, thick=.0044, r=.012, step=.016, relief=hide_relief(31, .8, .05)),
            binding("guard_edge", s, q, dense, leather_off, thick=.0044, r=.012, step=.016, width=.0080, proud=.0012, pieces=3)]
    for p in base:
        p.carry = rides(p.v)
    out = base
    for i, e in enumerate(TOPS):
        e = np.array(e) * [R, 1]
        r = np.r_[np.full(6, .02), np.full(len(e) - 6, .0050)]
        p = panel(f"bone_{i}", s, e, dense, BONE, bone_off(i), thick=.0058, r=r, step=.013, relief=old_bone(200 + 10 * i))
        n = "guard_top_l" if i == 0 else "guard_low_l"
        ps = [p]
        for j, (a, v) in enumerate(([(.84, .096), (-.84, .096)], [(.78, .146), (-.78, .146)], [(.70, .190), (-.70, .190)])[i]):
            ps += studs(f"bone_{i}_rivet_{j}", s, [(a * R, v)], dense, bone_off(i), .0105)
        for x in ps:
            c = rides(x.v.mean(0)[None])
            rigid(x, {n_: float(w[0]) for n_, w in c.items()} if i == 0 else {n: 1.})
        out += ps
    return out + mirrored(out)
