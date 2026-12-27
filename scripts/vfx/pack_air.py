"""The infusions' own smokes as flipbook sheets (ADR 0200): clouds that were
simulated for each, packed for the particles their blades let go.

    scripts/vfx/pack_air.py [--sheets assets/vfx/sheets.png] [--at 7] [--look OUT.png]

(with numpy, scipy, pillow and opencv-python-headless). From the paintings of
assets/textures/infusions: `fume` (adders-weep-air.png) boils and rolls over,
`ink` (scrivened-steel-air.png) billows as in water, `billow`
(cinder-fissure-air.png) is thick coal smoke, `thunderhead`
(thunder-vein-air.png) is a storm cloud that swells and frays, `signs` are the
burning signs of the ink's lowest row, written, held and burned away. Each is
16 cells of 512 px in the channels of fx_channels.py, and goes under the first
`--at` sheets of the file, in place of any there.
"""
import argparse
from pathlib import Path

import cv2
import numpy as np
from PIL import Image
from scipy import ndimage

import fx_channels

CELL, GRID, SHEET, SHOWN = 512, 4, 2048, 16
ART = Path("assets/textures/infusions")


def read(name):
    return np.asarray(Image.open(ART / f"{name}-air.png").convert("RGBA")).astype(np.float32) / 255


