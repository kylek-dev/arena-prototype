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
- `glow`: pull warm glowing paint out as an emissive map;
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
from scipy.ndimage import gaussian_filter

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
ROUGHNESS = {"wall": 0.9, "trim": 0.85, "trim-sheet": 0.85, "decals": 0.9, "band": 0.85, "roof": 0.82, "wood": 0.85, "metal": 0.55,
             "glass": 0.25, "cloth": 0.95}


def flatten(a, sigma):
    """Divide out broad light and dark (a painted hotspot), keeping detail."""
    lum = a.mean(axis=2)
    light = gaussian_filter(lum, sigma, mode="reflect")
    return a * (lum.mean() / light)[..., None]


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


def convert(name, recipe, sheet):
    if recipe["kind"] == "decals":
        return convert_decals(name, recipe, sheet)
    a = np.asarray(Image.open(SOURCE / recipe["src"]).convert("RGB"), dtype=np.float32)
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
    TARGET.mkdir(parents=True, exist_ok=True)
    image.save(TARGET / f"{name}.jpg", quality=90, optimize=True)
    kind, strength = recipe["normal"]
    normal = masonry_normal(image, strength) if kind == "masonry" else relief_normal(image, strength)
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
        glow = Image.fromarray(np.clip(glow_map(np.asarray(image, dtype=np.float32)), 0, 255).astype(np.uint8))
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
    catalogue = {k: catalogue[k] for k in RECIPES if k in catalogue}
    catalogue_path.write_text(json.dumps(catalogue, indent=2) + "\n")


if __name__ == "__main__":
    main()
