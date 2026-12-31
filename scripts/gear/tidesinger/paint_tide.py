"""Paints a piece of the Tidesinger's set: paint.py's machinery with this set's own materials.

    python tidesinger/paint_tide.py WORK_DIR OUT_DIR [--sizes 2048,1024]

Aged bronze gone sea-green in its hollows and worn bright on its ridges, deep navy wool, sea-dark wool, brown leather edging,
near-black leather, and fine dark bronze mail whose rings are laid here (rings.py). Colors in tone.json, measured against the
picked picture. `edge` marks what is rubbed, `pull` what lies deep, `hole` what is pierced."""
import json
import os
import sys

import tide
import paint
import paint_hide as hide_
from paint import fbm, lin, mix, noise, np, smooth, strokes

HERE = os.path.dirname(os.path.abspath(__file__))
hide_.TONE.clear()
hide_.TONE.update(json.load(open(os.path.join(HERE, "tone.json"))))
tone = hide_.base
PIECE = os.path.basename(sys.argv[1].rstrip("/")) if len(sys.argv) > 1 else ""


def aged(c, seed, green, bright):
    """Bronze: warm where it is rubbed, brown on the flats, green where the sea lay in it."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .045, seed, 3), fbm(p, .012, seed + 1, 4), fbm(p, .0030, seed + 2, 3)
    ridge, deep = c["edge"], np.clip(c["pull"] + 1.15 * (1 - c["ao"]), 0, 1)
    col = np.tile(np.array([.235, .142, .080]), (n, 1)) * (1 + .26 * broad + .20 * mid + .10 * fine)[:, None]
    rough, metal = .45 + .08 * mid + .05 * fine, np.full(n, .94)
    # brown skin in drifts and in the hammer's hollows
    skin = np.clip(.50 * smooth(mid + .9 * broad, -.05, .55) + .30 * (1 - smooth(c["dish"], .05, .45)), 0, 1) * (1 - .7 * ridge)
    col, rough, metal = mix(col, lin(58, 41, 30), .74 * skin), rough + .16 * skin, metal - .22 * skin
    # rubbed on the ridges
    rub = np.clip(ridge * (.62 + .55 * smooth(mid + .5 * fine, -.3, .3)), 0, 1) * (1 - .55 * smooth(deep, .35, .8))
    col, rough = mix(col, np.array([.58, .385, .235]), bright * rub), rough - .13 * rub
    # green: thick in the furrows, thin veils and runs beside them, never on what is rubbed
    run = fbm(p, (.010, .010, .034), seed + 5, 4)
    veil = smooth(.75 * run + .55 * broad + .35 * mid, .03, .42) * .62
    crust = np.clip(smooth(deep + .30 * mid + .15 * fine, .18, .55) + green * veil, 0, 1) * (1 - .82 * rub)
    pat = mix(tone("patina", n), tone("patina_pale", n), smooth(fine + .7 * mid, -.05, .45))
    pat = mix(pat, tone("patina_dark", n), np.clip(.8 * smooth(deep, .55, 1.) + .35 * smooth(-mid - .4 * fine, .0, .4), 0, 1))
    col, rough, metal = mix(col, pat * (1 + .14 * fine)[:, None], .86 * crust), rough + .32 * crust, metal * (1 - .88 * crust)
    s1 = strokes(p, seed + 20, 22, .006, .0002) * (1 - crust)
    col, rough = mix(col, np.array([.60, .43, .28]), .32 * s1), rough - .05 * s1
    pit = smooth(noise(p, .0013, seed + 30), .42, .58) * smooth(fbm(p, .02, seed + 31, 2), 0, .35)
    col = mix(col, lin(40, 34, 28), .35 * pit * (1 - crust))
    return col, np.clip(rough, .22, 1), metal, .00006 * crust * (.4 + fine) + .00002 * fine - .00005 * pit - .00001 * s1


def bronze(c):
    """The shells of the circlet and the clasp are so small that their furrows would fill with green: they are kept polished."""
    if PIECE in ("circlet", "mailcoat"):
        c = c | {"pull": .30 * c["pull"], "ao": .55 + .45 * c["ao"], "edge": np.clip(.25 + c["edge"], 0, 1)}
        return aged(c, 3101, .35, .76)
    return aged(c, 3101, 1., .72)


def bright(c):
    """Rims: handled, so mostly bare metal; green only where they meet the plate."""
    c = c | {"edge": np.clip(.42 + .6 * c["edge"], 0, 1)}
    return aged(c, 3201, .30, .80)


def fitting(c):
    c = c | {"edge": np.clip(.30 + .7 * c["edge"], 0, 1)}
    return aged(c, 3301, .22, .70)


def weave(p, size, seed):
    q = p + .0010 * np.stack([noise(p, .012, seed + i) for i in range(3)], -1)
    x, z = np.sin((q[:, 0] + q[:, 1]) / size * np.pi), np.sin(q[:, 2] / size * np.pi)
    return .5 * np.sign(x * z) * np.sqrt(np.abs(x * z)) + .5 * noise(p, (.006, .006, .0009), seed + 4)


def woolen(c, name, seed, low=None):
    """Fulled wool: faded on the folds' crests, dark in their hollows."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .075, seed, 3), fbm(p, .018, seed + 1, 4), fbm(p, .0030, seed + 2, 3)
    w = weave(p, .0018, seed + 3)
    hang = fbm(p, (.030, .030, .24), seed + 8, 3)
    col = tone(name, n) * (1 + .18 * broad + .15 * mid + .16 * w + .12 * fine + .16 * hang)[:, None]
    worn = np.clip(.62 * c["edge"] * (.5 + .7 * mid) + .22 * smooth(mid + .7 * broad, .10, .60), 0, 1)
    col = mix(col, tone(name + "_worn", n) * (1 + .10 * w)[:, None], .50 * worn)
    deep = np.clip(1.25 * (1 - c["ao"]) + .70 * c["pull"] + .24 * smooth(-broad + .4 * mid, .10, .60) - .06, 0, 1)
    if low:
        deep = np.clip(deep + .45 * smooth(p[:, 2] + .05 * mid, *low) * (.6 + .8 * smooth(fbm(p, .03, seed + 9, 4), -.1, .4)), 0, 1)
    col = mix(col, tone(name + "_dirt", n), .62 * deep)
    return col, .89 + .04 * mid, np.zeros(n), .00007 * w + .00004 * fine


