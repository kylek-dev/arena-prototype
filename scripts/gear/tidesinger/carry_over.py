"""Carries the finished set from her body to the man's: sunwarden/carry_over.py's change of the skin, with this set's parts.

    python tidesinger/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

Cloth, mail and leather follow the skin near them; a shoulder guard, a knee plate, a bracer's plate, the clasp and every buckle
keep their form. The circlet is made on his own head, the gloves on his own hands. Charts, painted maps and weights stay hers. Writes
OUT_ROOT/<piece>/{low.npz,normals.npy} and OUT_ROOT/follow.json, for ship.py."""
import argparse
import importlib.util
import json
import os

import numpy as np

import tide
import circlet
import seagloves
from kitpose import B2G, G2B
from make_set import PIECES
from on_hands import on_hands

_s = importlib.util.spec_from_file_location("ash_carry", os.path.join(tide.HERE, "../sunwarden/carry_over.py"))
ash = importlib.util.module_from_spec(_s)
_s.loader.exec_module(ash)
pit = ash.pit
WHOLE = {"shellguards": [("dome", "plate_")], "seatrousers": [("knee", "knee_rim")], "armguards": [("plate",)], "mailcoat": [("clasp",)], "seabelt": [("buckle",)]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("out"); ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = pit.Body(), pit.Body(a.body)
    change = pit.Change(src, dst)
    follow = json.load(open(os.path.join(tide.HERE, "follow.json")))
    moved, hers, his = {}, ash.skin(src), ash.skin(dst)
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = np.concatenate([change(x, .040) for x in np.array_split(v, max(len(v) // 4000, 1))])
        done = np.full(len(v), n == "circlet")
        if n == "circlet":                           # made anew on his own head
            q = np.concatenate([p.v for p in circlet.parts(False, dst)])
        if n == "seagloves":
            q, done[:] = on_hands(v, low["skin"] if "skin" in low else seagloves.under(src), src, dst, change), True
        for heads in WHOLE.get(n, []):
            sides = [np.ones(len(v), bool)] if n in ("mailcoat", "seabelt") else [v[:, 0] * s >= 0 for s in (1, -1)]
            for side in sides:
                k = np.flatnonzero(np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith(heads) and "strap" not in m]) & side)
                f = pit.as_one(v[k], q[k])
                q[k], done[k] = f(v[k]), True
                moved.update({j: f for j in joints if n == "shellguards" and low["carry"][k][:, joints.index(j)].max() > .5 and j.startswith("shell_")})
        for i, name in enumerate(names):             # a buckle and its pin
            k = np.flatnonzero((low["part"] == i) & ~done)
            if len(k) and "buckle" in name:
                q[k] = pit.as_one(v[k], q[k])(v[k])
        if n in ("seacoat", "seatrousers"):
            w = ash.off_skin(v, q, low["f"], hers, his)
            if n == "seacoat":                       # the forearm alone: above it the mail and the guards lie on the sleeve
                w = q + (w - q) * (pit.smooth(v[:, 2], 1.20, 1.16) * pit.smooth(np.abs(v[:, 0]), .24, .27))[:, None]
                x = np.abs(w[:, 0])              # beside the collar his neck widens and came through in the landing
                w = w + his(w)[1] * (.004 * pit.smooth(x, .050, .070) * pit.smooth(x, .140, .115) * pit.smooth(w[:, 2], 1.500, 1.535) * pit.smooth(w[:, 1], -.030, .010))[:, None]
            print(n, "lifted off his skin, at most", round(float(np.linalg.norm(w - q, axis=1).max()) * 1000, 1), "mm")
            q = w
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
        np.save(os.path.join(a.out, n, "normals.npy"), ash.normals(q, low["f"]).astype(np.float32))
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
