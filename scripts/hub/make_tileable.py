#!/usr/bin/env python3
"""Make a generated texture tile seamlessly (for procedural buildings).

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        python scripts/hub/make_tileable.py SOURCE OUTPUT [--rows A:B] [--fix xy] [--overlap 160]

Gemini's "seamless" textures often almost tile: an edge jumps where a
stone or course is cut differently on either side. This tool does three
things:

- **Crops to whole courses** (`--rows A:B`): for coursed masonry, keep the
  rows between two mortar joints' centres, so both edges fall in a joint.
- **Stitches each edge** (`--fix`): the image's far edge band overlaps its
  near edge band, and the two are joined along the path where they differ
  least (image quilting's minimum-error cut), which in stonework runs
  through the joints. The image loses `--overlap` pixels on that axis.
- **Reports** the edge jump against an ordinary neighbouring-pixel step,
  before and after; a seamless image's two are about equal.

It also writes OUTPUT tiled 2×2 as `<OUTPUT stem>-tiled.jpg` beside it,
for a look. Colours and size are otherwise kept; `prepare_hub_tiles.py`
resizes and derives the normal map.
"""

import argparse
from pathlib import Path

import numpy as np
from PIL import Image


def seams(a):
    """(left-right jump, top-bottom jump, ordinary step) in 0-255 levels."""
    step = (np.abs(np.diff(a, axis=1)).mean() + np.abs(np.diff(a, axis=0)).mean()) / 2
    return np.abs(a[:, 0] - a[:, -1]).mean(), np.abs(a[0] - a[-1]).mean(), step


def stitch_rows(a, overlap):
    """Join the bottom band to the top band along the least-different path
    across the image, so the result (overlap rows shorter) tiles top to
    bottom: above the path comes the bottom band, continuing the rows
    before it; below, the top band, continuing into the rows after."""
    h = a.shape[0]
    bottom, top = a[h - overlap:], a[:overlap]
    cost = np.abs(bottom - top).sum(axis=2)
    k, w = cost.shape
    total = cost.copy()
    for x in range(1, w):
        previous = total[:, x - 1]
        best = np.minimum(previous, np.minimum(np.r_[np.inf, previous[:-1]], np.r_[previous[1:], np.inf]))
        total[:, x] += best
    path = np.empty(w, dtype=int)
    # Keep the cut off the band's own edges, where it would leave a step.
    margin = max(2, overlap // 8)
    path[-1] = margin + int(np.argmin(total[margin:k - margin, -1]))
    for x in range(w - 2, -1, -1):
        y = path[x + 1]
        lo, hi = max(margin, y - 1), min(k - margin, y + 2)
        path[x] = lo + int(np.argmin(total[lo:hi, x]))
    rows = np.arange(k)[:, None]
    # A few pixels of feather along the cut hide its stair-steps.
    mask = np.clip((path[None, :] - rows) / 3.0 + 0.5, 0.0, 1.0)[..., None]
    band = mask * bottom + (1 - mask) * top
    return np.concatenate([band, a[overlap:h - overlap]], axis=0)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rows", help="crop to rows A:B (mortar-joint centres) before stitching")
    parser.add_argument("--fix", default="xy", help="axes to stitch: x (left-right), y (top-bottom), xy or none")
    parser.add_argument("--overlap", type=int, default=160, help="band width in pixels for stitching")
    args = parser.parse_args()
    a = np.asarray(Image.open(args.source).convert("RGB"), dtype=np.float32)
    print("before: left-right %.1f, top-bottom %.1f, step %.1f" % seams(a))
    if args.rows:
        lo, hi = (int(v) for v in args.rows.split(":"))
        a = a[lo:hi]
    if "y" in args.fix:
        a = stitch_rows(a, args.overlap)
    if "x" in args.fix:
        a = stitch_rows(a.transpose(1, 0, 2), args.overlap).transpose(1, 0, 2)
    print("after:  left-right %.1f, top-bottom %.1f, step %.1f" % seams(a))
    image = Image.fromarray(np.clip(np.round(a), 0, 255).astype(np.uint8))
    image.save(args.output)
    print(f"{args.output}: {image.width}x{image.height}")
    tiled = Image.new("RGB", (image.width * 2, image.height * 2))
    for dx in (0, image.width):
        for dy in (0, image.height):
            tiled.paste(image, (dx, dy))
    tiled.resize((1200, round(1200 * image.height / image.width))).save(
        args.output.with_name(args.output.stem + "-tiled.jpg"), quality=88)


if __name__ == "__main__":
    main()
