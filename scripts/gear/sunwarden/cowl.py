"""The head: a gray cloth hood with a rolled edge, under it a mail coif that leaves the face open, and one riveted steel
band, worn over the coif in front and over the hood behind."""
from scipy.interpolate import RectBivariateSpline
from scipy.spatial import cKDTree

from base import *
import reliefs

HIDES = {"body": ["Hair_*", "Body_Neck with:shirt"], "tunic": [":2"]}
BAND = 1.703
# the left half, from the bottom (0) up to the crown's middle line (1): the rim, two places round the side, the seam behind
PH = np.array([0, .2, .4, .6, .79, .91, 1.])
NET = np.array([
    [(0, -.080, 1.462), (.088, -.048, 1.502), (.132, .048, 1.516), (.098, .146, 1.503), (0, .170, 1.494)],
    [(.070, -.076, 1.494), (.126, -.044, 1.530), (.141, .048, 1.543), (.099, .138, 1.536), (0, .164, 1.528)],
    [(.093, -.066, 1.560), (.122, -.034, 1.590), (.124, .046, 1.602), (.078, .110, 1.600), (0, .122, 1.594)],
    [(.086, -.068, 1.648), (.107, -.030, 1.666), (.106, .046, 1.672), (.072, .106, 1.670), (0, .127, 1.668)],
    [(.068, -.079, 1.716), (.087, -.032, 1.730), (.086, .034, 1.734), (.062, .095, 1.728), (0, .119, 1.722)],
    [(.040, -.088, 1.752), (.052, -.036, 1.768), (.052, .018, 1.771), (.040, .070, 1.764), (0, .097, 1.756)],
    [(0, -.084, 1.768), (0, -.038, 1.787), (0, .010, 1.796), (0, .050, 1.790), (0, .080, 1.774)]])
S = np.array([0, .30, .58, .84, 1.])


def net(ph, s):
    """The hood's outer face: `ph` -1 to 1 along the rim from her right to her left (0 the crown... the bottom at both ends)."""
    ph, s = np.broadcast_arrays(np.asarray(ph, float), np.asarray(s, float))
    t = np.clip(1 - np.abs(ph), 0, 1)
    # along the rim first: mirrored over the crown so that the middle line is smooth
    x = np.r_[PH, 2 - PH[-2::-1]]
    K = np.concatenate([NET, NET[-2::-1] * [-1, 1, 1]])
    A = CubicSpline(x, K, axis=0)(t)                                   # (..., 5, 3)
    out = np.zeros(t.shape + (3,))
    sm = np.concatenate([S, 2 - S[-2::-1]])
    for i in np.ndindex(t.shape):
        q = np.concatenate([A[i], A[i][-2::-1] * [-1, 1, 1]])          # and round behind to the other side
        out[i] = [np.interp(s[i], sm, q[:, c]) if False else CubicSpline(sm, q[:, c])(s[i]) for c in range(3)]
    out[..., 0] *= np.sign(ph + 1e-12)
    return out


def coif_low(p):
    """How low the coif reaches."""
    return np.interp(np.abs(angle(p, .05)), [0, .7, 1.4, np.pi], [1.462, 1.478, 1.498, 1.494])


@lru_cache(None)
def coif_shell():
    b = body()
    eye = np.array([0, -.09, 1.638])

    def keep(p):
        x, z = p[:, 0], p[:, 2]
        # the face's opening: an upright oval, only on the front of the head
        r = np.sqrt((x / .057) ** 2 + ((z - 1.628) / np.where(z > 1.628, .062, .073)) ** 2)
        face = np.where(p[:, 1] < .012, (r - 1) * .057, 9.)
        return np.minimum.reduce([face, z - coif_low(p), .16 - np.abs(x)])
    t = Wrap(b.cloud(["Body_Head"]), [[0, .012, 1.775], [0, .012, 1.53]], hull=True, soft=(.008, .10))

    def off(p):
        front = smooth(-p[:, 1], -.045, .02) * smooth(np.abs(p[:, 0]), .07, .02)
        return .0052 + .0012 * smooth(p[:, 2], 1.52, 1.48) + .022 * front * smooth(p[:, 2], 1.560, 1.535) * smooth(p[:, 2], 1.455, 1.50)
    return Shell(b, ["Body_Head", "Body_Neck", "Body_Chest"], keep, off, ease=6)


def closed_curve(q, n):
    """A section's corners as a round closed line."""
    t = np.arange(len(q) + 1)
    return CubicSpline(t, np.r_[q, q[:1]], axis=0, bc_type="periodic")(np.linspace(0, len(q), n, endpoint=False))


