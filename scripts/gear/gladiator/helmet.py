"""The Gladiator's helmet: one steel shell from crown to nape with the opening of the face cut out of it like a T, so that
brow, nose guard and cheeks are one face. A bronze rim runs round the whole edge, a band where the bowl ends, a ridge
over the crown. Rides "Head"; made whole, both sides alike.

The shell is a function of the angle round the head (0 in front, growing to her left) and of q, metres down from the
bowl's edge (above it, back up to the crown)."""
from scipy.interpolate import PchipInterpolator as Curve

from common import *

# Hair is not handled: what a head of hair does under a helmet is an open question for the whole game.
CALM = .35
HIDES = {"body": ["Hair_*"]}                              # no style fits under it

MID, SEAM, UP, ARC = .014, 1.708, .086, .134        # the skull's middle (y), the bowl's edge (z), its height, crown to edge
_z = [1.52, 1.545, 1.60, 1.655, 1.708, 1.73]
WIDE = Curve(_z, [.082, .083, .089, .0970, .0975, .0975])
FORE = Curve(_z, [.102, .103, .107, .1075, .1065, .1065])
BACK = Curve(_z, [.106, .1055, .108, .1185, .1215, .1215])
NOSE, CHEEK, EYE = .135, .27, .72                   # angles: the nose guard's side, the cheeks' edge, the eye's outer end


def at(q, a):
    q, a = np.broadcast_arrays(np.asarray(q, float), np.asarray(a, float))
    a = (a + np.pi) % (2 * np.pi) - np.pi
    down = np.clip(q, 0, None)
    z = SEAM - down
    f = np.clip(-q / ARC, 0, 1) * np.pi / 2           # 0 at the edge of the bowl, a quarter turn at the crown
    r = np.sqrt(np.clip(1 - np.sin(f) ** 2.05, 0, 1))
    deep = np.where(np.cos(a) > 0, FORE(z), BACK(z))
    b = np.abs(a)
    out = .017 * smooth(down, .022, .074) * smooth(b, .26, .16) + .003 * np.exp(-(a / .07) ** 2) * smooth(down, .0, .03)     # nose guard
    out = out + .017 * smooth(down, .090, .156) * smooth(b, 1.7, 2.5)                                         # nape
    return np.stack([(WIDE(z) * r + out) * np.sin(a), MID - (deep * r + out) * np.cos(a), z + UP * np.sin(f)], -1)


SHELL = k.Sheet(lambda s, t: at(s, t))                # s: q, t: angle


def frame(q, a):
    """Point, outward normal, and the metres one unit of q and of angle make."""
    p, n, lq, la = SHELL.frame(q, a)
    return p, -n, lq, la


def low_edge(a):
    """How far down the shell reaches: long cheeks, a little shorter behind."""
    b = np.abs(a)
    return .152 + .014 * smooth(b, 1.15, .30) - .006 * smooth(b, 1.6, 2.7)


# ---- the net: rows down, columns round one half; brow, nose and cheeks are cells of it, the opening the cells left out
COLS = np.array([0, NOSE, CHEEK, .49, EYE, .94, 1.17, 1.40, 1.64, 1.88, 2.13, 2.38, 2.63, 2.89, np.pi])
DOME = -ARC * np.array([.80, .62, .46, .30, .14])
N0 = len(DOME)                                        # the row of the bowl's edge


def net():
    rows = N0 + 8
    A = np.tile(COLS, (rows, 1))
    Q = np.zeros_like(A)
    Q[:N0] = DOME[:, None]
    b = low_edge(COLS)
    eye0 = np.interp(COLS, [NOSE, EYE, 1.3], [.0285, .0225, .024])    # over the eye
    eye1 = np.interp(COLS, [CHEEK, EYE, 1.3], [.069, .056, .064])     # under it
    Q[N0 + 1], Q[N0 + 2], Q[N0 + 3] = eye0, (eye0 + eye1) / 2, eye1
    for i, x in enumerate((.27, .54, .78, 1.)):
        Q[N0 + 4 + i] = eye1 + (b - eye1) * x
    Q[N0 + 2, :2], Q[N0 + 3, :2] = .056, .083         # the nose guard's own length
    A[N0 + 2, 1], A[N0 + 3, 1] = NOSE * .93, NOSE * .98
    A[N0 + 2, 4], A[N0 + 3, 4] = EYE + .035, EYE + .02
    A[N0 + 4:, 2] = CHEEK + np.array([-.008, -.003, .015, .05])
    n = len(COLS) - 1
    keep = np.ones((rows - 1, n), bool)
    keep[N0 + 1:N0 + 3, 1:4] = False                  # the eye
    keep[N0 + 3:, :2] = False                         # the mouth
    # both halves: columns from the back round her right side to the front and on
    A, Q = np.concatenate([-A[:, :0:-1], A], 1), np.concatenate([Q[:, :0:-1], Q], 1)
    return A, Q, np.concatenate([keep[:, ::-1], keep], 1)


