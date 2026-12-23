#!/usr/bin/env python3
"""Prepare the HUD's painted art from its generated masters.

Masters live in the gitignored ``assets/ui/source/``; the prepared WebPs in
``assets/ui/`` and the generated CSS beside the styles that use them are
tracked, so the build never runs this script. Rerun it after replacing a
master:

    python3 scripts/prepare_ui_art.py           # needs Pillow and NumPy

Each master is opaque art on pure black. The black around it becomes
transparent (anti-aliased edges are un-blended from black) and the art is
cropped to itself. Then:

- The unit frame stays whole: the live bars are drawn on top of it, each
  sized to the inside of its painted trough, so this measures the troughs,
  the name plaque and the round socket, as fractions of the art
  (``unit-frame-art.css``). It comes in two, both as painted: with the
  round portrait socket (``unit-frame.webp``) and without it
  (``unit-frame-bare.webp``). A unit with a second resource (ADR 0094)
  wears a frame painted with a third trough for it, in both forms
  (``unit-frame-two.webp``, ``unit-frame-bare-two.webp``; the user's art
  of 2026-12-15), drawn as wide as its one-resource form.
- The cast bar frame is a 9-slice border image: its gold ends and edges keep
  their shape while its middle stretches to any bar length. This measures
  the slices, which end where the dark trough inside begins
  (``cast-bar-art.css``); the cast fill sits in that trough.
- The cursor is different: its master already has its own transparency
  (no black ground), so it is only cropped to the art, scaled to a 32 px
  cursor and its 64 px double, and saved as PNG; its click point (the
  crystal's tip) is written to ``web/src/styles/cursor-art.css``.
- The window frame is a 9-slice border too, its middle cleared and its
  corner slices big enough to keep the gold corner ornaments whole
  (``web/src/styles/window-art.css``); windows and dialogs wear it. Its
  edges are made from all four painted ones, evened and joined, so they
  repeat without a visible step.

Name one or more parts to prepare only those, e.g.
``prepare_ui_art.py window_frame``.
"""

import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "assets/ui/source"
OUT = ROOT / "assets/ui"
STYLES = ROOT / "web/src/features/unit-frames"
QUALITY = 90
BACKGROUND = 8  # max channel value that is the black ground
EDGE = 2  # px band around the ground un-blended from black
CRACK = 6  # px: in the dark stone unit frames, edge openings up to twice this wide stay art

UNIT_FRAME = {
    # The frame with its round portrait socket, and the frame without it.
    # Each may be painted on its own canvas: the frame without the portrait
    # is scaled so its health trough is as tall as the portrait frame's.
    "master": "unit-frame.png",
    "bare": "unit-frame-bare.png",
    # The same two with a third trough, for a unit with a second resource.
    "two": "unit-frame-two.png",
    "bare_two": "unit-frame-bare-two.png",
    # Shown at 336 CSS px wide (272 in lists) with the portrait: 2.5x for
    # sharp high-DPI screens. The bare frame keeps the same pixel density.
    "width": 840,
    # Troughs found by flooding their dark inside from a seed (master
    # pixels) up to a brightness; none for the dark stone frame, whose
    # troughs are hardly darker than its stone.
    "parts": {},
    # Each part's inside (x0, y0, x1, y1), measured from brightness profiles
    # of each master: the troughs and plaque between their bright bevels
    # (the plaque's chamfered right end by hand).
    "boxes": {
        "master": {
            "health": (407, 194, 1080, 260),
            "resource": (404, 320, 1080, 374),
            "plaque": (452, 72, 1028, 139),
        },
        "bare": {
            "health": (95, 121, 904, 193),
            "resource": (92, 259, 908, 319),
            "plaque": (215, 26, 775, 80),
        },
        "two": {
            "health": (875, 417, 2310, 556),
            "resource": (869, 658, 2320, 715),
            "second": (869, 782, 2323, 838),
            "plaque": (946, 151, 2248, 302),
        },
        "bare_two": {
            "health": (247, 321, 2313, 497),
            "resource": (238, 627, 2330, 705),
            "second": (238, 790, 2337, 867),
            "plaque": (544, 62, 2013, 209),
        },
    },
    # The portrait's dark socket, inside its ring (portrait frames only).
    "socket": (86, 141, 317, 389),
    "socket_two": (185, 303, 675, 834),
    # Pre-shrunk sizes (portrait frame widths; the bare frame in step): the
    # page picks the smallest at least as wide as a frame is drawn, in
    # device pixels, so the browser never shrinks the art much (its quick
    # filter blurs fine detail), and each is lightly sharpened after its
    # high-quality shrink.
    "ladder": (272, 340, 408, 544, 680, 840),
}
# The sharpening each pre-shrunk size gets (Pillow's UnsharpMask).
SHARPEN = ImageFilter.UnsharpMask(radius=0.8, percent=60, threshold=2)
CAST_BAR = {
    "master": "cast-bar.png",
    # Its slices are drawn a few CSS px thick: half size keeps them sharp.
    "width": 800,
    "trough": ((800, 250), 30),
}


