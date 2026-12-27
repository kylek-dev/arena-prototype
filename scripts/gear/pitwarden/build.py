"""Builds the Pitwarden's two meshes and lays out its texture sheet.

    python build.py WORK_DIR [--size 4096]        (numpy, scipy)

Writes WORK_DIR/low.npz (game mesh: every part in one) and WORK_DIR/dense_<group>.npz (one a bake group)."""
import argparse
import os
import sys
import time

import numpy as np
from scipy.ndimage import gaussian_filter1d
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import design as d
import smithkit as k
from kitpose import G2B, Kit
from smithkit import smooth

SOURCE = "human-female"
TORSO = ["Body_Neck", "Body_Chest", "Body_Abdomen"]


def torso(name):
    """The body's trunk at rest, mirrored into the design's space."""
    kit = Kit(name)
    v, t, _ = kit.body(kit.skinning(kit.local()), TORSO)
    return v * [-1, 1, 1], t[:, ::-1]


def ride_the_body(parts, line, name):
    """What the strap moves with: the skin of the trunk under each place along it, evened out; its two ends the dome."""
    kit = Kit(name)
    v, w, joints = [], [], kit.joints
    for r in TORSO:
        q, _, j, x, _ = kit.mesh(r)
        a = np.zeros((len(q), len(joints)))
        np.add.at(a, (np.arange(len(q))[:, None], j), x)
        v.append(q @ G2B[:3, :3].T * [-1, 1, 1]); w.append(a)
    v, w = np.concatenate(v), np.concatenate(w)
    path = line[0]
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    far, i = cKDTree(v).query(path, 12)
    x = 1 / np.maximum(far, .004)
    along = np.einsum("nk,nkj->nj", x / x.sum(1, keepdims=True), w[i])
    along = gaussian_filter1d(along, 8, axis=0, mode="nearest")
    end = np.minimum(al, al[-1] - al)
    held = 1 - smooth(end, d.HELD, d.HELD + .05)
    keep = np.argsort(along.max(0))[::-1][:6]
    along = along[:, keep] / along[:, keep].sum(1, keepdims=True)
    for p in parts:
        _, j = cKDTree(path).query(p.v)
        p.carry = {joints[q]: along[j, n] * (1 - held[j]) for n, q in enumerate(keep) if along[:, n].max() > .02}
        p.carry[d.DOME] = held[j]
    return parts


def mirrored(p):
    p.v = p.v * [-1, 1, 1]
    return k.outward(p)


def group_of(p):
    return p.group


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("work")
    ap.add_argument("--size", type=int, default=4096)
    ap.add_argument("--low-only", action="store_true")
    ap.add_argument("--clear", type=float, default=.0115, help="the strap's middle off the skin: .028 lies over the chest plate")
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    t0 = time.time()
    line = d.strap_line(torso(SOURCE), a.clear)
    low = [mirrored(p) for p in d.guard(False) + ride_the_body(d.strap_parts(line, False), line, SOURCE)]
    density = k.pack(low, a.size, margin=a.size // 512)
    print(f"game mesh {k.tri_count(low)} triangles; {density / 100:.1f} px/cm at {a.size}")
    kinds = {}
    for p in low:
        q = "stitches" if p.group == "stitches" else "rivets" if p.group == "rivets" else p.name
        kinds[q] = kinds.get(q, 0) + len(p.triangles())
    print(kinds)
    groups = sorted({group_of(p) for p in low})
    base, V, F, ST, G, M, C = 0, [], [], [], [], [], {}
    joints = sorted({j for p in low for j in p.carry})
    for p in low:
        V.append(p.v); F.append(p.f + base); ST.append(p.st)
        G.append(np.full(len(p.f), groups.index(group_of(p)))); M.append(np.full(len(p.f), p.mat))
        for j in joints:
            C.setdefault(j, []).append(p.carry.get(j, np.zeros(len(p.v))))
        base += len(p.v)
    names = [p.name for p in low]
    np.savez(os.path.join(a.work, "low.npz"), v=np.concatenate(V), f=np.concatenate(F), st=np.concatenate(ST),
             group=np.concatenate(G), mat=np.concatenate(M), groups=groups, joints=joints,
             carry=np.stack([np.concatenate(C[j]) for j in joints], 1), density=density, size=a.size,
             part=np.repeat(np.arange(len(low)), [len(p.v) for p in low]), names=names, strap=np.array(line))
    if a.low_only:
        return
    dense = {}
    for p in d.guard(True) + d.strap_parts(line, True):
        dense.setdefault(group_of(p), []).append(mirrored(p))
    keys = ["dish", "nick", "cut", "lip", "hole", "edge", "pull"]
    total = 0
    for g, ps in dense.items():
        base, V, F, A, M = 0, [], [], [], []
        for p in ps:
            V.append(p.v); F.append(p.triangles() + base); base += len(p.v)
            A.append(np.stack([p.attr.get(q, np.zeros(len(p.v))) for q in keys], 1).astype(np.float32))
            M.append(np.full(len(p.v), p.mat))
        total += sum(len(f) for f in F)
        np.savez(os.path.join(a.work, f"dense_{g}.npz"), v=np.concatenate(V).astype(np.float32), f=np.concatenate(F),
                 attr=np.concatenate(A), mat=np.concatenate(M), keys=keys)
    print(f"dense {total} triangles in {len(dense)} groups, {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
