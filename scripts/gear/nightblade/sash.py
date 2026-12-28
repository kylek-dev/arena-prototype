"""What she wears round the waist: a dusty violet sash wound flat, two plum belts crossed over it, a pouch on each hip."""
from forms import *

HIDES = {"jacket": [], "trousers": [":2"]}
MID, HIGH = 1.086, .134                          # the sash's middle and height
def OUT(z):
    """Its face off her waist: tight under the belts, standing off a little at its upper edge."""
    return np.interp(z, [1.02, 1.05, 1.11, 1.15], [.0140, .0105, .0100, .0180])


BELT = .036
CROSS = .030                                     # how far a belt climbs from the middle to her side


def sash(w, dense):
    def off(x, y):
        a = 2 * np.pi * x
        slant = y * .5 * HIGH + .016 * np.sin(a + .7) + .008 * np.sin(2 * a + 2)
        f = np.sin(slant / .044 * 2 * np.pi + .5 * np.sin(3 * a))
        return OUT(MID + y * HIGH / 2) + .0034 * f * (1 - .75 * np.abs(y) ** 5) * (.35 + .65 * smooth(np.abs(y), .25, .62)) + .0011 * np.sin(slant / .021 * 2 * np.pi + 1.3 + np.sin(2 * a)) - .0025 * np.abs(y) ** 6

    def line(x):
        a = 2 * np.pi * np.asarray(x, float)
        return np.c_[a * w.R, MID + .008 * (.5 - .5 * np.cos(a)) + .0025 * np.sin(3 * a)]
    return ribbon("sash", w, line, HIGH, dense, SASH, off, thick=.004, low=40, across=10, closed=True, relief=wound, pieces=3)


def wound(p, n, d):
    """Long folds that run round her a little aslant, sharp above and soft below, some dying out; a rolled edge."""
    a = np.arctan2(p[..., 0], .05 - p[..., 1])
    z = p[..., 2] + .013 * np.sin(a + .7) + .006 * np.sin(2 * a + 2) + .004 * noise(p * [.3, .3, 1.], .05, 551)
    h, up, deep = 0 * z, 0 * z, 0 * z
    for i, (l, w, o) in enumerate(((.027, 1., .0), (.0165, .6, .4))):
        s = (z / l + o + .12 * noise(p, .10, 555 + i)) % 1
        f = np.where(s < .72, s / .72, (1 - s) / .28)                       # climbs slowly, drops fast
        f = f * f * (3 - 2 * f)
        k_ = w * smooth(noise(p * [.55, .55, 1.6], .07, 560 + i), -.55, .25)
        h, up, deep = h + .0036 * k_ * (f - .5), up + k_ * np.clip(f - .55, 0, 1) * 1.2, deep + k_ * np.clip(.35 - f, 0, 1) * 1.8
    h = h + .0004 * noise(p, .012, 554) - .0012 * np.exp(-(d / .0022) ** 2)
    return h, dict(edge=np.clip(.85 * up + .6 * np.exp(-(d / .003) ** 2), 0, 1), pull=np.clip(deep, 0, 1), hole=0 * h)


def holes(at):
    """A belt's face with holes punched along its middle."""
    def f(p, n, d):
        h, a = strap_relief(p, n, d)
        for c in at:
            g = 1 - smooth(np.linalg.norm(p - c, axis=-1), .0021, .0030)
            h = h - .0026 * g
            a["hole"] = np.maximum(a["hole"], g)
        return h, a
    return f


def height(m, a):
    return 1.0805 - m * CROSS * np.sin(a)


def lift(m, a):
    """The belts change places: the buckled one lies on top in front, the other behind."""
    return OUT(1.08) + .0066 + .0046 * smooth(m * np.cos(a), .15, .62)


# ---- the pouch: a box whose section (depth, height) runs along its width ----
D, H, W = .042, .134, .092


def pouch_section(n):
    q = rounded([(-D / 2, -H / 2), (D / 2, -H / 2), (D / 2 - .006, H / 2), (-D / 2, H / 2)], [.012, .014, .016, .008], .006 if n else .03, 12 if n else 3)
    return q