def cells(art, side, count):
    across = art.shape[1] // side
    return np.stack([art[n // across * side:(n // across + 1) * side, n % across * side:(n % across + 1) * side] for n in range(count)])


def over_time(frames, first, last):
    """SHOWN of the pictures from `first` to `last`; the game blends them."""
    return frames[np.round(np.linspace(first, last, SHOWN)).astype(int)]


def between(frames, first, last):
    """SHOWN pictures at even times from `first` to `last`, where there are
    fewer: those between two are carried along the way the cloud moves, so that
    none stands twice and the cloud keeps one speed."""
    def flow(a, b):
        a, b = ((np.clip(p[..., 0], 0, 1) * 255).astype(np.uint8) for p in (a, b))
        return cv2.GaussianBlur(cv2.calcOpticalFlowFarneback(a, b, None, 0.5, 5, 41, 4, 7, 1.5, 0), (0, 0), 6)

    y, x = np.mgrid[:frames.shape[1], :frames.shape[2]].astype(np.float32)
    out = []
    for at in np.linspace(first, last, SHOWN):
        k = min(int(at), last - 1)
        t, a, b = np.float32(at - k), frames[k], frames[k + 1]
        there, back = flow(a, b) * t, flow(b, a) * (1 - t)
        a = cv2.remap(a, x - there[..., 0], y - there[..., 1], cv2.INTER_LINEAR)
        b = cv2.remap(b, x - back[..., 0], y - back[..., 1], cv2.INTER_LINEAR)
        out.append(a * (1 - t) + b * t)
    return np.stack(out)


def middle(frames, much, fill):
    """Each frame about its cloud's middle, which drifts smoothly, the largest
    filling `fill` of its cell."""
    size = frames.shape[1]
    y, x = np.mgrid[:size, :size].astype(np.float32)
    total = much.sum((1, 2)) + 1e-3
    n = np.arange(len(frames))
    at = [np.polyval(np.polyfit(n, (much * axis).sum((1, 2)) / total, 2), n) for axis in (x, y)]
    away = max(np.percentile(np.hypot(x - at[0][k], y - at[1][k])[much[k] > 0.15], 97) for k in n)
    by = away * 2 / (CELL * fill)
    out = []
    for k in n:
        to = np.float32([[by, 0, at[0][k] - by * CELL / 2], [0, by, at[1][k] - by * CELL / 2]])
        out.append(cv2.warpAffine(frames[k], to, (CELL, CELL), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP))
    return np.stack(out)


def rim(inner=0.62, outer=0.95):
    y, x = (np.mgrid[:CELL, :CELL] + 0.5) / CELL * 2 - 1
    return 1 - fx_channels.smoothstep(inner, outer, np.hypot(x, y).astype(np.float32))


def soft_cut(frames, top):
    """The straight edge a cloud was let in at, melted away."""
    size = frames.shape[1]
    ramp = np.clip(np.arange(size) / (size * 0.22), 0, 1).astype(np.float32)
    ramp = ramp * ramp * (3 - 2 * ramp)
    return ramp if top else ramp[::-1]


def fume():
    f = over_time(cells(read("adders-weep"), 512, 16), 0, 15)
    f[..., 0] *= soft_cut(f, True)[None, :, None]
    f = middle(f, f[..., 0], 0.88)
    return fx_channels.smoke(1 - np.exp(-2.6 * f[..., 0]), 0.75 * f[..., 1] + 0.25 * f[..., 2], rim())


def ink():
    f = between(cells(read("scrivened-steel"), 512, 12), 2, 11)
    f[..., 0] *= soft_cut(f, False)[None, :, None]
    f = middle(f, f[..., 0], 0.88)
    out = fx_channels.smoke(1 - np.exp(-2.6 * f[..., 0]), f[..., 1], rim())
    return out


def billow():
    f = over_time(cells(read("cinder-fissure"), 408, 24), 6, 23)
    f = middle(f, f[..., 3], 0.88)
    cover = f[..., 3] / np.maximum(f[..., 3].max(), 1e-3)
    return fx_channels.smoke(cover, 0.8 * f[..., 1] + 0.2 * f[..., 2], rim())


def thunderhead():
    c = read("thunder-vein")[1536:, 1024:1536]
    noise = np.random.default_rng(4).normal(size=(2, CELL, CELL)).astype(np.float32)
    drift = np.stack([ndimage.gaussian_filter(n, 34) for n in noise])
    drift /= np.abs(drift).max()
    fray = ndimage.gaussian_filter(noise[0], 7) + 0.5 * ndimage.gaussian_filter(noise[1], 2.5) / 2
    fray = fx_channels.ranked(fray, np.ones_like(fray, bool))
    y, x = np.mgrid[:CELL, :CELL].astype(np.float32)
    out = []
    for n in range(SHOWN):
        t = n / (SHOWN - 1)
        grown = 1.0 + 0.4 * t
        half = CELL / 2
        sx, sy = (x - half) / grown + half + drift[0] * 46 * t, (y - half) / grown + half + drift[1] * 46 * t
        p = cv2.remap(c, sx, sy, cv2.INTER_LINEAR)
        thin = fx_channels.smoothstep(1.25 * t - 0.75, 1.25 * t - 0.25, p[..., 3] * 0.6 + fray * 0.4)
        out.append(np.dstack([p[..., :3], p[..., 3] * thin]))
    f = np.stack(out)
    return fx_channels.smoke(f[..., 3], 0.6 * f[..., 2] + 0.25 * f[..., 0] + 0.15 * f[..., 1], rim(0.72, 0.96))


def signs():
    row = read("scrivened-steel")[1792:]
    cell = np.zeros((CELL, CELL, 3), np.float32)
    # Three signs, apart, of different sizes.
    for which, size, (x, y), turn in ((1, 150, (110, 90), -12), (3, 118, (290, 210), 9), (6, 132, (120, 310), 20)):
        s = cv2.resize(row[:, which * 256:(which + 1) * 256, :3], (size, size), interpolation=cv2.INTER_AREA)
        s = cv2.warpAffine(s, cv2.getRotationMatrix2D((size / 2, size / 2), turn, 1), (size, size))
        cell[y:y + size, x:x + size] = np.maximum(cell[y:y + size, x:x + size], s)
    stroke, halo, when = cell[..., 0], cell[..., 1], cell[..., 2]
    out = []
    for n in range(SHOWN):
        t = n / (SHOWN - 1)
        there = fx_channels.smoothstep(0, 0.12, t / 0.35 + 0.12 - when) * (1 - fx_channels.smoothstep(0.65, 1, t))
        heat = np.clip(stroke * 1.2, 0, 1) * there
        light = np.clip(heat + 0.3 * halo * there, 0, 1)
        out.append(np.stack([heat, light, light, light], -1))
    return np.stack(out) * rim(0.8, 0.98)[None, ..., None]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sheets", type=Path, default=Path("assets/vfx/sheets.png"))
    p.add_argument("--at", type=int, default=7)
    p.add_argument("--look", type=Path)
    a = p.parse_args()
    clouds = [make().astype(np.float32) for make in (fume, ink, billow, thunderhead, signs)]
    if a.look:
        rows = [np.concatenate([(0.12 + 0.8 * c[n, ::3, ::3, 2:3]) * c[n, ::3, ::3, 3:] + c[n, ::3, ::3, :1] * [1, 0.5, 0.1] for n in range(0, 16, 2)], 1) for c in clouds]
        Image.fromarray((np.concatenate(rows).clip(0, 1) ** (1 / 1.6) * 255).astype(np.uint8)).save(a.look)
        return
    out = [np.asarray(Image.open(a.sheets))[:a.at * SHEET]]
    levels = np.array([127, 31, 63, 127], np.float32)
    for c in clouds:
        c = (np.round(np.nan_to_num(c).clip(0, 1) * levels) / levels * 255 + 0.5).astype(np.uint8)
        c[:, :8], c[:, -8:], c[:, :, :8], c[:, :, -8:] = 0, 0, 0, 0
        c[c[..., 3] == 0] = 0
        out.append(c.reshape(GRID, GRID, CELL, CELL, 4).swapaxes(1, 2).reshape(SHEET, SHEET, 4))
    Image.fromarray(np.concatenate(out)).save(a.sheets, optimize=True)
    print(a.sheets, a.at + len(clouds), "sheets", a.sheets.stat().st_size)


main()
