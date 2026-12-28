"""Fits how far the shoulder plates turn with the arm, and where the lower ones turn, over every clip (follow.json).

    python nightblade/fit_follow.py WORK_ROOT [--fit] [--fps 6]        (numpy, scipy)

Measures as the gate does, for the layers at the shoulders only and all moments at once: a point that a layer covers at rest,
and how far it stands out past that layer later. It leaves out the gate's question whether the point is then seen, so it finds
somewhat more. Prints the depth for each pair of parts; --fit looks for better shares and a better pivot of the lower plates
and prints them. It holds the plates where follow.json now has them while she stands: that look is approved."""
import argparse
import json
import os
import sys

import numpy as np
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..")]
from kitpose import G2B, Kit

PIECES = ("undershirt", "jacket", "mantle")
B = G2B[:3, :3]
ASIDE = .035                                         # what slid farther along its cover came out from under it
PLATES, HOLD = 3., 1.                                # what a plate through a plate costs beside cloth; a mm² of shift while standing


def cast(o, d, v, t, far):
    """The first of the triangles facing away from each ray's start that it meets, so a plate's outer face and not its inner
    wall: which (or -1) and how far."""
    A = v[t[:, 0]]; e1, e2 = v[t[:, 1]] - A, v[t[:, 2]] - A
    hit, dist = np.full(len(o), -1), np.full(len(o), far)
    for r in range(len(o)):
        h = np.cross(d[r], e2); q = (e1 * h).sum(1); ok = q < -1e-16; q = np.where(ok, q, 1)
        w = o[r] - A; u = (w * h).sum(1) / q; x = np.cross(w, e1); y = x @ d[r] / q; z = (e2 * x).sum(1) / q
        j = np.flatnonzero(ok & (u >= 0) & (y >= 0) & (u + y <= 1) & (z > 0) & (z < far))
        if len(j):
            hit[r] = j[z[j].argmin()]; dist[r] = z[hit[r]]
    return hit, dist


def turns(v):
    """Rotation matrices of rotation vectors (n, 3)."""
    h = np.linalg.norm(v, axis=1); a = v / np.maximum(h, 1e-9)[:, None]
    K = np.zeros((len(v), 3, 3))
    K[:, 0, 1], K[:, 0, 2], K[:, 1, 0], K[:, 1, 2], K[:, 2, 0], K[:, 2, 1] = -a[:, 2], a[:, 1], a[:, 2], -a[:, 0], -a[:, 1], a[:, 0]
    return np.eye(3) + np.sin(h)[:, None, None] * K + (1 - np.cos(h))[:, None, None] * K @ K


