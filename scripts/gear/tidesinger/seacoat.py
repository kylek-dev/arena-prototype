"""The shirt slot: the navy wool coat under the mail, with a low standing collar, sleeves gathered into the bracers and a
skirt to just above the knee, split in front, at the sides and behind, its edges bound in brown leather. A pointed panel hangs before the front split."""
from tide import *
import reliefs
import tunic
from scipy.ndimage import gaussian_filter1d

HIDES = {"body": tunic.HIDES["body"]}
TOPS = 1.098


def skirt_outline():
    f = fall()
    two = 2 * np.pi * f.R
    top, low = f.by_x(.070, 1.05), f.by_x(.170, HEM)
    s = np.pi / 2 * f.R
    half = [(top, TOPS), (top, 1.050), (low, HEM - .004), (s - .013, HEM), (s - .0012, .800), (s + .0012, .800), (s + .013, HEM), (np.pi * f.R - .024, HEM), (np.pi * f.R - .0012, .872)]
    other = [(two - u, v) for u, v in half[::-1]]
    return np.array(half + other)


PENNANT = [(-.060, 1.098), (-.062, 1.00), (-.070, .668), (0, .605), (.070, .668), (.062, 1.00), (.060, 1.098)]


def lies(u, v):
    return COAT + folds(u, v)


def hangs(u, v):
    return COAT + .0030 + .0045 * smooth(v, 1.05, .98) + .0040 * smooth(v, .90, .70)


def collar(b, dense):
    """Navy, standing to the jaw's shadow behind, open in a V in front, leather along its edge."""
    from hauberk import neck_collar
    from helmet import loop_bar
    c = b.cloud(["Body_Neck", "Body_Chest", "Body_Shoulders", "Body_Head"], lambda p: (p[:, 2] > 1.44) & (p[:, 2] < 1.60) & (np.abs(p[:, 0]) < .13))
    c = c[(c[:, 1] > -.045) | (c[:, 2] < 1.53)]                           # not the chin
    y0, NR = .035, 120
    ring = np.linspace(-np.pi, np.pi, NR, endpoint=False)
    way = np.c_[np.sin(ring), -np.cos(ring)]

    def neck(z):
        q = c[np.abs(c[:, 2] - z) < .006][:, :2] - [0, y0]
        i = np.argmax(way @ (q / np.linalg.norm(q, axis=1)[:, None]).T, 0)
        r = np.zeros(NR)
        np.maximum.at(r, i, np.linalg.norm(q, axis=1))
        ok = r > 0
        return gaussian_filter1d(np.interp(ring, ring[ok], r[ok], period=2 * np.pi), 3, mode="wrap")
    stand = neck(1.525)
    zs = np.linspace(1.45, 1.575, 14)
    R = gaussian_filter1d(np.array([np.maximum(np.minimum(neck(min(z, 1.55)) + .0040, stand + .020), stand + .0075) + .10 * max(z - 1.52, 0) for z in zs]), 1.5, axis=0)
    grid = np.concatenate([R, R[:, :1]], 1)

    def at(a, y, off):
        """a round her (0 in front), y 0 at its foot to 1 at its top."""
        far = np.pi - np.abs(np.pi - a % (2 * np.pi))
        top, low = np.interp(far, [0, .45, .8, 1.4, np.pi], [1.500, 1.522, 1.542, 1.556, 1.560]), np.interp(far, [0, .6, 1.4, np.pi], [1.462, 1.476, 1.492, 1.500])
        z = low + (top - low) * y
        r = map_coordinates(grid, [((z - zs[0]) / (zs[-1] - zs[0]) * 13).ravel(), (((a + np.pi) % (2 * np.pi)) / (2 * np.pi) * NR).ravel()], order=1, mode="nearest").reshape(z.shape) + off
        return np.stack([r * np.sin(a), y0 - r * np.cos(a), z], -1)
    n, th = (700, .0032) if dense else (36, .0032)
    t = np.linspace(0, 1, n)[:, None]
    sec = np.array([(0, th), (.5, th), (.95, th), (1, th * .5), (.95, 0), (.5, 0), (0, 0)])
    if dense:
        L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[sec, sec[:1]] * [.06, 1], axis=0), axis=1))]
        sec = np.stack([np.interp(np.linspace(0, L[-1], 90, endpoint=False), L, np.r_[sec, sec[:1]][:, i]) for i in (0, 1)], 1)
    a0 = lambda y: .13 + .50 * y                                 # the V
    A = a0(sec[None, :, 0]) + (2 * np.pi - 2 * a0(sec[None, :, 0])) * t
    y, o = np.broadcast_arrays(sec[None, :, 0], A)[0], np.broadcast_to(sec[None, :, 1], A.shape)
    q = loop_bar("collar", at(A, y, o), sec * [.06, 1], dense, 1 if dense else 3, ring=False, mat=NAVY, relief=lambda p, n_, *_: reliefs.wool(p, n_, size=.03, deep=.001))
    # its edge: up one side of the V, round, and down the other
    m = 60 if dense else 4
    yy = np.linspace(0, 1, m)
    aa = np.linspace(a0(1.), 2 * np.pi - a0(1.), 500 if dense else 30)
    A, Y = np.r_[a0(yy), aa[1:-1], (2 * np.pi - a0(yy))[::-1]], np.r_[yy, np.ones(len(aa) - 2), yy[::-1]]
    P = at(A, Y, np.full(A.shape, th))
    N = at(A, Y, np.full(A.shape, th + .004)) - P
    In = at(np.clip(A, .60, 2 * np.pi - .60), np.minimum(Y, .80), np.full(A.shape, th)) - P
    T = np.gradient(P, axis=0)
    T /= np.linalg.norm(T, axis=1)[:, None]
    N -= (N * T).sum(1)[:, None] * T
    N /= np.linalg.norm(N, axis=1)[:, None]
    E = np.cross(N, T)
    E *= np.sign((E * In).sum(1))[:, None]
    e = bound("collar_edge", P, N, E, dense, th, .0075, .0012, False, 3, mat=EDGE)
    out = [q, e]
    for p in [] if dense else out:
        p.carry = b.carry(p.v, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=60, keep=4)
    return out