def flood(lum, seeds, limit):
    """Pixels darker than `limit` connected to any seed (4-neighbour)."""
    h, w = lum.shape
    mask = np.zeros((h, w), bool)
    queue = deque()
    for x, y in seeds:
        if lum[y, x] <= limit and not mask[y, x]:
            mask[y, x] = True
            queue.append((x, y))
    while queue:
        x, y = queue.popleft()
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if 0 <= nx < w and 0 <= ny < h and not mask[ny, nx] and lum[ny, nx] <= limit:
                mask[ny, nx] = True
                queue.append((nx, ny))
    return mask


def grow(mask, steps):
    out = mask.copy()
    for _ in range(steps):
        g = out.copy()
        g[1:] |= out[:-1]
        g[:-1] |= out[1:]
        g[:, 1:] |= out[:, :-1]
        g[:, :-1] |= out[:, 1:]
        out = g
    return out


def bbox(mask):
    ys, xs = np.nonzero(mask)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def cut_out(name, crack=0):
    """The master on a transparent ground: (rgb, lum, alpha). With `crack`,
    openings in the art's edge up to twice that many px wide stay art."""
    rgb = np.asarray(Image.open(SOURCE / name).convert("RGB"), dtype=np.float64)
    lum = rgb.max(axis=2)
    h, w = lum.shape
    border = [(x, 0) for x in range(w)] + [(x, h - 1) for x in range(w)]
    border += [(0, y) for y in range(h)] + [(w - 1, y) for y in range(h)]
    ground = flood(lum, border, BACKGROUND)
    # Dark cracks painted into a dark frame's edge reach the black ground
    # and would flood with it, showing the scene through them: only ground
    # wider than a crack is outside. Closing the art's silhouette bridges
    # openings up to 2 x `crack` px wide. Only for masters that need it: it
    # would fill the gaps in gold ornaments too.
    if crack:
        art = ~ground
        closed = ~grow(~grow(art, crack), crack)
        ground &= ~closed
    alpha = np.where(ground, 0.0, 1.0)
    # Anti-aliased edge pixels were blended over black: recover their alpha
    # from brightness against their opaque neighbours, and un-blend colour.
    band = grow(ground, EDGE) & ~ground
    # The opaque neighbours: a thin ring just inside the edge band.
    inner = grow(ground, EDGE + 3) & ~grow(ground, EDGE)
    ref = max(np.percentile(lum[inner], 25), 1.0)
    alpha[band] = np.clip(lum[band] / ref, 0, 1)
    color = rgb.copy()
    soft = band & (alpha > 0)
    color[soft] = np.clip(rgb[soft] / alpha[soft, None], 0, 255)
    return color, lum, alpha


def part_box(lum, seed, limit, name):
    part = flood(lum, [seed], limit)
    if part.sum() > 0.25 * lum.size:
        raise SystemExit(f"{name}: the fill leaked; check its seed or limit")
    return bbox(part)


def save(color, alpha, crop, width, out, sharpen=False, quality=QUALITY):
    x0, y0, x1, y1 = crop
    rgba = np.dstack([color, alpha * 255])[y0:y1, x0:x1]
    height = round(width * (y1 - y0) / (x1 - x0))
    image = Image.fromarray(np.round(rgba).astype(np.uint8), "RGBA").resize(
        (width, height), Image.LANCZOS
    )
    if sharpen:
        image = image.filter(SHARPEN)
    image.save(out, "WEBP", quality=quality, method=6, alpha_quality=100)
    print(f"{out.relative_to(ROOT)}: {width}x{height}, {out.stat().st_size:,} bytes")
    return width / (x1 - x0)


