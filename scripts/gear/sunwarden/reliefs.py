"""What wear leaves on the dense twins of the Sunwarden's set: folds in wool, felt and the tabard, blows in steel, creases
in scuffed leather. The mail's rings and the weaves are finer than a dense mesh is worth: rings.py and paint_ash.py lay
those on the sheet itself. `d` is metres from a panel's cut edge; attributes as in nightblade/leather.py."""
from base import *
import marks

EVEN = lambda p, *_: (np.zeros(p.shape[:-1]), {})                    # as it is: the rings come later


def creases(p, size, seed, sharp=1.9):
    """Soft ridges that run into each other, 0 to 1."""
    q = p + .30 * size * noise(p, size * 1.4, seed)[..., None]
    m = noise(q, size, seed + 1) + .4 * noise(q, size * .45, seed + 2)
    return np.clip(1 - np.abs(m) * sharp, 0, 1) ** 2 * smooth(noise(p, size * 2.2, seed + 3), -.45, .35)


def wool(p, n, d=None, seed=501, size=.050, deep=.0022, way=(1, 1, 1.5)):
    r = creases(p * np.asarray(way), size, seed)
    b = fbm(p, .05, seed + 9, 3)
    return deep * r + .0009 * b, dict(edge=np.clip(.75 * r + .25 * b, 0, 1), pull=np.clip(.35 * np.clip(-b, 0, 1) + .25 * (1 - r) * (b < 0), 0, 1), hole=0 * r)


def blows(seed, nicks=8):
    """Hammered steel on a panel or a ribbon: broad dents, a few nicks, its edge dressed."""
    f = marks.steel_relief(seed, nicks)

    def relief(p, n, d):
        h, a = f(p, n, None, None)
        rim = np.exp(-(d / .0022) ** 2)
        return h - .0007 * rim, dict(a, edge=rim)
    return relief


def scuffed(seed, extra=None, creased=.8, size=.05, edge=.0055):
    return hide_relief(seed, creased, size, edge=edge, extra=extra)


def line_of(points):
    """A sewn line through points: how deep it lies and the swell of the two edges beside it."""
    t = cKDTree(curve(points, 600))

    def f(p, n=None, d=None):
        x = t.query(np.asarray(p).reshape(-1, 3), distance_upper_bound=.03)[0].reshape(np.shape(p)[:-1])
        x = np.minimum(x, .03)
        g, lip = np.exp(-(x / .0013) ** 2), np.exp(-((x - .0042) / .0020) ** 2)
        return -.0015 * g + .0006 * lip, dict(pull=g, edge=.7 * lip)
    return f


def tabard(back):
    """Old heavy linen: long folds from under the belt, short ones gathered over it, a hem folded and sewn along its sides."""
    def relief(p, n, d):
        x, z = p[..., 0], p[..., 2]
        s = 7 if back else 3
        fall_ = smooth(z, 1.055, 1.00) * (.35 + .65 * smooth(z, .62, .98))
        u = x + .012 * noise(p * [0, 0, 1.], .16, 520 + s) + .004 * noise(p, .05, 521 + s)
        w = noise(np.stack([u, 0 * u, z * .10], -1), .046, 522 + s) + .35 * noise(np.stack([u, 0 * u, z * .16], -1), .021, 523 + s)
        r = np.clip(1 - np.abs(w) * 1.7, 0, 1) ** 1.6 * fall_
        up = np.exp(-((z - 1.150) / .034) ** 2) * np.clip(1 - np.abs(noise(np.stack([u, 0 * u, z * .35], -1), .030, 525 + s)) * 1.7, 0, 1) ** 2
        soft = fbm(p, .07, 526 + s, 3)
        hem = np.exp(-((d - .0125) / .0011) ** 2) * (z < 1.40)
        if not back:
            hem = hem * smooth(z, .598, .612)                            # its front hem is torn off
        fold = smooth(d, .0135, .0118) * (hem.max() > 0) * (z < 1.40)
        h = .0044 * r + .0030 * up + .0012 * soft + .0006 * fold - .0009 * hem - .0008 * np.exp(-(d / .0012) ** 2)
        return h, dict(edge=np.clip(.6 * r + .6 * up + .55 * np.exp(-(d / .0022) ** 2), 0, 1), pull=np.clip(.9 * hem + .30 * np.clip(-w, 0, 1) * fall_, 0, 1), hole=0 * h)
    return relief


def felt(P, N, x, z):
    """The hood's felt: `x` 0 at the rim to 1 at the seam behind, `z` height. Long soft folds fall from under the band down
    and forward from the seam; the seam itself is a groove between two raised edges from the crown to the hem."""
    low = smooth(z, 1.690, 1.640)
    u = 3.1 * (1 - x) - (1.69 - z) * 9.0 + .22 * noise(P, .06, 541)
    w = np.sin(2 * np.pi * u) * smooth(x, .16, .36) * smooth(1 - x, .02, .10)
    v = np.sin(2 * np.pi * (1.45 * (1 - x) + (1.69 - z) * 5.0 + .35 + .2 * noise(P, .07, 542))) * smooth(x, .16, .34)
    big = (.0024 * np.sign(w) * np.abs(w) ** .8 + .0030 * v) * low
    c = creases(P * [1, 1, .7], .040, 543)
    side = (1 - x) * .28                                                 # metres from the seam, about
    g, lip = np.exp(-(side / .0017) ** 2), np.exp(-((side - .0055) / .0030) ** 2)
    h = big + .0010 * c * low + .0008 * fbm(P, .03, 544, 3) - .0022 * g + .0012 * lip
    return h, dict(edge=np.clip(.5 * np.clip(w, 0, 1) * low + .5 * np.clip(v, 0, 1) * low + .4 * c * low + .6 * lip, 0, 1),
                   pull=np.clip(.55 * np.clip(-w, 0, 1) * low + .5 * np.clip(-v, 0, 1) * low + .45 * g, 0, 1), hole=0 * h)
