#!/usr/bin/env python3
"""Prepare the hub's floor textures from the masters in assets/hub/source/tiles/.

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        python scripts/hub/prepare_hub_tiles.py

The masters are the user's Gemini concepts (provenance in
assets/hub/source/concepts/PROVENANCE.md). `G4-sand.png` was already made
seamless there (each edge blended with its half-offset copy) and
`G5-curb.png` cropped to the kerb row. This script only resizes and writes
JPEGs, which the tracked output in assets/hub/textures/ is; rerun it after
replacing a master. Colours are kept as generated, not remapped to the
palette.
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets/hub/source/tiles"
TARGET = ROOT / "assets/hub/textures"

# master -> (output, width, height); None keeps the master's aspect.
TILES = {
    "G1-flagstone.png": ("flagstone.jpg", 1024, 1024),
    "G2-cobble.png": ("cobble.jpg", 1024, 1024),
    "G3-mosaic.png": ("mosaic.jpg", 2048, 2048),
    "G4-sand.png": ("sand.jpg", 1024, 1024),
    "G5-curb.png": ("curb.jpg", 2048, None),
}


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    for master, (name, width, height) in TILES.items():
        image = Image.open(SOURCE / master).convert("RGB")
        if height is None:
            # Keep the strip's aspect, rounded to a multiple of 4 texels.
            height = max(4, round(image.height * width / image.width / 4) * 4)
        image = image.resize((width, height), Image.LANCZOS)
        image.save(TARGET / name, quality=90, optimize=True)
        print(f"{name}: {width}x{height}, {(TARGET / name).stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
