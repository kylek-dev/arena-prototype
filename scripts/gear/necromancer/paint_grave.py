"""Paints a piece of the Necromancer's set: paint.py's machinery with this set's own materials.

    python necromancer/paint_grave.py WORK_DIR OUT_DIR [--sizes 2048,1024]

Soot black cloth with grave earth risen from its hem, faded purple, worn black leather, old yellow bone, dull iron. Colors in
tone.json, measured on the picked picture."""
import json
import os
import sys

import base
import paint
sys.path.append(os.path.join(base.HERE, "../sunwarden"))
import paint_hide as hide_
from paint import fbm, lin, mix, noise, np, smooth, strokes

hide_.TONE.clear()
hide_.TONE.update(json.load(open(os.path.join(base.HERE, "tone.json"))))
tone = hide_.base
PIECE = os.path.basename(sys.argv[1].rstrip("/")) if len(sys.argv) > 1 else ""


def weave(p, size, seed):
    """A coarse twill, a little uneven, the same from every side."""
    q = p + .0010 * np.stack([noise(p, .012, seed + i) for i in range(3)], -1)
    a = np.arctan2(q[:, 0], .045 - q[:, 1]) * .16 if PIECE == "coat" else q[:, 0] + q[:, 1]
    return .55 * np.sin((a + q[:, 2]) / size * np.pi) + .45 * noise(p, (.006, .006, .0009), seed + 4)


def earth(p):
    """How deep grave earth sits in the cloth, 0 to 1: solid at the hem, then clouds, then specks; some over the belt and at
    the elbows, where she knelt and dug."""
    broad, mid, fine = fbm(p, .085, 3001, 4), fbm(p, .024, 3002, 4), fbm(p, .0060, 3003, 3)
    z = p[:, 2]
    line = z + .17 * broad + .07 * mid
    solid = smooth(line, .66, .45)
    cloud = smooth(broad + .60 * mid + .30 * fine, -.30, .42) * smooth(line, .92, .56)
    waist = smooth(broad + .7 * mid + .3 * fine, -.20, .50) * np.exp(-((z - 1.165) / .045) ** 2) * (np.abs(p[:, 0]) < .2)
    arm = smooth(broad + .7 * mid + .3 * fine, .10, .42) * (np.abs(p[:, 0]) > .22)
    high = smooth(broad + .8 * mid + .3 * fine, .20, .75) * .4
    return np.clip(np.maximum.reduce([solid * (.80 + .3 * mid), cloud, .70 * waist, .55 * arm, high]) * (.86 + .5 * fine), 0, 1)


def soiled(col, p, much=1.):
    e = np.clip(earth(p) * much, 0, 1)
    n = len(p)
    clod = smooth(noise(p, .0030, 3010) + .6 * noise(p, .0014, 3011), .22, .55) * smooth(e, .25, .7)
    ec = mix(tone("earth", n), tone("earth_dark", n), np.clip(.5 + 1.1 * fbm(p, .013, 3012, 4), 0, 1)) * (1 + .25 * noise(p, .0022, 3013))[:, None]
    return mix(mix(col, ec, .84 * e), tone("earth", n) * 1.12, .50 * clod), e, clod


HOLES = [(.62, .545, .0085, .032, .30), (.80, .470, .0045, .018, .10), (-2.42, .555, .0080, .026, -.15), (-2.12, .475, .0042, .017, .1), (2.05, .610, .0045, .016, .2)]          # angle, height, half width, half length, lean


def torn(p):
    """The few holes worn through the coat, 0 to 1, and the pale frayed threads round each. No two match, left and right."""
    a = np.arctan2(p[:, 0], .045 - p[:, 1])
    r = np.hypot(p[:, 0], p[:, 1] - .045)
    out, fray = np.zeros(len(p)), np.zeros(len(p))
    if PIECE == "coat":
        for i, (u, z, w, l, lean) in enumerate(HOLES):
            x, y = (a - u) * r, p[:, 2] - z
            x = x - lean * y + .0035 * noise(p, .009, 3100 + i) + .0014 * noise(p, .0030, 3110 + i)
            d = np.abs(x) / np.maximum(w * np.clip(1 - (y / l) ** 2, 0, 1) ** .7, 1e-6)
            d = np.where(np.abs(y) < l, d, 9)
            out = np.maximum(out, 1 - smooth(d, .82, 1.05))
            fray = np.maximum(fray, np.exp(-((d - 1.35) / .35) ** 2) * (np.abs(y) < l * 1.05))
    return out, fray


