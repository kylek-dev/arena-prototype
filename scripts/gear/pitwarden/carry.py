"""Carries the finished guard from the source body to another one.

    python carry.py WORK_DIR OUT_DIR --body human-male [--limit 0.0045]        (numpy, scipy)

The bodies share their vertices one for one, so the shoulder's own vertices say how much larger the other shoulder is
and where it sits: one size and one shift, no stretching, so rims, rivets and hammer marks keep their proportions. It
then grows by the least that keeps every clip of that body as clear as `--limit` asks. The strap is laid anew
over the other trunk; charts and painted maps stay the source body's. Writes OUT_DIR/low.npz, normals.npy, follow.json."""
import argparse
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build
import design as d
import fit_follow as ff
from kitpose import B2G, Kit

NEAR = .16                    # the shoulder: skin this near the plates' pivot


def shoulder(src, dst, pivot):
    """Size and shift (glTF space) that carry the source shoulder onto the other's, least squares."""
    a, b = [], []
    for r in ff.SKIN:
        va, _, j, w, _ = src.mesh(r)
        vb = dst.mesh(r)[0]
        assert len(va) == len(vb), f"{r}: the bodies' vertices differ"
        ok = np.linalg.norm(va - pivot, axis=1) < NEAR
        a.append(va[ok]); b.append(vb[ok])
    a, b = np.concatenate(a), np.concatenate(b)
    ca, cb = a.mean(0), b.mean(0)
    return np.linalg.norm(b - cb) / np.linalg.norm(a - ca), ca, cb


def normals(v, f):
    """Smooth vertex normals, each face counting by its angle, as Blender makes them."""
    n = np.zeros_like(v)
    t = np.concatenate([f[:, [0, 1, 2]], f[:, [0, 2, 3]]])
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    c = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    c /= np.maximum(np.linalg.norm(c, axis=1), 1e-20)[:, None]
    for i in range(3):
        p, q = v[t[:, (i + 1) % 3]] - v[t[:, i]], v[t[:, (i + 2) % 3]] - v[t[:, i]]
        cos = (p * q).sum(1) / np.maximum(np.linalg.norm(p, axis=1) * np.linalg.norm(q, axis=1), 1e-20)
        np.add.at(n, t[:, i], c * np.arccos(np.clip(cos, -1, 1))[:, None])
    return n / np.maximum(np.linalg.norm(n, axis=1), 1e-20)[:, None]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("work")
    ap.add_argument("out")
    ap.add_argument("--body", default="human-male")
    ap.add_argument("--limit", type=float, default=.0045, help="deepest the fit check may find (m, 2 mm of it clearance)")
    ap.add_argument("--most", type=float, default=1.16)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    follow = json.load(open(os.path.join(ff.HERE, "follow.json")))["joints"]
    follow = [r for r in follow if "bone" in r]              # the guard's own, not the belt's strips
    pivot = np.array(follow[0]["pivot"])
    src, dst = Kit(build.SOURCE), Kit(a.body)
    size, ca, cb = shoulder(src, dst, pivot)
    x = np.r_[pivot, np.ravel([r["gains"] for r in follow])]
    lin, seen = ff.lining(), ff.moments(dst)
    print(f"the shoulder is {size:.3f} times the source's")
    best = None
    for grow in np.arange(1.0, a.most + 1e-6, .02):
        s = size * grow
        at = cb + size * (pivot - ca)                       # it grows about the pivot
        back = [(c, t, (v - at) / s + pivot, w) for c, t, v, w in seen]
        e = ff.depth(x, back, lin) * s
        i = np.unravel_index(e.argmax(), e.shape)
        print(f"  grown {grow:.2f}: deepest {e.max() * 1000:.1f} mm in {seen[i[0]][0]} at {seen[i[0]][1]:.2f} s, part {i[1]}; "
              f"{int((e.max(1) > a.limit).sum())} of {len(seen)} moments past the limit", flush=True)
        n = int((e.max(1) > a.limit).sum())
        if best is None or n < best[0]:
            best = (n, s, at)
        if n == 0:
            break
    _, s, at = best
    print(f"taken: {s:.3f} times the source piece")
    # the same change in the design's space (mirrored, Blender axes)
    m = np.array([-1, 1, 1])
    G = B2G[:3, :3]
    there = lambda v: ((v * m @ G.T - pivot) * s + at) @ G * m
    here = lambda v: (((v * m) @ G.T - at) / s + pivot) @ G * m
    v, t = build.torso(a.body)
    line = d.strap_line((here(v), t))
    parts = d.strap_parts(line, False)
    for p in parts:
        p.v = there(p.v)
    line = (there(line[0]), line[1])
    parts = [build.mirrored(p) for p in build.ride_the_body(parts, line, a.body)]
    low = dict(np.load(os.path.join(a.work, "low.npz")))
    names = [str(n) for n in low["names"]]
    old = [str(j) for j in low["joints"]]
    joints = sorted({j for p in parts for j in p.carry} | {j for j in old if j.startswith("guard_")})
    carry = np.zeros((len(low["v"]), len(joints)))
    for i, j in enumerate(old):
        if j in joints:
            carry[:, joints.index(j)] = low["carry"][:, i]
    vv = there(low["v"] * m) * m
    for p in parts:
        k = np.flatnonzero(low["part"] == names.index(p.name))
        assert len(k) == len(p.v), p.name
        vv[k] = p.v
        carry[k] = 0
        for j, w in p.carry.items():
            carry[k, joints.index(j)] = w
    low.update(v=vv, carry=carry, joints=joints, strap=np.array(line))
    np.savez(os.path.join(a.out, "low.npz"), **low)
    was = np.load(os.path.join(a.work, "normals.npy"))
    n0, n1 = normals(np.load(os.path.join(a.work, "low.npz"))["v"], low["f"]), normals(vv, low["f"])
    off = np.degrees(np.arccos(np.clip((n0 * was).sum(1), -1, 1)))
    print(f"normals made here against Blender's on the source: {off.max():.2f} degrees at most")
    np.save(os.path.join(a.out, "normals.npy"), n1.astype(np.float32))
    for r in follow:
        r["pivot"] = np.round(at, 4).tolist()
    with open(os.path.join(a.out, "follow.json"), "w") as f:
        json.dump(dict(joints=follow, size=float(s)), f, indent=1)


if __name__ == "__main__":
    main()