class Fit:
    def __init__(self, root, fps):
        self.kit = kit = Kit("human-female")
        self.follow = json.load(open(os.path.join(HERE, "follow.json")))["joints"]
        self.low = {p: dict(np.load(f"{root}/{p}/low.npz")) for p in PIECES}
        self.when = [(None, 0.)] + [(c, t) for c in kit.clips for t in kit.frames(c, fps)]
        names = sorted({str(j) for d in self.low.values() for j in d["joints"]} - {f["name"] for f in self.follow})
        self.M = {n: [] for n in names}
        self.up, self.sw = {s: [] for s in "lr"}, {s: [] for s in "lr"}
        rest = kit.rest_world()
        for c, t in self.when:
            L = kit.local(c, t); w = kit.world(L)
            for n in names:
                self.M[n].append(w[n] @ kit.bind[n])
            for s in "lr":
                up = kit.nodes[kit.above[kit.at[f"upperarm_{s}"]]]["name"]
                self.up[s].append(w[up] @ np.linalg.inv(rest[up])); self.sw[s].append(kit.swung(L, f"upperarm_{s}"))
        self.M = {n: np.array(m)[:, :3] for n, m in self.M.items()}
        self.up, self.sw = {s: np.array(m) for s, m in self.up.items()}, {s: np.array(m) for s, m in self.sw.items()}
        # points, parts
        V, T, P, base, self.part = [], [], [], 0, []
        self.start = {}
        for p in PIECES:
            d = self.low[p]; f = d["f"]
            shown = ~np.isin(d["under"], {"undershirt": [1, 2, 3], "jacket": [1]}.get(p, []))
            f = f[shown]
            t = np.concatenate([f[:, :3], f[f[:, 2] != f[:, 3]][:, [0, 2, 3]]])
            V.append(d["v"]); T.append(t + base); self.start[p] = base; base += len(d["v"])
            self.part += [f"{str(n)}" for n in d["names"][d["part"]]]
        self.v, self.t, self.part = np.concatenate(V), np.concatenate(T), np.array(self.part)
        self.joints = sorted({str(j) for d in self.low.values() for j in d["joints"]})
        self.w = np.zeros((len(self.v), len(self.joints)))
        for p in PIECES:
            d = self.low[p]; c = d["carry"] / d["carry"].sum(1, keepdims=True)
            for i, j in enumerate(d["joints"]):
                self.w[self.start[p]:self.start[p] + len(c), self.joints.index(str(j))] = c[:, i]
        self.links()

    def links(self):
        v, t = self.v, self.t
        fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
        vn = np.zeros_like(v)
        for i in range(3):
            np.add.at(vn, t[:, i], fn)
        vn /= np.maximum(np.linalg.norm(vn, axis=1), 1e-12)[:, None]
        used = np.unique(t)
        used = used[(v[used, 2] > 1.26) & (np.abs(v[used, 0]) < .34)]
        side = np.array([p.startswith("guard") for p in self.part]); hood = np.array([p.startswith("hood") for p in self.part]); shirt = np.arange(len(v)) < self.start["jacket"]
        top = np.array([p.startswith(("guard_top", "guard_stud")) for p in self.part])
        kind = np.where(top, 3, np.where(side, 2, np.where(shirt, 0, 1)))   # shirt, jacket, lower plates, upper plates
        tk = kind[t[:, 0]]
        out = []
        for a, b in ((0, 2), (0, 3), (1, 2), (1, 3), (2, 3)):
            i = used[kind[used] == a]; f = t[tk == b]
            h, d = cast(v[i] + vn[i] * 1e-5, vn[i], v, f, .040)
            ok = h >= 0
            c = f[h[ok]]; p = v[i[ok]] + vn[i[ok]] * d[ok, None]
            m = np.stack([np.linalg.lstsq(np.r_[v[x].T, np.ones((1, 3))], np.r_[q, 1], rcond=None)[0] for x, q in zip(c, p)]) if ok.any() else np.zeros((0, 3))
            out.append((i[ok], c, m))
        self.i, self.c, self.m = (np.concatenate(x) for x in zip(*out))
        clean = lambda n: n.replace("_bind", "").removesuffix("_r").removesuffix("_l")
        self.pair = np.array([f"{clean(self.part[a])} > {clean(self.part[b])}" for a, b in zip(self.i, self.c[:, 0])])

    def follower(self, f, gains):
        s = f["bone"][-1]
        sw = self.sw[s]
        g = np.where(sw >= 0, gains[:3], gains[3:6])
        if f.get("whole"):
            a, b = f["whole"]
            x = np.clip((np.degrees(np.linalg.norm(sw, axis=1)) - a) / (b - a), 0, 1)[:, None]
            g = g + (np.maximum(g, 1) - g) * x * x * (3 - 2 * x)
        R = turns(sw * g); p = np.array(f["pivot"])
        T = np.tile(np.eye(4), (len(sw), 1, 1)); T[:, :3, :3] = R; T[:, :3, 3] = p - R @ p
        return (self.up[s] @ T)[:, :3]

    def matrices(self, gains=None):
        M = dict(self.M)
        for f in self.follow:
            M[f["name"]] = self.follower(f, np.array((gains or {}).get(f["name"], f["gains"]), float))
        return M

    def out(self, M, w=None, v=None):
        """(moments, links): how far each point stands out past its cover, 0 where it slid aside."""
        w, v = self.w if w is None else w, self.v if v is None else v
        need = np.unique(np.r_[self.i, self.c.ravel()]); at = np.full(len(v), -1); at[need] = np.arange(len(need))
        h = np.c_[v[need] @ B, np.ones(len(need))]
        P = np.zeros((len(self.when), len(need), 3))
        for j, n in enumerate(self.joints):
            k = np.flatnonzero(w[need, j] > 0)
            if len(k):
                P[:, k] += (h[k] @ M[n].transpose(0, 2, 1)) * w[need[k], j][None, :, None]
        q = P[:, at[self.c]]; x = P[:, at[self.i]]
        over = (q * self.m[None, ..., None]).sum(2)
        n = np.cross(q[:, :, 1] - q[:, :, 0], q[:, :, 2] - q[:, :, 0]); n /= np.maximum(np.linalg.norm(n, axis=-1), 1e-12)[..., None]
        o = ((x - over) * n).sum(-1)
        aside = np.linalg.norm(x - over - o[..., None] * n, axis=-1)
        return np.where((o > .001) & (aside < ASIDE), o, 0)

    def ridden(self, M):
        """(moments, points): how far the left lower plate stands above the upper one's face, anywhere, also where it lay
        free of it at rest. The right one is its mirror image."""
        if not hasattr(self, "face"):
            import mantle
            u, v = [x.ravel() for x in np.meshgrid(np.linspace(-1.2, 1.2, 60) * mantle.R, np.linspace(-.01, .125, 50))]
            q, up = [mantle.cap().at(u, v, mantle.top(u, v) + h).reshape(-1, 3) for h in (0, .001)]
            near, inside = mantle._faces()["top"]
            keep = inside[near.query(q)[1]] > .004
            self.face = cKDTree(q[keep]), q[keep], (up - q)[keep] / .001
            self.free = np.flatnonzero(self.part == "guard_low")
            t = self.t[np.isin(self.t[:, 0], self.free)]
            n = np.cross(self.v[t[:, 1]] - self.v[t[:, 0]], self.v[t[:, 2]] - self.v[t[:, 0]])
            mid = self.v[self.free].mean(0) - [.06, 0, .06]
            self.free = np.unique(t[(n * (self.v[t].mean(1) - mid)).sum(1) > 0])
        tree, q, up = self.face
        p = self.v[self.free]; h = np.c_[p @ B, np.ones(len(p))]
        full = lambda m: np.concatenate([m, np.tile([[[0, 0, 0, 1.]]], (len(m), 1, 1))], 1)
        rel = (np.linalg.inv(full(M["guard_top_l"])) @ full(M["guard_low_l"]))[:, :3]
        w = self.w[self.free, self.joints.index("guard_low_l")][None, :, None]
        x = ((h @ rel.transpose(0, 2, 1)) * w + (p @ B) * (1 - w)) @ B.T
        d, i = tree.query(x.reshape(-1, 3), distance_upper_bound=.030)
        ok = np.isfinite(d); o = np.zeros(len(d)); y = x.reshape(-1, 3)[ok] - q[i[ok]]
        o[ok] = np.clip((y * up[i[ok]]).sum(1), 0, None) * (np.abs((y * up[i[ok]]).sum(1)) > .8 * d[ok])
        return o.reshape(x.shape[:2])

    def tell(self, o):
        for p in sorted(set(self.pair), key=lambda p: -o[:, self.pair == p].sum()):
            x = o[:, self.pair == p]
            if x.max() > .003:
                a, b = np.unravel_index(x.argmax(), x.shape); k = np.flatnonzero(self.pair == p)[b]
                print(f"{p:32} {x.max() * 1000:5.1f} mm  over 6 mm: {(x > .006).sum() / len(self.when):6.2f} points a moment, {(x > .006).any(1).mean() * 100:3.0f}% of moments  {self.when[a][0]} {self.when[a][1]:.2f} {np.round(self.v[self.i[k]], 3)}")

    def cost(self, o):
        return (np.clip(o - .003, 0, .020) ** 2).sum() / len(self.when) * 1e6


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("--fit", action="store_true"); ap.add_argument("--fps", type=float, default=6)
    a = ap.parse_args()
    f = Fit(a.root, a.fps)
    print(len(f.when), "moments,", len(f.i), "points")
    o = f.out(f.matrices()); print("cost", round(f.cost(o), 1)); f.tell(o)
    o = f.ridden(f.matrices()); m = np.unravel_index(o.argmax(), o.shape)[0]
    print(f"lower plate over the upper: cost {f.cost(o + .002):.1f}, {o.max() * 1000:.1f} mm in {f.when[m][0]} {f.when[m][1]:.2f}, over 3 mm in {(o > .003).any(1).mean() * 100:.0f}% of moments")
    if a.fit:
        from scipy.optimize import minimize
        flip = lambda g: [g[0], g[4], g[5], g[3], g[1], g[2]]                      # the other side's
        by = {j["name"]: j for j in f.follow}
        heavy = np.where(np.char.startswith(f.pair.astype(str), "guard_low > guard_top"), PLATES, 1.)
        stands = [m for m, (c, t) in enumerate(f.when) if c in ("stances/Dagger_Away", "stances/Dagger_Out", "stances/Dagger_Ready") and not 4.7 < t < 6 and t < 12.5]
        own = {n: np.c_[f.v[np.flatnonzero(f.w[:, f.joints.index(n)] > .99)[::7]] @ B, np.ones(len(np.flatnonzero(f.w[:, f.joints.index(n)] > .99)[::7]))] for n in ("guard_top_l", "guard_low_l")}
        stood = {n: h @ f.follower(by[n], np.array(by[n]["gains"], float))[stands].transpose(0, 2, 1) for n, h in own.items()}

        def joints(x):
            """x: the left lower plate's pivot and shares, the left upper plate's shares."""
            out = {}
            for s, m in (("l", 1), ("r", -1)):
                g = (lambda g: list(g)) if s == "l" else flip
                out[f"guard_top_{s}"] = {**by[f"guard_top_{s}"], "gains": g(x[9:])}
                out[f"guard_low_{s}"] = {**by[f"guard_low_{s}"], "gains": g(x[3:9]), "pivot": [m * x[0], x[1], x[2]]}
            return out

        def cost(x):
            M = {**f.M, **{n: f.follower(j, np.array(j["gains"], float)) for n, j in joints(x).items()}}
            shift = sum(((own[n] @ M[n][stands].transpose(0, 2, 1) - stood[n]) ** 2).sum(-1).mean() for n in own) * 1e6
            return f.cost(f.out(M) * heavy) + f.cost(f.ridden(M) + .002) + HOLD * shift
        x0 = np.r_[by["guard_low_l"]["pivot"], by["guard_low_l"]["gains"], by["guard_top_l"]["gains"]]
        r = minimize(cost, x0, method="Powell", options=dict(maxiter=3, xtol=.02, ftol=.005), bounds=[(.10, .24), (1.36, 1.46), (-.07, .03)] + [(0, 1.3)] * 12)
        print("fitted", round(r.fun, 1))
        for j in joints(r.x).values():
            print(json.dumps({k: np.round(v, 3).tolist() if k in ("gains", "pivot") else v for k, v in j.items()}))
