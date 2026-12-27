"""Paints a piece in the smith's kit's materials, over what `bake.py` carried onto its sheet.

    python paint.py WORK_DIR OUT_DIR [--sizes 2048,1024]        (numpy, scipy, Pillow)

Every mark lies in real space (metres), so it runs across texture seams, keeps one scale on every piece of the set and
comes out the same each time. Writes color, normal (+Y) and orm (occlusion, roughness, metal) PNGs: at the sheet's own
size untagged, smaller ones as color_2048.png and so on."""
import argparse
import os
import sys
import time

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from smithkit import BRONZE, BROWN, CLOTH, IRON, OXBLOOD, STEEL, THREADS, dishes, fbm, noise, smooth

lin = lambda *c: np.where(np.array(c) / 255 <= .04045, np.array(c) / 255 / 12.92, ((np.array(c) / 255 + .055) / 1.055) ** 2.4)
srgb = lambda x: np.where(x <= .0031308, x * 12.92, 1.055 * np.maximum(x, 1e-9) ** (1 / 2.4) - .055)


def mix(a, b, t):
    t = np.clip(t, 0, 1)
    return a + (b - a) * (t[..., None] if np.ndim(b) == 1 or np.ndim(a) > np.ndim(t) else t)


def strokes(p, seed, per, long, wide):
    """Straight fine scratches, 0 to 1: `per` of them on each 100 cm2 or so, each a line as long and wide as drawn."""
    rng = np.random.default_rng(seed)
    q = p[rng.integers(len(p), size=60000)]
    cell = len(np.unique(np.floor(q / .02).astype(int), axis=0))              # 2 cm cells the surface passes
    out = np.zeros(len(p), np.float32)
    tree = cKDTree(p)
    main = rng.normal(size=3)
    for i in rng.integers(len(p), size=max(int(per * cell / 40), 1)):
        near = tree.query(p[i], 16)[1]
        n = np.linalg.svd(p[near] - p[near].mean(0), full_matrices=False)[2][2]
        d = (main if rng.random() < .6 else 0) + rng.normal(size=3) * .6
        d = d - n * (d @ n)
        d /= np.linalg.norm(d)
        l, w = long * rng.uniform(.3, 1.2), wide * rng.uniform(.6, 1.3)
        j = np.array(tree.query_ball_point(p[i], l), int)
        r = p[j] - p[i]
        x, y = r @ d / l, np.abs(r @ np.cross(n, d) + 4 * rng.normal() * (r @ d) ** 2)
        g = np.clip(1.4 - y / w, 0, 1) * np.clip(1.3 * (1 - x * x), 0, 1) * (np.abs(r @ n) < .3 * l) * rng.uniform(.35, 1)
        out[j] = np.maximum(out[j], g)
    return out