@lru_cache(None)
def shell():
    """The Sunwarden's shirt, its sleeve lying close where the shoulder's plates cover it."""
    import copy
    s = copy.copy(tunic.shell())
    j, e = body().rest["upperarm_l"], body().rest["lowerarm_l"]
    on = lambda p: (np.c_[np.abs(p[:, 0]), p[:, 1:]] - j) @ (e - j) / np.linalg.norm(e - j)
    under = below_bracer()
    # before the shoulder joint too: it swells there when the arm swings back, and came through the dome
    front = lambda p: smooth(np.abs(p[:, 0]), .158, .182) * smooth(np.abs(p[:, 0]), .245, .215) * smooth(p[:, 1], .055, .020) * smooth(p[:, 2], 1.29, 1.33) * smooth(p[:, 2], 1.475, 1.44)
    plates = lambda p: smooth(np.abs(p[:, 0]), .20, .24) * smooth(on(p), .176, .148)
    return s.fold(lambda p: -np.maximum(.0175 * plates(p), .0110 * front(p)) - under(p))


def below_bracer():
    """How far the sleeve must go in to stay under the bracer: its plate, and beside that its cuff."""
    import armguards as g
    from scipy.spatial import cKDTree
    s = g.arm()
    a, v = [x.ravel() for x in np.meshgrid(np.linspace(-np.pi, np.pi, 150), np.linspace(-.05, .16, 70))]
    u = (g.OUT + a) * g.R
    o, n = s.at(u, v, 0 * u).reshape(-1, 3), s.at(u, v, 0 * u + 1.).reshape(-1, 3)
    n = n - o
    plate = smooth(np.abs(a), 1.24, 1.0)
    room = plate * (g.plate(u, np.maximum(v, 0)) - .0065 - .0035 * smooth(v, .05, .01)) + (1 - plate) * .0050
    over = np.maximum(plate * smooth(v, -.045, -.022), smooth(v, .004, .026)) * smooth(v, .155, .13)     # beside the plate from the cuff's edge on
    tree = cKDTree(o)

    def deep(p):
        q = np.c_[np.abs(p[:, 0]), p[:, 1:]]
        d, i = tree.query(q)
        return np.clip(((q - o[i]) * n[i]).sum(1) - room[i], 0, .034) * over[i] * (d < .05)
    return deep


def parts(dense, b):
    s, f = shell(), fall()
    out = [s.dense("coat", NAVY, tunic.relief(b), 4) if dense else s.part("coat", NAVY)]
    if not dense:                                                # on the trunk it goes with the mail over it, at the wrist with the bracer
        p = out[0]
        g, w = smooth(np.abs(p.v[:, 0]), .200, .165), upper_ride(p.v)
        p.carry = {n: p.carry.get(n, 0) * (1 - g) + g * w.get(n, 0) for n in set(w) | set(p.carry)}
        for s_ in "lr":
            held(p, {f"lowerarm_{s_}": 1.}, lambda q: smooth(tunic.along(b)(q), .000, .035) * (q[:, 0] * (1 if s_ == "l" else -1) > .2))
    q = skirt_outline()
    side = [panel("skirt", f, q, dense, NAVY, lies, thick=.0022, r=0, step=.030, inner=.3, relief=reliefs.wool),
            hard(binding("skirt_edge", f, q, dense, lies, thick=.0022, r=0, step=.030, width=.0140, proud=.0012, span=(1, len(q) - 2), pieces=6), EDGE)]
    p = f.trace(np.array(PENNANT) * 100)
    side += [panel("pennant", f, p, dense, NAVY, hangs, thick=.0022, r=0, step=.030, inner=.3, relief=reliefs.wool),
             hard(binding("pennant_edge", f, p, dense, hangs, thick=.0022, r=0, step=.030, width=.0140, proud=.0012, span=(0, 6), pieces=3), EDGE)]
    return out + collar(b, dense) + [p_ if dense else robed(p_, p_.name.startswith("pennant")) for p_ in side]
