"""Finds follow.json: how far each plate turns with the arm so that no clip pushes the body through the guard.

    python fit_follow.py r|l [--check] [--from r]        (numpy, scipy; one side a run, about 6 minutes)

A side's plates turn about one place, so they slide under one another as they were made to; each has its own share of
the arm's swing round the model's three axes, and one for each way (an arm swung back is not one swung forward). The
search lessens how far the skin comes within CLEAR of the guard's inside, and how far a plate's hidden top comes into the
plate over it or falls away under it, clip by clip as much as WEIGHT says. `--from r` starts from the other side's result, mirrored."""
import json
import os
import sys

import numpy as np
from scipy.optimize import minimize
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import design as d
import left
from kitpose import B2G, Kit, shared, turned

HERE = os.path.dirname(os.path.abspath(__file__))
FILE = os.path.join(HERE, "follow.json")
SIDE = next((a for a in sys.argv[1:] if a in ("r", "l")), "r")
RIGHT = SIDE == "r"
FORM = d.RIGHT if RIGHT else left.FORM
NAMES = [d.DOME] + d.PLATES if RIGHT else left.NAMES
N = len(NAMES)
SKIN = ["Body_Head", "Body_Neck", "Body_Chest", "Body_Shoulders", "Body_UpperArms"]
BANDS = [(.0, 3.25), (3.25, 4.2), (4.2, 5.2), (5.2, 6.62)] if RIGHT else [(.0, 3.25), (3.25, 4.2), (4.2, 5.)]
BONE = "upperarm_" + SIDE
CLEAR = .0105                 # the shirt's outside off the skin, and 2 mm
SLIDE = .0022                 # a lower plate's rim stands this much over its face
OPEN = .012                   # a plate further than this under the edge of the one over it shows a gap
# an arm raised this far (degrees of swing) takes its plates along whole; the dome stays, to spare the neck
WHOLE = [None] + [[95, 135]] * (N - 1)
# there is no clip library for the greatsword yet: the kit's own clips count most; the forearm crosses the guard when
# the daggers are drawn and stowed, which no turning of the plates helps
WEIGHT = [(("kit/Idle", "kit/Move_Forward", "kit/Attack"), 1.), (("Draw", "Stow"), 0.), (("kit/Move", "kit/Strafe"), .7),
          (("Jump", "Fall", "casting", "kit/Cast"), .35), (("",), .15)]
weight = lambda c: next(w for keys, w in WEIGHT if any(q in c for q in keys))


def there(p):
    """From the design's space to glTF's, on this side."""
    return (p * [-1 if RIGHT else 1, 1, 1]).reshape(-1, 3) @ B2G[:3, :3].T


def lining():
    """Each plate's share of the guard's inside: points and outward normals (glTF space)."""
    out = []
    for lo, hi in BANDS:
        S, T = np.meshgrid(np.linspace(lo, hi, 34), np.linspace(-1, 1, 70), indexing="ij")
        depth, pad = np.full(S.shape, .003), 0 * S
        if RIGHT:
            depth = np.where(S < d.LEATHER_FROM, .003, d._leather_depth(np.maximum(S, 1)) + d.k.LEATHER)
            pad = .0225 * (S >= d.LEATHER_FROM)
        p, q = FORM.sunk(S, T, depth, pad), FORM.sunk(S, T, depth + .001, pad)
        edge = (np.abs(T) > .97) | (S <= lo + 1e-9) & (lo == 0) | (S >= hi - 1e-9) & (hi == BANDS[-1][1])
        out.append((cKDTree(there(p)), there(p), there(p - q) / .001, edge.ravel()))
    return out


def moments(kit, fps=10):
    """The skin near the shoulder in every moment, in the collarbone's rest frame, and the arm's swing."""
    clav = "clavicle_" + SIDE
    up = np.linalg.inv(kit.rest_world()[clav])
    j = kit.rest_world()[BONE][:3, 3]
    out = []
    for c in kit.clips:
        if c.endswith("_Upper"):
            continue
        for t in kit.frames(c, 1 if kit.clips[c][1] > 5 else fps):
            L = kit.local(c, t)
            M = kit.skinning(L)
            v = np.concatenate([kit.posed(r, M)[0] for r in SKIN]) @ B2G[:3, :3].T
            back = np.linalg.inv(kit.world(L)[clav] @ up)
            v = v @ back[:3, :3].T + back[:3, 3]
            v = v[np.linalg.norm(v - j, axis=1) < .24]
            out.append((c, t, v, kit.swung(L, BONE)))
    return out


def tops():
    """For each pair of neighbours: the lower plate's covered part, and the inner face of the plate over it."""
    out = []
    for i, sh in enumerate(FORM.plates):
        s, t = np.meshgrid(np.linspace(0, sh.lap, 7), np.linspace(.03, .97, 26), indexing="ij")
        over = np.meshgrid(np.linspace(i + 1.6, i + 3.0, 40), np.linspace(-1, 1, 80), indexing="ij")
        p, q = FORM.sunk(*over, d.k.PLATE), FORM.sunk(*over, d.k.PLATE + .001)
        out.append((there(sh.at(s, t)), cKDTree(there(p)), there(p), there(p - q) / .001))
    return out


def turns(x, s):
    return [turned(shared(s, g, w)) for g, w in zip(x[3:].reshape(N, 6), WHOLE)]


