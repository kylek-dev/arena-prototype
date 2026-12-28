"""The Sunface Hammer as it hangs on the back (held_weapon.rs, back_transform), as a piece shoot.py can draw, and how
far it cuts into the set at rest.

    python sunwarden/hammer.py WORK_ROOT TILT LEAN ROLL X Y Z    (the pose in assets/data)  -> WORK_ROOT/hammer_back"""
import os
import sys

import base  # noqa: F401  (finds the shared tools)
import numpy as np
from kitpose import G2B, REPO, Kit, accessor, read_glb
from PIL import Image
from scipy.spatial import cKDTree

PIECES = "tunic breeches hauberk girdle pauldrons cowl".split()


def hung(tilt, lean, roll, *grip):
    s, c, ls, lc = (f(np.radians(a)) for a in (tilt, lean) for f in (np.sin, np.cos))
    tip = np.array([s, -c, 0]) * lc + np.array([0, 0, ls])
    flat = np.array([0, 0, -1.]) + tip * tip[2]
    flat /= np.linalg.norm(flat)
    a = -np.radians(roll)
    turn = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = np.stack([flat, tip, np.cross(flat, tip)], 1) @ turn, np.array(grip) * [-1, 1, 1]
    return m


def main(root, *pose):
    kit = Kit("human-female")
    doc, blob = read_glb(os.path.join(REPO, "assets/weapons/sunwarden-hammer/sunwarden-hammer.glb"))
    V, U, T, n = [], [], [], 0
    for p in (p for m in doc["meshes"] for p in m["primitives"]):
        V.append(accessor(doc, blob, p["attributes"]["POSITION"]).astype(float))
        U.append(accessor(doc, blob, p["attributes"]["TEXCOORD_0"]).astype(float))
        T.append(accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + n)
        n += len(V[-1])
    V, U, T = map(np.concatenate, (V, U, T))
    m = kit.rest_world()["socket_back"] @ hung(*map(float, pose))
    v = (V @ m[:3, :3].T + m[:3, 3]) @ G2B[:3, :3].T
    out = os.path.join(root, "hammer_back")
    os.makedirs(out + "/maps", exist_ok=True)
    np.savez(out + "/low.npz", v=v, f=T, st=(U * [1, -1] + [0, 1])[T], mat=np.full(len(T), 4), joints=["spine_03"], carry=np.ones((len(v), 1)), names=["hammer"], part=np.zeros(len(v), int))
    print("hammer from", v.min(0).round(3), "to", v.max(0).round(3))
    for piece in PIECES:                   # how deep its points lie in the set, seen from behind
        d = np.load(f"{root}/{piece}/low.npz")
        c = d["v"][d["f"]].mean(1)
        c = c[c[:, 1] > .02]
        far, i = cKDTree(c[:, [0, 2]]).query(v[:, [0, 2]], k=6)
        deep = np.where(far < .012, c[i, 1], -9).max(1) - v[:, 1]
        k = deep.argmax()
        print(f"{piece:10s} {deep[k] * 1000:6.1f} mm at {v[k].round(3)}")


if __name__ == "__main__":
    main(*sys.argv[1:])
