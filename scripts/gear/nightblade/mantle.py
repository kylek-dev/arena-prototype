"""The shoulder guards: a bound plum plate over each shoulder, coming out from under the hood, and a second below it over the
arm. Each follows a share of the arm's swing (follow.json), as the Gladiator's plates do (ADR 0208)."""
from forms import *

HIDES = {"shirt": [":3"], "jacket": [":1"]}                                 # what cover.py found it hides in every clip
R = .075


@lru_cache(None)
def cap():
    """Neck to upper arm as one round form about an axis out along the shoulder: v metres outward, angle 0 up, growing
    to the front."""
    c = body().cloud(["Body_Chest", "Body_Shoulders", "Body_UpperArms", "Body_Neck"], lambda p: (p[:, 0] > .05) & (p[:, 2] > 1.26))
    w = Wrap(c, [[.06, .050, 1.400], [.31, .062, 1.300]], hull=True, soft=(.014, .12), ref=(0, 0, 1.))
    if w.f[1] > 0:                                                           # to the front
        w.f, w.R = -w.f, np.roll(w.R[:, ::-1], 1, 1)
    i = np.linspace(0, w.len, w.nz).searchsorted(.200)                      # below, the arm leaves this axis: it runs on straight
    w.R[i:] = w.R[i]
    from scipy.ndimage import gaussian_filter
    n = max(int(.012 / (w.len / w.nz)), 2)
    w.R = gaussian_filter(w.R, (n, 2), mode=("nearest", "wrap"))              # no kink: a plate stands well off it
    return Round(w, R)


@lru_cache(None)
def droop():
    """The same form bent down over the arm: for the lower plate, whose tip hangs beside it."""
    s = cap()

    def at(u, v, off):
        p = s.at(u, v, off)
        b = .40 * smooth(v, .10, .235)
        x, z = p[..., 0] - .185, p[..., 2] - 1.400
        return np.stack([.185 + x * np.cos(b) + z * np.sin(b), p[..., 1], 1.400 - x * np.sin(b) + z * np.cos(b)], -1)
    return Surf(at)


TOP_EDGE = [(1.02, -.012), (1.20, .050), (1.17, .098), (.62, .110), (0, .125), (-.62, .112), (-1.05, .100), (-1.08, .050), (-.98, -.012), (-.4, .020), (0, .040), (.4, .020)]
LOW_EDGE = [(1.16, .088), (1.20, .130), (1.10, .170), (.55, .204), (0, .236), (-.55, .206), (-1.12, .174), (-1.24, .130), (-1.20, .088), (-.5, .092), (0, .096), (.5, .092)]


def top(u, v):
    return .0165 + .0095 * smooth(v, .045, .110) + .0045 * smooth(v, .100, .128)


@lru_cache(None)
def over_shoulder():
    """Points over the upper plate's face, both sides: what lies on it asks how near it is."""
    u, v = np.meshgrid(np.linspace(-1.2, 1.2, 60) * R, np.linspace(.0, .122, 50))
    p = cap().at(u, v, top(u, v)).reshape(-1, 3)
    return cKDTree(np.r_[p, p * [-1, 1, 1]])


@lru_cache(None)
def _faces():
    """Each left plate's outer face as points, and how far each lies inside the plate's edge."""
    out = {}
    for name, s, edge, off in (("low", droop(), LOW_EDGE, low), ("top", cap(), TOP_EDGE, top)):
        e = np.array(edge) * [R, 1]
        e = np.concatenate([a + (b - a) * np.linspace(0, 1, 40, endpoint=False)[:, None] for a, b in zip(e, np.roll(e, -1, 0))])
        u, v = [x.ravel() for x in np.meshgrid(np.linspace(*(np.array([-1.3, 1.3]) * R), 110), np.linspace(-.02, .24, 140))]
        a, b = e, np.roll(e, -1, 0)
        within = (((a[:, 1] > v[:, None]) != (b[:, 1] > v[:, None])) & (u[:, None] < (b[:, 0] - a[:, 0]) * (v[:, None] - a[:, 1]) / (b[:, 1] - a[:, 1] + 1e-12) + a[:, 0])).sum(1) % 2 == 1
        inside = cKDTree(e).query(np.c_[u, v])[0] * np.where(within, 1, -1)
        out[name] = cKDTree(s.at(u, v, off(u, v)).reshape(-1, 3)), inside
    return out


