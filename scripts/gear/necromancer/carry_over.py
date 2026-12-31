"""Carries the finished Gravekeeper from her body to the man's: sunwarden/carry_over.py's way, with this set's parts.

    python necromancer/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

Cloth and leather follow the skin near them; a shoulder's plates, the plates on forearm and shin and the buckle keep their
form. The skirt hangs too far off for that: it is fitted height by height to how wide and deep he is there, and the points of
its net with it, by the one same map. The circlet is made on his own head. Charts, painted maps and weights stay hers. Writes
OUT_ROOT/<piece>/{low.npz,normals.npy} and OUT_ROOT/follow.json, for ship.py."""
import argparse
import importlib.util
import json
import os

import numpy as np

import base
import blackgloves
from drape import unit
from kitpose import B2G, G2B
from make_set import PIECES

_s = importlib.util.spec_from_file_location("sun_carry", os.path.join(base.HERE, "../sunwarden/carry_over.py"))
sun = importlib.util.module_from_spec(_s)
_s.loader.exec_module(sun)
pit, smooth = sun.pit, sun.pit.smooth
WHOLE = {"boneguards": [("bone_",), ("guard",)], "forearms": [("bone",)], "tallboots": [("bone",)], "waistbelt": [("buckle",)]}
SEAM = 1.098                                              # coat.SEAM


def hanging(src, dst):
    """Her space onto his for what hangs from the belt: the same place round the legs, as much wider and deeper as he is."""
    names = ("Body_Abdomen", "Trunks", "Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet")
    a, b = (np.concatenate([x.V[n] for n in names]) for x in (src, dst))
    Z = np.linspace(.10, 1.16, 44)
    rows = []
    for z in Z:
        k = np.abs(a[:, 2] - z) < .02
        p, q = a[k], b[k]
        size = lambda v: [np.quantile(np.abs(v[:, 0]), .98), *np.quantile(v[:, 1], [.02, .98])]
        rows.append([*size(p), *size(q), (q[:, 2] - p[:, 2]).mean()])
    rows = pit_filter(np.array(rows))

    def f(p):
        x0, f0, b0, x1, f1, b1, up = (np.interp(p[:, 2], Z, r) for r in rows.T)
        # as far off his widest, foremost and hindmost as off hers
        x = p[:, 0] * np.minimum(np.abs(p[:, 0]), x0) / np.maximum(np.abs(p[:, 0]), 1e-6) / np.maximum(x0, 1e-6)
        out = np.sign(p[:, 0]) * np.maximum(np.abs(p[:, 0]) - x0, 0)
        c0, c1, h0, h1 = (f0 + b0) / 2, (f1 + b1) / 2, (b0 - f0) / 2, (b1 - f1) / 2
        y = p[:, 1] - c0
        deep = np.clip(y / h0, -1, 1)
        return np.c_[x * x1 + out, c1 + deep * h1 + np.sign(y) * np.maximum(np.abs(y) - h0, 0), p[:, 2] + up]
    return f


def on_hands(v, under, src, dst):
    """A glove from her hands onto his. The two bodies' hands and forearms are one mesh in two shapes, so every point goes
    to the same place on his skin as the one it was made from (`under`) has on hers, and stands as high above it. By nearness, as other
    cloth goes, a finger takes up its neighbour's shape and is pushed away from it."""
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
            n = unit(q)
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
        q[k] = (on(B) + ((v - under) * unit(on(N))).sum(1, keepdims=True) * unit(on(M)))[k]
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


def pit_filter(r):
    from scipy.ndimage import gaussian_filter1d
    return gaussian_filter1d(r, 2.2, axis=0, mode="nearest")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("out"); ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = pit.Body(), pit.Body(a.body)
    near, hang = pit.Change(src, dst), hanging(src, dst)
    follow = json.load(open(os.path.join(a.root, "follow.json")))
    moved, hers, his = {}, sun.skin(src), sun.skin(dst)

    def change(v, spread=.040):
        return np.concatenate([near(x, spread) for x in np.array_split(v, max(len(v) // 4000, 1))])

    def skirt(v):
        x = smooth(v[:, 2], SEAM - .035, SEAM + .004)[:, None]       # under the belt it goes with the bodice
        return hang(v) * (1 - x) + change(v) * x
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = change(v)
        done = np.zeros(len(v), bool)
        if n == "circlet":                               # forged anew on his own head
            import circlet
            q, done[:] = np.concatenate([p.v for p in circlet.parts(False, dst)]), True
        if n == "blackgloves":
            q, done[:] = on_hands(v, blackgloves.under(src), src, dst), True
        if n == "coat":
            k = np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith("skirt")])
            q[k], done[k] = skirt(v[k]), True
        for heads in WHOLE.get(n, []):
            for side in (1, -1) if n != "waistbelt" else (0,):
                k = np.flatnonzero(np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith(heads)]) & (v[:, 0] * side >= 0))
                f = pit.as_one(v[k], q[k])
                q[k], done[k] = f(v[k]), True
                if n == "boneguards":                    # his arm is thicker raised than at rest: the lower a plate, the further off it lies
                    q[k] += (.003 + .008 * (1 - smooth(v[k][:, 2:], 1.36, 1.50))) * [side * .8, 0, .6]
                moved.update({j: f for j in joints if n == "boneguards" and low["carry"][k][:, joints.index(j)].max() > .5})
        for i, name in enumerate(names):
            k = np.flatnonzero((low["part"] == i) & ~done)
            if len(k) and any(x in name for x in ("rivet", "keeper")):
                q[k] = pit.as_one(v[k], q[k])(v[k])
        if n in ("undercoat", "leggings"):
            w = sun.off_skin(v, q, low["f"], hers, his)
            print(n, "lifted off his skin, at most", round(float(np.linalg.norm(w - q, axis=1).max()) * 1000, 1), "mm")
            q = w
        low["v"] = q
        for x in "lr":                                   # a body without the shoulder's helper joint shares its part out as its own skin does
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
        np.save(os.path.join(a.out, n, "normals.npy"), pit.normals(q, low["f"]).astype(np.float32))
        if not os.path.exists(os.path.join(a.out, n, "maps")):
            os.symlink(os.path.abspath(os.path.join(a.root, n, "maps")), os.path.join(a.out, n, "maps"))
        print(n, "moved", np.round((q - v).mean(0) * 1000, 1), "mm; size", np.round(np.ptp(q, 0) / np.ptp(v, 0), 3), flush=True)
    to, back = G2B[:3, :3].T, B2G[:3, :3].T
    points = np.array(follow["drape"])
    points = (skirt(points.reshape(-1, 3) @ to) @ back).reshape(points.shape)
    import drape
    out = []
    for f in follow["joints"]:
        if "sway" not in f:
            f["pivot"] = np.round((moved.get(f["name"], change)(np.array(f["pivot"])[None] @ to) @ back)[0], 4).tolist()
            out.append(f)
    out += drape.Net(dst.kit, points).followers()
    with open(os.path.join(a.out, "follow.json"), "w") as h:
        json.dump({"joints": out, "drape": points.tolist()}, h)


if __name__ == "__main__":
    main()