def outline():
    """The shell's edge, one loop with the steel on its left: (q, angle) and each corner's rounding."""
    A, Q, _ = net()
    m, h = len(COLS) - 1, []                          # m: the middle column
    e, b = N0 + 1, N0 + 7
    h += [(e, m + 1, .008), (e, m + 2, 0), (e, m + 3, 0), (e, m + 4, .009), (e + 1, m + 4, 0), (e + 2, m + 4, .009),
          (e + 2, m + 3, 0), (e + 2, m + 2, .004), (e + 3, m + 2, 0), (e + 4, m + 2, 0), (e + 5, m + 2, 0), (b, m + 2, .004)]
    h += [(b, m + i, 0) for i in range(3, m)]
    nose = [(e + 2, m, 0), (e + 2, m + 1, .004), (e + 1, m + 1, 0)]
    half = nose + h
    other = [(r, 2 * m - c, x) for r, c, x in half[:0:-1]]
    loop = half + [(b, 2 * m, 0)] + other
    return np.array([(Q[r, c], A[r, c]) for r, c, _ in loop]), np.array([x for *_, x in loop])


def shell(dense):
    A, Q, keep = net()
    fr = lambda n: np.arange(n + 1) / n
    m = k.Mesh()
    nr, nc = keep.shape
    relief = marks.steel_relief(1, 26) if dense else None
    p, n, *_ = frame(Q, A)
    inner = m.add(p - n * k.PLATE).reshape(A.shape)
    inner[:, -1] = inner[:, 0]
    skin = m.add(p).reshape(A.shape)
    skin[:, -1] = skin[:, 0]
    top = m.add(at(-ARC, 0.))[0]
    under = m.add(at(-ARC, 0.) - [0, 0, k.PLATE])[0]

    def flat(q, a, c):
        """Texture places: the bowl's halves as half discs (cut under the ridge), then the front and the two sides."""
        r = ARC + q
        return np.stack([r * np.cos(a), r * np.sin(a)], -1) if c < 2 else np.stack([a * .108, -q], -1)
    mid = len(COLS) - 1
    zone = lambda i, j: (0 if j < mid else 1) if i < N0 else 2 if abs(j + .5 - mid) < 4 else 3 if j < mid else 4
    for i in range(nr):
        for j in range(nc):
            if not keep[i, j]:
                continue
            c = zone(i, j)
            qq, aa = Q[i:i + 2, j:j + 2], A[i:i + 2, j:j + 2]
            if not dense:
                m.quads(skin[i:i + 2, j:j + 2], flat(qq, aa, c), c, flip=True)
            m.quads(inner[i:i + 2, j:j + 2], flat(qq, aa, c) * [-1, 1], c + 5)
    a = A[0]
    for j in range(nc):
        c = zone(0, j)
        for hub, ring, x, f in ((top, skin, 0, False), (under, inner, 5, True)):
            if dense and x == 0:
                continue
            u = np.array([(0, 0), flat(Q[0, j + 1], a[j + 1], c), flat(Q[0, j], a[j], c)])
            m.tris([(hub, ring[0, j + 1], ring[0, j])], u[None] * ([-1, 1] if x else 1), c + x, flip=not f)
    if not dense:                                     # the plate's own edge, under the rim
        seen = {}
        for i, j in np.argwhere(keep):
            c = [(i, j), (i, (j + 1)), (i + 1, (j + 1)), (i + 1, j)]
            for x, y in zip(c, c[1:] + c[:1]):
                x, y = (x[0], x[1] % nc), (y[0], y[1] % nc)
                seen[(x, y)] = seen.get((x, y), 0) + 1
        for (x, y) in seen:
            if (y, x) not in seen and not (x[0] == y[0] == 0):
                L = .02
                m.quads([[skin[y], skin[x]], [inner[y], inner[x]]], np.array([[(0, 0), (L, 0)], [(0, .002), (L, .002)]]), 10, flip=True)
    else:                                             # the marked face, a fine net over the same cells
        step = .0009
        runs = []
        for i in range(nr):
            for j in range(nc):
                if keep[i, j]:
                    runs.append((i, j))
        rows = [np.array([-ARC * .997, DOME[0]])] + [None] * nr
        div_r = [max(int(np.abs(np.diff(Q, axis=0))[i].max() / step), 2) for i in range(nr)]
        div_c = [max(int(.11 * np.abs(np.diff(A, axis=1))[:, j].max() / step), 2) for j in range(nc)]
        P, S = [], []
        for i, j in runs + [(-1, j) for j in range(nc)]:
            x, y = fr(div_r[i] if i >= 0 else 40)[:, None], fr(div_c[j])[None]
            g = lambda G: (G[i, j] * (1 - x) + G[i + 1, j] * x) * (1 - y) + (G[i, j + 1] * (1 - x) + G[i + 1, j + 1] * x) * y
            q_, a_ = (g(Q), g(A)) if i >= 0 else np.broadcast_arrays(-ARC * .998 * (1 - x) + DOME[0] * x, A[0, j] * (1 - y) + A[0, j + 1] * y)
            P.append((q_, a_))
        q_, a_ = np.concatenate([x.ravel() for x, _ in P]), np.concatenate([x.ravel() for _, x in P])
        p, n, *_ = frame(q_, a_)
        h, attr = relief(p, n, q_, a_)
        idx = m.add(p + n * h[:, None], **attr)
        o = 0
        for x, _ in P:
            g = idx[o:o + x.size].reshape(x.shape); o += x.size
            m.quads(g, np.zeros((*x.shape, 2)), 0, flip=True)
    return m.part("shell", k.STEEL, {**{c: .35 for c in range(5, 10)}, 10: .4})