def head_ride(p, low=1.525, high=1.620):
    c = body().carry(p, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=90, keep=3)
    x = smooth(p[:, 2], low, high)
    return {n: w * (1 - x) for n, w in c.items() if n != "Head"} | {"Head": c.get("Head", 0) * (1 - x) + x}


def hooded():
    """The hood's face as a grid, the turned-under hem first, and how far round to the seam behind each column lies."""
    s = np.array([0, .08, .17, .26, .35, .44, .53, .62, .71, .80, .90, 1.])
    # one grid from the left rim round behind to the right rim: rows by height, columns round
    t = np.linspace(0, 1, 18)[:-1]
    t = np.r_[t, .996]
    col = np.r_[s, 2 - s[-2::-1]]
    P = net(np.repeat((1 - t)[:, None], len(col), 1) + 1e-6, np.repeat(col[None], len(t), 0))
    # below the band it falls in a few large folds that run down and forward from the seam, over the mail on her shoulders
    G = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
    G /= np.maximum(np.linalg.norm(G, axis=-1), 1e-9)[..., None]
    G *= np.sign((G[5] * (P[5] - [0, .03, 1.62])).sum(-1).mean())
    x, z = np.minimum(col, 2 - col)[None], P[..., 2]
    f = smooth(z, 1.672, 1.575) * smooth(x, .10, .30)
    P = P + G * (f * .0150 * (.5 * np.sin(2 * np.pi * (2.5 * x + (1.60 - z) * 4.0) + .4) - .30))[..., None]
    P = P - G * (.0030 * np.exp(-((1 - x) / .05) ** 2) * smooth(z, 1.775, 1.74))[..., None]             # the seam behind
    mid = np.array([0, .010, 1.655])                                                                    # clear of the coif
    c = cloud_of(coif_shell(), lambda p: p[:, 2] > 1.56) - mid
    r = np.linalg.norm(c, axis=1)
    d = P - mid
    rp = np.linalg.norm(d, axis=-1)
    i = cKDTree(c / r[:, None]).query(d / rp[..., None], 12)[1]
    P = P + d / rp[..., None] * (np.clip(r[i].max(-1) + .0095 - rp, 0, None) * (z > 1.59) * smooth(x, .02, .25))[..., None]
    import hauberk
    for _ in range(2):                                                                                  # clear of the mantle
        a, up, r, lo = hauberk.seen(P)
        need = np.linalg.norm(hauberk.mantle_at(a, up) - hauberk.MID, axis=-1) + .0095
        lack = np.where((z < 1.60) & (up > lo - .05), np.clip(need - r, 0, None), 0)
        P = P + (P - hauberk.MID) / r[..., None] * lack[..., None]
    # its lower edge turns under
    return np.concatenate([(P[0] - G[0] * .011 + [0, 0, .0035])[None], P]), np.minimum(col, 2 - col)


