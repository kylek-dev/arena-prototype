"""Fits how far the shoulder plates turn with the arm, and how the cloth beside them gives, over every clip (follow.json).

    python nightblade/fit_follow.py WORK_ROOT [--fit] [--fps 6]        (numpy, scipy)

Measures as the gate does, for the layers at the shoulders only and all moments at once: a point that a layer covers at rest,
and how far it stands out past that layer later. It leaves out the gate's question whether the point is then seen, so it finds
somewhat more. Prints the depth for each pair of parts; --fit looks for better shares and prints them."""
import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..")]
from kitpose import G2B, Kit

PIECES = ("undershirt", "jacket", "mantle")
B = G2B[:3, :3]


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
        kind = np.where(side, 2, np.where(shirt, 0, 1))                 # the file it is in
        tk = kind[t[:, 0]]
        out = []
        for a, b in ((0, 1), (0, 2), (1, 2), (2, 1), (2, 0), (1, 0)):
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
        return np.where((o > .001) & (aside < .015), o, 0)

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
    if a.fit:
        from scipy.optimize import minimize
        flip = lambda g: [g[0], g[4], g[5], g[3], g[1], g[2]]                      # the other side's
        shares = lambda x: {"guard_top_l": x[:6], "guard_top_r": flip(x[:6]), "guard_low_l": x[6:], "guard_low_r": flip(x[6:])}
        x0 = np.r_[f.follow[0]["gains"], f.follow[1]["gains"]]
        cost = lambda x: f.cost(f.out(f.matrices(shares(x)))) + 20 * ((x - x0) ** 2).sum()
        r = minimize(cost, x0, method="Powell", options=dict(maxiter=2, xtol=.03, ftol=.01), bounds=[(0, 1.2)] * 12)
        print("fitted", round(r.fun, 1), {n: np.round(g, 2).tolist() for n, g in shares(r.x).items()})