def steel(c):
    p, n = c["p"], len(c["p"])
    broad, mid, fine = fbm(p, .06, 101, 3), fbm(p, .018, 102, 4), fbm(p, .004, 103, 3)
    # planishing: a faint sheen that runs round the limb
    sheen = noise(p, (.0011, .03, .0013), 104) * .5 + noise(p, (.0006, .016, .0007), 105) * .5
    calm = c["calm"]
    grey = .142 * (1 - .22 * calm) * (1 + .42 * broad + .42 * (1 - .6 * calm) * mid + .34 * fine + .30 * sheen)
    col = np.clip(grey, .05, .6)[:, None] * np.array([1.0, .972, .925])
    rough = .44 + .14 * mid - .05 * broad + .09 * sheen + .10 * fine
    metal = np.full(n, .92)
    h = .000016 * sheen + .000022 * fine
    # heat and soot left from the forge, deepest in the hollows and by the bronze
    by = np.exp(-c["near_bronze"] / .0036)
    soot = np.clip(1.1 * by * (.75 + .6 * mid) + 1.5 * (1 - c["ao"]) + (.55 - .33 * calm) * smooth(.7 * broad + (1 - .5 * calm) * mid + .5 * fine, .0, .42 + .3 * calm)
                   + .45 * (1 - smooth(c["dish"], .25, .75)) - .06, 0, 1)
    s1 = strokes(p, 120, 26, .008, .00018) * smooth(fbm(p, .04, 121, 2), -.1, .25)
    if calm:                                          # large plates: long scratches instead of clouds, light along the rim
        s1 = np.maximum(s1, strokes(p, 125, 7 * calm, .034, .00024))
        lit = calm * np.exp(-((c["near_bronze"] - .0052) / .0022) ** 2) * smooth(fbm(p, .02, 126, 3), -.25, .30)
    soot *= 1 - .6 * s1
    col = mix(col, lin(30, 27, 25), .9 * soot)
    rough, metal = rough + .26 * soot, metal - .22 * soot
    # old wear: wide dull stains, brown-gray, that break the plate's evenness
    stain = smooth(fbm(p, .045, 131, 4) + .35 * mid, .02, .40)
    col, rough = mix(col, lin(62, 56, 48), .50 * stain * (1 - soot)), rough + .13 * stain
    # black pitting in drifts
    drift = smooth(fbm(p, .030, 110, 3), .10, .42)
    pit = np.maximum(smooth(noise(p, .0017, 111) + .5 * noise(p, .0008, 112), .34, .52) * drift,
                     smooth(noise(p, .0010, 113), .52, .64) * smooth(fbm(p, .05, 114, 2), -.05, .3) * .8)
    col, rough, h = mix(col, lin(30, 27, 25), .85 * pit), rough + .28 * pit, h - .00009 * pit
    # scratches: bright and shallow
    col, rough, h = mix(col, np.array([.42, .41, .39]), .34 * s1), rough - .06 * s1, h - .000020 * s1
    # worn high spots and fresh nicks
    ridge = smooth(c["dish"], .7, 1) * smooth(mid + .3 * broad, -.05, .45) * (1 - .88 * calm)
    col, rough = mix(col, np.array([.36, .355, .34]), .42 * ridge * (1 - soot)), rough - .09 * ridge
    if calm:
        col, rough = mix(col, np.array([.38, .37, .35]), .38 * lit), rough - .07 * lit
    lipm = np.clip(c["lip"] * 1.1, 0, 1)
    nick = smooth(c["nick"], .25, .8)
    col = mix(col, lin(26, 23, 21), .80 * nick * (noise(p, .006, 130) > -.1))
    col = mix(col, np.array([.60, .59, .57]), .9 * lipm)
    rough = rough + .12 * nick - .14 * lipm
    # rust where iron was driven through, and in the cut
    rust = np.clip(np.exp(-c["near_iron"] / .0050) * (.55 + 1.3 * fbm(p, .006, 140, 3)) + .55 * np.exp(-c["near_cut"] / .003)
                   * (.3 + 1.2 * fbm(p, .008, 141, 2)), 0, 1)
    rust *= 1 - .7 * lipm
    rc = mix(np.tile(lin(92, 52, 32), (n, 1)), lin(52, 32, 24), .5 + noise(p, .002, 142))
    col = mix(col, rc, .78 * rust)
    rough, metal, h = rough + .30 * rust, metal - .62 * rust, h + .00005 * rust * noise(p, .0011, 143)
    deep = smooth(c["cut"], .35, .8)
    col, rough, metal = mix(col, lin(20, 11, 10), deep), rough + .4 * deep, metal * (1 - deep)
    return col, rough, metal, h


def bronze(c):
    p = c["p"]
    broad, mid, fine = fbm(p, .03, 201, 3), fbm(p, .009, 202, 3), fbm(p, .0025, 203, 3)
    e = c["dish"]
    col = np.tile(np.array([.245, .158, .094]), (len(p), 1)) * (1 + .22 * broad + .16 * mid + .08 * fine)[:, None]
    rough = .47 + .08 * mid + .05 * fine
    metal = np.full(len(p), .95)
    # brown skin left in the hollows of the blows, some much darker
    hollow = 1 - smooth(e, .02, .36)
    some = smooth(noise(p, .0095, 204), -.12, .28)
    pat = np.clip(hollow * (.24 + .42 * some) + .62 * smooth(mid + 1.2 * broad, .0, .5) + 1.3 * (1 - c["ao"]) - .10, 0, 1)
    col = mix(col, lin(48, 33, 25), .92 * pat)
    rough, metal = rough + .22 * pat, metal - .25 * pat
    # rubbed bright on the ridges and along the outer edge
    rub = np.clip(.95 * c["edge"] * (.7 + .6 * mid) + .16 * smooth(e, .5, .9), 0, 1) * (1 - .6 * pat)
    col, rough = mix(col, np.array([.50, .355, .23]), .60 * rub * smooth(fbm(p, .025, 205, 3), -.30, .25)), rough - .11 * rub
    s1 = strokes(p, 220, 30, .005, .0002)
    col = mix(col, np.array([.52, .39, .27]), .35 * s1)
    speck = smooth(noise(p, .0012, 230), .44, .6) * smooth(fbm(p, .014, 231, 2), 0, .35)
    col, rough = mix(col, lin(48, 34, 25), .3 * speck), rough + .15 * speck
    return col, rough, metal, .00002 * fine - .00005 * speck - .00001 * s1


