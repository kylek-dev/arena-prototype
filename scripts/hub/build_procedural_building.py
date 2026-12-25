"""Build the hub's procedural buildings (Blender, headless). ADR 0076.

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_procedural_building.py [-- ID ... --fast]

With no ID, builds every building in BUILDINGS. Each building is a design
function (its geometry) and a palette (its colours, PALETTES). The method
is written up in `.claude/skills/procedural-buildings/SKILL.md`.

The first (`black-stone-hall`) is made entirely from code: every wall,
moulding, window stone, buttress and roof is real geometry, and its
surfaces wear tiling texture sets mapped in world metres, so detail stays
sharp at any size (a Meshy model stretches one atlas over the whole
building). Writes:

- `assets/hub/models/<id>.glb` (here the hall's): metres, origin at the middle of
  the main block's base, front (the gate tower's face) facing +Z (glTF);
  UV0 tiles the texture sets, UV1 carries baked ambient occlusion, COLOR_0
  varies each dressed stone's shade;
- its entry in `assets/hub/models/models.json`;
- review renders in `assets/hub/source/qa/` (gitignored).

Texture sets: the user's black stone (`assets/hub/textures/black-stone*.jpg`,
the town wall's) for walls; the CC0 Poly Haven scenery sets in
`assets/textures/scenery/` (dressed stone, slate, planks, iron), re-tinted
here; a leaded-glass set generated here. `--fast` bakes a small occlusion
map and skips the review renders, for iterating on the shape.

A model whose inputs have not changed since its last build is skipped:
`assets/hub/models/build-inputs.json` records, for each, a digest of this
script, its spec, palette and collision plan and the geometry its design
makes, the files it read (textures, inserted models), and its GLB. Any
difference rebuilds it. `--force` rebuilds anyway; `--adopt` records the
models as they stand without baking them (after a change that leaves the
output alone, such as to the review renders).
"""

import hashlib
import json
import os
import math
import time
import random
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/hub/models"
QA = ROOT / "assets/hub/source/qa"
SCENERY = ROOT / "assets/textures/scenery"
HUB_TEXTURES = ROOT / "assets/hub/textures"
# The texture library (ADR 0077): converted sets and their catalogue.
LIBRARY = HUB_TEXTURES / "buildings"
FAST = "--fast" in sys.argv
FORCE = "--force" in sys.argv
ADOPT = "--adopt" in sys.argv
FLAGS = {"--fast", "--force", "--adopt"}
INPUTS = OUT / "build-inputs.json"

X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))

# ---------------------------------------------------------------- materials

WALL, DRESSED, SLATE, DOOR, IRON, GLASS, COPPER, GILT, BEAM, TRIM, PLASTER, FLOOR, FIRE, CLOTH = range(14)
# name, colour, normal, metres a repeat (one number, or x and y), transposed (planks run upright),
# roughness, metallic. A material's colour comes from the palette under its
# name: the wall's recolours the black stone, the others tint their texture
# to a target mean (sRGB); a generated set (slate, glass) is made here.
MATERIALS = [
    ("wall", HUB_TEXTURES / "black-stone.jpg", HUB_TEXTURES / "black-stone-normal.jpg", 5.0, False, 0.9, 0.0),
    ("dressed", SCENERY / "stone.jpg", SCENERY / "stone-normal.jpg", 2.0, False, 0.85, 0.0),
    ("slate", "slate", None, 2.0, False, 0.82, 0.0),
    ("door", SCENERY / "planks.jpg", SCENERY / "planks-normal.jpg", 2.4, True, 0.85, 0.0),
    ("iron", SCENERY / "iron.jpg", SCENERY / "iron-normal.jpg", 1.0, False, 0.55, 0.6),
    ("glass", "glass", None, 1.0, False, 0.25, 0.0),
    # Verdigris copper for spires, the iron's blotches as its patina.
    ("copper", SCENERY / "iron.jpg", SCENERY / "iron-normal.jpg", 1.5, False, 0.6, 0.0),
    # Gilding: the library's engraved gold filigree (plain tinted iron read
    # as flat blocks of yellow).
    ("gilt", LIBRARY / "gold-filigree.jpg", LIBRARY / "gold-filigree-normal.jpg", 0.6, False, 0.35, 0.85),
    # Timber: lintels, posts and frames, one hewn plank with its grain along u.
    ("beam", LIBRARY / "beam.jpg", LIBRARY / "beam-normal.jpg", (2.0, 0.4), False, 0.85, 0.0),
    # Carved trim: the trim sheet's strips, each mapped onto a band of
    # upright faces by `apply_trims` (a building's `trims`), tinted as the
    # dressed stone is.
    ("trim", LIBRARY / "trim-stone.jpg", LIBRARY / "trim-stone-normal.jpg", (8.0, 1.0), False, 0.85, 0.0),
    # The town's buildings (ADR 0081): lime plaster between timbers, the
    # floors inside, firelight (hearths, forges, lamps: emissive, the
    # interiors' warm focal points; WebGL2 has no lights to spare) and
    # canvas for awnings and banners, tinted by the palette's `cloth`.
    ("plaster", LIBRARY / "plaster.jpg", LIBRARY / "plaster-normal.jpg", (3.0, 3.0), False, 0.9, 0.0),
    ("floor", LIBRARY / "oak-planks.jpg", LIBRARY / "oak-planks-normal.jpg", (2.0, 2.0), False, 0.8, 0.0),
    ("fire", "fire", None, 1.0, False, 0.9, 0.0),
    ("cloth", LIBRARY / "canvas.jpg", LIBRARY / "canvas-normal.jpg", (2.0, 2.0), False, 0.95, 0.0),
]
LIBRARY_SETS = json.loads((LIBRARY / "sets.json").read_text())


def material_rows(spec):
    """MATERIALS with a building's library sets (`spec["sets"]`: role name to
    set name in `sets.json`, or to {"set": name, "saturation": s} to tone
    its colours down, 1 as made, 0 grey) in place of the defaults. A row is
    (name, colour, normal, (x, y) metres, transposed, roughness, metallic,
    set name or None, glow path or None, saturation, ground). `ground`
    ({"set": name, "ground": sRGB}) recolours a set's red cloth ground,
    leaving gold and shading (the embroidered trim on a blue tent)."""
    rows = []
    for name, colour, normal, tile, transpose, roughness, metallic in MATERIALS:
        tile = (tile, tile) if isinstance(tile, (int, float)) else tuple(tile)
        # A default from the library (the beam) is a library set too.
        default = colour.stem if isinstance(colour, Path) and colour.parent == LIBRARY else None
        chosen = spec.get("sets", {}).get(name, default)
        if chosen is None:
            rows.append((name, colour, normal, tile, transpose, roughness, metallic, None, None, 1.0, None))
            continue
        saturation, ground = 1.0, None
        if isinstance(chosen, dict):
            chosen, saturation, ground = chosen["set"], chosen.get("saturation", 1.0), chosen.get("ground")
        if chosen in GENERATED:
            # A generated variant (glass-clear, glass-square): made here.
            rows.append((name, chosen, None, tile, False, 0.6 if chosen == "glass-frost" else roughness, metallic, chosen, None, 1.0, None))
            continue
        entry = LIBRARY_SETS[chosen]
        glow = LIBRARY / entry["glow"] if "glow" in entry else None
        rows.append((name, LIBRARY / entry["colour"], LIBRARY / entry["normal"], tuple(entry["metres"]), False,
                     entry["roughness"], entry["metallic"], chosen, glow, saturation, ground))
    return rows

# A building's colours. `wall`: None keeps the user's black stone as it is,
# or (blocks, mortar) recolours it, each keeping its painted shading.
# `dressed_lift`: the dressed stone (trims, window stones, quoins) as a
# multiple of the wall blocks' mean (or `dressed`: its own sRGB mean), so trims read against the wall (above
# 1 lighter; a pale stone wants about 0.85, darker trims). `slate`: None
# for the default blue-grey slates, or a target mean. The rest tint their
# texture to a target mean. Sampled side by side by `stone_variants.py`.
METALS = {"door": (74, 48, 31), "iron": (48, 46, 45), "copper": (78, 128, 112), "gilt": (190, 146, 64)}
PALETTES = {
    "black": {"wall": None, "dressed_lift": 1.9, "slate": None, **METALS},
    "granite": {"wall": ((92, 94, 98), (150, 140, 120)), "dressed_lift": 1.35, "slate": None, **METALS},
    "sandstone": {"wall": ((168, 138, 98), (205, 186, 150)), "dressed_lift": 1.18, "slate": (78, 62, 58), **METALS},
    "red-sandstone": {"wall": ((132, 70, 56), (178, 140, 112)), "dressed_lift": 1.45, "slate": None, **METALS},
    "limestone": {"wall": ((196, 190, 176), (222, 214, 196)), "dressed_lift": 0.85, "slate": None, **METALS},
    "moss": {"wall": ((78, 88, 72), (130, 128, 100)), "dressed_lift": 1.4, "slate": None, **METALS},
    "blue-slate": {"wall": ((58, 68, 86), (120, 120, 112)), "dressed_lift": 1.6, "slate": None, **METALS},
    # For buildings whose walls come from the library: warm grey trims.
    "cottage": {"wall": None, "dressed": (150, 141, 124), "slate": None, **METALS},
    # The Black Minster and its close (ADR 0195): the black stone, darker
    # trims than the old hall's, aged gold and deep crimson cloth.
    "minster": {"wall": None, "dressed": (86, 86, 90), "slate": (38, 40, 46), **METALS, "gilt": (168, 122, 52),
                "door": (52, 34, 24), "cloth": (72, 14, 18), "plaster": (150, 128, 96)},
    # The close's paving in two stones, ash in its joints and yard; the crag.
    "close-ground": {"wall": None, "dressed": (82, 81, 84), "slate": (38, 40, 46), **METALS, "gilt": (84, 84, 88),
                     "plaster": (60, 61, 67)},
    "crag": {"wall": None, "dressed_lift": 1.45, "slate": (38, 40, 46), **METALS, "plaster": (58, 58, 62)},
    # The mirror shrine: the same stone, colder trims, moonlit glass.
    "minster-cold": {"wall": None, "dressed": (84, 86, 92), "slate": (38, 40, 46), **METALS, "gilt": (150, 128, 82),
                     "copper": (44, 58, 62), "door": (52, 34, 24), "cloth": (17, 18, 27), "plaster": (150, 140, 120)},
}


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


# The files the building being built has read, for its build record.
READ = set()
# The building's live effects (ADR 0086): (kind, (x, y, z), size), each
# exported as an empty node `fx-<kind>` scaled to its size, which the game
# draws as real fire. Designs call `effect` instead of modelling flames.
EFFECTS = []
EFFECT_KINDS = ("fire", "candle", "cold", "lamp", "smoke")


def effect(kind, at, size):
    """A live effect at `at` (Blender axes): `fire` (a hearth, forge or
    brazier; size is the width of its bed in metres), `candle` (size is the
    flame's height), `cold` (the mirror shrine's pale light), `lamp` (warm
    light alone, no flame) or `smoke` (a chimney's; size is its width in
    metres). A cold light's and a lamp's size scales its strength."""
    if kind not in EFFECT_KINDS:
        raise ValueError(f"unknown effect {kind!r}; known: {EFFECT_KINDS}")
    EFFECTS.append((kind, tuple(round(float(c), 4) for c in at), round(float(size), 4)))


def read(path):
    """`path`, noted as an input of the building being built."""
    READ.add(Path(path).resolve())
    return path


