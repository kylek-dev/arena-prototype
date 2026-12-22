"""Draws effect sprites the way the game's shader does (ADR 0130), for review.

Data comes in as [y, x, 4] floats 0 to 1 (red heat, green erosion, blue
shading, alpha coverage); pictures go out as 8-bit sRGB on a dark ground.
"""
from __future__ import annotations

import numpy as np
from PIL import Image

DARK = np.array([0.010, 0.014, 0.019])  # a wall in shadow, linear light
PALE = np.array([0.30, 0.345, 0.40])  # the arena's floor by day


def to_srgb(x: np.ndarray) -> np.ndarray:
    x = 1 - np.exp(-np.maximum(x, 0))  # a plain filmic shoulder
    x = np.where(x <= 0.0031308, x * 12.92, 1.055 * np.maximum(x, 1e-9) ** (1 / 2.4) - 0.055)
    return (np.clip(x, 0, 1) * 255 + 0.5).astype(np.uint8)


def ramp(heat: np.ndarray, stops) -> np.ndarray:
    at = [s[0] for s in stops]
    return np.stack([np.interp(heat, at, [s[1][c] for s in stops]) for c in range(3)], -1)


FIRE = [(0.0, (0.05, 0.004, 0.0)), (0.2, (0.45, 0.06, 0.005)), (0.45, (1.8, 0.42, 0.04)),
        (0.7, (3.6, 1.5, 0.28)), (0.88, (6.0, 4.0, 1.6)), (1.0, (9.0, 8.0, 6.5))]
ENERGY = [(0.0, (0.012, 0.02, 0.03)), (0.3, (0.09, 0.14, 0.2)), (0.6, (0.6, 0.85, 1.1)),
          (1.0, (6.0, 7.0, 8.0))]


def draw(data: np.ndarray, look: str = "fire", dissolve: float = 0.0,
         ground: np.ndarray = DARK, hold: float = 0.75) -> np.ndarray:
    """`hold` is how much a glowing sprite covers what is behind it (the
    emitters' `cover`): 0 only adds light."""
    heat, erode, lit, cover = (data[..., i] for i in range(4))
    if dissolve > 0:
        t = np.clip((erode - dissolve + 0.05) / 0.1, 0, 1)
        cover = cover * t * t * (3 - 2 * t)
    base = np.broadcast_to(ground, data.shape[:2] + (3,))
    cover = cover[..., None]
    if look in ("fire", "energy"):
        return to_srgb(base * (1 - cover * hold) + ramp(heat, FIRE if look == "fire" else ENERGY) * cover)
    if look == "smoke":
        grey = np.array([0.20, 0.225, 0.255]) * (0.1 + 0.9 * lit[..., None]) + 1.6 * heat[..., None]
        return to_srgb(base * (1 - cover) + grey * cover)
    if look == "glass":
        colour = np.array([0.006, 0.009, 0.013]) + np.array([1.5, 1.9, 2.3]) * heat[..., None] ** 2
        return to_srgb(base * (1 - cover) + colour * cover)
    if look == "scorch":
        colour = np.array([0.002, 0.002, 0.002]) + ramp(heat, FIRE) * heat[..., None]
        return to_srgb(base * (1 - cover) + colour * cover)
    raise ValueError(look)


def contact(tiles: list[np.ndarray], cols: int, cell: int | None = None, gap: int = 2) -> Image.Image:
    h, w = tiles[0].shape[:2]
    if cell:
        tiles = [np.asarray(Image.fromarray(t).resize((cell, cell), Image.Resampling.BOX)) for t in tiles]
        h = w = cell
    rows = (len(tiles) + cols - 1) // cols
    sheet = np.full((rows * (h + gap), cols * (w + gap), 3), 30, np.uint8)
    for i, t in enumerate(tiles):
        r, c = divmod(i, cols)
        sheet[r * (h + gap):r * (h + gap) + h, c * (w + gap):c * (w + gap) + w] = t
    return Image.fromarray(sheet)
