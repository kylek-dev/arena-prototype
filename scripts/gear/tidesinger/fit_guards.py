"""How the dome and its two plates follow the arm (follow.json, ADR 0208): the shares of the arm's swing each takes and the
place each turns about, so that over every clip a Tidesinger plays the dome's flange stays out of the chest, each plate stays under
the one above without a gap, and the sleeve stays under the last. The staff on her back keeps its place, so the dome also has to stay off it.

    python tidesinger/fit_guards.py WORK_ROOT [--write]        (numpy, scipy)

Her left guard is fitted to both arms at once: the right one's moments are mirrored. A plate that turned about the arm's own joint
dug its neck side into the chest whenever the arm rose; a place nearer the neck lifts it off instead."""
import json
import os
import sys

import tide
import numpy as np
import shellguards as g
from kitpose import B2G, shared, turned
from played import Kit
from scipy.optimize import least_squares
from scipy.spatial import cKDTree

FLIP = np.diag([-1., 1, 1])
WHOLE = [None, [95, 135], [95, 135]]
R3 = B2G[:3, :3]
NAMES = ["shell_dome_l", "shell_plate_1_l", "shell_plate_2_l"]


def faces():
    """Each plate's outer face as points and normals, and which of them lie inside its edge."""
    out = []
    for i, sh in enumerate([g.FORM.dome, *g.FORM.plates]):
        s, t = [x.ravel() for x in np.meshgrid(np.linspace(0, 1, 26), np.linspace(0, 1, 61))]
        p, n, *_ = sh.frame(s, t)
        out.append((p @ R3.T, n @ R3.T, (s > .02) & (s < .97) & (t > .03) & (t < .97), cKDTree(p @ R3.T), s, t))
    return out


def over(p, face, room, edges=False, most=.05):
    """How far (m) points stand out of a face that should cover them; with `edges` at its rim too."""
    q, n, inner, tree, *_ = face
    d, i = tree.query(p)
    h = ((p - q[i]) * n[i]).sum(1)
    side = np.sqrt(np.maximum(d ** 2 - h ** 2, 0))
    return np.clip(h + room, 0, most) * (True if edges else inner[i]) * np.clip((.016 - side) / .008, 0, 1)


def bare(p, face, deep=.022):
    """How far a plate's upper edge has come out from under the plate above, or hangs too deep below it."""
    q, n, inner, tree, *_ = face
    d, i = tree.query(p)
    h = ((p - q[i]) * n[i]).sum(1)
    side = np.sqrt(np.maximum(d ** 2 - h ** 2, 0))
    return np.clip(side - .004, 0, .05) + np.clip(-h - deep, 0, .05)


