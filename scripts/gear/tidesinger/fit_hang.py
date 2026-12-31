"""How far each panel of the coat's skirt must swing out so that no leg comes through it, moment by moment, and the shares of
thigh and shin that see to it (follow.json's `hangs`).

    python tidesinger/fit_hang.py WORK_ROOT [--write]        (numpy, scipy)

A panel swings about one level axis at the pelvis. A leg point at some distance from that axis must stay inside the panel at the
same distance. The shares are the smallest that hold in every clip a Tidesinger plays."""
import json
import os
import sys

import tide
import numpy as np
from kitpose import B2G, Kit
from scipy.optimize import minimize
from scipy.spatial import cKDTree

PIVOT = np.array([0, .9706, -.0671])
SKIP = ("pairs/", "weapons/", "runs/Dagger", "stances/Dagger_")
MARGIN = .008
MOST = 1.05       # a panel lies on the raised thigh: more, and a deep landing throws it over the belt
OVER = 4.         # what swinging out for nothing costs beside a leg that comes through (8)
LEG = .86        # below it a leg; what is above turns with the hip, inside the skirt's fixed top
#        panel: way, its angles round her (left side), its two limbs
PANELS = {"hang_fl": (-1, (.35, 1.50), ("thigh_l", "thigh_l")), "hang_bl": (1, (1.65, 3.10), ("thigh_l", "calf_l")), "hang_f": (-1, (-.35, .35), ("thigh_l", "thigh_r"))}


def legs(kit, root):
    out = []
    for p in ("seatrousers", "seaboots"):
        d = np.load(f"{root}/{p}/low.npz")
        i = np.flatnonzero(d["v"][:, 2] < LEG)[::2]
        out.append((d["v"][i] @ B2G[:3, :3].T, [str(j) for j in d["joints"]], d["carry"][i] / d["carry"][i].sum(1, keepdims=True)))
    return out


def needs(root):
    kit = Kit("human-female")
    L = legs(kit, root)
    d = np.load(f"{root}/seacoat/low.npz")
    names = [str(n) for n in d["names"]]
    polar = lambda q, way: (np.hypot(q[:, 1] - PIVOT[1], q[:, 2] - PIVOT[2]), np.arctan2(-way * (q[:, 2] - PIVOT[2]), PIVOT[1] - q[:, 1]))
    face = {}
    for n, (way, (lo, hi), _) in PANELS.items():
        v = d["v"][d["part"] == names.index("pennant" if n == "hang_f" else "skirt")]
        a = tide.angle(v, .040)
        v = v[(a > lo) & (a < hi) & (v[:, 2] < .96)] @ B2G[:3, :3].T
        r, s = polar(v, way)
        face[n] = cKDTree(np.c_[v[:, 0], r]), s, 0 if n == "hang_f" else .035
    rows = []
    for c in kit.clips:
        if c.startswith(SKIP) or c.endswith("_Upper"):
            continue
        for t in kit.frames(c, 4 if kit.clips[c][1] > 5 else 15):
            now = kit.local(c, t)
            M = kit.skinning(now)
            back = np.linalg.inv(M["pelvis"])
            q = np.concatenate([np.einsum("vk,kij,vj->vi", w, np.stack([(back @ M[j])[:3] for j in js]), np.c_[v, np.ones(len(v))]) for v, js, w in L])
            need = {}
            for n, (way, _, _) in PANELS.items():
                tree, rest, x0 = face[n]
                r, s = polar(q, way)
                d_, i = tree.query(np.c_[q[:, 0], r])
                k = (d_ < .022) & (np.abs(q[:, 0]) >= x0) & (r > .16) & (np.abs(s) < 1.9)      # the split between two panels opens by itself
                need[n] = float(max(0, np.sort(s[k] - rest[i[k]] + MARGIN / r[k])[-min(4, k.sum())])) if k.any() else 0.
            rows.append((c, t, need, {b: float(kit.swung(now, b)[0]) for b in ("thigh_l", "thigh_r", "calf_l")}))
    return rows


def main(root):
    rows = needs(root)
    path = os.path.join(tide.HERE, "follow.json")
    follow = json.load(open(path))["joints"]
    for n, (way, _, bones) in PANELS.items():
        req = np.array([r[2][n] for r in rows])
        X = np.array([[way * r[3][b] for b in bones] for r in rows])

        def push(p):
            a, b_ = p[0] * (X[:, 0] - p[2]), p[1] * (X[:, 1] - p[3])
            return np.maximum(0, np.maximum(a, b_))
        # still when she stands: no share starts before its limb has moved
        cost = lambda p: 8 * np.clip(req - push(p), 0, None).mean() + 1.5 * np.clip(req - push(p), 0, None).max() ** 2 + OVER * np.clip(push(p) - req, 0, None).mean() + OVER / 2 * np.clip(push(p) - req - .35, 0, None).mean() + 50 * np.clip(.03 - p, 0, None).sum() + 50 * np.clip(p[:2] - MOST, 0, None).sum()
        best = min((minimize(cost, x0, method="Nelder-Mead", options=dict(maxiter=4000, xatol=1e-4, fatol=1e-6)) for x0 in ([1, 1, 0, 1.2], [.9, .5, .2, .8], [1.2, 1.5, .1, 1.6], [.8, .8, .1, .1])), key=lambda r: r.fun)
        p = best.x
        lack = req - push(p)
        i = np.argsort(-lack)[:4]
        print(f"{n}: needs up to {np.degrees(req.max()):.0f} deg; gains {np.round(p[:2], 2)} from {np.round(p[2:], 2)}; short by {np.degrees(lack.max()):.0f} deg at most, mean over {np.degrees(np.clip(-lack, 0, None).mean()):.1f}")
        for j in i:
            print("   ", rows[j][0], round(rows[j][1], 2), "needs", round(np.degrees(req[j])), "gets", round(np.degrees(push(p)[j])))
        for side in "lr":
            m = n if n == "hang_f" else n[:-1] + side
            f = next(f for f in follow if f["name"] == m)
            f.update(hangs=[b if n == "hang_f" else b[:-1] + side for b in bones], gains=[round(float(max(x, 0)), 3) for x in p[:2]])
            f.pop("together", None)
            f["from"] = [round(float(x), 3) for x in p[2:]]
    if "--write" in sys.argv:
        open(path, "w").write('{"joints": [\n' + ",\n".join("  " + json.dumps(f) for f in follow) + "\n]}\n")


if __name__ == "__main__":
    main(sys.argv[1])
