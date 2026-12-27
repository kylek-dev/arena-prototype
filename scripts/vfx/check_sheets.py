#!/usr/bin/env python3
"""Checks `assets/vfx/sheets.png` and `effects.png` as files (ADR 0130):
empty frame edges, clean starts and ends, how far one frame is from the next,
the flame's loop, and that the tiling layers tile.

    python scripts/vfx/check_sheets.py      # NumPy and Pillow
"""
from __future__ import annotations

import re
from pathlib import Path

import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
SHEETS = [("fire-burst", 4), ("fire-lick", 8), ("smoke", 4), ("dust-roll", 4), ("shatter", 4), ("fog-well", 4), ("fog-curl", 4), ("fume", 4), ("ink-billow", 4), ("coal-billow", 4), ("thunderhead", 4), ("signs", 4)]
SHEET = 2048


def main() -> None:
    stack = np.asarray(Image.open("assets/vfx/sheets.png"))
    assert stack.shape == (SHEET * len(SHEETS), SHEET, 4), stack.shape
    assert not stack[stack[..., 3] == 0].any(), "colour stored where nothing is"
    for index, (name, grid) in enumerate(SHEETS):
        cell = SHEET // grid
        sheet = stack[index * SHEET:(index + 1) * SHEET].astype(np.float32) / 255
        frames = sheet.reshape(grid, cell, grid, cell, 4).swapaxes(1, 2).reshape(-1, cell, cell, 4)
        alpha = frames[..., 3]
        inner = np.zeros((cell, cell), bool)
        inner[8:-8, 8:-8] = True
        assert alpha[:, ~inner].max() == 0, f"{name}: a frame reaches its edge"
        body = alpha.sum((1, 2))
        change = np.abs(np.roll(alpha, -1, 0) - alpha).sum((1, 2)) / np.maximum(np.maximum(body, np.roll(body, -1)), 1)
        text = f"{name}: cover {np.round(body / cell**2, 3).tolist()[:: max(1, grid // 4)]}; "
        if name == "fire-lick":
            print(text + f"change a frame {np.median(change[:-1]):.2f} (most {change[:-1].max():.2f}), last to first {change[-1]:.2f}")
        else:
            print(text + f"change a frame {np.round(change[:-1], 2).tolist()}; last frame {alpha[-1].max():.3f}")
    script = Path("scripts/vfx/make_effect_textures.py").read_text()
    names = re.findall(r'"([^"]+)"', script[script.index("LAYERS = ["):].split("]")[0])
    layers = np.asarray(Image.open("assets/vfx/effects.png")).astype(np.float32) / 255
    n = layers.shape[1]
    assert layers.shape[0] == n * len(names)
    for k, name in enumerate(names):
        layer = layers[k * n:(k + 1) * n]
        across = np.abs(layer[:, 0] - layer[:, -1]).mean() / max(np.abs(np.diff(layer, axis=1)).mean(), 1e-6)
        down = np.abs(layer[0] - layer[-1]).mean() / max(np.abs(np.diff(layer, axis=0)).mean(), 1e-6)
        if name in ("noise", "glass", "ribbon-fire", "ribbon-energy", "ribbon-ink", "rough-glass", "broken-pane"):
            print(f"{name}: seam against an ordinary step, across {across:.2f}, down {down:.2f}")
        edge = max(layer[:2, :, 3].max(), layer[-2:, :, 3].max())
        if name not in ("noise", "glass", "rough-glass", "broken-pane") and edge > 0:
            print(f"{name}: covers its top or bottom edge ({edge:.2f})")


if __name__ == "__main__":
    main()
