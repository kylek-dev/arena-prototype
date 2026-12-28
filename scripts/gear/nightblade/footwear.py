"""The boots: a charcoal foot and a high soft shaft cut open behind, plum straps wound round it, crossed on the shin.
The last, the foot and the sole's making come from gladiator/boots.py."""
from forms import *

HIDES = {"body": ["Body_Feet", "Body_Shins"], "trousers": [":1"]}
TOP = .474
C = .36                                          # forms.last: once round
SHAFT = .0036
loose = lambda z: .0012 * smooth(z, .33, .41) + .0050 * smooth(z, .435, .475)


def off(u, v):
    a = 2 * np.pi * u / C
    return SHAFT + loose(v) + slouch(v) + .0014 * np.exp(-((v - .235) / .020) ** 2) * np.sin(a * 2 + 1)


slouch = lambda v: .0042 * np.exp(-((v - .140) / .011) ** 2) + .0030 * np.exp(-((v - .112) / .009) ** 2) - .0016 * np.exp(-((v - .126) / .006) ** 2)


hem = lambda u: .166 + 0 * u


def slack(p, n, d):
    """Rolls at the ankle and faint ones up the shaft; the seam behind."""
    z = p[..., 2]
    a = np.arctan2(np.abs(p[..., 0]) - .15, .06 - p[..., 1])
    y = z + .007 * np.sin(a * 2 + 1.0) + .004 * np.sin(a * 3 + 2.2) + .007 * noise(p, .035, 61)
    s = np.sin(y / .0195 * 2 * np.pi)
    f = ((.5 + .5 * s) ** .6 - .62) * (smooth(z, .095, .115) * (1 - smooth(z, .165, .225)) + .35 * smooth(z, .20, .23) * (1 - smooth(z, .26, .30)) + .45 * smooth(z, .415, .435)) * (.65 + .6 * noise(p, .04, 62))
    return .0044 * f, dict(pull=np.clip(-f * 1.3, 0, 1), edge=np.clip(f * .9, 0, 1))


def worn(p, n):
    """The foot's face, to the same wear as the shaft's."""
    q = p.reshape(-1, 3)
    d = np.full(len(q), 9.)
    h, a = hide_relief(21, 1., .05, (1, 1, 1.3), extra=slack, edge=0)(q, n.reshape(-1, 3), d)
    s = np.abs(q[:, 0] - np.interp(q[:, 2], [0, .17], [.150, .148]))
    g = np.exp(-(s / .0014) ** 2) * (q[:, 1] > .08)                # the seam at the heel
    # creases where the toes bend
    t = np.exp(-((q[:, 1] + .062) / .022) ** 2) * smooth(q[:, 2], .030, .045)
    c = np.clip(np.sin((q[:, 1] + .35 * np.abs(q[:, 0] - .15) + .014 * noise(q, .04, 65)) / .0155 * 2 * np.pi), -1, 1) * t * np.clip(.5 + noise(q, .03, 66), 0, 1)
    h = h - .0014 * g + .0005 * c
    return h.reshape(p.shape[:-1]), {x: np.clip(y, 0, 1).reshape(p.shape[:-1]) for x, y in dict(edge=a["edge"] + .3 * np.clip(c, 0, 1), pull=a["pull"] + g + .5 * np.clip(-c, 0, 1), hole=a["hole"]).items()}


def parts(dense, b):
    s = last()
    w = s.last
    gb = __import__("boots")
    out = []
    Z = np.array([.170, .154, .140, .127, .114, .101, .088, .074, .061, .049, .038, .027, .016, .005])        # up under the ankle strap
    y = lin(len(Z))

    def leaf(x, t):
        z = np.interp(x, y, Z)
        return w.at(z, gb.once(t), (SHAFT + slouch(z)) * (.12 + .88 * smooth(z, .06, .125)) - .0015 * smooth(z, .012, .005))
    foot = gb.hide("foot", leaf, y, 19, dense, lambda p, n, x, t: worn(p, n), every=True)
    foot.mat = CHARCOAL
    out.append(gb.bend(foot, b))
    sole = gb.sole(w, dense)
    out.append(gb.bend(sole, b))
    # the shaft: one piece, its edges meeting behind, open there at the top
    e = .0006
    us = np.linspace(e, C - e, 200 if dense else 17)
    q = np.r_[np.c_[us, hem(us)], [(C - e, .418), (C - .027, TOP + .003)], np.c_[np.linspace(C - .05, .05, 60 if dense else 9), TOP - .004 * np.sin(np.linspace(0, np.pi, 60 if dense else 9))], [(.027, TOP + .003), (e, .418)]]
    out.append(gb.bend(panel("shaft", s, q, dense, CHARCOAL, off, thick=.0034, relief=hide_relief(21, 1., .05, (1, 1, 1.3), extra=slack), r=0, step=.030, fine=.0012), b))
    i0, i1 = len(us), len(q) - 1
    out.append(gb.bend(binding("shaft_bind", s, q, dense, off, thick=.0034, r=0, step=.03, width=.0050, proud=.0008, span=(i0, i1), pieces=2), b))
    out[-1].mat = CHARCOAL
    # the straps
    calf = {"calf_l": 1}
    strap_ = lambda n, line, wd, o=0., low=22: ribbon(n, s, line, wd, dense, PLUM, lambda x, y, line=line, o=o: SHAFT + loose(line(np.ravel(x[:, 0]))[:, 1])[:, None] + .0036 + (o(x) if callable(o) else o), thick=.0034, low=low, closed=True, pieces=2)
    ring = lambda z, t=0.: (lambda x: np.c_[C * np.asarray(x, float), z + t * np.cos(2 * np.pi * np.asarray(x, float))])
    out += ride([strap_("strap_top", ring(.397, -.002), .031), strap_("strap_low", ring(.170), .029)], calf)

    out += ride([crossed(s, dense)], calf)
    return out + mirrored(out)


def crossed(s, dense):
    """One long strap wound twice round: over the calf, down across the shin, round lower, and up across the shin again."""
    hi, lo = .3630, .2880

    def line(x):
        x = np.asarray(x, float)
        a = .17                                                   # a turn's eighth each side of the shin: the slanting part
        y = x % 1
        s_ = np.interp(y, [0, a / 2, .5 - a / 2, .5 + a / 2, 1 - a / 2, 1], [0, 1, 1, -1, -1, 0])
        return np.c_[C * (.5 + 2 * x), (hi + lo) / 2 + (hi - lo) / 2 * s_]
    top = lambda x: .0050 * smooth(np.abs(x - .5), .115, .055)
    return ribbon("cross", s, line, .029, dense, PLUM, lambda x, y: SHAFT + loose(line(x[:, 0])[:, 1])[:, None] + .0036 + top(x), thick=.0034, low=48, closed=True, pieces=4)
