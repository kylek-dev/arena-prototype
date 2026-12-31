"""The gloves: the hand's own skin pushed outward and thinned to fewer triangles, brown leather with seams along the
fingers and creases at the joints, and a small rimmed steel plate on the back of the hand. Made left, mirrored."""
import copy
import heapq

from common import *

HIDES = {"body": ["Body_Hands"]}                      # wholly inside the gloves
FINGERS = ("thumb", "index", "middle", "ring", "pinky")


def cut(s, up):
    """A Shell cut off straight where `up(p)` (of the skin) falls below nothing."""
    z = up(s.skin)
    A = {q: [x for x in getattr(s, q)] for q in ("v", "w", "skin", "n")}
    made, T, U = {}, [], []

    def between(a, b):
        key = (min(a, b), max(a, b))
        x = z[a] / (z[a] - z[b])
        if key not in made:
            made[key] = len(A["v"])
            for q in A.values():
                q.append(q[a] * (1 - x) + q[b] * x)
        return made[key], x
    for t, u in zip(s.t.tolist(), s.uv):
        P, Q = [], []
        for i in range(3):
            a, b = t[i], t[(i + 1) % 3]
            if z[a] > 0:
                P.append(a); Q.append(u[i])
            if (z[a] > 0) != (z[b] > 0):
                m, x = between(a, b)
                P.append(m); Q.append(u[i] * (1 - x) + u[(i + 1) % 3] * x)
        for i in range(1, len(P) - 1):
            T.append([P[0], P[i], P[i + 1]]); U.append([Q[0], Q[i], Q[i + 1]])
    o = copy.copy(s)
    used, inv = np.unique(np.array(T), return_inverse=True)
    o.t, o.uv = inv.reshape(-1, 3), np.array(U)
    for q, x in A.items():
        setattr(o, q, np.array(x)[used])
    o.n /= np.linalg.norm(o.n, axis=1)[:, None]
    return o


def thinned(s, target):
    """A Shell with about `target` triangles: points are merged into a neighbour where the surface is flattest and both
    ride the same joints, so every point left keeps its own weights and texture place. Open edges and texture seams stay."""
    n = len(s.v)
    T, U = s.t.copy(), s.uv.copy()
    live = np.ones(len(T), bool)
    fan = [set() for _ in range(n)]
    for i, t in enumerate(T.tolist()):
        for x in t:
            fan[x].add(i)
    lock = np.zeros(n, bool)
    for r in s.rims():
        lock[r] = True
    place = {}
    for t, u in zip(T.tolist(), np.round(U * 8192).astype(int).tolist()):
        for x, q in zip(t, u):
            place.setdefault(x, set()).add(tuple(q))
    for x, q in place.items():
        lock[x] |= len(q) > 1
    V = s.v
    c = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    N = c / np.maximum(np.linalg.norm(c, axis=1), 1e-15)[:, None]
    pl = np.c_[N, -(N * V[T[:, 0]]).sum(1)]
    K = np.zeros((n, 4, 4))
    for i in range(3):
        np.add.at(K, T[:, i], pl[:, :, None] * pl[:, None])
    near = lambda x: {y for i in fan[x] for y in T[i].tolist()} - {x}

    def cost(a, b):
        q = np.r_[V[b], 1]
        return float(q @ (K[a] + K[b]) @ q + 3e-7 * ((s.w[a] - s.w[b]) ** 2).sum() + 2e-3 * ((V[a] - V[b]) ** 2).sum())
    heap = [(cost(a, b), a, b, 0) for a in range(n) if not lock[a] for b in near(a)]
    heapq.heapify(heap)
    age, left = np.zeros(n, int), len(T)
    while left > target and heap:
        _, a, b, g = heapq.heappop(heap)
        if g != age[a] or not fan[a] or not fan[b]:
            continue
        both = fan[a] & fan[b]
        if len(both) != 2 or len(near(a) & near(b)) != 2:
            continue
        rest = fan[a] - both
        ok = True
        for i in rest:
            q = T[i]
            p0 = V[q]
            p1 = np.where((q == a)[:, None], V[b], p0)
            n0, n1 = np.cross(p0[1] - p0[0], p0[2] - p0[0]), np.cross(p1[1] - p1[0], p1[2] - p1[0])
            l1 = np.linalg.norm(n1)
            e = max(((p1 - np.roll(p1, 1, 0)) ** 2).sum(1))
            if n0 @ n1 < .55 * np.linalg.norm(n0) * l1 or l1 < .12 * e:
                ok = False
                break
        if not ok:
            continue
        i = next(iter(both))
        uv = U[i][T[i] == b][0]                       # `a` is on no seam: b has one place as seen from its fan
        for i in rest:
            U[i][T[i] == a] = uv
            T[i][T[i] == a] = b
            fan[b].add(i)
        for i in both:
            live[i] = False
            for x in T[i].tolist():
                fan[x].discard(i)
        fan[a] = set()
        K[b] += K[a]
        left -= 2
        for x in {b} | near(b):
            age[x] += 1
            if not lock[x]:
                for y in near(x):
                    heapq.heappush(heap, (cost(x, y), x, y, age[x]))
    o = copy.copy(s)
    used, inv = np.unique(T[live], return_inverse=True)
    o.t, o.uv = inv.reshape(-1, 3), U[live]
    o.v, o.w, o.skin, o.n = s.v[used], s.w[used], s.skin[used], s.n[used]
    return o