def pouch(dense, b):
    f = hips()[1]
    turn = np.radians(57)
    out, wide = np.array([np.sin(turn), -np.cos(turn), 0]), np.array([np.cos(turn), np.sin(turn), 0])
    t = np.radians(11)
    up, out = np.array([0, 0, 1.]) * np.cos(t) - out * np.sin(t), out * np.cos(t) + np.array([0, 0, 1.]) * np.sin(t)
    c = f.at(np.array(np.radians(59) * f.R), np.array(1.020), .0105)[()] + out * D / 2 + wide * .004
    side = Surf(lambda u, v, o: c + u[..., None] * out + v[..., None] * up - (W / 2 + o)[..., None] * wide)              # its front end
    q = pouch_section(dense)
    kw = dict(thick=W, r=0, step=.05, inner=.9)
    parts_ = [panel("pouch", side, q, dense, PLUM, 0., relief=hide_relief(33, .8, .035, edge=.009), fine=.0012, group="pouch", **kw)]
    for i, m in enumerate((1, -1)):
        end = Surf(lambda u, v, o, m=m: c + u[..., None] * out + v[..., None] * up - m * (W / 2 + o)[..., None] * wide)
        w = binding(f"pouch_pipe_{i}", end, q, dense, .0002, thick=.0045, r=0, width=.0044, proud=.0010, step=1, pieces=1)
        w.mat = PLUM
        parts_.append(w)
    # the flap: over the top and down the face
    s = np.array([(-D / 2, H / 2 - .010), (-D / 2 + .004, H / 2 + .0005), (D / 2 - .020, H / 2 + .0010), (D / 2 - .0065, H / 2 - .009), (D / 2 + .0015, -H / 2 + .02), (D / 2 + .003, -H / 2)])
    s = np.array(curve(s, 90))
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(s, axis=0), axis=1))]
    tn = np.gradient(s, axis=0)
    tn /= np.linalg.norm(tn, axis=1)[:, None]
    nn = np.c_[-tn[:, 1], tn[:, 0]]
    nn *= np.sign((nn * (s - [0, 0])).sum(1).mean())

    def lay(u, v, o):
        x = np.clip(v, 0, al[-1])
        p = np.stack([np.interp(x, al, s[:, i]) for i in (0, 1)], -1) + np.stack([np.interp(x, al, nn[:, i]) for i in (0, 1)], -1) * o[..., None]
        return c + p[..., :1] * out + p[..., 1:] * up + u[..., None] * wide
    flap = Surf(lay)
    w = W / 2 + .0022
    L = .128
    o = [(-w, .004), (w, .004), (w, L - .030), (.017, L - .019), (.009, L), (-.009, L), (-.017, L - .019), (-w, L - .030)]
    parts_.append(panel("pouch_flap", flap, o, dense, PLUM, .0052, thick=.0034, relief=hide_relief(35, .9, .035), r=[.001, .001, .014, .010, .008, .008, .010, .014], step=.030, group="pouch_flap"))
    e = binding("pouch_flap_bind", flap, o, dense, .0052, thick=.0034, r=[.001, .001, .014, .010, .008, .008, .010, .014], width=.0044, proud=.0008, step=.03, pieces=1)
    e.mat = PLUM
    parts_.append(e)
    parts_ += studs("pouch_stud", flap, [(0, L - .011)], dense, .0052, .0105)
    # what it hangs by
    return parts_, {"pelvis": .55, "thigh_l": .45}


def parts(dense, b):
    w = hips()[0]
    out = [sash(w, dense)]
    for m, n in ((1, "belt"), (-1, "belt_under")):
        line = lambda x, m=m: np.c_[2 * np.pi * np.asarray(x, float) * w.R, height(m, 2 * np.pi * np.asarray(x, float))]
        at = [w.at(np.array(w.by_x(x, 1.08)), np.array(height(1, w.by_x(x, 1.08) / w.R)), lift(1, w.by_x(x, 1.08) / w.R)) for x in (-.075, -.045, .022)] if m > 0 else []
        out.append(ribbon(n, w, line, BELT, dense, PLUM, lambda x, y, m=m: lift(m, 2 * np.pi * x), thick=.0040, low=40, closed=True, relief=holes(at), pieces=3))
    # the buckle, and the two keepers beside it
    def at(x, y):
        u = -.006 + y
        a = u / w.R
        return w.frame(u, height(1, a) + x, lift(1, a) + .0024)
    out += frame_buckle("belt_buckle", at, dense, (.0245, .0245), (.0028, .0024))
    for i, x in enumerate((.041, .083)):
        u = float(w.by_x(x, 1.07))
        a = u / w.R
        z = height(1, a)
        out.append(ribbon(f"keeper_{i}", w, lambda s, u=u, z=z: np.c_[u + 0 * np.asarray(s) + .004 * (np.asarray(s) - .5), z + (np.asarray(s) - .5) * .046], .0105, dense, BINDING,
                          lambda s, y, a=a: lift(1, a) + .0036 - .005 * np.abs(2 * s - 1) ** 6, thick=.0050, low=5, relief=strap_relief, pieces=1))
    for p in out:
        waist(p, b)
    q, j = pouch(dense, b)
    q = ride(q, j)
    return out + q + mirrored(q)


def waist(p, b):
    """The sash goes with the pelvis, its upper edge a little with the back."""
    x = .55 * smooth(p.v[:, 2], 1.085, 1.155)
    p.carry = {"pelvis": 1 - x, "spine_01": x}
    return p
