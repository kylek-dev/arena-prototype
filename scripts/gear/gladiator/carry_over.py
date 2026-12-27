"""Carries the finished set from the source body to another one.

    python gladiator/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

The bodies share their skin vertices one for one, so the skin near a point of the armor says how that point moves: the
size, turn and shift that take the source's skin there onto the other's. A part the smith made in one (a plate, a rivet, a
rim) moves by one such change, so its form stays; cloth and leather follow the skin point by point. Charts, painted maps
and weights stay the source's. Writes OUT_ROOT/<piece>/{low.npz,normals.npy} and OUT_ROOT/follow.json, for ship.py."""
import argparse
import json
import os
import sys

import numpy as np
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE), os.path.join(HERE, "../pitwarden")]
from bodywrap import ALL, Body
from build import PIECES
from carry import normals
from kitpose import B2G, G2B
from smithkit import smooth

NEAR = 48                                            # skin points that say how one place moves


class Change:
    """The source's skin onto the other's, near any point."""

    def __init__(self, src, dst):
        self.a = np.concatenate([src.V[r] for r in ALL])
        self.b = np.concatenate([dst.V[r] for r in ALL])
        assert self.a.shape == self.b.shape, "the bodies' vertices differ"
        _, one = np.unique(np.round(self.a, 5), axis=0, return_index=True)
        self.a, self.b = self.a[one], self.b[one]
        self.tree = cKDTree(self.a)

    def __call__(self, p, spread=.022):
        d, i = self.tree.query(p, NEAR)
        w = np.exp(-((d - d[:, :1]) / spread) ** 2)
        w /= w.sum(1, keepdims=True)
        a, b = self.a[i], self.b[i]
        ca, cb = (a * w[..., None]).sum(1), (b * w[..., None]).sum(1)
        x, y = a - ca[:, None], b - cb[:, None]
        u, s, vt = np.linalg.svd(np.einsum("nk,nki,nkj->nij", w, y, x))
        s[:, 2] *= np.sign(np.linalg.det(u @ vt))
        u[:, :, 2] *= np.sign(np.linalg.det(u @ vt))[:, None]
        size = np.clip(np.sqrt((w * (y ** 2).sum(-1)).sum(1) / (w * (x ** 2).sum(-1)).sum(1)), .85, 1.25)
        return cb + size[:, None] * np.einsum("nij,nj->ni", u @ vt, p - ca)


