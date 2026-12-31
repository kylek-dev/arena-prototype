"""The shoulder guards, a matching pair: three plates of old bone, each lapping the next, riveted on black leather. They
follow shares of the arm's swing (follow.json), as the Nightblade's do (ADR 0208)."""
from base import *
import mantle as _m
import wear
from scipy.spatial import cKDTree

HIDES = {}
R = _m.R
LEATHERS = [(1.02, .004), (1.24, .050), (1.30, .110), (1.18, .160), (1.06, .204), (.90, .250), (.42, .268), (0, .282), (-.42, .268), (-.90, .250), (-1.06, .204), (-1.20, .160), (-1.32, .110), (-1.22, .050), (-1.00, .004), (-.5, .004), (0, -.004), (.5, .004)]
# each plate's edge, angle and metres outward. Its upper edge is even; its lower one is broken: a horn where the shoulder is
# widest (angle 0), then a deep bite, a blunt lobe and a crack to either side, no two alike
TOPS = [
    [(-1.02, .070), (-.62, .050), (-.2, .046), (.22, .050), (.60, .046), (1.00, .066), (1.12, .096), (1.06, .122), (.92, .136), (.80, .131), (.70, .142), (.50, .147), (.445, .143), (.425, .118), (.395, .142), (.27, .137), (.20, .146), (.10, .152), (.02, .170), (-.07, .156), (-.17, .143), (-.26, .147), (-.40, .144), (-.435, .124), (-.47, .146), (-.62, .151), (-.74, .139), (-.90, .141), (-1.08, .126), (-1.14, .098)],
    [(-.86, .124), (-.40, .116), (0, .116), (.40, .116), (.86, .122), (1.02, .146), (.98, .166), (.86, .180), (.74, .176), (.62, .188), (.40, .185), (.31, .180), (.285, .158), (.255, .182), (.14, .190), (.03, .211), (-.08, .195), (-.20, .184), (-.32, .192), (-.52, .188), (-.555, .168), (-.59, .188), (-.74, .182), (-.92, .176), (-1.02, .148)],
    [(-.78, .166), (-.36, .162), (0, .162), (.36, .162), (.78, .166), (.94, .188), (.90, .208), (.78, .224), (.66, .219), (.52, .232), (.36, .228), (.16, .232), (.125, .210), (.095, .234), (.02, .254), (-.10, .238), (-.24, .228), (-.40, .236), (-.60, .230), (-.70, .222), (-.86, .216), (-.94, .190)],
]
SPANS = [(.046, .150), (.116, .192), (.162, .236)]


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
    """Thick and close at the arm, its lower edge and the one at her neck standing up behind the bone."""
    return .0045 + .0015 * np.cos(u / R) + .0060 * smooth(v, .215, .280) + .0125 * smooth(v, .046, .004) * smooth(np.abs(u / R), 1.2, .5)


def bone_off(i):
    """A shingle: it springs from close on the leather and stands well off it at its broken edge, and the next one starts
    under that. The horn at the shoulder's widest turns up a little more."""
    a, b = SPANS[i]

    def off(u, v):
        x = np.clip((v - a) / (b - a), 0, 1.3)
        w = u / R
        return .0085 + .0015 * np.cos(w) + .0030 * np.sin(np.pi * np.clip(x, 0, 1)) + .0190 * x ** 1.25 * (.55 + .45 * np.cos(w)) + .0075 * np.exp(-(w / .20) ** 2) * np.clip(x - .55, 0, 1) ** 1.5 * 2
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
            binding("guard_edge", s, q, dense, leather_off, thick=.0052, r=.012, step=.016, width=.0110, proud=.0034, pieces=3)]
    for p in base:
        p.carry = rides(p.v)
    out = base
    for i, e in enumerate(TOPS):
        e = np.array(e) * [R, 1]
        n_ = [7, 6, 6][i]
        r = np.r_[np.full(n_, .014), np.full(len(e) - n_, .0016)]
        p = panel(f"bone_{i}", s, e, dense, BONE, bone_off(i), thick=.0078, r=r, step=.013, relief=wear.old_bone(200 + 10 * i, 1.6))
        n = "guard_top_l" if i == 0 else "guard_low_l"
        ps = [p]
        for j, (a, v) in enumerate(([(.92, .096), (-.94, .098)], [(.84, .151), (-.86, .151)], [(.78, .194), (-.79, .194)])[i]):
            ps += studs(f"bone_{i}_rivet_{j}", s, [(a * R, v)], dense, bone_off(i), .0105)
        c = rides(p.v.mean(0)[None])                      # a rivet goes with the plate it holds
        for x in ps:
            rigid(x, {n_: float(w[0]) for n_, w in c.items()} if i == 0 else {n: 1.})
        out += ps
    return out + mirrored(out)
