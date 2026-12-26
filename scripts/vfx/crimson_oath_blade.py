"""Make Crimson Oath's blade strip (ADR 0200) from one painting.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/crimson_oath_blade.py PAINTING.png

The painting is a flat piece of dark steel with a net of blood on it and an
empty groove down its middle. It is laid down four times, turned each time so
that no two neighbors are alike, and joined where they differ least. Into the
groove a line of signs is cut, drawn here (they are no script).

crimson-oath-color.png  its color, sRGB
crimson-oath-data.png   linear: R how high it stands, G the light in the cut signs,
                        B how deep the blood is on it (0: bare steel)
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter, label, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
JOIN = 220
SIZE = (768, 2400)
# The blade's own edges in the painting, and its rows for a square texel.
LEFT, RIGHT = 38, 732
LONG = 4560


def join(a, b):
    """`b` under `a`, over JOIN rows, along the path of least difference."""
    end, start = a[-JOIN:], b[:JOIN]
    cost = gaussian_filter(np.abs(end - start).sum(2), 1.5)
    best = cost.copy()
    for x in range(1, best.shape[1]):
        above = np.pad(best[:, x - 1], 1, constant_values=np.inf)
        best[:, x] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    y = int(np.argmin(best[12:-12, -1])) + 12
    path = []
    for x in range(best.shape[1] - 1, -1, -1):
        path.append(y)
        if x:
            low = max(y - 1, 0)
            y = low + int(np.argmin(best[low : y + 2, x - 1]))
    path = np.array(path[::-1])
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 8 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def near(mask, far):
    """Within `far` texels of `mask`."""
    return distance_transform_edt(~mask) <= far


def curve(points, n=24):
    """A smooth line through `points`."""
    p = np.array(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for k in range(1, len(p) - 2):
        t = np.linspace(0, 1, n, endpoint=False)[:, None]
        a, b, c, d = p[k - 1 : k + 3]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return np.vstack([*out, p[-2:-1]])


# Strokes in a cell -1 to 1 across and 0 to 1 down; (points, bent or straight).
SIGNS = [
    [([(-1, 0), (0, 0.4), (1, 0)], 0), ([(-1, 0.4), (0, 0.8), (1, 0.4)], 0)],
    [([(0, 0), (0.9, 0.5), (0, 1), (-0.9, 0.5), (0, 0)], 0)],
    [([(0.7, 0), (-0.6, 0.2), (-0.7, 0.6), (0.3, 0.7), (0.5, 0.4), (-0.1, 0.3)], 1), ([(0.3, 0.7), (0.1, 1)], 0)],
    [([(0.2, 0), (-0.8, 0.45), (0.2, 0.55), (0.8, 0.7), (-0.1, 1)], 1)],
    [([(-0.8, 0.1), (0.1, 0.0), (0.7, 0.35), (0, 0.6), (0, 1)], 1), ([(-0.8, 0.6), (0, 0.6)], 0)],
    [([(-0.8, 0), (-0.8, 0.6), (0, 1), (0.8, 0.6), (0.8, 0)], 0), ([(0, 0.1), (0, 0.55)], 0)],
    [([(0.8, 0), (0, 0.35), (0.8, 0.7)], 0), ([(-0.8, 0.3), (0, 0.35), (0, 1)], 0)],
    [([(-0.3, 0), (0.7, 0.2), (0.2, 0.5), (-0.7, 0.75), (0.3, 1)], 1), ([(-0.7, 0.3), (-0.2, 0.5)], 0)],
    [([(0, 0), (0.6, 0.3), (0, 0.5), (-0.6, 0.7), (0, 1)], 1), ([(0, 0), (-0.6, 0.3), (0, 0.5)], 1)],
]


def signs(wide, long, rng):
    """How deep the cut is at each texel, 0 to 1."""
    big = 2
    image = Image.new("L", (wide * big, long * big))
    draw = ImageDraw.Draw(image)
    middle, half = wide * big * 0.497, wide * big * 0.098
    y, last = 0.0, []
    while y < long * big - 60:
        kind = int(rng.choice([k for k in range(len(SIGNS)) if k not in last]))
        last = [*last[-3:], kind]
        tall = half * rng.uniform(2.1, 3.0)
        bright = int(255 * rng.choice([0.45, 0.7, 1.0, 1.0]))
        if y + tall > long * big:
            break
        for points, bent in SIGNS[kind]:
            line = curve(points) if bent else np.vstack(
                [np.linspace(a, b, 24, endpoint=False) for a, b in zip(points, points[1:])] + [points[-1:]])
            for k, (x, down) in enumerate(line):
                t = k / (len(line) - 1)
                r = half * 0.105 * (0.45 + 0.75 * min(1, 5 * min(t, 1 - t))) * rng.uniform(0.9, 1.1)
                cx, cy = middle + x * half, y + down * tall
                draw.ellipse([cx - r, cy - r * 1.2, cx + r, cy + r * 1.2], fill=bright)
        y += tall * rng.choice([1.1, 1.25, 1.5, 1.9])
    cut = np.asarray(image.resize((wide, long), Image.LANCZOS), np.float32) / 255
    # A hand cut them: no line is quite true.
    rows, columns = np.mgrid[0:long, 0:wide].astype(np.float32)
    warp = [gaussian_filter(rng.standard_normal(cut.shape), 9, mode="wrap") * 38 for _ in range(2)]
    return map_coordinates(cut, [rows + warp[0], columns + warp[1]], order=1, mode="constant")


def main():
    rng = np.random.default_rng(7)
    art = Image.open(sys.argv[1]).convert("RGB").crop((LEFT, 0, RIGHT, 1376))
    art = art.resize((768, round(1376 * 768 / art.width)), Image.LANCZOS)
    art = np.asarray(art, np.float32) / 255
    turns = [art, art[:, ::-1], art[::-1], art[::-1, ::-1]]
    strip = turns[0]
    for turn in turns[1:] + turns[:1]:
        strip = join(strip, turn)
    half = art.shape[0] // 2
    strip = strip[half : strip.shape[0] - (art.shape[0] - half)]
    print("rows", strip.shape[0], "of", LONG)
    strip = np.asarray(Image.fromarray((strip * 255 + 0.5).astype(np.uint8)).resize((768, LONG), Image.LANCZOS), np.float32) / 255

    wrap = ("wrap", "nearest")
    light = strip @ np.array([0.3, 0.55, 0.15], np.float32)
    red = strip[..., 0] - strip[..., 1:].max(2)
    # The blood: red and dark, with the pale reflections painted on it.
    rust = strip[..., 1] - strip[..., 2]
    body = ((red > 0.05) & (light < 0.3) & (rust < 0.035)) | (gaussian_filter(light, 2) < 0.055)
    body = near(~near(~body, 1.5), 1.5)
    pale = (strip[..., 2] - strip[..., 1] > 0.018) & (light > 0.25) & near(body, 34)
    body = near(~near(~(body | pale), 2), 2)
    body = ~near(~near(body, 9), 5)
    # Only what hangs together: no crumbs.
    parts, _ = label(body)
    body = (np.bincount(parts.ravel()) > 260)[parts] & body
    # Only the thick strands of the net are kept, and drawn thinner: a few run
    # over the steel. What lay under the others is filled from other places.
    drawn = near(body, 5)
    lot = gaussian_filter(rng.standard_normal(body.shape), (170, 110), mode=wrap)
    lot = (lot - lot.min()) / np.ptp(lot)
    body = distance_transform_edt(body) > 3.5 + 34 * np.clip((lot - 0.46) / 0.16, 0, 1)
    parts, _ = label(body)
    body = (np.bincount(parts.ravel()) > 900)[parts] & body
    print("blood on", round(float(body.mean()), 3), "of it, painted", round(float(drawn.mean()), 3))
    left = drawn.copy()
    for turn in (np.s_[:, ::-1], np.s_[::-1], np.s_[::-1, ::-1]):
        for down in (0, 700, 1500, 2300, 3100, 3900):
            other = np.roll(strip[turn], down, 0)
            free = left & ~np.roll(drawn[turn], down, 0)
            soft = np.clip(gaussian_filter(free.astype(np.float32), 2) * 2, 0, 1)[..., None] * free[..., None]
            strip = strip * (1 - soft) + other * soft
            left &= ~free
    light = strip @ np.array([0.3, 0.55, 0.15], np.float32)
    deep = distance_transform_edt(body)
    dome = np.clip(deep / 22, 0, 1)
    dome = gaussian_filter(np.sqrt(1 - (1 - dome) ** 2), 2.0, mode=wrap)
    wet = gaussian_filter(body.astype(np.float32), 1.3, mode=wrap)

    # The steel darker, its bare edges worn and not white.
    # Even all over: the pieces, and the groove's two sides, were lit apart.
    dry = 1 - wet
    slow = gaussian_filter(light * dry, 45, mode=wrap) / np.maximum(gaussian_filter(dry, 45, mode=wrap), 0.05)
    even = gaussian_filter(light * dry, (30, 9), mode=wrap) / np.maximum(gaussian_filter(dry, (30, 9), mode=wrap), 0.05)
    gray = strip.mean(2, keepdims=True)
    steel = (gray + (strip - gray) * 0.12) / np.maximum(0.3 * slow + 0.7 * even, 0.05)[..., None]
    # Forged and ground, not bark: a third of the painted pits.
    steel = 0.31 * np.clip(1 + 0.34 * (steel - 1), 0.45, 1.6)
    # The ground edges a little brighter.
    side = np.abs(np.linspace(-1, 1, 768))[None, :, None]
    steel = np.clip(steel, 0, 0.62) * (1 + 0.3 * np.clip((side - 0.86) / 0.05, 0, 1))
    # Its own color by how deep it is: the reflections come from the game.
    blood = np.array([0.42, 0.010, 0.014]) * (1 - dome[..., None]) + np.array([0.12, 0.003, 0.006]) * dome[..., None]
    grain = np.clip(gaussian_filter(red, 1, mode=wrap) / 0.25, 0, 1)[..., None]
    blood = blood * (0.75 + 0.6 * grain)
    color = steel * (1 - wet[..., None]) + blood * wet[..., None]

    # The signs lie under the blood that has run over them.
    cut = signs(768, LONG, rng)
    bare = 1 - 0.85 * gaussian_filter(np.clip(dome * 1.6, 0, 1), 1.5, mode=wrap)
    rough = np.clip(0.78 + gaussian_filter(rng.standard_normal(cut.shape), 5, mode="wrap") * 4.2, 0.35, 1.15)
    close = gaussian_filter(cut, 7, mode=wrap)
    wide = gaussian_filter(cut, 24, mode=wrap)
    glow = np.clip((cut * rough + 0.30 * close + 0.30 * wide) * bare, 0, 1)

    fine = light - gaussian_filter(light, 12, mode=wrap)
    height = 0.3 + 0.35 * fine * (1 - wet) + 0.55 * dome - 0.10 * gaussian_filter(cut, 1.5, mode=wrap) * (1 - wet)

    def save(picture, name):
        picture = Image.fromarray((np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8))
        picture.resize(SIZE, Image.LANCZOS).save(OUT / f"crimson-oath-{name}.png", optimize=True)

    save(color, "color")
    save(np.dstack([height, glow, wet * (0.35 + 0.65 * dome)]), "data")


main()
