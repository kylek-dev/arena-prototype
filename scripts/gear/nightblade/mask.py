"""The mask: plum leather from the nose's bridge to under the chin, a charcoal seam down its middle, two studs, and a strap
over each ear. Rides the head whole; the hair stays free."""
from forms import *

HIDES = {"body": []}
R = .085
TOPZ = 1.72


@lru_cache(None)
def head(ears=False):
    c = body().cloud(["Body_Head"], lambda p: (p[:, 2] > 1.50) & (np.abs(p[:, 0]) < .0765))
    return c


@lru_cache(None)
def face():
    """The lower face as a mask spans it: below the chin it falls straight and a little in."""
    w = Wrap(head(), [[0, .004, TOPZ], [0, .004, 1.50]], hull=True, soft=(.004, .07))
    z = TOPZ - np.linspace(0, w.len, w.nz)
    chin = np.abs(z - 1.578).argmin()
    a = np.linspace(-np.pi, np.pi, w.na, endpoint=False)
    front = np.exp(-(a / 1.0) ** 4)[None]
    for i in range(chin, w.nz):
        w.R[i] = np.maximum(w.R[i] * (1 - front[0]), 0) + front[0] * np.maximum(w.R[i], w.R[chin] - .30 * (z[chin] - z[i]) - 3.5 * (z[chin] - z[i]) ** 2)
    from scipy.ndimage import gaussian_filter
    w.R = gaussian_filter(w.R, (2.5, 3), mode=("nearest", "wrap"))
    return Round(w, R, TOPZ)


@lru_cache(None)
def skull():
    return Round(Wrap(head(), [[0, .004, 1.75], [0, .004, 1.54]], hull=True, soft=(.004, .05)), R, 1.75)


def outline():
    h = [(0, 165.3), (1.3, 164.9), (3.4, 163.9), (5.9, 163.8)]
    s = face()
    q = np.r_[s.trace(h, off=.005), np.array([(1.12, 1.612), (.98, 1.584), (.72, 1.562), (.36, 1.546), (0, 1.541)]) * [R, 1]]
    return np.r_[q, q[-2:0:-1] * [-1, 1]]


def off(u, v):
    a = u / R
    return .0058 + .0035 * np.exp(-(a / .10) ** 2) + .0022 * np.exp(-((np.abs(a) - .45) / .3) ** 2) * smooth(v, 1.645, 1.60)


def parts(dense, b):
    s, q = face(), outline()
    r = np.array([.006, .02, .02, .004, .012, .012, .012, .012, .012, .012, .012, .012, .012, .004, .02, .02])
    out = [panel("mask", s, q, dense, PLUM, off, thick=.0028, relief=hide_relief(51, .7, .03, edge=.0075), r=r, step=.014, fine=.0007, inner=.35)]
    e = binding("mask_bind", s, q, dense, off, thick=.0028, r=r, step=.018, width=.0058, proud=.0009, pieces=2)
    e.mat = PLUM
    out.append(e)
    line = lambda x: np.c_[0 * np.asarray(x, float), 1.6505 - .1075 * np.asarray(x, float)]
    out.append(ribbon("mask_seam", s, line, .0125, dense, CHARCOAL, lambda x, y: off(.00625 * y, line(x[:, 0])[:, 1][:, None]) + .0014, thick=.0030, low=11, across=2, relief=flat, pieces=1))
    out += studs("mask_stud", s, [(s.by_x(x, 1.627, off=.006), 1.627) for x in (-.0235, .0235)], dense, off, .0085)
    g = skull()
    for m in (1, -1):
        up = curve([(m * 1.10 * R, 1.6330), (m * 1.36 * R, 1.6560), (m * 1.66 * R, 1.6850), (m * 2.1 * R, 1.6900), (m * 2.7 * R, 1.6800), (m * np.pi * R, 1.6760)], 60)
        out.append(ribbon(f"mask_strap_{m}", g, up, .0095, dense, PLUM, .0032, thick=.0022, low=14, pieces=1))
        dn = curve([(m * 1.12 * R, 1.5860), (m * 1.45 * R, 1.5960), (m * 1.85 * R, 1.6160), (m * 2.3 * R, 1.6560), (m * 2.6 * R, 1.6790)], 60)
        out.append(ribbon(f"mask_strap_low_{m}", g, dn, .0080, dense, PLUM, .0030, thick=.0020, low=11, pieces=1))
    return ride(out, {"Head": 1.})


def flat(P, N, d):
    al = np.broadcast_to(np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[:, P.shape[1] // 2], axis=0), axis=1))][:, None], d.shape)
    return binding_relief(P, N, al, np.clip(d / .0063, 0, 1))
