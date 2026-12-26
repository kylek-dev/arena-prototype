"""Make Thunder Vein's cracked steel (ADR 0200) from one painting.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/thunder_vein_strip.py PAINTING.png CRAWL.npy

The painting is a flat piece of cracked bright steel, both edges in it. It and
its mirror image run on along the blade, as in pack_rime.py. CRAWL.npy comes
from thunder_vein_bolts.py.

thunder-vein-color.png  sRGB, the steel
thunder-vein-data.png   linear: R height, G how near a crack is (1 in it), B
                        arcs that crawl on it, one choice of many shown at a time
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, find_objects, gaussian_filter, label

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
JOIN = 170
SIZE = (768, 2400)
WRAP = ("wrap", "nearest")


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
    """The piece and its mirror image, going round, `SIZE` large, 0 to 1."""
    turned = piece[:, ::-1]
    long = join(join(piece, turned), piece)
    half = piece.shape[0] // 2
    long = long[half : long.shape[0] - (piece.shape[0] - half)]
    picture = Image.fromarray((long * 255 + 0.5).astype(np.uint8)).resize(SIZE, Image.LANCZOS)
    return np.asarray(picture, np.float32) / 255


def save(name, part, picture):
    picture = (np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(picture).save(OUT / f"{name}-{part}.png", optimize=True)


def cracks(light, deeper=0.13, long=70):
    """Where it is darker than round it in long lines, not in pits."""
    dark = gaussian_filter(light, 14, mode=WRAP) - gaussian_filter(light, 0.8, mode=WRAP) > deeper
    marks, _ = label(dark, np.ones((3, 3)))
    keep = np.zeros(marks.max() + 1, bool)
    for k, box in enumerate(find_objects(marks), 1):
        tall, wide = (s.stop - s.start for s in box)
        keep[k] = tall > long and tall > 1.6 * wide
    return keep[marks]


def main():
    piece = np.asarray(Image.open(sys.argv[1]).convert("RGB"), np.float32) / 255
    # Its broad light and its groove evened out first, or every join shows.
    broad = gaussian_filter(piece.mean(2), (160, 7), mode="nearest")
    piece = np.clip(piece * (0.7 / np.maximum(broad, 0.2))[..., None], 0, 1)
    color = strip(piece)
    light = color @ np.array([0.3, 0.5, 0.2], np.float32)
    line = cracks(light)
    tall = np.concatenate([line[-200:], line, line[:200]])
    near = np.exp(-distance_transform_edt(~tall)[200:-200] / 9.0)
    fine = light - gaussian_filter(light, 12, mode=WRAP)
    height = 0.55 + 1.0 * fine - 0.25 * gaussian_filter(line.astype(np.float32), 1.2, mode=WRAP)
    # Cold and darker than painted, or it reads as bone; its heat colours all
    # blue and violet.
    heat = gaussian_filter(np.ptp(color, axis=2), 2.5, mode=WRAP)
    heat = np.clip((heat - 0.07) * 4, 0, 1)[..., None]
    # Only half of its grain, for the strip is drawn out along it.
    even = light - gaussian_filter(light, 40, mode=WRAP)
    across = np.abs(np.linspace(-1, 1, SIZE[0]))[None]
    deep = 0.43 + 0.72 * even + 0.24 * np.clip((across - 0.8) / 0.06, 0, 1) - 0.1 * np.exp(-((across / 0.16) ** 2))
    deep = np.clip(deep * (1 - 0.88 * gaussian_filter(line.astype(np.float32), 1.0, mode=WRAP)), 0.02, 1)[..., None]
    violet = np.clip(0.5 + 0.5 * np.sin(np.arange(SIZE[1]) / SIZE[1] * 6 * np.pi), 0, 1)[:, None, None]
    tint = np.array([0.42, 0.62, 1.0]) * (1 - violet) + np.array([0.66, 0.5, 1.0]) * violet
    color = np.clip(deep * np.array([0.85, 0.90, 0.96]) * (1 - heat + heat * tint * 0.9), 0, 1)
    save("thunder-vein", "color", color)
    save("thunder-vein", "data", np.dstack([height, near, np.load(sys.argv[2])]))
    print([round(float(x.mean()), 3) for x in (height, near)], line.mean())


if __name__ == "__main__":
    main()
