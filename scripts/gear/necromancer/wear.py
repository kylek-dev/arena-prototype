"""What wear and the tailor leave on the dense twins of the Gravekeeper: sewn lines, long folds, gathers over the belt, and
old bone. `d` is metres from a panel's cut edge; attributes as in nightblade/leather.py."""
from base import *

# the sewn lines that shape the bodice, half widths at heights, before and behind; below the belt they go on as angles
FRONT = ([1.07, 1.14, 1.22, 1.30, 1.345, 1.385], [.080, .084, .092, .107, .126, .156])
BACK = ([1.07, 1.14, 1.24, 1.32, 1.37, 1.41], [.058, .058, .070, .088, .110, .150])
SKIRT = (.60, 2.66)


def sewn(x):
    """A sewn line `x` metres away: pressed in, the cloth beside it swelling a little."""
    x = np.abs(x)
    g, lip = np.exp(-(x / .0014) ** 2), np.exp(-((x - .0046) / .0024) ** 2)
    return -.0014 * g + .0006 * lip, g, lip


def ridges(q, size, seed, sharp=1.8):
    m = noise(q, size, seed) + .4 * noise(q, size * .45, seed + 1)
    return np.clip(1 - np.abs(m) * sharp, 0, 1) ** 1.7


def coat(p, n, d=None):
    """Heavy worn cloth: its cut, folds that fall from the belt, gathers over it, crossed folds at the elbow."""
    x, z = np.abs(p[..., 0]), p[..., 2]
    a = np.abs(angle(p))
    trunk = smooth(x, .185, .165) * (z > 1.0)
    X = np.where(p[..., 1] < .045, np.interp(z, *FRONT), np.interp(z, *BACK))
    top = np.where(p[..., 1] < .045, FRONT[0][-1], BACK[0][-1])
    h1, g1, l1 = sewn(np.where(z < 1.07, 1., x - X))
    on = trunk * smooth(z, top + .004, top - .004)
    r = np.hypot(p[..., 0], p[..., 1] - .045)
    h2, g2, l2 = sewn(np.where(z > 1.09, 1., np.minimum(np.abs(a - SKIRT[0]), np.abs(a - SKIRT[1])) * r))
    low = smooth(z, .55, .95)
    h3, g3, l3 = sewn(np.where((p[..., 1] > .045) & (x < .05) & (z > 1.07), x, 1.))                       # down her back
    h, g, lip = h1 * on + h2 * low + h3, np.clip(g1 * on + g2 * low + g3, 0, 1), np.clip(l1 * on + l2 * low + l3, 0, 1)
    # long folds below the belt, a hand apart, that wander a little
    s = smooth(z, 1.06, .90) * (z < 1.08)
    q = np.stack([a * .20 + .012 * noise(p, .16, 901), 0 * a, z * .09], -1)
    long_ = ridges(q, .050, 902, 1.5) * s * np.where(p[..., 0] > 0, 1, .9)
    # gathers over the belt
    up = np.exp(-((z - 1.158) / .026) ** 2) * trunk
    gather = ridges(np.stack([a * .14 + .4 * z, 0 * a, z * 1.5], -1), .026, 904) * up
    pulls = ridges(p * [1, 1, 1.6] + .010 * noise(p, .05, 905)[..., None], .055, 906) * smooth(noise(p, .10, 907), -.35, .35)
    b = fbm(p, .05, 908, 3)
    h = h + .0040 * long_ + .0022 * gather + .0017 * pulls + .0009 * b
    e = 0.
    if d is not None and np.ndim(d):
        e = np.exp(-(d / .0030) ** 2)
        h = h - .0008 * np.exp(-(d / .0014) ** 2)
    f = np.clip(.75 * long_ + .6 * gather + .55 * pulls + .2 * b, 0, 1)
    return h, dict(edge=np.clip(f + .65 * lip + .8 * e, 0, 1), pull=np.clip(.55 * g + .28 * np.clip(-b, 0, 1) + .25 * s * (long_ < .05), 0, 1), hole=0 * h)


def strip(p, n, d):
    """The purple edge: a doubled strip, sewn along both its sides."""
    h, g, lip = sewn(np.asarray(d) - .0046)
    b = fbm(p, .03, 921, 3)
    r = ridges(p, .024, 922) * .5
    return .7 * h + .0006 * b + .0007 * r, dict(edge=np.clip(np.exp(-(np.asarray(d) / .0022) ** 2) + .5 * lip + .3 * r, 0, 1), pull=np.clip(.8 * g, 0, 1), hole=0 * h)


def trousers(p, n, d=None):
    """Plain wool that has been knelt in."""
    r = ridges(p * [1, 1, 1.7] + .012 * noise(p, .05, 941)[..., None], .050, 942) * smooth(noise(p, .09, 943), -.5, .3)
    knee = np.exp(-((p[..., 2] - .50) / .07) ** 2)
    b = fbm(p, .05, 944, 3)
    x = np.abs(p[..., 0]) - .115
    h, g, lip = sewn(np.where((x > .02), p[..., 1] - .045, 1.))
    return h + .0024 * r * (1 + .8 * knee) + .0009 * b, dict(edge=np.clip(.75 * r + .25 * b + .4 * lip, 0, 1), pull=np.clip(.35 * np.clip(-b, 0, 1) + .8 * g, 0, 1), hole=0 * r)


def old_bone(seed, worn=1.):
    """Old bone, handled smooth: long low swells along its grain, hairline cracks running in from its edge, a few chips and
    a drift of pits where its skin is gone."""
    def relief(p, n, d):
        d = np.asarray(d)
        swell = fbm(p, .045, seed, 3)
        grain = noise(p, (.012, .012, .0032), seed + 6)
        c = np.clip(1 - np.abs(noise(p * [1.5, 1.5, .6], .026, seed + 1)) * 13, 0, 1) * smooth(noise(p, .035, seed + 2), .05, .35) * np.exp(-np.clip(d - .012, 0, 1) / .012)
        pit = np.clip(noise(p, .0042, seed + 3) - .36, 0, 1) * smooth(noise(p, .04, seed + 4), .22, .50) * worn
        chip = np.clip(1 - np.abs(d - .001) / .0045, 0, 1) * smooth(noise(p, .010, seed + 5), .05, .30)
        h = .0017 * swell + .00022 * grain - .0010 * c - .0013 * pit - .0017 * chip - .0013 * np.exp(-(d / .0022) ** 2)
        return h, dict(edge=np.clip(np.exp(-((d - .0035) / .0035) ** 2) + .45 * swell, 0, 1), cut=np.clip(c, 0, 1), dish=np.clip(pit * 2.4, 0, 1), pull=np.clip(chip, 0, 1))
    return relief


def strap(p, n, d):
    """The belt's leather: thick, creased across where it bends, its edges beaten down."""
    h, a = hide_relief(61, .7, .030, edge=.0075)(p, n, d)
    return h - .0006 * np.exp(-(np.asarray(d) / .003) ** 2), a
