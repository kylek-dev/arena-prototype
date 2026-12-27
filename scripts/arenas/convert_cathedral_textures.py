#!/usr/bin/env python3
"""The Drowned Cathedral's own texture sets, from the user's Gemini pictures.

    uv run --no-project --with pillow --with numpy --with scipy \
        python scripts/arenas/convert_cathedral_textures.py [SET ...] [--source DIR] [--sheet DIR]

Writes `assets/arenas/drowned-cathedral/textures/<set>*.jpg` and `sets.json`
beside them, in the format of the hub's library
(`scripts/hub/convert_building_textures.py`), with keys of its own:

- `data`: roughness in green and metal in blue, as glTF packs them;
- `pieces` (a decal sheet, a PNG with alpha): each piece's rectangle in
  texels, its width in metres and whether it blends, as the hub's sheets do;
- `glass` (the window): the glass's pointed outline in the picture, each
  point (u, v) with v up, and `aspect`, the picture's width over its height.

The pictures are not in Git: `--source` is the folder that holds them. The
floor and the bronze already carried on over their edges but for a step in
tone, so `healed` only spreads that step out; nothing is stitched, which
would cut slabs in two. `--sheet` also writes each result tiled 3 x 3 and
the place where four copies meet, at full size.
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_closing, binary_opening, distance_transform_edt, gaussian_filter, gaussian_filter1d, grey_closing, label

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/hub"))
from make_tileable import seams  # noqa: E402

TARGET = ROOT / "assets/arenas/drowned-cathedral/textures"
SOURCE = Path.home() / "pitborn-art/drowned-cathedral/gemini"


def picture(source, name):
    return np.asarray(Image.open(source / f"{name}.jpeg").convert("RGB"), dtype=np.float32)


def image(a):
    return Image.fromarray(np.uint8(np.clip(np.round(a), 0, 255)))


def resized(a, width, height):
    return np.asarray(image(a).resize((width, height), Image.LANCZOS), dtype=np.float32)


def healed(a, axis, reach=90):
    """The step between two opposite edges spread over `reach` pixels each
    side: broad tone far in, finer differences only near the edge."""
    a = np.moveaxis(a, axis, 0).copy()
    for along, far in ((40, reach), (8, reach // 3), (1.5, 6)):
        step = gaussian_filter1d(a[0] - a[-1], along, axis=0, mode="wrap") / 2
        fade = (0.5 + 0.5 * np.cos(np.pi * np.arange(far) / far))[:, None, None]
        a[:far] -= step * fade
        a[-far:] += step * fade[::-1]
    return np.moveaxis(a, 0, axis)


def evened(a, sigma, light, tint):
    """Broad patches of brightness (`light`) and colour (`tint`) taken out,
    by those shares, so one repeat looks like the next."""
    lum = a.mean(axis=2, keepdims=True)
    broad = gaussian_filter(lum, (sigma, sigma, 0), mode="wrap")
    hue = gaussian_filter(a / np.maximum(lum, 1), (sigma, sigma, 0), mode="wrap")
    return a * (lum.mean() / broad) ** light * (hue.mean(axis=(0, 1)) / hue) ** tint


def normal(height, strength, wrap=("wrap", "wrap")):
    """Tangent-space normals, green up, from a height in pixels."""
    pads = [(1, 1), (1, 1)]
    h = np.pad(height, [pads[0], (0, 0)], mode="wrap" if wrap[0] == "wrap" else "edge")
    h = np.pad(h, [(0, 0), pads[1]], mode="wrap" if wrap[1] == "wrap" else "edge")
    dx, dy = (h[1:-1, 2:] - h[1:-1, :-2]) / 2, (h[2:, 1:-1] - h[:-2, 1:-1]) / 2
    n = np.dstack([-dx * strength, dy * strength, np.ones_like(dx)])
    return (n / np.linalg.norm(n, axis=2, keepdims=True) * 0.5 + 0.5) * 255


def step(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def noise(shape, sigma, seed):
    n = gaussian_filter(np.random.default_rng(seed).normal(size=shape), sigma, mode="wrap")
    return n / n.std()


def save(name, colour, normals, data=None):
    TARGET.mkdir(parents=True, exist_ok=True)
    image(colour).save(TARGET / f"{name}.jpg", quality=92, optimize=True)
    image(normals).save(TARGET / f"{name}-normal.jpg", quality=95, optimize=True)
    entry = {"colour": f"{name}.jpg", "normal": f"{name}-normal.jpg"}
    if data is not None:
        # Full chroma: the channels are two maps, not a colour.
        image(data).save(TARGET / f"{name}-data.jpg", quality=92, subsampling=0, optimize=True)
        entry["data"] = f"{name}-data.jpg"
    return entry


def packed(rough, metal, size):
    """Roughness and metal at `size`; red is left white (no occlusion)."""
    full = np.dstack([np.ones_like(rough), rough, metal]) * 255
    return resized(full, *size)


def floor(source):
    a = healed(healed(picture(source, "drowned-floor-1"), 0), 1)
    a = evened(a, 150, 0.75, 0.6)
    lum = a.mean(axis=2)
    around = gaussian_filter(lum, 60, mode="wrap")
    # Joints: dark for their surroundings, or brown and full of grains.
    grains = np.sqrt(gaussian_filter((lum - gaussian_filter(lum, 3, mode="wrap")) ** 2, 9, mode="wrap"))
    brown = gaussian_filter(a[..., 0] - a[..., 2], 6, mode="wrap")
    silt = step(grains, 6.5, 9.5) * step(brown, 3, 9)
    joint = np.maximum(1 - step(gaussian_filter(lum, 3, mode="wrap") / around, 0.66, 0.86), silt)
    # The dried mineral lines, pale for their surroundings, are what the eye
    # finds again in every repeat: brought down by a third.
    crust = step(gaussian_filter(lum, 1.5, mode="wrap") / around, 1.25, 1.7)
    over = np.maximum(lum / around, 1)
    a = a * (over ** -0.35)[..., None]
    height = -5.0 * gaussian_filter(joint, 3, mode="wrap") + 0.045 * (gaussian_filter(lum, 1.0, mode="wrap") - gaussian_filter(lum, 10, mode="wrap"))
    # Wet: slab faces hold a film, broken into patches; silt and crust are dull.
    film = 0.45 + 0.08 * noise(lum.shape, 45, 4) + 0.03 * noise(lum.shape, 7, 5) + 0.004 * (lum - around)
    rough = np.clip(film, 0.28, 0.65)
    rough = rough + (0.9 - rough) * np.maximum(joint, 0.7 * crust)
    entry = save("drowned-floor", a, normal(height, 1.0), packed(rough, np.zeros_like(rough), (1024, 1024)))
    return a, {**entry, "kind": "ground", "metres": [5.0, 5.0], "size": [2048, 2048],
               "note": "worn, broken slabs under old water, silt in the joints; the cathedral's floor", "roughness": 0.55, "metallic": 0.0}


def bronze(source):
    a = healed(healed(picture(source, "bell-bronze-3"), 0), 1)
    a = evened(a, 170, 0.6, 0.35)
    size = 1536
    a = resized(np.pad(a, ((64, 64), (64, 64), (0, 0)), mode="wrap"), size + 96, size + 96)[48:-48, 48:-48]
    return a, {**metal(a, "bell-bronze", ("wrap", "wrap"), 0.05), "kind": "metal", "metres": [3.4, 3.4], "size": [size, size],
               "note": "cast bronze under green-black patina, pitted and streaked; the fallen bell", "roughness": 0.6, "metallic": 0.35}


def metal(a, name, wrap, strength):
    """Bare bronze is metal and worn smooth, patina neither."""
    lum = a.mean(axis=2)
    warm = (a[..., 0] - a[..., 1]) / np.maximum(lum, 1)
    bare = step(gaussian_filter(warm, 2, mode=wrap), 0.0, 0.22)
    height = strength * (gaussian_filter(lum, 1.0, mode=wrap) - 0.6 * gaussian_filter(lum, 14, mode=wrap))
    h, w = lum.shape
    return save(name, a, normal(height, 1.0, wrap), packed(0.84 - 0.36 * bare, 0.75 * bare, (w // 8 * 4, h // 8 * 4)))


def band(source):
    a = picture(source, "bell-band-1").copy()
    # The tip of a star that the picture cut off, under the bronze above it.
    y, x = np.mgrid[400:456, 0:44]
    cover = (step(28 - np.abs(y - 428), 0, 10) * step(44 - x, 0, 14))[..., None]
    a[400:456, :44] = a[400:456, :44] * (1 - cover) + a[330:386, :44] * cover
    a = healed(a, 1)[BAND[0]:BAND[1]]
    w = 2048
    h = round(a.shape[0] * w / a.shape[1] / 8) * 8
    a = np.pad(a, ((0, 0), (84, 84), (0, 0)), mode="wrap")
    a = resized(a, w + 128, h)[:, 64:-64]
    return a, {**metal(a, "bell-band", ("nearest", "wrap"), 0.09), "kind": "band", "metres": [2.0, round(2.0 * h / w, 4)], "size": [w, h],
               "note": "cast waves and stars between the bell's rims; repeats left to right only", "roughness": 0.55, "metallic": 0.45}


# The rows between the two rims, clear of the rims' shadow and lit edge.
BAND = (270, 1252)


# The window's glass in its picture, in pixels: the middle, the outer edge of
# the pale border either side (at its widest, by the spring), and its foot.
MIDDLE, HALF, FOOT = 756.0, 446.0, 2551.0
# How far the outline stands out from the pale glass, into its lead.
LEAD = 4.0


def arch(lum):
    """The pointed arch the pale border was drawn to: two arcs that leave
    the straight sides at `spring`, their centres `off` past the middle.
    Fitted to the border's outer edge, which breaks at every lead."""
    points = []
    for y in range(170, 1000):
        lit = np.nonzero(lum[y] > 70)[0]
        for x in (lit[0], lit[-1]) if len(lit) else ():
            points.append((abs(x - MIDDLE), y))
    out, y = np.array(points, dtype=float).T
    best = None
    for off in np.arange(60, 900, 5.0):
        for spring in np.arange(700, 1200, 5.0):
            edge = np.where(y < spring, np.sqrt(np.maximum((HALF + off) ** 2 - (spring - y) ** 2, 0)) - off, HALF)
            miss = edge - out
            # Rows where the edge is a lead or a chip lie inside: capped.
            cost = np.minimum(np.abs(miss), 6).mean()
            if best is None or cost < best[0]:
                best = (cost, off, spring)
    return best


