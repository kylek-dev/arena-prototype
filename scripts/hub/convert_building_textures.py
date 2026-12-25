#!/usr/bin/env python3
"""Convert the user's Gemini texture masters into tiling texture sets for
the procedural buildings (ADR 0077).

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        --with scipy==1.16.2 python scripts/hub/convert_building_textures.py [NAME ...] [--sheet DIR]

The masters are in `assets/hub/source/tiles/` (gitignored), as the user
saved them: `unconverted-originals/`, `converted-originals/` (the first
two), and three from the chat at the top (gold, wicker). Each RECIPE says how
one becomes a set:

- `crop` (x0, x1, y0, y1): keep whole courses, rows, panels or one copy of
  a pattern Gemini drew twice, so the edges fall in joints;
- `flatten`: divide out a lighting gradient (a painted hotspot or dark
  corner) of about that many pixels;
- `fix` {axis: overlap}: stitch that axis seamless with `make_tileable`'s
  least-difference cut. The overlap is a whole number of courses or panels
  where the texture has them (two courses for a running bond, keeping its
  stagger), so the rhythm survives;
- `shift`: move each course sideways by its own amount (thatch), so a
  feature doesn't stack into a column;
- `size`: the output's longer side in pixels, aspect kept;
- `metres` (x, y): one repeat's size on a building; `courses`: rows of
  courses or slates in one repeat (the roof geometry steps to match);
- `normal`: ("masonry", strength) lifts the stones off darker joints
  (`prepare_hub_tiles.normal_map`); ("relief", strength) uses the
  brightness as height;
- `glow`: pull warm glowing paint out as an emissive map ("embers": the
  orange between coals);
- `silt`: how full dust stands in the joints, more in some places than
  others, so they are not cut equally deep everywhere;
- `saturation`: of the colours; `cast`: a tint (r, g, b) over them;
- `shade`: darken by this; `curve`: deepen the darks by this power;
- `roughness`, `metallic`: the material's (roughness defaults by kind).

A trim sheet (`strips`) records its strips' names, top to bottom; a
decal sheet (`kind` "decals") is keyed off its magenta and written as
`<name>.png` with alpha and each piece's rectangle.

Writes `assets/hub/textures/buildings/<name>.jpg`, `<name>-normal.jpg`
(and `<name>-glow.jpg`) and `sets.json`, the catalogue the building script
reads. `--sheet DIR` also writes each result tiled 2×2 and a close-up of
the corner where four copies meet, for checking seams.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from make_tileable import seams, stitch_rows  # noqa: E402
from prepare_hub_tiles import normal_map as masonry_normal  # noqa: E402
from prepare_hub_tiles import wrap_blur  # noqa: E402

ROOT = HERE.parents[1]
SOURCE = ROOT / "assets/hub/source/tiles"
TARGET = ROOT / "assets/hub/textures/buildings"
NEW = "unconverted-originals/"
DONE = "converted-originals/"

# kind: wall (main walling), trim (mouldings, dressed stone), roof, wood,
# metal, glass, cloth, band (tiles left to right only: a frieze, a door).
RECIPES = {
    # ---- the minster's close (ADR 0195), masters in `hub-close/`
    "church-wall": dict(saturation=0.5, cast=(0.96, 1.0, 1.07), src="hub-close/church-wall-4.jpeg", kind="wall", size=2048, metres=(3.0, 3.0), courses=6,
                        normal=("masonry", 6.0), note="uneven courses of cracked, chipped, rain-streaked blocks; the minster"),
    "church-wall-cut": dict(saturation=0.5, cast=(0.96, 1.0, 1.07), src="hub-close/church-wall-5.jpeg", kind="wall", size=1024, metres=(3.0, 3.0), courses=6,
                            normal=("masonry", 6.0), note="squarer, chiselled blocks, long and short; the close's other walls"),
    "floor-slabs": dict(src="hub-close/floor-slabs-4.jpeg", kind="ground", size=2048, metres=(4.0, 4.0),
                        silt=0.75, normal=("masonry", 3.4), note="great cracked slabs; the close's court"),
    "floor-flags": dict(src="hub-close/floor-slabs-5.jpeg", kind="ground", size=1024, metres=(3.6, 3.6),
                        silt=0.8, normal=("masonry", 3.0), note="smaller worn flags; the minster's nave and the overlook"),
    "yard-ground": dict(src="hub-close/yard-ground-1.jpeg", kind="ground", fix={"x": 128, "y": 128}, size=1024, metres=(3.4, 3.4), saturation=0.3,
                        normal=("relief", 5.0), roughness=0.97, note="trampled earth, straw and pebbles; the training yard"),
    "floor-emblem": dict(src="hub-close/floor-emblem-1.jpeg", kind="inlay", size=1536, metres=(5.0, 5.0), roughness=0.9,
                         floor="floor-flags", at=(0.0, -8.5), radius=2.3,
                         note="the close's emblem, a flame in a ring of thorns, let into the way's own flags in a paler stone; one picture, laid where `at` says"),
    "minster-glass": dict(kind="windows", size=2048, metres=(1.0, 1.0), roughness=0.3,
                          rose="hub-close/glass-rose-2.jpeg", little="hub-close/glass-rose-3.jpeg", tall="hub-close/glass-tall-2.jpeg",
                          great="hub-close/glass-great-1.png",
                          note="the minster's stained glass: the great window (lying on its side), two roses, three tall windows and plain amber quarries (`panes`)"),
    "plain-stone": dict(src="hub-close/plain-stone-3.jpeg", kind="trim", fix={"x": 160, "y": 160}, size=1024, metres=(2.6, 2.6),
                        normal=("relief", 5.0), note="one unbroken chiselled surface; the close's buttresses, spires, copings and frames"),
    "carved-trim": dict(src="hub-close/carved-trim-3.jpeg", kind="trim-sheet", fix={"x": 160}, size=1024, metres=(1.0, 1.0), strips=["thorns"],
                        normal=("relief", 6.0), note="thorn vines with small flames between them; repeats left to right"),
    "coal-bed": dict(src="hub-close/coal-bed-2.jpeg", kind="ground", fix={"x": 160, "y": 160}, size=512, metres=(1.1, 1.1), shade=0.14, glow="embers",
                     normal=("relief", 6.0), note="burning coals, the heat between them as the glow map"),
    "old-gilt": dict(src="hub-close/old-gold-2.jpeg", kind="metal", fix={"x": 160, "y": 160}, size=512, metres=(0.5, 0.5), shade=0.85, roughness=0.58, metallic=0.85,
                     normal=("relief", 4.0), note="worn, dented old gold; the close's fillets, finials and hems"),
    "close-decals": dict(kind="cutouts", size=1024, loose=[("hub-close/leaves-loose-2.jpeg", 16, 0.21 / 300), ("hub-close/leaves-loose-3.jpeg", 16, 0.17 / 200)], clusters="hub-close/decal-leaves-3.jpeg",
                         cracks=[("hub-close/decal-floor-cracks-2.jpeg", (0, 1, 3, 5)), ("hub-close/decal-floor-cracks-3.jpeg", (1,))],
                         note="single maple leaves, a few clusters and cracks, for the close's floor"),
    "close-grime": dict(kind="stains", size=1024, specular=0.1, src="hub-close/decal-grime-3.jpeg", note="soot, damp and dust for the close's floor, translucent"),
    "close-banners": dict(kind="banners", size=1024, src=["hub-close/banner-flame-3.jpeg", "hub-close/banner-flame-1.jpeg"],
                          note="the close's banner, twice: a flame in a ring of thorns on frayed red cloth"),
    # ---- walls
    "fieldstone": dict(src=DONE + "rough-fieldstone.jpg", kind="wall", fix={"y": 160, "x": 160}, size=1024,
                       metres=(2.5, 2.5), normal=("masonry", 6.0),
                       note="rough rubble, multicoloured; cottages, farm walls, foundations"),
    "moss-ashlar": dict(src=DONE + "moss-ashlar.jpg", kind="wall", crop=(0, 2048, 507, 2043), fix={"x": 128}, size=1280,
                        metres=(3.0, 2.4), courses=4, normal=("masonry", 6.0),
                        note="big warm blocks, moss in the joints; shrines, ruins, garden walls"),
    "ashlar": dict(src=NEW + "T3-ashlar.jpg", kind="wall", crop=(0, 1024, 0, 2044), size=1024,
                   metres=(1.75, 3.5), courses=10, normal=("masonry", 6.0),
                   note="regular cool-grey block wall; keeps, guildhalls, gatehouses"),
    "brick": dict(src=NEW + "T4-brick.jpg", kind="wall", crop=(0, 2048, 90, 1934), size=1024,
                  metres=(2.2, 2.0), courses=18, normal=("masonry", 5.0),
                  note="red brick; workshops, the smithy, chimneys"),
    "plaster": dict(src=NEW + "T5-plaster.jpg", kind="wall", fix={"x": 160, "y": 160}, size=1024, metres=(3.0, 3.0),
                    normal=("relief", 1.5), note="lime plaster; infill between timbers"),
    "marble": dict(src=NEW + "T6-marble.jpg", kind="wall", size=1024, metres=(3.0, 3.0),
                   normal=("masonry", 2.0), note="white marble panels, 3 by 3; temples, the noble quarter"),
    "dark-arcane": dict(src=NEW + "T7-dark-arcane.jpg", kind="wall", crop=(0, 1024, 0, 2048), size=1024,
                        metres=(2.0, 4.0), normal=("masonry", 6.0),
                        note="violet-black stone with carved runes; the mage tower"),
    # ---- trims and friezes
    "dressed-stone": dict(src=NEW + "T9-dressed-stone.jpg", kind="trim", fix={"x": 128, "y": 128}, size=1024,
                          metres=(2.0, 2.0), normal=("relief", 1.5),
                          note="smooth jointless stone, neutral grey; mouldings, window stones, quoins"),
    "frieze-knot": dict(src=NEW + "T10-frieze-runes.jpg", kind="band", fix={"x": 128}, size=1024,
                        metres=(1.0, 1.0), normal=("relief", 4.0),
                        note="carved knotwork band; string courses and friezes"),
    "frieze-vine": dict(src=NEW + "T11-frieze-vine.jpg", kind="band", fix={"x": 128}, size=1024,
                        metres=(1.0, 1.0), normal=("relief", 4.0), note="carved grapevine band"),
    # ---- roofs (rows of 8 after stitching: the two-row overlap keeps the stagger)
    "clay-tiles": dict(src=NEW + "T12-clay-tiles.jpg", kind="roof", crop=(0, 2048, 0, 2044), fix={"y": 409},
                       size=1024, metres=(2.5, 2.0), courses=8, normal=("masonry", 5.0),
                       note="scalloped terracotta tiles"),
    "shingles": dict(src=NEW + "T13-shingles.jpg", kind="roof", crop=(0, 1024, 0, 2045), fix={"y": 409},
                     size=1024, metres=(1.25, 2.0), courses=8, normal=("masonry", 5.0),
                     note="weathered wooden shingles"),
    # Three whole courses between shadow lines (Gemini's top course was cut).
    "thatch": dict(src=NEW + "T14-thatch.jpg", kind="roof", crop=(0, 2048, 455, 1984), fix={"x": 128},
                   shift=([0, 505, 1029, 1529], [0.0, 0.37, 0.71]), size=1024,
                   metres=(2.0, 1.5), courses=3, normal=("relief", 4.0), note="straw thatch"),
    "copper-seam": dict(src=NEW + "T15-copper-seam.jpg", kind="roof", fix={"x": 341, "y": 128}, size=1024,
                        metres=(2.5, 2.5), normal=("relief", 2.0), roughness=0.55, metallic=0.35,
                        note="verdigris copper, standing seams 5 a repeat; spires, domes, turret caps"),
    "slate": dict(src=NEW + "T16-slate.jpg", kind="roof", crop=(0, 1024, 0, 2043), fix={"y": 408}, size=1024,
                  metres=(1.25, 2.0), courses=8, normal=("masonry", 5.0), note="painted blue-grey slate"),
    # ---- wood
    "oak-planks": dict(src=NEW + "T17-oak-planks.jpg", kind="wood", fix={"y": 192}, size=1024,
                       metres=(2.0, 2.0), normal=("masonry", 3.0), note="vertical door and shutter boards"),
    # A one-off door: tiles across, mapped once up a door (a stitch shows).
    "oak-planks-runes": dict(src=NEW + "T17-oak-planks-runes.jpg", kind="band", size=1024,
                             metres=(2.4, 2.4), normal=("masonry", 3.0), glow=True,
                             note="boards with glowing runes and moss; a mage's or vault door"),
    "beam": dict(src=NEW + "T18-beam-wood.jpg", kind="wood", flatten=120, crop=(0, 2048, 410, 816), size=1024,
                 metres=(2.0, 0.4), normal=("relief", 3.0),
                 note="one hewn plank, grain along u; beams, posts, lintels"),
    "plank-siding": dict(src=NEW + "T18-beam-wood.jpg", kind="wood", flatten=120, crop=(0, 2048, 0, 2045),
                         fix={"y": 409, "x": 192}, size=1024, metres=(2.5, 2.0), courses=4, normal=("masonry", 4.0),
                         note="horizontal dark boards; barns, sheds, gables"),
    # ---- metal, glass, cloth, wicker
    "wrought-iron": dict(src=NEW + "T19-wrought-iron.jpg", kind="metal", fix={"x": 128, "y": 128}, size=1024,
                         metres=(1.0, 1.0), normal=("relief", 2.0), roughness=0.55, metallic=0.6, note="blackened iron; straps, lanterns, railings"),
    "gold-filigree": dict(src="gold-filigree.png", kind="metal", flatten=90, crop=(128, 640, 160, 672), size=512,
                          metres=(0.6, 0.6), normal=("relief", 3.0), roughness=0.35, metallic=0.85, note="engraved gilt; finials, crests, trim"),
    "stained-glass": dict(src=NEW + "T22-stained-glass.jpg", kind="glass", fix={"x": 160, "y": 160}, size=1024,
                          metres=(1.0, 1.0), normal=("masonry", 3.0), roughness=0.25, note="jewel-toned leaded glass"),
    "canvas": dict(src=NEW + "T21-canvas.jpg", kind="cloth", fix={"x": 192, "y": 192}, size=1024,
                   metres=(2.0, 2.0), normal=("relief", 1.0), note="plain off-white canvas; awnings, tents, banners"),
    # The user's second canvas: panels joined by stitched, lashed seams.
    "heavy-canvas": dict(src="heavy-canvas.jpeg", kind="cloth", fix={"x": 128, "y": 128}, size=1024,
                         metres=(3.0, 3.0), normal=("relief", 2.0),
                         note="heavy canvas, stitched and lashed seams; tents, pavilions, marquees"),
    # Gold embroidery on red cloth: a wide scroll band between narrow
    # borders, tiling left to right. `fit` maps a role onto one strip
    # (v ranges in `strips_v`, bottom to top); `ground` recolours the red.
    "embroidered-trim": dict(src="Embroidered-trim.jpeg", kind="band", fix={"x": 128}, size=1024,
                             metres=(1.2, 1.2), normal=("relief", 3.0), roughness=0.7,
                             note="gold embroidery on red cloth; valances, hems, banner borders"),
    "wicker": dict(src="T23-wicker.png", kind="wood", fix={"x": 171, "y": 205}, size=1024, metres=(1.0, 1.0),
                   normal=("masonry", 4.0), note="basket weave; baskets, crates, woven fences"),
    # ---- a trim sheet: 8 carved strips of 256 rows each, each tiling left to
    # right. A face maps to one strip (`strips`, top to bottom); its repeat
    # is 8 times the band's height, keeping the texels square.
    "trim-stone": dict(src=NEW + "T25-trim-stone.jpg", kind="trim-sheet", size=1024, metres=(8.0, 1.0),
                       normal=("relief", 3.0),
                       strips=["cornice", "dentils", "rope", "acanthus", "string-course", "arcade", "chevron",
                               "knotwork"],
                       note="carved stone trim sheet; strips for string courses, cornices, friezes and caps"),
    # ---- decals: 16 pieces on magenta, 4 x 4 cells (row by row). Soft pieces
    # are baked into a building's weathering layer; the rest are cut-out
    # quads. Width in metres on a building.
    "decals": dict(src=NEW + "T26-decals.jpg", kind="decals", size=1024, grid=4,
                   pieces=[("moss-a", False, 0.7), ("moss-b", False, 0.75), ("moss-c", False, 0.6),
                           ("lichen", False, 0.5),
                           ("cracks-a", False, 0.7), ("cracks-b", False, 0.75), ("spall", False, 0.4),
                           ("chips", False, 0.45),
                           ("stain-dark", True, 0.6), ("stain-pale", True, 0.6), ("soot", True, 0.8),
                           ("rust", True, 0.25),
                           ("mud", True, 1.0), ("fern", False, 0.45), ("nest", False, 0.4), ("leaves", False, 0.6)],
                   note="weathering decals: moss, lichen, cracks, spalls, stains, soot, rust, mud, fern, nest, leaves"),
}


# Default roughness by kind; a recipe may set its own (and metallic).
ROUGHNESS = {"wall": 0.9, "ground": 0.88, "trim": 0.85, "trim-sheet": 0.85, "decals": 0.9, "band": 0.85, "roof": 0.82, "wood": 0.85, "metal": 0.55,
             "glass": 0.25, "cloth": 0.95, "medallion": 0.6}


def flatten(a, sigma):
    """Divide out broad light and dark (a painted hotspot), keeping detail."""
    lum = a.mean(axis=2)
    light = gaussian_filter(lum, sigma, mode="reflect")
    return a * (lum.mean() / light)[..., None]


def silted(image, most):
    """Dust in the joints and cracks: what is darker than its surroundings
    comes up toward them, by up to `most`, in drifts that wrap at the edges."""
    a = np.asarray(image, dtype=np.float32)
    lum = a.mean(axis=2)
    h, w = lum.shape
    drift = gaussian_filter(np.random.default_rng(12).normal(size=(h, w)), h / 14, mode="wrap")
    drift = np.clip(0.5 + drift / drift.std() * 0.45, 0, 1) * most
    around = gaussian_filter(lum, h / 40, mode="wrap") * 0.86
    lift = np.where(lum < around, around / np.maximum(lum, 1), 1) - 1
    return Image.fromarray(np.uint8(np.clip(a * (1 + lift * drift)[..., None], 0, 255)))


def shift_courses(a, bounds, shifts):
    """Roll each course (rows bounds[i]..bounds[i+1]) sideways by a share
    of the width; the breaks fall in the courses' shadow lines."""
    out = a.copy()
    w = a.shape[1]
    for (lo, hi), s in zip(zip(bounds, bounds[1:]), shifts):
        out[lo:hi] = np.roll(a[lo:hi], int(s * w), axis=1)
    return out