def worked(b, h, d):
    """The glove leather's dense face."""
    bones = [[b.rest[f"{f}_0{i}{'_leaf' if i == 4 else ''}_l"] for i in (1, 2, 3, 4)] for f in FINGERS]

    def relief(p, n):
        far, x_, mark, crease = np.full(len(p), 9.), np.zeros(len(p)), np.zeros(len(p)), np.zeros(len(p))
        for f, j in zip(FINGERS, bones):
            for i in range(3):
                a, e = j[i], j[i + 1]
                L = np.linalg.norm(e - a)
                k_ = (e - a) / L
                x = (p - a) @ k_
                r = np.linalg.norm(p - a - np.clip(x, 0, L * (1.6 if i == 2 else 1))[:, None] * k_, axis=1)
                new = r < far
                up = np.array([1., 0, 0]) if f != "thumb" else np.array([.55, .8, 0])
                up = up - (up @ k_) * k_
                up /= np.linalg.norm(up)
                y = n @ up
                begins = smooth(x, .010, .018) if i == 0 else 1.
                side = np.exp(-(y * .0085 / .0008) ** 2) * begins * (r < .017)
                holes = side * (.55 + .45 * np.cos(2 * np.pi * x / .0052))
                c = 0
                for z, big in ((0, 1. if i else .55), (L, 1. if i < 2 else 0)):
                    for o in (-.0032, 0, .0034):
                        w = .0010 * k.noise(p, .007, 71)
                        c = c + big * (.75 if o else 1) * np.exp(-((x - z - o + w) / .00075) ** 2) * (r < .020) * (.45 + .55 * np.clip(-y, 0, 1) + .35 * np.clip(y, 0, 1))
                far = np.where(new, r, far)
                mark, crease, x_ = np.where(new, holes, mark), np.where(new, c, crease), np.where(new, side, x_)
        z = (p - h) @ d
        y = k.fbm(p, .024, 72, 2)
        wrist = np.sin(z / .0052 + 5 * y) * np.exp(-((z + .002) / .020) ** 2)
        h_ = .0006 * k.fbm(p, .013, 31, 3) - .0006 * x_ - .0005 * mark - .00065 * np.clip(crease, 0, 1.2) + .0006 * wrist
        return h_, dict(pull=np.clip(.6 * x_ + .8 * crease + .4 * smooth(-wrist, .3, 1), 0, 1), hole=.6 * mark, edge=.45 * smooth(wrist, .4, 1))
    return relief


def shell(b):
    e, h = b.rest["lowerarm_l"], b.rest["hand_l"]
    d = (h - e) / np.linalg.norm(h - e)
    keep = lambda p: (p[:, 0] > 0) & (((p - h) @ d) > -.095)
    s = Shell(b, ["Body_Forearms", "Body_Hands"], keep, lambda p: .0030 + .0012 * smooth(-((p - h) @ d), -.02, .03), ease=1)
    return cut(s, lambda p: (p - h) @ d + .055), h, d


def under(b):
    """The point of the skin every point of the finished leather was made from, in the file's order; a plate's points are
    not a number (carry_over.py, refit_gloves.py)."""
    s = thinned(shell(b)[0], 1740)
    s.v = s.skin
    q = s.part("glove", k.BROWN, tuck=0)
    left = np.full((sum(len(p.v) for p in parts(False, b)) // 2, 3), np.nan)
    left[:len(q.v)] = q.v
    return np.concatenate([left, left * [-1, 1, 1]])


def parts(dense, b):
    s, h, d = shell(b)
    out = [s.dense("glove", k.BROWN, worked(b, h, d), levels=3) if dense else thinned(s, 1740).part("glove", k.BROWN)]
    c = b.cloud(["Body_Hands", "Body_Forearms"], lambda p: (p[:, 0] > 0) & (p[:, 2] > .87))
    m = b.rest["middle_01_l"]
    w = Wrap(c, [h - d * .03, m], hull=True, soft=(.008, .12))
    plate = w.sheet(lambda s, t: w.len * (.20 + .60 * s + .03 * np.cos((2 * t - 1) * 1.5) * (2 * s - 1)), lambda s, t: 1.70 + (2 * t - 1) * (.74 + .14 * s),
                    lambda s, t: .0080 + .0020 * np.cos((2 * t - 1) * 1.4) + .003 * smooth(s, .75, 1))
    steel = armor("hand_plate", plate, 4, 6, dense, 41, 4)
    if not dense:                                     # its inside follows the face row by row
        steel[0] = k.plate("hand_plate", plate, lin(4), lin(6))
    steel += studs("stud", plate, [(.25, .31), (.25, .69)], dense, sides=7)
    out += carried([k.outward(p) for p in steel], "hand_l")
    return out + mirrored(out)