def write_css(path, lines):
    banner = [
        "/* Generated by scripts/prepare_ui_art.py from the art's master.",
        "   Do not edit. */",
    ]
    path.write_text("\n".join(banner + lines) + "\n")
    print(f"{path.relative_to(ROOT)}")


def unit_frame():
    spec = UNIT_FRAME
    frames = {}
    for name in ("master", "bare", "two", "bare_two"):
        color, lum, alpha = cut_out(spec[name], crack=CRACK)
        boxes = {n: part_box(lum, seed, limit, n) for n, (seed, limit) in spec["parts"].items()}
        frames[name] = (color, alpha, bbox(alpha > 0), {**boxes, **spec["boxes"][name]})
    color, alpha, full, boxes = frames["master"]
    save(color, alpha, full, spec["width"], OUT / "unit-frame.webp")
    bare_color, bare_alpha, bare, bare_boxes = frames["bare"]
    # The bare frame in the portrait frame's pixels: its troughs as tall.
    def trough_height(parts):
        return parts["health"][3] - parts["health"][1]

    to_master = trough_height(boxes) / trough_height(bare_boxes)
    share = (bare[2] - bare[0]) * to_master / (full[2] - full[0])
    save(bare_color, bare_alpha, bare, round(spec["width"] * share), OUT / "unit-frame-bare.webp")
    # The frames with a second resource's trough, each as wide as its
    # one-resource form.
    two_color, two_alpha, two, two_boxes = frames["two"]
    bare_two_color, bare_two_alpha, bare_two, bare_two_boxes = frames["bare_two"]
    save(two_color, two_alpha, two, spec["width"], OUT / "unit-frame-two.webp")
    save(
        bare_two_color,
        bare_two_alpha,
        bare_two,
        round(spec["width"] * share),
        OUT / "unit-frame-bare-two.webp",
    )
    # The pre-shrunk ladder (`useFrameArt` in the page picks one per frame).
    ladder = OUT / "frame"
    ladder.mkdir(exist_ok=True)
    for old in ladder.glob("unit-frame*.webp"):
        old.unlink()
    for width in spec["ladder"]:
        for kind, (c, a, crop, wide) in {
            "": (color, alpha, full, width),
            "bare-": (bare_color, bare_alpha, bare, round(width * share)),
            "two-": (two_color, two_alpha, two, width),
            "bare-two-": (bare_two_color, bare_two_alpha, bare_two, round(width * share)),
        }.items():
            save(c, a, crop, wide, ladder / f"unit-frame-{kind}{width}.webp", sharpen=True)

    def pct(value, total):
        return f"{100 * value / total:.3f}%"

    def tall(crop):
        return (crop[3] - crop[1]) / (crop[2] - crop[0])

    def block(selector, crop, parts, share, frame_tall=None):
        x0, y0, x1, y1 = crop
        cw, ch = x1 - x0, y1 - y0
        share_text = f"{share:.4f}".rstrip("0").rstrip(".")
        lines = [f"{selector} {{", f"  --art-ratio: {cw} / {ch};", f"  --art-share: {share_text};"]
        # Its height as a share of its width, and the tallest of its kind's
        # forms (with and without a second trough): every frame keeps room
        # below it for the difference, so its size never changes with the
        # unit it shows.
        lines += [f"  --art-tall: {tall(crop):.5f};"]
        if frame_tall is not None:
            lines += [f"  --frame-tall: {frame_tall:.5f};"]
        for name, (bx0, by0, bx1, by1) in parts.items():
            lines += [
                f"  --{name}-x: {pct(bx0 - x0, cw)};",
                f"  --{name}-y: {pct(by0 - y0, ch)};",
                f"  --{name}-w: {pct(bx1 - bx0, cw)};",
                f"  --{name}-h: {pct(by1 - by0, ch)};",
            ]
        return lines + ["}"]

    lines = [
        "/* Where the unit frame art's parts sit, as fractions of the art: with",
        "   the portrait, and without it (`.bare`, narrower by --art-share);",
        "   and each with a second resource's trough (`.two-resources`). */",
    ]
    lines += block(
        ".unit-frame", full, {**boxes, "socket": spec["socket"]}, 1, max(tall(full), tall(two))
    )
    lines += block(".unit-frame.bare", bare, bare_boxes, share, max(tall(bare), tall(bare_two)))
    lines += block(".unit-frame.two-resources", two, {**two_boxes, "socket": spec["socket_two"]}, 1)
    lines += block(".unit-frame.bare.two-resources", bare_two, bare_two_boxes, share)
    write_css(STYLES / "unit-frame-art.css", lines)


