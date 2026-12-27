"""Finds follow.json: how far each plate turns with the arm so that no clip pushes the body through the guard.

    python fit_follow.py [--check]        (numpy, scipy)

All plates turn about one place, so they slide under one another as they were made to; each has its own share of the
arm's swing round the model's three axes (forward and back, across, out to the side). The search lessens how far the
skin comes within 2 mm of the leather, over every clip of the source body, and asks neighbours not to part."""
import json
import os
import sys

import numpy as np
from scipy.optimize import minimize
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import design as d
from kitpose import B2G, G2B, Kit

HERE = os.path.dirname(os.path.abspath(__file__))
NAMES = [d.DOME] + d.PLATES
SKIN = ["Body_Head", "Body_Neck", "Body_Chest", "Body_Shoulders", "Body_UpperArms"]
BANDS = [(.0, 3.25), (3.25, 4.2), (4.2, 5.2), (5.2, 6.62)]
BONE = "upperarm_r"
# an arm raised this far (degrees of swing) takes its plates along whole; the dome stays, to spare the neck
WHOLE = [None, [95, 135], [95, 135], [95, 135]]


def lining():
    """Each plate's share of the guard's inside: points and outward normals (glTF space, right shoulder)."""
    out = []
    for lo, hi in BANDS:
        S, T = np.meshgrid(np.linspace(lo, hi, 34), np.linspace(-1, 1, 70), indexing="ij")
        depth = np.where(S < d.LEATHER_FROM, .003, d._leather_depth(np.maximum(S, 1)) + d.k.LEATHER)
        pad = .0225 * (S >= d.LEATHER_FROM)
        p, q = d.sunk(S, T, depth, pad), d.sunk(S, T, depth + .001, pad)
        n = (p - q) / .001
        edge = (np.abs(T) > .97) | (S <= lo + 1e-9) & (lo == 0) | (S >= hi - 1e-9) & (hi > 6)
        m = np.array([-1, 1, 1])
        out.append((cKDTree((p * m).reshape(-1, 3) @ B2G[:3, :3].T), (p * m).reshape(-1, 3) @ B2G[:3, :3].T,
                    (n * m).reshape(-1, 3) @ B2G[:3, :3].T, edge.ravel()))
    return out


def moments(kit, fps=10):
    """The skin near the shoulder in every moment, in the collarbone's rest frame, and the arm's swing."""
    up = np.linalg.inv(kit.rest_world()["clavicle_r"])
    j = kit.rest_world()[BONE][:3, 3]
    out = []
    for c in kit.clips:
        if c.endswith("_Upper"):
            continue
        for t in kit.frames(c, fps):
            L = kit.local(c, t)
            M = kit.skinning(L)
            v = np.concatenate([kit.posed(r, M)[0] for r in SKIN]) @ B2G[:3, :3].T
            back = np.linalg.inv(kit.world(L)["clavicle_r"] @ up)
            v = v @ back[:3, :3].T + back[:3, 3]
            v = v[np.linalg.norm(v - j, axis=1) < .24]
            out.append((c, t, v, kit.swung(L, BONE)))
    return out


from kitpose import shared, turned


def depth(x, seen, lin):
    """How far skin comes through (or nearer than 2 mm to) each plate: a row a moment, metres."""
    pivot, gains = x[:3], x[3:].reshape(4, 3)
    out = np.zeros((len(seen), 4))
    for i, (_, _, v, s) in enumerate(seen):
        for q, (tree, p, n, edge) in enumerate(lin):
            R = turned(shared(s, gains[q], WHOLE[q]))
            u = (v - pivot) @ R + pivot                         # into the plate's rest place
            g, k = tree.query(u, distance_upper_bound=.045)
            ok = np.isfinite(g)
            u, k = u[ok], k[ok]
            r = u - p[k]
            h = (r * n[k]).sum(1)
            side = np.linalg.norm(r - h[:, None] * n[k], axis=1)
            hit = (side < .004) & ~edge[k]
            if hit.any():
                out[i, q] = max(0, h[hit].max() + .002)
    return out


def cost(x, seen, lin):
    e = depth(x, seen, lin)
    g = x[3:].reshape(4, 3)
    order = np.maximum(0, g[:-1] - g[1:]).sum() + np.maximum(0, np.abs(np.diff(g, axis=0)) - .27).sum()
    return (e ** 2).sum() * 1e4 / len(seen) * 50 + 3 * order + .15 * (g ** 2).sum() * .1 + np.maximum(0, np.abs(x[:3] - START[:3]) - .035).sum() * 100


START = np.r_[-.195, 1.441, -.039, .73, .14, .47, .77, .43, .48, .84, .69, .75, .91, .90, .90]


def save(x):
    rows = [{"name": n, "bone": BONE, "pivot": np.round(x[:3], 4).tolist(), "gains": np.round(g, 3).tolist(),
             **({"whole": w} if w else {})} for n, g, w in zip(NAMES, x[3:].reshape(4, 3), WHOLE)]
    with open(os.path.join(HERE, "follow.json"), "w") as f:
        f.write('{\n "joints": [\n  ' + ",\n  ".join(json.dumps(r) for r in rows) + "\n ]\n}\n")


if __name__ == "__main__":
    kit, lin = Kit("human-female"), lining()
    seen = moments(kit)
    print(len(seen), "moments")
    x = START
    if "--check" in sys.argv:
        q = json.load(open(os.path.join(HERE, "follow.json")))["joints"]
        x = np.r_[q[0]["pivot"], np.ravel([r["gains"] for r in q])]
    print("start", round(cost(x, seen, lin), 3))
    if "--check" not in sys.argv:
        few = seen[::4]
        for _ in range(2):
            r = minimize(cost, x, (few, lin), method="Powell", options=dict(maxiter=2, xtol=2e-3, ftol=1e-3, maxfev=700))
            x = r.x
            print("cost", round(r.fun, 3), np.round(x, 3), flush=True)
        save(x)
    e = depth(x, seen, lin) * 1000
    clips = {}
    for (c, t, *_), row in zip(seen, e):
        if c not in clips or row.max() > clips[c][1].max():
            clips[c] = (t, row)
    for c, (t, row) in sorted(clips.items(), key=lambda i: -i[1][1].max()):
        print(f"{c:32s} {t:5.2f} s  dome {row[0]:5.1f}  plates {row[1]:5.1f} {row[2]:5.1f} {row[3]:5.1f} mm")