def hide(p, size, seed):
    """Leather's grain: 0 on the pebbles, 1 in the creases between."""
    w = p + .25 * size * np.stack([noise(p, size * 1.6, seed + i) for i in range(3)], -1)
    e, _ = dishes(w, size, seed)
    return smooth(e, .45, .95)


def oxblood(c):
    p = c["p"]
    broad, mid, fine = fbm(p, .045, 301, 3), fbm(p, .013, 302, 4), fbm(p, .003, 303, 3)
    g = .6 * hide(p, .0024, 304) + .4 * hide(p, .0012, 305)
    wr = 1 - smooth(np.abs(noise(p, (.016, .005, .010), 306) + .4 * noise(p, .005, 307)), 0, .10)
    wr = wr * smooth(broad, -.3, .2)
    col = np.tile(lin(76, 9, 4), (len(p), 1)) * (1 + .34 * broad + .30 * mid + .10 * fine)[:, None]
    col = mix(col, lin(36, 7, 4), .7 * g + .6 * wr)
    # handled leather goes pale and dry where it bends and at its edge
    worn = np.clip(.9 * c["edge"] * (.45 + mid) + .7 * smooth(mid + .6 * broad, .22, .62) * (1 - g), 0, 1)
    col = mix(col, lin(108, 42, 28), .42 * worn)
    dirt = np.clip(1.7 * (1 - c["ao"]) + .8 * np.exp(-c["near_bronze"] / .004) + .85 * c["pull"] + .35 * smooth(-broad - .4 * mid, .1, .6) - .12, 0, 1)
    col = mix(col, lin(24, 8, 5), .80 * dirt)
    col = mix(col, lin(14, 7, 6), c["hole"])
    rough = .52 + .12 * g + .10 * worn + .14 * dirt + .06 * mid
    return col, rough, np.zeros(len(p)), -.00011 * g - .00016 * wr + .00002 * fine


def brown(c):
    p, q = c["p"], c["strap"]                     # q: along, across, lift (metres)
    broad, mid, fine = fbm(p, .05, 401, 3), fbm(p, .012, 402, 4), fbm(p, .003, 403, 3)
    fib = .6 * noise(q, (.022, .0011, .01), 404) + .4 * noise(q, (.010, .0006, .01), 405)
    crack = (1 - smooth(np.abs(noise(q, (.0035, .012, .01), 406) + .3 * noise(q, .003, 407)), 0, .09)) * smooth(broad + .4 * mid, -.15, .25)
    g = hide(p, .0016, 408)
    col = np.tile(lin(61, 45, 34), (len(p), 1)) * (1 + .55 * broad + .45 * mid + .42 * fib + .1 * fine)[:, None]
    worn = np.clip(smooth(mid + .5 * broad + .3 * fib, .08, .55) + .35 * c["edge"] * (.3 + mid), 0, 1)
    col = mix(col, lin(98, 78, 61), .5 * worn)
    dark = np.clip(.95 * c["edge"] * (.7 + .8 * noise(p, .008, 409)) + .45 * g + .85 * crack + 1.5 * (1 - c["ao"])
                   + .55 * np.exp(-c["near_iron"] / .003) - .12, 0, 1)
    col = mix(col, lin(35, 27, 22), .82 * dark)
    col = mix(col, lin(12, 8, 6), c["hole"])
    return (col, .66 + .10 * g + .10 * dark - .08 * worn + .06 * fib, np.zeros(len(p)),
            .00004 * fib - .00005 * g - .00011 * crack + .00002 * fine)


