"""Make Scrivened Steel's paintings (ADR 0200): signs cut into blackened steel.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/scrivened_steel_pack.py STEEL.png

STEEL.png is a flat piece of scorched steel, a ground edge on its left and
right. The signs are invented here, stroke by stroke, and are no alphabet's.

scrivened-steel-color.png  the steel, sRGB: soot and heat tint round the cuts
scrivened-steel-data.png   linear: R height; G how deep in a cut (over 0.5) or
                           how near one (under it); B when along its sign the
                           pen comes by, 0 to 1
scrivened-steel-air.png    4 x 2 burnt scraps in the shape of strokes: R what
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
# The strip's length on the blade, in blade widths (blade.rs), and its signs.
LONG = 2400 / 768 * 1.9
# Each a list of strokes, each stroke the points it runs through: across the
# blade -0.5 to 0.5, along it 0 to 1. Drawn in this order.
SIGNS = [
    [[(-.41, .36), (-.34, .74), (-.02, .96), (.36, .86)], [(.38, .62), (.08, .5), (-.14, .68)], [(-.34, .1), (-.02, .24), (.2, .06), (.41, .2)], [(-.12, .44), (-.02, .34)]],
    [[(-.42, .95), (-.26, .45)], [(-.12, .99), (.04, .5)], [(.18, .93), (.38, .48)], [(-.38, .34), (-.14, .05), (.22, .1), (.4, .36)]],
    [[(.1, .5), (-.08, .64), (-.24, .44), (-.04, .22), (.3, .32), (.36, .68), (.08, .93), (-.34, .84)], [(-.4, .18), (-.12, .01)]],
    [[(-.4, .97), (.34, .8), (-.1, .6), (-.32, .34)], [(.38, .56), (.08, .42), (.3, .04)], [(-.12, .22), (.06, .06)], [(-.42, .72), (-.26, .62)]],
    [[(.36, .98), (.1, .7), (-.34, .78), (-.4, .4)], [(-.2, .5), (.18, .44), (.4, .56)], [(.32, .3), (-.06, .22), (-.3, .02)], [(.16, .16), (.38, .04)]],
    [[(-.16, .02), (-.02, .34), (-.34, .62), (-.24, .97)], [(.08, .42), (.36, .58), (.16, .76), (.38, .97)], [(.08, .12), (.24, .24), (.42, .12)], [(-.06, .9), (.0, .7)]],
    [[(-.3, .14), (-.38, .54), (-.02, .74), (.26, .5), (.04, .28), (-.16, .46)], [(.2, .98), (.4, .84), (.34, .62)], [(.06, .12), (.24, .02), (.42, .1)], [(-.32, .97), (-.06, .88)]],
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
        wide.append(0.052 * dig * rng.uniform(0.85, 1.2))
        when.append((done + t * len(stroke)) / every)
        done += len(stroke) + 1
    return np.vstack(at), np.concatenate(wide), np.concatenate(when)


def main():
    rng = np.random.default_rng(41)
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    steel = strip(piece[:, int(0.004 * piece.shape[1]) : int(0.982 * piece.shape[1])])
    w, h = SIZE
    # Every sign in its own seventh of the strip, uneven in it.
    pitch = LONG / len(SIGNS)
    at, wide, when = [], [], []
    for k, sign in enumerate(SIGNS):
        p, r, t = strokes(sign, rng)
        size = rng.uniform(0.86, 1.02)
        turn = rng.uniform(-0.14, 0.14)
        p = (p - (0, 0.5)) * (size * 0.86, size * pitch * 0.8)
        p = p @ np.array([[np.cos(turn), np.sin(turn)], [-np.sin(turn), np.cos(turn)]])
        at.append(p + (0.5 + rng.uniform(-0.03, 0.03), (k + 0.5) * pitch))
        wide.append(r)
        when.append(t)
    at, wide, when = np.vstack(at), np.concatenate(wide), np.concatenate(when)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    spots = np.dstack([(x + 0.5) / w, (y + 0.5) / h * LONG]).reshape(-1, 2)
    far, near = cKDTree(at).query(spots, k=6)
    far, near = far.reshape(h, w, 6), near.reshape(h, w, 6)
    rough = noise((h, w), (1.5, 2.6), 5) * 0.0028 + noise((h, w), (7, 13), 6) * 0.0035
    share = far / wide[near]
    best = np.argmin(share, 2)[..., None]
    out = np.take_along_axis(far, best, 2)[..., 0] - np.take_along_axis(wide[near], best, 2)[..., 0] + rough
    half = np.take_along_axis(wide[near], best, 2)[..., 0]
    order = when[np.take_along_axis(near, best, 2)[..., 0]]
    # Under 0.5 outside, over it down to the bottom of the cut.
    deep = np.where(out < 0, 0.5 + 0.5 * np.clip(-out / half, 0, 1), 0.5 * np.exp(-out / 0.05))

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
    save(color, "color")
    save(np.dstack([height, deep, order]), "data")
    scraps(rng)


def scraps(rng):
    """Burnt scraps of strokes, 256 px each: thin, torn, curled."""
    page = np.zeros((512, 1024, 3), np.float32)
    lines = [SIGNS[a][b] for a, b in [(0, 0), (1, 3), (4, 0), (2, 1), (5, 1), (4, 1), (3, 1), (6, 1)]]
    y, x = np.mgrid[0:256, 0:256].astype(np.float32)
    for k, line in enumerate(lines):
        p = run(line)
        low, high = p.min(0), p.max(0)
        p = (p - (low + high) / 2) / max(high - low) * 190 + 128
        d, near = cKDTree(p).query(np.dstack([x, y]).reshape(-1, 2))
        t = near.reshape(256, 256) / len(p)
        body = 21 * np.clip(np.minimum((t + 0.04) / 0.3, (1.02 - t) / 0.7), 0, 1) ** 0.8
        # Torn in straight breaks, not in bubbles.
        torn = np.abs(noise((256, 256), 13, 60 + k)) * 9 + np.abs(noise((256, 256), 4, 80 + k)) * 2.5 - 8
        out = d.reshape(256, 256) - body + torn * (body > 5)
        shape = np.clip(0.5 - out / 1.6, 0, 1)
        inner = distance_transform_edt(shape > 0.5)
        # It glows along one side of it more than along the other.
        lean = np.clip(0.55 + 0.9 * (np.cos(0.8 * k) * (x - 128) + np.sin(0.8 * k) * (y - 128)) / 75, 0.06, 1.3)
        hot = shape * (np.exp(-inner / 2.6) + 0.45 * np.exp(-inner / 9)) * lean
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
