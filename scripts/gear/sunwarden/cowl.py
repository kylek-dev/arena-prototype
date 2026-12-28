"""The head: a gray cloth hood with a rolled edge, under it a mail coif that leaves the face open, and one riveted steel
band, worn over the coif in front and over the hood behind."""
from scipy.interpolate import PchipInterpolator

from base import *

HIDES = {"body": ["Hair_*"]}
BAND = 1.703
# the left half, from the bottom (0) up to the crown's middle line (1): the rim, two places round the side, the seam behind
PH = np.array([0, .2, .4, .6, .79, .91, 1.])
NET = np.array([
    [(0, -.078, 1.452), (.086, -.040, 1.502), (.132, .050, 1.516), (.092, .132, 1.500), (0, .160, 1.492)],
    [(.066, -.082, 1.492), (.124, -.040, 1.532), (.140, .050, 1.546), (.095, .132, 1.540), (0, .156, 1.532)],
    [(.096, -.076, 1.560), (.122, -.030, 1.592), (.124, .055, 1.604), (.082, .122, 1.600), (0, .144, 1.594)],
    [(.088, -.080, 1.648), (.108, -.028, 1.668), (.107, .050, 1.674), (.074, .114, 1.672), (0, .137, 1.668)],
    [(.070, -.090, 1.718), (.088, -.030, 1.732), (.086, .036, 1.736), (.060, .090, 1.732), (0, .118, 1.728)],
    [(.044, -.094, 1.757), (.056, -.036, 1.774), (.055, .022, 1.777), (.038, .066, 1.769), (0, .092, 1.760)],
    [(0, -.094, 1.772), (0, -.040, 1.792), (0, .010, 1.796), (0, .046, 1.788), (0, .076, 1.776)]])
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


@lru_cache(None)
def coif_shell():
    b = body()
    eye = np.array([0, -.09, 1.638])

    def keep(p):
        x, z = p[:, 0], p[:, 2]
        # the face's opening: an upright oval, only on the front of the head
        r = np.sqrt((x / .057) ** 2 + ((z - 1.628) / np.where(z > 1.628, .062, .073)) ** 2)
        face = np.where(p[:, 1] < .012, (r - 1) * .057, 9.)
        a = np.abs(angle(p, .05))
        low = np.interp(a, [0, .7, 1.4, np.pi], [1.462, 1.478, 1.498, 1.494])
        return np.minimum.reduce([face, z - low, .16 - np.abs(x)])
    t = Wrap(b.cloud(["Body_Head"]), [[0, .012, 1.775], [0, .012, 1.53]], hull=True, soft=(.008, .10))

    def off(p):
        front = smooth(-p[:, 1], -.045, .02) * smooth(np.abs(p[:, 0]), .07, .02)
        return .0052 + .0012 * smooth(p[:, 2], 1.52, 1.48) + .022 * front * smooth(p[:, 2], 1.560, 1.535) * smooth(p[:, 2], 1.455, 1.50)
    return Shell(b, ["Body_Head", "Body_Neck", "Body_Chest"], keep, off, ease=6)


def head_ride(p, low=1.500, high=1.590):
    c = body().carry(p, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=30, keep=3)
    x = smooth(p[:, 2], low, high)
    return {n: w * (1 - x) for n, w in c.items() if n != "Head"} | {"Head": c.get("Head", 0) * (1 - x) + x}


def hooded(dense):
    ph = np.linspace(-1, 1, 33)
    s = np.array([0, .09, .20, .32, .45, .58, .71, .84, 1.])
    # one grid from the left rim round behind to the right rim: rows by height, columns round
    t = np.linspace(0, 1, 15)[:-1]
    t = np.r_[t, .996]
    col = np.r_[s, 2 - s[-2::-1]]
    P = net(np.repeat((1 - t)[:, None], len(col), 1) + 1e-6, np.repeat(col[None], len(t), 0))
    return P


def parts(dense, b):
    if dense:
        raise NotImplementedError
    out = []
    c = coif_shell()
    q = c.part("coif", MAIL)
    q.carry = head_ride(q.v)
    out.append(q)
    P = hooded(dense)
    top = P[-1].mean(0)
    G = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
    G /= np.maximum(np.linalg.norm(G, axis=-1), 1e-9)[..., None]
    G *= np.sign((G[5] * (P[5] - [0, .03, 1.62])).sum(-1).mean())
    m = k.Mesh()
    o = m.add(P).reshape(P.shape[:2])
    i = m.add(P - G * .0038).reshape(P.shape[:2])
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
    q.carry = head_ride(q.v)
    out.append(q)
    # its edge, turned back and rolled
    rim = net(np.linspace(-1, 1, 41), 0 * np.linspace(-1, 1, 41))
    rim = np.concatenate([rim])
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
    q = loop_bar("hood_roll", Q, np.array(sec), dense, 3, ring=False, mat=CLOTH)
    q.carry = head_ride(q.v)
    out.append(q)
    # the band: over the coif in front, over the hood behind
    ring = Surf(None)
    cc = cloud_of(c, lambda p: p[:, 2] > 1.66)
    front = Round(Wrap(cc, [[0, .012, 1.775], [0, .012, 1.66]], hull=True, soft=(.006, .08)), .09, 1.775)
    hh = np.concatenate([P.reshape(-1, 3)] + [P[:-1].reshape(-1, 3) * f + P[1:].reshape(-1, 3) * (1 - f) for f in np.linspace(.1, .9, 9)])
    back = Round(Wrap(hh, [[0, .012, 1.80], [0, .012, 1.62]], hull=True, soft=(.006, .06)), .10, 1.80)
    for n_, s_, a0, a1, o_ in (("band_front", front, -1.25, 1.25, .0036), ("band_back", back, .98, 2 * np.pi - .98, .0040)):
        line = lambda x, s_=s_, a0=a0, a1=a1: np.c_[(a0 + (a1 - a0) * np.asarray(x, float)) * s_.R, np.full(np.shape(x), BAND)]
        out.append(rigid(ribbon(n_, s_, line, .0285, dense, STEEL, o_, thick=.0030, low=16 if n_ == "band_front" else 25, pieces=2), "Head"))
    out += ride(studs("band_stud", front, [(a * front.R, BAND) for a in (-.62, .62)], dense, .0036, .0085)
                + studs("band_stud_b", back, [(a * back.R, BAND) for a in (1.35, 2.62, 2 * np.pi - 2.62, 2 * np.pi - 1.35)], dense, .0040, .0085), {"Head": 1.})
    return out
