"""Make Hollow Star's paintings (ADR 0200) from one of a split iron blade.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/hollow_star_paint.py PAINTING.png

The painting is a flat piece of dark blade with a crooked gap down its middle,
painted plain white. Its rows are shifted near its two ends so that the gap
meets itself where the pieces join.

hollow-star-color.png  sRGB, the iron; black in the gap
hollow-star-data.png   linear: R height; G how far from the gap's wall, 0.5 on
                       it, 1 deep in the gap, 0 far out on the iron; B
                       nothing
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_fill_holes, distance_transform_edt, gaussian_filter, label, map_coordinates

sys.path.insert(0, str(Path(__file__).parent))
from thunder_vein_strip import WRAP, save, strip  # noqa: E402

# How far from the wall G still tells, in texels.
FAR = 200.0


def smooth(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def straightened(piece, gap):
    """The gap in the middle and equally wide at both ends of the piece."""
    high, wide = gap.shape
    x = np.arange(wide)
    count = np.maximum(gap.sum(1), 1)
    middle = gaussian_filter((gap * x).sum(1) / count, 6, mode="nearest")
    half = gaussian_filter(count / 2.0, 10, mode="nearest")
    y = np.arange(high)
    end = 1 - smooth(60, 330, np.minimum(y, high - 1 - y))
    away = x[None] - (wide / 2 * end + middle * (1 - end))[:, None]
    want = 40.0 * end + half * (1 - end)
    near = np.exp(-np.maximum(np.abs(away) - want[:, None], 0) / 70.0)
    grow = 1 + (half / want - 1)[:, None] * near
    from_x = middle[:, None] + away * grow
    # The blade's own edges stay where they are.
    side = smooth(0.62, 0.9, np.abs(x[None] / (wide - 1) * 2 - 1))
    from_x = from_x * (1 - side) + x[None] * side
    rows = np.broadcast_to(y[:, None], from_x.shape)
    take = lambda p, order: map_coordinates(p, [rows, from_x], order=order, mode="nearest")
    return np.dstack([take(piece[..., k], 1) for k in range(3)]), take(gap.astype(np.float32), 1) > 0.5


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32)[:, 14:884] / 255
    white = piece.min(2) > 0.88
    marks, _ = label(white)
    gap = binary_fill_holes(marks == np.bincount(marks[white]).argmax())
    piece, gap = straightened(piece, gap)
    # The painter's broad light evened out, or every join shows.
    soft = lambda p: gaussian_filter(p, (170, 25), mode="nearest")
    broad = soft(piece.mean(2) * ~gap) / np.maximum(soft((~gap).astype(np.float32)), 0.02)
    piece = np.clip(piece * (0.6 + 0.4 * 0.27 / np.maximum(broad, 0.08))[..., None], 0, 0.8)
    piece[gap] = 1.0
    color = strip(piece)
    # The gap alone: no specks where two pieces join.
    marks, _ = label(color.min(2) > 0.9)
    size = np.bincount(marks.ravel())
    size[0] = 0
    gap = binary_fill_holes((size > 4000)[marks])
    tall = np.concatenate([gap[-200:], gap, gap[:200]])
    away = (distance_transform_edt(tall) - distance_transform_edt(~tall))[200:-200]
    # Opened wider it is as crooked as it was: the iron breaks in facets.
    noise = np.random.default_rng(5)
    rough = sum(a * n / n.std() for a, n in (
        (0.34, gaussian_filter(noise.normal(size=gap.shape), (42, 90), mode=WRAP)),
        (0.18, gaussian_filter(noise.normal(size=gap.shape), (15, 40), mode=WRAP)),
        (0.07, gaussian_filter(noise.normal(size=gap.shape), (5, 14), mode=WRAP))))
    rough = np.round(rough * 5) / 5 * 0.6 + rough * 0.4
    away = away + gaussian_filter(rough, 1.5, mode=WRAP) * np.clip(-away, 0, 110)
    away = gaussian_filter(away, 1.2, mode=WRAP)
    # The painted gap's own soft border goes with it.
    outside = smooth(1.0, -4.0, away)[..., None]
    light = color @ np.array([0.3, 0.5, 0.2], np.float32)
    iron = np.clip(color, 0, 0.8) ** 1.25 * np.array([1.0, 0.97, 0.94])
    fine = light - gaussian_filter(np.where(gap, 0.15, light), 14, mode=WRAP)
    height = np.where(away > -3, 0.1, 0.45 + 1.1 * np.clip(fine, -0.3, 0.3) - 0.2 * np.exp(np.minimum(away, 0) / 45))
    save("hollow-star", "color", iron * outside)
    save("hollow-star", "data", np.dstack([gaussian_filter(height, 0.8, mode=WRAP), 0.5 + 0.5 * away / FAR, np.zeros(gap.shape)]))
    print("gap", gap.mean())


main()
