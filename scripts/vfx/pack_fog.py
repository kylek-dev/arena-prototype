"""Cold fog clouds as flipbook sheets (ADR 0200): sim_fog.py's puffs, packed.

    scripts/vfx/pack_fog.py DIR PUFF PUFF [--sheets assets/vfx/sheets.png] [--at 5]
    scripts/vfx/pack_fog.py DIR PUFF ... --look OUT.png     (only a picture of them)

(with numpy, scipy, pillow and opencv-python-headless). DIR holds puff-N-*.npy.
Each becomes 16 cells of 512 px, looked at straight on: alpha how much fog,
blue the light falling on it from above through itself, green what frays
first. The sheets go under the first `--at` of the file, in place of any there.
"""
import argparse
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

import fx_channels

CELL, GRID, SHEET = 512, 4, 2048
# How thick a cell's fog is, times its length: as in the film the user chose.
THICK = 90.0 * 0.8
# The side of a cell (blade lengths): it follows the fog down as it sinks, for
# the game moves the cloud itself.
WIDE = 0.54



def cloud(path):
    data = np.load(path)
    times = np.linspace(9, len(data) - 1, GRID * GRID)
    unit = 0.8 / data.shape[1]
    row = np.arange(data.shape[1])[::-1]
    weight = data.sum((2, 3), dtype=np.float64)
    column = data.sum((1, 2), dtype=np.float64)
    fall = np.polyval(np.polyfit(times, [np.interp(t, range(len(data)), (weight * row).sum(1) / weight.sum(1)) for t in times], 2), times)
    x = (column * np.arange(data.shape[3])).sum(1) / column.sum(1)
    aside = np.polyval(np.polyfit(times, [np.interp(t, range(len(data)), x) for t in times], 1), times)
    cover, light = [], []
    for n, t in enumerate(times):
        k, f = int(t), t % 1
        d = data[k] * (1 - f) + data[min(k + 1, len(data) - 1)] * f
        d = d[::-1].astype(np.float32) / 255  # from the top down, y toward the eye first
        a = d * THICK / d.shape[0]
        above = np.exp(-(np.cumsum(a, 0) - a) * 0.8)
        side = np.exp(-(np.cumsum(a, 2) - a) * 0.4)
        through = np.exp(-(np.cumsum(a, 1) - a))
        seen = through * (1 - np.exp(-a))
        total = seen.sum(1)
        lit = (seen * (0.7 * above + 0.3 * side)).sum(1) / np.maximum(total, 1e-4)
        def big(p):
            by = WIDE / unit / CELL
            to = np.float32([[by, 0, aside[n] - by * CELL / 2], [0, by, fall[n] - by * CELL / 2]])
            p = cv2.warpAffine(p, to, (CELL, CELL), flags=cv2.INTER_CUBIC | cv2.WARP_INVERSE_MAP)
            return cv2.GaussianBlur(p, (0, 0), 2.2)
        cover.append(big(total))
        light.append(big(np.where(total > 0.01, lit, 0.6)))
    # Round and soft at its end, so that no cell shows its square.
    y, x = (np.mgrid[:CELL, :CELL] + 0.5) / CELL * 2 - 1
    edge = 1 - fx_channels.smoothstep(0.6, 0.96, np.hypot(x, y).astype(np.float32))
    return fx_channels.smoke(np.stack(cover), np.stack(light), edge)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dir", type=Path)
    p.add_argument("puffs", type=int, nargs="+")
    p.add_argument("--sheets", type=Path, default=Path("assets/vfx/sheets.png"))
    p.add_argument("--at", type=int, default=5)
    p.add_argument("--look", type=Path)
    a = p.parse_args()
    clouds = [cloud(next(a.dir.glob(f"puff-{n}-*.npy"))) for n in a.puffs]
    if a.look:
        rows = []
        for c in clouds:
            c = c[::2, ::2, ::2]
            light = (0.18 + 0.75 * c[..., 2:3]) * np.array([0.75, 0.9, 1.0])
            rows.append(np.concatenate(list(light * c[..., 3:] + 0.02), 1))
        Image.fromarray((np.concatenate(rows).clip(0, 1) ** (1 / 1.6) * 255).astype(np.uint8)).save(a.look)
        for n, c in zip(a.puffs, clouds):
            print(n, "most", c[..., 3].max((1, 2)).round(2))
        return
    old = np.asarray(Image.open(a.sheets))[: a.at * SHEET]
    out = [old]
    levels = np.array([127, 31, 63, 127], np.float32)
    for c in clouds:
        c = (np.round(np.nan_to_num(c).clip(0, 1) * levels) / levels * 255 + 0.5).astype(np.uint8)
        c[c[..., 3] == 0] = 0
        assert c[:, :8, :, 3].max() == 0 and c[:, :, :8, 3].max() == 0
        out.append(c.reshape(GRID, GRID, CELL, CELL, 4).swapaxes(1, 2).reshape(SHEET, SHEET, 4))
    Image.fromarray(np.concatenate(out)).save(a.sheets, optimize=True)
    print(a.sheets, a.at + len(clouds), "sheets", a.sheets.stat().st_size)


main()
