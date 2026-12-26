"""Make Vigil Dawn's paintings (ADR 0200): scorched gilding with light under it.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/vigil_dawn_pack.py GILDING.png

GILDING.png is a flat piece of old gold leaf, cracked, light in its cracks.

Both of these hold two strips side by side, one going on where the other ends,
so that nothing on a long blade comes twice:
vigil-dawn-color.png   the leaf, sRGB, its cracks filled in dark
vigil-dawn-data.png    linear: R how high the leaf stands, G the light in the
                       cracks, B how near a crack is (what lies there is lit)
vigil-dawn-fringe.png  torn leaf standing off an edge, on black; bottom row the
                       edge; its lit rim is the brightest in it
vigil-dawn-air.png     over: 4 x 2 loose scraps of leaf on black; under: 4 rays,
                       from their root (left) out: R the ray, G the dust in it
It prints where the light is strongest, for the rays in air.wesl to start at.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, label

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scrivened_steel_pack import OUT, SIZE, join, noise  # noqa: E402

WRAP = ("wrap", "nearest")


def save(page, part):
    Image.fromarray((page.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"vigil-dawn-{part}.png", optimize=True)


def grey(c):
    return c @ np.array([0.3, 0.55, 0.15], np.float32)


# The strip is drawn out so many times along a blade: what is painted here is
# as much shorter, or it looks like the grain of wood.
LONGER = 1.9


def even(shape, size, seed):
    """Noise that is as long as wide on the blade."""
    # Made wider and cut: noise swings further at a border.
    more = int(3 * size)
    return noise((shape[0], shape[1] + 2 * more), (size / LONGER, size), seed)[:, more : more + shape[1]]


def long_strip(piece):
    """Cracks for two strips going round: the piece turned another way, and cut
    out larger or smaller, each time."""
    h, w = piece.shape[:2]

    def cut(x0, x1, y0, y1):
        page = Image.fromarray((piece[int(y0 * h) : int(y1 * h), int(x0 * w) : int(x1 * w)] * 255).astype(np.uint8))
        high = int((y1 - y0) * h * w / ((x1 - x0) * w))
        return np.asarray(page.resize((w, high), Image.LANCZOS), np.float32) / 255

    ways = [piece, cut(0.22, 0.95, 0.3, 1)[::-1, ::-1], cut(0.1, 1, 0, 0.72)[:, ::-1], cut(0, 0.78, 0.36, 1)[::-1]]
    whole = ways[0]
    for way in [*ways[1:], ways[0]]:
        whole = join(whole, way)
    half = piece.shape[0] // 2
    whole = whole[half : whole.shape[0] - (piece.shape[0] - half)]
    page = Image.fromarray((whole.clip(0, 1) * 255 + 0.5).astype(np.uint8))
    return np.asarray(page.resize((SIZE[0], 2 * SIZE[1]), Image.LANCZOS), np.float32) / 255


def burning(c):
    """How much of `c` is light: white, or amber purer than the leaf ever is."""
    hot = np.clip((grey(c) - 0.8) / 0.16, 0, 1)
    pure = np.clip((c[..., 0] - c[..., 2] - 0.62) / 0.25, 0, 1) * np.clip((c[..., 0] - 0.78) / 0.15, 0, 1)
    return np.maximum(hot, 0.55 * pure)


def beaten(piece, shape):
    """Leaf laid in large torn sheets over each other, each cut from the piece
    where no light is, true to shape and turned about, some gold, some
    scorched. Also how high it lies, where it is burnt, and where it is torn
    away down to the steel."""
    rng = np.random.default_rng(21)
    h, w = shape
    light = grey(piece)
    lit = gaussian_filter(burning(piece), 3)
    # A row of scratches, which would be known again wherever it is laid.
    shy = np.zeros_like(lit)
    shy[int(0.12 * len(lit)) : int(0.205 * len(lit)), int(0.28 * lit.shape[1]) : int(0.52 * lit.shape[1])] = 1
    # Scorched leaf wherever no sheet comes to lie.
    under = piece[int(0.24 * len(piece)) : int(0.42 * len(piece)), int(0.08 * piece.shape[1]) : int(0.5 * piece.shape[1])]
    under = np.asarray(Image.fromarray((under * 200).astype(np.uint8)).resize((w, 600), Image.LANCZOS), np.float32) / 255
    page = np.vstack([under, under[::-1]] * 4)[:h]
    high = np.zeros(shape, np.float32)
    black = np.zeros(shape, np.float32)
    for k in range(380):
        tall, wide = rng.integers(430, 660, 2)
        # Of the picture: less than half of that, the way round it will lie.
        turn = int(rng.integers(4))
        sy, sx = (int(q / 2.3) for q in ((wide, tall) if turn % 2 else (tall, wide)))
        want = 0.24 if rng.random() < 0.32 else 0.5
        best = None
        for _ in range(140):
            y, x = rng.integers(0, piece.shape[0] - sy), rng.integers(0, piece.shape[1] - sx)
            cost = 14 * lit[y : y + sy, x : x + sx].mean() + 1.0 * shy[y : y + sy, x : x + sx].mean() + 2.5 * abs(light[y : y + sy, x : x + sx].mean() - want) + 0.05 * rng.random()
            if best is None or cost < best[0]:
                best = cost, y, x
        _, y, x = best
        # A crack in it is burnt shut: its light, or what is left of it, gray.
        cut = piece[y : y + sy, x : x + sx]
        pale = np.clip((cut[..., 2] / np.maximum(cut[..., 0], 0.05) - 0.62) / 0.15, 0, 1) * np.clip((grey(cut) - 0.4) / 0.15, 0, 1)
        shut = np.clip(np.maximum(lit[y : y + sy, x : x + sx] * 5, gaussian_filter(pale, 1.5) * 1.5), 0, 1)[..., None]
        cut = cut * (1 - shut) + np.array([0.17, 0.1, 0.045], np.float32) * shut
        cut = cut * max(want * 0.95 / max(grey(cut).mean(), 0.05), 1) ** 0.6
        cut = np.rot90(cut, turn)[:: rng.choice([-1, 1])]
        rows_ = int(tall / LONGER)
        cut = np.asarray(Image.fromarray((cut.clip(0, 1) * 255).astype(np.uint8)).resize((wide, rows_), Image.LANCZOS), np.float32) / 255
        yy, xx = np.mgrid[0:rows_, 0:wide].astype(np.float32)
        # Its outline turned some way: square to the blade they look like bricks.
        lean = rng.uniform(0, np.pi)
        dx, dy = xx - wide / 2, (yy - rows_ / 2) * LONGER
        u, v = dx * np.cos(lean) + dy * np.sin(lean), dy * np.cos(lean) - dx * np.sin(lean)
        size = min(wide, tall)
        far = np.minimum(size * 0.4 - np.abs(u) - 0.25 * v, size * rng.uniform(0.24, 0.36) - np.abs(v))
        far = np.minimum(far, np.minimum(np.minimum(xx, wide - xx), np.minimum(yy, rows_ - yy) * LONGER) - 45)
        far += 30 * even((rows_, wide), 46, 500 + k) + 7 * even((rows_, wide), 11, 700 + k)
        on = np.clip(far / 2, 0, 1)
        deep = np.clip(0.55 + 0.45 * even((rows_, wide), 45, 900 + k), 0.05, 1)
        rim = np.exp(-np.clip(far, 0, None) / (4 + 16 * deep)) * deep
        shadow = 0.8 * np.exp(-np.clip(-far, 0, None) / 10.0)
        rows = (np.arange(rows_) + int(rng.uniform(0, h))) % h
        first = int(rng.uniform(-0.6 * wide, w - 0.4 * wide))
        cols = np.arange(max(first, 0), min(first + wide, w))
        at = np.ix_(rows, cols)
        some = np.s_[:, cols - first]
        on, rim, shadow, far = on[some], rim[some], shadow[some], far[some]
        page[at] = page[at] * (1 - on[..., None]) + cut[some] * on[..., None]
        black[at] = np.maximum(black[at], shadow) * (1 - on) + rim * on
        high[at] = high[at] * (1 - on) + (0.12 + 0.2 * np.clip(far / 9, 0, 1) + 0.08 * rng.random()) * on
    torn = even(shape, 38, 78) + 0.3 * even(shape, 11, 79) + 0.1 * even(shape, 4, 80) - 1.8
    return page, high, black, np.clip(torn * 14, 0, 1)


def halves(page):
    return np.hstack([page[: SIZE[1]], page[SIZE[1] :]])


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    piece = piece[:, int(0.045 * piece.shape[1]) : int(0.955 * piece.shape[1])]
    c = long_strip(piece)
    light = grey(c)
    hot = burning(c)
    # Crumpled leaf shines too, but no light is near it.
    near_big = gaussian_filter((hot > 0.5).astype(np.float32), 5, mode=WRAP)
    hot *= np.clip(near_big * 5 - 0.35, 0, 1)
    spots, _ = label(hot > 0.15)
    large = np.bincount(spots.ravel()) > 2600
    large[0] = False
    hot *= np.clip(gaussian_filter(large[spots].astype(np.float32), 1.5, mode=WRAP) * 1.6, 0, 1)
    glow = np.clip(gaussian_filter(hot, 0.8, mode=WRAP), 0, 1)
    around = sum(gaussian_filter(hot, s, mode=WRAP) * a for s, a in [(6, 1.2), (16, 1.3), (38, 1.4)])
    around = np.clip(around * 1.5, 0, 1)
    # The painted leaf, with its own burnt lips and hollows, is kept round the
    # cracks; further off it is streaked, and drawn out looks like bark.
    laid, high, black, torn = beaten(piece, light.shape)
    keep = np.clip(gaussian_filter(hot, (13, 25), mode=WRAP) * 7 + 0.2 * even(light.shape, 26, 31) - 0.2, 0, 0.9)[..., None]
    # Burnt round the cracks too, further here than there.
    heat = gaussian_filter(hot, (16, 30), mode=WRAP) * 7 * np.clip(0.7 + 0.5 * even(light.shape, 50, 35), 0.1, 1.4)
    black = np.clip(np.maximum(black, np.clip(heat, 0, 0.85)), 0, 1) * (1 - 0.25 * keep[..., 0])
    leaf = c * keep + laid * (1 - keep)
    # Black where it is burnt through, brown where only singed.
    leaf = leaf * (1 - black[..., None] * np.array([0.8, 0.9, 0.97]))
    steel = 0.13 + 0.03 * even(light.shape, 3, 81)[..., None] * np.array([1.0, 1.0, 1.05])
    torn = torn * (1 - keep[..., 0])
    leaf = leaf * (1 - torn[..., None]) + steel * torn[..., None]
    leaf = leaf * (1 - np.clip(glow * 1.3, 0, 1))[..., None]
    leaf = leaf / (1 + 0.8 * around[..., None] * keep)
    # The cracks' own lips are burnt thin.
    lip = np.clip(gaussian_filter(hot, 3.5, mode=WRAP) * 5, 0, 1) * (1 - glow)
    leaf = leaf * (1 - 0.75 * np.clip(0.6 * lip, 0, 1)[..., None] * np.array([0.8, 0.95, 1.0]))
    fine = grey(leaf) - gaussian_filter(grey(leaf), 9, mode=WRAP)
    height = np.clip(0.5 + 0.7 * np.clip(fine, -0.4, 0.4) * (1 - glow) + (high - 0.24) * (1 - torn) - 0.25 * torn - 0.5 * gaussian_filter(glow, 1.5, mode=WRAP) + 0.25 * np.clip(around - glow, 0, 1), 0, 1)
    save(halves(leaf), "color")
    save(halves(np.dstack([height, glow, around])), "data")
    fringe(laid * 1.1, glow * 0)
    air(laid, glow * 0)
    print("light", float(glow.mean()), "near", float(around.mean()), "dark", float((grey(leaf) < 0.2).mean()))
    # The strongest light, no two places close together.
    broad = gaussian_filter(glow, 20, mode=WRAP)
    for _ in range(9):
        y, x = np.unravel_index(broad.argmax(), broad.shape)
        print(f"    vec3<f32>({y / SIZE[1]:.3f}, {x / SIZE[0] * 2 - 1:.2f}, {broad[y, x]:.2f}),")
        broad[(np.arange(-250, 250) + y) % len(broad)] = 0


def cloth(leaf, glow, shape, seed):
    """Leaf of `shape`, cut from where the painting has the least light."""
    rng = np.random.default_rng(seed)
    h, w = shape[0] // 2, shape[1] // 2
    best = None
    for _ in range(300):
        y, x = rng.integers(0, leaf.shape[0] - h), rng.integers(0, leaf.shape[1] - w)
        lit = glow[y : y + h, x : x + w].mean() + 0.05 * rng.random()
        if best is None or lit < best[0]:
            best = lit, y, x
    _, y, x = best
    cut = Image.fromarray((leaf[y : y + h, x : x + w].clip(0, 1) * 255).astype(np.uint8))
    return np.asarray(cut.resize(shape[::-1], Image.LANCZOS), np.float32) / 255 * 1.5


def folds(shape, size, seed):
    """Light on crumpled leaf: flat faces with sharp creases between."""
    a = np.abs(noise(shape, size, seed)) + 0.6 * np.abs(noise(shape, size * 0.45, seed + 1))
    slope = np.gradient(a, axis=0) * 0.8 + np.gradient(a, axis=1) * 0.6
    slope = slope / (slope.std() + 1e-6)
    return np.clip(0.8 + 0.36 * slope, 0.15, 2.0)


def burnt(shape, seed):
    """The rim of a torn `shape` as it burns: how much is ember, how much soot."""
    inner = distance_transform_edt(shape > 0.5)
    where = np.clip(0.65 + 0.7 * noise(shape.shape, 16, seed), 0, 1.4)
    return np.exp(-(inner / 3.6) ** 2) * where, np.exp(-inner / 9.0) * np.clip(where + 0.2, 0, 1)


def fringe(leaf, glow):
    """A few torn pieces that curl off the edge, and long clean edge between."""
    w, h = 4096, 256
    x = np.arange(w)[None].astype(np.float32)
    y = np.arange(h)[::-1, None] / h
    shape = np.zeros((h, w), np.float32)
    shade = np.ones((h, w), np.float32)
    # Where, how wide (texels), how high, how far it leans over.
    for k, (at, wide, tall, lean) in enumerate([(210, 66, 0.72, 130), (330, 22, 0.3, -30), (1130, 40, 0.45, -80), (1905, 92, 0.86, -170), (2060, 28, 0.36, 46), (2790, 30, 0.4, 70), (3420, 58, 0.62, 120)]):
        middle = at + lean * (y / tall) ** 2 * tall
        half = wide * np.clip(1 - 0.62 * (y / tall) ** 1.6, 0.05, 1) + 7 * noise((w, h), (4, 9), 40 + k).T[:, :1]
        half = np.maximum(half, 1)
        side = (x - middle) / half
        top = tall * (1 - 0.3 * side * np.sign(lean)) + 0.035 * noise((w, h), (9, 12), 50 + k).T + 0.015 * noise((w, h), (3, 5), 60 + k).T
        one = np.clip((1 - np.abs(side)) * half / 1.6, 0, 1) * np.clip((top - y) * h / 2, 0, 1)
        shape = np.maximum(shape, one)
        # Rolled: dark in its hollow, a bright line where it turns.
        roll = np.clip(y / tall, 0, 1)
        light = 0.75 + 0.6 * np.sin(side * 2.2 * np.sign(lean) + 0.5) * roll + 0.7 * np.exp(-(((roll - 0.72) / 0.09) ** 2))
        shade = np.where(one > 0.02, light, shade)
    shape *= y < 0.95
    gold = np.zeros((h, w, 3), np.float32)
    for k in range(16):
        cut = cloth(leaf, glow, (h, 256), 100 + k)
        gold[:, k * 256 : (k + 1) * 256] = cut if k % 2 == 0 else cut[:, ::-1]
    for k in range(16):
        a = (k * 256) % w
        band = [(a + j) % w for j in range(-14, 14)]
        for i, col in enumerate(band[:14]):
            t = (i + 1) / 29
            gold[:, col] = gold[:, col] * (1 - t) + gold[:, band[27 - i]] * t
    ember, soot = burnt(shape, 9)
    c = gold * (folds((h, w), 20, 7) * shade.clip(0.15, 2))[..., None] * 0.95 * (1 - 0.75 * soot)[..., None] + 0.03
    c = c * (1 - ember.clip(0, 1))[..., None] + ember[..., None] * np.array([1.0, 0.8, 0.42])
    save(c * shape[..., None], "fringe")


def air(leaf, glow):
    page = np.zeros((1024, 1024, 3), np.float32)
    n = 256
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    for k in range(8):
        rng = np.random.default_rng(300 + k)
        turn = rng.uniform(0, np.pi)
        u = (x - 128) * np.cos(turn) + (y - 128) * np.sin(turn)
        v = -(x - 128) * np.sin(turn) + (y - 128) * np.cos(turn)
        long, wide = rng.uniform(80, 104), rng.uniform(13, 30)
        v = v + rng.choice([-1, 1]) * rng.uniform(6, 44) * ((u / 90) ** 2 - 0.35)
        # A thin torn strip, curled: it narrows to one end.
        d = np.maximum(np.abs(u) - long, np.abs(v) - wide * (1 - 0.55 * u / 100))
        # Rolled along its length: a bright back, a dark hollow.
        across = np.clip(v / wide, -1, 1)
        roll = np.clip(0.75 + 0.75 * np.sin(across * 2.4 + 1.6 * np.sin(u / 34 + k)), 0.12, 1.7)
        d = d + 5 * np.abs(noise((n, n), 14, 310 + k)) + 3 * np.abs(noise((n, n), 5, 320 + k)) + 1.2 * noise((n, n), 1.6, 330 + k)
        shape = np.clip(0.5 - d / 1.6, 0, 1)
        ember, soot = burnt(shape, 340 + k)
        c = cloth(leaf, glow, (n, n), 350 + k) * folds((n, n), 24, 360 + 2 * k)[..., None] * 1.05 * roll[..., None]
        c = c * (1 - 0.8 * soot)[..., None] + 0.03
        c = c * (1 - ember.clip(0, 1))[..., None] + ember[..., None] * np.array([1.0, 0.72, 0.3])
        a, b = (k // 4) * n, (k % 4) * n
        page[a : a + n, b : b + n] = c * shape[..., None]
    # Rays, 1024 long and 128 high each: shafts within a shaft, no two as
    # bright, that wear out unevenly.
    for k in range(4):
        rng = np.random.default_rng(400 + k)
        t = np.linspace(0, 1, 1024)[None]
        s = np.linspace(-1, 1, 128)[:, None]
        spread = 0.45 + 0.55 * t
        across = s / spread
        base = 512 + across.repeat(1024, 1) if across.shape[1] == 1 else 512 + across * 470
        line = gaussian_filter(rng.standard_normal(1024), 20)
        thin = gaussian_filter(rng.standard_normal(1024), 7)
        line = line / line.std() + 0.35 * thin / thin.std()
        shafts = np.interp(base.ravel(), np.arange(1024), line).reshape(base.shape)
        ray = np.clip(0.3 + 0.42 * shafts, 0, 1.5) * np.clip(1 - np.abs(across), 0, 1) ** 0.8
        mist = np.clip(0.72 + 0.26 * noise((128, 1024), (13, 34), 410 + k), 0.1, 1.4)
        ray = gaussian_filter(ray, (1.2, 3)) * mist * (1 - t) ** 1.25 * np.clip(t / 0.3, 0, 1) ** 1.3
        ray *= np.clip((1 - np.abs(s)) / 0.12, 0, 1)
        specks = np.clip(noise((128, 1024), 1.0, 420 + k) - 2.9, 0, 1) * 2
        top = 512 + 128 * k
        page[top : top + 128] = np.dstack([ray * 0.9, gaussian_filter(specks, 0.6) * 1.5 * np.clip(ray * 3, 0, 1), ray * 0])
    save(page, "air")


main()
