"""Make the frozen blade's strip (ADR 0200, Hoarfrost Creep) from one painting.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/pack_rime.py PAINTING.png [INFUSION]

The painting is a flat piece of frosted blade, frost along its left and right
edges. It and its mirror image (left for right) are laid one under the other,
each joined to the next along the path where they differ least, so the strip
runs on along any blade. (Turned upside down the joins would be symmetric, and
the eye finds faces in those.)

hoarfrost-creep-color.png  its colour, sRGB
hoarfrost-creep-data.png   linear: R how high the frost stands, G where light comes out
                of the depths, B how much it is white frost rather than clear
                ice or steel
Across the strip is across the blade, both edges whole; down it is along.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
ID = sys.argv[2] if len(sys.argv) > 2 else "hoarfrost-creep"
JOIN = 170
SIZE = (768, 2400)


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


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    turns = [piece, piece[:, ::-1]]
    strip = turns[0]
    for turn in turns[1:] + turns[:1]:
        strip = join(strip, turn)
    # From the middle of the first piece to the middle of its second coming.
    half = piece.shape[0] // 2
    strip = strip[half : strip.shape[0] - (piece.shape[0] - half)]
    color = Image.fromarray((strip * 255 + 0.5).astype(np.uint8)).resize(SIZE, Image.LANCZOS)
    color.save(OUT / f"{ID}-color.png", optimize=True)

    c = np.asarray(color, np.float32) / 255
    wrap = ("wrap", "nearest")
    light = c @ np.array([0.3, 0.5, 0.2], np.float32)
    top, low = c.max(2), c.min(2)
    full = (top - low) / np.maximum(top, 0.05)
    # Frost is bright and has no colour; what glows is bright and teal.
    frost = np.clip((light - 0.42) / 0.33, 0, 1) * np.clip((0.42 - full) / 0.25, 0, 1)
    frost = gaussian_filter(frost, 0.7, mode=wrap)
    glow = np.clip((full - 0.28) / 0.35, 0, 1) * np.clip((top - 0.3) / 0.5, 0, 1)
    glow = gaussian_filter(glow, 2.0, mode=wrap)
    fine = light - gaussian_filter(light, 14, mode=wrap)
    height = np.clip(0.35 + 1.1 * fine + 0.4 * gaussian_filter(frost, 2, mode=wrap), 0, 1)
    data = np.dstack([height, glow, frost])
    Image.fromarray((data * 255 + 0.5).astype(np.uint8)).save(OUT / f"{ID}-data.png", optimize=True)
    print(color.size, [round(float(data[..., k].mean()), 3) for k in range(3)])


main()
