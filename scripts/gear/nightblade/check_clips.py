"""Looks for what comes through what while she moves: every vertex of an inner layer that a part covers at rest is watched
through whole clips, and counted when it stands outside that part.

    blender -b --factory-startup -P nightblade/check_clips.py -- WORK_ROOT [--clips a,b] [--fps 12] [--without piece,piece] [--least 1.5] [--top 40]

Prints, for each pair of parts, the worst depth in millimetres, the clip and second, and where. A tool to work with, not the gate."""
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
from kitpose import G2B, REGIONS, Kit

ORDER = [("mask", 9), ("hood", 8), ("mantle:guard_top", 7), ("mantle:guard_low", 6), ("sash:pouch", 6), ("sash:belt", 5), ("sash:keeper", 6), ("sash:sash", 4),
         ("jacket:tails", 3.5), ("jacket:flap", 3.4), ("jacket:hood", 8), ("jacket:jacket", 2), ("jacket:", 3), ("vambraces:cuff", 3), ("vambraces:", 4),
         ("trousers:trousers", 1), ("trousers:thigh_strap", 2), ("trousers:knee_strap", 2), ("trousers:", 3), ("footwear:foot", 1.5), ("footwear:sole", 3), ("footwear:shaft", 2), ("footwear:", 3), ("wraps:", 2.5), ("undershirt:", 1)]
