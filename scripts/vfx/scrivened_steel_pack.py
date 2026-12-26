"""Make Scrivened Steel's paintings (ADR 0200): signs cut into blackened steel.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/scrivened_steel_pack.py STEEL.png

STEEL.png is a flat piece of scorched steel, a ground edge on its left and
right. The signs are invented here, stroke by stroke, and are no alphabet's.

Both strips are cut in two halves side by side, the second going on where the
first ends, so that no sign comes twice on one blade.

scrivened-steel-color.png  the steel, sRGB: soot and heat tint round the cuts
scrivened-steel-data.png   linear: R height; G how deep in a cut (over 0.5) or
                           how near one (under it); B when along its row
                           the pen comes by, 0 to 1
scrivened-steel-air.png    4 x 2 burnt scraps of metal, straight and torn: R what
                           still glows, G how the light lies on it, B its body
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
SIZE = (768, 2400)
JOIN = 170
# One half's length on the blade, in blade widths (blade.rs); rows of signs in
# both halves together (the shader's ROWS is of one half).
LONG = 2400 / 768 * 1.9
ROWS = 18
# Each a list of strokes, each stroke the points it runs through: across
# -0.5 to 0.5, along 0 to 1. Chisel marks, no alphabet's.
SIGNS = [
    [[(-.4, .3), (-.28, .8), (.1, .94)], [(.36, .7), (.02, .5)], [(-.12, .1), (.3, .26)]],
    [[(-.36, .9), (-.1, .56)], [(.02, .98), (.22, .6)], [(-.38, .36), (-.3, .06), (.12, .16)], [(.24, .3), (.4, .08)]],
    [[(.4, .92), (-.3, .74), (-.38, .4)], [(.3, .52), (-.02, .16)]],
    [[(-.4, .5), (-.3, .88), (.36, .7)], [(-.2, .36), (.02, .02)], [(.3, .3), (.2, .1)]],
    [[(.1, .98), (-.2, .66), (.16, .44)], [(.36, .72), (.4, .36)], [(-.36, .26), (.06, .08)]],
    [[(-.4, .12), (.14, .3), (.02, .68)], [(-.3, .94), (.34, .86)]],
    [[(.38, .06), (.22, .5), (-.24, .58)], [(-.38, .3), (-.16, .1)], [(-.1, .92), (.3, .8)]],
    [[(-.38, .84), (.06, .64), (-.12, .28)], [(.24, .96), (.38, .58)], [(.12, .16), (.4, .04)]],
    [[(-.2, .04), (-.36, .46)], [(.1, .14), (-.06, .6)], [(.38, .2), (.24, .7), (-.14, .92)]],
    [[(.4, .08), (.28, .42), (-.38, .3)], [(-.24, .94), (.0, .62)], [(.36, .9), (.24, .66)]],
    [[(-.4, .98), (-.26, .56), (.2, .6), (.36, .24)], [(-.3, .2), (.04, .3)]],
    [[(.3, .98), (.06, .76), (.34, .52)], [(-.14, .9), (-.38, .52)], [(-.26, .16), (.38, .14)]],
    [[(-.1, .02), (.3, .32), (.2, .74)], [(-.4, .5), (-.06, .66)], [(-.34, .96), (-.12, .84)]],
    [[(-.38, .7), (.4, .88)], [(-.18, .5), (.28, .4), (.36, .06)], [(-.4, .24), (-.2, .02)]],
    [[(.2, .02), (-.3, .16), (-.36, .6)], [(.38, .34), (-.02, .44)], [(.0, .96), (.36, .68)]],
    [[(.4, .78), (.0, .96), (-.4, .72)], [(.12, .6), (-.1, .36)], [(-.3, .06), (.34, .2)]],
    [[(-.28, .98), (-.4, .6)], [(-.02, .86), (-.14, .4), (.3, .16)], [(.38, .8), (.22, .5)]],
    [[(-.4, .4), (-.1, .04)], [(.4, .5), (.04, .4)], [(-.34, .72), (-.24, .94), (.36, .84)]],
    [[(.34, .1), (-.16, .3), (.1, .56)], [(-.4, .76), (.38, .94)]],
    [[(-.36, .06), (-.22, .5), (-.4, .9)], [(.02, .24), (.36, .4)], [(.32, .66), (.0, .84)]],
    [[(.38, .98), (.28, .6), (-.1, .7)], [(-.38, .5), (.02, .28), (-.1, .02)]],
    [[(-.4, .86), (-.02, .7)], [(.3, .96), (.14, .56), (.4, .3)], [(-.3, .44), (-.06, .12)]],
    [[(-.12, .98), (.3, .84)], [(-.4, .66), (.04, .5), (-.2, .2)], [(.18, .06), (.4, .3)]],
    [[(.0, .3), (.4, .1)], [(-.4, .2), (-.24, .64), (.2, .56)], [(-.1, .82), (.36, .96)]],
    [[(-.34, .4), (.06, .56), (.4, .44)], [(.2, .94), (-.2, .8)], [(-.06, .06), (.24, .24)]],
    [[(.36, .74), (-.12, .62), (-.38, .94)], [(-.4, .3), (-.04, .36)], [(.1, .3), (.34, .02)]],
]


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
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 10 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def strip(piece):
    """The piece and its mirror image (left for right), going round."""
    turn = piece[:, ::-1]
    whole = join(join(piece, turn), piece)
    half = piece.shape[0] // 2
    whole = whole[half : whole.shape[0] - (piece.shape[0] - half)]
    page = Image.fromarray((whole.clip(0, 1) * 255 + 0.5).astype(np.uint8))
    return np.asarray(page.resize(SIZE, Image.LANCZOS), np.float32) / 255


def noise(shape, size, seed):
    """Soft noise about 0, spread 1, going round downward; `size` in pixels."""
    raw = np.random.default_rng(seed).standard_normal(shape).astype(np.float32)
    soft = gaussian_filter(raw, size, mode=("wrap", "nearest"))
    return soft / soft.std()


def run(points, steps=70):
    """A smooth line through `points`."""
    p = np.array([points[0], *points, points[-1]], np.float32)
    out = []
    for k in range(1, len(p) - 2):
        t = np.linspace(0, 1, steps, endpoint=False)[:, None]
        a, b, c, d = p[k - 1 : k + 3]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return np.vstack([*out, p[-1:]])


def strokes(sign, rng):
    """Points along a sign (across, along), half how wide the cut is there,
    and when the pen is there. A bad hand: it shakes, digs in and slips out."""
    at, wide, when = [], [], []
    done, every = 0.0, sum(len(s) + 1 for s in sign)
    for stroke in sign:
        line = run(stroke)
        t = np.linspace(0, 1, len(line))
        # Hacked rather than drawn: nearly straight from point to point.
        corners = np.linspace(0, len(stroke) - 1, len(line))
        hard = np.stack([np.interp(corners, range(len(stroke)), np.array(stroke)[:, k]) for k in (0, 1)], 1)
        line = line * 0.4 + hard * 0.6
        line = line + gaussian_filter(rng.standard_normal(line.shape), (8, 0)) * 0.04
        # A wedge: it goes in wide and comes out as a scratch.
        dig = np.minimum(0.35 + t / 0.07, 1) * (0.2 + 0.95 * (1 - t) ** 0.75)
        dig *= 1 + 0.5 * gaussian_filter(rng.standard_normal(len(t)), 7)
        at.append(line)
        wide.append(0.038 * dig * rng.uniform(0.85, 1.2))
        when.append((done + t * len(stroke)) / every)
        done += len(stroke) + 1
    return np.vstack(at), np.concatenate(wide), np.concatenate(when)


def main():
    rng = np.random.default_rng(41)
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    steel = strip(piece[:, int(0.004 * piece.shape[1]) : int(0.982 * piece.shape[1])])
    w, h = SIZE[0] // 2, SIZE[1] * 2
    page = Image.fromarray((steel * 255 + 0.5).astype(np.uint8)).resize((w, SIZE[1]), Image.LANCZOS)
    steel = np.tile(np.asarray(page, np.float32) / 255, (2, 1, 1))
    # Rows of one sign or of two small ones, in two loose columns, uneven.
    pitch = 2 * LONG / ROWS
    pairs = {1, 3, 6, 8, 11, 12, 14, 17}
    at, wide, when, gone = [], [], [], []
    left = iter(SIGNS)
    for row in range(ROWS):
        both = row in pairs
        lean = -1 if row % 3 == 1 else 1
        for k in range(1 + both):
            p, r, t = strokes(next(left), rng)
            size = rng.uniform(0.5, 0.62) if both else rng.uniform(0.6, 0.95)
            turn = rng.uniform(-0.3, 0.3)
            p = (p - (0, 0.5)) * (size * 0.8, size * pitch)
            p = p @ np.array([[np.cos(turn), np.sin(turn)], [-np.sin(turn), np.cos(turn)]])
            side = (0.23 + rng.uniform(-0.02, 0.03)) * (-1) ** k if both else (0.98 - size) * 0.42
            place = (row + 0.5) * pitch + (1 - size) * pitch * rng.uniform(-0.36, 0.36)
            at.append(p + (0.5 + lean * side, place))
            wide.append(r * (0.6 + 0.5 * size))
            when.append((k + t) / (1 + both))
            # Some are half worn away.
            gone.append(np.full(len(t), rng.uniform(0.7, 1) if rng.random() < 0.36 else rng.uniform(0, 0.2)))
    at, wide, when, gone = np.vstack(at), *map(np.concatenate, (wide, when, gone))
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    spots = np.dstack([(x + 0.5) / w, (y + 0.5) / h * 2 * LONG]).reshape(-1, 2)
    far, near = cKDTree(at).query(spots, k=6)
    far, near = far.reshape(h, w, 6), near.reshape(h, w, 6)
    rough = noise((h, w), (1.5, 2.6), 5) * 0.0028 + noise((h, w), (7, 13), 6) * 0.0035
    share = far / wide[near]
    best = np.argmin(share, 2)[..., None]
    out = np.take_along_axis(far, best, 2)[..., 0] - np.take_along_axis(wide[near], best, 2)[..., 0] + rough
    half = np.take_along_axis(wide[near], best, 2)[..., 0]
    worn = gone[np.take_along_axis(near, best, 2)[..., 0]]
    out += worn * half * np.clip(0.55 + 0.8 * noise((h, w), (16, 16), 13), 0, 1.7)
    order = when[np.take_along_axis(near, best, 2)[..., 0]]
    # Under 0.5 outside, over it down to the bottom of the cut.
    deep = np.where(out < 0, 0.5 + 0.5 * np.clip(-out / half, 0, 1), 0.5 * np.exp(-out / 0.036))

    # The painting's own heat tint, calmer.
    c = steel.mean(2, keepdims=True) + 0.6 * (steel - steel.mean(2, keepdims=True))
    light = c @ np.array([0.3, 0.5, 0.2], np.float32)
    fine = light - gaussian_filter(light, 10, mode=("wrap", "nearest"))
    cut = np.clip(-out / half, 0, 1)
    ragged = 0.6 + 0.4 * np.clip(noise((h, w), (5, 9), 7) * 0.8 + 0.5, 0, 1.6)
    lip = np.exp(-((out - 0.011) / 0.011) ** 2) * ragged
    height = 0.52 + 1.1 * fine * (cut <= 0) + 0.17 * lip - 0.5 * np.sqrt(cut)
    # Coals and clinker in the bottom of a cut.
    clinker = np.clip(0.5 + 0.3 * noise((h, w), (3, 4.5), 11) + 0.14 * noise((h, w), (1.2, 1.8), 12), 0, 1)
    height = np.where(cut > 0, height * 0.75 + 0.3 * (clinker - 0.35) * np.clip(cut * 4, 0, 1), height)
    # Round the cuts: straw, then violet, then blue; soot over it in blots.
    blot = np.clip(0.5 + 0.55 * noise((h, w), (26, 40), 8), 0, 1)
    tint = np.ones_like(c)
    for where, across, hue in [(0.03, 0.022, (1.5, 1.1, 0.7)), (0.07, 0.026, (1.0, 0.8, 1.1)), (0.12, 0.04, (0.7, 0.98, 1.42))]:
        much = np.exp(-((out + 0.012 * noise((h, w), (9, 15), 9) - where) / across) ** 2) * (1 - blot)
        tint += much[..., None] * (np.array(hue) - 1)
    soot = 1 - 0.72 * np.exp(-np.clip(out, 0, None) / 0.05) * (0.35 + 0.65 * blot)
    color = c * 0.95 * tint * soot[..., None]
    color *= 1 + 1.5 * (lip * (0.35 + np.clip(noise((h, w), (3, 3), 10), 0, 2) * 0.5))[..., None]
    char = np.array([0.055, 0.045, 0.045]) * (1 + 3 * np.clip(fine, -0.1, 0.2))[..., None]
    inside = np.clip(cut * 5, 0, 1)[..., None]
    color = color * (1 - inside) + char * inside
    save(np.hstack(np.vsplit(color, 2)), "color")
    save(np.hstack(np.vsplit(np.dstack([height, deep, order]), 2)), "data")
    scraps(rng)


def scraps(rng):
    """Burnt slivers and scraps of metal, 256 px each: straight, torn."""
    page = np.zeros((512, 1024, 3), np.float32)
    y, x = np.mgrid[0:256, 0:256].astype(np.float32) - 127.5
    # Half its width at its middle, for slivers first, then broader scraps.
    for k, thick in enumerate([9, 13, 17, 22, 30, 40, 26, 52]):
        long = 112 if thick < 30 else 84
        # Straight breaks: a few half-planes about the middle.
        out = np.full((256, 256), -1e9, np.float32)
        for side in (-1, 1):
            for part in (-1, 1):
                slope = part * rng.uniform(0.35, 1.0) * thick / long
                out = np.maximum(out, (side * x + slope * y - thick * rng.uniform(0.7, 1.1)) / np.hypot(1, slope))
            slope = rng.uniform(-1.1, 1.1)
            out = np.maximum(out, (side * y + slope * x - long * rng.uniform(0.75, 1)) / np.hypot(1, slope))
        # Bent and gnawed, no two sides alike; a bite out of one of them.
        gnawed = noise((256, 256), 17, 90 + k)
        out += gnawed * thick * 0.3 + np.abs(noise((256, 256), 8, 100 + k)) * thick * 0.22
        bite = thick * rng.uniform(0.2, 0.7), rng.uniform(-0.5, 0.5) * long
        out = np.maximum(out, thick * 0.5 - np.abs(x - bite[0] - thick * 0.6) - 0.7 * np.abs(y - bite[1]))
        out += np.abs(noise((256, 256), 5, 60 + k)) * 2.6 + noise((256, 256), 1.6, 80 + k) * 0.9 - 1
        shape = np.clip(0.5 - out / 1.6, 0, 1)
        inner = distance_transform_edt(shape > 0.5)
        lean = np.clip(0.75 + 0.7 * (np.cos(1.3 * k) * x + np.sin(1.3 * k) * y) / 90, 0.25, 1.4)
        # Here a bright coal, there nothing: never an even line round it.
        coals = np.clip(0.4 + 0.7 * noise((256, 256), 12, 110 + k), 0, 1.5)
        hot = shape * (np.exp(-inner / 3.2) + 0.6 * np.exp(-inner / 9)) * lean * coals
        fold = noise((256, 256), 15, 75 + k) * 1.4 + 0.12 * noise((256, 256), 3, 77 + k)
        slope = np.gradient(fold, axis=0) * 7 + np.gradient(fold, axis=1) * 5
        lit = np.clip(0.4 + slope * 0.5, 0.05, 1) * shape
        top, left = (k // 4) * 256, (k % 4) * 256
        page[top : top + 256, left : left + 256] = np.dstack([hot, lit, shape])
    save(page, "air")


def save(page, part):
    Image.fromarray((page.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"scrivened-steel-{part}.png", optimize=True)


if __name__ == "__main__":
    main()