def parts(dense, b):
    out = []
    c = coif_shell()
    q = c.dense("coif", MAIL, reliefs.EVEN, 3) if dense else c.part("coif", MAIL)
    q.carry = {} if dense else b.carry(q.v, ["Body_Head", "Body_Neck", "Body_Chest", "Body_Shoulders"], near=40, keep=4)
    out.append(q)
    P, x = hooded()
    coarse, attr = P, {}
    if dense:                                                            # the same grid, finer and rounded
        g = [np.linspace(0, n - 1, m_) for n, m_ in zip(P.shape[:2], (360, 720))]
        flat, P = [np.stack([RectBivariateSpline(*map(np.arange, coarse.shape[:2]), coarse[..., i], kx=o_, ky=o_, s=0)(*g) for i in range(3)], -1) for o_ in (1, 3)]
        d = P - flat                                                     # where the grid turns sharply the curve overshoots it
        P = flat + d * np.minimum(1, .0030 / np.maximum(np.linalg.norm(d, axis=-1), 1e-9))[..., None]
        x = np.interp(g[1], np.arange(len(x)), x)
        N = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
        N /= np.maximum(np.linalg.norm(N, axis=-1), 1e-9)[..., None]
        N *= np.sign((N[100] * (P[100] - [0, .03, 1.62])).sum(-1).mean())
        h, attr = reliefs.felt(P, N, np.broadcast_to(x, P.shape[:2]), P[..., 2])
        P = P + N * h[..., None]
    G = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
    G /= np.maximum(np.linalg.norm(G, axis=-1), 1e-9)[..., None]
    row = len(P) // 4
    G *= np.sign((G[row] * (P[row] - [0, .03, 1.62])).sum(-1).mean())
    m = k.Mesh()
    o = m.add(P, **{n_: np.ravel(w) for n_, w in attr.items()}).reshape(P.shape[:2])
    wall = np.full(len(P), .0038)
    if dense:                                                            # at the turned hem the inner face would come out through the outer one
        wall *= .05 + .95 * smooth(np.linspace(0, len(coarse) - 1, len(P)), 1.6, 3.2)
    i = m.add(P - G * wall[:, None, None]).reshape(P.shape[:2])
    uv = np.stack(np.meshgrid(k.lengths(P, 1), k.lengths(P, 0)), -1)
    m.quads(o, uv, 0)
    m.quads(i, uv, 1, flip=True)
    for a, e, f in ((o[0], i[0], False), (o[:, 0], i[:, 0], True), (o[:, -1], i[:, -1], False)):
        L = np.linspace(0, .5, len(a))
        m.quads(np.stack([a, e]), np.stack(np.meshgrid(L, [0, .0038]), -1), 2, flip=not f)
    # the crown's slit closes on its middle line
    n = P.shape[1]
    for r, f, ch in ((o[-1], False, 0), (i[-1], True, 1)):
        h = n // 2
        L, R = r[:h + 1], r[::-1][:h + 1]
        m.quads(np.stack([L, R]), np.stack(np.meshgrid(np.linspace(0, .2, h + 1), [0, .004]), -1), 3 + ch, flip=f)
    e = np.stack([o[-1, 0], o[-1, -1], i[-1, -1], i[-1, 0]])
    m.f.append(e[None]); m.uv.append(np.zeros((1, 4, 2)) + [[0, 0], [.004, 0], [.004, .004], [0, .004]]); m.chart.append(np.full(1, 5))
    q = k.outward(m.part("hood", CLOTH, {1: .3, 2: .4}))
    q.carry = {} if dense else head_ride(q.v)
    out.append(q)
    # its edge, turned back and rolled
    rim = net(np.linspace(-1, 1, 41), 0 * np.linspace(-1, 1, 41))
    mid = np.array([0, -.03, 1.635])
    inn = net(np.linspace(-1, 1, 41), 0 * np.linspace(-1, 1, 41) + .12) - rim
    inn /= np.linalg.norm(inn, axis=1)[:, None]
    tan = np.gradient(rim, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    outw = np.cross(tan, inn)
    outw *= np.sign((outw * (rim - mid)).sum(1))[:, None]
    sec = [(.022, .0014), (.004, .0050), (-.008, .0020), (-.011, -.0060), (-.004, -.0150), (.012, -.0140), (.022, -.0060)]
    Q = np.array([[r + y * n_ + x * i_ for x, y in sec] for r, i_, n_ in zip(rim, inn, outw)])
    from helmet import loop_bar
    if dense:
        sec = closed_curve(np.array(sec), 60)
        y = np.linspace(0, len(Q) - 1, 900)
        Q = CubicSpline(np.arange(len(Q)), np.stack([closed_curve(q_, 60) for q_ in Q]), axis=0)(y)
    q = loop_bar("hood_roll", Q, np.array(sec), dense, 1 if dense else 3, ring=False, mat=CLOTH, relief=lambda P, n, *_: reliefs.wool(P, n, seed=545, size=.03, deep=.0012))
    q.carry = {} if dense else head_ride(q.v)
    out.append(q)
    # the band: over the coif in front, over the hood behind
    ring = Surf(None)
    cc = cloud_of(c, lambda p: p[:, 2] > 1.66)
    front = Round(Wrap(cc, [[0, .012, 1.775], [0, .012, 1.66]], hull=True, soft=(.006, .08)), .09, 1.775)
    hh = np.concatenate([coarse.reshape(-1, 3)] + [coarse[:-1].reshape(-1, 3) * f + coarse[1:].reshape(-1, 3) * (1 - f) for f in np.linspace(.1, .9, 9)])
    back = Round(Wrap(hh, [[0, .012, 1.80], [0, .012, 1.62]], hull=True, soft=(.006, .06)), .10, 1.80)
    for n_, s_, a0, a1, o_ in (("band_front", front, -1.25, 1.25, .0036), ("band_back", back, .98, 2 * np.pi - .98, .0040)):
        line = lambda x, s_=s_, a0=a0, a1=a1: np.c_[(a0 + (a1 - a0) * np.asarray(x, float)) * s_.R, np.full(np.shape(x), BAND)]
        out.append(rigid(ribbon(n_, s_, line, .0285, dense, STEEL, o_, thick=.0030, low=16 if n_ == "band_front" else 25, pieces=2, relief=reliefs.blows(43, 6)), "Head"))
    out += ride(studs("band_stud", front, [(a * front.R, BAND) for a in (-.62, .62)], dense, .0036, .0085)
                + studs("band_stud_b", back, [(a * back.R, BAND) for a in (1.35, 2.62, 2 * np.pi - 2.62, 2 * np.pi - 1.35)], dense, .0040, .0085), {"Head": 1.})
    return out