def edge_rim(dense):
    """The bronze round the whole edge: smithkit's rim on a free line. Convex corners of the steel run to a mitre inside."""
    V, R = outline()
    if dense:
        a = np.linspace(0, 2 * np.pi, 40, endpoint=False) + np.pi * .75
        x, y = (np.sign(f) * np.abs(f) ** .42 for f in (np.cos(a), np.sin(a)))
        u = -k.PLATE - .0018
        prof = np.c_[k.RIM_WIDTH * (.41 + .59 * x), (k.RIM_PROUD + u) / 2 + (k.RIM_PROUD - u) / 2 * y]
    else:
        prof = np.array([(a * k.RIM_WIDTH, -k.PLATE - .0018 if b is None else b * k.RIM_PROUD) for a, b in k.RIM_LOW])
    d = prof[:, 0]
    st = []
    for i in range(len(V)):
        w = np.array([V[i - 1], V[i], V[(i + 1) % len(V)]])
        w[:, 1] = V[i, 1] + (w[:, 1] - V[i, 1] + np.pi) % (2 * np.pi) - np.pi
        _, _, lq, la = frame(*V[i])
        g = (w - V[i]) * [lq, la]
        e1, e2 = -g[0] / np.linalg.norm(g[0]), g[2] / np.linalg.norm(g[2])
        side = lambda e: np.array([-e[1], e[0]])      # towards the steel
        n1, n2 = side(e1), side(e2)
        mit = (n1 + n2) / (1 + n1 @ n2)
        r = R[i]
        for x in ([.5] if not r else np.linspace(0, 1, 14) if dense else (0, .5, 1)):
            n = n1 * (1 - x) + n2 * x
            n /= np.linalg.norm(n)
            if not r:
                off = d[:, None] * mit
            elif e2 @ n1 > 0:                         # the steel's own corner
                off = np.where((d < r)[:, None], mit * r - np.maximum(r - d, 0)[:, None] * n, d[:, None] * mit)
            else:
                off = -mit * r + (r + d)[:, None] * n
            st.append(np.array([V[i, 0], w[1, 1]]) + off / [lq, la])
    st = np.array(st)
    st[..., 1] = np.unwrap(st[..., 1], axis=0)
    if dense:                                         # more stations between
        nxt = np.roll(st, -1, 0)
        nxt[..., 1] = st[..., 1] + (nxt[..., 1] - st[..., 1] + np.pi) % (2 * np.pi) - np.pi
        L = (np.abs(nxt - st) * [1, .11]).sum(-1).max(1)
        st = np.concatenate([a + (b - a) * np.linspace(0, 1, m_, endpoint=False)[:, None, None]
                             for a, b, m_ in zip(st, nxt, np.maximum((L / .0008).astype(int), 1))])
    p, n, *_ = frame(st[..., 0], st[..., 1])
    return loop_bar("shell_rim", p + n * prof[:, 1:], prof, dense, 8)