HIDES = {"undershirt": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"], "trousers": ["Trunks", "Body_Knees"], "footwear": ["Body_Feet", "Body_Shins"], "vambraces": ["Body_Forearms"]}
UNDER = [("jacket", ("undershirt", 1)), ("mantle", ("undershirt", 3)), ("mantle", ("jacket", 1)), ("vambraces", ("undershirt", 2)), ("jacket", ("trousers", 3)), ("footwear", ("trousers", 1)), ("sash", ("trousers", 2))]

PIECES = "undershirt trousers footwear jacket sash vambraces wraps mask mantle".split()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("--clips"); ap.add_argument("--fps", type=float, default=12); ap.add_argument("--without", default="")
    ap.add_argument("--least", type=float, default=1.5); ap.add_argument("--top", type=int, default=40); ap.add_argument("--pairs", default=""); ap.add_argument("--tries", help="a JSON list of follow.json's joints to compare")
    a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
    kit = Kit("human-female")
    worn = [p for p in PIECES if p not in a.without.split(",")]
    gone = {r for p in worn for r in HIDES.get(p, [])}
    under = collections.defaultdict(set)
    for p, (t, n) in UNDER:
        if p in worn:
            under[t].add(n)
    follow = json.load(open(os.path.join(HERE, "follow.json")))["joints"]
    parts = []                                                       # name, layer, piece, vertex range, triangles
    P = {}
    for p in worn:
        d = dict(np.load(f"{a.root}/{p}/low.npz"))
        P[p] = d
        keep = ~np.isin(d["under"], list(under[p]))
        of = d["part"][d["f"][:, 0]]
        for i, n in enumerate(d["names"]):
            f = d["f"][keep & (of == i)]
            if len(f) and "stud" not in str(n) and "pin" not in str(n):
                t = np.concatenate([f[:, :3], f[f[:, 2] != f[:, 3]][:, [0, 2, 3]]])
                name = f"{p}:{n}"
                parts.append((name, next(l for k, l in ORDER if name.startswith(k)), p, t))

    def pose(clip, t):
        L = kit.local(clip, t)
        M = kit.skinning(L, follow)
        out = {}
        for p, d in P.items():
            A = np.stack([M[str(n)] for n in d["joints"]])[:, :3]
            w = d["carry"] / d["carry"].sum(1, keepdims=True)
            out[p] = np.einsum("vk,kij,vj->vi", w, A, np.c_[d["v"] @ G2B[:3, :3], np.ones(len(d["v"]))]) @ G2B[:3, :3].T
        for r in REGIONS:
            if r not in gone:
                out[r] = kit.posed(r, M)[0]
        return out
    for r in REGIONS:
        if r not in gone:
            parts.append(("skin:" + r[5:], 0, r, kit.mesh(r)[1]))

    def normals(v, t):
        n = np.zeros_like(v)
        c = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
        for i in range(3):
            np.add.at(n, t[:, i], c)
        return n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]

    def everything(now):
        V, T, base = [], [], 0
        for _, _, p, t in parts:
            V.append(now[p]); T.append(t + base); base += len(now[p])
        return BVHTree.FromPolygons(np.concatenate(V).tolist(), np.concatenate(T).tolist())

    now = pose(None, 0)
    trees = [BVHTree.FromPolygons(now[p].tolist(), t.tolist()) for _, _, p, t in parts]
    watch = collections.defaultdict(list)
    for i, (n, l, p, t) in enumerate(parts):
        v, nn = now[p], normals(now[p], t)
        for j in np.unique(t):
            x, d = Vector(v[j]), Vector(nn[j])
            for q, (m, l2, *_ ) in enumerate(parts):
                if l2 > l and n.replace("_bind", "") != m.replace("_bind", ""):
                    hit = trees[q].ray_cast(x + d * .0002, d, .035)
                    if hit[0] and hit[1].dot(d) > .3 or (hit[0] and hit[1].dot(d) < -.3):
                        watch[i, q].append(j)
    watch = {k: np.array(v) for k, v in watch.items() if len(v) > 3 and (not a.pairs or any(all(x in y for x, y in zip(w.split(">"), (parts[k[0]][0], parts[k[1]][0]))) for w in a.pairs.split(",")))}
    print("watching", sum(map(len, watch.values())), "vertices in", len(watch), "pairs", flush=True)
    def run(tell=True):
        total = 0
        worst = {}
        clips = a.clips.split(",") if a.clips else [c for c in kit.clips if c.split("/")[0] in ("stances", "pairs", "weapons", "runs", "kit") and not c.endswith("_Upper")]
        clips = [None] + clips
        for c in clips:
            times = [0.] if c is None else np.linspace(0, kit.clips[c][1], int(min(kit.clips[c][1] * a.fps, 30)) + 1)
            for t in times:
                now = pose(c, t)
                tr = {}
                nm = {}
                whole = None
                for (i, q), js in watch.items():
                    n, _, p, tri = parts[i]
                    if q not in tr:
                        tr[q] = BVHTree.FromPolygons(now[parts[q][2]].tolist(), parts[q][3].tolist())
                    if i not in nm:
                        nm[i] = normals(now[p], tri)
                    deep, at, cnt = 0, None, 0
                    for j in js:
                        x, d = Vector(now[p][j]), Vector(nm[i][j])
                        h = tr[q].ray_cast(x, -d, .014)
                        if h[0] and h[1].dot(d) > .2:
                            if whole is None:
                                whole = everything(now)
                            o = whole.ray_cast(x + d * .0003, d, .06)
                            if o[0]:                                       # something still hides it
                                continue
                            cnt += h[3] * 1000 > a.least
                            if h[3] > deep:
                                deep, at = h[3], x
                    if deep * 1000 > a.least:
                        w = worst.setdefault((n, parts[q][0]), [0, "", 0, None, 0, collections.Counter()])
                        w[5][c or "rest"] = max(w[5][c or "rest"], round(deep * 1000, 1))
                        w[4] = max(w[4], cnt)
                        total += deep * 1000 * cnt
                        if deep > w[0]:
                            w[:4] = deep, c or "rest", t, at
            print(c, len(times), flush=True)
        return worst, total

    if a.tries:
        for k_, f in enumerate(json.load(open(a.tries))):
            follow[:] = f
            w, total = run()
            print("TRY", k_, round(total), {f"{x[0].split(':')[1]}>{x[1].split(':')[1]}": [round(y[0] * 1000), y[4]] for x, y in sorted(w.items(), key=lambda q: -q[1][0] * q[1][4])[:6]}, flush=True)
        return
    worst, _ = run()
    for (n, m), w in sorted(worst.items(), key=lambda x: -x[1][0] * x[1][4] ** .5)[:a.top]:
        print(f"{n} > {m}: {w[0] * 1000:.1f} mm, {w[4]} v, {w[1]}@{w[2]:.2f} at {w[3].x:.2f} {w[3].y:.2f} {w[3].z:.2f} | " + ", ".join(f"{c.split('/')[-1]} {d}" for c, d in w[5].most_common(5)))


if __name__ == "__main__":
    main()
