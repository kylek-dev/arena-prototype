"""Paints a piece of the Nightblade's set: paint.py's machinery with this set's own materials.

    python nightblade/paint_hide.py WORK_DIR OUT_DIR [--sizes 2048,1024]

Matte charcoal leather with worn gray high places, dark plum leather, gray worn binding, a dusty violet sash, near-black
cloth, blackened steel, dull silver studs. `edge` marks what is rubbed, `pull` what lies deep, `hole` what is pierced."""
import json
import os
import sys

import leather  # noqa: F401  (finds the shared tools)
import paint
from paint import fbm, hide, lin, mix, noise, np, smooth, strokes

TONE = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tone.json")))         # measured against the concept
LIGHTER = {"mantle": ("plum", "plum_worn", 1.2)}                            # the shoulder plates stand in their own shade
for *names, by in [LIGHTER[p] for p in LIGHTER if len(sys.argv) > 1 and os.path.basename(sys.argv[1].rstrip("/")) == p]:
    TONE.update({n: [x * by for x in TONE[n]] for n in names})
base = lambda name, n: np.tile(lin(*TONE[name]), (n, 1))


def skin(p, seed, size=.0021):
    """Grain, and the net of fine cracks in dry leather."""
    g = .6 * hide(p, size, seed) + .4 * hide(p, size * .5, seed + 1)
    c = 1 - smooth(np.abs(noise(p, .0065, seed + 2) + .45 * noise(p, .0028, seed + 3)), 0, .085)
    return g, c * smooth(fbm(p, .035, seed + 4, 2), -.15, .30)


def leatherlike(c, name, seed, pale, scuff, dust, rough):
    """One recipe for both leathers: cloudy dye, dark creases, pale dry wear on what stands out, dust in what lies deep."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .055, seed, 3), fbm(p, .015, seed + 1, 4), fbm(p, .0034, seed + 2, 3)
    g, crack = skin(p, seed + 5)
    col = base(name, n) * (1 + .22 * broad + .13 * mid + .12 * fine)[:, None]
    col = col * (1 - .34 * g - .30 * crack)[:, None]
    # worn: on edges and swells the dye is gone, in patches rather than lines
    patch = smooth(mid + .55 * broad + .25 * fine, -.10, .50)
    worn = np.clip(1.05 * c["edge"] * (.25 + .95 * patch) + .16 * smooth(mid + .9 * broad, .20, .85), 0, 1)
    col = mix(col, base(pale, n) * (1 + .30 * fine + .25 * mid)[:, None], scuff * worn)
    s = strokes(p, seed + 20, 9, .014, .00028) * smooth(fbm(p, .05, seed + 21, 2), -.15, .3)
    col = mix(col, base(pale, n), .34 * s)
    deep = np.clip(1.5 * (1 - c["ao"]) + .90 * c["pull"] + .45 * np.exp(-c["near_bronze"] / .0035) + .14 * smooth(-broad - .3 * mid, .1, .7) - .10, 0, 1)
    col = mix(col, base("dirt", n), .72 * deep)
    # dry dust settled in some hollows
    d = smooth(fbm(p, .028, seed + 30, 4) + .35 * c["pull"], .22, .62) * (1 - .5 * deep)
    col = mix(col, base("dust", n), dust * d)
    col = mix(col, lin(9, 8, 8), c["hole"])
    r = rough + .10 * g + .07 * worn + .10 * deep + .05 * mid + .06 * d - .05 * s
    return col, r, np.zeros(n), -.00012 * g - .00016 * crack + .00003 * fine - .00003 * s


charcoal = lambda c: leatherlike(c, "charcoal", 1301, "charcoal_worn", .60, .05, .54)
plum = lambda c: leatherlike(c, "plum", 1401, "plum_worn", .46, .04, .50)


def edging(c):
    """The binding: gray leather gone pale, dark in its stitches and where it meets the panel."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .04, 1501, 3), fbm(p, .010, 1502, 4), fbm(p, .0026, 1503, 3)
    g, crack = skin(p, 1505, .0017)
    col = base("binding", n) * (1 + .26 * broad + .34 * mid + .16 * fine)[:, None] * (1 - .28 * g - .40 * crack)[:, None]
    worn = np.clip(c["edge"] * (.15 + 1.1 * smooth(mid + .6 * broad + .3 * fine, -.1, .5)), 0, 1)
    col = mix(col, base("binding_worn", n), .55 * worn)
    dark = np.clip(1.4 * (1 - c["ao"]) + .8 * c["pull"] + .4 * smooth(-mid - .5 * broad, .05, .5) - .08, 0, 1)
    col = mix(col, base("dirt", n), .62 * dark)
    col = mix(col, lin(12, 11, 11), c["hole"])
    return col, .66 + .08 * g + .06 * dark, np.zeros(n), -.00009 * g - .00014 * crack


