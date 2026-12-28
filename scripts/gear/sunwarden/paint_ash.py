"""Paints a piece of the Sunwarden's set: paint.py's machinery with this set's own materials.

    python sunwarden/paint_ash.py WORK_DIR OUT_DIR [--sizes 2048,1024]

Ash gray wool and felt, burnt orange linen with the charred sun, worn brown leather, a laid rope, dark satin steel and
mail whose rings are laid here (rings.py). Colors in tone.json, measured against the picked picture."""
import json
import os
import sys

import base
import paint
import paint_hide as hide_
from paint import fbm, lin, mix, noise, np, smooth, strokes
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
hide_.TONE.clear()
hide_.TONE.update(json.load(open(os.path.join(HERE, "tone.json"))))
tone = hide_.base
PIECE = os.path.basename(sys.argv[1].rstrip("/")) if len(sys.argv) > 1 else ""
SUN = {False: (0., 1.262, .0605), True: (.001, 1.275, .0615)}          # its middle and its ring's radius, front and back


def weave(p, size, seed):
    """Plain weave seen from any side: threads over and under, a little uneven."""
    q = p + .0010 * np.stack([noise(p, .012, seed + i) for i in range(3)], -1)
    a = np.arctan2(q[:, 0], .045 - q[:, 1]) * .13 if PIECE == "hauberk" else q[:, 0] + q[:, 1]
    x, z = np.sin(a / size * np.pi), np.sin(q[:, 2] / size * np.pi)
    return .5 * np.sign(x * z) * np.sqrt(np.abs(x * z)) + .5 * noise(p, (.007, .007, .0009), seed + 4) * (1 + .5 * noise(p, .03, seed + 5))


def wool(c):
    """Ash gray, thick and fulled: pale where it rubs, soot in the folds."""
    p, n = c["p"], len(c["p"])
    felt = PIECE == "cowl"
    broad, mid, fine = fbm(p, .07, 2701, 3), fbm(p, .017, 2702, 4), fbm(p, .0030, 2703, 3)
    w = noise(p, .0016, 2704) if felt else weave(p, .0021, 2704)
    nap = noise(p, (.0009, .0009, .0050), 2706)
    col = tone("cloth", n) * (1 + .22 * broad + .22 * mid + .20 * w + .16 * fine + .10 * nap)[:, None]
    worn = np.clip(.75 * c["edge"] * (.55 + .7 * mid) + .20 * smooth(mid + .7 * broad, .10, .60), 0, 1)
    col = mix(col, tone("cloth_worn", n) * (1 + .12 * w)[:, None], .62 * worn)
    ao = np.maximum(c["ao"], .8 * smooth(p[:, 2], 1.605, 1.580)) if felt else c["ao"]                     # the turned hem shades itself in patches
    deep = np.clip(1.35 * (1 - ao) + .72 * c["pull"] + .34 * smooth(-broad + .4 * mid, .10, .60) - .06, 0, 1)
    col = mix(col, tone("cloth_dirt", n), .68 * deep)
    if PIECE == "breeches":
        col = mix(col, tone("cloth_dirt", n), .40 * smooth(p[:, 2] + .06 * mid, .46, .32))
    return col, .88 + .04 * mid, np.zeros(n), .00007 * w + .00004 * fine + .00003 * nap


def sun(p):
    """The charred sun, 0 to 1: a ring and sixteen rays, straight and waved by turns."""
    out = np.zeros(len(p))
    for back, (x0, z0, r0) in SUN.items():
        s = (p[:, 1] > .045) == back
        x, z = p[s, 0] - x0, p[s, 2] - z0
        r, a = np.hypot(x, z), np.arctan2(x, z)
        ring = 1 - smooth(np.abs(r - r0), .0030, .0044)
        k_ = np.round(a / (np.pi / 8))
        b = a - k_ * np.pi / 8
        t = np.clip((r - .0725) / (.1125 - .0725 - .004 * (k_ % 2)), -.2, 1.2)
        side = b * r - np.where(k_ % 2 == 1, .0034 * np.sin(2 * np.pi * (.95 * t + .05)) * smooth(t, 0, .4), 0)
        wide = .0074 * np.clip(1 - t, 0, 1) ** .85 * np.where(k_ % 2 == 1, 1, .95)
        ray = (1 - smooth(np.abs(side) - wide, -.0004, .0009)) * (t > 0) * (t < 1)
        out[s] = np.maximum(ring, ray)
    return out


