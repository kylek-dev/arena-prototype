#!/usr/bin/env python3
"""Prepare the interface's stone kit (ADR 0185) from its generated masters.

Masters are the user's pictures in the gitignored
``assets/ui/source/kit/``; the small WebPs in ``assets/ui/kit/`` and the
generated ``web/src/styles/kit-art.css`` (each piece's image, slices and
drawn thickness) are tracked, so the build never runs this script. Rerun it
after replacing a master:

    python3 scripts/prepare_ui_kit.py                  # needs Pillow, NumPy, SciPy
    python3 scripts/prepare_ui_kit.py --source DIR     # masters elsewhere

Every piece is painted on flat green. The green is keyed out with soft alpha,
the colour it spilled on the art is taken away, and the art is cropped to
itself. Then a piece is made at twice the size it is drawn, as a 9-slice
border image: its frame shrunk, and its middle clear. The stylesheet
(``web/src/styles/kit.css``) paints the middle in palette colours, so nothing
smears or bands when a control is wide.

- Two buttons: ``ornate`` keeps the gold corner ornaments, for tall
  controls; ``plain`` has mitred corners made from the same frame's edges,
  for controls too low for the ornaments to be more than specks.
- Normal, hover, pressed and disabled all come from ``button-normal``, so a
  button never changes shape between them; only hover takes
  ``button-hover``'s brighter frame (its patchy middle is not used). The masters ``button-pressed`` and
  ``button-disabled`` are lighter than the normal button and are not used.
- The panel stone loses its slow drift in brightness, is made to tile in
  both directions and is calmed, since text sits on it.
"""

import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/ui/kit"
CSS = ROOT / "web/src/styles/kit-art.css"
DENSITY = 2  # image px per CSS px
QUALITY = 95
TAB_ICON = 20  # px a tab's icon is wide
SCROLL_CSS = 14  # px a scrollbar is wide
# The ground's mean colour, between obsidian-3 and obsidian-4 of the palette.
PANEL_GROUND = np.array([25.0, 24.5, 29.0])
GREEN = 245.0  # how much greener than red and blue the ground is
SHARPEN = ImageFilter.UnsharpMask(radius=0.7, percent=60, threshold=1)

pieces = []  # CSS lines, in the order made
total = 0


def load(name):
    return np.asarray(Image.open(SOURCE / f"{name}.jpeg").convert("RGB"), dtype=np.float64)


def cut_out(name):
    """The art without its green ground, cropped to itself: RGBA, 0 to 255."""
    rgb = load(name)
    spill = rgb[..., 1] - np.maximum(rgb[..., 0], rgb[..., 2])
    alpha = np.clip(1 - spill / GREEN, 0, 1)
    # JPEG noise: nearly ground is ground, nearly art is art.
    alpha = np.clip((alpha - 0.12) / 0.76, 0, 1)
    ground = np.array([4.0, 250.0, 4.0])
    color = (rgb - (1 - alpha[..., None]) * ground) / np.maximum(alpha[..., None], 0.05)
    # Nothing painted is greener than it is red or blue: what is left of it
    # is the ground's light on the art.
    color[..., 1] = np.minimum(color[..., 1], np.maximum(color[..., 0], color[..., 2]))
    solid = alpha > 0.5
    ys, xs = np.flatnonzero(solid.any(1)), np.flatnonzero(solid.any(0))
    crop = np.dstack([np.clip(color, 0, 255), alpha * 255])
    return crop[ys[0] : ys[-1] + 1, xs[0] : xs[-1] + 1]


def luma(rgb):
    return rgb[..., :3] @ np.array([0.299, 0.587, 0.114])


def tone(art, gain=1.0, saturation=1.0, contrast=1.0, pivot=30.0):
    """`art` with its brightness, saturation and contrast scaled."""
    grey = luma(art)[..., None]
    rgb = grey + (art[..., :3] - grey) * saturation
    rgb = pivot + (rgb - pivot) * contrast
    return np.dstack([np.clip(rgb * gain, 0, 255), art[..., 3]])


def lift(art, stone, gold):
    """`art` with its stone and its gold brightened apart."""
    is_gold = np.clip((art[..., 0] - art[..., 2] - 6) / 20, 0, 1)[..., None]
    gain = stone * (1 - is_gold) + gold * is_gold
    return np.dstack([np.clip(art[..., :3] * gain, 0, 255), art[..., 3]])


