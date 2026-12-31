"""The gloves: thin plum-black leather, the fingers bare from the first joint on. Her own hand's skin pushed outward."""
from forms import *
import gloves as _gloves

HIDES = {}
END = dict(thumb=.60, index=.62, middle=.62, ring=.62, pinky=.62)      # how much of the first bone is covered

WEB = [.4364, -.0328, .8866]                               # between thumb and palm: the thumb's cut leaves a small hole here
FOLD = [.4410, -.0322, .9175]                              # the fold above it, where her skin came through the leather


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
        x = np.maximum(x, .0095 - np.linalg.norm(p - WEB, axis=1))
        return np.where((p[:, 0] > 0), np.minimum(x, (p - h) @ d + .055), -1)
    return f


def shell(b):
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    return Shell(b, ["Body_Forearms", "Body_Hands"], cover(b), lambda p: .0031 + .0009 * smooth(-((p - h) @ d), -.02, .03) + .0060 * np.exp(-(np.linalg.norm(p - FOLD, axis=1) / .017) ** 2), ease=1), h, d


def under(b):
    """The point of the skin every point of the finished gloves was made from, in the file's order (refit_gloves.py)."""
    s = _gloves.thinned(shell(b)[0], 1700)
    s.v = s.skin
    q = [s.part("glove", PLUM, tuck=0)]
    return np.concatenate([p.v for p in q + mirrored(q)])


def parts(dense, b):
    s, h, d = shell(b)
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
    if not dense:                                    # what lies under the bracer goes with it
        out[0] = held(out[0], {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .024))
    return out + mirrored(out)