def relief_normal(image, strength):
    """A tangent-space normal map (green up) from brightness as height."""
    lum = np.asarray(image.convert("L"), dtype=np.float32) / 255.0
    height = wrap_blur(lum, 1.5)
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / 2.0
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / 2.0
    normal = np.dstack([-dx * strength, dy * strength, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    return Image.fromarray(np.round((normal * 0.5 + 0.5) * 255).astype(np.uint8))


def glow_map(a):
    """The warm, bright, saturated paint (glowing runes) as an emissive
    colour; everything else black."""
    r, b = a[..., 0], a[..., 2]
    warm = np.clip((r - b - 70) / 50, 0, 1)
    bright = np.clip((r - 170) / 50, 0, 1)
    mask = gaussian_filter(warm * bright, 1.0)
    return a * mask[..., None]


def tiled(image, copies=2):
    w, h = image.size
    out = Image.new("RGB", (w * copies, h * copies))
    for x in range(copies):
        for y in range(copies):
            out.paste(image, (x * w, y * h))
    return out


def convert_decals(name, recipe, sheet):
    """Key the magenta out of a decal sheet: alpha from how magenta each
    pixel is (the pieces are near-neutral or green, so a soft stain painted
    over magenta comes back translucent), colour unmixed from the
    background, then spread into the transparent texels so filtering and
    mipmaps don't fringe. Each cell's piece gets its own rectangle."""
    from scipy.ndimage import distance_transform_edt

    a = np.asarray(Image.open(SOURCE / recipe["src"]).convert("RGB"), dtype=np.float32)
    background = np.median(a[:40, :40].reshape(-1, 3), axis=0)
    magenta = (a[..., 0] + a[..., 2]) / 2 - a[..., 1]
    full = (background[0] + background[2]) / 2 - background[1]
    alpha = np.clip(1 - magenta / full, 0, 1)
    alpha = np.where(alpha < 0.05, 0.0, np.where(alpha > 0.97, 1.0, alpha))
    colour = np.clip((a - (1 - alpha[..., None]) * background) / np.maximum(alpha[..., None], 1e-3), 0, 255)
    empty = alpha < 0.3
    nearest = distance_transform_edt(empty, return_distances=False, return_indices=True)
    colour = colour[nearest[0], nearest[1]]
    h, w = alpha.shape
    scale = recipe["size"] / w
    cell = w // recipe["grid"]
    pieces = {}
    for k, (piece, soft, width) in enumerate(recipe["pieces"]):
        row, column = divmod(k, recipe["grid"])
        y0, x0 = row * cell, column * cell
        ys, xs = np.nonzero(alpha[y0:y0 + cell, x0:x0 + cell] > 0.1)
        pad = 8
        box = [max(x0, x0 + xs.min() - pad), max(y0, y0 + ys.min() - pad),
               min(x0 + cell, x0 + xs.max() + pad), min(y0 + cell, y0 + ys.max() + pad)]
        pieces[piece] = {"rect": [round(v * scale) for v in box], "soft": soft, "width": width}
    rgba = np.dstack([colour, alpha * 255])
    size = (recipe["size"], round(h * scale))
    image = Image.fromarray(np.round(rgba).astype(np.uint8)).resize(size, Image.LANCZOS)
    TARGET.mkdir(parents=True, exist_ok=True)
    image.save(TARGET / f"{name}.png", optimize=True)
    print(f"{name}: {w}x{h} -> {size[0]}x{size[1]}, background {background.round()}, {len(pieces)} pieces")
    if sheet:
        for shade in ((128, 128, 128), (110, 100, 88)):
            under = Image.new("RGBA", image.size, shade + (255,))
            Image.alpha_composite(under, image).convert("RGB").save(sheet / f"{name}-on-{shade[0]}.jpg", quality=88)
    return {"colour": f"{name}.png", "kind": "decals", "size": list(size), "pieces": pieces,
            "note": recipe["note"], "roughness": ROUGHNESS["decals"], "metallic": 0.0}


def disc_box(a):
    """The square round a disc pictured on white or black."""
    lum = a.mean(axis=2)
    ground = lum[:12, :12].mean()
    ys, xs = np.nonzero(np.abs(lum - ground) > 24)
    # The outermost specks don't count.
    x0, x1 = np.percentile(xs, (0.02, 99.98))
    y0, y1 = np.percentile(ys, (0.02, 99.98))
    half = max(x1 - x0, y1 - y0) / 2
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    return [round(v) for v in (cx - half, cy - half, cx + half, cy + half)]


def convert_windows(name, recipe, sheet):
    """One sheet of whole windows. `panes` gives each picture's rectangle,
    in shares of the sheet from its top left."""
    size = recipe["size"]
    out = Image.new("RGB", (size, size), (6, 6, 7))
    panes = {}

    def put(key, image, x, y, w, h):
        out.paste(image.resize((w, h), Image.LANCZOS), (x, y))
        panes[key] = [round(v / size, 6) for v in (x + 1, y + 1, x + w - 1, y + h - 1)]

    u = size // 8
    for key, src, x, side in (("rose", "rose", 0, 5 * u), ("little", "little", 5 * u, 2 * u)):
        image = Image.open(SOURCE / recipe[src]).convert("RGB")
        put(key, image.crop(disc_box(np.asarray(image, dtype=np.float32))), x, 0, side, side)
    image = Image.open(SOURCE / recipe["tall"]).convert("RGB")
    lit = np.asarray(image, dtype=np.float32).max(axis=2) > 60
    columns = np.nonzero(lit.sum(axis=0) > 0.1 * lit.shape[0])[0]
    runs = np.split(columns, np.nonzero(np.diff(columns) > 40)[0] + 1)
    for k, run in enumerate(runs):
        rows = np.nonzero(lit[:, run[0]:run[-1]].any(axis=1))[0]
        put(f"tall-{k + 1}", image.crop((run[0], rows[0], run[-1], rows[-1])), (5 + k) * u, 3 * u, u, 5 * u)
    # The great window lies on its side, its foot at the left.
    image = Image.open(SOURCE / recipe["great"]).convert("RGB")
    lit = np.asarray(image, dtype=np.float32).max(axis=2) > 70
    rows, columns = (np.nonzero(lit.mean(axis=axis) > 0.02)[0] for axis in (1, 0))
    great = image.crop((columns[0], rows[0], columns[-1] + 1, rows[-1] + 1))
    put("great", great.transpose(Image.Transpose.ROTATE_270), 0, 5 * u, 5 * u, round(5 * u * great.width / great.height))
    # Plain glass for lamps: amber quarries out of a rose's gold.
    y, x = np.mgrid[0:2 * u, 0:u] / (u / 5)
    lead = np.maximum(np.abs((x + y) % 1 - 0.5), np.abs((x - y) % 1 - 0.5)) > 0.46
    rng = np.random.default_rng(3)
    shade = rng.uniform(0.75, 1.1, (64, 64))[np.floor(x + y).astype(int) % 64, np.floor(x - y).astype(int) % 64]
    amber = np.array([226, 142, 48]) * np.where(lead, 0.08, shade)[..., None]
    out.paste(Image.fromarray(np.uint8(np.clip(amber, 0, 255))), (7 * u, 0))
    panes["lamp"] = [7 / 8 + 0.005, 0.005, 0.995, 2 / 8 - 0.005]
    out.save(TARGET / f"{name}.jpg", quality=90, optimize=True)
    relief_normal(out.resize((size // 2, size // 2), Image.LANCZOS), 1.2).save(TARGET / f"{name}-normal.jpg", quality=92, optimize=True)
    print(f"{name}: {len(runs)} tall windows")
    return {"colour": f"{name}.jpg", "normal": f"{name}-normal.jpg", "kind": "glass", "metres": list(recipe["metres"]), "size": [size, size],
            "note": recipe["note"], "roughness": recipe["roughness"], "metallic": 0.0, "panes": panes}


def unscreened(path):
    """A picture on bright green: its colours without the green's light, and
    how solid each pixel is."""
    a = np.asarray(Image.open(SOURCE / path).convert("RGB"), dtype=np.float32)
    ground = np.median(a[:30, :30].reshape(-1, 3), axis=0)
    green = a[..., 1] - np.maximum(a[..., 0], a[..., 2])
    alpha = np.clip(1.15 - 1.6 * green / (ground[1] - max(ground[0], ground[2])), 0, 1)
    colour = a.copy()
    colour[..., 1] = np.minimum(colour[..., 1], 0.6 * a[..., 0] + 0.4 * a[..., 2])
    return colour, alpha


def spread(colour, alpha):
    """Solid colours carried on under the clear texels, so filtering and
    mipmaps don't fringe."""
    from scipy.ndimage import distance_transform_edt

    nearest = distance_transform_edt(alpha < 0.6, return_distances=False, return_indices=True)
    return colour[nearest[0], nearest[1]]


def shrunk(colour, alpha, box, w, h):
    return np.dstack([np.asarray(Image.fromarray(np.uint8(np.clip(v, 0, 255))).crop(box).resize((w, h), Image.LANCZOS))
                      for v in (colour, alpha * 255)])


def picture_entry(name, recipe, out, pieces, sheet):
    Image.fromarray(out).save(TARGET / f"{name}.png", optimize=True)
    if sheet:
        under = Image.new("RGBA", (out.shape[1], out.shape[0]), (70, 72, 78, 255))
        Image.alpha_composite(under, Image.fromarray(out)).convert("RGB").save(sheet / f"{name}.jpg", quality=88)
    print(f"{name}: {len(pieces)} pieces")
    return {"colour": f"{name}.png", "kind": "decals", "size": [out.shape[1], out.shape[0]], "pieces": pieces, "note": recipe["note"],
            "roughness": 0.9, "metallic": 0.0, **({"specular": recipe["specular"]} if "specular" in recipe else {})}


def convert_cutouts(name, recipe, sheet):
    """Leaves, clusters and cracks, each in a square cell of its own. `width`
    is a piece's in metres."""
    size = recipe["size"]
    small, large = size // 8, size // 4
    out = np.zeros((size, size, 4), dtype=np.uint8)
    pieces = {}

    def put(piece, colour, alpha, x0, y0, cell, width):
        ys, xs = np.nonzero(alpha > 0.3)
        half = int(max(np.ptp(ys), np.ptp(xs)) / 2 * 1.05)
        pad = half + 8
        cy, cx = int(ys.min() + ys.max()) // 2 + pad, int(xs.min() + xs.max()) // 2 + pad
        colour, alpha = (np.pad(v, ((pad, pad), (pad, pad)) + ((0, 0),) * (v.ndim - 2)) for v in (colour, alpha))
        inner = cell - 6
        out[y0 + 3:y0 + 3 + inner, x0 + 3:x0 + 3 + inner] = shrunk(spread(colour, alpha), alpha, (cx - half, cy - half, cx + half, cy + half), inner, inner)
        pieces[piece] = {"rect": [x0 + 3, y0 + 3, x0 + 3 + inner, y0 + 3 + inner], "soft": False,
                         "width": round(width if width > 0 else -width * 2 * half, 3)}

    from scipy.ndimage import binary_dilation, find_objects, label

    k = 0
    for src, count, scale in recipe["loose"]:
        colour, alpha = unscreened(src)
        # A leaf and the bits its stalk lost are one piece.
        marks, _ = label(binary_dilation(alpha > 0.5, iterations=6))
        found = sorted((box for box in find_objects(marks) if box[0].stop - box[0].start > 60), key=lambda box: (box[0].start, box[1].start))
        for box in (found[n * len(found) // count] for n in range(count)):
            put(f"leaf-{k + 1}", colour[box], alpha[box], k % 8 * small, k // 8 * small, small, -scale)
            k += 1
    colour, alpha = unscreened(recipe["clusters"])
    side, cell = alpha.shape[0] // 4, 0
    for c in (0, 6, 9):
        cut = np.s_[c // 4 * side:(c // 4 + 1) * side, c % 4 * side:(c % 4 + 1) * side]
        put(f"cluster-{cell + 1}", colour[cut], alpha[cut], cell % 4 * large, size // 2 + cell // 4 * large, large, 0.5)
        cell += 1
    for src, cells in recipe["cracks"]:
        a = np.asarray(Image.open(SOURCE / src).convert("L"), dtype=np.float32)
        h, w = a.shape[0] // 2, a.shape[1] // 3
        for c in cells:
            alpha = np.clip(1.5 - a[c // 3 * h:(c // 3 + 1) * h, c % 3 * w:(c % 3 + 1) * w] / 128, 0, 1)
            put(f"crack-{cell - 2}", np.full((*alpha.shape, 3), 11.0), alpha, cell % 4 * large, size // 2 + cell // 4 * large, large, 1.5)
            cell += 1
    return picture_entry(name, recipe, out, pieces, sheet)


def convert_stains(name, recipe, sheet):
    """Soft dirt off its white, darkened and greyed for a black floor."""
    a = np.asarray(Image.open(SOURCE / recipe["src"]).convert("RGB"), dtype=np.float32)
    h, w = a.shape[0] // 2, a.shape[1] // 3
    size = recipe["size"]
    cell = size // 2
    out = np.zeros((size, size, 4), dtype=np.uint8)
    pieces = {}
    for n, (c, piece, tone, strength) in enumerate(((0, "soot", 0.35, 0.75), (1, "damp", 0.28, 0.5), (3, "trail", 0.45, 0.45), (4, "burn", 0.3, 0.8))):
        part = a[c // 3 * h:(c // 3 + 1) * h, c % 3 * w:(c % 3 + 1) * w]
        dark = 1 - part.mean(axis=2) / 255
        # Fade to nothing before the cell's edge.
        y, x = np.mgrid[0:h, 0:w]
        rim = np.clip(np.minimum(np.minimum(x, w - 1 - x) / w, np.minimum(y, h - 1 - y) / h) / 0.06, 0, 1)
        alpha = np.clip(dark * 1.5 - 0.04, 0, 1) * rim * strength
        grey = part.mean(axis=2, keepdims=True)
        colour = np.clip((0.35 * part + 0.65 * grey) * tone, 0, 26)
        side = min(h, w)
        box = ((w - side) // 2, (h - side) // 2, (w + side) // 2, (h + side) // 2)
        x0, y0 = n % 2 * cell, n // 2 * cell
        out[y0:y0 + cell, x0:x0 + cell] = shrunk(colour, alpha, box, cell, cell)
        pieces[piece] = {"rect": [x0, y0, x0 + cell, y0 + cell], "soft": True, "width": 2.2}
    return picture_entry(name, recipe, out, pieces, sheet)


def convert_banners(name, recipe, sheet):
    """Banners side by side, frayed edges and holes clear."""
    size = recipe["size"]
    out = np.zeros((size, size, 4), dtype=np.uint8)
    pieces = {}
    for k, src in enumerate(recipe["src"]):
        colour, alpha = unscreened(src)
        ys, xs = np.nonzero(alpha > 0.5)
        box = (int(np.percentile(xs, 0.01)) - 4, int(ys.min()) - 2, int(np.percentile(xs, 99.99)) + 4, int(ys.max()) + 4)
        h = size - 8
        w = min(size // 2 - 8, round(h * (box[2] - box[0]) / (box[3] - box[1])))
        x0 = k * size // 2 + 4
        out[4:4 + h, x0:x0 + w] = shrunk(spread(colour, alpha), alpha, box, w, h)
        pieces[f"banner-{k + 1}"] = {"rect": [x0, 4, x0 + w, 4 + h], "soft": False, "width": round((box[2] - box[0]) / (box[3] - box[1]), 4)}
    return picture_entry(name, recipe, out, pieces, sheet)


def convert_inlay(name, recipe, sheet):
    """A gilded disc's figure as worn stone let into a floor: the floor's
    own flags just where they lie round it (`at`, Blender metres), so every
    joint runs on through, and the figure a shade paler, cut in and rubbed
    away in places. Made after the floor's set."""
    size, metres = recipe["size"], recipe["metres"][0]
    entry = json.loads((TARGET / "sets.json").read_text())[recipe["floor"]]
    y, x = np.mgrid[0:size, 0:size] + 0.5
    x, y = (x / size - 0.5) * metres, (0.5 - y / size) * metres

    def laid(path):
        a = np.asarray(Image.open(TARGET / path).convert("RGB"), dtype=np.float32)
        h, w = a.shape[:2]
        u, v = (x + recipe["at"][0]) / entry["metres"][0], (y + recipe["at"][1]) / entry["metres"][1]
        at = [((1 - v) * h - 0.5) % h, (u * w - 0.5) % w]
        return np.dstack([map_coordinates(a[..., c], at, order=1, mode="grid-wrap") for c in range(3)])

    floor, bumps = laid(entry["colour"]), laid(entry["normal"]) / 127.5 - 1
    disc = Image.open(SOURCE / recipe["src"]).convert("RGB")
    a = np.asarray(disc.crop(disc_box(np.asarray(disc, dtype=np.float32))), dtype=np.float32)
    at = [np.clip((0.5 - y / (2 * recipe["radius"])) * a.shape[0], 0, a.shape[0] - 1), np.clip((x / (2 * recipe["radius"]) + 0.5) * a.shape[1], 0, a.shape[1] - 1)]
    gold = np.clip((map_coordinates(gaussian_filter(a[..., 0] - a[..., 2], 1.5), at, order=1) - 22) / 22, 0, 1)
    r = np.hypot(x, y)
    gold = np.where(r < recipe["radius"] * 0.98, gold, 0)
    band = np.clip((0.035 - np.abs(r - recipe["radius"])) / 0.006, 0, 1)
    figure = np.maximum(gold, band)
    # Feet have rubbed it down to the flags here and there.
    rng = np.random.default_rng(8)
    wear = gaussian_filter(rng.normal(size=(size, size)), size / 40) * size / 40 + 0.6 * gaussian_filter(rng.normal(size=(size, size)), size / 160) * size / 160
    keep = np.clip(0.78 + 0.5 * wear / wear.std() * 0.5, 0.25, 1)
    lum = floor.mean(axis=2)
    around = gaussian_filter(lum, size / 30)
    # Joints and cracks cross it as they cross the flags.
    crossed = np.clip(lum / np.maximum(around, 1), 0, 1.12)
    grain = gaussian_filter(rng.normal(size=(size, size)), 1.2) * 9
    pale = (np.array(recipe.get("stone", (104, 104, 108)), dtype=np.float32)[None, None] + grain[..., None]) * crossed[..., None] ** 1.3
    inside = np.clip((recipe["radius"] - r) / 0.02, 0, 1)
    colour = floor * (1 - 0.12 * inside)[..., None]
    colour += (pale - colour) * (figure * keep)[..., None]
    height = gaussian_filter(figure, 2.0)
    dy, dx = np.gradient(height)
    cut = np.clip(np.hypot(dx, dy) * 7, 0, 1)
    colour *= (1 - 0.5 * cut * keep)[..., None]
    normal = np.dstack([bumps[..., 0] * (1 - 0.4 * figure) + 2.2 * dx, bumps[..., 1] * (1 - 0.4 * figure) - 2.2 * dy, np.maximum(bumps[..., 2], 0.1)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    Image.fromarray(np.uint8(np.clip(colour, 0, 255))).save(TARGET / f"{name}.jpg", quality=90, optimize=True)
    Image.fromarray(np.uint8((normal * 0.5 + 0.5) * 255)).save(TARGET / f"{name}-normal.jpg", quality=92, optimize=True)
    print(name)
    return {"colour": f"{name}.jpg", "normal": f"{name}-normal.jpg", "kind": "medallion", "metres": list(recipe["metres"]), "size": [size, size],
            "note": recipe["note"], "roughness": recipe["roughness"], "metallic": 0.0}


PICTURES = {"inlay": convert_inlay, "windows": convert_windows, "cutouts": convert_cutouts, "stains": convert_stains, "banners": convert_banners}


def ember_map(a):
    """Only the orange between the coals, hotter where it is brighter."""
    heat = np.clip((a[..., 0] - 1.12 * a[..., 1] - 18) / 85, 0, 1)
    return np.dstack([255 * heat ** 0.8, 120 * heat ** 1.6, 22 * heat ** 2.4])


def convert(name, recipe, sheet):
    if recipe["kind"] in PICTURES:
        return PICTURES[recipe["kind"]](name, recipe, sheet)
    if recipe["kind"] == "decals":
        return convert_decals(name, recipe, sheet)
    a = np.asarray(Image.open(SOURCE / recipe["src"]).convert("RGB"), dtype=np.float32)
    a = a * recipe.get("shade", 1.0)
    if "curve" in recipe:
        a = 255 * (a / 255) ** recipe["curve"] * 1.12
    if "saturation" in recipe:
        grey = a.mean(axis=2, keepdims=True)
        a = grey + (a - grey) * recipe["saturation"]
    if "cast" in recipe:
        a = np.clip(a * np.array(recipe["cast"], dtype=np.float32), 0, 255)
    if "flatten" in recipe:
        a = flatten(a, recipe["flatten"])
    if "crop" in recipe:
        x0, x1, y0, y1 = recipe["crop"]
        a = a[y0:y1, x0:x1]
    fix = recipe.get("fix", {})
    if "y" in fix:
        a = stitch_rows(a, fix["y"])
    if "x" in fix:
        a = stitch_rows(a.transpose(1, 0, 2), fix["x"]).transpose(1, 0, 2)
    if "shift" in recipe:
        a = shift_courses(a, *recipe["shift"])
    jump_x, jump_y, step = seams(a)
    h, w = a.shape[:2]
    scale = recipe["size"] / max(w, h)
    size = (max(4, round(w * scale / 4) * 4), max(4, round(h * scale / 4) * 4))
    full = Image.fromarray(np.clip(np.round(a), 0, 255).astype(np.uint8))
    image = full.resize(size, Image.LANCZOS)
    if "silt" in recipe:
        image = silted(image, recipe["silt"])
    TARGET.mkdir(parents=True, exist_ok=True)
    image.save(TARGET / f"{name}.jpg", quality=90, optimize=True)
    kind, strength = recipe["normal"]
    # Embers glow, and lumps stand out, as in the picture before `shade`.
    lit = Image.fromarray(np.clip(np.asarray(image, dtype=np.float32) / recipe.get("shade", 1.0), 0, 255).astype(np.uint8)) if recipe.get("glow") == "embers" else image
    normal = masonry_normal(image, strength) if kind == "masonry" else relief_normal(lit, strength)
    normal.save(TARGET / f"{name}-normal.jpg", quality=95, optimize=True)
    entry = {
        "colour": f"{name}.jpg",
        "normal": f"{name}-normal.jpg",
        "kind": recipe["kind"],
        "metres": list(recipe["metres"]),
        "size": list(size),
        "note": recipe["note"],
    }
    entry["roughness"] = recipe.get("roughness", ROUGHNESS[recipe["kind"]])
    entry["metallic"] = recipe.get("metallic", 0.0)
    if "courses" in recipe:
        entry["courses"] = recipe["courses"]
    if "strips" in recipe:
        entry["strips"] = recipe["strips"]
    if recipe.get("glow"):
        glow = Image.fromarray(np.clip((ember_map if recipe["glow"] == "embers" else glow_map)(np.asarray(lit, dtype=np.float32)), 0, 255).astype(np.uint8))
        glow.save(TARGET / f"{name}-glow.jpg", quality=90, optimize=True)
        entry["glow"] = f"{name}-glow.jpg"
    print(f"{name}: {w}x{h} -> {size[0]}x{size[1]}, edge jump {jump_x:.1f} / {jump_y:.1f} against a step of {step:.1f}")
    if sheet:
        tiled(image).save(sheet / f"{name}-tiled.jpg", quality=88)
        # The corner where four copies meet, at full resolution.
        quad = tiled(full)
        cx, cy = full.width, full.height
        quad.crop((cx - 256, cy - 256, cx + 256, cy + 256)).save(sheet / f"{name}-corner.jpg", quality=90)
    return entry


def main():
    args = sys.argv[1:]
    sheet = None
    if "--sheet" in args:
        i = args.index("--sheet")
        sheet = Path(args[i + 1])
        sheet.mkdir(parents=True, exist_ok=True)
        del args[i:i + 2]
    catalogue_path = TARGET / "sets.json"
    catalogue = json.loads(catalogue_path.read_text()) if catalogue_path.exists() else {}
    for name in args or list(RECIPES):
        catalogue[name] = convert(name, RECIPES[name], sheet)
    # Then the sets other scripts make (make_close_textures.py).
    catalogue = {k: catalogue[k] for k in [*RECIPES, *(k for k in catalogue if k not in RECIPES)] if k in catalogue}
    catalogue_path.write_text(json.dumps(catalogue, indent=2) + "\n")


if __name__ == "__main__":
    main()
