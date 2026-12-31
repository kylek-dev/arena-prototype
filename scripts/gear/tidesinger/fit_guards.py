"""The shares of the arm's swing that the dome and its two plates take (follow.json, ADR 0208), so that each plate stays under
the one above, the sleeve under the last, and the mail under the dome, over every clip a Tidesinger plays.

    python tidesinger/fit_guards.py WORK_ROOT [--write]        (numpy, scipy)

Her left guard is fitted to both arms at once: the right one's moments are mirrored."""
import json
import os
import sys

import tide
import numpy as np
import shellguards as g
from kitpose import B2G, Kit, shared, turned
from scipy.optimize import minimize
from scipy.spatial import cKDTree

SKIP = ("pairs/", "weapons/", "runs/Dagger", "stances/Dagger_")
FLIP = np.diag([-1., 1, 1])
WHOLE = [None, [95, 135], [95, 135]]
R3 = B2G[:3, :3]


def faces():
    """Each plate's outer face as points and normals, its edge left out where nothing lies under it."""
    out = []
    for i, sh in enumerate([g.FORM.dome, *g.FORM.plates]):
        s, t = [x.ravel() for x in np.meshgrid(np.linspace(0, 1, 26), np.linspace(0, 1, 61))]
        p, n, *_ = sh.frame(s, t)
        out.append((p @ R3.T, n @ R3.T, (s > .02) & (s < .97) & (t > .03) & (t < .97), cKDTree(p @ R3.T)))
    return out


def under(p, face, room):
    """How far (m) points come up through a face that should cover them."""
    q, n, inner, tree = face
    d, i = tree.query(p)
    h = ((p - q[i]) * n[i]).sum(1) + room
    side = np.sqrt(np.maximum(d ** 2 - ((p - q[i]) * n[i]).sum(1) ** 2, 0))
    return np.clip(h, 0, .02) * inner[i] * (side < .008)


def main(root):
    kit = Kit("human-female")
    F = faces()
    path = os.path.join(tide.HERE, "follow.json")
    J = json.load(open(path))["joints"]
    by = {f["name"]: f for f in J}
    names = ["shell_dome_l", "shell_plate_1_l", "shell_plate_2_l"]
    pivot = np.array(by[names[0]]["pivot"])
    up = kit.nodes[kit.above[kit.at["upperarm_l"]]]["name"], kit.nodes[kit.above[kit.at["upperarm_r"]]]["name"]
    rest = kit.rest_world()
    cloth = []
    for piece, part, box in (("seacoat", "coat", lambda v: (v[:, 0] > .19) & (v[:, 0] < .335) & (v[:, 2] > 1.24)), ("mailcoat", "mail", lambda v: (v[:, 0] > .11) & (v[:, 2] > 1.33))):
        d = np.load(f"{root}/{piece}/low.npz")
        k = np.flatnonzero(box(d["v"]) & np.isin(d["part"], [i for i, n in enumerate(d["names"]) if str(n) == part]))
        m = {tuple(np.round(q, 4)): i for i, q in enumerate(d["v"])}
        flip = np.array([m.get(tuple(np.round(q * [-1, 1, 1], 4)), -1) for q in d["v"][k]])
        cloth.append((d, k[flip >= 0], flip[flip >= 0]))
    poses = []
    for c in kit.clips:
        if c.startswith(SKIP) or c.endswith("_Upper"):
            continue
        for t in kit.frames(c, 2 if kit.clips[c][1] > 5 else 6):
            L = kit.local(c, t)
            M = kit.skinning(L, J)
            for s, side in enumerate("lr"):
                back = np.linalg.inv(kit.world(L)[up[s]] @ np.linalg.inv(rest[up[s]]))
                x = kit.swung(L, f"upperarm_{side}")
                pts = []
                for d, a, b in cloth:
                    i = (a, b)[s]
                    w = d["carry"][i] / d["carry"][i].sum(1, keepdims=True)
                    q = np.einsum("vk,kij,vj->vi", w, np.stack([(back @ M[str(j)])[:3] for j in d["joints"]]), np.c_[d["v"][i] @ R3.T, np.ones(len(i))])
                    pts.append(q @ FLIP if s else q)
                poses.append((x * [1, -1, -1] if s else x, pts))
    print(len(poses), "arms posed")
    weight = np.linspace(0, 1, 26)
    whole, poses = poses, poses[::3]                                 # fitted to a third, told of all
    lap = [q[(np.tile(weight, 61) < .75)] for q, *_ in F]
    x0 = np.array([by[n]["gains"] for n in names]).ravel()

    def score(x, full=False):
        x = x.reshape(3, 6)
        rows = []
        for swing, (sleeve, mail) in whole if full else poses:
            T = [turned(shared(swing, x[i], WHOLE[i])) for i in range(3)]
            to = lambda p, i: (p - pivot) @ T[i] + pivot                   # into a plate's own rest
            out = lambda p, i: (p - pivot) @ T[i].T + pivot
            one, two = out(lap[1], 1), out(lap[2], 2)
            e = [under(to(one, 0), F[0], .001), under(to(two, 1), F[1], .001), under(to(two, 0), F[0], .001), under(to(sleeve, 2), F[2], .003), under(to(sleeve, 1), F[1], .003), under(to(mail, 0), F[0], .003)]
            rows.append([q.max() for q in e])
        r = np.array(rows)
        if full:
            return r
        return (r ** 2).sum(1).mean() * 1e4 + .02 * ((x - x0.reshape(3, 6)) ** 2).mean() + 5 * np.clip(x - 1.02, 0, None).sum() + 5 * np.clip(-x, 0, None).sum()

    def tell(x):
        r = score(x, True) * 1000
        for i, n in enumerate(("plate 1 through the dome", "plate 2 through plate 1", "plate 2 through the dome", "sleeve through plate 2", "sleeve through plate 1", "mail through the dome")):
            print(f"  {n:26s} mean {r[:, i].mean():.1f} mm, 95% {np.quantile(r[:, i], .95):.1f}, worst {r[:, i].max():.1f}")
    print("before", round(score(x0), 3)); tell(x0)
    best = minimize(score, x0, method="Powell", options=dict(maxiter=4, xtol=.02, ftol=1e-3), bounds=[(0, 1.02)] * 18)
    print("after", round(best.fun, 3), np.round(best.x.reshape(3, 6), 2).tolist()); tell(best.x)
    if "--write" in sys.argv:
        for i, n in enumerate(names):
            a = [round(float(q), 3) for q in best.x[6 * i:6 * i + 6]]
            by[n]["gains"], by[n[:-1] + "r"]["gains"] = a, [a[0], a[4], a[5], a[3], a[1], a[2]]
        open(path, "w").write('{"joints": [\n' + ",\n".join("  " + json.dumps(f) for f in J) + "\n]}\n")


if __name__ == "__main__":
    main(sys.argv[1])