def cloth(c):
    """The coat: soot black, gone gray where it rubs, earth in it from the hem up, the hem itself bleeding its purple."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .08, 3201, 3), fbm(p, .018, 3202, 4), fbm(p, .0032, 3203, 3)
    w = weave(p, .0019, 3204)
    hang = fbm(p, (.028, .028, .24), 3208, 3)
    col = tone("cloth", n) * (1 + .22 * broad + .20 * mid + .20 * w + .16 * fine + .26 * hang)[:, None]
    worn = np.clip(.95 * c["edge"] * (.55 + .8 * mid) + .22 * smooth(mid + .7 * broad, .10, .60), 0, 1)
    col = mix(col, tone("cloth_worn", n) * (1 + .15 * w)[:, None], .62 * worn)
    hem = smooth(p[:, 2] + .07 * broad + .04 * mid, .500, .400)
    col, e, clod = soiled(col, p, 1 - .45 * hem)
    col = mix(col, tone("stain", n) * (1 + .3 * mid + .15 * w + .2 * fine)[:, None], .62 * hem)
    deep = np.clip(1.25 * (1 - c["ao"]) + .80 * c["pull"] - .06, 0, 1)
    col = mix(col, tone("dirt", n), .66 * deep)
    hole, fray = torn(p)
    col = mix(col, tone("cloth_worn", n) * 1.25, .55 * fray * (1 - hole) * (.6 + .8 * noise(p, .0016, 3209)))
    col = mix(col, lin(4, 3, 4), hole)
    return col, .90 + .03 * mid + .04 * e, np.zeros(n), .00009 * w + .00005 * fine + .00016 * clod - .0011 * hole + .0002 * fray


def purple(c):
    """Faded grave purple: the strip down the front and the lining, dull and dirty."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .06, 3301, 3), fbm(p, .015, 3302, 4), fbm(p, .0028, 3303, 3)
    w = weave(p, .0014, 3304)
    col = tone("purple", n) * (1 + .20 * broad + .20 * mid + .15 * w + .12 * fine)[:, None]
    worn = np.clip(.75 * c["edge"] * (.6 + .7 * mid) + .25 * smooth(mid + .8 * broad, .05, .55), 0, 1)
    col = mix(col, tone("purple_worn", n), .55 * worn)
    col, e, clod = soiled(col, p, .62)
    deep = np.clip(1.15 * (1 - c["ao"]) + .85 * c["pull"] + .25 * smooth(-broad + .4 * mid, .1, .6) - .05, 0, 1)
    col = mix(col, tone("dirt", n), .60 * deep)
    if PIECE == "coat":                                  # the lining is as black as the coat up under the hips: a deep squat folds it out there
        r = np.hypot(p[:, 0], p[:, 1] - .045)
        edge = np.interp(p[:, 2], [.388, .44, .58, .74, .88, .98, 1.04, 1.098], [.665, .61, .47, .32, .18, .075, .020, .012])
        inside = (np.abs(np.arctan2(p[:, 0], .045 - p[:, 1])) - edge) * r > .026
        col = mix(col, tone("cloth", n) * .8, inside * smooth(p[:, 2], .66, .80) * (p[:, 2] < 1.098))
    return col, .90 + .03 * e, np.zeros(n), .00006 * w + .00004 * fine + .0001 * clod


def wool(c):
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .07, 3401, 3), fbm(p, .017, 3402, 4), fbm(p, .0030, 3403, 3)
    w = weave(p, .0017, 3404)
    col = tone("wool", n) * (1 + .22 * broad + .20 * mid + .18 * w + .14 * fine)[:, None]
    col = mix(col, tone("wool_worn", n), np.clip(.80 * c["edge"] * (.55 + .7 * mid) + .18 * smooth(mid + .7 * broad, .1, .6), 0, 1) * .6)
    if PIECE == "leggings":
        knee = smooth(fbm(p, .030, 3405, 4) + .25 * broad, -.10, .35) * np.exp(-((p[:, 2] - .53) / .085) ** 2) * smooth(p[:, 1], .05, -.01)
        col = mix(col, tone("earth", n) * (1 + .3 * mid)[:, None], np.clip(.62 * knee + .35 * smooth(p[:, 2] + .06 * mid, .50, .38), 0, 1))
    deep = np.clip(1.2 * (1 - c["ao"]) + .75 * c["pull"] - .06, 0, 1)
    return mix(col, tone("dirt", n), .62 * deep), .89 + .03 * mid, np.zeros(n), .00008 * w + .00004 * fine


def leather(c):
    """Black leather, dry: brown-gray where it bends and at every edge, scratched, earth on the boots."""
    p, n = c["p"], len(c["p"])
    col, r, m, h = hide_.leatherlike(c, "leather", 3501, "leather_worn", .66, .12, .52)
    s = strokes(p, 3550, 14, .020, .00032) * smooth(fbm(p, .05, 3551, 2), -.25, .2)
    scuff = smooth(fbm(p, (.028, .028, .012), 3552, 4), .14, .42) * smooth(fbm(p, .07, 3553, 2), -.25, .25)
    col = mix(col, tone("leather_worn", n), .36 * s + .30 * scuff)
    if PIECE == "tallboots":
        foot = smooth(p[:, 2] + .04 * fbm(p, .03, 3554, 4), .20, .03)
        clod = smooth(noise(p, .0036, 3555) + .5 * noise(p, .0016, 3556), .20, .5) * foot
        e = np.clip(foot * (.40 + .9 * smooth(fbm(p, .022, 3557, 4), -.15, .35)) + .35 * smooth(fbm(p, .05, 3558, 4), .10, .45), 0, 1)
        col = mix(col, mix(tone("dust", n), tone("earth", n), .5 + noise(p, .015, 3559)), .58 * e)
        col = mix(col, tone("earth", n), .4 * clod)
        r, h = r + .22 * e, h + .00015 * clod
    return col, r + .05 * scuff, m, h - .00004 * s


