"""How far neighboring fingers are apart, bare and in a set's gloves: at rest, over every clip and in every weapon's hold.

    python check_fingers.py [SET ...] [--bodies human-female,human-male]        (numpy, scipy)

For each pair of neighbors the least distance (mm) from one finger's skin to the other's; negative: one is that far inside
the other. Counted from the second joint on, where no web joins them. At rest and playing are told apart, for no clip
shows the hand flat. In a fist the fingers lie against each other, so a few millimeters are pressed in on any hand."""
import argparse
import os
import tomllib

import numpy as np
from scipy.spatial import cKDTree

from kitpose import G2B, KIT_ID, REPO, Kit, accessor, read_glb

DEEP = .012                       # no finger is thicker than twice this: a point farther off is beyond the other finger, not in it
FINGERS = "index", "middle", "ring", "pinky"


class Skin:
    """Points of a hand's surface, their way out and what they ride."""

    def __init__(self, kit, path=None):
        if path:
            doc, blob = read_glb(path)
            p, = doc["meshes"][0]["primitives"]
            get = lambda k: accessor(doc, blob, p["attributes"][k]).astype(float)
            v, t, w = get("POSITION"), accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3), get("WEIGHTS_0")
            names, j = [doc["nodes"][i]["name"].removeprefix("gear:") for i in doc["skins"][0]["joints"]], get("JOINTS_0").astype(int)
        else:
            v, t, j, w, _ = kit.mesh("Body_Hands")
            names = kit.joints
        W = np.zeros((len(v), len(names)))
        np.add.at(W, (np.arange(len(v))[:, None], j), w / w.sum(1, keepdims=True))
        self.names, self.v, self.t, self.W = names, v, t, W
        main = np.array(names)[W.argmax(1)]
        self.of = {(f, s): t[np.isin(main[t], [f"{f}_{i}_{s}" for i in ("02", "03", "04_leaf")]).all(1)] for f in FINGERS for s in "lr"}

    def at(self, M):
        A = np.stack([M[n] if n in M else np.eye(4) for n in self.names])[:, :3]
        return np.einsum("vk,kij,vj->vi", self.W, A, np.c_[self.v, np.ones(len(self.v))])


def spread(v, t):
    q = v[t]
    n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
    w = np.array([(1, 1, 1), (4, 1, 1), (1, 4, 1), (1, 1, 4), (1, 1, 0), (0, 1, 1), (1, 0, 1)], float)
    w /= w.sum(1, keepdims=True)
    return np.einsum("wk,tkj->wtj", w, q).reshape(-1, 3), np.tile(n, (len(w), 1))


def apart(skin, v):
    out = {}
    for s in "lr":
        P = {f: spread(v, skin.of[f, s]) for f in FINGERS}
        for a, b in zip(FINGERS, FINGERS[1:]):
            d, i = cKDTree(P[b][0]).query(P[a][0])
            side = ((P[a][0] - P[b][0][i]) * P[b][1][i]).sum(1)
            out[f"{a}-{b}"] = min(out.get(f"{a}-{b}", 9.), float(np.where((side < -.7 * d) & (d < DEEP), -d, d).min()))
    return out


def poses(kit):
    yield "rest", kit.local()
    for c in kit.clips:
        for t in kit.frames(c, 4):
            yield c, kit.local(c, t)
    with open(os.path.join(REPO, "assets/data/weapon_holds.toml"), "rb") as f:
        holds = tomllib.load(f)
    for weapon, h in holds.items():
        L = kit.local("kit/Idle", 0.)
        for s in "lr":
            for n, q in h[kit.id][s]["fingers"].items():
                if n in L:
                    L[n][1] = np.array(q)
        yield f"hold {weapon}", L


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sets", nargs="*"); ap.add_argument("--bodies", default="human-female,human-male")
    a = ap.parse_args()
    for body in a.bodies.split(","):
        kit = Kit(body)
        skins = {"bare": Skin(kit)}
        for s in a.sets:
            path = os.path.join(REPO, "assets/gear", s, KIT_ID[body], "hands.glb")
            if os.path.exists(path):
                skins[s] = Skin(kit, path)
        worst = {}
        for name, L in poses(kit):
            M = kit.skinning(L)
            for k, skin in skins.items():
                if any(not len(t) for t in skin.of.values()):
                    worst[k] = None                                      # bare fingers
                    continue
                for pair, d in apart(skin, skin.at(M)).items():
                    e = worst.setdefault(k, {}).setdefault((pair, "rest" if name == "rest" else "hold" if name.startswith("hold") else "clips"), (9., ""))
                    if d < e[0]:
                        worst[k][pair, "rest" if name == "rest" else "hold" if name.startswith("hold") else "clips"] = d, name
        for k, w in worst.items():
            print(body, k, "fingers are bare" if w is None else "; ".join(f"{p} {when} {d * 1000:.1f}" + (f" ({n})" if when == "clips" else "") for (p, when), (d, n) in w.items()))


if __name__ == "__main__":
    main()
