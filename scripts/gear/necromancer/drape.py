"""How the long coat moves: a small net of points that hangs from the belt, falls, trails, and is pushed outward by the legs.

The skirt of the coat is two halves, split before and behind. Each half has columns of points from the hip to the hem;
between two points of a column stands one joint. A step, in the model's own space (`Net.step`):
fall and trail, then a few rounds of: keep each length, keep neighbours near one another, and last of all put every point
outside the legs, always to the column's own outward side. So a fast leg can never end up on the wrong side of the cloth.
The game does the same in crates/arena-client/src/worn_gear/drape.rs: the two must stay alike (`tells` writes what it reads).
Space here: glTF's, Y up, the character facing +Z, her left at +X."""
import numpy as np

UP = np.array([0., 1, 0])
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)

CLOTH = .034                                              # the coat keeps this far off her skin: 9 mm of trousers or boot, and room
THIGH = .019                                              # over a thigh, which it lies on, less
HIP = {("thigh", .0), ("thigh", .15)}
KNEE = {("thigh", .0): -.02, ("thigh", .15): -.008, ("thigh", .90): .012, ("calf", .0): .020, ("calf", .14): .012}         # and a bent knee stands out further
SPOTS = [("thigh", "calf", x) for x in (.0, .15, .30, .45, .60, .75, .90)] + [("calf", "foot", x) for x in (.0, .14, .28, .42, .56, .70, .85, 1., 1.2)] + [("foot", "ball", .5), ("foot", "ball", 1.0), ("ball", "ball_leaf", 1.0)]


def legs(kit):
    """The balls each leg is made of, as wide as her flesh there: (bone, next, middle at rest, radius), left then right."""
    r = kit.rest_world()
    V = np.concatenate([kit.mesh(n)[0] for n in ("Trunks", "Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet")])
    out = []
    for s in "lr":
        for a, b, x in SPOTS:
            p, q = r[f"{a}_{s}"][:3, 3], r[f"{b}_{s}"][:3, 3]
            d, at = unit(q - p), p + x * (q - p)
            v = V[(np.abs((V - at) @ d) < .015) & (V[:, 0] * at[0] > 0) & (np.linalg.norm(V - at, axis=1) < .20)]
            v = v - ((v - at) @ d)[:, None] * d
            e, f = unit(np.cross(d, [1., 0, 0])), unit(np.cross(d, np.cross(d, [1., 0, 0])))
            y = np.stack([(v - at) @ e, (v - at) @ f], 1)
            c = (y.max(0) + y.min(0)) / 2
            wide = np.quantile(np.linalg.norm(y - c, axis=1), .98) if (a, x) not in HIP else np.ptp(y, 0).min() / 2       # there the belly and seat are no leg
            c = c[0] * e + c[1] * f
            if a == "thigh" and (a, x) not in HIP:                    # deeper than wide: a ball as wide as deep, but not beyond her outer side
                side = np.sign(at[0])
                c = c - np.array([side, 0, 0]) * max(wide - ((v - at - c)[:, 0] * side).max(), 0)
            out.append((f"{a}_{s}", f"{b}_{s}", at + c, float(wide) + (CLOTH if a != "thigh" else THIGH) + KNEE.get((a, x), 0)))
    return out


def arc(a, b):
    """The shortest turn that takes unit vectors a to b, as matrices."""
    v, c = np.cross(a, b), (a * b).sum(-1)
    k = np.zeros((*c.shape, 3, 3))
    k[..., 0, 1], k[..., 0, 2], k[..., 1, 2] = -v[..., 2], v[..., 1], -v[..., 0]
    k -= np.swapaxes(k, -1, -2)
    return np.eye(3) + k + k @ k / np.maximum(1 + c, 1e-3)[..., None, None]