navy = lambda c: woolen(c, "navy", 3401, (.68, .60))
wool = lambda c: woolen(c, "wool", 3501)


def edging(c):
    """Brown leather binding and straps: scuffed pale along every edge. Gloves and cuffs are of a lighter hide."""
    p, name = c["p"], "glove" if PIECE in ("seagloves", "armguards") else "edge"
    col, r, m, h = hide_.leatherlike(c, name, 3601, name + "_worn", .60, .08, .60)
    s = strokes(p, 3650, 14, .016, .0003) * smooth(fbm(p, .05, 3651, 2), -.25, .2)
    return mix(col, tone(name + "_worn", len(p)), .34 * s), r, m, h - .00004 * s


def dark(c):
    """Near-black leather, waxed."""
    p = c["p"]
    col, r, m, h = hide_.leatherlike(c, "dark", 3701, "dark_worn", .56, .05, .56)
    scuff = smooth(fbm(p, (.030, .030, .012), 3752, 4), .16, .42) * smooth(fbm(p, .07, 3753, 2), -.2, .25)
    col = mix(col, tone("dark_worn", len(p)), .26 * scuff)
    if PIECE == "seaboots":
        col = mix(col, tone("dust", len(p)), .26 * smooth(p[:, 2] + .03 * fbm(p, .03, 3754, 3), .09, .01))
    if PIECE == "seabelt":                                       # the sea's green has crept into the belt's edges
        g = np.clip(c["edge"] * smooth(fbm(p, .02, 3760, 3), -.35, .2), 0, 1)
        col = mix(col, tone("patina_dark", len(p)), .55 * g)
    return col, r + .05 * scuff, m, h


def mail(c):
    """Fine bronze rings, each over the row below: bright along the crest, green in patches, black between."""
    import rings
    p, n = c["p"], len(c["p"])
    h, near, gap, who = rings.on(p, PIECE)
    broad, mid = fbm(p, .06, 3801, 3), fbm(p, .016, 3802, 3)
    old = np.clip(.34 + .5 * broad + .35 * mid + 1.1 * (1 - c["ao"]), 0, 1)
    col = np.tile(np.array([.098, .074, .046]), (n, 1)) * (1 + .40 * (who - .5) + .25 * mid)[:, None]
    crest = smooth(near, .66, 1.) * (.55 + .45 * smooth(h, -.0002, .0018))
    col = mix(col, np.array([.40, .305, .195]), .50 * crest * (1 - .5 * old))
    green = smooth(fbm(p, .024, 3803, 3) + .7 * (who - .5) + .5 * broad, .02, .42) * (1 - .45 * crest)
    col = mix(col, tone("patina", n), .42 * green)
    col = mix(col, lin(28, 25, 20), .45 * old * (1 - .5 * crest))
    col = mix(col, lin(10, 10, 9), .93 * gap)
    return (col, np.where(gap > 0, .9, .46 + .12 * old + .22 * green - .08 * crest), np.where(gap > 0, 0., .86 - .55 * green), h)


paint.MATERIALS.clear()
paint.MATERIALS.update({tide.BRONZE: bronze, tide.BRIGHT: bright, tide.NAVY: navy, tide.EDGE: edging, tide.FITTING: fitting, tide.DARK: dark, tide.WOOL: wool,
                        tide.RINGS: mail})

if __name__ == "__main__":
    paint.main()