def lines(mask, length):
    """What of `mask` a straight stroke of `length` pixels fits into."""
    out = np.zeros_like(mask)
    r = length // 2
    for k in range(24):
        c, s = np.cos(np.pi * k / 24), np.sin(np.pi * k / 24)
        stroke = np.zeros((length, length), bool)
        for t in np.linspace(-r, r, 2 * length):
            stroke[round(r + t * s), round(r + t * c)] = True
        out |= binary_opening(mask, stroke)
    return out


def window(source):
    a = picture(source, "drowned-window-1")
    cost, off, spring = arch(a.mean(axis=2))
    radius = HALF + off + LEAD
    apex = spring - np.sqrt(radius ** 2 - off ** 2)
    x0, x1 = MIDDLE - HALF - LEAD, MIDDLE + HALF + LEAD
    # Whole blocks of four texels, the spare ones shared out either side.
    w, h = (int(np.ceil(v / 4) * 4) for v in (x1 - x0, FOOT + LEAD - apex))
    left, top = round((x0 + x1 - w) / 2), round((apex + FOOT + LEAD - h) / 2)
    a = a[top:top + h, left:left + w]
    y, x = np.mgrid[0:h, 0:w] + 0.5
    rise = np.maximum(spring - (y + top), 0)
    inside = (np.abs(x + left - MIDDLE) <= np.sqrt(np.maximum(radius ** 2 - rise ** 2, 0)) - off) & (y + top <= FOOT + LEAD)
    lum = a.mean(axis=2)
    # Lead: thin lines, black beside lit glass, or grey where the glass is
    # darker than they are (low down they catch light). Dark streaks in the
    # glass are blue or violet, or no line.
    smooth = gaussian_filter(a, (1.5, 1.5, 0))
    tone = smooth.mean(axis=2)
    tint = (smooth.max(axis=2) - smooth.min(axis=2)) / np.maximum(tone, 2)
    dark = (grey_closing(tone, 25) - tone > np.maximum(14, 1.1 * tone)) | (tint < 0.38) & (tone > 7) & (tone < 50)
    dark &= (tint < 0.8) | (tone < 7)
    lead = lines(dark, 41)
    core = distance_transform_edt(lead) > 13
    lead &= distance_transform_edt(~core) > 15
    parts, _ = label(lead)
    big = np.bincount(parts.ravel()) > 500
    big[0] = False
    lead = binary_closing(big[parts], iterations=2)
    # Light, evened: the broad differences brought down, the dark more than
    # the bright, so the deep reads and the moon stays the brightest thing
    # without burning. Leads take their glass's gain and stay darker than it.
    light = (a / 255) ** 2.2
    level = np.maximum(light @ np.array([0.2126, 0.7152, 0.0722]), 1e-4)
    glass = (inside & ~lead).astype(np.float32)
    log = np.log(level + 0.002)
    broad = gaussian_filter(log * glass, 45) / np.maximum(gaussian_filter(glass, 45), 1e-3)
    away = np.log(0.09) - broad
    gain = np.exp(np.where(away > 0, 0.62, 0.3) * away)
    lit = level * gain
    # A shoulder: nothing over about 220 of 255.
    knee = np.where(lit > 0.35, 0.35 + 0.37 * (1 - np.exp(-(lit - 0.35) / 0.37)), lit)
    out = np.clip(light * (knee / level)[..., None], 0, 1) ** (1 / 2.2) * 255
    # Outside the outline is plain lead, not the picture's wall.
    edge = np.clip(gaussian_filter(inside.astype(np.float32), 1.0), 0, 1)[..., None]
    out = out * edge + np.array([15, 16, 18]) * (1 - edge)
    # Cames stand proud, rounded; hand-made glass waves a little.
    came = np.sqrt(np.clip(distance_transform_edt(lead) / 7, 0, 1))
    log = np.log(level + 0.01) * glass
    height = 4.0 * gaussian_filter(came, 1.5) + 0.35 * (gaussian_filter(log, 2.0) - gaussian_filter(log, 9)) * glass
    height *= edge[..., 0]
    turns = np.linspace(0, 1, 25)
    top_angle = np.arccos(off / radius)
    right = [(MIDDLE - off + radius * np.cos(t * top_angle), spring - radius * np.sin(t * top_angle)) for t in turns]
    points = [(x0, FOOT + LEAD), (x1, FOOT + LEAD), *right, *((2 * MIDDLE - px, py) for px, py in right[-2::-1])]
    outline = [[round(float((px - left) / w), 5), round(float(1 - (py - top) / h), 5)] for px, py in points]
    print(f"window: arch off {off}, spring {spring}, miss {cost:.2f} px; lead {lead.mean():.2f} of the picture; {w}x{h}")
    entry = save("drowned-window", out, normal(height, 1.0, ("edge", "edge")))
    return out, {**entry, "kind": "glass", "metres": [1.0, round(h / w, 4)], "size": [w, h],
                 "note": "the moon over drowned light, one picture, lit from behind by its own colours; not a tiling set",
                 "roughness": 0.3, "metallic": 0.0, "glass": {"outline": outline, "aspect": round(w / h, 5)}}