def as_one(p, q):
    """The points `p` moved by the one size, turn and shift nearest to p -> q."""
    cp, cq = p.mean(0), q.mean(0)
    u, s, vt = np.linalg.svd((q - cq).T @ (p - cp))
    u[:, 2] *= np.sign(np.linalg.det(u @ vt))
    r = u @ vt
    size = ((q - cq) * ((p - cp) @ r.T)).sum() / max(((p - cp) ** 2).sum(), 1e-12)
    return lambda x: cq + size * (x - cp) @ r.T


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("out")
    ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = Body(), Body(a.body)
    change = Change(src, dst)
    follow = json.load(open(os.path.join(HERE, "../pitwarden/follow.json")))
    moved = {}                                       # joint: how its part moved
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = change(v)
        if n == "helmet":                            # one piece of steel, whatever the skull under it does
            q = as_one(v, q)(v)
        elif n in ("shoulders", "belt", "chest", "bracers", "boots", "gloves"):
            own, hard = {}, []                                 # a guard's dome and plates move as one, a strip by itself
            for i, j in enumerate(joints):
                if j.startswith(("guard_", "strip_")):
                    own.setdefault(j if j[0] == "s" else j[:8] == "guard_l_", []).append(i)
            for i in own.values():
                k = np.flatnonzero(low["carry"][:, i].sum(1) > .98)
                f = as_one(v[k], q[k])
                moved.update({joints[x]: f for x in i})
                if len(i) > 1:
                    c = v[low["f"][np.isin(low["f"], k).all(1)]]
                    steel = np.concatenate([(c * np.array([(1 - a_) * (1 - b_), a_ * (1 - b_), a_ * b_, (1 - a_) * b_])[None, :, None]).sum(1)
                                            for a_ in np.linspace(0, 1, 5) for b_ in np.linspace(0, 1, 5)])
                    hard.append(steel)
                    # and a strap's end stays under the dome
                    x = smooth(cKDTree(steel).query(v)[0], .034, .012)[:, None]
                    x[np.isin(low["part"], np.unique(low["part"][k])), 0] = 1
                    q = q * (1 - x) + f(v) * x
            if n == "shoulders":                     # the straps lie on the breastplate as high as they did
                soft = np.flatnonzero(low["carry"][:, [i for k in own.values() for i in k]].sum(1) < .5)
                (a0, n0), (a1, n1) = plate
                d, at = cKDTree(a0).query(v[soft], 6)
                high = lambda p, a_, n_: ((p[:, None] - a_[at]) * n_[at]).sum(-1).mean(1)
                on = smooth(d[:, 0], .030, .015)
                lift = (on * (high(v[soft], a0, n0) - high(q[soft], a1, n1)))[:, None] * n1[at].mean(1)
                even = lift[cKDTree(v[soft]).query(v[soft], 24)[1]].mean(1)
                near = smooth(cKDTree(np.concatenate(hard)).query(v[soft])[0], .040, .020)[:, None]
                q[soft] += even * (1 - near) + lift * near
            for i, name in enumerate(names):
                if any(x in name for x in ("stud", "rivet", "buckle")):
                    k = np.flatnonzero(low["part"] == i)
                    if len(k):
                        q[k] = as_one(v[k], q[k])(v[k])
        if n == "chest":
            k = np.unique(low["f"][np.isin(low["part"][low["f"][:, 0]], [i for i, m in enumerate(names) if m in ("front", "rear")])])
            k = k[((v[k] - [0, .055, 0]) * normals(v, low["f"])[k] * [1, 1, 0]).sum(1) > 0]     # its outer face
            plate = (v[k], normals(v, low["f"])[k]), (q[k], normals(q, low["f"])[k])
        low["v"] = q
        for x in "lr":                               # a body without the shoulder's helper joint shares its part out as its own skin does
            j = f"shoulder_{x}"
            if j not in joints or j in dst.kit.joints:
                continue
            there = dst.carry(q)
            to = [k for k in (f"clavicle_{x}", f"upperarm_{x}") if k in there]
            part = np.stack([there[k] for k in to], 1) + 1e-6
            part *= (low["carry"][:, joints.index(j)] / part.sum(1))[:, None]
            for k in to:
                if k not in joints:
                    joints.append(k)
                    low["carry"] = np.c_[low["carry"], np.zeros(len(v))]
            for m, k in enumerate(to):
                low["carry"][:, joints.index(k)] += part[:, m]
            low["carry"] = np.delete(low["carry"], joints.index(j), 1)
            joints.remove(j)
        low["joints"] = np.array(joints)
        os.makedirs(os.path.join(a.out, n), exist_ok=True)
        np.savez(os.path.join(a.out, n, "low.npz"), **low)
        np.save(os.path.join(a.out, n, "normals.npy"), normals(q, low["f"]).astype(np.float32))
        print(n, "moved", np.round((q - v).mean(0) * 1000, 1), "mm; size", np.round(np.ptp(q, 0) / np.ptp(v, 0), 3), flush=True)
    for f in follow["joints"]:
        p = np.array(f["pivot"])[None] @ G2B[:3, :3].T
        f["pivot"] = np.round(((moved[f["name"]] if f["name"] in moved else change)(p) @ B2G[:3, :3].T)[0], 4).tolist()
    with open(os.path.join(a.out, "follow.json"), "w") as h:
        json.dump(follow, h, indent=1)


if __name__ == "__main__":
    main()
