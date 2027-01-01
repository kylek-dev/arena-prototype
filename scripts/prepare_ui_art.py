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
  master has its own transparency and smooth edges, which are evened in
  brightness and stretched, so no window shows a repeat.
- The combat mark (ADR 0202) is drawn some 34 px wide, where the master's
  swords would be a dark smudge: the inside of its rim is drawn
  larger, its steel and glow brighter, the stone round it narrower (``combat-mark.webp``).
- The loading bar's frame has its own transparency: cropped to the art, in
  the sizes of ``LOADING_BAR``. Its opening, where the fill shows, is measured
  into ``web/src/ui/loading-bar-art.css``.
- The hub's loading picture only loses the cross on its gable (the game shows
  none), painted over with the sky beside it.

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
    # The user's art of 2026-12-23: smooth polished stone, its middle already
    # transparent.
    "master": "window-frame-clean.png",
    # A 9-slice border: its gold corner ornaments reach `corner` master px in
    # from the frame's outer edge; `depth` is the whole band with both gold
    # lines, and `stone` is what its thickness on screen counts as.
    "corner": 385,
    "depth": 138,
    "stone": 142,
    # The stone's brightness, and how much of the painted slow light and dark
    # along the frame stays: enough to look lit, too little for a side to
    # begin bright and end dark.
    "light": 38,
    "keep": 0.25,
    "reach": 110,
    # Its stone is drawn about 11 CSS px thick: twice that for sharp screens.
    "width": 360,
}


# The stone's hue: the interface's obsidian, a breath of violet.
STONE_TINT = np.array([0.965, 0.975, 1.06])


def blur(field, reach):
    """A soft two-way blur, `reach` px to each side."""
    kernel = np.hanning(2 * reach + 1)
    kernel /= kernel.sum()
    for axis in (0, 1):
        field = np.apply_along_axis(lambda v: np.convolve(v, kernel, mode="same"), axis, field)
    return field


