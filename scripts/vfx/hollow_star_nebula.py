"""Make the nebula round Hollow Star (ADR 0200): two clouds of dust and thin
gas, worked out in depth and lit by the light in the split, each seen from
seven sides as it turns; and pack them with the splinters.

    uv run --no-project --with pillow --with numpy --with numba python -I \
        scripts/vfx/hollow_star_nebula.py [PREVIEW.png] [PIXELS]

hollow-star-air.png  2048 x 2048, four rows of four. The first cell: the eight
splinters of hollow_star_paint.py, two rows of four, as they were. Then an
empty cell. Then twice seven views, 2.4 degrees apart: colour already dimmed by
its cover, on see-through ground.
"""
import sys
from pathlib import Path

import numba as nb
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/hollow-star-air.png"
SEEN, DEEP, N = 7, 110, 64
nb.set_num_threads(6)


@nb.njit(fastmath=True, inline="always")
def at(noise, x, y, z):
    """Smooth noise that repeats every 64 cells."""
    xi, yi, zi = np.floor(x), np.floor(y), np.floor(z)
    fx, fy, fz = x - xi, y - yi, z - zi
    fx, fy, fz = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy), fz * fz * (3 - 2 * fz)
    i, j, k = int(xi) & 63, int(yi) & 63, int(zi) & 63
    i1, j1, k1 = (i + 1) & 63, (j + 1) & 63, (k + 1) & 63
    a = (noise[k, j, i] * (1 - fx) + noise[k, j, i1] * fx) * (1 - fy) + (noise[k, j1, i] * (1 - fx) + noise[k, j1, i1] * fx) * fy
    b = (noise[k1, j, i] * (1 - fx) + noise[k1, j, i1] * fx) * (1 - fy) + (noise[k1, j1, i] * (1 - fx) + noise[k1, j1, i1] * fx) * fy
    return a * (1 - fz) + b * fz


@nb.njit(fastmath=True)
def matter(noise, x, y, z, seed, fine):
    """How much gas and how much dust there is, in a ball of about 1."""
    # Carried along a slow flow, so that it is drawn out and curls.
    a = at(noise, x * 1.3 + seed, y * 1.3, z * 1.3)
    b = at(noise, x * 1.3, y * 1.3 + seed, z * 1.3 + 9)
    c = at(noise, x * 1.3 + 21, y * 1.3, z * 1.3 + seed)
    x1, y1, z1 = x + 0.55 * a, y + 0.55 * b, z + 0.55 * c
    x1 += 0.22 * at(noise, x1 * 3.1 + 5, y1 * 3.1, z1 * 3.1 + seed)
    y1 += 0.22 * at(noise, x1 * 3.1, y1 * 3.1 + 40 + seed, z1 * 3.1)
    big = at(noise, x1 * 1.5 + 31 + seed, y1 * 1.0, z1 * 1.5)
    gas, lane, size, scale = 0.0, 0.0, 0.5, 2.6
    for k in range(6 if fine else 3):
        # The finer, the less it is drawn out, or it reads as fur.
        w = 0.75 ** k
        n = at(noise, (x + (x1 - x) * w) * scale + seed * 3 + k * 7, (y + (y1 - y) * w) * scale, (z + (z1 - z) * w) * scale + k * 13)
        gas += size * n
        lane += size * (1 - 2.8 * abs(n))
        size *= 0.6
        scale *= 2.05
    r2 = (x * x + z * z) / 0.62 + y * y / 0.80
    r2 += 0.55 * a + 0.35 * big
    edge = 1 - r2
    g = min(max(0.75 * edge + 0.55 * big + 0.95 * gas - 0.10, 0.0), 1.2)
    d = min(max(0.8 * edge + 1.25 * lane - 0.80 - 0.35 * big, 0.0), 1.0)
    keep = min(max((1.25 - (x * x + y * y + z * z)) * 2.2, 0.0), 1.0)
    return g * g * keep, d * keep