def iron(c):
    p = c["p"]
    broad, mid, fine = fbm(p, .02, 501, 3), fbm(p, .006, 502, 3), fbm(p, .0018, 503, 3)
    col = np.full((len(p), 3), .130) * (1 + .35 * broad + .3 * mid)[:, None] * [1, .97, .94]
    rough, metal = .47 + .1 * mid, np.full(len(p), .85)
    rust = smooth(mid + .6 * fine + .35 * broad + .5 * (1 - c["ao"]), .02, .5)
    col = mix(col, mix(np.tile(lin(96, 58, 40), (len(p), 1)), lin(50, 34, 28), .5 + noise(p, .003, 504)), .70 * rust)
    rough, metal = rough + .25 * rust, metal - .5 * rust
    rub = smooth(c["dish"], .5, .95) * (1 - .7 * rust)
    col, rough = mix(col, np.array([.36, .35, .33]), .55 * rub), rough - .1 * rub
    dark = np.clip(1.6 * (1 - c["ao"]) - .1, 0, 1)
    return mix(col, lin(24, 20, 18), .8 * dark), rough + .15 * dark, metal - .2 * dark, .00006 * fine * rust


def thread(c):
    p = c["p"]
    mid, fine = fbm(p, .012, 601, 3), noise(p, .0006, 602)
    col = np.tile(lin(104, 84, 62), (len(p), 1)) * (1 + .3 * mid + .22 * fine)[:, None]
    dark = np.clip((1 - smooth(c["dish"], .1, .6)) * .8 + 1.2 * (1 - c["ao"]) - .1, 0, 1)
    return mix(col, lin(52, 40, 28), .8 * dark), np.full(len(p), .82), np.zeros(len(p)), .00004 * fine


def cloth(c):
    """Dark blue-gray wool: a coarse twill, faded where it rubs, dirty in the folds. The relief's `edge` marks a fold's
    crest, `pull` its hollow."""
    p = c["p"]
    broad, mid, fine = fbm(p, .07, 701, 3), fbm(p, .016, 702, 4), fbm(p, .0028, 703, 3)
    a = np.arctan2(p[:, 1] - .05, np.abs(p[:, 0]) - .11) * .085
    tw = np.sin((a + p[:, 2]) / .0021 * np.pi) * .6 + .4 * noise(p, (.004, .004, .0010), 704)
    col = np.tile(lin(30, 30, 33), (len(p), 1)) * (1 + .30 * broad + .22 * mid + .13 * tw + .10 * fine)[:, None]
    worn = np.clip(smooth(mid + .6 * broad, .1, .6) * .6 + .8 * c["edge"], 0, 1)
    col = mix(col, lin(56, 56, 60), .34 * worn)
    dirt = np.clip(1.3 * (1 - c["ao"]) + .55 * c["pull"] + .5 * smooth(-broad + .4 * mid, .1, .6) - .1, 0, 1)
    col = mix(col, lin(30, 28, 30), .62 * dirt)
    return col, .86 + .05 * mid, np.zeros(len(p)), .00009 * tw + .00003 * fine


