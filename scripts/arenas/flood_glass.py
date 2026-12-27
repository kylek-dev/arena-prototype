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
glass.resize((WIDE, round(WIDE * h / w)), Image.LANCZOS).save(TEXTURES / "flood-glass.jpg", quality=88, optimize=True)