def window_frame():
    spec = WINDOW_FRAME
    art = np.asarray(Image.open(SOURCE / spec["master"]).convert("RGBA")).astype(float)
    color, alpha = art[..., :3], art[..., 3] / 255
    x0, y0, x1, y1 = bbox(alpha > 0.5)
    color, alpha = color[y0:y1, x0:x1], alpha[y0:y1, x0:x1]
    h, w = alpha.shape
    ys, xs = np.mgrid[0:h, 0:w]
    inward = np.minimum(np.minimum(xs, w - 1 - xs), np.minimum(ys, h - 1 - ys))
    # The band itself is solid; the cut-out left it a little see-through.
    alpha = np.where(inward < spec["depth"] - 6, 1.0, alpha)
    # Stone, not gold: what is evened. On a quarter of the pixels, since the
    # drift it takes out is slow.
    gold = np.clip((color[..., 0] - color[..., 2] - 6) / 16, 0, 1)
    stone = (1 - gold) * (inward > 24) * (inward < 112)
    light = color.mean(axis=2)
    few = (slice(None, None, 4), slice(None, None, 4))
    weight = blur(stone[few], spec["reach"] // 4)
    drift = blur((light * stone)[few], spec["reach"] // 4) / np.maximum(weight, 1e-6)
    drift = np.where(weight > 1e-3, drift, spec["light"])
    drift = Image.fromarray(drift.astype(np.float32)).resize((w, h), Image.BILINEAR)
    gain = (spec["light"] / np.maximum(np.asarray(drift), 1)) ** (1 - spec["keep"])
    # The hue settles on the interface's obsidian; the gold stays as painted.
    even = light[..., None] * STONE_TINT * gain[..., None]
    color = np.clip(color * gold[..., None] + even * (1 - gold[..., None]), 0, 255)
    save(color, alpha, (0, 0, w, h), spec["width"], OUT / "window-frame.webp", quality=96)
    scale = spec["width"] / w
    lines = [
        "/* The window frame's 9-slice, in the prepared image's pixels. Its",
        "   corner slices (ornaments included) and its stone band's thickness,",
        "   then: a frame drawn with stone T px thick uses border widths of",
        "   slice / stone x T. Its smooth edges stretch, so nothing repeats. */",
        ":root {",
        f"  --window-art-slice: {round(spec['corner'] * scale)};",
        f"  --window-art-stone: {round(spec['stone'] * scale, 1):g};",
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
    x, y = (max(0, round((t - o) * scale)) for t, o in zip(tip, (x0, y0)))
    print(f"click point {x} {y}: TIP in build_cursors.py, which makes its states; run it next")


COMBAT_MARK = {
    "master": "combat-mark.png",
    # In the master's pixels: the middle, the inside of the inner rim, and
    # how far out that is drawn. The stone from there to `ring` is drawn
    # narrower by as much, so the swords grow and stay whole.
    "middle": (516, 516),
    "radius": 306,
    "drawn": 360,
    "ring": 440,
    # Brighter steel and glow on a ground left as dark: 1 is as painted.
    "gamma": 1.12,
    "gain": 1.95,
    # Three times its size on a frame, for sharp screens and larger parts.
    "width": 104,
}


def sample(field, x, y):
    """`field` (h, w, channels) between its pixels, at x and y."""
    x0 = np.clip(np.floor(x).astype(int), 0, field.shape[1] - 2)
    y0 = np.clip(np.floor(y).astype(int), 0, field.shape[0] - 2)
    u, v = (x - x0)[..., None], (y - y0)[..., None]
    top = field[y0, x0] * (1 - u) + field[y0, x0 + 1] * u
    low = field[y0 + 1, x0] * (1 - u) + field[y0 + 1, x0 + 1] * u
    return top * (1 - v) + low * v


def combat_mark():
    spec = COMBAT_MARK
    color, _, alpha = cut_out(spec["master"])
    (mx, my), radius, drawn, ring = (spec[k] for k in ("middle", "radius", "drawn", "ring"))
    y, x = np.mgrid[0 : color.shape[0], 0 : color.shape[1]].astype(np.float64)
    far = np.maximum(np.hypot(x - mx, y - my), 1e-6)
    back = np.interp(far, (0, drawn, ring, 2000), (0, radius, ring, 2000)) / far
    color = sample(color, mx + (x - mx) * back, my + (y - my) * back)
    lit = 255 * np.clip((color / 255) ** spec["gamma"] * spec["gain"], 0, 1)
    inside = np.clip((drawn - far) / 6, 0, 1)[..., None]
    color = color * (1 - inside) + lit * inside
    save(color, alpha, bbox(alpha > 0), spec["width"], OUT / "combat-mark.webp", sharpen=True)


LOADING_BAR = {
    "master": "loading-bar.png",
    # Drawn up to 900 CSS px wide; the small one is for panels.
    "widths": (900, 1800),
}


def loading_bar():
    spec = LOADING_BAR
    image = Image.open(SOURCE / spec["master"]).convert("RGBA")
    alpha = np.asarray(image)[..., 3]
    x0, y0, x1, y1 = bbox(alpha > 8)
    h, w = alpha.shape

    def opening(line, middle):
        """The clear run round `middle`, in from the frame on both sides."""
        solid = np.flatnonzero(line >= 128)
        return solid[solid < middle].max() + 1, solid[solid > middle].min()

    left, right = opening(alpha[h // 2], w // 2)
    top, bottom = opening(alpha[:, w // 2], h // 2)
    flat = opening(alpha[top + 3], w // 4)[0]
    wide, tall = x1 - x0, y1 - y0
    art = image.crop((x0, y0, x1, y1))
    for width in spec["widths"]:
        out = OUT / f"loading-bar-{width}.webp"
        small = art.resize((width, round(width * tall / wide)), Image.LANCZOS)
        small.save(out, "WEBP", quality=QUALITY, method=6)
        print(f"{out.relative_to(ROOT)}: {small.size}, {out.stat().st_size:,} bytes")
    css = ROOT / "web/src/ui/loading-bar-art.css"
    css.write_text(f"""/* Generated by scripts/prepare_ui_art.py from the art's master.
   Do not edit. */
/* The loading bar's frame: its shape, its opening as shares of it, and how
   far along the opening its slanted ends reach. */
:root {{
  --loading-art-ratio: {wide} / {tall};
  --loading-art-left: {100 * (left - x0) / wide:.3f}%;
  --loading-art-right: {100 * (x1 - right) / wide:.3f}%;
  --loading-art-top: {100 * (top - y0) / tall:.3f}%;
  --loading-art-bottom: {100 * (y1 - bottom) / tall:.3f}%;
  --loading-art-slant: {100 * (flat - left) / (right - left):.3f}%;
}}
""")
    print(f"{css.relative_to(ROOT)}")


LOADING_HUB = {
    "master": "loading-hub.jpg",
    # The gable's cross, in the master's pixels.
    "cross": (1468, 126, 1502, 161),
    "widths": (1344, 2688),
}


def loading_hub():
    spec = LOADING_HUB
    image = Image.open(SOURCE / spec["master"]).convert("RGB")
    x0, y0, x1, y1 = spec["cross"]
    # The sky beside it, blended in at the edges.
    sky = image.crop((x1 + 4, y0, x1 + 4 + x1 - x0, y1))
    seam = Image.new("L", sky.size, 0)
    seam.paste(255, (4, 4, sky.width - 4, sky.height))
    image.paste(sky, (x0, y0), seam.filter(ImageFilter.GaussianBlur(2)))
    for width in spec["widths"]:
        out = OUT / f"loading-hub-{width}.webp"
        small = image.resize((width, round(width * image.height / image.width)), Image.LANCZOS)
        small.save(out, "WEBP", quality=84, method=6)
        print(f"{out.relative_to(ROOT)}: {small.size}, {out.stat().st_size:,} bytes")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    parts = {f.__name__: f for f in (
        unit_frame, cast_bar, window_frame, cursor, combat_mark, loading_bar, loading_hub
    )}
    for name in sys.argv[1:] or parts:
        parts[name]()


if __name__ == "__main__":
    main()
