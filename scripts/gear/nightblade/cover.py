"""Marks the cloth that another piece hides through every clip, so it need not be drawn and cannot come through it.

    blender -b --factory-startup -P nightblade/cover.py -- WORK_ROOT [--fps 12]

A face counts as hidden in a moment when no ray out of it gets past the piece over it, the body and its own piece, or when it
stands less than POKE outside that piece: there it came through, and what should be seen is the piece. Faces hidden in every
moment get the number the outer piece's HIDES names (`covered` in bodywrap.py), written into WORK_ROOT/<piece>/low.npz. Run it
after make_set.py; the numbers do not touch the texture layout."""
import argparse
import json
import os
import sys

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..")]
from kitpose import G2B, Kit

# what lies under what: piece, its part, the outer piece, the number
PAIRS = [("undershirt", "shirt", "jacket", 1), ("undershirt", "shirt", "mantle", 3), ("jacket", "jacket", "mantle", 1), ("jacket", "armhole", "mantle", 1)]
SKIN = ["Body_Neck", "Body_Chest", "Body_Shoulders", "Body_UpperArms", "Body_Abdomen", "Body_Head", "Body_Forearms"]
POKE, NEAR = .030, .070
_t = np.arange(16) + .5                                              # directions over a half sphere, none along the surface
_z, _a = 1 - .85 * _t / 16, 2.39996 * _t
RAYS = np.c_[np.sqrt(1 - _z ** 2) * np.cos(_a), np.sqrt(1 - _z ** 2) * np.sin(_a), _z]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("--fps", type=float, default=12)
    a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
    kit = Kit("human-female")
    follow = json.load(open(os.path.join(HERE, "follow.json")))["joints"]
    low = {p: dict(np.load(f"{a.root}/{p}/low.npz")) for p in {q for x in PAIRS for q in (x[0], x[2])}}
    tri = lambda f: np.concatenate([f[:, :3], f[f[:, 2] != f[:, 3]][:, [0, 2, 3]]])
    skin = {r: kit.mesh(r)[1] for r in SKIN}

    def pose(M):
        out = {}
        for p, d in low.items():
            A = np.stack([M[str(n)] for n in d["joints"]])[:, :3]
            w = d["carry"] / d["carry"].sum(1, keepdims=True)
            out[p] = np.einsum("vk,kij,vj->vi", w, A, np.c_[d["v"] @ G2B[:3, :3], np.ones(len(d["v"]))]) @ G2B[:3, :3].T
        return out | {r: kit.posed(r, M)[0] for r in SKIN}

    def tree(now, names):
        V, T, base = [], [], 0
        for n in names:
            V.append(now[n]); T.append((tri(low[n]["f"]) if n in low else skin[n]) + base); base += len(now[n])
        return BVHTree.FromPolygons(np.concatenate(V).tolist(), np.concatenate(T).tolist())

    def hidden(now, over, everything, q):
        """Is this face (its corners now) out of sight in every ray from its middle and corners?"""
        n = np.cross(q[2] - q[0], q[3] - q[1])
        l = np.linalg.norm(n)
        if l < 1e-12:
            return True
        n = n / l
        x = np.cross(n, [0, 0, 1.] if abs(n[2]) < .9 else [1., 0, 0]); x /= np.linalg.norm(x)
        rays = [Vector(r) for r in RAYS @ np.stack([x, np.cross(n, x), n])]
        N, mid = Vector(n), q.mean(0)
        for p in (mid, *(q * .94 + mid * .06)):
            p = Vector(p)
            h = over.ray_cast(p, -N, POKE)
            if h[0] and h[1].dot(N) > .2:
                continue                                               # it came through
            if any(everything.ray_cast(p + N * .0006, r, .5)[0] is None for r in rays):
                return False
        return True

    rest = pose(kit.skinning(kit.local(), follow))
    left = {}
    for i, (p, part, over, _) in enumerate(PAIRS):
        d = low[p]
        ids = [j for j, n in enumerate(d["names"]) if str(n).startswith(part)]
        f = d["f"]
        near = BVHTree.FromPolygons(rest[over].tolist(), tri(low[over]["f"]).tolist())
        c = rest[p][f].mean(1)
        left[i] = [j for j in np.flatnonzero(np.isin(d["part"][f[:, 0]], ids)) if near.find_nearest(c[j].tolist(), NEAR)[0]]
        print(p, part, "under", over, len(left[i]), "faces to watch", flush=True)
    moments = [(None, 0.)] + [(c, t) for c in kit.clips for t in kit.frames(c, a.fps)]
    for c, t in moments:
        now = pose(kit.skinning(kit.local(c, t), follow))
        trees = {}
        for i, (p, _, over, _) in enumerate(PAIRS):
            if over not in trees:
                trees[over] = tree(now, [over])
            if (p, over) not in trees:
                trees[p, over] = tree(now, [p, over, *SKIN])
            f = low[p]["f"]
            left[i] = [j for j in left[i] if hidden(now, trees[over], trees[p, over], now[p][f[j]])]
    for i, (p, part, over, n) in enumerate(PAIRS):
        u = low[p]["under"]
        new = [j for j in left[i] if u[j] == 0]
        u[new] = n
        print(p, part, "under", over, len(left[i]), "never seen,", len(new), "of them new", flush=True)
    for p in {x[0] for x in PAIRS}:
        np.savez(f"{a.root}/{p}/low.npz", **low[p])
    print(len(moments), "moments")


if __name__ == "__main__":
    main()