def linen(c):
    """Burnt orange, faded on the folds, smoked and dirty, most of all at the hem."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .085, 2801, 3), fbm(p, .022, 2802, 4), fbm(p, .0035, 2803, 3)
    w = weave(p, .0019, 2804)
    hang = fbm(p, (.030, .030, .26), 2808, 3)                                                             # long soft folds
    col = tone("tabard", n) * (1 + .24 * broad + .22 * mid + .16 * w + .14 * fine + .34 * hang)[:, None]
    worn = np.clip(.70 * c["edge"] * (.55 + .7 * mid) + .34 * smooth(mid + .8 * broad, .05, .60), 0, 1)
    col = mix(col, tone("tabard_worn", n) * (1 + .10 * w)[:, None], .60 * worn)
    drag = noise(p, (.050, .050, .0022), 2806) * smooth(noise(p, .05, 2807), .0, .4)                    # threads drawn level
    col = col * (1 + .14 * drag)[:, None]
    smoke = smooth(fbm(p, .060, 2810, 5) + .35 * mid - .3 * hang, .0, .42)
    low = smooth(p[:, 2] + .10 * fbm(p, .05, 2811, 3), .86, .60)
    dirt = np.clip(.62 * smoke + .66 * low * (.6 + .8 * smooth(fbm(p, .035, 2812, 4), -.1, .4)) + 1.25 * np.minimum(1 - c["ao"], .35) + .85 * c["pull"] - .05, 0, 1)
    s = sun(p)
    keep = np.clip(.90 + .5 * fbm(p, .010, 2820, 4) + .22 * w - .30 * smooth(fbm(p, .024, 2821, 3), .12, .45), 0, 1)       # char rubbed off the high threads
    col = mix(col, tone("char", n) * (1 + .25 * mid + .2 * w)[:, None], .90 * s * keep)
    col = mix(col, tone("tabard_dirt", n), .66 * dirt)
    spot = smooth(noise(p, .0045, 2830), .50, .62) * smooth(fbm(p, .06, 2831, 2), -.05, .3)                 # cinders
    col = mix(col, tone("char", n), .55 * spot)
    return col, .90 - .03 * worn + .03 * s, np.zeros(n), .00008 * w + .00004 * fine + .00003 * drag


def brown(c):
    """Harness leather: dry, scuffed pale on every edge, long scratches."""
    p = c["p"]
    col, r, m, h = hide_.leatherlike(c, "leather", 2401, "leather_worn", .62, .16, .60)
    s = strokes(p, 2450, 16, .022, .00034) * smooth(fbm(p, .05, 2451, 2), -.25, .2)
    scuff = smooth(fbm(p, (.030, .030, .012), 2452, 4), .16, .42) * smooth(fbm(p, .07, 2453, 2), -.2, .25)
    col = mix(col, tone("leather_worn", len(p)), .40 * s + .30 * scuff)
    if PIECE == "highboots":
        col = mix(col, tone("dust", len(p)), .34 * smooth(p[:, 2] + .03 * fbm(p, .03, 2454, 3), .10, .01))
    return col, r + .06 * scuff, m, h - .00004 * s


def rope(c):
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .05, 2501, 3), fbm(p, .010, 2502, 3), noise(p, .0009, 2503)
    hair = noise(p, (.0016, .0016, .0060), 2504)
    col = tone("rope", n) * (1 + .20 * broad + .20 * mid + .22 * fine + .16 * hair)[:, None]
    col = mix(col, tone("rope_worn", n), .55 * c["edge"] * (.6 + .6 * mid))
    dark = np.clip(1.05 * c["pull"] + 1.3 * (1 - c["ao"]) + .25 * smooth(-broad, .1, .5) - .08, 0, 1)
    return mix(col, tone("rope_dirt", n), .82 * dark), .92 + .03 * mid, np.zeros(n), .00012 * fine + .00010 * hair


def plate(c):
    """Dark satin steel, dressed with a hammer; its edges rubbed bright."""
    col, r, m, h = paint.steel(c)
    p = c["p"]
    mid = fbm(p, .012, 2601, 3)
    rub = np.clip(c["edge"] * (.35 + .9 * smooth(mid, -.2, .4)) + .45 * smooth(c["dish"], .82, 1.) * smooth(mid, .0, .4), 0, 1)
    col = mix(col * 1.12, np.array([.40, .395, .385]), .55 * rub)
    return col, np.clip(r - .06 * rub, .3, 1), m, h


def mail(c):
    """Riveted rings of soot-dark iron: each lies over the row below, bright only along its crest, black between."""
    import rings
    p, n = c["p"], len(c["p"])
    h, near, gap, who = rings.on(p, PIECE)
    broad, mid = fbm(p, .06, 2901, 3), fbm(p, .016, 2902, 3)
    soot = np.clip(.36 + .5 * broad + .35 * mid + 1.1 * (1 - c["ao"]), 0, 1)
    col = np.full((n, 3), .090) * [1, .975, .92] * (1 + .35 * (who - .5) + .25 * mid)[:, None]
    crest = smooth(near, .72, 1.) * (.55 + .45 * smooth(h, -.0002, .0018))
    col = mix(col, np.array([.36, .35, .33]), .50 * crest * (1 - .6 * soot))
    col = mix(col, lin(30, 26, 23), .60 * soot * (1 - .5 * crest))
    rust = smooth(fbm(p, .020, 2903, 3) + .3 * (who - .5), .22, .50)
    col = mix(col, lin(78, 52, 36), .34 * rust)
    col = mix(col, lin(9, 8, 8), .93 * gap)
    return col, np.where(gap > 0, .9, .46 + .14 * soot + .14 * rust - .08 * crest), np.where(gap > 0, 0., .82 - .25 * rust), h


paint.MATERIALS.clear()
paint.MATERIALS.update({base.STEEL: plate, base.RIM: plate, base.CLOTH: wool, base.LEATHER: brown, base.IRON: paint.iron, base.ROPE: rope, base.TABARD: linen, base.MAIL: mail})

if __name__ == "__main__":
    paint.main()