def under(p, carry, plates=("low", "top")):
    """What lies under a plate goes with that plate, the more the farther it lies in from the plate's edge: it cannot come
    up through it then, whatever arm and collarbone do. Cloth goes with the lower plate and, like that plate's own hidden
    end, with the upper one where that lies over both. The sleeve starts going along a little outside the lower plate's
    edge, or it bulges over that edge as the arm bends."""
    x = np.abs(p) * [1, 0, 0] + p * [0, 1, 1]
    for name in plates:
        near, inside = _faces()[name]
        d, i = near.query(x)
        edge, deep = ((.002, .020), (.080, .065)) if name == "top" else ((-.015, .005), (.050, .036))
        g = smooth(inside[i], *edge) * smooth(d, *deep)
        carry = {n: w * (1 - g) for n, w in carry.items()} | {f"guard_{name}_{s}": carry.get(f"guard_{name}_{s}", 0) * (1 - g) + g * (p[:, 0] * w > 0) for s, w in (("l", 1), ("r", -1))}
    return {n: w for n, w in carry.items() if np.max(w) > .004}


@lru_cache(None)
def _hood():
    """Where the hood lies over the left upper plate: the plate's outer face as points, how far each lies in under the
    hood's edge, and the hood's weights over it."""
    import jacket
    from fit_follow import cast
    b = body()
    V, T, C, base = [], [], [], 0
    for q in (jacket.hood_ride(jacket.lifted(q), b) for q in jacket.hood(False)):
        f = np.asarray(q.f)
        T.append(np.concatenate([f[:, :3], f[f[:, 2] != f[:, 3]][:, [0, 2, 3]]]) + base); V.append(q.v); C.append(q.carry); base += len(q.v)
    V, T = np.concatenate(V), np.concatenate(T)
    names = sorted({n for c in C for n in c})
    w = np.concatenate([np.stack([np.broadcast_to(c.get(n, 0.), len(v)) for n in names], 1) for c, v in zip(C, np.split(V, np.cumsum([len(next(iter(c.values()))) for c in C])[:-1]))])
    s = cap()
    u, v = [x.ravel() for x in np.meshgrid(np.linspace(-1.25, 1.25, 56) * R, np.linspace(-.015, .13, 40))]
    p, q = [s.at(u, v, top(u, v) + h).reshape(-1, 3) for h in (0, .001)]
    n = (q - p) / np.linalg.norm(q - p, axis=1)[:, None]
    hit, _ = cast(p - n * .004, n, V, T, .045)
    free = cKDTree(p[hit < 0])
    return cKDTree(p), np.where(hit >= 0, free.query(p)[0], 0), names, w[cKDTree(V).query(p)[1]]


def beneath_hood(p, carry):
    """The upper plate's end under the hood bends along with the hood, so that its corner cannot come out through it."""
    tree, inside, names, w = _hood()
    i = tree.query(p)[1]
    g = smooth(inside[i], .002, .018)
    carry = {n: x * (1 - g) for n, x in carry.items()}
    for k, n in enumerate(names):
        carry[n] = carry.get(n, 0) + g * w[i, k]
    return {n: x for n, x in carry.items() if np.max(x) > .004}


def low(u, v):
    return .0175 + .0020 * np.cos(u / R) + .0245 * smooth(v, .125, .238)


def parts(dense, b):
    out = []
    for name, e, off, r, st in (("guard_low", LOW_EDGE, low, [.004, .012, .014, .05, .05, .05, .014, .012, .004, .05, .05, .05], [(1.02, .108), (-1.04, .108)]),
                                ("guard_top", TOP_EDGE, top, [.004, .03, .016, .05, .05, .05, .016, .03, .004, .05, .05, .05], [(1.02, .080), (.86, .012), (-.90, .082)])):
        s = droop() if off is low else cap()
        q = np.array(e) * [R, 1]
        p = [panel(name, s, q, dense, PLUM, off, relief=hide_relief(len(e) + len(name), .8, .05, extra=scars), r=r, step=.015),
             binding(name + "_bind", s, q, dense, off, r=r, step=.015, width=.0076, proud=.0010 if name == "guard_top" else .0027, span=(0, 8), pieces=2)]
        if name == "guard_top":
            p += studs("guard_stud", s, [(a * R, v) for a, v in st], dense, off)
        p = ride(p, {name + "_l": 1.})
        if name == "guard_low" and not dense:        # leather: its end under the upper plate bends along with that
            for q in p:
                q.carry = under(q.v, q.carry, ("top",))
        if name == "guard_top" and not dense:
            for q in p:
                at = np.tile(q.v.mean(0), (len(q.v), 1)) if q.name.startswith("guard_stud") else q.v      # a rivet stays stiff
                q.carry = beneath_hood(at, q.carry)
        out += p
    return out + mirrored(out)


def scars(p, n, d):
    h, a = marks.gouges(p, n, 78, 14, long=(.008, .026), wide=.0006, deep=.0006)
    return h, dict(edge=.8 * a)