class Net:
    FALL, DRAG, AIR = 9.81, 2.2, 1.1                     # m/s2; how fast motion dies away, and how much of the wind it takes (1/s)
    ROUNDS, STEP = 6, 1 / 60
    LAG = .35                                            # the part of a change of her own speed it does not follow
    FAST = 6.                                            # nor faster than this (m/s a way)
    RISE = 1.                                            # nor upward faster than this: heavy cloth is lifted, not thrown
    KEEP = .020                                          # a round's pull back to the cut of the coat
    WIDE = 1.10                                          # neighbours part no further than this times their distance at rest

    def __init__(self, kit, points):
        """`points`: (columns, rows + 1, 3) at rest, her left half first from front to back, then the right half the same."""
        self.kit, self.rest = kit, np.asarray(points, float)
        self.nc, self.nr = self.rest.shape[0], self.rest.shape[1] - 1
        seg = np.diff(self.rest, axis=1)
        self.len, self.dir = np.linalg.norm(seg, axis=-1), unit(seg)
        r = kit.rest_world()
        self.spots = legs(kit)
        self.r = np.array([x[3] for x in self.spots])
        self.thigh = np.array([i % len(SPOTS) <= 7 for i in range(len(self.spots))])        # the knee goes with it
        self.home = np.linalg.inv(r["pelvis"])
        mid = np.array([0, 0, -.045])
        out = (self.rest[:, 0] - mid) * [1, 0, 1]
        self.out = unit(out)
        half = self.nc // 2
        self.pairs = [(i, i + 1) for i in range(self.nc - 1) if i != half - 1]
        self.gap = {p: np.linalg.norm(self.rest[p[0]] - self.rest[p[1]], axis=-1) for p in self.pairs}
        self.p = None
        self.fit()

    def fit(self):
        """No ball is wider than the coat's cut leaves room for: at rest it hangs as it was drawn."""
        r = self.kit.rest_world()
        along = unit(np.array([r[b][:3, 3] - r[a][:3, 3] for a, b, *_ in self.spots]))
        for i in range(0, len(along), len(SPOTS)):
            along[i + 7] = along[i]
        q = np.array([x[2] for x in self.spots])
        n, side, length = self.ways(self.out, along, np.eye(3), q, r["pelvis"][:3, 3])
        for k in range(self.nr):
            for x in (.5, 1.):
                d = (self.rest[:, k] * (1 - x) + self.rest[:, k + 1] * x)[:, None] - q[None]
                off, over = (d * n).sum(-1), (d * length).sum(-1)
                across = np.maximum(np.abs((d * side).sum(-1)) - self.BETWEEN, 0)
                room = np.where((off > 0) & (np.abs(over) < .06), np.sqrt(off ** 2 + over ** 2 + across ** 2), 9)
                self.r = np.minimum(self.r, room.min(0) - .001)
        self.spots = [(*s[:3], float(w)) for s, w in zip(self.spots, self.r)]

    SEAM = (.012, .045)                                   # so far (m) the halves part behind at the first rows, but for a leg between
    ASIDE = 3.                                            # how much more to its own half's side than out behind a raised calf sends it

    BEHIND = .06                                          # it is kicked up when it is this far behind her hips, or folded under her in a squat
    OTHER = 5.                                            # how much more the other half's leg sends it aside than out

    def ways(self, out, bone, turn, q, hip):
        """Away from a leg on the column's own side: level from a calf, square to a thigh, so over a raised one; and the other
        two. A calf kicked up behind goes out through the slit there: it sends the cloth to its half's side, not up with it."""
        along = np.einsum("ci,qi->cq", out, bone)
        n = out[:, None] + np.maximum(along, 0)[..., None] * UP
        n = unit(n - (n * bone).sum(-1, keepdims=True) * bone * (1 - np.clip((-along - .5) / .4, 0, 1))[..., None])      # behind a thigh that points away: level
        left, back = unit(turn[:, 0] * [1, 0, 1]), unit(-turn[:, 2] * [1, 0, 1])
        x = np.clip((bone @ back - .3) / .5, 0, 1) * np.clip(((q - hip) @ back - self.BEHIND) / .10, 0, 1)      # in a squat the calves are under her
        half = np.where(np.arange(self.nc) < self.nc // 2, 1, -1)[:, None] * left
        n = np.where(self.thigh[:, None], n, unit(out[:, None] + self.ASIDE * x[None, :, None] * np.maximum(out @ back, 0)[:, None, None] * half[:, None]))
        # the other half's leg sends it to its own side: a thigh raised there would lift it over the knee
        other = (np.arange(self.nc) < self.nc // 2)[:, None] != (np.arange(len(self.spots)) < len(self.spots) // 2)
        other &= ((out @ back) < 0)[:, None]
        m = out[:, None] + self.OTHER * half[:, None]
        n = np.where(other[..., None], unit(m - (m * bone).sum(-1, keepdims=True) * bone), n)
        side = unit(np.cross(n, bone))
        return n, side, np.cross(side, n)

    def step(self, W, dt, going=(0, 0, 0)):
        """One moment on: `W` the bones' world matrices, `going` her speed over the ground in her own space."""
        R = W["pelvis"] @ self.home
        fix = self.rest[:, 0] @ R[:3, :3].T + R[:3, 3]
        out = unit(self.out @ R[:3, :3].T * [1, 0, 1])
        self.turn, self.hip = R[:3, :3], W["pelvis"][:3, 3]
        # the cut: as at rest, but hanging straight down however the hips lean
        yaw = arc(unit(R[:3, :3] @ UP)[None], UP[None])[0] @ R[:3, :3]
        cut = self.dir @ yaw.T
        at = self.kit.rest_world()
        q, r = np.array([(W[a] @ np.linalg.inv(at[a]) @ np.r_[c, 1])[:3] for a, _, c, _ in self.spots]), self.r
        self.floor = min(q[:, 1].min(), .05) - .03                             # what she stands on, or lower: some clips sink her
        self.bone = unit(np.array([W[b][:3, 3] - W[a][:3, 3] for a, b, *_ in self.spots]))
        for i in range(0, len(self.spots), len(SPOTS)):
            self.bone[i + 7] = self.bone[i]
        if self.p is None:
            self.p = np.concatenate([fix[:, None], fix[:, None] + np.cumsum(cut * self.len[..., None], 1)], 1)
            self.v = np.zeros_like(self.p)
            self.q, self.went = q, np.asarray(going, float)
            for _ in range(40):
                self.settle(fix, out, cut, q, r)
        n = max(int(np.ceil(dt / self.STEP - 1e-6)), 1)
        h, q0, fix0 = dt / n, self.q, self.p[:, 0].copy()
        wind = -np.asarray(going, float)
        self.v -= self.LAG * (np.asarray(going, float) - self.went)
        self.went = -wind
        for i in range(n):
            x = (i + 1) / n
            old = self.p.copy()
            self.v += h * (-self.FALL * UP + self.AIR * wind)
            self.v *= np.exp(-self.DRAG * h)
            self.p = self.p + self.v * h
            for _ in range(self.ROUNDS):
                self.settle(fix0 + x * (fix - fix0), out, cut, q0 + x * (q - q0), r)
            self.v = np.clip((self.p - old) / h, -self.FAST, [self.FAST, self.RISE, self.FAST])
        self.q = q

    def settle(self, fix, out, cut, q, r):
        p = self.p
        p[:, 0] = fix
        for k in range(self.nr):                          # the cut, and each length from the top down
            want = p[:, k] + cut[:, k] * self.len[:, k:k + 1]
            p[:, k + 1] += (want - p[:, k + 1]) * self.KEEP
        for a, b in self.pairs:
            d = p[b, 1:] - p[a, 1:]
            n = np.linalg.norm(d, axis=-1)
            much = np.maximum(n - self.gap[a, b][1:] * self.WIDE, 0) / np.maximum(n, 1e-6) * .5
            p[a, 1:] += d * much[:, None]
            p[b, 1:] -= d * much[:, None]
        a, b = self.nc // 2 - 1, self.nc - 1
        for k, most in enumerate(self.SEAM):
            d = p[b, k + 1] - p[a, k + 1]
            n = np.linalg.norm(d)
            much = max(n - most, 0) / max(n, 1e-6) * .5
            p[a, k + 1] += d * much
            p[b, k + 1] -= d * much
        for k in range(self.nr):
            p[:, k + 1] = p[:, k] + unit(p[:, k + 1] - p[:, k]) * self.len[:, k:k + 1]
        self.clear(out, q, r)
        p[:, 1:, 1] = np.clip(p[:, 1:, 1], self.floor, p[:, 0, 1].max())                  # nor does it lie higher than it hangs from

    BETWEEN = .120                                        # a column answers for the cloth this far (m) to either side of it

    def clear(self, out, q, r):
        p = self.p
        n, side, length = self.ways(out, self.bone, self.turn, q, self.hip)
        for k in range(self.nr):
            for x in (.5, 1.):
                for some in (self.thigh, ~self.thigh):                      # the thigh first: what it lifts, the calf may miss
                    d = (p[:, k] * (1 - x) + p[:, k + 1] * x)[:, None] - q[None]
                    over, across = (d * length).sum(-1), np.maximum(np.abs((d * side).sum(-1)) - self.BETWEEN, 0)
                    room = r ** 2 - over ** 2 - across ** 2
                    push = np.where((room > 0) & some, np.sqrt(np.maximum(room, 0)) - (d * n).sum(-1), 0)
                    i, c = push.argmax(1), np.arange(self.nc)
                    push = np.maximum(push[c, i], 0)[:, None] * n[c, i]
                    if x == 1.:
                        p[:, k + 1] += push
                    elif k == 0:
                        p[:, 1] += push * 2
                    else:
                        p[:, k] += push
                        p[:, k + 1] += push

    def joints(self):
        """Rest-to-now matrix of every joint, by column and row."""
        now = unit(np.diff(self.p, axis=1))
        A = arc(self.dir @ self.turn.T, now) @ self.turn
        M = np.tile(np.eye(4), (self.nc, self.nr, 1, 1))
        M[..., :3, :3] = A
        M[..., :3, 3] = self.p[:, :-1] - np.einsum("crij,crj->cri", A, self.rest[:, :-1])
        return M

    def names(self):
        return [f"sway_{c}_{k}" for c in range(self.nc) for k in range(self.nr)]

    def followers(self):
        """The skirt's joints, for export.py."""
        return [dict(name=n, sway=[i // self.nr, i % self.nr], pivot=self.rest[i // self.nr, i % self.nr].tolist()) for i, n in enumerate(self.names())]

    def tells(self):
        """What the piece's file says of it (`Drape` in drape.rs)."""
        from export import quat
        r = self.kit.rest_world()
        balls = [dict(bone=a, at=(np.linalg.inv(r[a]) @ np.r_[c, 1])[:3].round(5).tolist(), radius=round(w, 5), square=bool(t),
                      along=[a, b] if not (t and a.startswith("calf")) else [a.replace("calf", "thigh"), a])
                 for (a, b, c, w), t in zip(self.spots, self.thigh)]
        return dict(points=self.rest.round(5).tolist(), balls=balls, seam=list(self.SEAM), turn=quat(r["pelvis"][:3, :3]).tolist(), at=r["pelvis"][:3, 3].tolist())


SPEED = {"Run_Forward": (0, 0, 6.), "Run_Backward": (0, 0, -3.), "Run_Left": (6., 0, 0), "Run_Right": (-6., 0, 0),
         "Move_Forward": (0, 0, 6.), "Move_Backward": (0, 0, -3.), "Strafe_Left": (6., 0, 0), "Strafe_Right": (-6., 0, 0)}
_lives = {}


def going(clip):
    """How fast she goes over the ground in a clip that runs, in her own space."""
    return next((v for n, v in SPEED.items() if (clip or "").endswith(n)), (0, 0, 0))


def moment(kit, points, clip, time, fps=60):
    """The net's joints at a moment of a clip (or at rest): it is stepped there from the clip's start, a loop once through first."""
    if clip is None:
        n = Net(kit, points)
        n.step(kit.rest_world(), 1 / fps)
        return dict(zip(n.names(), n.joints().reshape(-1, 4, 4)))
    if (kit.id, clip) not in _lives:
        n, L, out = Net(kit, points), kit.clips[clip][1], []
        for loop in range(2 if going(clip) != (0, 0, 0) else 1):
            out = []
            for i in range(int(round(L * fps)) + 1):
                n.step(kit.world(kit.local(clip, min(i / fps, L))), 1 / fps, going(clip))
                out.append(n.joints().reshape(-1, 4, 4))
        _lives[kit.id, clip] = n.names(), out
    names, out = _lives[kit.id, clip]
    return dict(zip(names, out[min(int(round(time * fps)), len(out) - 1)]))


def at(kit, points, L, clip=None, time=0.):
    """The net's joints in pose `L`: at a moment of a clip, or, for a pose of no clip, as it hangs there once it is still."""
    if clip is not None:
        return moment(kit, points, clip, time)
    n = Net(kit, points)
    for _ in range(20):
        n.step(kit.world(L), 1 / 60)
    return dict(zip(n.names(), n.joints().reshape(-1, 4, 4)))