def cast_bar():
    spec = CAST_BAR
    color, lum, alpha = cut_out(spec["master"])
    seed, limit = spec["trough"]
    tx0, ty0, tx1, ty1 = part_box(lum, seed, limit, "cast trough")
    crop = bbox(alpha > 0)
    x0, y0, x1, y1 = crop
    scale = save(color, alpha, crop, spec["width"], OUT / "cast-bar.webp")
    # The slices, in the prepared image's pixels: top, right, bottom, left.
    top, right = round((ty0 - y0) * scale), round((x1 - tx1) * scale)
    bottom, left = round((y1 - ty1) * scale), round((tx0 - x0) * scale)
    height = round(spec["width"] * (y1 - y0) / (x1 - x0))
    lines = [
        "/* The cast bar frame's 9-slice: where its dark trough begins, in the",
        "   prepared image's pixels, and the image's height. A bar of height H",
        "   draws each edge at (edge / height) x H. */",
        ":root {",
        f"  --cast-art-slice: {top} {right} {bottom} {left};",
        f"  --cast-art-height: {height};",
        f"  --cast-art-top: {top};",
        f"  --cast-art-right: {right};",
        f"  --cast-art-bottom: {bottom};",
        f"  --cast-art-left: {left};",
        "}",
    ]
    write_css(STYLES / "cast-bar-art.css", lines)


WINDOW_FRAME = {
    "master": "window-frame.png",
    # A 9-slice border: its gold corner ornaments reach `corner` master px in
    # from the frame's outer edge, its stone band is `stone` px thick, and
    # its middle (pure black in the master) is cleared.
    "corner": 176,
    "stone": 66,
    "centre": (512, 512),
    # Its stone is drawn about 11 CSS px thick: twice that for sharp screens.
    # The width the master's own frame would have; the prepared one is
    # larger, by its longer edges.
    "width": 360,
    # How far in from the outside an edge is taken (a little past the stone
    # band and its inner gold), and how far edge pieces fade into each other.
    "depth": 70,
    "overlap": 48,
    # The stone's mean brightness: top (lit from above), right, bottom, left.
    "light": (42, 38, 38, 38),
}


# The stone's hue: the interface's obsidian, a breath of violet.
STONE_TINT = np.array([0.965, 0.975, 1.06])


def side_strips(art, corner, depth):
    """The frame's four edges between its corners, each as (depth from the
    outside, along the edge, channel): top, right, bottom, left."""
    h, w = art.shape[:2]
    along = art[:, corner : w - corner]
    down = art[corner : h - corner].transpose(1, 0, 2)
    return [along[:depth], down[::-1][:depth], along[::-1][:depth], down[:depth]]


def even_strip(strip):
    """A strip as detail: each depth's pixels against that depth's own mean
    colour, with the slow drift along the edge taken out and the hardest
    chips held back. Returns (detail, mean colours)."""
    mean = strip.mean(axis=1, keepdims=True)
    light = strip.mean(axis=2)
    stone = light[14:54].mean(axis=0)
    reach = 45
    padded = np.pad(stone, reach, mode="reflect")
    kernel = np.hanning(2 * reach + 1)
    drift = np.convolve(padded, kernel / kernel.sum(), mode="valid") / stone.mean()
    detail = light / np.maximum(light.mean(axis=1, keepdims=True), 1) / drift
    detail = 1 + 0.7 * np.tanh((detail - 1) / 0.7)
    return detail / detail.mean(axis=1, keepdims=True), mean


