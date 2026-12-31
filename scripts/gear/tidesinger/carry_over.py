"""Carries the finished set from her body to the man's: sunwarden/carry_over.py's change of the skin, with this set's parts.

    python tidesinger/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

Cloth, mail and leather follow the skin near them; a shoulder guard, a knee plate, a bracer's plate, the clasp and every buckle
keep their form. The circlet is made on his own head, the gloves on his own hands. Charts, painted maps and weights stay hers. Writes
OUT_ROOT/<piece>/{low.npz,normals.npy} and OUT_ROOT/follow.json, for ship.py."""
import argparse
import importlib.util
import json
import os

import numpy as np

import tide
import circlet
import seagloves
from kitpose import B2G, G2B
from make_set import PIECES

_s = importlib.util.spec_from_file_location("ash_carry", os.path.join(tide.HERE, "../sunwarden/carry_over.py"))
ash = importlib.util.module_from_spec(_s)
_s.loader.exec_module(ash)
pit = ash.pit
WHOLE = {"shellguards": [("dome", "plate_")], "seatrousers": [("knee", "knee_rim")], "armguards": [("plate",)], "mailcoat": [("clasp",)], "seabelt": [("buckle",)]}


def on_hands(v, under, src, dst):
    """A glove from her hands onto his. The two bodies' hands and forearms are one mesh in two shapes, so every point goes
    to the same place on his skin as the one it was made from (`under`) has on hers, and stands as high above it. By nearness, as other
    cloth goes, a finger takes up its neighbor's shape and is cut short. (necromancer/carry_over.py has the same.)"""
    A, N, B, M, T, n0 = [], [], [], [], [], 0
    for r in ("Body_Forearms", "Body_Hands"):
        (a, t), (b, u) = src.kit.mesh(r)[:2], dst.kit.mesh(r)[:2]
        assert np.array_equal(t, u), f"{r}: not one mesh"
        A.append(a); B.append(b); T.append(t + n0)
        n0 += len(a)
    A, B, T = np.concatenate(A) @ G2B[:3, :3].T, np.concatenate(B) @ G2B[:3, :3].T, np.concatenate(T)
    same = np.unique(np.round(A / 2e-5).astype(np.int64), axis=0, return_inverse=True)[1].reshape(-1)       # welded over texture seams

    def out(P):
        n, c = np.zeros((same.max() + 1, 3)), np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
        for i in range(3):
            np.add.at(n, same[T[:, i]], c)
        e = np.concatenate([same[T[:, [0, 1]]], same[T[:, [1, 2]]], same[T[:, [2, 0]]]])
        for _ in range(3):                                              # evened as Shell.push does
            q = np.zeros_like(n)
            np.add.at(q, e[:, 0], n[e[:, 1]]); np.add.at(q, e[:, 1], n[e[:, 0]])
            n = ash.unit(q)
        return n[same]
    N, M = out(A), out(B)
    near = pit.cKDTree(A[T].mean(1)).query(under, 24)[1]
    best, q = np.full(len(v), 9.), np.empty_like(v)
    for t in near.T:
        c = T[t]
        bar = np.stack(closest(under, *(A[c[:, i]] for i in range(3))), 1)
        on = lambda X: np.einsum("ni,nij->nj", bar, X[c])
        d = np.linalg.norm(under - on(A), axis=1)
        k = d < best - 1e-9
        best[k] = d[k]
        q[k] = (on(B) + ((v - under) * ash.unit(on(N))).sum(1, keepdims=True) * ash.unit(on(M)))[k]
    far = best > .002                                                   # the middle of the lid inside the cuff lies on no skin
    assert far.sum() <= 2, far.sum()
    q[far] = pit.Change(src, dst)(v[far], .040)
    return q


