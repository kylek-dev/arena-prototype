"""Make the frost on a frozen blade's edges (ADR 0200) from one painting.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/pack_fringe.py PAINTING.png ROOT_ROW [INFUSION]

The painting is frost growing up out of a straight line, on black. What stands
over ROOT_ROW and its mirror image, side by side, go round without a join. The
black is no light, so one picture is colour and cover both: its fainter parts
are fainter still, and its blue calmer, for the blade gives the colour.

hoarfrost-creep-fringe.png  sRGB: along it is along the edge, its bottom row the edge itself
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ID = sys.argv[3] if len(sys.argv) > 3 else "hoarfrost-creep"
OUT = Path(__file__).resolve().parents[2] / f"assets/textures/infusions/{ID}-fringe.png"
TALL = 256
SIZE = (2048, 256)


def main():
    art = Image.open(sys.argv[1]).convert("RGB")
    root = int(sys.argv[2])
    art = np.asarray(art, np.float32)[root - TALL : root] / 255
    grey = art.mean(2, keepdims=True)
    art = grey + (art - grey) * 0.55
    art *= 0.55 + 0.9 * art.max(2, keepdims=True)
    # Nothing on its top row: a texture held at its end would draw it on.
    art *= np.clip(np.arange(TALL) / 12, 0, 1)[:, None, None]
    art[art.max(2) < 0.012] = 0
    art = np.concatenate([art, art[:, ::-1]], 1).clip(0, 1)
    strip = Image.fromarray((art * 255 + 0.5).astype(np.uint8)).resize(SIZE, Image.LANCZOS)
    strip.save(OUT, optimize=True)


main()