def load_pixels(path):
    image = bpy.data.images.load(str(read(path)), check_existing=False)
    w, h = image.size
    pixels = np.empty(w * h * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(h, w, 4)


def new_image(name, pixels, colour=True):
    h, w = pixels.shape[:2]
    image = bpy.data.images.new(name, w, h, alpha=False)
    image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    image.pixels.foreach_set(pixels.astype(np.float32).ravel())
    image.pack()
    return image


def mortar_mask(pixels):
    """How much of each black-stone pixel is mortar: the mortar is warm (red
    above blue), the blocks cool. Soft, so recoloured edges stay clean."""
    return np.clip((pixels[..., 0] - pixels[..., 2] + 0.02) / 0.08, 0, 1)


def recoloured(pixels, blocks, mortar):
    """The black stone with its blocks and mortar moved to new mean colours
    (sRGB), each keeping its own painted shading."""
    rgb = pixels[..., :3]
    weight = mortar_mask(rgb)[..., None]
    luminance = (srgb_to_linear(rgb) @ np.array([0.2126, 0.7152, 0.0722]))[..., None]
    block_mean = luminance[weight[..., 0] < 0.5].mean()
    mortar_mean = luminance[weight[..., 0] >= 0.5].mean()
    out = ((1 - weight) * luminance / block_mean * srgb_to_linear(np.array(blocks) / 255)
           + weight * luminance / mortar_mean * srgb_to_linear(np.array(mortar) / 255))
    pixels = pixels.copy()
    pixels[..., :3] = linear_to_srgb(out)
    return pixels


def stone_target(palette):
    """The dressed stone's mean colour (linear): the wall blocks' mean,
    lifted by the palette, or the palette's own."""
    if "dressed" in palette:
        return srgb_to_linear(np.array(palette["dressed"]) / 255)
    if palette["wall"] is None:
        pixels = load_pixels(HUB_TEXTURES / "black-stone.jpg")[..., :3]
        blocks = srgb_to_linear(pixels[mortar_mask(pixels) < 0.5]).mean(axis=0)
    else:
        blocks = srgb_to_linear(np.array(palette["wall"][0]) / 255)
    return blocks * palette["dressed_lift"]


def tinted(path, target, transpose):
    """A texture re-tinted to a target mean colour, keeping its shading."""
    pixels = load_pixels(path)
    linear = srgb_to_linear(pixels[..., :3])
    luminance = linear @ np.array([0.2126, 0.7152, 0.0722])
    out = (luminance / luminance.mean())[..., None] * target
    pixels[..., :3] = linear_to_srgb(out)
    return pixels.transpose(1, 0, 2).copy() if transpose else pixels


def desaturated(pixels, saturation):
    """Colours moved toward their own luminance (in linear light), keeping
    the painted shading: 1 leaves them, 0 makes them grey."""
    linear = srgb_to_linear(pixels[..., :3])
    luminance = (linear @ np.array([0.2126, 0.7152, 0.0722]))[..., None]
    pixels = pixels.copy()
    pixels[..., :3] = linear_to_srgb(luminance + saturation * (linear - luminance))
    return pixels


def regrounded(pixels, ground):
    """Red cloth recoloured to `ground` (sRGB 0-255), keeping its shading;
    gold and other hues stay. Red: hue within 0.06 of red, saturated."""
    rgb = pixels[..., :3]
    hi, lo = rgb.max(axis=-1), rgb.min(axis=-1)
    chroma = hi - lo
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    safe = np.where(chroma > 1e-6, chroma, 1.0)
    hue = np.where(hi == r, ((g - b) / safe) % 6, np.where(hi == g, (b - r) / safe + 2, (r - g) / safe + 4)) / 6
    red = (np.minimum(hue, 1 - hue) < 0.06) & (chroma / np.maximum(hi, 1e-6) > 0.3)
    linear = srgb_to_linear(rgb)
    luminance = linear @ np.array([0.2126, 0.7152, 0.0722])
    target = srgb_to_linear(np.array(ground, dtype=np.float32) / 255)
    scale = luminance / max(float(luminance[red].mean()), 1e-6) if red.any() else luminance
    out = pixels.copy()
    out[..., :3] = np.where(red[..., None], linear_to_srgb(np.clip(target * scale[..., None], 0, 1)), rgb)
    return out


def fit_bands(obj, rows, fits):
    """A role's upright faces each map one strip of its set (`fits`: role
    name to (v0, v1), the strip's span bottom to top), the strip across the
    face's short side and running along its long one, keeping the texels
    square: an embroidered hem or valance shows whole on every face."""
    names = [row[0] for row in rows]
    mesh = obj.data
    uv = mesh.uv_layers["UVMap"]
    vertices, loops = mesh.vertices, mesh.loops
    for role, (v0, v1) in fits.items():
        index = names.index(role)
        width, height = LIBRARY_SETS[rows[index][7]]["size"]
        for poly in mesh.polygons:
            if poly.material_index != index or abs(poly.normal.z) > 0.3:
                continue
            along = Z.cross(poly.normal).normalized()
            up = poly.normal.cross(along).normalized()
            points = [vertices[v].co for v in poly.vertices]
            a = [p.dot(along) for p in points]
            z = [p.dot(up) for p in points]
            # Taller than wide: the strip runs up the face.
            upright = max(z) - min(z) > 2 * (max(a) - min(a))
            run, across = (z, a) if upright else (a, z)
            lo, span = min(across), max(max(across) - min(across), 1e-4)
            repeat = span / (v1 - v0) * (height / width)
            for li, p in zip(poly.loop_indices, points):
                r, c = (p.dot(up), p.dot(along)) if upright else (p.dot(along), p.dot(up))
                uv.data[li].uv = (r / repeat, v0 + (c - lo) / span * (v1 - v0))


def normal_map(path, transpose):
    pixels = load_pixels(path)
    if transpose:
        # Swapping the axes swaps the normal's x and y.
        pixels = pixels.transpose(1, 0, 2)[..., [1, 0, 2, 3]].copy()
    return pixels


# Glass styles: (quarry pattern, pane colours in sRGB, their weights).
# "stained" (the hall's) mixes in amber, green and red quarries; the clear
# styles are window glass, dark with the sky's sheen across it.
GLASS_STYLES = {
    "stained": ("diamond", [(70, 84, 94), (62, 78, 90), (82, 92, 98), (66, 86, 74), (128, 100, 56), (96, 56, 60)],
                [0.3, 0.24, 0.2, 0.1, 0.11, 0.05]),
    "clear": ("diamond", [(58, 72, 80), (52, 66, 76), (64, 78, 84), (60, 74, 72)], [0.3, 0.3, 0.25, 0.15]),
    # Frosted, with cold light behind it (the mirror shrine's great window).
    "frost": ("diamond", [(158, 192, 224), (146, 182, 216), (172, 204, 230), (150, 190, 214)], [0.3, 0.3, 0.25, 0.15]),
    "square": ("square", [(58, 72, 80), (52, 66, 76), (64, 78, 84), (60, 74, 72)], [0.3, 0.3, 0.25, 0.15]),
}


def leaded_glass(target=None, size=512, cells=6, seed=7, style="stained"):
    """Leaded glass in cames, tiling once a metre: colour and normal.
    Diamond quarries, or square panes 5 across and 4 high. Rows run bottom
    to top (Blender's order), +y up (OpenGL, as glTF wants)."""
    pattern, palette, weights = GLASS_STYLES[style]
    rng = np.random.default_rng(seed)
    y, x = (np.mgrid[0:size, 0:size] + 0.5) / size
    if pattern == "diamond":
        a, b = (x + y) * cells, (x - y) * cells
        fa, fb = a - np.floor(a), b - np.floor(b)
        # Distance to the nearest came, in metres (a and b grow √2·cells a metre).
        d = np.minimum(np.minimum(fa, 1 - fa), np.minimum(fb, 1 - fb)) / (cells * math.sqrt(2))
        ia, ib = np.floor(a).astype(int), np.floor(b).astype(int)
        key = ((ia - ib) % (2 * cells)) * (2 * cells) + (ia + ib) % (2 * cells)
    else:
        across, high = 5, 4
        a, b = x * across, y * high
        fa, fb = a - np.floor(a), b - np.floor(b)
        d = np.minimum(np.minimum(fa, 1 - fa) / across, np.minimum(fb, 1 - fb) / high)
        key = np.floor(a).astype(int) * high + np.floor(b).astype(int)
    half = 0.007
    lead = d < half
    palette, weights = np.array(palette) / 255, np.array(weights)
    choice = rng.choice(len(palette), size=(2 * cells) ** 2, p=weights / weights.sum())
    shade = rng.uniform(0.85, 1.12, size=(2 * cells) ** 2)
    colour = srgb_to_linear(palette[choice[key]]) * shade[key][..., None]
    if style in ("clear", "square"):
        # The sky's reflection: a soft bright band running diagonally down
        # the glass, and each pane a little lighter toward its top.
        band = np.exp(-(((x - 0.8 * y + 0.15) % 1.0 - 0.5) / 0.13) ** 2)
        sheen = 0.9 + 0.75 * band
        if pattern == "square":
            sheen = sheen * (0.92 + 0.16 * fb)
        colour *= sheen[..., None]
    # Each quarry is a little brighter in the middle, as blown glass is.
    colour *= (0.8 + 0.35 * np.clip(d / 0.03, 0, 1))[..., None]
    came = srgb_to_linear(np.array([40, 40, 43]) / 255) * (1.0 + 0.6 * (1 - d / half))[..., None]
    rgb = np.where(lead[..., None], came, colour)
    pixels = np.ones((size, size, 4))
    pixels[..., :3] = linear_to_srgb(rgb)
    height = np.where(lead, np.sqrt(np.clip(1 - (d / half) ** 2, 0, 1)), 0.0) * 0.004
    dy, dx = np.gradient(height, 1.0 / size)
    normal = np.dstack((-dx, -dy, np.ones_like(dx)))
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    normals = np.ones((size, size, 4))
    normals[..., :3] = normal * 0.5 + 0.5
    return pixels, normals


# A slate course: the generated slate texture has COURSES_PER_TILE of them
# in its 2 m, and the roof's courses are cut to match.
SLATE_COURSE = 0.25
COURSES_PER_TILE = 8


def slates(target=None, size=1024, seed=5):
    """Roof slates, tiling every 2 m: staggered courses of slates of random
    widths, each its own shade, dark joints between them, and each course
    shaded toward its top, where the next course's lip overhangs it."""
    rng = np.random.default_rng(seed)
    tile = SLATE_COURSE * COURSES_PER_TILE
    px = size / tile
    shade = np.zeros((size, size))
    tint = np.zeros((size, size, 3))
    joint = np.zeros((size, size))
    tilt = np.zeros((size, size))
    palette = srgb_to_linear(np.array([(50, 55, 64), (46, 50, 58), (56, 58, 66), (52, 50, 60), (48, 55, 56)]) / 255)
    rows = np.arange(size)
    for course in range(COURSES_PER_TILE):
        r0, r1 = int(round(course * SLATE_COURSE * px)), int(round((course + 1) * SLATE_COURSE * px))
        widths = rng.uniform(0.18, 0.34, size=16)
        widths = widths[: np.searchsorted(np.cumsum(widths), tile) + 1]
        widths *= tile / widths.sum()
        edges = (np.concatenate(([0.0], np.cumsum(widths))) + rng.uniform(0, tile)) * px
        cols = np.arange(size)
        for k in range(len(widths)):
            a, b = edges[k], edges[k + 1]
            inside = ((cols - a) % size) < (b - a)
            colour = palette[rng.integers(len(palette))] * rng.uniform(0.82, 1.15)
            tint[r0:r1][:, inside] = colour
            tilt[r0:r1][:, inside] = rng.uniform(-1, 1)
            start = int(a) % size
            for w in range(-2, 2):
                joint[r0:r1, (start + w) % size] = 1.0 - abs(w + 0.5) / 2.5
        f = (rows[r0:r1] - r0) / (r1 - r0)
        shade[r0:r1] = (1.08 - 0.45 * np.clip((f - 0.55) / 0.45, 0, 1) ** 1.5)[:, None]
    grain = rng.normal(0, 1, (size, size))
    for _ in range(2):
        grain = (grain + np.roll(grain, 1, 0) + np.roll(grain, 1, 1) + np.roll(grain, -1, 0) + np.roll(grain, -1, 1)) / 5
    grain = grain / grain.std()
    colour = tint * (shade * (1 + 0.07 * grain) * (1 - 0.6 * joint))[..., None]
    if target is not None:
        colour *= srgb_to_linear(np.array(target) / 255) / colour.reshape(-1, 3).mean(axis=0)
    pixels = np.ones((size, size, 4))
    pixels[..., :3] = linear_to_srgb(colour)
    height = 0.0006 * grain - 0.003 * joint + 0.0015 * tilt * ((np.arange(size) % 8) / 8)[None, :]
    dy, dx = np.gradient(height, 1.0 / px)
    normal = np.dstack((-dx, -dy, np.ones_like(dx)))
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    normals = np.ones((size, size, 4))
    normals[..., :3] = normal * 0.5 + 0.5
    return pixels, normals


def firelight(target=None, size=256, seed=9):
    """Embers and flame: a hot yellow core cooling to deep orange through
    soft noise, to glow (emission) in hearths, forges and lamps."""
    rng = np.random.default_rng(seed)
    noise = np.zeros((size, size))
    for scale in (8, 16, 32, 64):
        coarse = rng.random((scale, scale))
        noise += np.kron(coarse, np.ones((size // scale, size // scale))) / scale ** 0.5
    noise = (noise - noise.min()) / (noise.max() - noise.min())
    hot = np.array([1.0, 0.78, 0.32])
    cool = np.array([0.62, 0.16, 0.03])
    linear = cool + (hot - cool) * noise[..., None] ** 1.5
    colour = np.ones((size, size, 4))
    colour[..., :3] = linear_to_srgb(linear)
    normal = np.ones((size, size, 4))
    normal[..., :3] = (0.5, 0.5, 1.0)
    return colour, normal


GENERATED = {
    "fire": firelight,
    "glass": leaded_glass,
    "glass-clear": lambda target=None: leaded_glass(target, style="clear"),
    "glass-frost": lambda target=None: leaded_glass(target, style="frost"),
    "glass-square": lambda target=None: leaded_glass(target, style="square"),
    "slate": slates,
}


def make_materials(model_id, palette, rows, glows=None):
    """A material a row. `glows` (role: strength) lights a role's own colours
    from behind (stained glass with candles burning inside). Library sets keep their own colours, except dressed
    stone and the carved trims, which are tinted to the palette's trims."""
    materials = []
    for name, colour, normal, _, transpose, roughness, metallic, chosen, glow, saturation, ground in rows:
        if colour in GENERATED:
            colour_pixels, normal_pixels = GENERATED[colour](palette.get(name))
        elif chosen is not None:
            stone = name in ("dressed", "trim")
            if stone:
                colour_pixels = tinted(colour, stone_target(palette), False)
            elif palette.get(name) and (name in ("cloth", "plaster") or name == "gilt" and LIBRARY_SETS[chosen]["kind"] != "metal"):
                # Awnings, banners and plaster take the building's colour, as
                # does stone standing in for gilding.
                colour_pixels = tinted(colour, srgb_to_linear(np.array(palette[name]) / 255), False)
            else:
                colour_pixels = load_pixels(colour)
            if saturation != 1.0:
                colour_pixels = desaturated(colour_pixels, saturation)
            if ground is not None:
                colour_pixels = regrounded(colour_pixels, ground)
            normal_pixels = normal_map(normal, False)
        else:
            if name == "wall":
                colour_pixels = load_pixels(colour)
                if palette["wall"] is not None:
                    colour_pixels = recoloured(colour_pixels, *palette["wall"])
            else:
                target = stone_target(palette) if name == "dressed" else srgb_to_linear(np.array(palette[name]) / 255)
                colour_pixels = tinted(colour, target, transpose)
            normal_pixels = normal_map(normal, transpose)
        material = bpy.data.materials.new(f"{model_id}-{name}")
        if material.node_tree is None:
            material.use_nodes = True
        tree = material.node_tree
        bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        image = tree.nodes.new("ShaderNodeTexImage")
        image.image = new_image(f"{model_id}-{name}", colour_pixels)
        tree.links.new(image.outputs["Color"], bsdf.inputs["Base Color"])
        bump = tree.nodes.new("ShaderNodeTexImage")
        bump.image = new_image(f"{model_id}-{name}-normal", normal_pixels, colour=False)
        mapper = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(bump.outputs["Color"], mapper.inputs["Color"])
        tree.links.new(mapper.outputs["Normal"], bsdf.inputs["Normal"])
        if name == "fire" and glow is None:
            tree.links.new(image.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = (glows or {}).get(name, 4.0)
        elif (glows or {}).get(name) and glow is None:
            tree.links.new(image.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = glows[name]
        if glow is not None:
            emission = tree.nodes.new("ShaderNodeTexImage")
            emission.image = new_image(f"{model_id}-{name}-glow", load_pixels(glow))
            tree.links.new(emission.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = (glows or {}).get(name, 1.0)
        bsdf.inputs["Roughness"].default_value = roughness
        bsdf.inputs["Metallic"].default_value = metallic
        if name == "fire":
            # Charcoal gives no sheen back: only its cracks are bright.
            bsdf.inputs["Specular IOR Level"].default_value = 0.0
        materials.append(material)
    return materials


# ----------------------------------------------------------------- geometry

BEVEL = 0.022
# Edges sharper than this (radians between faces) are bevelled; the facets
# of a curve are not.
SHARP = 0.45


class Builder:
    """Closed solids in one bmesh, each tagged with a block number (its
    stone's shade and texture offset) and a material."""

    def __init__(self, start=0):
        self.bm = bmesh.new()
        self.block = self.bm.faces.layers.int.new("block")
        self.count = start

    def solid(self, points, extrude, material, bevel=BEVEL):
        bm = self.bm
        self.count += 1
        bottom = [bm.verts.new(p) for p in points]
        top = [bm.verts.new(p + extrude) for p in points]
        faces = [bm.faces.new(bottom), bm.faces.new(top[::-1])]
        n = len(points)
        for i in range(n):
            j = (i + 1) % n
            faces.append(bm.faces.new((bottom[i], bottom[j], top[j], top[i])))
        bmesh.ops.recalc_face_normals(bm, faces=faces)
        self.tag(faces, material)
        if bevel:
            # Deduplicated in order (a set's order follows memory addresses,
            # and the bevel's output order follows its input's), so a design
            # makes the same mesh every run and its build record holds.
            edges = list(dict.fromkeys(e for f in faces for e in f.edges if e.calc_face_angle(0.0) > SHARP))
            if edges:
                made = bmesh.ops.bevel(
                    bm, geom=edges + list(dict.fromkeys(v for e in edges for v in e.verts)), offset=bevel,
                    offset_type="OFFSET", segments=1, profile=0.5, affect="EDGES", clamp_overlap=True,
                )
                self.tag(made["faces"], material)

    def tag(self, faces, material):
        for face in faces:
            face.material_index = material
            face[self.block] = self.count

    def box(self, lo, hi, material, bevel=BEVEL):
        lo, hi = Vector(lo), Vector(hi)
        points = [Vector((lo.x, lo.y, lo.z)), Vector((hi.x, lo.y, lo.z)), Vector((hi.x, hi.y, lo.z)), Vector((lo.x, hi.y, lo.z))]
        self.solid(points, Vector((0, 0, hi.z - lo.z)), material, bevel)

    def ring(self, path, profile, material, closed=False):
        """A moulding swept round a closed footprint (counter-clockwise from
        above), mitred at its corners. `profile` is (out, up) pairs, the
        solid on its left; an open profile starts and ends inside the wall."""
        bm = self.bm
        self.count += 1
        n = len(path)
        normals = []
        for i in range(n):
            d = (Vector(path[(i + 1) % n]) - Vector(path[i])).normalized()
            normals.append(Vector((d.y, -d.x)))
        mitre = [(normals[i - 1] + normals[i]) / (1 + normals[i - 1].dot(normals[i])) for i in range(n)]
        loops = [[bm.verts.new((path[i][0] + mitre[i].x * t, path[i][1] + mitre[i].y * t, z)) for i in range(n)]
                 for t, z in profile]
        steps = list(range(len(profile) - (0 if closed else 1)))
        faces = []
        for k in steps:
            a, b = loops[k], loops[(k + 1) % len(profile)]
            (t0, z0), (t1, z1) = profile[k], profile[(k + 1) % len(profile)]
            out_t, out_z = (z1 - z0), -(t1 - t0)
            for i in range(n):
                j = (i + 1) % n
                face = bm.faces.new((a[i], a[j], b[j], b[i]))
                face.normal_update()
                want = Vector((normals[i].x * out_t, normals[i].y * out_t, out_z))
                if face.normal.dot(want) < 0:
                    face.normal_flip()
                faces.append(face)
        self.tag(faces, material)

    def to_object(self, name, materials):
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for material in materials:
            mesh.materials.append(material)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        return obj


class Facade:
    """A wall face: `u` along it (to the right, seen from outside), `z` up
    and `t` out of it."""

    def __init__(self, origin, right, normal):
        self.origin, self.right, self.normal = Vector(origin), Vector(right), Vector(normal)

    def at(self, u, z, t=0.0):
        return self.origin + self.right * u + Z * z + self.normal * t

    def prism(self, builder, outline, t0, t1, material, bevel=BEVEL):
        """An outline in (u, z), from t0 back to t1 out."""
        builder.solid([self.at(u, z, t1) for u, z in outline], self.normal * (t0 - t1), material, bevel)

    def profile(self, builder, section, u0, u1, material, bevel=BEVEL):
        """A section in (t, z), run along the face from u0 to u1."""
        builder.solid([self.at(u0, z, t) for t, z in section], self.right * (u1 - u0), material, bevel)


def linspace(a, b, n):
    return [a + (b - a) * i / (n - 1) for i in range(n)]


def apex_angle(w, R, r):
    """Where a pointed arch's left arc (radius r about the centre of radius
    R's arc over an opening w wide) meets the middle."""
    return math.acos(max(-1.0, min(1.0, -(R - w / 2) / r)))


def arch_outline(w, bottom, spring, R, d=0.0, steps=10):
    """An opening w wide with a pointed arch of radius R springing at
    `spring` (R = w/2 is round), grown by d all round, from its bottom
    left, up, over and down to its bottom right."""
    c, r = R - w / 2, R + d
    top = apex_angle(w, R, r)
    left = [(c + r * math.cos(a), spring + r * math.sin(a)) for a in linspace(math.pi, top, steps)]
    right = [(-u, z) for u, z in reversed(left)][1:]
    return [(-w / 2 - d, bottom)] + left + right + [(w / 2 + d, bottom)]


def apex(w, spring, R, d=0.0):
    return spring + math.sqrt(max(0.0, (R + d) ** 2 - (R - w / 2) ** 2))


def half_width(w, spring, R, z):
    """Half the opening's width at height z."""
    if z <= spring:
        return w / 2
    c = R - w / 2
    return max(0.0, math.sqrt(max(0.0, R * R - (z - spring) ** 2)) - c)


def shifted(outline, u0):
    return [(u0 + u, z) for u, z in outline]


def lining(f, b, u0, w, bottom, spring, R, d0, d1, t0, t1, course=0.42, long=0.16):
    """The dressed stones round an opening between offsets d0 and d1: jambs
    in long-and-short courses, and voussoirs on radial joints."""
    n = max(1, round((spring - bottom) / course))
    h = (spring - bottom) / n
    for i in range(n):
        z0, z1 = bottom + i * h, bottom + (i + 1) * h
        far = w / 2 + d1 + (long if i % 2 == 0 else 0.0)
        for side in (-1, 1):
            near = w / 2 + d0
            f.prism(b, [(u0 + side * near, z0), (u0 + side * far, z0), (u0 + side * far, z1), (u0 + side * near, z1)],
                    t0, t1, DRESSED)
    c, ri, ro = R - w / 2, R + d0, R + d1
    inner_top, outer_top = apex_angle(w, R, ri), apex_angle(w, R, ro)
    k = max(2, round(ri * (math.pi - inner_top) / 0.36))
    for j in range(k):
        a0 = math.pi - (math.pi - inner_top) * j / k
        a1 = math.pi - (math.pi - inner_top) * (j + 1) / k
        o1 = a1 if j < k - 1 else outer_top
        inner = [(c + ri * math.cos(a), spring + ri * math.sin(a)) for a in linspace(a0, a1, 3)]
        outer = [(c + ro * math.cos(a), spring + ro * math.sin(a)) for a in linspace(o1, a0, 3)]
        for side in (-1, 1):
            f.prism(b, [(u0 + side * u, z) for u, z in inner + outer], t0, t1, DRESSED)


def hood(f, b, u0, w, spring, R, d0, d1, drop=0.3, t1=0.16):
    """A label mould over an arch, dropping a little below its springing."""
    c = R - w / 2
    for side in (-1, 1):
        inner = [(c + (R + d0) * math.cos(a), spring + (R + d0) * math.sin(a))
                 for a in linspace(math.pi, apex_angle(w, R, R + d0), 10)]
        outer = [(c + (R + d1) * math.cos(a), spring + (R + d1) * math.sin(a))
                 for a in linspace(apex_angle(w, R, R + d1), math.pi, 10)]
        outline = [(-(w / 2 + d0), spring - drop)] + inner + outer + [(-(w / 2 + d1), spring - drop)]
        f.prism(b, [(u0 + side * u, z) for u, z in outline], -0.05, t1, DRESSED, bevel=0.015)


def sill(f, b, u0, half, z, t_back=-0.6):
    f.profile(b, [(t_back, z - 0.24), (0.14, z - 0.24), (0.14, z - 0.08), (0.0, z), (t_back, z)],
              u0 - half, u0 + half, DRESSED)


def band(f, b, u0, w, spring, R, d0, d1, t0, t1, material=DRESSED):
    """A pointed arch's band between offsets d0 and d1, both halves."""
    c = R - w / 2
    for side in (-1, 1):
        inner = [(c + (R + d0) * math.cos(a), spring + (R + d0) * math.sin(a)) for a in linspace(math.pi, apex_angle(w, R, R + d0), 8)]
        outer = [(c + (R + d1) * math.cos(a), spring + (R + d1) * math.sin(a)) for a in linspace(apex_angle(w, R, R + d1), math.pi, 8)]
        f.prism(b, [(u0 + side * u, z) for u, z in inner + outer], t0, t1, material, bevel=0.01)


def tracery(f, b, u0, w, z, spring, R):
    """Two pointed lights under the window's arch, a mullion between them
    and a ring in the head: plate tracery in dressed stone."""
    bar = 0.12
    light = (w - bar) / 2
    for side in (-1, 1):
        band(f, b, u0 + side * (bar + light) / 2, light, spring, light, 0.0, 0.1, -0.46, -0.16)
    f.prism(b, [(u0 - bar / 2, z - 0.03), (u0 + bar / 2, z - 0.03), (u0 + bar / 2, spring + 0.35), (u0 - bar / 2, spring + 0.35)],
            -0.46, -0.16, DRESSED, bevel=0.01)
    top_light = apex(light, spring, light)
    head = apex(w, spring, R)
    zc = (top_light + head) / 2 + 0.02
    radius = max(0.08, min((head - top_light) / 2 - 0.08, half_width(w, spring, R, zc) - 0.1))
    n = 14
    for j in range(n):
        a0, a1 = 2 * math.pi * j / n, 2 * math.pi * (j + 1) / n
        inner = [(u0 + radius * math.cos(a), zc + radius * math.sin(a)) for a in linspace(a0, a1, 2)]
        outer = [(u0 + (radius + 0.08) * math.cos(a), zc + (radius + 0.08) * math.sin(a)) for a in linspace(a1, a0, 2)]
        f.prism(b, inner + outer, -0.46, -0.16, DRESSED, bevel=0)


def window(f, b, cut, u0, w, z, spring, R, d=0.28, mullion=False, hooded=True):
    """A glazed lancet: a recess cut in the wall, lined with dressed stone,
    a sloped sill, a hood mould and leaded glass."""
    f.prism(cut, shifted(arch_outline(w, z - 0.22, spring, R, d), u0), -0.7, 0.4, WALL, bevel=0)
    lining(f, b, u0, w, z - 0.03, spring, R, 0.0, d + 0.02, -0.6, 0.05)
    sill(f, b, u0, w / 2 + d + 0.12, z)
    if hooded:
        hood(f, b, u0, w, spring, R, d + 0.03, d + 0.16)
    f.prism(b, shifted(arch_outline(w, z - 0.03, spring, R, 0.02), u0), -0.34, -0.30, GLASS, bevel=0)
    if mullion:
        tracery(f, b, u0, w, z, spring, R)


def belfry(f, b, cut, u0, z, spring):
    """Twin louvred openings for the tower's bells, on a shared sill."""
    w, R, d = 0.7, 0.7, 0.2
    for side in (-1, 1):
        x = u0 + side * 0.6
        f.prism(cut, shifted(arch_outline(w, z - 0.22, spring, R, d), x), -0.7, 0.4, WALL, bevel=0)
        lining(f, b, x, w, z - 0.03, spring, R, 0.0, d + 0.02, -0.6, 0.05, long=0.0)
        # Louvres: boards sloping down and out, in the opening's width.
        for k in range(7):
            top = z + 0.12 + k * 0.24
            half = half_width(w, spring, R, top) + 0.02
            if half < 0.12:
                continue
            f.profile(b, [(-0.5, top), (-0.2, top - 0.2), (-0.2, top - 0.25), (-0.5, top - 0.05)],
                      x - half, x + half, DOOR, bevel=0)
    sill(f, b, u0, 1.4, z)


def oculus(f, b, cut, u0, zc, r, d=0.26, depth=0.7):
    """A round window: radial voussoirs, a stone cross and leaded glass."""
    circle = lambda radius, n=32: [(u0 + radius * math.cos(2 * math.pi * i / n), zc + radius * math.sin(2 * math.pi * i / n))
                                   for i in range(n)]
    f.prism(cut, circle(r + d), -depth, 0.4, WALL, bevel=0)
    k = max(8, round(2 * math.pi * r / 0.34))
    for j in range(k):
        a0, a1 = 2 * math.pi * j / k, 2 * math.pi * (j + 1) / k
        inner = [(u0 + r * math.cos(a), zc + r * math.sin(a)) for a in linspace(a0, a1, 3)]
        outer = [(u0 + (r + d + 0.02) * math.cos(a), zc + (r + d + 0.02) * math.sin(a)) for a in linspace(a1, a0, 3)]
        f.prism(b, inner + outer, -0.6, 0.05, DRESSED)
    f.prism(b, circle(r + 0.02), -0.34, -0.30, GLASS, bevel=0)
    f.prism(b, [(u0 - 0.06, zc - r - 0.02), (u0 + 0.06, zc - r - 0.02), (u0 + 0.06, zc + r + 0.02), (u0 - 0.06, zc + r + 0.02)],
            -0.46, -0.16, DRESSED, bevel=0.01)
    f.prism(b, [(u0 - r - 0.02, zc - 0.06), (u0 + r + 0.02, zc - 0.06), (u0 + r + 0.02, zc + 0.06), (u0 - r - 0.02, zc + 0.06)],
            -0.45, -0.17, DRESSED, bevel=0.01)


def portal(f, b, cut, u0, w, z, spring, R):
    """The gate: a pointed doorway in two receding orders under a hood,
    with ironbound oak leaves set deep in it."""
    f.prism(cut, shifted(arch_outline(w, z - 0.02, spring, R, 0.52), u0), -1.0, 0.4, WALL, bevel=0)
    lining(f, b, u0, w, z, spring, R, 0.0, 0.26, -0.95, -0.3, long=0.0)
    lining(f, b, u0, w, z, spring, R, 0.26, 0.54, -0.95, 0.05, long=0.12)
    hood(f, b, u0, w, spring, R, 0.55, 0.68, drop=0.45, t1=0.18)
    leaf = arch_outline(w, z, spring, R, 0.03, steps=16)
    for side in (-1, 1):
        half = [(u, h) for u, h in leaf if side * u > 0.006]
        if side < 0:
            half = half + [(-0.006, apex(w, spring, R, 0.03) - 0.01), (-0.006, z)]
        else:
            half = [(0.006, z), (0.006, apex(w, spring, R, 0.03) - 0.01)] + half
        f.prism(b, shifted(half, u0), -0.9, -0.8, DOOR, bevel=0.01)
        for strap in (z + 0.55, z + 1.6, spring - 0.05, spring + 0.9):
            reach = half_width(w, spring, R, strap + 0.05) - 0.06
            if reach < 0.2:
                continue
            lo, hi = sorted((u0 + side * 0.03, u0 + side * reach))
            f.prism(b, [(lo, strap - 0.05), (hi, strap - 0.05), (hi, strap + 0.05), (lo, strap + 0.05)], -0.81, -0.775, IRON, bevel=0.006)
            for k in range(int((hi - lo) / 0.16)):
                s = lo + 0.08 + k * 0.16
                f.prism(b, [(s - 0.022, strap - 0.022), (s + 0.022, strap - 0.022), (s + 0.022, strap + 0.022), (s - 0.022, strap + 0.022)],
                        -0.78, -0.755, IRON, bevel=0.008)
    for side in (-1, 1):
        lantern(f, b, u0 + side * 2.15, spring + 0.45)


def lantern(f, b, u, z):
    f.profile(b, [(-0.045, z + 0.3), (0.5, z + 0.3), (0.5, z + 0.36), (-0.045, z + 0.42)], u - 0.025, u + 0.025, IRON, bevel=0.005)
    f.profile(b, [(-0.05, z - 0.25), (0.06, z - 0.25), (0.06, z + 0.32), (-0.05, z + 0.32)], u - 0.05, u + 0.05, IRON, bevel=0.01)
    centre = f.at(u, z, 0.45)
    b.box(centre + Vector((-0.13, -0.13, -0.28)), centre + Vector((0.13, 0.13, -0.24)), IRON, bevel=0.01)
    b.box(centre + Vector((-0.11, -0.11, -0.24)), centre + Vector((0.11, 0.11, 0.06)), GLASS, bevel=0)
    for dx in (-0.11, 0.11):
        for dy in (-0.11, 0.11):
            b.box(centre + Vector((dx - 0.015, dy - 0.015, -0.245)), centre + Vector((dx + 0.015, dy + 0.015, 0.065)), IRON, bevel=0)
    b.solid([centre + Vector(p) for p in ((-0.15, -0.15, 0.06), (0.15, -0.15, 0.06), (0.15, 0.15, 0.06), (-0.15, 0.15, 0.06))],
            Vector((0, 0, 0.04)), IRON, bevel=0.008)
    pyramid(b, centre + Vector((0, 0, 0.1)), 0.14, 0.14, 0.2, IRON)


def pyramid(b, base, hx, hy, height, material):
    bm = b.bm
    b.count += 1
    corners = [bm.verts.new(base + Vector(p)) for p in ((-hx, -hy, 0), (hx, -hy, 0), (hx, hy, 0), (-hx, hy, 0))]
    top = bm.verts.new(base + Vector((0, 0, height)))
    faces = [bm.faces.new(corners[::-1])] + [bm.faces.new((corners[i], corners[(i + 1) % 4], top)) for i in range(4)]
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    b.tag(faces, material)


def buttress(f, b, u, width=0.8, stages=((0.85, 3.4), (0.62, 6.8), (0.45, None)), top_z=None):
    """A buttress stepping back in stages with sloped weatherings, its last
    stage rising to `top_z` (the hall's cornice top) under a pinnacle."""
    top_z = CORNICE + 0.32 if top_z is None else top_z
    section = [(-0.05, -0.1), (stages[0][0], -0.1)]
    for k, (depth, top) in enumerate(stages):
        if top is None:
            section += [(depth, top_z), (-0.05, top_z)]
            break
        section.append((depth, top))
        section.append((stages[k + 1][0], top + depth - stages[k + 1][0]))
    f.profile(b, section, u - width / 2, u + width / 2, WALL, bevel=0.015)
    pinnacle(b, f.at(u, top_z, 0.2), 0.25, 1.1, 1.3)
    # A dressed capstone on each weathering.
    for (depth, top), nxt in zip(stages[:-1], stages[1:]):
        rise = depth - nxt[0]
        f.profile(b, [(nxt[0] - 0.02, top + rise + 0.02), (depth + 0.05, top - 0.03), (depth + 0.05, top - 0.11), (nxt[0] - 0.02, top + rise - 0.08)],
                  u - width / 2 - 0.03, u + width / 2 + 0.03, DRESSED, bevel=0.012)


def pinnacle(b, base, half, shaft, spire):
    """A square stone pinnacle: moulded base, shaft, a gablet on each face,
    a spirelet and a gilt finial."""
    x, y, z = base
    b.box((x - half - 0.05, y - half - 0.05, z), (x + half + 0.05, y + half + 0.05, z + 0.16), DRESSED, bevel=0.015)
    top = z + 0.16 + shaft
    b.box((x - half, y - half, z + 0.16), (x + half, y + half, top), DRESSED, bevel=0.015)
    for k, n in enumerate((X, -X, Y, -Y)):
        across = Y if abs(n.x) > 0.5 else X
        centre = Vector((x, y, 0)) + n * (half - 0.03)
        # Each gablet's foot a little lower than the last: they cross at the
        # corners, and level feet would flicker there.
        foot = top - 0.08 - 0.004 * k
        points = [centre + across * (half + 0.03) + Z * foot, centre - across * (half + 0.03) + Z * foot,
                  centre + Z * (top + 0.36)]
        b.solid(points, n * 0.08, DRESSED, bevel=0.01)
    b.box((x - half - 0.04, y - half - 0.04, top), (x + half + 0.04, y + half + 0.04, top + 0.08), DRESSED, bevel=0.012)
    pyramid(b, Vector((x, y, top + 0.08)), half - 0.02, half - 0.02, spire, DRESSED)
    tip = top + 0.08 + spire
    b.box((x - 0.035, y - 0.035, tip - 0.1), (x + 0.035, y + 0.035, tip + 0.12), GILT, bevel=0)
    pyramid(b, Vector((x, y, tip + 0.12)), 0.06, 0.06, 0.16, GILT)


def corbels(f, b, u0, u1, top, spacing, out=0.16, height=0.35, width=0.22):
    n = max(1, int((u1 - u0) / spacing))
    gap = (u1 - u0) / n
    for k in range(n):
        u = u0 + gap * (k + 0.5)
        f.profile(b, [(-0.05, top - height), (0.05, top - height), (out, top - height * 0.4), (out, top), (-0.05, top)],
                  u - width / 2, u + width / 2, DRESSED, bevel=0.012)


def quoins(b, corner, n_a, n_b, z0, z1, course=0.42, long=0.85, short=0.45, proud=0.04):
    """Long-and-short corner stones. n_a and n_b are the two faces'
    outward normals (x, y)."""
    p = Vector((corner[0], corner[1], 0))
    na, nb = Vector((n_a[0], n_a[1], 0)), Vector((n_b[0], n_b[1], 0))
    n = max(1, round((z1 - z0) / course))
    h = (z1 - z0) / n
    for i in range(n):
        la, lb = (long, short) if i % 2 == 0 else (short, long)
        outer = p + (na + nb) * proud
        inner = p - nb * la - na * lb
        lo = Vector((min(outer.x, inner.x), min(outer.y, inner.y), z0 + i * h))
        hi = Vector((max(outer.x, inner.x), max(outer.y, inner.y), z0 + (i + 1) * h))
        b.box(lo, hi, DRESSED)


# --------------------------------------------------------------- the design

# Main block: 22 × 12 m, walls to 10.6 m, a 45° slate roof between coped
# gables. Gate tower: 7 × 6 m, standing 2 m proud of the front, to a
# machicolated, crenellated parapet and a slate spire. Front faces -y.
HALF_W, HALF_D, EAVES = 11.0, 6.0, 10.6
TOWER = (-3.5, 3.5, -8.0, -2.0)
TOWER_TOP = 19.0
PLINTH, STRING, CORNICE = 0.9, 5.9, 10.3
ROOF_OVER, ROOF_THICK = 6.5, 0.25
GABLE_IN = HALF_W - 0.7

FOOTPRINT = [(-HALF_W, -HALF_D), (TOWER[0], -HALF_D), (TOWER[0], TOWER[2]), (TOWER[1], TOWER[2]),
             (TOWER[1], -HALF_D), (HALF_W, -HALF_D), (HALF_W, HALF_D), (-HALF_W, HALF_D)]
TOWER_RING = [(TOWER[0], TOWER[2]), (TOWER[1], TOWER[2]), (TOWER[1], TOWER[3]), (TOWER[0], TOWER[3])]


def roof_top(y):
    """Height of the roof's upper surface above a line at y."""
    return EAVES + 0.1 + (ROOF_OVER - abs(y))


ROOF_SLOPE = 1 / math.sqrt(2)
LIP = 0.03


def slate_courses(b):
    """The roof's slates, one wedge a course on each slope: each lies on the
    roof and lifts its lower edge by a lip, so every course casts a shadow
    line. Courses break where the slate texture's do (its v runs up the
    slope from the line through the origin), so their joints agree."""
    for s in (-1, 1):
        up = Vector((0, -s * ROOF_SLOPE, ROOF_SLOPE))
        out = Vector((0, s * ROOF_SLOPE, ROOF_SLOPE))
        eaves = Vector((0, s * ROOF_OVER, roof_top(ROOF_OVER)))
        v_eaves, v_ridge = eaves.dot(up), Vector((0, 0, roof_top(0))).dot(up)
        breaks = [v_eaves] + [k * SLATE_COURSE for k in range(math.ceil(v_eaves / SLATE_COURSE + 1e-6), int(v_ridge / SLATE_COURSE) + 1)]
        breaks = [v for v in breaks if v < v_ridge - 0.05] + [v_ridge]
        for lo, hi in zip(breaks, breaks[1:]):
            a = eaves + up * (lo - v_eaves)
            c = eaves + up * (hi - v_eaves)
            section = [a, c, c + out * 0.004, a + out * LIP]
            b.solid([Vector((-GABLE_IN - 0.05, p.y, p.z)) for p in section], X * 2 * (GABLE_IN + 0.05), SLATE, bevel=0)


def black_stone_hall():
    """The pilot (ADR 0076): a Gothic hall with a gate tower. Returns the
    trims, the wall solids with their cutters, and the front (the gate
    tower's face, metres ahead of the origin)."""
    b = Builder()
    cut_main, cut_tower, cut_gables = Builder(500000), Builder(600000), Builder(700000)

    front = Facade((0, -HALF_D, 0), X, -Y)
    back = Facade((0, HALF_D, 0), -X, Y)
    left = Facade((-HALF_W, 0, 0), -Y, -X)
    right = Facade((HALF_W, 0, 0), Y, X)
    tower_front = Facade((0, TOWER[2], 0), X, -Y)
    tower_left = Facade((TOWER[0], -5.0, 0), -Y, -X)
    tower_right = Facade((TOWER[1], -5.0, 0), Y, X)
    tower_back = Facade((0, TOWER[3], 0), -X, Y)

    # Plinth, string course and eaves cornice round the whole footprint.
    b.ring(FOOTPRINT, [(-0.05, -0.1), (0.16, -0.1), (0.16, PLINTH - 0.18), (0.0, PLINTH), (-0.05, PLINTH)], DRESSED)
    b.ring(FOOTPRINT, [(-0.05, STRING - 0.16), (0.06, STRING - 0.16), (0.2, STRING - 0.04), (0.2, STRING + 0.06),
                       (0.14, STRING + 0.14), (-0.05, STRING + 0.14)], DRESSED)
    b.ring(FOOTPRINT, [(-0.05, CORNICE), (0.1, CORNICE), (0.13, CORNICE + 0.06), (0.3, CORNICE + 0.2),
                       (0.3, CORNICE + 0.32), (-0.05, CORNICE + 0.32)], DRESSED)
    b.ring(TOWER_RING, [(-0.05, 14.25), (0.06, 14.25), (0.2, 14.37), (0.2, 14.47), (0.14, 14.55), (-0.05, 14.55)], DRESSED)

    # Corners.
    for sx in (-1, 1):
        quoins(b, (sx * HALF_W, -HALF_D), (0, -1), (sx, 0), PLINTH - 0.04, CORNICE)
        quoins(b, (sx * HALF_W, HALF_D), (0, 1), (sx, 0), PLINTH - 0.04, CORNICE)
        tx = TOWER[1] if sx > 0 else TOWER[0]
        quoins(b, (tx, TOWER[2]), (0, -1), (sx, 0), PLINTH - 0.04, 17.9)
        quoins(b, (tx, TOWER[3]), (0, 1), (sx, 0), roof_top(TOWER[3]) - 0.4, 17.9)

    # Front: two bays a side of the tower, split by buttresses.
    ground = dict(w=1.1, z=1.7, spring=3.4, R=1.1)
    upper = dict(w=1.3, z=6.7, spring=7.8, R=1.56, mullion=True)
    for sx in (-1, 1):
        for u in (5.175, 9.0):
            window(front, b, cut_main, sx * u, **ground)
            window(front, b, cut_main, sx * u, **upper)
        buttress(front, b, sx * 7.25)
        corbels(front, b, *sorted((sx * 3.6, sx * 10.95)), CORNICE, 0.55)
    for u in (-9.0, -5.175, -1.75, 1.75, 5.175, 9.0):
        window(back, b, cut_main, u, **ground)
        window(back, b, cut_main, u, **upper)
    for u in (-7.25, -3.5, 3.5, 7.25):
        buttress(back, b, u)
    corbels(back, b, -10.95, 10.95, CORNICE, 0.55)
    for side in (left, right):
        for u in (-3.0, 3.0):
            window(side, b, cut_main, u, **ground)
            window(side, b, cut_main, u, **upper)
        buttress(side, b, 0.0)

    # Gate tower.
    portal(tower_front, b, cut_tower, 0.0, 2.0, PLINTH, 3.1, 2.0)
    window(tower_front, b, cut_tower, 0.0, 1.6, 6.7, 8.3, 1.6, d=0.3, mullion=True)
    # The roof climbs the tower's sides, so only its front has an oculus.
    oculus(tower_front, b, cut_tower, 0.0, 12.4, 0.62)
    for f in (tower_front, tower_left, tower_right):
        belfry(f, b, cut_tower, 0.0, 15.0, 16.2)
    # Machicolations, parapet and merlons.
    for f, length in ((tower_front, 7.0), (tower_back, 7.0), (tower_left, 6.0), (tower_right, 6.0)):
        corbels(f, b, -length / 2 + 0.1, length / 2 - 0.1, 18.5, 0.7, out=0.33, height=0.6, width=0.26)
    b.ring(TOWER_RING, [(-0.3, 18.5), (0.36, 18.5), (0.36, 18.72), (-0.3, 18.72)], DRESSED, closed=True)
    b.ring(TOWER_RING, [(-0.2, 18.7), (0.33, 18.7), (0.33, 19.8), (-0.2, 19.8)], WALL, closed=True)
    b.ring(TOWER_RING, [(-0.24, 19.78), (0.37, 19.78), (0.37, 19.9), (-0.24, 19.9)], DRESSED, closed=True)
    # The front and back merlons take the corners; the sides' stop against
    # them, so no two faces share a plane.
    for f, length, corners in ((tower_front, 7.0, True), (tower_back, 7.0, True), (tower_left, 6.0, False), (tower_right, 6.0, False)):
        reach = length / 2 + 0.33
        n = 5 if length > 6.5 else 4
        for k in range(n):
            u = -reach + 0.45 + (2 * reach - 0.9) * k / (n - 1)
            lo, hi = u - 0.45, u + 0.45
            cap_lo, cap_hi = lo - 0.03, hi + 0.03
            if k == 0:
                lo, cap_lo = (-reach, -reach - 0.03) if corners else (-length / 2 + 0.2, -length / 2 + 0.24)
            if k == n - 1:
                hi, cap_hi = (reach, reach + 0.03) if corners else (length / 2 - 0.2, length / 2 - 0.24)
            f.profile(b, [(-0.2, 19.9), (0.33, 19.9), (0.33, 20.7), (-0.2, 20.7)], lo, hi, WALL, bevel=0.015)
            f.profile(b, [(-0.24, 20.68), (0.37, 20.68), (0.37, 20.76), (0.065, 20.86), (-0.24, 20.76)], cap_lo, cap_hi,
                      DRESSED, bevel=0.012)
    # Spire inside the parapet.
    cx, cy = (TOWER[0] + TOWER[1]) / 2, (TOWER[2] + TOWER[3]) / 2
    pyramid(b, Vector((cx, cy, TOWER_TOP - 0.05)), 3.2, 2.7, 4.6, COPPER)
    spire_top = TOWER_TOP - 0.05 + 4.6
    b.box((cx - 0.05, cy - 0.05, spire_top - 0.4), (cx + 0.05, cy + 0.05, spire_top + 1.2), GILT, bevel=0)
    pyramid(b, Vector((cx, cy, spire_top + 0.1)), 0.14, 0.14, 0.0001, GILT)
    b.box((cx - 0.13, cy - 0.13, spire_top + 0.1), (cx + 0.13, cy + 0.13, spire_top + 0.32), GILT, bevel=0.06)
    b.box((cx - 0.4, cy - 0.035, spire_top + 0.85), (cx + 0.4, cy + 0.035, spire_top + 0.93), GILT, bevel=0)
    for sx in (-1, 1):
        for y in (TOWER[2], TOWER[3]):
            sy = -1 if y == TOWER[2] else 1
            corner = Vector(((TOWER[1] if sx > 0 else TOWER[0]) + sx * 0.065, y + sy * 0.065, 20.86))
            pinnacle(b, corner, 0.24, 0.9, 1.4)

    # Steps up to the gate.
    for i in range(5):
        top = PLINTH * (i + 1) / 5
        reach = TOWER[2] - 0.16 - 0.32 * (5 - i)
        back_y = TOWER[2] + 1.0 if i == 4 else TOWER[2] + 0.1
        # The top step stands a centimetre proud of the plinth it covers.
        top += 0.01 if i == 4 else 0.0
        half = 1.9 + 0.05 * (4 - i)
        b.box((-half, reach, -0.1), (half, back_y, top), DRESSED, bevel=0.015)

    # Roof, gables, ridge and chimneys.
    roof = [(-ROOF_OVER, EAVES - 0.15), (-ROOF_OVER, EAVES - 0.15 + ROOF_THICK), (0, roof_top(0)),
            (ROOF_OVER, EAVES - 0.15 + ROOF_THICK), (ROOF_OVER, EAVES - 0.15), (0, roof_top(0) - ROOF_THICK)]
    b.solid([Vector((-GABLE_IN - 0.1, y, z)) for y, z in roof], X * 2 * (GABLE_IN + 0.1), SLATE, bevel=0)
    slate_courses(b)
    gable_peak = roof_top(0) + 0.3
    gable_foot = roof_top(HALF_D) + 0.3
    gables = Builder(100000)
    for sx in (-1, 1):
        x0 = sx * GABLE_IN if sx > 0 else -HALF_W
        section = [Vector((x0, y, z)) for y, z in ((-HALF_D, EAVES), (HALF_D, EAVES), (HALF_D, gable_foot), (0, gable_peak), (-HALF_D, gable_foot))]
        gables.solid(section, X * 0.7, WALL, bevel=0)
        f = right if sx > 0 else left
        oculus(f, b, cut_gables, 0.0, 13.6, 0.85, depth=0.8)
        # Coping up each rake, kneelers at the foot and a finial at the peak.
        xin, xout = (GABLE_IN - 0.05, HALF_W + 0.06) if sx > 0 else (-HALF_W - 0.06, -GABLE_IN + 0.05)
        for sy in (-1, 1):
            foot_y = sy * (HALF_D - 0.55)
            run = abs(foot_y) - 0.35
            n = round(run / 0.7)
            for k in range(n):
                y0 = foot_y - sy * run * k / n
                y1 = foot_y - sy * run * (k + 1) / n
                z0, z1 = roof_top(y0) + 0.3, roof_top(y1) + 0.3
                section = [Vector((xin, y0, z0 - 0.06)), Vector((xin, y1, z1 - 0.06)), Vector((xin, y1, z1 + 0.2)), Vector((xin, y0, z0 + 0.2))]
                b.solid(section, X * (xout - xin), DRESSED, bevel=0.015)
            kx0, kx1 = xin - 0.03, xout + 0.03
            ky0, ky1 = sorted((sy * (HALF_D + 0.08), sy * (HALF_D - 0.7)))
            b.box((kx0, ky0, EAVES - 0.05), (kx1, ky1, roof_top(sy * (HALF_D - 0.55)) + 0.5), DRESSED)
        b.box((xin - 0.06, -0.45, gable_peak - 0.3), (xout + 0.06, 0.45, gable_peak + 0.45), DRESSED)
        b.box((xin + 0.05, -0.2, gable_peak + 0.45), (xout - 0.05, 0.2, gable_peak + 1.25), DRESSED)
        pyramid(b, Vector(((xin + xout) / 2, 0, gable_peak + 1.25)), (xout - xin) / 2 - 0.02, 0.24, 0.6, DRESSED)
    length = 2 * GABLE_IN + 0.1
    n = round(length / 0.62)
    for k in range(n):
        x0 = -GABLE_IN - 0.05 + length * k / n
        ridge = [Vector((x0, y, z)) for y, z in ((-0.26, roof_top(0.26) - 0.06), (0.26, roof_top(0.26) - 0.06), (0.0, roof_top(0) + 0.17))]
        b.solid(ridge, X * (length / n), DRESSED, bevel=0.012)
    for sx in (-1, 1):
        x, y = sx * 6.5, 3.0
        b.box((x - 0.5, y - 0.4, roof_top(y + 0.4) - 0.5), (x + 0.5, y + 0.4, 18.0), WALL, bevel=0.015)
        b.box((x - 0.58, y - 0.48, 18.0), (x + 0.58, y + 0.48, 18.16), DRESSED, bevel=0.012)
        b.box((x - 0.52, y - 0.42, 18.16), (x + 0.52, y + 0.42, 18.26), DRESSED, bevel=0.01)
        for dx in (-0.22, 0.22):
            b.box((x + dx - 0.1, y - 0.1, 18.26), (x + dx + 0.1, y + 0.1, 18.62), DRESSED, bevel=0.012)

    walls = Builder(200000)
    walls.box((-HALF_W, -HALF_D, -0.1), (HALF_W, HALF_D, EAVES), WALL, bevel=0)
    tower = Builder(300000)
    tower.box((TOWER[0], TOWER[2], -0.1), (TOWER[1], TOWER[3], TOWER_TOP), WALL, bevel=0)
    return b, [(walls, cut_main), (tower, cut_tower), (gables, cut_gables)], -TOWER[2]


# ------------------------------------------------------ the fieldstone cottage

# A long cottage, 14 × 7 m: fieldstone walls to 3.8 m under a 50° thatched
# roof with deep eaves, a ridge roll and a chimney inside each gable. The
# first building on the texture library (ADR 0077). Front faces -y.
C_W, C_D, C_EAVES = 7.0, 3.5, 3.8
C_PITCH = 50.0
C_TAN, C_COS = math.tan(math.radians(C_PITCH)), math.cos(math.radians(C_PITCH))
# Eaves overhang (horizontal), verge overhang past the gables, thatch
# thickness (square to the roof).
C_OVER, C_VERGE, C_THICK = 0.6, 0.45, 0.45
THATCH_COURSE = LIBRARY_SETS["thatch"]["metres"][1] / LIBRARY_SETS["thatch"]["courses"]
THATCH_LIP = 0.07


def c_under(y):
    """The thatch's underside above a line at y: it passes through the
    walls' top edges."""
    return C_EAVES + (C_D - abs(y)) * C_TAN


def c_top(y):
    return c_under(y) + C_THICK / C_COS


def rect(u0, z0, u1, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def rod(b, p0, p1, r, material):
    """A square-sectioned rod from p0 to p1."""
    axis = (p1 - p0).normalized()
    side = axis.cross(Z if abs(axis.z) < 0.9 else X).normalized()
    up = side.cross(axis)
    b.solid([p0 + (side * sx + up * sz) * r for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))], p1 - p0, material, bevel=0)


def octagon(b, centre, r, z0, z1, material, bevel=0.0):
    points = [Vector((centre[0] + r * math.cos(math.pi * (k + 0.5) / 4), centre[1] + r * math.sin(math.pi * (k + 0.5) / 4), z0))
              for k in range(8)]
    b.solid(points, Vector((0, 0, z1 - z0)), material, bevel=bevel)


def roof_courses(b, pitch, top, eave_y, x0, x1, course, lip, material, offset=0.0, rounded=False):
    """Courses of a roof material on both slopes of a ridge along x at y = 0,
    one wedge a course lying on the roof's upper surface (`top(y)`) and
    lifting its lower edge by `lip`, so each casts a shadow line. Breaks fall
    at v = k × course + offset, v measured up the slope from the origin, as
    `map_surfaces` measures the texture's, so the two agree. `rounded` gives
    each lower edge a soft nose (thatch) instead of a square step."""
    a = math.radians(pitch)
    for s in (-1, 1):
        up = Vector((0, -s * math.cos(a), math.sin(a)))
        out = Vector((0, s * math.sin(a), math.cos(a)))
        eaves = Vector((0, s * eave_y, top(eave_y)))
        v_eaves, v_ridge = eaves.dot(up), Vector((0, 0, top(0))).dot(up)
        first = math.ceil((v_eaves - offset) / course + 1e-6)
        last = math.floor((v_ridge - offset) / course)
        breaks = [v_eaves] + [offset + k * course for k in range(first, last + 1)]
        breaks = [v for v in breaks if v < v_ridge - 0.08] + [v_ridge]
        for lo, hi in zip(breaks, breaks[1:]):
            p, q = eaves + up * (lo - v_eaves), eaves + up * (hi - v_eaves)
            section = [p, q, q + out * 0.006, p + out * lip]
            if rounded:
                # The lower edge a quarter round, from the lip's height a lip
                # up the slope down to where the course meets the one below.
                centre = p + up * lip
                section = [q, q + out * 0.006] + [centre + up * (lip * math.cos(t)) + out * (lip * math.sin(t))
                                                  for t in linspace(math.pi / 2, math.pi, 6)]
            b.solid([Vector((x0, c.y, c.z)) for c in section], X * (x1 - x0), material, bevel=0)


def cottage_window(f, b, cut, u0, w, h, z, shutters=True, t_back=-0.5):
    """A leaded casement in a fieldstone wall: the recess, a dressed sill, an
    oak lintel, a frame with a cross, and plank shutters on iron straps."""
    f.prism(cut, rect(u0 - w / 2, z - 0.22, u0 + w / 2, z + h + 0.05), -0.4, 0.4, WALL, bevel=0)
    sill(f, b, u0, w / 2 + 0.12, z, t_back=t_back)
    f.prism(b, rect(u0 - w / 2 - 0.25, z + h, u0 + w / 2 + 0.25, z + h + 0.24), -0.45, 0.05, BEAM, bevel=0.015)
    f.prism(b, rect(u0 - w / 2, z, u0 + w / 2, z + h), -0.33, -0.30, GLASS, bevel=0)
    # The frame: posts and rails differ in depth by a few millimetres, so no
    # two fronts share a plane.
    for side in (-1, 1):
        edge = u0 + side * w / 2
        lo, hi = sorted((edge + side * 0.02, edge - side * 0.06))
        f.prism(b, rect(lo, z - 0.02, hi, z + h + 0.02), -0.36, -0.26, DOOR, bevel=0.006)
    for z0, z1 in ((z - 0.02, z + 0.06), (z + h - 0.06, z + h + 0.02)):
        f.prism(b, rect(u0 - w / 2 + 0.06, z0, u0 + w / 2 - 0.06, z1), -0.355, -0.265, DOOR, bevel=0.006)
    f.prism(b, rect(u0 - 0.03, z + 0.06, u0 + 0.03, z + h - 0.06), -0.35, -0.27, DOOR, bevel=0.005)
    f.prism(b, rect(u0 - w / 2 + 0.06, z + 0.55 * h - 0.03, u0 - 0.03, z + 0.55 * h + 0.03), -0.345, -0.275, DOOR, bevel=0.005)
    f.prism(b, rect(u0 + 0.03, z + 0.55 * h - 0.03, u0 + w / 2 - 0.06, z + 0.55 * h + 0.03), -0.345, -0.275, DOOR, bevel=0.005)
    if not shutters:
        return
    for side in (-1, 1):
        inner, outer = w / 2 + 0.06, w / 2 + 0.06 + w / 2 + 0.02
        lo, hi = sorted((u0 + side * inner, u0 + side * outer))
        f.prism(b, rect(lo, z + 0.02, hi, z + h - 0.02), -0.02, 0.05, DOOR, bevel=0.01)
        for strap in (z + 0.2, z + h - 0.2):
            a, c = sorted((u0 + side * (inner + 0.03), u0 + side * (outer - 0.08)))
            f.prism(b, rect(a, strap - 0.035, c, strap + 0.035), 0.045, 0.065, IRON, bevel=0.005)


def cottage_door(f, b, cut, u0, w=1.1, h=2.2):
    """A plank door deep in the wall under an oak lintel, on a stone
    threshold, with a step before it and iron straps and a ring."""
    f.prism(cut, rect(u0 - w / 2, -0.05, u0 + w / 2, h + 0.05), -0.55, 0.4, WALL, bevel=0)
    f.prism(b, rect(u0 - w / 2 - 0.3, h, u0 + w / 2 + 0.3, h + 0.28), -0.6, 0.06, BEAM, bevel=0.015)
    f.prism(b, rect(u0 - w / 2 - 0.02, -0.1, u0 + w / 2 + 0.02, 0.1), -0.58, 0.02, DRESSED, bevel=0.01)
    f.prism(b, rect(u0 - w / 2 - 0.3, -0.1, u0 + w / 2 + 0.3, 0.16), 0.0, 0.5, DRESSED, bevel=0.015)
    f.prism(b, rect(u0 - w / 2 - 0.02, 0.1, u0 + w / 2 + 0.02, h), -0.42, -0.36, DOOR, bevel=0.01)
    for strap in (0.45, 1.15, h - 0.4):
        f.prism(b, rect(u0 - w / 2 + 0.04, strap - 0.045, u0 + w / 2 - 0.14, strap + 0.045), -0.365, -0.345, IRON, bevel=0.005)
    f.prism(b, rect(u0 + w / 2 - 0.22, 1.0, u0 + w / 2 - 0.14, 1.12), -0.365, -0.3, IRON, bevel=0.008)


def fieldstone_cottage():
    """A thatched fieldstone cottage (ADR 0078). Returns the trims, the wall
    solids with their cutters, and the front (its front wall's face)."""
    b = Builder()
    cut_main, cut_gables = Builder(500000), Builder(700000)
    front = Facade((0, -C_D, 0), X, -Y)
    back = Facade((0, C_D, 0), -X, Y)
    left = Facade((-C_W, 0, 0), -Y, -X)
    right = Facade((C_W, 0, 0), Y, X)

    for sx in (-1, 1):
        for sy in (-1, 1):
            quoins(b, (sx * C_W, sy * C_D), (0, sy), (sx, 0), -0.05, C_EAVES - 0.02)

    ground = dict(w=0.9, h=1.1, z=0.9)
    for u in (-5.0, 1.0, 4.6):
        cottage_window(front, b, cut_main, u, **ground)
    cottage_door(front, b, cut_main, -2.2)
    lantern(front, b, -1.05, 1.95)
    # A bench by the door, between the shutters.
    front.prism(b, rect(2.1, 0.42, 3.45, 0.5), 0.12, 0.5, BEAM, bevel=0.012)
    for u in (2.25, 3.3):
        front.prism(b, rect(u - 0.05, -0.05, u + 0.05, 0.42), 0.16, 0.45, BEAM, bevel=0.008)
    for u in (-4.0, 0.0, 4.0):
        cottage_window(back, b, cut_main, u, **ground)
    cottage_window(left, b, cut_main, 0.0, **ground)
    cottage_window(right, b, cut_main, -1.6, **ground)
    for f in (left, right):
        cottage_window(f, b, cut_gables, 0.0, 0.6, 0.7, 4.35, shutters=False, t_back=-0.45)

    # The thatch: a slab from eaves to ridge, courses on it, a ridge roll.
    yo, xr = C_D + C_OVER, C_W + C_VERGE
    # Each eave ends in a rounded nose: a half round as thick as the thatch,
    # square to the slope, from the underside up over the end to the top.
    a = math.radians(C_PITCH)
    radius = C_THICK / 2
    nose = []
    for s in (1, -1):
        down = Vector((s * math.cos(a), -math.sin(a)))
        out = Vector((s * math.sin(a), math.cos(a)))
        foot = Vector((s * yo, c_under(yo)))
        centre = foot - down * radius + out * radius
        nose.append([centre + down * (radius * math.cos(t)) + out * (radius * math.sin(t))
                     for t in linspace(-math.pi / 2, math.pi / 2, 9)])
    right, left = nose
    slab = [Vector((0, c_under(0)))] + right + [Vector((0, c_top(0)))] + left[::-1]
    # Left's nose runs top to bottom when reversed; its underside point closes the loop.
    b.solid([Vector((-xr, p.x, p.y)) for p in slab], X * 2 * xr, SLATE, bevel=0)
    # The courses start where the nose meets the top, and stand 2 cm past
    # the slab's ends, so their ends don't share its plane.
    eave_top = abs(right[-1].x)
    roof_courses(b, C_PITCH, c_top, eave_top, -xr - 0.02, xr + 0.02, THATCH_COURSE, THATCH_LIP, SLATE, offset=0.03,
                 rounded=True)
    rh = c_top(0)
    # The roll's outline over one slope, eaves side first; mirrored for the other.
    half = [(0.82, c_top(0.82)), (0.74, c_top(0.82) + 0.24), (0.5, rh + 0.3), (0.24, rh + 0.42), (0.0, rh + 0.46)]
    roll = [(-0.82, c_top(0.82)), (0, rh)] + half[:-1] + [half[-1]] + [(-y, z) for y, z in reversed(half[1:-1])]
    b.solid([Vector((-xr - 0.05, y, z)) for y, z in roll], X * (2 * xr + 0.1), SLATE, bevel=0)
    a = math.radians(C_PITCH)
    for s in (-1, 1):
        down = Vector((0, s * math.cos(a), -math.sin(a)))
        out = Vector((0, s * math.sin(a), math.cos(a)))
        # Scalloped points along the roll's lower edge.
        n = round(2 * xr / 0.4)
        for k in range(n):
            x = -xr + (k + 0.5) * 2 * xr / n
            base = Vector((x, s * 0.72, c_top(0.72)))
            tri = [base - X * 0.19, base + X * 0.19, base + down * 0.42]
            b.solid(tri, out * 0.16, SLATE, bevel=0)
        # Hazel liggers along the roll's side, criss-cross spars between.
        p8, p7 = Vector((0, s * half[1][0], half[1][1])), Vector((0, s * half[2][0], half[2][1]))
        face_out = (p7 - p8).cross(X).normalized()
        if face_out.dot(Vector((0, s, 1))) < 0:
            face_out = -face_out
        at = lambda frac, x, lift=0.02: Vector((x, 0, 0)) + p8 + (p7 - p8) * frac + face_out * lift
        for frac in (0.15, 0.85):
            rod(b, at(frac, -xr + 0.1), at(frac, xr - 0.1), 0.022, DOOR)
        m = round((2 * xr - 0.4) / 0.6)
        for k in range(m):
            x0 = -xr + 0.2 + k * (2 * xr - 0.4) / m
            x1 = x0 + (2 * xr - 0.4) / m
            rod(b, at(0.15, x0, 0.012), at(0.85, (x0 + x1) / 2, 0.012), 0.014, DOOR)
            rod(b, at(0.85, (x0 + x1) / 2, 0.012), at(0.15, x1, 0.012), 0.014, DOOR)

    # Chimneys inside the gables, through the ridge.
    top = rh + 1.35
    for sx in (-1, 1):
        x = sx * (C_W - 1.0)
        b.box((x - 0.5, -0.45, C_EAVES), (x + 0.5, 0.45, top), WALL, bevel=0.015)
        b.box((x - 0.6, -0.55, top), (x + 0.6, 0.55, top + 0.14), DRESSED, bevel=0.012)
        b.box((x - 0.54, -0.49, top + 0.14), (x + 0.54, 0.49, top + 0.22), DRESSED, bevel=0.01)
        for dx in (-0.22, 0.22):
            octagon(b, (x + dx, 0.0), 0.13, top + 0.22, top + 0.62, DRESSED, bevel=0.01)
            octagon(b, (x + dx, 0.0), 0.16, top + 0.62, top + 0.7, DRESSED, bevel=0.008)

    walls = Builder(200000)
    walls.box((-C_W, -C_D, -0.1), (C_W, C_D, C_EAVES), WALL, bevel=0)
    gables = Builder(100000)
    for sx in (-1, 1):
        x0 = C_W - 0.6 if sx > 0 else -C_W
        gables.solid([Vector((x0, y, z)) for y, z in ((-C_D, C_EAVES), (C_D, C_EAVES), (0, c_under(0)))], X * 0.6, WALL, bevel=0)
    return b, [(walls, cut_main), (gables, cut_gables)], C_D


# Weathering decals (`place_decals`): moss and ferns at the foot, lichen,
# cracks and spalls up the walls, stains under the sills, soot under the
# chimney caps, mud splashed at the base, leaves.
COTTAGE_DECALS = [
    {"pieces": ["moss-a", "moss-b", "moss-c"], "count": 10, "where": "foot"},
    {"pieces": ["moss-a", "moss-c"], "count": 3, "where": "wall", "z": (2.6, 3.4)},
    {"pieces": ["lichen"], "count": 6, "where": "wall", "z": (0.8, 3.4)},
    {"pieces": ["cracks-a", "cracks-b"], "count": 4, "where": "wall", "z": (1.2, 3.2)},
    {"pieces": ["spall", "chips"], "count": 5, "where": "wall", "z": (0.6, 3.2)},
    {"pieces": ["fern"], "count": 4, "where": "base"},
    {"pieces": ["leaves"], "count": 2, "where": "ground"},
    {"pieces": ["stain-dark", "stain-pale"], "count": 6, "where": "under", "z": (0.0, 3.0)},
    {"pieces": ["soot"], "count": 4, "where": "under", "z": (4.0, 20.0)},
    {"pieces": ["mud"], "count": 8, "where": "base"},
]

# Each building: its design function and palette. A new building is a new
# design function (reuse the parts above) and an entry in BUILDINGS.
#
# The first two stood in the old hub (ADR 0076, 0078). They stay as the
# reference for their styles, built only when asked for by name.
REFERENCES = {
    # `trims`: bands of dressed stone wearing a strip of the trim sheet.
    "black-stone-hall": {"design": black_stone_hall, "palette": "black",
                         "trims": [{"strip": "rope", "z": (STRING - 0.04, STRING + 0.06)},
                                   {"strip": "dentils", "z": (CORNICE + 0.2, CORNICE + 0.32)},
                                   {"strip": "rope", "z": (14.37, 14.47)}]},
    # Library sets by role (`sets`), and the roof's pitch for texture snapping.
    "fieldstone-cottage": {"design": fieldstone_cottage, "palette": "cottage",
                           "sets": {"wall": {"set": "fieldstone", "saturation": 0.45}, "dressed": "dressed-stone", "slate": "thatch",
                                    "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear"},
                           "roof": {"pitch": C_PITCH, "snap": 0.3, "shuffle": True, "wrap": True},
                           "grime": True,
                           "trims": [{"strip": "string-course", "z": (c_top(0) + 1.35, c_top(0) + 1.49)}],
                           "decals": COTTAGE_DECALS},
}

# The hub's own (ADR 0195) live in their own files, run into this namespace so
# they use the parts above: the minster and what is built of its stone, then
# the ground, the crag, the fountain and the dressing.
BUILDINGS = {}
for _path in [Path(__file__).parent / "minster_designs.py", Path(__file__).parent / "close_designs.py"]:
    exec(compile(_path.read_text(), str(_path), "exec"))
BUILDINGS.update(MINSTER_BUILDINGS)


def assemble(model_id, materials, trims, solids):
    """One mesh from the trims and the wall solids, each wall solid with its
    cutter's recesses taken out (exact booleans), n-gons triangulated."""
    trims = trims.to_object("trims", materials)
    for k, (solid, cutter) in enumerate(solids):
        target = solid.to_object(f"solid-{k}", materials)
        if cutter is None:
            continue
        cutter = cutter.to_object(f"solid-{k}-cut", materials)
        modifier = target.modifiers.new("cut", "BOOLEAN")
        modifier.operation = "DIFFERENCE"
        modifier.solver = "EXACT"
        # Cutters that overlap each other would otherwise empty the wall.
        modifier.use_self = True
        modifier.object = cutter
        bpy.context.view_layer.objects.active = target
        before = len(target.data.polygons)
        bpy.ops.object.modifier_apply(modifier="cut")
        bpy.data.objects.remove(cutter)
        if len(target.data.polygons) < before:
            raise RuntimeError(f"{model_id}: cutting wall solid {k} lost faces; check its cutters")
    for obj in bpy.context.scene.objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = trims
    bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = obj.data.name = model_id
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.to_mesh(obj.data)
    bm.free()
    return obj


# ------------------------------------------------------- surfaces and bake

SLID = ("church-wall", "church-wall-cut")


def slide_rows(obj, rows):
    """Cuts upright walls where the minster's stone repeats, in a joint, so
    `map_surfaces` can slide each repeat along: its blocks' ends stand over
    one another every quarter of the picture, and would draw a grid."""
    high = rows[WALL][3][1]
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    upright = lambda f: f.material_index == WALL and abs(f.normal.z) < 0.02
    heights = [v.co.z for f in bm.faces if upright(f) for v in f.verts]
    if heights:
        for k in range(math.ceil(min(heights) / high), math.floor(max(heights) / high) + 1):
            z = k * high
            faces = [f for f in bm.faces if upright(f) and min(v.co.z for v in f.verts) < z - 1e-4 and max(v.co.z for v in f.verts) > z + 1e-4]
            geometry = list(dict.fromkeys([*faces, *(e for f in faces for e in f.edges), *(v for f in faces for v in f.verts)]))
            if faces:
                bmesh.ops.bisect_plane(bm, geom=geometry, plane_co=(0, 0, z), plane_no=(0, 0, 1), dist=1e-5)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.to_mesh(obj.data)
    bm.free()


def slid(normal, centre, high):
    """How far along a wall's stone is moved, and whether it is mirrored:
    another way for every face and every repeat up it."""
    row = math.floor(centre.z / high) if abs(normal.z) < 0.02 else 0
    face = (round(normal.x * 8), round(normal.y * 8), round(normal.z * 8), round(centre.dot(normal) * 4), row)
    draw = random.Random(repr(face))
    return draw.random(), draw.random() < 0.5


def map_surfaces(obj, rows, pitch=45.0, snap=0.12, shuffle=False, wrap=False, wear=None, medallion=None, soot=None):
    """UV0: each face's texture set projected flat onto it in world metres,
    upright on walls and running up the slopes of roofs; a dressed stone's
    is offset by its block number, so neighbours differ. COLOR_0: a shade
    a stone. `shuffle` slides each roof course's texture along the ridge by
    its own amount (thatch), so a feature doesn't line up course to course;
    v stays put, so the courses still meet the geometry's. `wrap` maps
    every roof face running along the ridge (rounded eaves, course noses,
    soffits, the ridge roll) with its slope's axes, so the straw runs on
    unbroken over curves instead of each facet taking its own strip. `wear`
    (x, y) -> shade darkens and lightens a floor from place to place, its
    stones varying more. The minster's glass is fitted pane by pane.
    `medallion` (material, x, y, radius): a floor's one picture. `soot`
    (point) -> shade blackens every material."""
    mesh = obj.data
    uv = mesh.uv_layers.new(name="UVMap")
    colours = mesh.color_attributes.new("Col", "BYTE_COLOR", "CORNER")
    mesh.color_attributes.active_color = colours
    blocks = mesh.attributes["block"].data
    rng = random.Random(11)
    offsets, shades = {}, {}
    # Drawn by block number, not as faces come (wall cuts order them
    # differently each run), so a building comes out the same every build.
    for block in sorted({b.value for b in blocks}):
        offsets[block] = (rng.random(), rng.random())
        shades[block] = rng.uniform(0.86, 1.06)
    tiles = [row[3] for row in rows]
    panes = pane_frames(mesh, blocks) if rows[GLASS][7] == "minster-glass" else {}
    # The roof planes' normals are (0, ±sin, cos) of the pitch.
    across, rise = math.sin(math.radians(pitch)), math.cos(math.radians(pitch))
    vertices = mesh.vertices
    loops = mesh.loops
    for poly in mesh.polygons:
        n = poly.normal
        material = poly.material_index
        if material == SLATE and abs(n.x) < 0.2 and abs(abs(n.y) - across) < snap and abs(n.z - rise) < snap:
            # A roof course's tilted top maps as the roof's plane does, so
            # the texture's courses meet the geometry's.
            n = Vector((0, math.copysign(across, n.y), rise))
        if wrap and material == SLATE and abs(n.x) < 0.2:
            side = 1.0 if poly.center.y >= 0 else -1.0
            u_axis, v_axis = -side * X, Vector((0, -side * rise, across))
        else:
            u_axis = X if abs(n.x) < 0.7 else Y
            v_axis = n.cross(u_axis).normalized()
            if v_axis.z < -1e-4 or (abs(v_axis.z) <= 1e-4 and v_axis.y + v_axis.x < 0):
                v_axis = -v_axis
            u_axis = v_axis.cross(n)
        block = blocks[poly.index].value
        offset = offsets[block] if material in (DRESSED, DOOR, BEAM, FIRE) and block else (0.0, 0.0)
        if shuffle and material == SLATE and block:
            offset = (offsets[block][0], 0.0)
        shade = shades[block] if material == DRESSED and block else 1.0
        if wear and material in (DRESSED, PLASTER):
            shade = 0.8 + (shades[block] - 0.96) * 2.0
        tile = tiles[material]
        along, mirrored = slid(n, poly.center, tile[1]) if material == WALL and rows[WALL][7] in SLID else (0.0, False)
        for li in poly.loop_indices:
            co = vertices[loops[li].vertex_index].co
            uv.data[li].uv = (co.dot(u_axis) / tile[0] + offset[0], co.dot(v_axis) / tile[1] + offset[1])
            if along:
                u, v = uv.data[li].uv
                uv.data[li].uv = ((-u if mirrored else u) + along, v)
            if medallion and material == medallion[0]:
                uv.data[li].uv = [0.5 + (c - m) / (2 * medallion[3]) for c, m in zip(co, medallion[1:3])]
            if material == GLASS and block in panes:
                uv.data[li].uv = pane_uv(co, *panes[block])
            tone = min(1.0, shade * wear(co.x, co.y)) if wear and material in (DRESSED, PLASTER, CLOTH, FLOOR, COPPER) else shade
            if soot:
                tone *= soot(co)
            colours.data[li].color = (tone, tone, tone, 1.0)


def pane_frames(mesh, blocks):
    """Where each pane of the minster's glass lies: its lower left corner,
    the way across it, its width and height, and which picture it wears."""
    points, normals, areas = {}, {}, {}
    for poly in mesh.polygons:
        if poly.material_index == GLASS:
            block = blocks[poly.index].value
            points.setdefault(block, set()).update(poly.vertices)
            areas[block] = areas.get(block, 0.0) + (poly.area if abs(poly.normal.z) < 0.5 else 0.0)
            if block not in normals or poly.area > normals[block][0]:
                normals[block] = (poly.area, poly.normal.copy())
    frames = {}
    for block, (_, normal) in normals.items():
        if abs(normal.z) > 0.5:
            continue
        across = Z.cross(normal).normalized()
        at = [mesh.vertices[v].co for v in points[block]]
        u = [p.dot(across) for p in at]
        z = [p.z for p in at]
        width, height = max(u) - min(u), max(z) - min(z)
        if width < 0.36 and height < 1.0:
            picture = "lamp"
        elif width > 3 and height > 1.5 * width:
            picture = "great"
        elif height < 1.2 * width:
            picture = "rose" if width > 3 else "little"
        else:
            picture = f"tall-{1 + random.Random(repr((round(min(u), 1), round(min(z), 1), round(normal.x), round(normal.y)))).randrange(3)}"
        # A pane cut square stands behind an arch of stone: it wears the
        # picture below its own arch.
        square = 2 * width * height < areas[block] * 1.12
        frames[block] = (across, min(u), min(z), width, height, picture, square)
    return frames


def pane_uv(co, across, u0, z0, width, height, picture, square):
    """The set's picture over the whole pane. A tall one is never pulled out
    of shape: a lower pane shows the upper part of it, a higher one starts
    again below. The great one lies on its side in the sheet."""
    u, z = (co.dot(across) - u0) / width, (co.z - z0) / height
    x0, y0, x1, y1 = LIBRARY_SETS["minster-glass"]["panes"][picture]
    if picture == "great":
        return x0 + (x1 - x0) * z, 1.0 - (y0 + (y1 - y0) * u)
    if picture.startswith("tall"):
        if square:
            y0 += 0.17 * (y1 - y0)
        shape = height / width / ((y1 - y0) / (x1 - x0))
        if shape < 1:
            y1 = y0 + shape * (y1 - y0)
        elif shape > 1.4:
            times = round(shape)
            z = 1.0 if z > 0.9999 else z * times % 1.0
    return x0 + (x1 - x0) * u, 1.0 - (y1 - (y1 - y0) * z)


def apply_trims(obj, rows, bands):
    """Carved strips from the trim sheet on bands of dressed stone: every
    upright `DRESSED` face lying within a band's heights (`z`: bottom, top)
    becomes `TRIM`, mapped to the band's `strip` (a name in the sheet's
    `strips`, top to bottom), the strip's height over the band's and its
    length along the face, keeping the texels square. Returns the faces
    changed a band."""
    sheet = LIBRARY_SETS[rows[TRIM][7]]
    strips = sheet["strips"]
    share = 1.0 / len(strips)
    # A texel and a half inside each strip, so filtering doesn't reach the next.
    inset = 1.5 / sheet["size"][1]
    mesh = obj.data
    uv = mesh.uv_layers["UVMap"]
    vertices, loops = mesh.vertices, mesh.loops
    changed = []
    for band in bands:
        z0, z1 = band["z"]
        k = strips.index(band["strip"])
        v_bottom = 1.0 - (k + 1) * share + inset
        v_span = share - 2 * inset
        repeat = (z1 - z0) / share * (sheet["size"][0] / sheet["size"][1])
        count = 0
        for poly in mesh.polygons:
            if poly.material_index != DRESSED or abs(poly.normal.z) > 0.05:
                continue
            heights = [vertices[v].co.z for v in poly.vertices]
            if min(heights) < z0 - 0.005 or max(heights) > z1 + 0.005:
                continue
            along = Z.cross(poly.normal).normalized()
            poly.material_index = TRIM
            # Round a drum the band runs on from facet to facet, a whole
            # number of times.
            turn = band.get("drum")
            if turn:
                times = max(1, round(2 * math.pi * turn / repeat))
                middle = math.atan2(poly.center.y, poly.center.x)
            for li in poly.loop_indices:
                co = vertices[loops[li].vertex_index].co
                if turn:
                    angle = math.atan2(co.y, co.x)
                    angle += 2 * math.pi * round((middle - angle) / (2 * math.pi))
                    u = angle / (2 * math.pi) * times
                else:
                    u = co.dot(along) / repeat
                uv.data[li].uv = (u, v_bottom + (co.z - z0) / (z1 - z0) * v_span)
            count += 1
        changed.append(count)
    return changed


DECAL_LIFT = 0.015


def place_decals(obj, plan, seed=3, rooms=()):
    """Where each decal goes, by the building's plan (`decals`: a list of
    {"pieces", "count", "where", optional "z": [lo, hi] for the centre and
    "below": the materials an `under` decal hangs from}). `where`:

    - `wall`: anywhere on an upright wall face;
    - `foot`: on a wall, its bottom edge within 30 cm of the ground;
    - `base`: on a wall, standing on the ground;
    - `under`: on a wall, its top edge just below what overhangs (a sill,
      lintel or cap; a ray straight up finds it);
    - `ground`: flat on the ground beside a wall, under nothing.

    A wall decal must lie wholly on one flat stretch of `WALL`: rays from its
    corners and centre must meet the wall at its own depth, so none crosses
    an opening, quoin or corner. Cut-out pieces don't overlap one another.
    `rooms`: the building's interior rectangles (x0, y0, x1, y1): walls
    facing into them take no decal, since moss, mud and weather belong
    outside.
    Returns (cut-out, soft) placements: (piece, centre, normal, right, up,
    width, height)."""
    entry = LIBRARY_SETS["decals"]
    pieces = entry["pieces"]
    mesh = obj.data
    tree = BVHTree.FromObject(obj, bpy.context.evaluated_depsgraph_get())
    material_of = [poly.material_index for poly in mesh.polygons]
    def indoors(point):
        return any(x0 <= point.x <= x1 and y0 <= point.y <= y1 for x0, y0, x1, y1 in rooms)

    faces = [poly for poly in mesh.polygons
             if poly.material_index == WALL and abs(poly.normal.z) < 0.05 and poly.area > 0.05
             and not indoors(poly.center + poly.normal * 0.3)]
    # In a fixed order (the mesh's varies run to run), so decals land in the
    # same places every build.
    faces.sort(key=lambda poly: (tuple(round(c, 4) for c in poly.center), tuple(round(c, 3) for c in poly.normal)))
    areas = [poly.area for poly in faces]
    rng = random.Random(seed)
    lowest = min(v.co.z for v in mesh.vertices)

    def on_wall(point, normal):
        hit, hit_normal, index, distance = tree.ray_cast(point + normal * 0.12, -normal, 0.2)
        return (hit is not None and material_of[index] == WALL and abs(distance - 0.12) < 0.005
                and hit_normal.dot(normal) > 0.99)

    def random_point(poly):
        corners = [mesh.vertices[v].co for v in poly.vertices]
        a, b, c = corners[0], *rng.choice(list(zip(corners[1:-1], corners[2:])))
        r1, r2 = rng.random(), rng.random()
        if r1 + r2 > 1:
            r1, r2 = 1 - r1, 1 - r2
        return a + (b - a) * r1 + (c - a) * r2

    cutouts, soft, taken = [], [], []
    for rule in plan:
        where = rule["where"]
        below = rule.get("below", [DRESSED, BEAM])
        placed = 0
        for _ in range(rule["count"] * 400):
            if placed == rule["count"]:
                break
            name = rng.choice(rule["pieces"])
            piece = pieces[name]
            x0, y0, x1, y1 = piece["rect"]
            width = piece["width"] * rng.uniform(0.85, 1.15)
            height = width * (y1 - y0) / (x1 - x0)
            poly = rng.choices(faces, areas)[0]
            normal = poly.normal.copy()
            point = random_point(poly)
            right = Z.cross(normal).normalized()
            up = Z.copy()
            if where == "ground":
                centre = point + normal * rng.uniform(0.15, 0.5)
                centre.z = 0.02
                spin = rng.uniform(0, 2 * math.pi)
                right = Vector((math.cos(spin), math.sin(spin), 0))
                up, normal = Z.cross(right), Z.copy()
                corners = [centre + right * sx * width / 2 + up * sy * height / 2 for sx in (-1, 1) for sy in (-1, 1)]
                if any(tree.ray_cast(c + Z * 0.01, Z, 1.2)[0] is not None for c in corners + [centre]):
                    continue
                if any(tree.ray_cast(c + Z * 0.6, -Z, 0.65)[0] is not None for c in corners):
                    continue
            else:
                if where == "foot":
                    point.z = rng.uniform(-0.05, 0.3) + height / 2
                elif where == "base":
                    point.z = height / 2 - 0.03
                elif where == "under":
                    hit, _, index, _ = tree.ray_cast(point + normal * 0.05, Z, 3.0)
                    if hit is None or material_of[index] not in below:
                        continue
                    point.z = hit.z - 0.03 - height / 2
                lo, hi = rule.get("z", (None, None))
                if (lo is not None and point.z < lo) or (hi is not None and point.z > hi):
                    continue
                if not (piece["soft"] or name == "fern" or where == "under"):
                    spin = math.radians(rng.uniform(-25, 25))
                    right, up = right * math.cos(spin) + up * math.sin(spin), up * math.cos(spin) - right * math.sin(spin)
                centre = point
                corners = [centre + right * sx * width / 2 + up * sy * height / 2 for sx in (-1, 1) for sy in (-1, 1)]
                # Anything below the walls' foot is underground: only check the rest.
                checked = [c for c in corners + [centre] if c.z > lowest + 0.12]
                if not all(on_wall(c, normal) for c in checked):
                    continue
            radius = 0.45 * max(width, height)
            if not piece["soft"]:
                if any((centre - c).length < radius + r for c, r in taken):
                    continue
                taken.append((centre, radius))
            (soft if piece["soft"] else cutouts).append((name, centre, normal, right, up, width, height))
            placed += 1
    return cutouts, soft


def decal_layer(obj, model_id, cutouts, sheet="decals", lift=DECAL_LIFT, drape=None):
    """The cut-out decals: a quad each, 1.5 cm off its wall (over the
    weathering layer) or the ground, on the decal sheet (glTF alpha mask; a
    sheet of soft pieces blends instead). `drape` (x, y) -> height lays them
    over uneven ground, a large one on a net."""
    entry = LIBRARY_SETS[sheet]
    w, h = entry["size"]
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    bm.loops.layers.uv.new("AO")
    for name, centre, normal, right, up, width, height in cutouts:
        x0, y0, x1, y1 = entry["pieces"][name]["rect"]
        lifted = centre + normal * lift
        n = max(1, math.ceil(max(width, height) / 0.4)) if drape else 1
        net = {}
        for i in range(n + 1):
            for j in range(n + 1):
                p = lifted + right * (i / n - 0.5) * width + up * (j / n - 0.5) * height
                net[i, j] = bm.verts.new(p + Z * drape(p.x, p.y) if drape else p)
        for i in range(n):
            for j in range(n):
                cell = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                face = bm.faces.new([net[c] for c in cell])
                for loop, (a, b) in zip(face.loops, cell):
                    loop[uv_layer].uv = ((x0 + (x1 - x0) * a / n) / w, 1.0 - (y1 - (y1 - y0) * b / n) / h)
                face.normal_update()
                if face.normal.dot(normal) < 0:
                    face.normal_flip()
    picture_layer(obj, model_id, bm, sheet, any(entry["pieces"][c[0]]["soft"] for c in cutouts))


# Banners of the design being built: (piece of the banner sheet, its top
# left corner, the way across, the wall's normal, width).
HANGINGS = []


def hanging_layer(obj, model_id, sheet="close-banners"):
    """The banners: each a cloth hung from its rod, bellied and rippled a
    little, its frayed edge and holes cut out, seen from both sides."""
    entry = LIBRARY_SETS[sheet]
    w, h = entry["size"]
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    bm.loops.layers.uv.new("AO")
    nu, nv = 8, 12
    for which, (piece, corner, right, normal, width) in enumerate(HANGINGS):
        x0, y0, x1, y1 = entry["pieces"][piece]["rect"]
        length = width * (y1 - y0) / (x1 - x0)
        grid = {}
        for i in range(nu + 1):
            for j in range(nv + 1):
                u, v = i / nu, j / nv
                out = 0.05 * math.sin(math.pi * v * 0.9) + 0.028 * v * math.sin(u * 9.0 + which * 1.7 + v * 1.3) + 0.012 * math.sin(u * 17 + which) * v
                grid[i, j] = bm.verts.new(corner + right * width * u - Z * length * v + normal * out)
        for i in range(nu):
            for j in range(nv):
                cell = [(i, j + 1), (i + 1, j + 1), (i + 1, j), (i, j)]
                face = bm.faces.new([grid[c] for c in cell])
                face.smooth = True
                for loop, (a, b) in zip(face.loops, cell):
                    loop[uv_layer].uv = ((x0 + (x1 - x0) * a / nu) / w, 1.0 - (y0 + (y1 - y0) * b / nv) / h)
                face.normal_update()
                if face.normal.dot(normal) < 0:
                    face.normal_flip()
    picture_layer(obj, model_id, bm, sheet, False)


def picture_layer(obj, model_id, bm, sheet, soft):
    """Joins `bm`, mapped to a cut-out sheet, to the model."""
    entry = LIBRARY_SETS[sheet]
    # The library's own sheet keeps the name its models know.
    label = "decal" if sheet == "decals" else sheet
    mesh = bpy.data.meshes.new(f"{model_id}-{label}")
    bm.to_mesh(mesh)
    bm.free()
    shade = mesh.color_attributes.new("Col", "BYTE_COLOR", "CORNER")
    for item in shade.data:
        item.color = (1.0, 1.0, 1.0, 1.0)
    image = bpy.data.images.load(str(read(LIBRARY / entry["colour"])), check_existing=False)
    image.name = f"{model_id}-{label}"
    image.pack()
    material = bpy.data.materials.new(f"{model_id}-{label}")
    if material.node_tree is None:
        material.use_nodes = True
    tree = material.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    texture = tree.nodes.new("ShaderNodeTexImage")
    texture.image = image
    tree.links.new(texture.outputs["Color"], bsdf.inputs["Base Color"])
    if soft:
        tree.links.new(texture.outputs["Alpha"], bsdf.inputs["Alpha"])
        material.surface_render_method = "BLENDED"
    else:
        # Round: the exporter's alpha mask (cut off at 0.5).
        clip = tree.nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        tree.links.new(texture.outputs["Alpha"], clip.inputs[0])
        tree.links.new(clip.outputs[0], bsdf.inputs["Alpha"])
        material.surface_render_method = "DITHERED"
    bsdf.inputs["Roughness"].default_value = entry["roughness"]
    # How much it mirrors: 0.5 is the usual (glTF's specular factor 1).
    bsdf.inputs["Specular IOR Level"].default_value = entry.get("specular", 0.5)
    mesh.materials.append(material)
    overlay = bpy.data.objects.new(f"{model_id}-{label}", mesh)
    bpy.context.scene.collection.objects.link(overlay)
    for other in bpy.context.scene.objects:
        other.select_set(other in (obj, overlay))
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.join()


def soft_decals(points, normals, valid, soft, reduce=4):
    """The soft decals (stains, soot, rust, mud) on the weathering layer's
    texels: (colour, alpha) arrays to lay over the grime. The sheet is
    averaged down `reduce` times first, near the layer's own density."""
    entry = LIBRARY_SETS["decals"]
    sheet = load_pixels(LIBRARY / entry["colour"])
    h, w = sheet.shape[:2]
    sheet = sheet.reshape(h // reduce, reduce, w // reduce, reduce, 4).mean(axis=(1, 3))
    colour = np.zeros(points.shape[:2] + (3,), dtype=np.float32)
    alpha = np.zeros(points.shape[:2], dtype=np.float32)
    for name, centre, normal, right, up, width, height in soft:
        x0, y0, x1, y1 = (v / reduce for v in entry["pieces"][name]["rect"])
        offset = points - np.array(centre)
        flat = np.abs(offset @ np.array(normal)) < 0.03
        facing = normals @ np.array(normal) > 0.95
        x = offset @ np.array(right) / width + 0.5
        y = offset @ np.array(up) / height + 0.5
        inside = valid & flat & facing & (x >= 0) & (x < 1) & (y >= 0) & (y < 1)
        rows_in_sheet = sheet.shape[0] - 1 - np.clip((y0 + (1 - y[inside]) * (y1 - y0)).astype(int), 0, sheet.shape[0] - 1)
        columns = np.clip((x0 + x[inside] * (x1 - x0)).astype(int), 0, sheet.shape[1] - 1)
        sample = sheet[rows_in_sheet, columns]
        a = sample[:, 3] * 0.85
        old = alpha[inside]
        total = a + old * (1 - a)
        colour[inside] = (sample[:, :3] * a[:, None] + colour[inside] * (old * (1 - a))[:, None]) / np.maximum(total, 1e-5)[:, None]
        alpha[inside] = total
    return colour, alpha


OCCLUSION_DISTANCE = 2.5
OCCLUSION_STRENGTH = 0.75


def bake_occlusion(obj, model_id, size, samples):
    """Ambient occlusion on its own UVs (UV1, every face its own texels),
    with ground under the building, as the glTF occlusion map."""
    mesh = obj.data
    layer = mesh.uv_layers.new(name="AO")
    mesh.uv_layers.active = layer
    for other in bpy.context.scene.objects:
        other.select_set(other is obj)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0015, area_weight=0.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    world = scene.world or bpy.data.worlds.new("bake")
    scene.world = world
    world.light_settings.distance = OCCLUSION_DISTANCE
    ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=200.0)
    bm.to_mesh(ground.data)
    bm.free()
    scene.collection.objects.link(ground)
    image = bpy.data.images.new(f"{model_id}-occlusion", size, size, alpha=False)
    image.colorspace_settings.name = "Non-Color"
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        # The glTF add-on's own group (Occlusion and its other inputs), so
        # an inserted model's import can share it.
        from io_scene_gltf2.blender.com.material_helpers import create_settings_group
        group = create_settings_group("glTF Material Output")
    for material in mesh.materials:
        tree = material.node_tree
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        mapping = tree.nodes.new("ShaderNodeUVMap")
        mapping.uv_map = "AO"
        tree.links.new(mapping.outputs["UV"], node.inputs["Vector"])
        for other in tree.nodes:
            other.select = False
        node.select = True
        tree.nodes.active = node
    bpy.ops.object.bake(type="AO", margin=6, use_clear=True)
    bpy.data.objects.remove(ground)
    pixels = np.empty(size * size * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    value = 1.0 - OCCLUSION_STRENGTH * (1.0 - pixels[:, 0])
    pixels[:, 0] = pixels[:, 1] = pixels[:, 2] = value
    image.pixels.foreach_set(pixels.ravel())
    image.pack()
    for material in mesh.materials:
        tree = material.node_tree
        node = tree.nodes.active
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(node.outputs["Color"], split.inputs[0])
        output = tree.nodes.new("ShaderNodeGroup")
        output.node_tree = group
        tree.links.new(split.outputs[0], output.inputs["Occlusion"])
    mesh.uv_layers.active = mesh.uv_layers["UVMap"]
    return round(float(value.mean()), 3)


GRIME_OFFSET = 0.01


def grime_layer(obj, model_id, size, samples, soft=()):
    """Weathering, as a thin layer over the walls: every upright wall face
    copied 1 cm proud, wearing one baked, semi-transparent texture (its own
    unwrap on UV1). It holds a damp band at the foot of the walls with a
    ragged top, streaks running down from whatever overhangs (sills,
    lintels, eaves: where something lies above, found by baking occlusion
    looking straight up) and faint patches. It colours the surface, so it
    shows in sunlight too (the occlusion map darkens only ambient light),
    and the tiling textures under it keep their sharpness. The soft decals
    (`soft`, from `place_decals`) are laid over it."""
    source = obj.data
    tree_of_building = BVHTree.FromObject(obj, bpy.context.evaluated_depsgraph_get())
    material_of = [poly.material_index for poly in source.polygons]
    bm = bmesh.new()
    for poly in source.polygons:
        if poly.material_index != WALL or abs(poly.normal.z) > 0.3 or poly.area < 0.005:
            continue
        lift = poly.normal * GRIME_OFFSET
        bm.faces.new([bm.verts.new(source.vertices[v].co + lift) for v in poly.vertices])
    mesh = bpy.data.meshes.new(f"{model_id}-grime")
    bm.to_mesh(mesh)
    bm.free()
    mesh.uv_layers.new(name="UVMap")
    layer = mesh.uv_layers.new(name="AO")
    mesh.uv_layers.active = layer
    shade = mesh.color_attributes.new("Col", "BYTE_COLOR", "CORNER")
    for item in shade.data:
        item.color = (1.0, 1.0, 1.0, 1.0)
    overlay = bpy.data.objects.new(f"{model_id}-grime", mesh)
    bpy.context.scene.collection.objects.link(overlay)
    for other in bpy.context.scene.objects:
        other.select_set(other is overlay)
    bpy.context.view_layer.objects.active = overlay
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.004, area_weight=0.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")

    # Bake the noise into one image's channels (R the damp foot, G drips,
    # B patches), then each texel's position and normal, for the streaks.
    bake = bpy.data.materials.new(f"{model_id}-grime-bake")
    if bake.node_tree is None:
        bake.use_nodes = True
    tree = bake.node_tree
    nodes, links = tree.nodes, tree.links
    for node in list(nodes):
        nodes.remove(node)
    output = nodes.new("ShaderNodeOutputMaterial")
    emission = nodes.new("ShaderNodeEmission")
    links.new(emission.outputs[0], output.inputs["Surface"])
    geometry = nodes.new("ShaderNodeNewGeometry")
    position = geometry.outputs["Position"]

    def noise(scale, detail=3.0, stretch=None):
        node = nodes.new("ShaderNodeTexNoise")
        node.inputs["Scale"].default_value = scale
        node.inputs["Detail"].default_value = detail
        if stretch is None:
            links.new(position, node.inputs["Vector"])
        else:
            mapping = nodes.new("ShaderNodeMapping")
            mapping.inputs["Scale"].default_value = stretch
            links.new(position, mapping.inputs["Vector"])
            links.new(mapping.outputs["Vector"], node.inputs["Vector"])
        return node.outputs["Fac"]

    def remap(value, lo, hi, to_lo=0.0, to_hi=1.0):
        node = nodes.new("ShaderNodeMapRange")
        node.interpolation_type = "SMOOTHSTEP"
        links.new(value, node.inputs["Value"])
        node.inputs["From Min"].default_value, node.inputs["From Max"].default_value = lo, hi
        node.inputs["To Min"].default_value, node.inputs["To Max"].default_value = to_lo, to_hi
        return node.outputs["Result"]

    def math_node(operation, a, b):
        node = nodes.new("ShaderNodeMath")
        node.operation = operation
        for socket, value in zip(node.inputs, (a, b)):
            if isinstance(value, float):
                socket.default_value = value
            else:
                links.new(value, socket)
        return node.outputs[0]

    split = nodes.new("ShaderNodeSeparateXYZ")
    links.new(position, split.inputs[0])
    # The foot: a band about 70 cm high whose top edge wanders, below the
    # cottage's sills (0.85 m) so the streaks under them still show.
    height = math_node("ADD", split.outputs["Z"], math_node("MULTIPLY", math_node("SUBTRACT", noise(1.4), 0.5), 0.6))
    foot = remap(height, 0.75, 0.05)
    # Drips: noise stretched upright, which the streaks are cut from, a few
    # centimetres wide (the layer has about 75 texels a metre).
    drips = remap(noise(4.0, 2.0, (1.6, 1.6, 0.2)), 0.4, 0.6)
    patches = remap(noise(0.6, 4.0), 0.52, 0.75)
    channels = nodes.new("ShaderNodeCombineColor")
    links.new(foot, channels.inputs[0])
    links.new(drips, channels.inputs[1])
    links.new(patches, channels.inputs[2])
    # Position (lifted clear of zero, so empty texels stand out) and normal.
    lifted = nodes.new("ShaderNodeVectorMath")
    lifted.inputs[1].default_value = (100.0, 100.0, 100.0)
    links.new(position, lifted.inputs[0])
    image_node = nodes.new("ShaderNodeTexImage")
    nodes.active = image_node
    mesh.materials.append(bake)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 1

    def baked_from(colour_socket, samples_used):
        links.new(colour_socket, emission.inputs["Color"])
        image = bpy.data.images.new(f"{model_id}-grime-bake", size, size, alpha=False, float_buffer=True)
        image.colorspace_settings.name = "Non-Color"
        image_node.image = image
        scene.cycles.samples = samples_used
        bpy.ops.object.bake(type="EMIT", margin=4, use_clear=True)
        values = np.empty(size * size * 4, dtype=np.float32)
        image.pixels.foreach_get(values)
        bpy.data.images.remove(image)
        return values.reshape(size, size, 4)[..., :3]

    values = np.clip(baked_from(channels.outputs[0], samples), 0, 1)
    foot, drips, patches = values[..., 0], values[..., 1], values[..., 2]
    points = baked_from(lifted.outputs[0], 1) - 100.0
    normals = baked_from(geometry.outputs["Normal"], 1)
    # Streaks: a ray straight up from each texel, from 5 cm out of the wall,
    # finds what overhangs it (a sill, lintel or cap) within 1.5 m; the
    # streak fades with the distance below it. Eaves don't streak: they keep
    # the wall beneath dry.
    valid = np.abs(points).sum(axis=2) < 250.0
    covered = np.zeros((size, size), dtype=np.float32)
    reach = 1.5
    up_ray = Vector((0.0, 0.0, 1.0))
    for row, column in zip(*np.nonzero(valid)):
        start = Vector(points[row, column]) + Vector(normals[row, column]) * 0.05
        hit, _, index, distance = tree_of_building.ray_cast(start, up_ray, reach)
        if hit is not None and material_of[index] != SLATE:
            covered[row, column] = 1.0 - distance / reach
    # A wash under each overhang that the drips vary: thin drips alone are
    # lost in a busy painted stone.
    streaks = covered * (0.5 + 0.5 * drips)
    alpha = np.clip(np.maximum.reduce([0.62 * foot, 0.8 * streaks, 0.16 * patches]), 0, 1)
    # Damp earth at the foot, sooty brown in the streaks, dust in the patches.
    colours = np.array([(46, 48, 32), (30, 28, 24), (92, 82, 66)]) / 255
    weights = np.stack([foot * 0.62, streaks * 0.8, patches * 0.16], axis=-1) + 1e-5
    rgb = (weights[..., :, None] * colours[None, None]).sum(axis=2) / weights.sum(axis=2, keepdims=True)
    if soft:
        decal_rgb, decal_alpha = soft_decals(points, normals, valid, soft)
        total = decal_alpha + alpha * (1 - decal_alpha)
        rgb = (decal_rgb * decal_alpha[..., None] + rgb * (alpha * (1 - decal_alpha))[..., None]) / np.maximum(
            total, 1e-5)[..., None]
        alpha = total
    pixels = np.ones((size, size, 4), dtype=np.float32)
    pixels[..., :3] = rgb
    pixels[..., 3] = alpha
    image = bpy.data.images.new(f"{model_id}-grime", size, size, alpha=True)
    image.pixels.foreach_set(pixels.ravel())
    # Exported as PNG whatever the export's format: the exporter keeps a
    # texture whose alpha is used lossless.
    image.pack()

    material = bpy.data.materials.new(f"{model_id}-grime")
    if material.node_tree is None:
        material.use_nodes = True
    tree = material.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    texture = tree.nodes.new("ShaderNodeTexImage")
    texture.image = image
    mapping = tree.nodes.new("ShaderNodeUVMap")
    mapping.uv_map = "AO"
    tree.links.new(mapping.outputs["UV"], texture.inputs["Vector"])
    tree.links.new(texture.outputs["Color"], bsdf.inputs["Base Color"])
    tree.links.new(texture.outputs["Alpha"], bsdf.inputs["Alpha"])
    bsdf.inputs["Roughness"].default_value = 0.95
    material.surface_render_method = "BLENDED"
    mesh.materials.clear()
    mesh.materials.append(material)
    bpy.data.materials.remove(bake)
    for other in bpy.context.scene.objects:
        other.select_set(other in (obj, overlay))
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.join()
    return round(float(alpha.mean()), 3)


def flush_faces(obj):
    """Faces lying in the same plane, facing the same way and overlapping,
    from different solids: the flicker of coplanar parts. Pairs facing
    each other are hidden contacts and not counted."""
    mesh = obj.data
    blocks = mesh.attributes["block"].data
    buckets = {}
    for poly in mesh.polygons:
        # Underground faces never show.
        if poly.area < 1e-5 or poly.center.z < 0.0:
            continue
        n = poly.normal
        key = (round(n.x, 2), round(n.y, 2), round(n.z, 2), round(n.dot(poly.center) / 0.003))
        buckets.setdefault(key, []).append(poly.index)
    found = []
    for faces in buckets.values():
        if len(faces) < 2:
            continue
        boxes = []
        for index in faces:
            poly = mesh.polygons[index]
            cos = [mesh.vertices[v].co for v in poly.vertices]
            boxes.append((index, blocks[index].value, [min(c[a] for c in cos) for a in range(3)], [max(c[a] for c in cos) for a in range(3)]))
        for i in range(len(boxes)):
            for j in range(i + 1, len(boxes)):
                a, b = boxes[i], boxes[j]
                if a[1] == b[1]:
                    continue
                overlap = [min(a[3][k], b[3][k]) - max(a[2][k], b[2][k]) for k in range(3)]
                if not (sorted(overlap)[1] > 0.01 and min(overlap) > -0.002):
                    continue
                # Boxes overlap; do the faces? (Arch stones' boxes overlap
                # while the stones only meet edge to edge.)
                if shared_area(mesh, a[0], b[0]) > 1e-4:
                    found.append(tuple(round(c, 2) for c in mesh.polygons[a[0]].center))
                    if os.environ.get("FLUSH_DETAIL"):
                        pa, pb = mesh.polygons[a[0]], mesh.polygons[b[0]]
                        print("PAIR", tuple(round(v, 2) for v in pa.normal), [mesh.materials[p.material_index].name.split("-")[-1] for p in (pa, pb)],
                              [round(v, 3) for v in a[2] + a[3]], [round(v, 3) for v in b[2] + b[3]], a[1], b[1])
    return found


def shared_area(mesh, i, j):
    """The area two coplanar convex faces share (Sutherland-Hodgman clip in
    the plane)."""
    n = mesh.polygons[i].normal
    u = n.orthogonal().normalized()
    v = n.cross(u)
    flat = lambda k: [(mesh.vertices[x].co.dot(u), mesh.vertices[x].co.dot(v)) for x in mesh.polygons[k].vertices]

    return clip_area(flat(i), flat(j))


def polygon_area(poly):
    return 0.5 * sum(poly[k - 1][0] * poly[k][1] - poly[k][0] * poly[k - 1][1] for k in range(len(poly)))


def clip_area(subject, clip):
    """The area two convex polygons (2D point lists) share."""
    if polygon_area(subject) < 0:
        subject = subject[::-1]
    if polygon_area(clip) < 0:
        clip = clip[::-1]
    for k in range(len(clip)):
        a, b = clip[k - 1], clip[k]
        inside = lambda p: (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 1e-9
        out = []
        for m in range(len(subject)):
            p, q = subject[m - 1], subject[m]
            if inside(q):
                if not inside(p):
                    out.append(cross_point(p, q, a, b))
                out.append(q)
            elif inside(p):
                out.append(cross_point(p, q, a, b))
        subject = out
        if not subject:
            return 0.0
    return abs(polygon_area(subject))


def cross_point(p, q, a, b):
    d1 = (q[0] - p[0], q[1] - p[1])
    d2 = (b[0] - a[0], b[1] - a[1])
    den = d1[0] * d2[1] - d1[1] * d2[0]
    if abs(den) < 1e-12:
        return q
    t = ((a[0] - p[0]) * d2[1] - (a[1] - p[1]) * d2[0]) / den
    return (p[0] + t * d1[0], p[1] + t * d1[1])


def review(obj, model_id, plan=None):
    """Three-quarter, front, entrance and high views beside a 1.8 m figure,
    framed from the model's bounds (front at -y)."""
    lo = Vector([min(v.co[a] for v in obj.data.vertices) for a in range(3)])
    hi = Vector([max(v.co[a] for v in obj.data.vertices) for a in range(3)])
    c, size = (lo + hi) / 2, hi - lo
    reach = max(size.x, size.z) * 1.45
    scene = bpy.context.scene
    figure = bpy.data.objects.new("figure", bpy.data.meshes.new("figure"))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=16, radius1=0.25, radius2=0.25, depth=1.8)
    bm.to_mesh(figure.data)
    bm.free()
    figure.location = (c.x + 2.6, lo.y - 1.9, 0.9)
    scene.collection.objects.link(figure)
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x, scene.render.resolution_y = 1400, 900
    # 16 samples look the same as the default 64 here (0.3 of 255 apart on
    # average) at a quarter of the time; EEVEE renders in software in WSL.
    scene.eevee.taa_render_samples = 16
    world = bpy.data.worlds.new("w")
    scene.world = world
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs[0].default_value = (0.55, 0.62, 0.72, 1)
    background.inputs[1].default_value = 0.6
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4.0
    sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
    scene.collection.objects.link(sun)
    camera = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    QA.mkdir(parents=True, exist_ok=True)
    views = (
        ("front34", (c.x - 0.6 * reach, lo.y - reach, c.z * 0.75), (c.x, c.y, c.z * 0.75), 40),
        ("front", (c.x, lo.y - 1.2 * reach, 6), (c.x, c.y, c.z * 0.75), 45),
        ("gate", (c.x + 3.5, lo.y - 8, 2.2), (c.x, lo.y, 4.0), 30),
        ("top", (hi.x + 3, lo.y - 8, hi.z + 1.5), (c.x, c.y - 4, hi.z * 0.62), 35),
    )
    if plan and plan.get("doors"):
        x0, y0, x1, y1 = plan["doors"][0]
        x = (x0 + x1) / 2
        inner = max(r[3] for r in plan["interior"])
        views += (
            ("door", (x + 1.2, y0 - 7.0, 1.7), (x, y1, 1.6), 30),
            ("inside", (x + 0.4, y1 - 1.4, 2.4), (x - 1.0, inner, 1.4), 16),
        )
    for name, eye, target, lens in views:
        camera.location = eye
        camera.data.lens = lens
        camera.rotation_euler = (Vector(target) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(QA / f"{model_id}-{name}.png")
        bpy.ops.render.render(write_still=True)


def gltf_plan(plan):
    """A design's collision plan (Blender axes: front at -y) in glTF model
    space (x, z = -y), rounded to the millimetre: `interior`, `doors` and
    `blocks` as [min x, min z, max x, max z]; `solids` as [min x, min y,
    min z, max x, max y, max z]; anchors at [x, z], facing a compass bearing
    with the front 180."""
    r = lambda v: round(v + 0.0, 3)
    rect = lambda x0, y0, x1, y1: [r(min(x0, x1)), r(-max(y0, y1)), r(max(x0, x1)), r(-min(y0, y1))]
    return {
        "interior": [rect(*a) for a in plan.get("interior", [])],
        "doors": [rect(*a) for a in plan.get("doors", [])],
        "blocks": [rect(*a) for a in plan.get("blocks", [])],
        "solids": [[r(min(x0, x1)), r(min(z0, z1)), r(-max(y0, y1)), r(max(x0, x1)), r(max(z0, z1)), r(-min(y0, y1))]
                   for x0, y0, z0, x1, y1, z1 in plan.get("solids", [])],
        "anchors": [{"kind": a["kind"], "at": [r(a["at"][0]), r(-a["at"][1])],
                     "facing": round(math.degrees(math.atan2(a["dir"][0], a["dir"][1]))) % 360,
                     **({"note": a["note"]} if "note" in a else {})} for a in plan.get("anchors", [])],
    }


def place_inserts(inserts):
    """Finished models stood inside a design (`plan["inserts"]`: model id,
    (x, y, z) in Blender axes, yaw in degrees, sRGB multiplier or None),
    imported from their GLBs and exported with the building. A tint is a
    recoloured copy of each image (the user's training dummy, stained)."""
    copies = {}
    for model, at, yaw, tint in inserts:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(read(OUT / f"{model}.glb")))
        new = [o for o in bpy.data.objects if o not in before]
        for o in new:
            if o.parent is None:
                o.location = Vector(at)
                o.rotation_mode = "XYZ"
                o.rotation_euler = (0.0, 0.0, math.radians(yaw))
        if tint is None:
            continue
        for o in new:
            for slot in getattr(o, "material_slots", []):
                material = slot.material
                if material is None or not material.use_nodes:
                    continue
                key = (material.name, tuple(tint))
                if key not in copies:
                    copy = material.copy()
                    for node in copy.node_tree.nodes:
                        if node.type == "TEX_IMAGE" and node.image and node.image.colorspace_settings.name == "sRGB":
                            pixels = load_image_pixels(node.image)
                            pixels[..., :3] = np.clip(pixels[..., :3] * (np.array(tint, dtype=np.float32) / 255), 0, 1)
                            node.image = new_image(f"{node.image.name}-{'-'.join(map(str, tint))}", pixels)
                    copies[key] = copy
                slot.material = copies[key]


def load_image_pixels(image):
    w, h = image.size
    pixels = np.empty(w * h * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    return pixels.reshape(h, w, 4)


def stopwatch():
    """Prints the seconds since its last call, for build timings."""
    last = [time.perf_counter()]

    def lap(stage):
        now = time.perf_counter()
        print(f"TIME {stage} {now - last[0]:.1f}s", flush=True)
        last[0] = now
    return lap


# Attribute types as (foreach key, values per element, numpy type).
ATTRIBUTE_VALUES = {
    "FLOAT": ("value", 1, np.float32), "INT": ("value", 1, np.int32), "INT8": ("value", 1, np.int32),
    "BOOLEAN": ("value", 1, np.bool_), "FLOAT2": ("vector", 2, np.float32),
    "INT32_2D": ("value", 2, np.int32), "FLOAT_VECTOR": ("vector", 3, np.float32),
    "FLOAT_COLOR": ("color", 4, np.float32), "BYTE_COLOR": ("color", 4, np.float32),
    "QUATERNION": ("value", 4, np.float32), "FLOAT4X4": ("value", 16, np.float32),
}
_digests = {}


def file_digest(path):
    """SHA-256 of a file's bytes, remembered while its size and time stand."""
    path = Path(path)
    stat = path.stat()
    key = (path, stat.st_size, stat.st_mtime_ns)
    if key not in _digests:
        _digests[key] = hashlib.sha256(path.read_bytes()).hexdigest()
    return _digests[key]


def inputs_digest(model_id, spec, rows, obj, plan):
    """What a build makes from, but for the files it reads: this script, the
    spec, palette, texture sets, material rows and plan, and the shaped mesh.
    The mesh counts as its faces, each with its material, block and corners
    (position, UVs, colours), in any order: wall cuts (Boolean) give the
    same faces in an order that varies from run to run."""
    h = hashlib.sha256()
    h.update(Path(__file__).read_bytes())
    h.update((LIBRARY / "sets.json").read_bytes())
    settings = {k: v for k, v in spec.items() if not callable(v)}
    text = repr((model_id, FAST, sorted(settings.items()), PALETTES[spec["palette"]], rows, plan, EFFECTS, HANGINGS, spec["scatter"]() if spec.get("scatter") else []))
    if " at 0x" in text:
        raise ValueError(f"{model_id}: an input has no stable text: {text[text.index(' at 0x') - 40:][:80]}")
    h.update(text.encode())
    mesh = obj.data
    h.update(repr([m.name for m in mesh.materials]).encode())
    corners, faces = len(mesh.loops), len(mesh.polygons)
    corner_vert = np.empty(corners, dtype=np.int64)
    corner_edge = np.empty(corners, dtype=np.int64)
    mesh.loops.foreach_get("vertex_index", corner_vert)
    mesh.loops.foreach_get("edge_index", corner_edge)
    starts = np.empty(faces, dtype=np.int64)
    sizes = np.empty(faces, dtype=np.int64)
    mesh.polygons.foreach_get("loop_start", starts)
    mesh.polygons.foreach_get("loop_total", sizes)
    per_corner, per_face = [], []
    # Element indices (".corner_vert" and the like) follow the order; the
    # values they point at stand for them.
    for attribute in sorted((a for a in mesh.attributes if not a.name.startswith(".")), key=lambda a: a.name):
        key, width, kind = ATTRIBUTE_VALUES[attribute.data_type]
        values = np.empty(len(attribute.data) * width, dtype=kind)
        attribute.data.foreach_get(key, values)
        values = (np.round(values.reshape(len(attribute.data), width).astype(np.float64), 5) + 0.0)
        if attribute.domain == "FACE":
            per_face.append(values)
        else:
            at = {"POINT": corner_vert, "EDGE": corner_edge, "CORNER": slice(None)}[attribute.domain]
            per_corner.append(values[at])
    corner_rows = np.ascontiguousarray(np.hstack(per_corner)) if per_corner else np.zeros((corners, 0))
    face_rows = np.ascontiguousarray(np.hstack(per_face)) if per_face else np.zeros((faces, 0))
    width = corner_rows.shape[1] * 8
    buffer = corner_rows.tobytes()
    records = []
    for i in range(faces):
        start, size = int(starts[i]), int(sizes[i])
        ring = [buffer[(start + k) * width:(start + k + 1) * width] for k in range(size)]
        first = min(range(size), key=ring.__getitem__)
        records.append(face_rows[i].tobytes() + b"".join(ring[first:] + ring[:first]))
    records.sort()
    h.update(f"{faces} faces {corners} corners".encode())
    for record in records:
        h.update(record)
    return h.hexdigest()


def inputs_record():
    return json.loads(INPUTS.read_text()) if INPUTS.exists() else {}


def changed(model_id, digest):
    """Why the model needs building, or None when its last build made its
    GLB from these inputs."""
    record = inputs_record().get(model_id)
    glb = OUT / f"{model_id}.glb"
    if FORCE:
        return "forced"
    if not record:
        return "no build record"
    if record["inputs"] != digest:
        return "design, spec or script changed"
    if not glb.exists() or model_id not in json.loads((OUT / "models.json").read_text()):
        return "no model"
    if file_digest(glb) != record["glb"]:
        return "the GLB is not the one built"
    for f, d in record["files"].items():
        if not (ROOT / f).exists() or file_digest(ROOT / f) != d:
            return f"{f} changed"
    return None


def record_inputs(model_id, digest):
    """Notes the inputs the model was just built (or adopted) from."""
    record = inputs_record()
    record[model_id] = {
        "inputs": digest,
        "glb": hashlib.sha256((OUT / f"{model_id}.glb").read_bytes()).hexdigest(),
        "files": {str(p.relative_to(ROOT)): file_digest(p) for p in sorted(READ)},
    }
    INPUTS.write_text(json.dumps(dict(sorted(record.items())), indent=1) + "\n")


def build(model_id, spec):
    lap = stopwatch()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    READ.clear()
    EFFECTS.clear()
    HANGINGS.clear()
    rows = material_rows(spec)
    materials = make_materials(model_id, PALETTES[spec["palette"]], rows, spec.get("glow"))
    trims, solids, front, *rest = spec["design"]()
    plan = rest[0] if rest else None
    obj = assemble(model_id, materials, trims, solids)
    if rows[WALL][7] in SLID:
        slide_rows(obj, rows)
    map_surfaces(obj, rows, wear=spec.get("wear"), medallion=spec.get("medallion"), soot=spec.get("soot"), **spec.get("roof", {}))
    trimmed = apply_trims(obj, rows, spec.get("trims", []))
    fit_bands(obj, rows, spec.get("fit", {}))
    flush = flush_faces(obj)
    digest = inputs_digest(model_id, spec, rows, obj, plan)
    lap("geometry")
    reason = changed(model_id, digest)
    if reason is None:
        print("UNCHANGED", model_id)
        return
    print("BUILDING", model_id, "-", reason)
    occlusion_size = 512 if FAST else spec.get("occlusion_size", 2048)
    occlusion = None if ADOPT else bake_occlusion(obj, model_id, occlusion_size, 16 if FAST else 64)
    lap("occlusion")
    rooms = [tuple(r) for r in (plan or {}).get("interior", [])]
    cutouts, soft = place_decals(obj, spec["decals"], rooms=rooms) if spec.get("decals") else ([], [])
    grime = (grime_layer(obj, model_id, 512 if FAST else 1024, 8 if FAST else 32, soft)
             if spec.get("grime") else None)
    lap("decals and grime")
    if cutouts:
        decal_layer(obj, model_id, cutouts)
    if HANGINGS:
        hanging_layer(obj, model_id)
    for sheet, placed in (spec["scatter"]() if spec.get("scatter") else []):
        decal_layer(obj, model_id, placed, sheet, 0.0, spec["drape"])
    obj.data.attributes.remove(obj.data.attributes["block"])
    OUT.mkdir(parents=True, exist_ok=True)
    place_inserts((plan or {}).get("inserts", []))
    for kind, at, size in EFFECTS:
        node = bpy.data.objects.new(f"fx-{kind}", None)
        node.location = at
        node.scale = (size, size, size)
        bpy.context.scene.collection.objects.link(node)
    if ADOPT:
        # The files it reads are known now: the GLB as it stands is taken
        # to be what these inputs make.
        record_inputs(model_id, digest)
        print("ADOPTED", model_id)
        return
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{model_id}.glb"), export_format="GLB", use_selection=False, export_yup=True,
        export_apply=True, export_image_format="JPEG", export_jpeg_quality=90, export_materials="EXPORT",
        export_tangents=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False,
        export_cameras=False, export_lights=False, export_animations=False, export_extras=False,
    )
    # Its textures go to the shared folder, one file per distinct image.
    sys.path.insert(0, str(Path(__file__).parent))
    import share_textures
    lap("inserts and export")
    share_textures.share(OUT / f"{model_id}.glb")
    share_textures.prune()
    lap("shared textures")
    lo = Vector([min(v.co[a] for v in obj.data.vertices) for a in range(3)])
    hi = Vector([max(v.co[a] for v in obj.data.vertices) for a in range(3)])
    triangles = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    by_material = {}
    for p in obj.data.polygons:
        name = obj.data.materials[p.material_index].name.removeprefix(f"{model_id}-")
        by_material[name] = by_material.get(name, 0) + len(p.vertices) - 2
    entry = {
        # glTF axes: x across, y up, z depth (front at +z).
        "size": [round(hi.x - lo.x, 3), round(hi.z - lo.z, 3), round(hi.y - lo.y, 3)],
        "triangles": triangles,
        "procedural": {"script": "scripts/hub/build_procedural_building.py", "triangles_by_material": by_material,
                       "palette": spec["palette"],
                       # The sets the building wears: library set (or default), metres a
                       # repeat, and saturation where toned down.
                       "texture_sets": {row[0]: {"set": row[7] or "default", "metres": list(row[3]),
                                                 **({"saturation": row[9]} if row[9] != 1.0 else {})}
                                        for row in rows if row[0] in by_material}},
        "occlusion": {"size": occlusion_size, "mean": occlusion},
        **({"grime": {"size": 512 if FAST else 1024, "coverage": grime}} if grime is not None else {}),
        # Carved trims (faces a band) and decals (cut-out and soft, by piece).
        **({"trims": [{"strip": band["strip"], "z": [round(z, 3) for z in band["z"]], "faces": n}
                      for band, n in zip(spec["trims"], trimmed)]} if spec.get("trims") else {}),
        **({"decals": {"cutout": sorted(p[0] for p in cutouts), "soft": sorted(p[0] for p in soft)}}
           if spec.get("decals") else {}),
        # The face the lot measures from.
        "front": round(front, 3),
        # An enterable building's collision plan (ADR 0081), in glTF model
        # space: x right, z toward the front.
        **({"plan": gltf_plan(plan)} if plan is not None else {}),
    }
    manifest_path = OUT / "models.json"
    manifest = json.loads(manifest_path.read_text())
    manifest[model_id] = entry
    manifest_path.write_text(json.dumps(dict(sorted(manifest.items())), indent=2) + "\n")
    record_inputs(model_id, digest)
    print("BUILT", model_id, json.dumps(entry))
    print("FLUSH", len(flush), flush[:20])
    if not FAST:
        review(obj, model_id, plan)
        lap("review sheet")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    unknown = [a for a in argv if a.startswith("--") and a not in FLAGS]
    if unknown:
        raise SystemExit(f"unknown flags {unknown}; known: {sorted(FLAGS)}")
    wanted = [a for a in argv if not a.startswith("--")] or list(BUILDINGS)
    designs = {**REFERENCES, **BUILDINGS}
    missing = [a for a in wanted if a not in designs]
    if missing:
        raise SystemExit(f"no such buildings: {missing}")
    for model_id in wanted:
        build(model_id, designs[model_id])


if __name__ == "__main__":
    main()