@nb.njit(parallel=True, fastmath=True)
def view(noise, size, turn, seed, lean):
    out = np.zeros((size, size, 4), np.float32)
    step = 2.3 / DEEP
    c, s = np.cos(turn), np.sin(turn)
    for row in nb.prange(size):
        for col in range(size):
            px, py = (col + 0.5) / size * 2.3 - 1.15, 1.15 - (row + 0.5) / size * 2.3
            left = 1.0
            red = green = blue = 0.0
            for k in range(DEEP):
                pz = 1.15 - (k + 0.5) * step
                x, z = px * c + pz * s, pz * c - px * s
                y = py
                if x * x + y * y + z * z > 1.32:
                    continue
                gas, dust = matter(noise, x, y, z, seed, True)
                if gas + dust < 0.004:
                    continue
                # The light: a crooked line up the middle, on one side of this cloud.
                lx, lz = lean + 0.12 * np.sin(y * 4 + seed) - x, 0.1 - z
                away = np.sqrt(lx * lx + lz * lz) + 1e-3
                dark = 0.0
                for m in range(1, 5):
                    f = m * 0.055 / away
                    g2, d2 = matter(noise, x + lx * f, y + 0.02 * m, z + lz * f, seed, False)
                    dark += d2 * 1.7 + g2 * 0.2
                lit = np.exp(-dark) * (0.16 + 1.0 / (1 + 7.0 * away * away))
                thick = gas * 2.0 + dust * 10.0
                gone = np.exp(-thick * step)
                part = left * (1 - gone)
                share = dust * 10.0 / thick
                hot = 1.0 / (1 + 16 * away * away)
                # Gas shines gold, pale near the light; dust is brown and only lit.
                gr, gg, gb = 1.75 + 1.5 * hot, 0.74 + 1.25 * hot, 0.13 + 0.62 * hot
                red += part * ((1 - share) * gr * lit * 1.4 + share * (0.020 + 0.60 * lit))
                green += part * ((1 - share) * gg * lit * 1.4 + share * (0.011 + 0.27 * lit))
                blue += part * ((1 - share) * gb * lit * 1.4 + share * (0.007 + 0.085 * lit))
                left *= gone
            # Nothing may touch the cell's border.
            w = max(abs(px), abs(py)) / 1.15
            w = min(max((0.97 - w) / 0.17, 0.0), 1.0)
            out[row, col] = red * w, green * w, blue * w, (1 - left) * w
    return out


def main():
    preview = sys.argv[1] if len(sys.argv) > 1 else None
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 512
    noise = np.random.default_rng(11).uniform(-1, 1, (N, N, N)).astype(np.float64)
    cells = []
    for seed, lean in ((3.3, -0.15), (17.9, 0.45)):
        for k in range(SEEN if size == 512 else 1):
            cells.append(view(noise, size, np.radians(2.4) * (k - 3) + seed, seed, lean))
    all_ = np.stack(cells)
    print("cover", all_[..., 3].mean(), "brightest", np.percentile(all_[..., :3], 99.9))
    all_[..., :3] = 1 - np.exp(-1.25 * all_[..., :3])
    rgb = all_[..., :3]
    enc = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-9) ** (1 / 2.4) - 0.055)
    if preview:
        rows = []
        for ground in (0.004, 0.13):
            over = rgb + ground * (1 - all_[..., 3:])
            pick = over[[0, SEEN]] if size == 512 else over
            rows.append(np.hstack(list(np.where(pick <= 0.0031308, pick * 12.92, 1.055 * pick ** (1 / 2.4) - 0.055))))
        Image.fromarray((np.vstack(rows).clip(0, 1) * 255).astype(np.uint8)).save(preview)
    if size != 512:
        return
    old = Image.open(OUT).convert("RGBA")
    chips = old if old.size == (1024, 512) else old.crop((0, 0, 512, 512))
    sheet = np.zeros((2048, 2048, 4), np.uint8)
    sheet[:512, :512] = np.asarray(chips.resize((512, 512), Image.LANCZOS))
    for k, cell in enumerate(np.concatenate([enc, all_[..., 3:]], 3)):
        row, col = divmod(k + 2, 4)
        sheet[row * 512 : row * 512 + 512, col * 512 : col * 512 + 512] = (cell.clip(0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(sheet).save(OUT, optimize=True)


main()