def weave(p, size, seed):
    q = p + .0012 * np.stack([noise(p, .012, seed + i) for i in range(3)], -1)
    return .5 * np.sin((q[:, 0] + q[:, 1]) / size * np.pi) * np.sin(q[:, 2] / size * np.pi) + .5 * noise(p, (.006, .006, .0009), seed + 4)


def sash(c):
    """Dusty violet cloth: faded on the folds, dark between them."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .06, 1601, 3), fbm(p, .014, 1602, 4), fbm(p, .0026, 1603, 3)
    w = weave(p, .0011, 1604)
    col = base("sash", n) * (1 + .16 * broad + .10 * mid + .14 * w + .08 * fine)[:, None]
    col = mix(col, base("sash_worn", n), np.clip(.55 * c["edge"] * (.6 + .6 * mid) + .18 * smooth(mid + broad, .1, .6), 0, 1))
    deep = np.clip(1.4 * (1 - c["ao"]) + .62 * c["pull"] + .25 * smooth(-broad, .1, .5) - .08, 0, 1)
    return mix(col, base("dirt", n), .66 * deep), .88 + .04 * mid, np.zeros(n), .00008 * w + .00003 * fine


def trousers(c):
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .07, 1701, 3), fbm(p, .016, 1702, 4), fbm(p, .0028, 1703, 3)
    w = weave(p, .0012, 1704)
    col = base("trousers", n) * (1 + .30 * broad + .24 * mid + .15 * w + .10 * fine)[:, None]
    col = mix(col, base("trousers_worn", n), np.clip(.50 * c["edge"] + .30 * smooth(mid + .6 * broad, .1, .6), 0, 1))
    deep = np.clip(1.3 * (1 - c["ao"]) + .65 * c["pull"] - .08, 0, 1)
    return mix(col, base("dirt", n), .60 * deep), .87 + .05 * mid, np.zeros(n), .00009 * w + .00003 * fine


def black(c):
    """Blackened steel, rubbed to gray where hands touch it."""
    p, n = c["p"], len(c["p"])
    mid, fine = fbm(p, .008, 1801, 3), fbm(p, .002, 1802, 3)
    col = np.full((n, 3), .040) * (1 + .4 * mid + .2 * fine)[:, None] * [1., .99, 1.]
    rub = smooth(c["dish"], .45, .95) * smooth(mid + .4 * fine, -.25, .35)
    col = mix(col, np.array([.30, .30, .30]), .50 * rub)
    dark = np.clip(1.5 * (1 - c["ao"]) - .1, 0, 1)
    return mix(col, lin(14, 13, 13), .8 * dark), .46 + .12 * mid - .10 * rub + .2 * dark, np.full(n, .85) - .2 * dark, .00003 * fine


def silver(c):
    p, n = c["p"], len(c["p"])
    mid, fine = fbm(p, .005, 1901, 3), fbm(p, .0014, 1902, 3)
    col = np.full((n, 3), .40) * (1 + .3 * mid + .2 * fine)[:, None] * [1, .99, .97]
    dark = np.clip(1.7 * (1 - c["ao"]) + .5 * (1 - smooth(c["dish"], .1, .6)) + .4 * smooth(-mid, .1, .5) - .1, 0, 1)
    return mix(col, lin(38, 36, 36), .8 * dark), .40 + .1 * mid + .25 * dark, np.full(n, .90) - .25 * dark, .00003 * fine


paint.MATERIALS.clear()
paint.MATERIALS.update({leather.SILVER: silver, leather.BINDING: edging, leather.CHARCOAL: charcoal, leather.PLUM: plum, leather.BLACK: black,
                        leather.SASH: sash, leather.TROUSER: trousers, leather.THREAD: edging})

if __name__ == "__main__":
    paint.main()
