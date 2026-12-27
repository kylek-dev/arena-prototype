"""Cut the crumbs that fall off Cinder Fissure (ADR 0200) out of its rendered
rock (scripts/vfx/cinder_rocks.py).

    uv run --no-project --with pillow --with numpy --with scipy python -I \\
        scripts/vfx/cinder_crumbs.py ROCKS.png

cinder-fissure-air.png  sRGB on black, 512 x 512, sixteen crumbs, four by four.
Where there is rock no channel is under 20 of 255; where there is none, all are 0.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter1d

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/cinder-fissure-air.png"
CELL = 128

rng = np.random.default_rng(5)
rocks = np.asarray(Image.open(sys.argv[1]).convert("RGBA"), np.float32) / 255
deep = rocks.shape[0]
top = (rocks[..., 3] > 0.5).sum(0)
sheet = np.zeros((CELL * 4, CELL * 4, 3), np.float32)
for k in range(16):
    # A piece of a lump's face, broken off all round: a polygon of 6 to 8 corners.
    while True:
        size = int(rng.integers(50, 84))
        x = int(rng.integers(0, rocks.shape[1] - size))
        if top[x : x + size].min() > size * 0.75:
            break
    y = deep - int(top[x : x + size].min())
    y = min(y, deep - size)
    face = Image.fromarray((rocks[y : y + size, x : x + size, :3] * 255).astype(np.uint8))
    face = np.asarray(face.resize((CELL, CELL), Image.LANCZOS), np.float32) / 255
    yy, xx = (np.mgrid[:CELL, :CELL] + 0.5) / CELL * 2 - 1
    inside = np.ones((CELL, CELL), np.float32) * 9
    n = int(rng.integers(6, 9))
    for c in range(n):
        way = (c + rng.uniform(-0.3, 0.3)) / n * 6.283
        inside = np.minimum(inside, rng.uniform(0.5, 0.86) - xx * np.cos(way) - yy * np.sin(way))
    rough = gaussian_filter1d(gaussian_filter1d(rng.standard_normal((CELL, CELL)), 4, 0), 4, 1) * 0.35
    solid = np.clip((inside + rough) * CELL / 4, 0, 1)[..., None]
    # Lit from above, each facet its own.
    gray = face.mean(2, keepdims=True) * (1.25 - 0.5 * (yy[..., None] * 0.5 + 0.5)) * (0.75 + 0.5 * np.clip(inside * 5, 0, 1)[..., None])
    row, col = (k // 4) * CELL, (k % 4) * CELL
    sheet[row : row + CELL, col : col + CELL] = (20 / 255 + gray * 0.9) * solid
Image.fromarray((sheet.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)
print(OUT.name, float((sheet.max(2) > 0).mean()))
