"""Carries the finished set from her body to the man's: gladiator/carry_over.py's change of the skin, with this set's parts.

    python sunwarden/carry_over.py WORK_ROOT OUT_ROOT [--body human-male]        (numpy, scipy)

Cloth, mail, rope and leather follow the skin near them; a shoulder, the knee's guard, the splint, every
stud and buckle moves whole. The brow band is made on his own head. Charts, painted maps and weights stay hers. Writes OUT_ROOT/<piece>/{low.npz,normals.npy} and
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
WHOLE = {"pauldrons": [("dome", "plate_", "steel_stud"), ("cap",)], "breeches": [("knee_mail", "knee_frame", "knee_stud")], "splints": [("splint",)]}
SMALL = ("stud", "buckle")


def skin(b):
    """Points all over a body's skin, with the way out at each."""
    p, n = [], []
    for r in pit.ALL:
        t = b.V[r][np.asarray(b.T[r])]
        c = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        c /= np.maximum(np.linalg.norm(c, axis=1), 1e-12)[:, None]
        for w in ((1, 1, 1), (4, 1, 1), (1, 4, 1), (1, 1, 4), (1, 1, 0), (0, 1, 1), (1, 0, 1), (1, 0, 0), (0, 1, 0), (0, 0, 1)):
            p.append(np.einsum("k,nkj->nj", np.array(w) / sum(w), t)); n.append(c)
    p, n = np.concatenate(p), np.concatenate(n)
    tree = pit.cKDTree(p)

    def off(x):
        d, i = tree.query(x, 6)
        w = 1 / (d + .001)
        return ((x[:, None] - p[i]) * n[i]).sum(-1).mean(1), unit((n[i] * w[..., None]).sum(1))
    return off


def unit(x):
    return x / np.maximum(np.linalg.norm(x, axis=1), 1e-12)[:, None]


def off_skin(v, q, f, hers, his, least=.0050, reach=.022, over=.0022):
    """Cloth stands as far off his skin as it did off hers, up to `least`: carried alone it sinks in where his arm is fuller.
    Every layer near a sunk place is lifted with it, so a sheet keeps its thickness."""
    at = lambda x: np.concatenate([x, x[f].mean(1), (x[f[:, 0]] + x[f[:, 1]]) / 2, (x[f[:, 1]] + x[f[:, 2]]) / 2])
    for _ in range(3):
        a, b = at(v), at(q)
        s0, (s1, _n) = hers(a)[0], his(b)
        short = np.where(s0 > over, np.clip(np.clip(s0, .0022, least) - s1, 0, .02), 0)
        k = np.flatnonzero(short > 1e-4)
        if not len(k):
            break
        d, i = pit.cKDTree(b[k]).query(q, min(24, len(k)), distance_upper_bound=reach)
        lift = np.where(np.isfinite(d), np.r_[short[k], 0][np.minimum(i, len(k))] * pit.smooth(np.minimum(d, reach), reach, .006), 0).max(1)
        q = q + his(q)[1] * lift[:, None]
    return q


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("out"); ap.add_argument("--body", default="human-male")
    a = ap.parse_args()
    src, dst = pit.Body(), pit.Body(a.body)
    change = pit.Change(src, dst)
    follow = json.load(open(os.path.join(base.HERE, "follow.json")))
    moved, hers, his = {}, skin(src), skin(dst)
    for n in PIECES:
        low = dict(np.load(os.path.join(a.root, n, "low.npz")))
        v, names, joints = low["v"], [str(x) for x in low["names"]], [str(x) for x in low["joints"]]
        q = np.concatenate([change(x, .040) for x in np.array_split(v, max(len(v) // 4000, 1))])
        if n == "brow":                              # forged anew on his own head
            import brow
            q = np.concatenate([p.v for p in brow.parts(False, dst)])
        done = np.full(len(v), n == "brow")
        for heads in WHOLE.get(n, []):
            for side in (1, -1):
                k = np.flatnonzero(np.isin(low["part"], [i for i, m in enumerate(names) if m.startswith(heads)]) & (v[:, 0] * side >= 0))
                if len(k):
                    f = pit.as_one(v[k], q[k])
                    q[k], done[k] = f(v[k]), True
                    moved.update({j: f for j in joints if n == "pauldrons" and low["carry"][k][:, joints.index(j)].max() > .5})
        for i, name in enumerate(names):
            k = np.flatnonzero((low["part"] == i) & ~done)
            if len(k) and any(x in name for x in SMALL):
                q[k] = pit.as_one(v[k], q[k])(v[k])
        if n == "tunic":                             # his arm fills the leather more than hers: the sleeve lies closer below it
            import pauldrons
            fn = np.cross(q[low["f"][:, 2]] - q[low["f"][:, 0]], q[low["f"][:, 3]] - q[low["f"][:, 1]])
            vn = np.zeros_like(q)
            for i in range(4):
                np.add.at(vn, low["f"][:, i], fn)
            q = q - vn / np.maximum(np.linalg.norm(vn, axis=1), 1e-12)[:, None] * (.0085 * pauldrons.beside_cap(v))[:, None]
        if n in ("tunic", "handwraps", "breeches"):
            w = off_skin(v, q, low["f"], hers, his)
            if n == "tunic":                         # only the forearm: above it the mail and the leather lie on the sleeve
                w = q + (w - q) * (pit.smooth(v[:, 2], 1.20, 1.16) * pit.smooth(np.abs(v[:, 0]), .24, .27))[:, None]
            if n == "breeches":                      # the hem over the shin lies closest
                w = q + (off_skin(v, w, low["f"], hers, his, over=-.0005) - q) * pit.smooth(v[:, 2], .40, .36)[:, None]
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