def closest(p, a, b, c):
    """Where on the triangles a, b, c the points nearest to p lie, as shares of the three corners."""
    ab, ac = b - a, c - a
    dot = lambda x, y: (x * y).sum(1)
    n = np.cross(ab, ac)
    nn = np.maximum(dot(n, n), 1e-20)
    y, z = dot(np.cross(p - a, ac), n) / nn, dot(np.cross(ab, p - a), n) / nn
    out = [np.stack([1 - y - z, y, z], 1)]
    far = [np.where((out[0] >= 0).all(1), 0, 9.)]
    for i, (s, e) in enumerate(((a, b), (b, c), (c, a))):
        x = np.clip(dot(p - s, e - s) / np.maximum(dot(e - s, e - s), 1e-20), 0, 1)
        q = np.zeros((len(p), 3))
        q[:, i], q[:, (i + 1) % 3] = 1 - x, x
        out.append(q)
        far.append(np.linalg.norm(p - s - x[:, None] * (e - s), axis=1))
    i = np.argmin(far, 0)
    return tuple(np.stack(out)[i, np.arange(len(p))].T)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("out"); ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = pit.Body(), pit.Body(a.body)
    change = pit.Change(src, dst)
    follow = json.load(open(os.path.join(tide.HERE, "follow.json")))
    moved, hers, his = {}, ash.skin(src), ash.skin(dst)
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = np.concatenate([change(x, .040) for x in np.array_split(v, max(len(v) // 4000, 1))])
        done = np.full(len(v), n == "circlet")
        if n == "circlet":                           # made anew on his own head
            q = np.concatenate([p.v for p in circlet.parts(False, dst)])
        if n == "seagloves":
            q, done[:] = on_hands(v, seagloves.under(src), src, dst), True
        for heads in WHOLE.get(n, []):
            sides = [np.ones(len(v), bool)] if n in ("mailcoat", "seabelt") else [v[:, 0] * s >= 0 for s in (1, -1)]
            for side in sides:
                k = np.flatnonzero(np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith(heads) and "strap" not in m]) & side)
                f = pit.as_one(v[k], q[k])
                q[k], done[k] = f(v[k]), True
                moved.update({j: f for j in joints if n == "shellguards" and low["carry"][k][:, joints.index(j)].max() > .5 and j.startswith("shell_")})
        for i, name in enumerate(names):             # a buckle and its pin
            k = np.flatnonzero((low["part"] == i) & ~done)
            if len(k) and "buckle" in name:
                q[k] = pit.as_one(v[k], q[k])(v[k])
        if n in ("seacoat", "seatrousers"):
            w = ash.off_skin(v, q, low["f"], hers, his)
            if n == "seacoat":                       # the forearm alone: above it the mail and the guards lie on the sleeve
                w = q + (w - q) * (pit.smooth(v[:, 2], 1.20, 1.16) * pit.smooth(np.abs(v[:, 0]), .24, .27))[:, None]
                x = np.abs(w[:, 0])              # beside the collar his neck widens and came through in the landing
                w = w + his(w)[1] * (.004 * pit.smooth(x, .050, .070) * pit.smooth(x, .140, .115) * pit.smooth(w[:, 2], 1.500, 1.535) * pit.smooth(w[:, 1], -.030, .010))[:, None]
            print(n, "lifted off his skin, at most", round(float(np.linalg.norm(w - q, axis=1).max()) * 1000, 1), "mm")
            q = w
        low["v"] = q
        for x in "lr":                               # a body without the shoulder's helper joint shares its part out as its own skin does
            j = f"shoulder_{x}"
            if j not in joints or j in dst.kit.joints:
                continue
            there = dst.carry(q)
            to = [k for k in (f"clavicle_{x}", f"upperarm_{x}") if k in there]
            part = np.stack([there[k] for k in to], 1) + 1e-6
            part *= (low["carry"][:, joints.index(j)] / part.sum(1))[:, None]
            for m, k in enumerate(to):
                if k not in joints:
                    joints.append(k)
                    low["carry"] = np.c_[low["carry"], np.zeros(len(v))]
                low["carry"][:, joints.index(k)] += part[:, m]
            low["carry"] = np.delete(low["carry"], joints.index(j), 1)
            joints.remove(j)
        low["joints"] = np.array(joints)
        os.makedirs(os.path.join(a.out, n), exist_ok=True)
        np.savez(os.path.join(a.out, n, "low.npz"), **low)
        np.save(os.path.join(a.out, n, "normals.npy"), ash.normals(q, low["f"]).astype(np.float32))
        if not os.path.exists(os.path.join(a.out, n, "maps")):
            os.symlink(os.path.abspath(os.path.join(a.root, n, "maps")), os.path.join(a.out, n, "maps"))
        print(n, "moved", np.round((q - v).mean(0) * 1000, 1), "mm; size", np.round(np.ptp(q, 0) / np.ptp(v, 0), 3), flush=True)
    for f in follow["joints"]:
        p = np.array(f["pivot"])[None] @ G2B[:3, :3].T
        f["pivot"] = np.round((moved.get(f["name"], change)(p) @ B2G[:3, :3].T)[0], 4).tolist()
    with open(os.path.join(a.out, "follow.json"), "w") as h:
        json.dump(follow, h, indent=1)


if __name__ == "__main__":
    main()
