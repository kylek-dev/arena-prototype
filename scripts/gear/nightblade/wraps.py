"""The gloves: thin plum-black leather, the fingers bare from the first joint on. Her own hand's skin pushed outward."""
from forms import *
import gloves as _gloves

HIDES = {}
END = dict(thumb=.60, index=.62, middle=.62, ring=.62, pinky=.62)      # how much of the first bone is covered


def bones(b):
    return {f: [b.rest[f"{f}_0{i}{'_leaf' if i == 4 else ''}_l"] for i in (1, 2, 3, 4)] for f in _gloves.FINGERS}


def cover(b):
    """Metres inside the glove: up the arm, and to where each finger comes out."""
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    B = bones(b)

    def f(p):
        far, x = np.full(len(p), 9.), np.full(len(p), .05)
        for n, j in B.items():
            i0 = 1 if n == "thumb" else 0
            a, e = j[i0], j[i0 + 1]
            L = np.linalg.norm(e - a)
            t = (e - a) / L
            for i in range(i0, 3):
                q = j[i + 1] - j[i]
                l = np.linalg.norm(q)
                y = np.clip((p - j[i]) @ q / l, 0, l * 1.4)
                r = np.linalg.norm(p - j[i] - y[:, None] * q / l, axis=1)
                new = r < far
                far = np.where(new, r, far)
                x = np.where(new, END[n] * L - (p - a) @ t, x)
        return np.where((p[:, 0] > 0), np.minimum(x, (p - h) @ d + .055), -1)
    return f


def parts(dense, b):
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    s = Shell(b, ["Body_Forearms", "Body_Hands"], cover(b), lambda p: .0031 + .0009 * smooth(-((p - h) @ d), -.02, .03), ease=1)
    w = _gloves.worked(b, h, d)
    rims = [r for r in s.rims() if len(r) > 5]
    ends = cKDTree(np.concatenate([s.v[r] for r in rims]))

    def relief(p, n):
        a, c = w(p, n)
        e = ends.query(p)[0]
        c["edge"] = np.clip(c["edge"] + np.exp(-(e / .0028) ** 2), 0, 1)
        c["pull"] = np.clip(c["pull"] + .6 * np.exp(-((e - .0042) / .0009) ** 2), 0, 1)
        return a - .0005 * np.exp(-((e - .0042) / .0009) ** 2), c
    out = [s.dense("glove", PLUM, relief, levels=3) if dense else _gloves.thinned(s, 1700).part("glove", PLUM, tuck=.0012)]
    return out + mirrored(out)
