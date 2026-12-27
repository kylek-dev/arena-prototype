#!/usr/bin/env python3
"""The window's picture as the flood mirrors it (`arena_scene/flood.rs`):
small, for ripples break it up, and black outside the glass's outline.

    uv run --no-project --with pillow --with numpy \
        python scripts/arenas/flood_glass.py
"""

import json
from pathlib import Path

from PIL import Image, ImageDraw

TEXTURES = Path(__file__).resolve().parents[2] / "assets/arenas/drowned-cathedral/textures"
WIDE = 256

entry = json.loads((TEXTURES / "sets.json").read_text())["drowned-window"]
picture = Image.open(TEXTURES / entry["colour"]).convert("RGB")
w, h = picture.size
inside = Image.new("L", picture.size, 0)
ImageDraw.Draw(inside).polygon([(u * w, (1 - v) * h) for u, v in entry["glass"]["outline"]], fill=255)
glass = Image.composite(picture, Image.new("RGB", picture.size), inside)
# Its pale border would be drawn as a bright, ragged frame on the ripples.
border = Image.new("L", picture.size, 90)
u0, v0 = 0.052, 0.012
ImageDraw.Draw(border).polygon([((0.5 + (u - 0.5) * (1 - 2 * u0)) * w, (1 - (v0 + v * (1 - 3.2 * v0))) * h) for u, v in entry["glass"]["outline"]], fill=255)
glass = Image.composite(glass, Image.new("RGB", picture.size), border)
# Compressed textures come in blocks of four.
glass.resize((WIDE, round(WIDE * h / w / 4) * 4), Image.LANCZOS).save(TEXTURES / "flood-glass.jpg", quality=88, optimize=True)
