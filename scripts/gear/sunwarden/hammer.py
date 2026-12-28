"""The Sunface Hammer as it hangs on the back (held_weapon.rs, back_transform), as a piece shoot.py can draw, and how
far it cuts into the set while she stands and moves.

    python sunwarden/hammer.py WORK_ROOT [--behind METRES]        -> WORK_ROOT/hammer_back/low.npz, and over.npz moved out by `behind`"""
import argparse
import json
import os
import tomllib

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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("--behind", type=float)
    a = ap.parse_args()
    if a.behind is None:
        import hauberk
        a.behind = hauberk.TELLS["behind"]
    kit = Kit("human-female")
    b = tomllib.load(open(os.path.join(REPO, "assets/data/visuals/weapons.toml"), "rb"))["weapons"]["sunwarden-hammer"]["back"]
    doc, blob = read_glb(os.path.join(REPO, "assets/weapons/sunwarden-hammer/sunwarden-hammer.glb"))
    V, U, T, n = [], [], [], 0
    for p in (p for m in doc["meshes"] for p in m["primitives"]):
        V.append(accessor(doc, blob, p["attributes"]["POSITION"]).astype(float))
        U.append(accessor(doc, blob, p["attributes"]["TEXCOORD_0"]).astype(float))
        T.append(accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + n)
        n += len(V[-1])
    V, U, T = map(np.concatenate, (V, U, T))
    socket = kit.rest_world()["socket_back"]
    m = socket @ hung(b.get("tilt", 25), b.get("lean", 0), b.get("roll", 0), *b["grip"])
    v = V @ m[:3, :3].T + m[:3, 3]
    away = socket[:3, :3] @ [0, 0, -1.]
    out = os.path.join(a.root, "hammer_back")
    os.makedirs(out + "/maps", exist_ok=True)
    bone = kit.nodes[kit.above[kit.at["socket_back"]]]["name"]
    for name, x in (("low", 0), ("over", a.behind)):
        np.savez(f"{out}/{name}.npz", v=(v + x * away) @ G2B[:3, :3].T, f=T, st=(U * [1, -1] + [0, 1])[T], mat=np.full(len(T), 4), joints=[bone], carry=np.ones((len(v), 1)), names=["hammer"], part=np.zeros(len(v), int))
    for i, im in enumerate(doc.get("images", [])):
        q = doc["bufferViews"][im["bufferView"]]
        open(f"{out}/maps/{i}.bin", "wb").write(blob[q.get("byteOffset", 0):q.get("byteOffset", 0) + q["byteLength"]])
    pbr = doc["materials"][0]
    for name, t in (("color", pbr["pbrMetallicRoughness"].get("baseColorTexture")), ("normal", pbr.get("normalTexture")), ("orm", pbr["pbrMetallicRoughness"].get("metallicRoughnessTexture"))):
        if t:
            Image.open(f"{out}/maps/{doc['textures'][t['index']].get('source', t['index'])}.bin").convert("RGB").save(f"{out}/maps/{name}.png")
        else:
            Image.new("RGB", (8, 8), {"color": (150, 150, 150), "normal": (128, 128, 255), "orm": (255, 128, 0)}[name]).save(f"{out}/maps/{name}.png")
    follow = json.load(open(os.path.join(base.HERE, "follow.json")))["joints"]
    P = {p: dict(np.load(f"{a.root}/{p}/low.npz")) for p in PIECES}
    some = v[::max(1, len(v) // 4000)]
    print(f"on {bone}; needed behind (mm) so that nothing of the set lies outside the hammer's near side")
    for clip in [None] + [c for c in kit.clips if not c.endswith("_Upper") and c.split("/")[0] in ("kit", "runs", "stances")]:
        worst = {}
        for t in [0.] if clip is None else np.linspace(0, kit.clips[clip][1], 7):
            M = kit.skinning(kit.local(clip, t), follow)
            h, w = np.c_[some, np.ones(len(some))] @ M[bone].T, M[bone][:3, :3] @ away
            h = h[:, :3]
            x = np.cross(w, [0, 1., 0]); x /= np.linalg.norm(x)
            E = np.stack([x, np.cross(w, x), w], 1)                     # across, up, and away from her back
            for p, d in P.items():
                A = np.stack([M[str(j)] for j in d["joints"]])[:, :3]
                q = np.einsum("vk,kij,vj->vi", d["carry"] / d["carry"].sum(1, keepdims=True), A, np.c_[d["v"] @ G2B[:3, :3], np.ones(len(d["v"]))])
                q = q[d["f"]].mean(1) @ E
                r, i = cKDTree(q[:, :2]).query(h @ E[:, :2], k=8)
                deep = np.where(r < .014, q[i, 2], -9).max(1) - h @ E[:, 2]
                worst[p] = max(worst.get(p, -999), deep.max() * 1000)
        print(f"{clip or 'rest':26s}" + "  ".join(f"{p} {x:5.0f}" for p, x in worst.items()), flush=True)


if __name__ == "__main__":
    main()