def join(parts, overlap):
    """Strips of detail one after another, each fading into the next and the
    last into the first, so the whole repeats without a join."""
    total = sum(p.shape[1] - overlap for p in parts)
    out = np.zeros((parts[0].shape[0], total))
    ramp = np.linspace(0, 1, overlap)
    at = 0
    for part in parts:
        weight = np.ones(part.shape[1])
        weight[:overlap] = ramp
        weight[-overlap:] = 1 - ramp
        columns = (at + np.arange(part.shape[1])) % total
        np.add.at(out, (slice(None), columns), part * weight)
        at += part.shape[1] - overlap
    return out


def window_frame():
    spec = WINDOW_FRAME
    color, lum, alpha = cut_out(spec["master"])
    alpha[flood(lum, [spec["centre"]], BACKGROUND)] = 0.0
    x0, y0, x1, y1 = bbox(alpha > 0)
    color, alpha = color[y0:y1, x0:x1], alpha[y0:y1, x0:x1]
    h, w = alpha.shape
    corner, depth = spec["corner"], spec["depth"]
    # As painted, each edge gets darker along its length and repeats every
    # 100 px or so. Each side's new edge is all four painted edges in a row,
    # in the side's own colours, so a chip comes back only after a long way.
    evened = [even_strip(s) for s in side_strips(color, corner, depth)]
    opacity = [
        s.mean(axis=1, keepdims=True) for s in side_strips(alpha[..., None], corner, depth)
    ]
    sides, grounds = [], []
    for side, (_, mean) in enumerate(evened):
        parts = [evened[(side + k) % 4][0] for k in range(4)]
        # Every other one mirrored, so neighbouring sides read differently.
        parts = [p[:, ::-1] if (side + k) % 2 else p for k, p in enumerate(parts)]
        run = join(parts, spec["overlap"])
        level = spec["light"][side] / mean[14:54].mean()
        gain = np.ones((depth, 1, 1))
        gain[10:57] = level
        paint = mean.copy()
        paint[10:57] = paint[10:57].mean(axis=2, keepdims=True) * STONE_TINT
        grounds.append(paint * gain)
        sides.append(np.clip(run[..., None] * paint * gain, 0, 255))
    length = sides[0].shape[1]
    size = 2 * corner + length
    out = np.zeros((size, size, 3))
    clear = np.zeros((size, size))
    # The corners, their stone brought to the brightness of the edges it
    # meets; the gold as painted.
    gold = np.clip((color[..., 0] - color[..., 2] - 6) / 16, 0, 1)
    ys, xs = np.mgrid[0:corner, 0:corner]
    share = np.clip((xs - ys) / corner + 0.5, 0, 1)
    # Stone beside the slice line, just inside each corner: what the edge meets.
    near = 28
    strips = side_strips(color, corner - near, depth)
    masks = side_strips(1 - gold[..., None], corner - near, depth)
    for bottom in (0, 1):
        for right in (0, 1):
            flip = (slice(None, None, -1 if bottom else 1), slice(None, None, -1 if right else 1))
            level = []
            for side, end in ((2 if bottom else 0, right), (1 if right else 3, bottom)):
                span = slice(-near, None) if end else slice(0, near)
                stone, weight = strips[side][14:54, span], masks[side][14:54, span]
                here = (stone.mean(axis=2) * weight[..., 0]).sum() / weight.sum()
                level.append(spec["light"][side] / here)
            gain = level[0] ** share * level[1] ** (1 - share)
            part = color[flip][:corner, :corner]
            keep = gold[flip][:corner, :corner]
            stone = part.mean(axis=2, keepdims=True) * STONE_TINT * gain[..., None]
            keep = keep[..., None]
            out[flip][:corner, :corner] = np.clip(part * keep + stone * (1 - keep), 0, 255)
            clear[flip][:corner, :corner] = alpha[flip][:corner, :corner]
    span = slice(corner, corner + length)
    top, right, bottom, left = sides
    out[:depth, span], clear[:depth, span] = top, opacity[0][..., 0]
    out[::-1][:depth, span], clear[::-1][:depth, span] = bottom, opacity[2][..., 0]
    out[span, :depth], clear[span, :depth] = left.transpose(1, 0, 2), opacity[3][..., 0].T
    out[:, ::-1][span, :depth] = right.transpose(1, 0, 2)
    clear[:, ::-1][span, :depth] = opacity[1][..., 0].T
    scale = spec["width"] / w
    # Beside the slice line the corners' stone settles into the edge's own
    # colours from outside to inside, so no line shows where they meet.
    ramp = np.linspace(0, 1, 60)[None, :, None] ** 0.7
    for strip, ground in zip(side_strips(out, 0, depth), grounds, strict=True):
        for line in (strip, strip[:, ::-1]):
            stone = line[10:57, corner - 60 : corner]
            is_gold = np.clip((stone[..., :1] - stone[..., 2:] - 6) / 16, 0, 1)
            into = ramp * (1 - is_gold)
            stone[...] = stone * (1 - into) + ground[10:57] * into
    # Finer than the rest: near black, a coarser one turns the stone brown.
    whole = (0, 0, size, size)
    save(out, clear, whole, round(size * scale), OUT / "window-frame.webp", quality=96)
    lines = [
        "/* The window frame's 9-slice, in the prepared image's pixels. Its",
        "   corner slices (ornaments included) and its stone band's thickness,",
        "   then: a frame drawn with stone T px thick uses border widths of",
        "   slice / stone x T. Its edges repeat without a join. */",
        ":root {",
        f"  --window-art-slice: {round(spec['corner'] * scale)};",
        f"  --window-art-stone: {spec['stone'] * scale:.1f};",
        "}",
    ]
    write_css(ROOT / "web/src/styles/window-art.css", lines)