def edging(c):
    """The rim round the black leather: the same hide, its edge rubbed gray."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .04, 3601, 3), fbm(p, .010, 3602, 4), fbm(p, .0026, 3603, 3)
    g, crack = hide_.skin(p, 3605, .0018)
    col = tone("edging", n) * (1 + .22 * broad + .28 * mid + .14 * fine)[:, None] * (1 - .26 * g - .35 * crack)[:, None]
    col = mix(col, tone("edging_worn", n), .60 * np.clip(c["edge"] * (.2 + 1.1 * smooth(mid + .6 * broad + .3 * fine, -.1, .5)), 0, 1))
    dark = np.clip(1.4 * (1 - c["ao"]) + .7 * c["pull"] - .08, 0, 1)
    return mix(mix(col, tone("dirt", n), .62 * dark), tone("dirt", n), .9 * c["hole"]), .60 + .08 * g + .06 * dark, np.zeros(n), -.00010 * g - .00015 * crack


def bone(c):
    """Old bone: yellowed, pale where hands and weather have rubbed it, brown in every crack, pit and under each rivet."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .042, 3701, 3), fbm(p, .013, 3702, 4), fbm(p, .0034, 3703, 3)
    grain = noise(p, (.010, .010, .0022), 3704) * .6 + noise(p, (.0040, .0040, .0009), 3705) * .4
    col = tone("bone", n) * (1 + .12 * broad + .12 * mid + .06 * fine + .07 * grain)[:, None]
    col = mix(col, tone("bone_light", n), np.clip(.85 * smooth(broad + .4 * mid, -.02, .45) + .35 * c["edge"], 0, 1) * .75)
    # clouds of brown the earth has left, most at the broken edges
    brown = np.clip(smooth(-broad + .75 * mid + .25 * fine, .04, .42) * .85 + .8 * c["pull"] + .40 * c["edge"] * smooth(mid, -.1, .3) + 1.15 * (1 - c["ao"]) - .05, 0, 1)
    col = mix(col, tone("bone_dark", n) * (1 + .3 * fine)[:, None], .72 * brown)
    ring = np.exp(-np.minimum(c["near_bronze"], .03) / .0032)
    col = mix(col, tone("bone_dark", n) * .7, .70 * ring)
    hair = (1 - smooth(np.abs(noise(p, (.020, .020, .0065), 3710) + .25 * noise(p, .0042, 3711)), 0, .018)) * smooth(fbm(p, .032, 3712, 2), .02, .28)
    dark = np.clip(c["cut"] * 1.2 + .8 * c["dish"] + .55 * hair, 0, 1)
    col = mix(col, lin(48, 34, 21), .82 * dark)
    s = strokes(p, 3720, 12, .012, .00022)
    col = mix(col, tone("bone_dark", n), .28 * s)
    return col, .50 + .10 * mid + .16 * brown + .2 * dark - .05 * c["edge"], np.zeros(n), .00006 * grain - .00018 * hair - .00003 * s


def iron(c):
    """Dull iron: gray, dressed rough, its hollows black, a breath of rust."""
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .02, 3801, 3), fbm(p, .006, 3802, 3), fbm(p, .0018, 3803, 3)
    col = np.full((n, 3), .085 if PIECE == "circlet" else .175) * (1 + .30 * broad + .28 * mid + .15 * fine)[:, None] * [1, .985, .96]
    rough, metal = .48 + .10 * mid, np.full(n, .88)
    rust = smooth(mid + .6 * fine + .35 * broad + .5 * (1 - c["ao"]), .16, .60)
    col = mix(col, mix(np.tile(lin(84, 60, 46), (n, 1)), lin(48, 38, 32), .5 + noise(p, .003, 3804)), .50 * rust)
    rub = smooth(c["dish"], .45, .95) * (1 - .7 * rust)
    col = mix(col, np.array([.40, .395, .385]), .55 * rub * (.45 if PIECE == "circlet" else 1))
    dark = np.clip(1.6 * (1 - c["ao"]) + .3 * smooth(-mid, .1, .5) - .1, 0, 1)
    return mix(col, lin(26, 23, 21), .75 * dark), rough + .2 * rust - .08 * rub + .14 * dark, metal - .4 * rust - .2 * dark, .00005 * fine


def rivet(c):
    col, r, m, h = iron(c)
    return col * .62, r + .06, m - .1, h


# what paint.py measures to and shades: here the rivets, and the plates that slide over one another
paint.BRONZE, paint.STEEL = base.IRON, base.BONE
paint.MATERIALS.clear()
paint.MATERIALS.update({base.IRON: rivet, base.EDGING: edging, base.LEATHER: leather, base.CLOTH: cloth, base.DARK_IRON: iron, base.BONE: bone, base.PURPLE: purple, base.WOOL: wool})

if __name__ == "__main__":
    paint.main()