def rms(x):
    """The worst places of a pose, softly: a mean that the deepest rule."""
    k = max(4, len(x) // 40)
    return np.sqrt((np.partition(x, -k)[-k:] ** 2).mean())


TERMS = ("plate 1 through the dome", "plate 2 through plate 1", "plate 2 through the dome", "sleeve through plate 2", "sleeve through plate 1", "chest over the dome", "chest over plate 1",
         "gap dome to plate 1", "gap plate 1 to plate 2", "dome off the shoulder", "strap through plate 2", "strap through plate 1", "plate 2 off the arm", "dome's rim off plate 1", "plate 1's rim off plate 2", "coat through the dome", "dome into the staff on her back")
STOWED = ("Move", "Strafe", "Idle", "Jump", "Fall")          # the clips in which the staff hangs on her back, past her right shoulder


def main(root):
    kit = Kit("human-female")
    F = faces()
    path = os.path.join(tide.HERE, "follow.json")
    J = json.load(open(path))["joints"]
    by = {f["name"]: f for f in J}
    home = np.array([.1633, 1.4172, -.0423])
    up = kit.nodes[kit.above[kit.at["upperarm_l"]]]["name"], kit.nodes[kit.above[kit.at["upperarm_r"]]]["name"]
    rest = kit.rest_world()
    cloth = []
    for piece, parts, box in (("seacoat", ("coat",), lambda v: (v[:, 0] > .13) & (v[:, 0] < .335) & (v[:, 2] > 1.24)),
                              ("mailcoat", ("mail", "armhole", "neckline"), lambda v: (v[:, 0] > .03) & (v[:, 2] > 1.26)),
                              ("shellguards", ("arm_strap",), lambda v: v[:, 0] > 0)):
        d = np.load(f"{root}/{piece}/low.npz")
        of = [i for i, n in enumerate(d["names"]) if str(n).startswith(parts) and not str(n).startswith("mail_hem")]
        k = np.flatnonzero(box(d["v"]) & np.isin(d["part"], of))
        flip = cKDTree(d["v"] * [-1, 1, 1]).query(d["v"][k])
        ok = flip[0] < .003
        cloth.append((d, k[ok], flip[1][ok]))
    d = np.load(f"{root}/staff_back/low.npz")
    tri = d["v"][d["f"]] @ R3.T
    n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
    u = np.array([(a, b, 4 - a - b) for a in range(5) for b in range(5 - a)]) / 4
    pole, face_of = np.einsum("ka,faj->fkj", u, tri).reshape(-1, 3), np.repeat(n, len(u), 0)
    k = (pole[:, 1] > 1.25) & (pole[:, 1] < 1.68)
    pole, face_of = pole[k], face_of[k]
    pole_at = cKDTree(pole)
    hung = str(d["joints"][0])
    poses, told = [], []
    for c in kit.clips:
        if c.endswith("_Upper"):
            continue
        for t in kit.frames(c, 2 if kit.clips[c][1] > 5 else 6):
            L = kit.local(c, t)
            M = kit.skinning(L, J)
            for s, side in enumerate("lr"):
                back = np.linalg.inv(kit.world(L)[up[s]] @ np.linalg.inv(rest[up[s]]))
                x = kit.swung(L, f"upperarm_{side}")
                pts = []
                for d, a, b in cloth:
                    i = (a, b)[s]
                    w = d["carry"][i] / d["carry"][i].sum(1, keepdims=True)
                    q = np.einsum("vk,kij,vj->vi", w, np.stack([(back @ M[str(j)])[:3] for j in d["joints"]]), np.c_[d["v"][i] @ R3.T, np.ones(len(i))])
                    pts.append(q @ FLIP if s else q)
                staff = np.linalg.inv(back @ M[hung])[:3] if s and any(n in c for n in STOWED) else None
                poses.append((x * [1, -1, -1] if s else x, pts, staff)); told.append((c, round(float(t), 2), side))
    print(len(poses), "arms posed")
    rest_pts = [d["v"][a] @ R3.T for d, a, _ in cloth]
    base = over(rest_pts[1], F[0], .003, True)
    print("at rest the chest stands", round(base.max() * 1000, 1), "mm over the dome's face")
    lap = [f[0][f[4] < .75][::2] for f in F]
    top = [f[0][(f[4] < .06) & (f[5] > .12) & (f[5] < .88)] for f in F]
    held = [g.with_upper(f[4][f[4] < .75][::2]) for f in F]
    over_ = [g.with_upper(f[4][(f[4] < .06) & (f[5] > .12) & (f[5] < .88)]) for f in F]
    rim = [f[0][(f[4] > .95) & (f[5] > .06) & (f[5] < .94)] for f in F]                 # each plate's free edge
    edge_ = [g.with_upper(f[4][(f[4] > .95) & (f[5] > .06) & (f[5] < .94)]) for f in F]
    all_, full_ = [f[0][f[4] > .40] for f in F], [g.with_upper(f[4][f[4] > .40]) for f in F]      # the part that shows
    away = [None] + [cKDTree(all_[i]).query(rim[i - 1])[0] for i in (1, 2)]

    def lifted(edge, plate, i):
        """How much farther than at rest a rim stands from the plate below it, past a finger's thickness."""
        return np.clip(cKDTree(plate).query(edge)[0] - away[i] - .003, 0, .06)
    down = F[0][0][(F[0][4] < .10) & (F[0][5] > .3) & (F[0][5] < .7)]    # the dome's neck side
    low = F[2][0][(F[2][4] > .9) & (F[2][5] > .2) & (F[2][5] < .8)]      # the last plate's edge
    stand = cKDTree(rest_pts[0]).query(low)[0].mean()
    shell = F[0][0][(F[0][5] < .5) if F[0][0][F[0][5] < .3][:, 2].mean() < F[0][0][F[0][5] > .7][:, 2].mean() else (F[0][5] > .5)]     # its rear half

    def into(p, staff):
        """How far the dome comes nearer the staff than a finger's breadth."""
        p = p @ staff[:, :3].T + staff[:, 3]
        d, i = pole_at.query(p)
        h = ((p - pole[i]) * face_of[i]).sum(1)
        return np.clip(.010 - np.where(h < 0, -d, d), 0, .04).max()
    order = np.argsort([np.linalg.norm(p[0]) for p in poses])
    past = [i for i in order if poses[i][2] is not None and ("Move" in told[i][0] or "Strafe" in told[i][0])]      # the arm back, past the staff
    order = np.r_[order[::4], np.setdiff1d(past, order[::4])].astype(int)
    some = [poses[i] for i in order]
    often = np.array([2. if any(n in told[i][0] for n in ("Move", "Strafe", "Idle")) else .8 for i in order])[:, None]
    x0 = np.array([[*by[n]["gains"], *(np.array(by[n]["pivot"]) - home) * 10] for n in NAMES]).ravel()

    def rows(x, poses):
        x = x.reshape(3, 9)
        out = []
        for swing, (sleeve, chest, strap), staff in poses:
            T = [turned(shared(swing, x[i, :6], WHOLE[i])) for i in range(3)]
            P = home + x[:, 6:] / 10
            to = lambda p, i: (p - P[i]) @ T[i] + P[i]                     # into a plate's own rest
            place = lambda p, i: (p - P[i]) @ T[i].T + P[i]
            slid = lambda p, w, i: w[:, None] * place(p, i - 1) + (1 - w[:, None]) * place(p, i)
            one, two = slid(lap[1], held[1], 1), slid(lap[2], held[2], 2)
            near = place(down, 0)
            out.append([rms(over(to(one, 0), F[0], .001)), rms(over(to(two, 1), F[1], .001)), rms(over(to(two, 0), F[0], .001)), rms(over(to(sleeve, 2), F[2], .003)), rms(over(to(sleeve, 1), F[1], .003)),
                        rms(over(to(chest, 0), F[0], .003, True)), rms(over(to(chest, 1), F[1], .003, True)), rms(bare(to(slid(top[1], over_[1], 1), 0), F[0])), rms(bare(to(slid(top[2], over_[2], 2), 1), F[1])),
                        np.clip(np.linalg.norm(near - down, axis=1).mean() - .022, 0, None),
                        rms(over(to(strap, 2), F[2], .001)), rms(over(to(strap, 1), F[1], .001)), np.clip(cKDTree(sleeve).query(place(low, 2))[0].mean() - stand - .012, 0, None),
                        rms(lifted(place(rim[0], 0), slid(all_[1], full_[1], 1), 1)), rms(lifted(slid(rim[1], edge_[1], 1), slid(all_[2], full_[2], 2), 2)), rms(over(to(sleeve, 0), F[0], .003, True)), 0 if staff is None else into(place(shell, 0) @ FLIP, staff)])
        return np.array(out)
    weigh = np.array([1.2, 1.2, 1, 1.2, 1, 1.6, 1, .8, .8, 1., 1.2, 1, .8, 2.5, 2.5, 1.6, 3.])

    def score(x):
        q = x.reshape(3, 9)
        return np.r_[(rows(x, some) * weigh * often * 1000).ravel() / np.sqrt(len(some)), .15 * (q[:, :6] - .7).ravel(), 1.5 * q[:, 6:].ravel()]

    def tell(x):
        r = rows(x, poses) * 1000
        for i, n in enumerate(TERMS):
            w = r[:, i].argmax()
            print(f"  {n:26s} mean {r[:, i].mean():5.1f} mm, 95% {np.quantile(r[:, i], .95):5.1f}, worst {r[w, i]:5.1f} {told[w]}")
    print("before", round((score(x0) ** 2).sum(), 1)); tell(x0)
    lo, hi = np.tile([0.] * 6 + [-.9, -.5, -.6], 3), np.tile([1.02] * 6 + [.3, .8, .6], 3)
    if "--plates" in sys.argv:                                              # the dome stays as it is: only the plates close up to it
        lo[:9], hi[:9] = x0[:9] - .002, x0[:9] + .002
    best = None
    for start in (x0,):
        q = least_squares(score, np.clip(start, lo + 1e-3, hi - 1e-3), bounds=(lo, hi), diff_step=.01, x_scale=.3, max_nfev=int(os.environ.get('TRIES', 14)))
        print("  from there", round(2 * q.cost, 1))
        best = q if best is None or q.cost < best.cost else best
    X = best.x.reshape(3, 9)
    print("after", np.round(X[:, :6], 2).tolist(), "about", np.round(home + X[:, 6:] / 10, 4).tolist()); tell(best.x)
    if "--write" in sys.argv:
        for i, n in enumerate(NAMES):
            a, p = [round(float(q), 3) for q in X[i, :6]], [round(float(q), 4) for q in home + X[i, 6:] / 10]
            by[n]["gains"], by[n[:-1] + "r"]["gains"] = a, [a[0], a[4], a[5], a[3], a[1], a[2]]
            by[n]["pivot"], by[n[:-1] + "r"]["pivot"] = p, [-p[0], *p[1:]]
        open(path, "w").write('{"joints": [\n' + ",\n".join("  " + json.dumps(f) for f in J) + "\n]}\n")


if __name__ == "__main__":
    main(sys.argv[1])