def mute_gold(art, keep):
    """`art` with its gold (where red leads blue) dimmed towards the stone."""
    gold = np.clip((art[..., 0] - art[..., 2] - 6) / 20, 0, 1)[..., None]
    grey = luma(art)[..., None]
    dim = (grey + (art[..., :3] - grey) * 0.8) * keep
    return np.dstack([art[..., :3] * (1 - gold) + dim * gold, art[..., 3]])


def mitred(art, frame, clear):
    """`art` with corners made from its own edges, met at 45 degrees: the
    ornaments, which reach `clear` px along the edges, are gone."""
    out = art.copy()
    h, w = art.shape[:2]
    ys, xs = np.mgrid[0:clear, 0:clear]
    for flip_y in (False, True):
        for flip_x in (False, True):
            view = art[:: -1 if flip_y else 1, :: -1 if flip_x else 1]
            # The edges beside the corner, mirrored into it.
            top = view[ys, 2 * clear - 1 - xs]
            side_row = np.minimum(2 * clear - 1 - ys, h // 2)
            left = view[side_row, xs]
            corner = np.where((ys < xs)[..., None], top, left)
            corner[frame:, frame:] = view[h // 2, w // 2]
            out[:: -1 if flip_y else 1, :: -1 if flip_x else 1][:clear, :clear] = corner
    return out


def open_middle(art, frame):
    """`art` with the middle inside `frame` (top, right, bottom, left)
    clear: the stylesheet paints it, so no width can smear or band it."""
    top, right, bottom, left = frame
    out = art.copy()
    h, w = art.shape[:2]
    out[top : h - bottom, left : w - right, 3] = 0
    return out


def even_edges(art, frame, corner):
    """The top and bottom edges between the corners made to repeat: their
    slow changes in brightness flattened, their ends faded into each other."""
    out = art.copy()
    w = art.shape[1]
    span = slice(corner, w - corner)
    for rows in (slice(0, frame), slice(art.shape[0] - frame, art.shape[0])):
        edge = art[rows, span, :3]
        light = gaussian_filter(luma(edge).mean(0), 60, mode="nearest")
        edge = edge * (light.mean() / light)[None, :, None]
        # The corners' stone meets the edge at the same brightness.
        out[rows, :corner, :3] *= light.mean() / light[0]
        out[rows, w - corner :, :3] *= light.mean() / light[-1]
        n, band = edge.shape[1], edge.shape[1] // 6
        # The first columns fade in from what would follow the last ones.
        ramp = np.linspace(0, 1, band)[None, :, None]
        follow = edge[:, ::-1][:, :band]
        edge[:, :band] = edge[:, :band] * ramp + follow * (1 - ramp)
        out[rows, span, :3] = edge
    return out


def only_gold(art, frame):
    """The middle clear, but for the gold that reaches into it."""
    h, w = art.shape[:2]
    out = art.copy()
    inner = out[frame : h - frame, frame : w - frame]
    gold = np.clip((inner[..., 0] - inner[..., 2] - 8) / 14, 0, 1)
    inner[..., 3] = 255 * np.maximum(gold, gaussian_filter(gold, 1.5))
    return out


def shrink(art, size):
    """Shrunk with its colour weighted by alpha, then lightly sharpened."""
    weight = art[..., 3:] / 255
    layers = np.dstack([art[..., :3] * weight, art[..., 3]])
    small = np.dstack(
        [
            np.asarray(Image.fromarray(layers[..., c].astype(np.float32)).resize(size, Image.BOX if size[0] * 3 < art.shape[1] else Image.LANCZOS))
            for c in range(4)
        ]
    )
    alpha = np.clip(small[..., 3], 0, 255)
    rgb = small[..., :3] / np.maximum(alpha[..., None] / 255, 1e-3)
    out = np.dstack([np.clip(rgb, 0, 255), alpha])
    return Image.fromarray(np.round(out).astype(np.uint8), "RGBA").filter(SHARPEN)


def save(image, name, quality=QUALITY):
    global total
    if image.mode == "RGBA" and image.getextrema()[3][0] == 255:
        image = image.convert("RGB")
    path = OUT / f"{name}.webp"
    image.save(path, "WEBP", quality=quality, method=6, alpha_quality=100, exact=False)
    size = path.stat().st_size
    total += size
    print(f"{path.relative_to(ROOT)}: {image.width}x{image.height}, {size:,} bytes")


def nine_slice(art, name, frame_px, drawn, slices=None):
    """Save `art` with its frame, `frame_px` thick, drawn `drawn` CSS px
    thick; `slices` (top, right, bottom, left, in art px) default to the
    frame. The CSS gets the slices and the widths to draw them at."""
    scale = drawn * DENSITY / frame_px
    h, w = art.shape[:2]
    size = (max(8, round(w * scale)), max(8, round(h * scale)))
    save(shrink(art, size), name)
    cut = [max(1, round(s * scale)) if s else 0 for s in (slices or (frame_px,) * 4)]
    widths = " ".join(f"{c / DENSITY:g}px" if c else "0" for c in cut)
    pieces.extend(
        [
            f'  --kit-{name}: url("../../../assets/ui/kit/{name}.webp");',
            f"  --kit-{name}-slice: {' '.join(map(str, cut))};",
            f"  --kit-{name}-width: {widths};",
        ]
    )


def drawn_axis(art, axis, segments):
    """`art` along one axis made of `segments`: (from, to, output px)."""
    parts = []
    for start, end, px in segments:
        piece = np.take(art, range(start, end), axis=axis)
        size = (px, piece.shape[0]) if axis == 1 else (piece.shape[1], px)
        parts.append(
            np.dstack(
                [
                    np.asarray(Image.fromarray(piece[..., c].astype(np.float32)).resize(size, Image.BOX))
                    for c in range(piece.shape[2])
                ]
            )
        )
    return np.concatenate(parts, axis=axis)


def bold_slice(art, name, bands, corner):
    """Save `art` with its frame redrawn band by band: `bands` are (from, to,
    CSS px) from the outside in, each a whole number of pixels, so the bevel,
    the stone and the gold stay crisp lines at real size where an even shrink
    leaves the gold a third of a pixel. `corner` is how far the corner slices
    reach in; what lies past the bands shrinks evenly."""
    drawn = sum(px for _, _, px in bands)
    inner = bands[-1][1]
    scale = drawn / inner * DENSITY
    weight = art[..., 3:] / 255
    art = np.dstack([art[..., :3] * weight, art[..., 3]])

    def axis(length, both):
        near = [(a, b, px * DENSITY) for a, b, px in bands]
        reach = round((corner - inner) * scale)
        if reach:
            near.append((inner, corner, reach))
        far = [(length - b, length - a, px) for a, b, px in reversed(near)] if both else []
        end = length - corner if both else length
        return [*near, (corner, end, max(4, round((end - corner) * scale))), *far]

    h, w = art.shape[:2]
    small = drawn_axis(drawn_axis(art, 1, axis(w, True)), 0, axis(h, True))
    alpha = np.clip(small[..., 3], 0, 255)
    rgb = small[..., :3] / np.maximum(alpha[..., None] / 255, 1e-3)
    out = np.round(np.dstack([np.clip(rgb, 0, 255), alpha])).astype(np.uint8)
    save(Image.fromarray(out, "RGBA"), name)
    cut = drawn * DENSITY + round((corner - inner) * scale)
    slices = [cut, cut, cut, cut]
    pieces.extend(
        [
            f'  --kit-{name}: url("../../../assets/ui/kit/{name}.webp");',
            f"  --kit-{name}-slice: {' '.join(map(str, slices))};",
            f"  --kit-{name}-width: {' '.join(f'{c / DENSITY:g}px' if c else '0' for c in slices)};",
        ]
    )


def picture(name, width, height):
    pieces.extend(
        [
            f'  --kit-{name}: url("../../../assets/ui/kit/{name}.webp");',
            f"  --kit-{name}-size: {width:g}px {height:g}px;",
        ]
    )


# --- Panel stone -----------------------------------------------------------

PANEL_CSS = 384  # px a tile covers
PANEL_CONTRAST = 2.3


def seamless(image, band):
    """`image` made to tile: near each edge it fades into itself shifted by
    half, whose own seam lies in the middle, away from the edge."""
    for axis in (0, 1):
        n = image.shape[axis]
        shifted = np.roll(image, n // 2, axis=axis)
        at = np.minimum(np.arange(n), np.arange(n)[::-1]) / band
        keep = np.clip(at, 0, 1)
        keep = keep * keep * (3 - 2 * keep)
        # Two unlike textures averaged lose contrast: weigh by power.
        norm = np.sqrt(keep**2 + (1 - keep) ** 2)
        shape = [1, 1]
        shape[axis] = n
        image = (image * keep.reshape(shape) + shifted * (1 - keep).reshape(shape)) / norm.reshape(shape)
    return image


def panel():
    grey = luma(load("panel-stone"))
    detail = grey - gaussian_filter(grey, 140, mode="nearest")
    detail = seamless(detail, 420)
    # Few, soft cracks: the strongest marks are held back.
    limit = 9.0
    detail = np.tanh(detail / limit) * limit * PANEL_CONTRAST
    lit = 1 + (detail - detail.mean()) / 33
    rgb = np.clip(PANEL_GROUND * lit[..., None], 0, 255)
    size = PANEL_CSS * DENSITY
    # Shrunk with its neighbours around it, so the tile's edges still meet.
    pad = 128
    padded = np.pad(rgb, ((pad, pad), (pad, pad), (0, 0)), mode="wrap")
    scale = size / rgb.shape[0]
    big = Image.fromarray(np.round(padded).astype(np.uint8)).resize(
        (round(padded.shape[1] * scale),) * 2, Image.LANCZOS
    )
    edge = round(pad * scale)
    save(big.crop((edge, edge, edge + size, edge + size)), "panel", quality=94)
    picture("panel", PANEL_CSS, PANEL_CSS)


# --- Framed pieces ---------------------------------------------------------


def slot():
    art = cut_out("slot")
    frame = 126
    # Thirty-two of these sit in a grid behind the items: their gold is
    # only a breath.
    art = open_middle(mute_gold(art, 0.5), (frame,) * 4)
    nine_slice(art, "slot", frame, 3)


def tooltip():
    art = cut_out("tooltip")
    # Stone, then the gold line, 61 px in; the corner pieces reach 165.
    art = only_gold(art, 66)
    nine_slice(art, "tooltip", 61, 5, (170,) * 4)


def buttons():
    normal, hover = cut_out("button-normal"), cut_out("button-hover")
    h = min(normal.shape[0], hover.shape[0])
    w = min(normal.shape[1], hover.shape[1])
    normal, hover = normal[:h, :w], hover[:h, :w]
    frame, ornament = 96, 268
    # Bevel, stone, gold: the plain frame leaves out the thin outer rim.
    plain = [(17, 31, 1), (31, 80, 2), (82, 92, 1)]
    rich = [(0, 80, 4), (82, 92, 1)]
    looks = {
        "": lift(normal, 1.35, 1.6),
        "-hover": lift(hover, 1.35, 1.6),
        "-pressed": lift(mute_gold(normal, 0.6), 0.75, 0.9),
        "-disabled": tone(normal, 0.85, 0.1, 0.5),
    }
    for state, art in looks.items():
        art = even_edges(art, frame, ornament)
        middle = (92,) * 4
        bold_slice(open_middle(art, middle), f"button-ornate{state}", rich, ornament)
        bold_slice(open_middle(mitred(art, frame, ornament), middle), f"button{state}", plain, 92)
    # A row to choose from a list: the same stone, its gold asleep.
    row = even_edges(lift(mute_gold(normal, 0.45), 1.05, 1.0), frame, ornament)
    bold_slice(open_middle(mitred(row, frame, ornament), (92,) * 4), "row", plain, 92)


def field():
    art = cut_out("input")
    frame = 96
    # Its rim came out paler than the other pieces' stone.
    art = open_middle(tone(art, 0.9, 0.7), (frame,) * 4)
    nine_slice(art, "field", frame, 3)


def divider():
    art = cut_out("divider")
    # One gold all along: keying so thin a line leaves specks of colour.
    gold = np.array([1.0, 0.76, 0.48])
    grey = luma(art)[..., None]
    art = np.dstack([np.clip(grey * gold / luma(gold), 0, 255), art[..., 3]])
    width = 220
    height = round(width * art.shape[0] / art.shape[1])
    save(shrink(art, (width * DENSITY, height * DENSITY)), "divider")
    picture("divider", width, height)


def bar():
    """A grey texture, tinted by the bar it fills; tiles sideways."""
    grey = luma(load("bar-fill"))
    grey = grey[60:960]
    # Even from left to right, so no tile shows; bright in the middle.
    grey = grey - gaussian_filter(grey, (60, 400), mode=("nearest", "wrap"))
    rows = np.interp(np.linspace(0, 1, grey.shape[0]), [0, 0.3, 1], [205, 238, 150])
    grey = np.clip(rows[:, None] + grey * 1.4, 0, 255)
    n = grey.shape[1]
    band = 300
    ramp = np.linspace(0, 1, band)
    tile = grey[:, : n - band].copy()
    tile[:, :band] = tile[:, :band] * ramp + grey[:, n - band :] * (1 - ramp)
    width, height = 192, 24
    image = Image.fromarray(np.round(tile).astype(np.uint8)).resize((width * 2, height * 2), Image.LANCZOS)
    save(image.convert("RGB"), "bar")
    picture("bar", width, height)


def scrollbar():
    """The groove with its end stones, and the handle that runs in it."""
    # The groove: the photo's white and the wall behind it go by position.
    art = np.asarray(Image.open(SOURCE / "scrollbar.png").convert("RGB"), dtype=np.float64)
    art = np.dstack([art, np.full(art.shape[:2], 255.0)])[166:5499, 182:521]
    side = SCROLL_CSS * DENSITY
    groove = art[700:4600].mean(0, keepdims=True).repeat(side, 0)
    groove[:, :20] = groove[:, 318:] = 0
    end = art[:339].copy()
    ys, xs = np.mgrid[0:339, 0:339]
    # Its corners are cut: white shows past them.
    end[np.minimum(ys, 338 - ys) + np.minimum(xs, 338 - xs) < 10] = 0
    looks = {"scroll-groove": tone(groove, 0.8), "scroll-end": lift(end, 1.25, 1.1)}
    for name, look in looks.items():
        image = shrink(look, (side, side))
        save(image, name)
        picture(name, SCROLL_CSS, SCROLL_CSS)
        if name == "scroll-groove":
            save(image.transpose(Image.ROTATE_90), f"{name}-x")
            picture(f"{name}-x", SCROLL_CSS, SCROLL_CSS)

    # The handle: bevel, stone and gold a pixel each. The ornaments inside
    # its gold would be under a pixel wide: plain stone instead.
    art = np.asarray(Image.open(SOURCE / "slider.png").convert("RGBA"), dtype=np.float64)[145:4334, 183:713]
    art[..., 3] = 255
    art[80:-80, 80:-80] = art[2000:2200, 100:430].mean((0, 1))
    clear = 20
    art = np.pad(art, ((clear, clear), (clear, clear), (0, 0)))
    bands = [(0, clear, 2), (clear + 10, clear + 44, 1), (clear + 44, clear + 62, 1), (clear + 64, clear + 74, 1)]
    for state, stone, gold in (("", 1.7, 1.25), ("-hover", 2.1, 1.7), ("-held", 1.4, 2.0)):
        bold_slice(lift(art, stone, gold), f"scroll-handle{state}", bands, clear + 74)


def off_white(name):
    """The art without its white ground, cropped to itself. Nothing painted
    in it comes near white."""
    rgb = load(name)
    low = rgb.min(2)
    alpha = np.clip((225 - low) / 90, 0, 1)
    solid = alpha > 0.5
    # Specks of the JPEG's noise are not art: whole rows and columns are.
    ys, xs = np.flatnonzero(solid.sum(1) > 20), np.flatnonzero(solid.sum(0) > 20)
    color = (rgb - (1 - alpha[..., None]) * 255) / np.maximum(alpha[..., None], 0.05)
    art = np.dstack([np.clip(color, 0, 255), alpha * 255])
    return art[ys[0] : ys[-1] + 1, xs[0] : xs[-1] + 1]


KNOB_CSS = (14, 24)  # px a slider's handle is wide and high


def slider():
    """A slider's track, its groove open for the fill, and its handle."""
    art = off_white("slider-track")
    side, edge = 160, 84  # art px the frame is thick at the ends, and above
    art = open_middle(lift(art, 1.35, 1.5), (edge, side, edge, side))
    nine_slice(art, "slider", edge, 3, (edge, side, edge, side))
    art = off_white("slider-knob")
    size = tuple(px * DENSITY for px in KNOB_CSS)
    for state, stone, gold in (("", 1.3, 1.35), ("-hover", 1.7, 1.8)):
        save(shrink(lift(art, stone, gold), size), f"slider-knob{state}")
        picture(f"slider-knob{state}", *KNOB_CSS)


TAB_FRAME = 95  # art px the tabs' gold is thick
TAB_CORNER = 262  # and how far their corner pieces reach


def tabs():
    """The tabs' frames, the open one's two stones, and the tabs' icons."""
    for name in ("tab-active", "tab-inactive"):
        rgba = cut_out(name)
        # The box of the frame itself: the open one's stones stand out of it.
        wide = np.flatnonzero((rgba[..., 3] > 128).sum(1) > rgba.shape[1] * 0.9)
        # The corner pieces stand 8 px proud of the edge.
        art = rgba[wide[0] - 8 : wide[-1] + 9]
        # The plain edge up to where the stones begin, met by its other end.
        art = np.concatenate([art[:, :1300], art[:, -1300:]], axis=1)
        art = open_middle(art, (TAB_FRAME,) * 4)
        nine_slice(art, name, TAB_FRAME, 5, (TAB_CORNER,) * 4)
        if name == "tab-active":
            middle = rgba.shape[1] // 2
            bottom = rgba.shape[0]
            # (name, half its width, rows, its outline from the middle, CSS px wide)
            for stone, half, rows, outline, width in (
                ("tab-stone-top", 98, (0, 190), [(0, 0), (96, 94), (0, 189)], 17),
                (
                    "tab-stone",
                    196,
                    (bottom - 276, bottom),
                    [(0, 0), (76, 76), (138, 76), (194, 140), (138, 206), (68, 206), (0, 275)],
                    34,
                ),
            ):
                piece = rgba[rows[0] : rows[1], middle - half : middle + half].copy()
                mask = Image.new("L", (half * 2, rows[1] - rows[0]))
                right = [(half + x, y) for x, y in outline]
                left = [(half - x, y) for x, y in reversed(outline)]
                ImageDraw.Draw(mask).polygon(right + left, fill=255)
                soft = gaussian_filter(np.asarray(mask, dtype=np.float64), 1.5)
                piece[..., 3] = np.minimum(piece[..., 3], soft)
                height = round(width * piece.shape[0] / piece.shape[1])
                save(shrink(piece, (width * DENSITY, height * DENSITY)), stone)
                picture(stone, width, height)
    # Five icons in a row, in the order of the inventory's tabs.
    rgba = cut_out("tab-icons")
    solid = (rgba[..., 3] > 60).any(0)
    edges = np.flatnonzero(np.diff(np.concatenate([[False], solid, [False]]).astype(int)))
    spans = [(a, b) for a, b in edges.reshape(-1, 2) if b - a > 150]
    assert len(spans) == 5, spans
    for icon, (a, b) in zip(("bags", "infusions", "forge", "titles", "collection"), spans, strict=True):
        art = rgba[:, a:b]
        rows = np.flatnonzero((art[..., 3] > 60).any(1))
        art = art[rows[0] : rows[-1] + 1]
        side = max(art.shape[:2])
        square = np.zeros((side, side, 4))
        y, x = (side - art.shape[0]) // 2, (side - art.shape[1]) // 2
        square[y : y + art.shape[0], x : x + art.shape[1]] = art
        if icon == "infusions":
            # The sword's glow took the ground's green with it: gold again.
            square[..., 1] = np.minimum(square[..., 1], 0.8 * square[..., 0] + 0.1 * square[..., 2])
        save(shrink(square, (TAB_ICON * DENSITY,) * 2), f"tab-icon-{icon}")
        picture(f"tab-icon-{icon}", TAB_ICON, TAB_ICON)


def main():
    global SOURCE
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--source", type=Path, default=ROOT / "assets/ui/source/kit")
    SOURCE = parser.parse_args().source
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("*.webp"):
        old.unlink()
    panel()
    slot()
    buttons()
    tooltip()
    field()
    divider()
    bar()
    scrollbar()
    slider()
    tabs()
    CSS.write_text(
        "\n".join(
            [
                "/* Generated by scripts/prepare_ui_kit.py from the art's masters.",
                "   Do not edit. */",
                "/* The stone kit's pieces: each image, a border's slices in the image's",
                "   pixels (top, right, bottom, left) and the widths they are drawn at,",
                "   or the size one picture or tile is drawn at. The images are twice",
                "   that size. */",
                ":root {",
                *pieces,
                "}",
            ]
        )
        + "\n"
    )
    print(f"{CSS.relative_to(ROOT)}\ntotal {total:,} bytes")


if __name__ == "__main__":
    main()