CURSOR = {
    "master": "cursor.png",
    # Faint glow specks below this alpha (of 255) don't count as the art.
    "alpha": 8,
    # The crystal's tip in the master's pixels: where a click lands.
    "tip": (313, 270),
    # Degrees clockwise: the art points further left than an arrow should.
    "turn": 15,
    # No taller: browsers drop a cursor over 32 px near the window's edge.
    "height": 32,
}


def cursor():
    spec = CURSOR
    master = Image.open(SOURCE / spec["master"]).convert("RGBA")
    turn = np.deg2rad(spec["turn"])
    from_mid = np.array(spec["tip"]) - np.array(master.size) / 2
    master = master.rotate(-spec["turn"], Image.BICUBIC, expand=True)
    tip = np.array(master.size) / 2 + (
        from_mid[0] * np.cos(turn) - from_mid[1] * np.sin(turn),
        from_mid[0] * np.sin(turn) + from_mid[1] * np.cos(turn),
    )
    alpha = np.asarray(master.getchannel("A"))
    x0, y0, x1, y1 = bbox(alpha > spec["alpha"])
    art = master.crop((x0, y0, x1, y1))
    scale = spec["height"] / (y1 - y0)
    for factor, name in ((1, "cursor.png"), (2, "cursor@2x.png")):
        height = spec["height"] * factor
        width = round(art.width * height / art.height)
        image = art.resize((width, height), Image.LANCZOS).filter(
            ImageFilter.UnsharpMask(1, 60, 2)
        )
        out = OUT / name
        image.save(out, "PNG", optimize=True)
        print(f"{out.relative_to(ROOT)}: {width}x{height}, {out.stat().st_size:,} bytes")
    tip_x = max(0, round((tip[0] - x0) * scale))
    tip_y = max(0, round((tip[1] - y0) * scale))
    lines = [
        "/* The game's cursor (assets/ui/cursor.png and its double for high-DPI",
        "   screens) with its click point at the crystal's tip, in CSS pixels;",
        "   the system arrow stands in if the image can't load. */",
        ":root {",
        f'  --cursor-game: url("../../../assets/ui/cursor.png") {tip_x} {tip_y}, auto;',
        "  --cursor-game-set:",
        '    image-set(url("../../../assets/ui/cursor.png") 1x, url("../../../assets/ui/cursor@2x.png") 2x) '
        f"{tip_x}",
        f"    {tip_y},",
        "    auto;",
        "}",
    ]
    write_css(ROOT / "web/src/styles/cursor-art.css", lines)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    parts = {f.__name__: f for f in (unit_frame, cast_bar, window_frame, cursor)}
    for name in sys.argv[1:] or parts:
        parts[name]()


if __name__ == "__main__":
    main()
