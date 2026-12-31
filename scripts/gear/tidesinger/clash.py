"""What the eye sees go wrong at the shoulders, over whole clips: looking at her from the front and from behind, every spot where
a layer shows that should lie under a plate, with that plate close behind it. Area and depth, for each pair, clip and side.

    blender -b --factory-startup -P tidesinger/clash.py -- WORK_ROOT [--clips a,b] [--fps 8] [--step 4] [--near 25] [--follow FILE] [--json FILE]
"""
import argparse
import collections
import json
import os
import sys

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..")]
from kitpose import G2B
from played import Kit

# from the outside in; a part may show only where no part before it lies just behind
RANK = {"dome": 0, "plate_1": 1, "plate_2": 2, "arm_strap": 3, "clasp": 4, "armhole": 5, "neckline": 5, "mail": 6, "collar": 7, "coat": 8}
FREE = {("clasp", "arm_strap"), ("clasp", "plate_1"), ("clasp", "plate_2")}
PIECES = ("shellguards", "mailcoat", "seacoat")
WAYS = {"front": [(-40, 12), (0, 5), (0, 35), (40, 12)], "back": [(150, 25), (180, 10), (180, 35), (210, 25)]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("--clips"); ap.add_argument("--fps", type=float, default=8); ap.add_argument("--step", type=float, default=4)
    ap.add_argument("--near", type=float, default=25); ap.add_argument("--follow"); ap.add_argument("--json")
    a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
    kit = Kit("human-female")
    follow = json.load(open(a.follow or os.path.join(HERE, "follow.json")))["joints"]
    P = {p: dict(np.load(f"{a.root}/{p}/low.npz" if os.path.isdir(f"{a.root}/{p}") else f"{a.root}/{p}.npz")) for p in PIECES}
    tris, kind = {}, {}
    for p, d in P.items():
        names = [str(n) for n in d["names"]]
        what = [next((k for k in RANK if n.startswith(k)), None) for n in names]
        what = [None if n.startswith("mail_hem") else w for n, w in zip(names, what)]
        f, of = d["f"], d["part"][d["f"][:, 0]]
        q = f[:, 2] != f[:, 3]
        t, o = np.concatenate([f[:, :3], f[q][:, [0, 2, 3]]]), np.concatenate([of, of[q]])
        keep = np.array([what[i] is not None for i in o]) & (d["v"][t].mean(1)[:, 2] > 1.10)
        tris[p], kind[p] = t[keep], [what[i] for i in o[keep]]
    kinds = sum((kind[p] for p in PIECES), [])
    clips = a.clips.split(",") if a.clips else [None] + [c for c in kit.clips]
    seen = {}
    for c in clips:
        for t in [0.] if c is None else np.linspace(0, kit.clips[c][1], int(min(kit.clips[c][1] * a.fps, 20)) + 1):
            L = kit.local(c, t)
            M = kit.skinning(L, follow)
            V, T, b = [], [], 0
            for p, d in P.items():
                A = np.stack([M[str(n)] for n in d["joints"]])[:, :3]
                w = d["carry"] / d["carry"].sum(1, keepdims=True)
                v = np.einsum("vk,kij,vj->vi", w, A, np.c_[d["v"] @ G2B[:3, :3], np.ones(len(d["v"]))]) @ G2B[:3, :3].T
                V.append(v); T.append(tris[p] + b); b += len(v)
            V, T = np.concatenate(V), np.concatenate(T)
            tree = BVHTree.FromPolygons(V.tolist(), T.tolist())
            chest = kit.at["spine_03"] if "spine_03" in kit.at else None
            turn = np.eye(3)
            if chest is not None:
                R = G2B[:3, :3] @ M["spine_03"][:3, :3] @ G2B[:3, :3].T
                turn = np.array([[np.cos(y := np.arctan2(R[1, 0], R[0, 0])), -np.sin(y), 0], [np.sin(y), np.cos(y), 0], [0, 0, 1]])
            for s in "lr":
                m = M[f"upperarm_{s}"]
                j = np.array([.1633 * (1 if s == "l" else -1), 1.4172, -.0423])
                mid = G2B[:3, :3] @ (m[:3, :3] @ j + m[:3, 3])
                for side, ways in WAYS.items():
                    for az, el in ways:
                        az, el = np.radians([az, el])
                        d = turn @ -np.array([np.sin(az) * np.cos(el), -np.cos(az) * np.cos(el), np.sin(el)])
                        r = np.cross(d, [0, 0, 1]); r /= np.linalg.norm(r); u = np.cross(r, d)
                        g = np.arange(-.17, .17, a.step / 1000)
                        D = Vector(d)
                        for x in g:
                            for y in g - .02:
                                o = Vector(mid + r * x + u * y - d * .6)
                                h = tree.ray_cast(o, D, 1.2)
                                if not h[0] or h[1].dot(D) > 0:
                                    continue
                                top = kinds[h[2]]
                                if RANK[top] == 0:
                                    continue
                                p, gone = h[0], 0
                                for _ in range(6):
                                    q = tree.ray_cast(p + D * 1e-5, D, a.near / 1000 - gone)
                                    if not q[0]:
                                        break
                                    gone += q[3]; p = q[0]
                                    over = kinds[q[2]]
                                    if q[1].dot(D) < -.15 and RANK[over] < RANK[top] and (over, top) not in FREE:
                                        w = seen.setdefault((side, over, top), collections.defaultdict(lambda: [0, 0, 0, None]))[c or "rest", round(float(t), 2), s]
                                        w[0] += a.step ** 2 / len(ways); w[1] = max(w[1], gone * 1000); w[3] = [round(e, 3) for e in h[0]]
                                        break
    total = collections.Counter()
    for (side, over, top), w in sorted(seen.items(), key=lambda q: (q[0][0] == "back", -max(e[0] for e in q[1].values()))):
        best = {}
        for (c, t, s), e in w.items():
            total[side] += e[0]
            if e[0] > best.get(c, [0])[0]:
                best[c] = [e[0], e[1], t, s, e[3]]
        x = sorted(best.items(), key=lambda q: -q[1][0])
        if x[0][1][0] >= 60:
            print(f"SEEN {side:5s} {top:9s} through {over:8s} " + " | ".join(f"{c.split('/')[-1]}@{e[2]} {e[3]} {e[0]:.0f}mm2 {e[1]:.0f}mm" for c, e in x[:7]) + f"  at {x[0][1][4]}")
    print("TOTAL", {k: round(v) for k, v in total.items()})
    if a.json:
        json.dump([[*k, *kk, *e[:2], e[3]] for k, w in seen.items() for kk, e in w.items()], open(a.json, "w"))


if __name__ == "__main__":
    main()
