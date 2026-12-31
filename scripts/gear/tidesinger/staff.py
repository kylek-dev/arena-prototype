"""The bell staff as it hangs on the back (held_weapon.rs, back_transform), as a piece shoot.py can draw, and how far it
stands off the set, at rest and moving.

    python tidesinger/staff.py WORK_ROOT        -> WORK_ROOT/staff_back/low.npz"""
import json
import os
import sys
import tomllib

import shellguards
import tide
import numpy as np
from hammer import hung
from kitpose import G2B, REPO, Kit, accessor, read_glb
from PIL import Image
from scipy.spatial import cKDTree

PIECES = "seacoat mailcoat seabelt shellguards seatrousers circlet".split()


def main(root):
    kit = Kit("human-female")
    b = tomllib.load(open(os.path.join(REPO, "assets/data/visuals/weapons.toml"), "rb"))["weapons"]["tidesinger-bell-staff"]["back"]
    doc, blob = read_glb(os.path.join(REPO, "assets/weapons/tidesinger-bell-staff/tidesinger-bell-staff.glb"))
    V, U, T, n = [], [], [], 0
    for p in (p for m in doc["meshes"] for p in m["primitives"]):
        V.append(accessor(doc, blob, p["attributes"]["POSITION"]).astype(float))
        U.append(accessor(doc, blob, p["attributes"]["TEXCOORD_0"]).astype(float))
        T.append(accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + n)
        n += len(V[-1])
    V, U, T = map(np.concatenate, (V, U, T))
    m = kit.rest_world()["socket_back"] @ hung(b.get("tilt", 25), b.get("lean", 0), b.get("roll", 0), *b["grip"])
    v = V @ m[:3, :3].T + m[:3, 3] + shellguards.TELLS["behind"] * (kit.rest_world()["socket_back"][:3, :3] @ [0, 0, -1.])
    out = os.path.join(root, "staff_back")
    os.makedirs(out + "/maps", exist_ok=True)
    bone = kit.nodes[kit.above[kit.at["socket_back"]]]["name"]
    np.savez(f"{out}/low.npz", v=v @ G2B[:3, :3].T, f=T, st=(U * [1, -1] + [0, 1])[T], mat=np.full(len(T), 4), joints=[bone], carry=np.ones((len(v), 1)), names=["staff"], part=np.zeros(len(v), int))
    pbr = doc["materials"][0]["pbrMetallicRoughness"]
    for name, t in (("color", pbr.get("baseColorTexture")), ("normal", doc["materials"][0].get("normalTexture")), ("orm", pbr.get("metallicRoughnessTexture"))):
        if t:
            q = doc["bufferViews"][doc["images"][doc["textures"][t["index"]].get("source", t["index"])]["bufferView"]]
            s = q.get("byteOffset", 0)
            open(f"{out}/maps/{name}.bin", "wb").write(blob[s:s + q["byteLength"]])
            Image.open(f"{out}/maps/{name}.bin").convert("RGB").save(f"{out}/maps/{name}.png")
        else:
            Image.new("RGB", (8, 8), {"color": (150, 150, 150), "normal": (128, 128, 255), "orm": (255, 128, 0)}[name]).save(f"{out}/maps/{name}.png")
    follow = json.load(open(os.path.join(tide.HERE, "follow.json")))["joints"]
    P = {p: dict(np.load(f"{root}/{p}/low.npz")) for p in PIECES}
    near = v[::max(1, len(v) // 5000)]
    print("mm from the staff to the nearest point of each piece; and how far a piece stands past the staff's near side where they meet (over 0: it cuts)")
    for clip in [None, "kit/Move_Forward", "kit/Idle", "kit/Strafe_Left", "kit/Strafe_Right", "kit/Move_Backward", "kit/Jump_Land"]:
        if clip and clip not in kit.clips:
            continue
        line = {}
        for t in [0.] if clip is None else np.linspace(0, kit.clips[clip][1], 9):
            M = kit.skinning(kit.local(clip, t), follow)
            h = np.c_[near, np.ones(len(near))] @ M[bone].T[:, :3]
            away = M[bone][:3, :3] @ kit.rest_world()["socket_back"][:3, :3] @ [0, 0, -1.]
            x = np.cross(away, [0, 1., 0]); x /= np.linalg.norm(x)
            E = np.stack([x, np.cross(away, x), away], 1)
            for p, d in P.items():
                A = np.stack([M[str(j)] for j in d["joints"]])[:, :3]
                q = np.einsum("vk,kij,vj->vi", d["carry"] / d["carry"].sum(1, keepdims=True), A, np.c_[d["v"] @ G2B[:3, :3], np.ones(len(d["v"]))])
                q = np.concatenate([q, q[d["f"]].mean(1)])
                g = cKDTree(q).query(h)[0].min()
                r, i = cKDTree(q @ E[:, :2]).query(h @ E[:, :2], k=6)
                deep = (np.where(r < .010, (q @ E[:, 2])[i], -9).max(1) - h @ E[:, 2]).max()
                a = line.get(p, (9, -9))
                line[p] = min(a[0], g), max(a[1], deep)
        print(f"{clip or 'rest':24s}" + "  ".join(f"{p} {a * 1000:.0f}/{b * 1000:.0f}" for p, (a, b) in line.items()), flush=True)


if __name__ == "__main__":
    main(sys.argv[1])
