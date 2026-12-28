"""Her two daggers as pieces shoot.py can draw, in her hands and crossed on her back, where the client puts them
(crates/arena-client/src/held_weapon.rs, assets/data/weapon_holds.toml; the hold's finger turns are left out).

    python nightblade/daggers.py WORK_ROOT        -> WORK_ROOT/dagger_hand, WORK_ROOT/dagger_back"""
import os
import sys
import tomllib

import leather  # noqa: F401  (finds the shared tools)
import numpy as np
from kitpose import G2B, REPO, Kit, accessor, quat_mat, read_glb
from PIL import Image

BACK = {"r": (24.8, 6.5, -15.0, (.098, .182, -.0297), -1.), "l": (23.9, -3.1, 1.3, (.139, .183, -.008), 1.)}


def on_back(side):
    tilt, lean, roll, grip, out = BACK[side]
    s, c, ls, lc = np.sin(np.radians(tilt)), np.cos(np.radians(tilt)), np.sin(np.radians(lean)), np.cos(np.radians(lean))
    tip = np.array([-out * s, -c, 0]) * lc + np.array([0, 0, ls])
    flat = np.array([0, 0, -1.]) - tip * -tip[2]
    flat /= np.linalg.norm(flat)
    a = out * np.radians(roll)
    turn = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = np.stack([flat, tip, np.cross(flat, tip)], 1) @ turn, np.array(grip) * [out, 1, 1]
    return m


def main(root):
    kit = Kit("human-female")
    doc, blob = read_glb(os.path.join(REPO, "assets/weapons/moonlit-voidblade/moonlit-voidblade.glb"))
    V, U, T, base = [], [], [], 0
    for m in doc["meshes"]:
        p = m["primitives"][0]
        V.append(accessor(doc, blob, p["attributes"]["POSITION"]).astype(float)); U.append(accessor(doc, blob, p["attributes"]["TEXCOORD_0"]).astype(float))
        T.append(accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + base)
        base += len(V[-1])
    V, U, T = map(np.concatenate, (V, U, T))
    holds = tomllib.load(open(os.path.join(REPO, "assets/data/weapon_holds.toml"), "rb"))["moonlit-voidblade"]["meshy-human-female"]
    for name in ("hand", "back"):
        v, f, carry = [], [], []
        for i, s in enumerate("rl"):
            if name == "hand":
                m = np.eye(4)
                q = np.array(holds[s]["rotation"])
                m[:3, :3], m[:3, 3] = quat_mat(q / np.linalg.norm(q)), holds[s]["translation"]
                m, joints = kit.rest_world()[f"socket_weapon_{s}"] @ m, ["hand_r", "hand_l"]
            else:
                m, joints = kit.rest_world()["socket_back"] @ on_back(s), ["spine_03", "pelvis"]
            v.append((V @ m[:3, :3].T + m[:3, 3]) @ G2B[:3, :3].T)
            f.append(T + i * len(V))
            carry.append(np.tile([1. - i, i] if name == "hand" else [1., 0], (len(V), 1)))
        f = np.concatenate(f)
        st = np.tile(U * [1, -1] + [0, 1], (2, 1))[f]
        out = os.path.join(root, "dagger_" + name)
        os.makedirs(out + "/maps", exist_ok=True)
        np.savez(out + "/low.npz", v=np.concatenate(v), f=f, st=st, mat=np.full(len(f), 4), joints=joints, carry=np.concatenate(carry), names=["dagger"], part=np.zeros(2 * len(V), int))
        if name == "back":                             # and as they lie over the hood
            import jacket
            d = dict(np.load(out + "/low.npz"))
            n_ = kit.rest_world()["socket_back"][:3, :3] @ [0, 0, -1.] @ G2B[:3, :3].T
            np.savez(out + "/over.npz", **{**d, "v": d["v"] + n_ * jacket.TELLS["behind"]})
        for i, n in ((0, "normal"), (1, "color")):
            b = doc["bufferViews"][doc["images"][i]["bufferView"]]
            open(f"{out}/maps/{n}.jpg", "wb").write(blob[b.get("byteOffset", 0):b.get("byteOffset", 0) + b["byteLength"]])
            Image.open(f"{out}/maps/{n}.jpg").convert("RGB").save(f"{out}/maps/{n}.png")
        Image.new("RGB", (8, 8), (255, 128, 0)).save(f"{out}/maps/orm.png")
        print(out)


if __name__ == "__main__":
    main(sys.argv[1])
