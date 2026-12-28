"""Carries the finished set from her body to the man's: gladiator/carry_over.py's change of the skin, with this set's parts.

    python sunwarden/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

Cloth, mail, rope and leather follow the skin near them; a shoulder, the knee's guard, the splint, the head's band, every
stud and buckle moves whole. Charts, painted maps and weights stay hers. Writes OUT_ROOT/<piece>/{low.npz,normals.npy} and
OUT_ROOT/follow.json, for ship.py."""
import argparse
import importlib.util
import json
import os

import numpy as np

import base
from kitpose import B2G, G2B
from make_set import PIECES

_s = importlib.util.spec_from_file_location("pit_carry", os.path.join(base.HERE, "../gladiator/carry_over.py"))
pit = importlib.util.module_from_spec(_s)
_s.loader.exec_module(pit)
normals = pit.normals
# parts that keep their form together, by the starts of their names, each side by itself
WHOLE = {"pauldrons": [("dome", "plate_", "steel_stud"), ("cap",)], "breeches": [("knee_mail", "knee_frame", "knee_stud")], "splints": [("splint",)],
         "cowl": [("band",)]}
SMALL = ("stud", "buckle")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("out"); ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = pit.Body(), pit.Body(a.body)
    change = pit.Change(src, dst)
    follow = json.load(open(os.path.join(base.HERE, "follow.json")))
    moved = {}
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = np.concatenate([change(x, .040) for x in np.array_split(v, max(len(v) // 4000, 1))])
        done = np.zeros(len(v), bool)
        for heads in WHOLE.get(n, []):
            for side in (1, -1) if n != "cowl" else (0,):
                k = np.flatnonzero(np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith(heads)]) & (v[:, 0] * side >= 0))
                if len(k):
                    f = pit.as_one(v[k], q[k])
                    q[k], done[k] = f(v[k]), True
                    moved.update({j: f for j in joints if n == "pauldrons" and low["carry"][k][:, joints.index(j)].max() > .5})
        for i, name in enumerate(names):
            k = np.flatnonzero((low["part"] == i) & ~done)
            if len(k) and any(x in name for x in SMALL):
                q[k] = pit.as_one(v[k], q[k])(v[k])
        low["v"] = q
        for x in "lr":                               # a body without the shoulder's helper joint shares its part out as its own skin does
            j = f"shoulder_{x}"
            if j not in joints or j in dst.kit.joints:
                continue
            there = dst.carry(q)
            to = [k for k in (f"clavicle_{x}", f"upperarm_{x}") if k in there]
            part = np.stack([there[k] for k in to], 1) + 1e-6
            part *= (low["carry"][:, joints.index(j)] / part.sum(1))[:, None]
            for m, k in enumerate(to):
                if k not in joints:
                    joints.append(k)
                    low["carry"] = np.c_[low["carry"], np.zeros(len(v))]
                low["carry"][:, joints.index(k)] += part[:, m]
            low["carry"] = np.delete(low["carry"], joints.index(j), 1)
            joints.remove(j)
        low["joints"] = np.array(joints)
        os.makedirs(os.path.join(a.out, n), exist_ok=True)
        np.savez(os.path.join(a.out, n, "low.npz"), **low)
        np.save(os.path.join(a.out, n, "normals.npy"), normals(q, low["f"]).astype(np.float32))
        if not os.path.exists(os.path.join(a.out, n, "maps")):
            os.symlink(os.path.abspath(os.path.join(a.root, n, "maps")), os.path.join(a.out, n, "maps"))
        print(n, "moved", np.round((q - v).mean(0) * 1000, 1), "mm; size", np.round(np.ptp(q, 0) / np.ptp(v, 0), 3), flush=True)
    for f in follow["joints"]:
        p = np.array(f["pivot"])[None] @ G2B[:3, :3].T
        f["pivot"] = np.round((moved.get(f["name"], change)(p) @ B2G[:3, :3].T)[0], 4).tolist()
    with open(os.path.join(a.out, "follow.json"), "w") as h:
        json.dump(follow, h, indent=1)


if __name__ == "__main__":
    main()
