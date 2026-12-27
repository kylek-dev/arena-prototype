"""Pack Cinder Fissure's rock (ADR 0200, scripts/vfx/cinder_rocks.py) for the
sheets on the blade's edges.

    uv run --no-project --with pillow --with numpy python -I \
        scripts/vfx/pack_fire_fringe.py ROCKS.png

cinder-fissure-fringe.png  sRGB on black, 2048 x 256, its bottom row the edge.
Where there is rock no channel is under 20 of 255; where there is none, all are 0:
the shader reads from that what is solid.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/cinder-fissure-fringe.png"

art = np.asarray(Image.open(sys.argv[1]).convert("RGBA").resize((2048, 256), Image.LANCZOS), np.float32) / 255
solid = np.clip((art[..., 3:] - 0.4) * 5, 0, 1)
solid[:2] = 0
least = 20 / 255
out = (least + art[..., :3] * (1 - least)) * solid
Image.fromarray((out.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)
print(OUT.name, float(solid.mean()))