def loop_bar(name, P, prof, dense, pieces, ring=True, mat=k.BRONZE, relief=marks.bronze_relief):
    """A bar from its sections P (stations, points, 3), closed on itself or with capped ends."""
    m = k.Mesh()
    along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0, append=P[:1]), axis=2).max(1))]
    girth = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[prof, prof[:1]], axis=0), axis=1))]
    attr = {}
    if dense:
        n = np.cross(np.roll(P, -1, 1) - np.roll(P, 1, 1), np.gradient(P, axis=0))
        n /= np.maximum(np.linalg.norm(n, axis=-1), 1e-12)[..., None]
        n *= np.sign(((P - P.mean(1, keepdims=True)) * n).sum(-1).mean())
        h, attr = relief(P, n, None, None)
        P = P + n * h[..., None]
    i = m.add(P, **{q: np.ravel(a) for q, a in attr.items()}).reshape(P.shape[:2])
    uv = np.stack(np.meshgrid(girth, along), -1)
    j = np.concatenate([i, i[:1]]) if ring else i
    cut = np.unique(np.linspace(0, len(j) - 1, pieces + 1).astype(int))
    for c, (a, b) in enumerate(zip(cut[:-1], cut[1:])):
        m.quads(j[a:b + 1], uv[a:b + 1], 10 + c, close=(False, True))
    if not ring:
        s = P.shape[1]
        for row, f in ((0, False), (len(P) - 1, True)):
            c = m.add(P[row].mean(0))[0]
            m.tris([(c, i[row, (x + 1) % s], i[row, x]) for x in range(s)],
                   [(prof.mean(0), prof[(x + 1) % s], prof[x]) for x in range(s)], 1 + f, flip=f)
    return k.outward(m.part(name, mat))


def oval(w, lo, hi, n=40):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    x, y = (np.sign(f) * np.abs(f) ** .45 for f in (np.cos(a), np.sin(a)))
    return np.c_[w * x, (hi + lo) / 2 + (hi - lo) / 2 * y]


def parts(dense, b):
    out = [shell(dense), edge_rim(dense)]
    # the band where the bowl ends
    A, _, _ = net()
    a = np.linspace(-np.pi, np.pi, 900, endpoint=False) if dense else A[N0, :-1]
    w = k.RIM_WIDTH / 2
    prof = oval(w, -.0012, k.RIM_PROUD) if dense else np.array([(-w, -.0010), (-w * .76, k.RIM_PROUD), (w * .76, k.RIM_PROUD), (w, -.0010)])
    p, n, *_ = frame(prof[None, :, 0] + 0 * a[:, None], a[:, None] + 0 * prof[None, :, 0])
    out.append(loop_bar("band", p + n * prof[:, 1:], prof, dense, 4))
    # the ridge: up from the brow over the crown and down behind
    s = np.r_[np.linspace(0, .040, 60), np.linspace(.040, .96, 500)[1:-1], np.linspace(.96, 1, 60)] if dense else \
        np.array([0, .03, .09, .155, .22, .28, .34, .40, .46, .52, .58, .64, .70, .76, .82, .88, .93, .97, 1.])
    start, end = .008, .070
    L = start + 2 * ARC + end
    run = s * L - start                               # metres past the band in front
    front = run < ARC
    q = np.where(front, -run, run - 2 * ARC)
    p, n, *_ = frame(np.where(np.abs(q + ARC) < 1e-4, -ARC + 1e-4, q), np.where(front, 0., np.pi))
    x = np.clip(np.minimum(s, 1 - s) * L / .030, 0, 1)
    tall = .0042 + .0062 * np.sin(np.pi * np.clip(s, 0, 1)) ** .6
    wide = .0078 * (.55 + .45 * np.sqrt(1 - (1 - x) ** 2))
    prof = oval(1, 0, 1, 40) if dense else np.array([(-1, 0), (-.72, .74), (0, 1), (.72, .74), (1, 0)])
    if dense:
        prof[:, 1] *= 1 - .26 * np.abs(prof[:, 0]) ** 2
    P = p[:, None] + np.stack([prof[:, 0] * wide[:, None], 0 * prof[:, 0] * wide[:, None], 0 * prof[:, 0] * wide[:, None]], -1) \
        + n[:, None] * (-.0012 + (tall[:, None] + .0012) * prof[:, 1])[..., None]
    out.append(loop_bar("ridge", P, prof * [.0078, .009], dense, 2, ring=False))
    for i, a in enumerate((.98, 1.75, 2.52)):
        for j, g in enumerate((-1, 1)):
            p, n, *_ = frame(.0150, g * a)
            out.append(k.rivet(f"stud_{i}{j}", p, n, k.RIVET_SMALL, sides=60 if dense else 8, rings=20 if dense else None,
                               relief=marks.rivet_relief if dense else None))
            out[-1].group = "rivets"
    return carried(out, "Head")
