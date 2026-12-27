"""The shoulder guards: a bound plum plate over each shoulder, coming out from under the hood, and a second below it over the
arm. Each follows a share of the arm's swing (follow.json), as the Gladiator's plates do (ADR 0208)."""
from forms import *

HIDES = {"shirt": [":3"], "jacket": [":1"]}                                 # what cover.py found it hides in every clip
R = .075


@lru_cache(None)
def cap():
    """Neck to upper arm as one round form about an axis out along the shoulder: v metres outward, angle 0 up, growing
    to the front."""
    c = body().cloud(["Body_Chest", "Body_Shoulders", "Body_UpperArms", "Body_Neck"], lambda p: (p[:, 0] > .05) & (p[:, 2] > 1.26))
    w = Wrap(c, [[.06, .050, 1.400], [.31, .062, 1.300]], hull=True, soft=(.014, .12), ref=(0, 0, 1.))
    if w.f[1] > 0:                                                           # to the front
        w.f, w.R = -w.f, np.roll(w.R[:, ::-1], 1, 1)
    i = np.linspace(0, w.len, w.nz).searchsorted(.200)                      # below, the arm leaves this axis: it runs on straight
    w.R[i:] = w.R[i]
    from scipy.ndimage import gaussian_filter
    n = max(int(.012 / (w.len / w.nz)), 2)
    w.R = gaussian_filter(w.R, (n, 2), mode=("nearest", "wrap"))              # no kink: a plate stands well off it
    return Round(w, R)


@lru_cache(None)
def droop():
    """The same form bent down over the arm: for the lower plate, whose tip hangs beside it."""
    s = cap()

    def at(u, v, off):
        p = s.at(u, v, off)
        b = .40 * smooth(v, .10, .235)
        x, z = p[..., 0] - .185, p[..., 2] - 1.400
        return np.stack([.185 + x * np.cos(b) + z * np.sin(b), p[..., 1], 1.400 - x * np.sin(b) + z * np.cos(b)], -1)
    return Surf(at)


TOP_EDGE = [(1.02, -.012), (1.20, .050), (1.17, .098), (.62, .110), (0, .125), (-.62, .112), (-1.05, .100), (-1.08, .050), (-.98, -.012), (-.4, .020), (0, .040), (.4, .020)]
LOW_EDGE = [(1.16, .088), (1.20, .130), (1.10, .170), (.55, .204), (0, .236), (-.55, .206), (-1.12, .174), (-1.24, .130), (-1.20, .088), (-.5, .092), (0, .096), (.5, .092)]
PIVOT = [.1352, 1.4089, .0036]                                             # the Gladiator's left guard turns here too


def top(u, v):
    return .0165 + .0095 * smooth(v, .045, .110) + .0045 * smooth(v, .100, .128)


@lru_cache(None)
def over_shoulder():
    """Points over the upper plate's face, both sides: what lies on it asks how near it is."""
    u, v = np.meshgrid(np.linspace(-1.2, 1.2, 60) * R, np.linspace(.0, .122, 50))
    p = cap().at(u, v, top(u, v)).reshape(-1, 3)
    return cKDTree(np.r_[p, p * [-1, 1, 1]])


def low(u, v):
    return .0175 + .0020 * np.cos(u / R) + .0245 * smooth(v, .125, .238)


def parts(dense, b):
    out = []
    for name, e, off, r, st in (("guard_low", LOW_EDGE, low, [.004, .012, .014, .05, .05, .05, .014, .012, .004, .05, .05, .05], [(1.02, .108), (-1.04, .108)]),
                                ("guard_top", TOP_EDGE, top, [.004, .03, .016, .05, .05, .05, .016, .03, .004, .05, .05, .05], [(1.02, .080), (.86, .012), (-.90, .082)])):
        s = droop() if off is low else cap()
        q = np.array(e) * [R, 1]
        p = [panel(name, s, q, dense, PLUM, off, relief=hide_relief(len(e) + len(name), .8, .05, extra=scars), r=r, step=.015),
             binding(name + "_bind", s, q, dense, off, r=r, step=.015, width=.0076, proud=.0010 if name == "guard_top" else .0027, span=(0, 8), pieces=2)]
        if name == "guard_top":
            p += studs("guard_stud", s, [(a * R, v) for a, v in st], dense, off)
        out += ride(p, {name + "_l": 1.})
    return out + mirrored(out)


def scars(p, n, d):
    h, a = marks.gouges(p, n, 78, 14, long=(.008, .026), wide=.0006, deep=.0006)
    return h, dict(edge=.8 * a)
