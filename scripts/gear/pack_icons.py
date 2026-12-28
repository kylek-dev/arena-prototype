#!/usr/bin/env python3
"""The game's files of the armor pieces' pictures (scripts/gear/icons.py): assets/icons/armor/<set>-<slot>-256.webp.

uv run --no-project --with pillow==12.3.0 python scripts/gear/pack_icons.py DIR_OF_PNGS"""
from pathlib import Path
import sys

from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "assets/icons/armor"
OUT.mkdir(parents=True, exist_ok=True)
for png in sorted(Path(sys.argv[1]).glob("*-*.png")):
    for size in (256,):
        picture = Image.open(png).convert("RGBA").resize((size, size), Image.LANCZOS)
        picture.save(OUT / f"{png.stem}-{size}.webp", quality=88, method=6)
