"""Writes a piece's two meshes where bake.py, paint.py, export.py and shoot.py look for them."""
import os

import numpy as np

import smithkit as k

# how far from the game mesh the bake looks for the dense one, by material (metres)
REACH = {k.STEEL: .0052, k.BRONZE: .0038, k.OXBLOOD: .0060, k.BROWN: .0065, k.IRON: .0014, k.THREADS: .0012, k.CLOTH: .007}
KEYS = ["dish", "nick", "cut", "lip", "hole", "edge", "pull"]


def save_low(parts, work, size, line=None, calm=0.0, open_={}):
    """low.npz: every part of the game mesh in one, its texture sheet laid out. `line`: the main strap's (points,
    outward), for the grain of brown leather. `calm` 0 to 1: how far the
    steel's clouds are quieted, for large flat plates. `open_`: {start of a group's name: starts of the groups that do not
    shade it, because they move away from it}."""
    os.makedirs(work, exist_ok=True)
    density = k.pack(parts, size, margin=max(size // 512, 2))
    print(f"{os.path.basename(work)}: {k.tri_count(parts)} triangles; {density / 100:.1f} px/cm at {size}")
    groups, joints = sorted({p.group for p in parts}), sorted({j for p in parts for j in p.carry})
    base, V, F, C = 0, [], [], []
    for p in parts:
        V.append(p.v); F.append(p.f + base); base += len(p.v)
        C.append(np.stack([np.broadcast_to(p.carry.get(j, 0.), (len(p.v),)) for j in joints], 1))
    if line is None:
        z = np.linspace(1.8, 0, 200)
        line = np.c_[0 * z, 0 * z, z], np.tile([0., -1, 0], (200, 1))
    np.savez(os.path.join(work, "low.npz"), v=np.concatenate(V), f=np.concatenate(F), st=np.concatenate([p.st for p in parts]),
             group=np.concatenate([np.full(len(p.f), groups.index(p.group)) for p in parts]),
             mat=np.concatenate([np.full(len(p.f), p.mat) for p in parts]), groups=groups, joints=joints,
             carry=np.concatenate(C), density=density, calm=calm,
             ao_from=np.array([[not any(g.startswith(x) and q != g and any(q.startswith(y) for y in ys) for x, ys in open_.items())
                                for q in groups] for g in groups]),
             # which other piece hides a face for good (0 none): shown or not by the wearer's other slots
             under=np.concatenate([getattr(p, "under", np.zeros(len(p.f), int)) for p in parts]),
             reach=[.0014 if g == "rivets" else REACH[next(p.mat for p in parts if p.group == g)] for g in groups], size=size,
             part=np.repeat(np.arange(len(parts)), [len(p.v) for p in parts]), names=[p.name for p in parts], strap=np.array(line))


def save_dense(parts, work):
    """dense_<group>.npz: the smith's marks, one file a bake group."""
    for old in os.listdir(work):
        if old.startswith("dense_"):
            os.remove(os.path.join(work, old))
    dense, total = {}, 0
    for p in parts:
        dense.setdefault(p.group, []).append(p)
    for g, ps in dense.items():
        base, V, F, A, M = 0, [], [], [], []
        for p in ps:
            V.append(p.v); F.append(p.triangles() + base); base += len(p.v)
            A.append(np.stack([p.attr.get(q, np.zeros(len(p.v))) for q in KEYS], 1).astype(np.float32))
            M.append(np.full(len(p.v), p.mat))
        total += sum(map(len, F))
        np.savez(os.path.join(work, f"dense_{g}.npz"), v=np.concatenate(V).astype(np.float32), f=np.concatenate(F),
                 attr=np.concatenate(A), mat=np.concatenate(M), keys=KEYS)
    print(f"dense {total} triangles in {len(dense)} groups")
