"""Puts a generated piece (`meshy_low.py`) roughly where ours sits, for comparison pictures, and writes its maps as PNGs.

    python meshy_place.py LOW_DIR OUR_LOW.npz pitwarden/form.json OUT_DIR        (numpy, scipy, Pillow)

A generated model faces the picture's viewer, so it starts as the concept's camera sees ours; size, turn and shift then
come from the nearest points of the two surfaces, the strap left out."""
import json
import os
import sys

import numpy as np
from PIL import Image
from scipy.spatial import cKDTree

low_dir, ours, form, out = sys.argv[1:5]
os.makedirs(os.path.join(out, "maps"), exist_ok=True)
d, o = np.load(os.path.join(low_dir, "low.npz")), np.load(ours)
rng = np.random.default_rng(1)


def spread(v, f, n=20000):
    a, b, c = v[f[:, 0]], v[f[:, 1]], v[f[:, 2]]
    w = np.linalg.norm(np.cross(b - a, c - a), axis=1)
    i = rng.choice(len(f), n, p=w / w.sum())
    r = np.sort(rng.random((n, 2)), 1)
    return a[i] * r[:, :1] + b[i] * (r[:, 1:] - r[:, :1]) + c[i] * (1 - r[:, 1:])


keep = ~np.isin(o["f"][:, 0], np.flatnonzero(np.isin(o["part"], [i for i, n in enumerate(o["names"]) if str(n).startswith(("strap", "buckle", "pin"))])))
q = spread(o["v"], o["f"][keep][:, :3])
p = spread(d["v"], d["f"])
az, el, roll, *_ = json.load(open(form))["camera"]
back = np.array([-np.sin(az) * np.cos(el), -np.cos(az) * np.cos(el), np.sin(el)])
right = np.array([np.cos(az), -np.sin(az), 0])
up = np.cross(back, right)
up = up if up[2] > 0 else -up
r2, u2 = np.cos(roll) * right + np.sin(roll) * up, -np.sin(roll) * right + np.cos(roll) * up
view = np.stack([r2, -back, u2], 1)            # the generated model: x right, -y to the viewer, z up
best = None
tree = cKDTree(q)
for yaw in np.radians([-40, -20, 0, 20, 40]):
    for pitch in np.radians([-25, 0, 25]):
        cy, sy, cp, sp = np.cos(yaw), np.sin(yaw), np.cos(pitch), np.sin(pitch)
        R = view @ np.array([[cy, -sy, 0], [sy, cy, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, cp, -sp], [0, sp, cp]])
        s = np.linalg.norm(q - q.mean(0)) / np.linalg.norm(p - p.mean(0))
        t = q.mean(0) - s * R @ p.mean(0)
        for i in range(70):
            w = s * p @ R.T + t
            dist, j = tree.query(w)
            near = dist < max(np.quantile(dist, .72), .004)                   # its strap and its own shape stay out
            back_d, k = cKDTree(w).query(q)
            nb = back_d < np.quantile(back_d, .85)
            a, b = np.r_[p[near], p[k[nb]]], np.r_[q[j[near]], q[nb]]
            ca, cb = a.mean(0), b.mean(0)
            U, S, Vt = np.linalg.svd((b - cb).T @ (a - ca))
            D = np.diag([1, 1, np.sign(np.linalg.det(U @ Vt))])
            R = U @ D @ Vt
            s = (S * np.diag(D)).sum() / ((a - ca) ** 2).sum()
            t = cb - s * R @ ca
        e = np.sqrt((back_d[nb] ** 2).mean()) + np.sqrt((dist[near] ** 2).mean())
        if best is None or e < best[0]:
            best = (e, s, R, t, np.degrees(yaw), np.degrees(pitch))
e, s, R, t, *start = best
print(f"error {e * 1000:.1f} mm, size {s:.4f}, from start {start}")
# it moves as ours does: each place takes the joints of the nearest places on ours
v = s * d["v"] @ R.T + t
far, k = cKDTree(o["v"]).query(v, 6)
w = 1 / np.maximum(far, .003) ** 2
carry = np.einsum("nk,nkj->nj", w / w.sum(1, keepdims=True), o["carry"][k])
np.savez(os.path.join(out, "low.npz"), v=v, f=d["f"], st=d["st"], mat=d["mat"], carry=carry, joints=o["joints"])
m = np.load(os.path.join(low_dir, "maps.npz"))
for k in ("color", "normal", "orm"):
    x = m[k]
    for size in (2048, 1024):
        z = x.reshape(size, len(x) // size, size, len(x) // size, 3).mean((1, 3))
        if k == "normal":
            z = (z * 2 - 1) / np.linalg.norm(z * 2 - 1, axis=-1)[..., None] * .5 + .5
        Image.fromarray(np.round(np.clip(z, 0, 1) * 255).astype(np.uint8)).save(os.path.join(out, "maps", f"{k}_{size}.png"))
