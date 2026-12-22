#!/usr/bin/env python3
"""Prepare the hub's floor textures from the masters in assets/hub/source/tiles/.

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        python scripts/hub/prepare_hub_tiles.py

The masters are the user's Gemini concepts (provenance in
assets/hub/source/concepts/PROVENANCE.md). `G4-sand.png` was already made
seamless there (each edge blended with its half-offset copy) and
`G5-curb.png` cropped to the kerb row. This script resizes and writes
JPEGs, and derives a normal map for the masters in NORMALS; the tracked
output in assets/hub/textures/ is these files. Rerun it after
replacing a master. Colours are kept as generated, not remapped to the
palette.
"""

from pathlib import Path

import numpy as np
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
    # The user's black stone for the town wall (ADR 0072), seamless both ways.
    "T1-black-stone.png": ("black-stone.jpg", 1024, 1024),
}

# Masters that also get a normal map, derived from their own shading, and
# how strongly it tilts: the texture's mortar is its darkest part, so it
# becomes the low ground the stones stand out from.
NORMALS = {
    "T1-black-stone.png": ("black-stone-normal.jpg", 6.0),
}


def wrap_blur(height, radius):
    """A Gaussian blur that wraps round the edges (done in frequency space),
    so a tiling map stays seamless."""
    h, w = height.shape
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.fftfreq(w)[None, :]
    kernel = np.exp(-2 * (np.pi * radius) ** 2 * (fx**2 + fy**2))
    return np.real(np.fft.ifft2(np.fft.fft2(height) * kernel)).astype(np.float32)


def normal_map(image, strength):
    """A tangent-space normal map (OpenGL convention, green up, as glTF and
    Bevy read it) from a painted stone texture. Height is the blurred
    brightness pushed toward two levels: mortar low, stone high, with a
    little of the stone's own painted relief on top."""
    lum = np.asarray(image.convert("L"), dtype=np.float32) / 255.0
    smooth = wrap_blur(lum, 2.0)
    low, high = np.percentile(smooth, 12), np.percentile(smooth, 55)
    plateau = np.clip((smooth - low) / (high - low), 0.0, 1.0)
    plateau = plateau * plateau * (3 - 2 * plateau)
    height = wrap_blur(plateau, 2.5) + 0.25 * (lum - smooth)
    # Slopes with wrap-around differences, so the map tiles like its colour.
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / 2.0
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / 2.0
    # Image rows run down; green points up the image.
    normal = np.dstack([-dx * strength, dy * strength, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    return Image.fromarray(np.round((normal * 0.5 + 0.5) * 255).astype(np.uint8))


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
        if master in NORMALS:
            normal_name, strength = NORMALS[master]
            normal_map(image, strength).save(TARGET / normal_name, quality=95, optimize=True)
            print(f"{normal_name}: {width}x{height}, {(TARGET / normal_name).stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