def poke(x, seen, under):
    """How far the hidden top of each lower plate comes up into the plate over it, then how far more than OPEN it falls
    away from it: a row a moment, metres."""
    pivot = x[:3]
    out = np.zeros((len(seen), 2 * N - 2))
    for i, (_, _, _, s) in enumerate(seen):
        R = turns(x, s)
        for q, (top, tree, p, n) in enumerate(under):
            u = (top - pivot) @ R[q + 1].T @ R[q] + pivot
            g, k = tree.query(u)
            r = u - p[k]
            h = (r * n[k]).sum(1)
            side = np.linalg.norm(r - h[:, None] * n[k], axis=1)
            out[i, q] = max(0, np.where(side < .006, h + SLIDE, 0).max())
            out[i, N - 1 + q] = max(0, np.where(side < .006, -h - OPEN, 0).max())
    return out


def depth(x, seen, lin):
    """How far skin comes through (or nearer than CLEAR to) each plate: a row a moment, metres."""
    pivot = x[:3]
    out = np.zeros((len(seen), N))
    for i, (_, _, v, s) in enumerate(seen):
        for q, ((tree, p, n, edge), R) in enumerate(zip(lin, turns(x, s))):
            u = (v - pivot) @ R + pivot                         # into the plate's rest place
            g, k = tree.query(u, distance_upper_bound=.045)
            ok = np.isfinite(g)
            u, k = u[ok], k[ok]
            r = u - p[k]
            h = (r * n[k]).sum(1)
            side = np.linalg.norm(r - h[:, None] * n[k], axis=1)
            hit = (side < .004) & ~edge[k]
            if hit.any():
                out[i, q] = max(0, h[hit].max() + CLEAR)
    return out


def cost(x, seen, lin, under):
    e = np.c_[depth(x, seen, lin), poke(x, seen, under) * np.repeat([1.5, .8], N - 1)]
    w = np.array([weight(c) for c, *_ in seen])
    g = x[3:].reshape(N, 6)
    order = np.maximum(0, g[:-1] - g[1:]).sum() + np.maximum(0, np.abs(np.diff(g, axis=0)) - .27).sum()
    order += 30 * np.maximum(0, .15 - g).sum()                       # never against the arm
    return ((w @ e ** 2).sum() * 1e4 / w.sum() * 50 + 1.5 * order + .008 * (g ** 2).sum() + .1 * np.abs(g[:, :3] - g[:, 3:]).sum()
            + np.maximum(0, np.abs(x[:3] - START[:3]) - .035).sum() * 100)


def stored(side):
    rows = [q for q in json.load(open(FILE))["joints"] if q.get("bone") == "upperarm_" + side]
    g = np.array([(q["gains"] * 2)[:6] for q in rows])
    return np.r_[rows[0]["pivot"], g.ravel()]


def other():
    """The right side's result for the left: mirrored, turns round the up and the forward axis change their way."""
    x = stored("r")
    g = x[3:].reshape(-1, 6)[:N][:, [0, 4, 5, 3, 1, 2]]
    return np.r_[x[:3] * [-1, 1, 1], g.ravel()]


def save(x):
    rows = [{"name": n, "bone": BONE, "pivot": np.round(x[:3], 4).tolist(), "gains": np.round(g, 3).tolist(),
             **({"whole": w} if w else {})} for n, g, w in zip(NAMES, x[3:].reshape(N, 6), WHOLE)]
    kept = [q for q in json.load(open(FILE))["joints"] if q.get("bone") != BONE]
    rows = rows + kept if RIGHT else kept + rows
    with open(FILE, "w") as f:
        f.write('{\n "joints": [\n  ' + ",\n  ".join(json.dumps(r) for r in rows) + "\n ]\n}\n")


START = other() if "--from" in sys.argv else stored(SIDE)

if __name__ == "__main__":
    kit, lin, under = Kit("human-female"), lining(), tops()
    seen = moments(kit)
    x = START
    print(len(seen), "moments; start", round(cost(x, seen, lin, under), 3), flush=True)

    def table(x):
        e = np.c_[depth(x, seen, lin), poke(x, seen, under)] * 1000
        clips = {}
        for (c, t, *_), row in zip(seen, e):
            if c not in clips or row.max() > clips[c][1].max():
                clips[c] = (t, row)
        for c, (t, row) in sorted(clips.items(), key=lambda i: (-weight(i[0]), -i[1][1].max())):
            print(f"{c:30s} {t:5.2f} s  skin nearer than {CLEAR * 1000:.1f} mm by", " ".join(f"{v:5.1f}" for v in row[:N]),
                  "  into the plate over it", " ".join(f"{v:5.1f}" for v in row[N:2 * N - 1]), "  open", " ".join(f"{v:5.1f}" for v in row[2 * N - 1:]))
    table(x)
    if "--check" not in sys.argv:
        # the moments that are hard to clear, all of the first clips, and some of the others
        w = np.array([weight(c) for c, *_ in seen])
        e = np.c_[depth(x, seen, lin), poke(x, seen, under)].max(1) * w
        few = [seen[i] for i in sorted({*np.argsort(-e)[:60].tolist(), *np.flatnonzero(w == 1)[::2].tolist(), *np.flatnonzero(w > 0)[::14].tolist()})]
        print(len(few), "moments fitted", flush=True)
        for _ in range(2):
            r = minimize(cost, x, (few, lin, under), method="Powell", options=dict(maxiter=1, xtol=2e-3, ftol=1e-3, maxfev=700))
            x = r.x
            save(x)
            print("cost", round(float(r.fun), 3), "of all", round(cost(x, seen, lin, under), 3), np.round(x, 3).tolist(), flush=True)
        table(x)
