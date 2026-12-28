"""The bracers: a brown leather cuff with a turned lip at the elbow, a steel plate on its outer half, two straps round the
inside whose ends lie under the plate. Made left, mirrored. Rides the forearm whole."""
from common import *

CALM = .35
HIDES = {"body": ["Body_Forearms with:shirt,hands"]}      # sleeve, bracer and glove together leave none of it bare
from helmet import loop_bar, oval

OUT = 1.45                                            # the way the plate looks: her left, a little back
CUFF, STRAPPED, PLATED = .0105, .0134, .0176          # metres off the arm: the cuff's face, a strap's middle, the plate's face


def arm(b, hull=True):
    e, h = b.rest["lowerarm_l"], b.rest["hand_l"]
    c = b.cloud(["Body_Forearms", "Body_Hands"], lambda p: (p[:, 0] > 0) & (p[:, 2] > .955))
    return Wrap(c, [e, h], hull=hull, soft=(.012, .10))


def worn(p, n, s, t):
    """The cuff's leather: pressed into folds round the wrist, softer ones above."""
    y = k.fbm(p, .03, 61, 2) * 2.2
    folds = np.sin(s * 46 + y * 2.5) * smooth(s, .48, .62) * (1 - smooth(s, .93, .99))
    h = .0008 * k.fbm(p, .022, 31, 3) + .0008 * folds + .0005 * np.sin(s * 19 + y * 3)
    return h - .0008 * np.exp(-((1 - s) / .012) ** 2), dict(pull=.5 * smooth(-folds, .3, 1), edge=np.exp(-((1 - s) / .018) ** 2))


def parts(dense, b):
    w = arm(b)
    L = w.len
    out = []
    lip = lambda s: .0085 * smooth(1 - s, .74, 1.)
    # the cuff's own seam lies under the plate
    cuff = w.sheet(lambda s, t: L * (.205 + .735 * s), lambda s, t: OUT + 2 * np.pi * t * .9999, lambda s, t: CUFF + lip(s) + 0 * t)
    # each inside follows its face row by row: with fewer rows it would come through where the face curves
    r = np.array([0, .12, .28, .52, .78, 1.])
    out.append(k.plate("cuff", cuff, lin(240) if dense else r, lin(300) if dense else lin(18), thick=k.LEATHER, mat=k.BROWN,
                       inner_rows=lin(40) if dense else r[[0, 1, 2, 3, 5]], inner_scale=.3, relief=worn if dense else None))
    # the turned lip: a soft roll over its upper edge
    n = 420 if dense else 17
    t = np.arange(n) / n
    prof = oval(.0075, -.0052, .0032) if dense else np.array([(-.0068, -.0048), (-.0056, .0024), (.0056, .0024), (.0068, -.0036)])
    p, o, ls, _ = cuff.frame(0 * t + .012, t)
    e = cuff.at(0 * t + .05, t) - cuff.at(0 * t, t)
    e /= np.linalg.norm(e, axis=1)[:, None]
    P = p[:, None] + prof[None, :, :1] * e[:, None] + prof[None, :, 1:] * o[:, None]
    out.append(loop_bar("lip", P, prof, dense, 2, mat=k.BROWN,
                        relief=lambda q, m, *_: (.0007 * k.fbm(q, .016, 31, 3), dict(edge=np.full(q.shape[:2], .35)))))
    plate = w.sheet(lambda s, t: L * (.165 + .725 * s - .022 * np.cos((2 * t - 1) * 1.5) * (1 - s)), lambda s, t: OUT + (2 * t - 1) * (1.17 - .20 * s),
                    lambda s, t: PLATED + .011 * smooth(1 - s, .72, 1.) + .0045 * np.cos((2 * t - 1) * 1.2) + .003 * np.exp(-((2 * t - 1) / .22) ** 2) + .002 * smooth(s, .85, 1))
    ROWS = [0, .07, .16, .3, .5, .75, 1]                                     # close together where it flares
    out += armor("plate", plate, ROWS, 9, dense, 31, 14)
    if not dense:
        out[-2] = k.plate("plate", plate, np.array(ROWS), lin(9))
    out += studs("stud", plate, [(.11, .11), (.11, .89), (.90, .13), (.90, .87)], dense, sides=7)
    for i, (h, at) in enumerate(((.405, .050), (.76, None))):
        a = np.linspace(OUT - .86, OUT - 2 * np.pi + .86, 60)                  # by the front to the inside and back
        line = w.sheet(lambda s, t: L * h + .02 * (s - .5), lambda s, t: t, lambda s, t: STRAPPED + lip((L * h / L - .205) / .735) + 0 * s)
        q, o, *_ = line.frame(0 * a + .5, 1 - a)
        out += strap(f"band_{i}", (q, o), dense, at=at, low=14, pieces=1)
    out = carried([k.outward(p) for p in out], "lowerarm_l")       # smithkit's plate winds its faces inward on a limb
    return out + mirrored(out)