def sheet_entry(name, out, pieces, note, roughness):
    TARGET.mkdir(parents=True, exist_ok=True)
    Image.fromarray(np.uint8(np.clip(np.round(out), 0, 255))).save(TARGET / f"{name}.png", optimize=True)
    return {"colour": f"{name}.png", "kind": "decals", "size": [out.shape[1], out.shape[0]], "pieces": pieces, "note": note,
            "roughness": roughness, "metallic": 0.0}


def fitted(colour, alpha, w, h):
    """A piece at its size on the sheet. Colours are weighted by how solid
    they are, so nothing of the ground comes in, and go on under the clear."""
    solid = resized(np.repeat(alpha[..., None] * 255, 3, 2), w, h)[..., 0] / 255
    weight = np.maximum(alpha, 1e-3)[..., None]
    small = np.dstack([np.asarray(Image.fromarray(np.float32(v)).resize((w, h), Image.BOX)) for v in np.moveaxis(colour * weight, 2, 0)])
    small /= np.asarray(Image.fromarray(np.float32(weight[..., 0])).resize((w, h), Image.BOX))[..., None]
    nearest = distance_transform_edt(solid < 0.35, return_distances=False, return_indices=True)
    return np.dstack([small[nearest[0], nearest[1]], solid * 255])


def waterline(source):
    """Six stains off their white: each fades out at its ends and edges, so
    several overlap into one line round a shaft. Soft: they blend."""
    a = picture(source, "decal-waterline-1")
    size, w, h = 1024, 506, 335
    out = np.zeros((size, size, 4), dtype=np.float32)
    pieces = {}
    names = ["tide", "algae", "crust", "drips", "damp", "mud"]
    ph, pw = a.shape[0] // 3, a.shape[1] // 2
    for k, name in enumerate(names):
        # The grid stands a little lower than the thirds of the picture.
        top = [280, 920, 1555][k // 2]
        part = a[top:top + 480, k % 2 * pw:(k % 2 + 1) * pw].copy()
        if name in ("tide", "drips"):
            # A ruled pale stripe runs through these two: the rows either
            # side close over it.
            lo, hi = 172, 214
            t = np.linspace(0, 1, hi - lo)[:, None, None]
            part[lo:hi] = part[2 * lo - hi:lo][::-1] * (1 - t) + part[hi:2 * hi - lo][::-1] * t
        # No line in a church stays level with a ruler.
        ph_, pw_ = part.shape[:2]
        wave = gaussian_filter1d(np.random.default_rng(40 + k).normal(size=pw_), 38)
        wave = np.round(wave / wave.std() * 6).astype(int)
        part = part[np.clip(np.arange(ph_)[:, None] + wave[None, :], 0, ph_ - 1), np.arange(pw_)[None, :]]
        dark = 1 - part.mean(axis=2) / 255
        # Off the solid body the paper's own grey is nothing.
        alpha = np.clip((dark - 0.06) * 1.45, 0, 1) ** 1.15
        x, y = np.arange(pw_) / (pw_ - 1), np.arange(ph_) / (ph_ - 1)
        ends = step(np.minimum(x, 1 - x), 0.05, 0.24)
        rims = step(np.minimum(y, 1 - y), 0.0, 0.08)
        ragged = np.clip(1 + 0.1 * noise((ph_, pw_), 2.5, 60 + k), 0.7, 1.3)
        alpha = np.clip(alpha * ragged, 0, 1) * ends[None, :] * rims[:, None] * 0.88
        # Wet dirt on black stone: far darker than the picture's plaster.
        grey = part.mean(axis=2, keepdims=True)
        tone = (0.6 * part + 0.4 * grey) * {"crust": 0.55, "mud": 0.42}.get(name, 0.36)
        x0, y0 = k % 2 * 512 + 3, k // 2 * 341 + 3
        out[y0:y0 + h, x0:x0 + w] = fitted(tone, alpha, w, h)
        pieces[name] = {"rect": [x0, y0, x0 + w, y0 + h], "soft": True, "width": 2.4}
    return out[..., :3], sheet_entry("waterline", out, pieces, "what standing water left on stone, each fading at its ends; the line is a little above the middle", 0.7)


def weed(source):
    """Every piece of both pictures in a cell of its own, off the magenta."""
    size, columns, cw, ch = 1024, 6, 170, 146
    out = np.zeros((size, size, 4), dtype=np.float32)
    pieces, k = {}, 0
    for name in ("weed-loose-1", "weed-loose-3"):
        a = picture(source, name)
        ground = np.median(a[:40, :40].reshape(-1, 3), axis=0)
        pink = np.minimum(a[..., 0], a[..., 2]) - a[..., 1]
        alpha = np.clip(1.12 - 1.25 * pink / (min(ground[0], ground[2]) - ground[1]), 0, 1)
        # The ground's light out of the colours, which its glow had turned
        # pink: brown at most, and dark, as wet weed is.
        colour = np.clip((a - (1 - alpha[..., None]) * ground) / np.maximum(alpha[..., None], 0.15), 0, 255)
        most = colour[..., 1:2] * np.array([1.32, 0, 0.78]) + np.array([3, 255, 2])
        colour = np.minimum(colour, most) * 0.85
        h, w = alpha.shape
        for cell in range(20):
            y0, x0 = cell // 5 * h // 4, cell % 5 * w // 5
            cut = np.s_[y0:y0 + h // 4, x0:x0 + w // 5]
            solid = alpha[cut]
            ys, xs = np.nonzero(solid > 0.4)
            box = np.s_[max(ys.min() - 6, 0):ys.max() + 7, max(xs.min() - 6, 0):xs.max() + 7]
            c, solid = colour[cut][box], solid[box]
            if not KINDS[k].startswith("leaf"):
                # Green-black; the leaves stay brown.
                c = c * np.array([0.78, 0.95, 0.85])
            scale = min((cw - 6) / solid.shape[1], (ch - 6) / solid.shape[0])
            pw, ph = round(solid.shape[1] * scale), round(solid.shape[0] * scale)
            # Threads a texel thin would fall through the mask: thickened.
            solid = np.clip(np.maximum(solid, 1.5 * gaussian_filter(solid, 1.3)), 0, 1)
            x, y = k % columns * cw + 3, k // columns * ch + 3
            out[y:y + ph, x:x + pw] = fitted(c, solid, pw, ph)
            pieces[KINDS[k] + f"-{sum(KINDS[j] == KINDS[k] for j in range(k + 1))}"] = {
                "rect": [x, y, x + pw, y + ph], "soft": False, "width": round(solid.shape[1] / 300 * 0.34, 3)}
            k += 1
    # The clear cells' own colour, for the smallest mipmaps.
    empty = out[..., 3] == 0
    out[empty] = [22, 22, 15, 0]
    return out[..., :3], sheet_entry("weed", out, pieces, "drowned weed, roots, moss and rotten leaves, one by one, for the floor and the ledges", 0.6)


# What lies in the cells of the two weed pictures, row by row.
KINDS = ("strand leaf root moss leaf strand leaf root moss leaf root leaf strand leaf moss strand leaf root moss leaf "
         "strand leaf moss leaf root leaf strand leaf root leaf moss strand leaf root leaf leaf root strand leaf strand").split()


SETS = {"drowned-floor": floor, "drowned-window": window, "bell-bronze": bronze, "bell-band": band, "waterline": waterline, "weed": weed}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("sets", nargs="*", choices=[[], *SETS])
    parser.add_argument("--source", type=Path, default=SOURCE)
    parser.add_argument("--sheet", type=Path)
    args = parser.parse_args()
    path = TARGET / "sets.json"
    catalogue = json.loads(path.read_text()) if path.exists() else {}
    for name in args.sets or SETS:
        a, catalogue[name] = SETS[name](args.source)
        print(name, catalogue[name]["size"], "edge jump %.1f / %.1f against a step of %.1f" % seams(a))
        if args.sheet:
            args.sheet.mkdir(parents=True, exist_ok=True)
            if catalogue[name]["kind"] == "decals":
                piece = Image.open(TARGET / catalogue[name]["colour"])
                for ground in ((58, 60, 65), (150, 150, 150)):
                    under = Image.new("RGBA", piece.size, (*ground, 255))
                    if name == "weed":
                        # As the game cuts it out.
                        piece.putalpha(piece.getchannel("A").point(lambda v: 255 * (v > 127)))
                    Image.alpha_composite(under, piece).convert("RGB").save(args.sheet / f"{name}-on-{ground[0]}.jpg", quality=92)
                continue
            for kind in ("colour", "normal", "data"):
                if kind not in catalogue[name]:
                    continue
                one = Image.open(TARGET / catalogue[name][kind])
                w, h = one.size
                tiles = Image.new("RGB", (w * 3, h * 3))
                for k in range(9):
                    tiles.paste(one, (k % 3 * w, k // 3 * h))
                tiles.crop((w - 500, h - 500, w + 500, h + 500)).save(args.sheet / f"{name}-{kind}-corner.jpg", quality=92)
                tiles.thumbnail((1500, 1500))
                tiles.save(args.sheet / f"{name}-{kind}-3x3.jpg", quality=90)
    path.write_text(json.dumps({k: catalogue[k] for k in SETS if k in catalogue}, indent=2) + "\n")


if __name__ == "__main__":
    main()