MATERIALS = {CLOTH: cloth, STEEL: steel, BRONZE: bronze, OXBLOOD: oxblood, BROWN: brown, IRON: iron, THREADS: thread}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("work")
    ap.add_argument("out")
    ap.add_argument("--sizes", default="2048,1024")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    t0 = time.time()
    b = np.load(os.path.join(a.work, "baked.npz"))
    low = np.load(os.path.join(a.work, "low.npz"))
    cover, mat = b["cover"], b["mat"]
    size = len(cover)
    ao = b["ao"].astype(np.float32)
    hole = ~b["ao_cover"]
    ao = ao[tuple(distance_transform_edt(hole, return_distances=False, return_indices=True))]
    ao = gaussian_filter(ao, .7).repeat(size // len(ao), 0).repeat(size // len(ao), 1)
    P = b["position"][cover].astype(np.float32)
    M = mat[cover]
    keys = [str(k) for k in b["keys"]]
    A = {k: b["attr"][..., i][cover].astype(np.float32) for i, k in enumerate(keys)}
    A["ao"] = np.clip(ao[cover], 0, 1)

    def far(where, top=.03):
        if not where.any():
            return np.full(len(P), top, np.float32)
        q = P[where]
        q = q[np.unique(np.round(q / .0006).astype(np.int64), axis=0, return_index=True)[1]]
        d, _ = cKDTree(q).query(P, distance_upper_bound=top, workers=-1)
        return np.minimum(d, top).astype(np.float32)
    A["near_bronze"], A["near_iron"] = far(M == BRONZE), far(M == IRON)
    # what a sliding plate uncovers must not be black: nothing is shaded below this
    A["ao"] = np.where(M == STEEL, .42 + .58 * A["ao"], np.where(M == BRONZE, .3 + .7 * A["ao"], np.maximum(A["ao"], .4)))
    A["near_cut"] = far((M == STEEL) & (A["cut"] > .5))
    line, out = low["strap"] * [-1, 1, 1]
    al = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    tan = np.gradient(line, axis=0)
    tan /= np.linalg.norm(tan, axis=1)[:, None]
    _, i = cKDTree(line).query(P)
    r = P - line[i]
    side = np.cross(tan, out)
    A["strap"] = np.stack([al[i] + (r * tan[i]).sum(1), (r * side[i]).sum(1), (r * out[i]).sum(1)], 1)
    col, rough = np.zeros((len(P), 3), np.float32), np.zeros(len(P), np.float32)
    metal, h = np.zeros(len(P), np.float32), np.zeros(len(P), np.float32)
    for m, paint in MATERIALS.items():
        s = M == m
        if s.any():
            c = {k: v[s] for k, v in A.items()}
            c["p"], c["calm"] = P[s], float(low["calm"]) if "calm" in low else 0.0
            col[s], rough[s], metal[s], h[s] = paint(c)
            print(paint.__name__, int(s.sum()), round(time.time() - t0), "s", flush=True)
    col *= (1 - .30 * (1 - A["ao"]))[:, None]               # a little of the shade is painted in, as on the bodies
    fill = distance_transform_edt(~cover, return_distances=False, return_indices=True)

    def sheet(x):
        s = np.zeros((size, size) + x.shape[1:], np.float32)
        s[cover] = x
        return s[tuple(fill)]
    H, pos = sheet(h), sheet(P)
    step = lambda ax: np.clip(np.linalg.norm(np.roll(pos, -1, ax) - np.roll(pos, 1, ax), axis=-1) / 2, .3 / b["density"], 4 / b["density"])
    n = b["normal"].astype(np.float32)[tuple(fill)]
    n[n[..., 2] < .25] = 0, 0, 1                 # the dense surface folds back there: a flat face looks better than a hole
    n[..., 0] -= (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * step(1))
    n[..., 1] += (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * step(0))
    n /= np.linalg.norm(n, axis=-1)[..., None]
    maps = {"color": sheet(np.clip(col, 0, 1)), "normal": n,
            "orm": np.stack([sheet(A["ao"]), sheet(np.clip(rough, .16, 1)), sheet(np.clip(metal, 0, 1))], -1)}
    want = [int(x) for x in a.sizes.split(",") if int(x) <= size]
    s = size
    while True:
        tag = "" if s == size else f"_{s}"
        if s == size or s in want:
            for k, x in maps.items():
                y = srgb(x) if k == "color" else x / np.linalg.norm(x, axis=-1)[..., None] * .5 + .5 if k == "normal" else x
                Image.fromarray(np.round(np.clip(y, 0, 1) * 255).astype(np.uint8)).save(os.path.join(a.out, f"{k}{tag}.png"))
                if tag == "" and s in want:
                    Image.fromarray(np.round(np.clip(y, 0, 1) * 255).astype(np.uint8)).save(os.path.join(a.out, f"{k}_{s}.png"))
        if s <= min(want):
            break
        s //= 2
        for z in want:                                               # a size between two halvings: from the larger
            if s < z < 2 * s:
                for k, x in maps.items():
                    y = np.stack([np.asarray(Image.fromarray(x[..., i].astype(np.float32)).resize((z, z), Image.BOX)) for i in range(3)], -1)
                    y = srgb(y) if k == "color" else y / np.linalg.norm(y, axis=-1)[..., None] * .5 + .5 if k == "normal" else y
                    Image.fromarray(np.round(np.clip(y, 0, 1) * 255).astype(np.uint8)).save(os.path.join(a.out, f"{k}_{z}.png"))
        maps = {k: x.reshape(s, 2, s, 2, -1).mean((1, 3)) for k, x in maps.items()}
    print("painted", round(time.time() - t0), "s")


if __name__ == "__main__":
    main()
