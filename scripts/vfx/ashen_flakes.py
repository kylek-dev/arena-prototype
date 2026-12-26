"""Make Ashen Shroud's loose flakes and the crust on its edges (ADR 0200) from
two paintings.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/ashen_flakes.py FLAKES.png CHARCOAL.png

FLAKES is sixteen flakes of burnt paper, four by four, on black; CHARCOAL is
the blade's own painting, whose borders are caked with ash.

ashen-shroud-air.png     sRGB on black, 1024 x 1024, a flake a cell
ashen-shroud-fringe.png  sRGB on black, 2048 x 256, its bottom row the edge,
                         goes round: the caked ash in a torn line, and flakes
                         that peel up out of it
In both, what is there is nowhere under 20 of 255 in green, and what is not is 0.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_opening, gaussian_filter, gaussian_filter1d, label

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
LEAST = 20 / 255
W, H = 2048, 256


def cells(path):
    """Each flake: its colour and where it is, 0 to 1, 256 x 256."""
    art = Image.open(path).convert("RGB").resize((1024, 1024), Image.LANCZOS)
    art = np.asarray(art, np.float32) / 255
    out = []
    for k in range(16):
        y, x = (k // 4) * 256, (k % 4) * 256
        one = art[y : y + 256, x : x + 256]
        there = binary_opening(one.max(2) > 0.085, iterations=1)
        parts, count = label(there)
        # The flake, not a stray grain or the cell's border.
        sizes = [(parts == n + 1).sum() for n in range(count)]
        there = parts == int(np.argmax(sizes)) + 1
        out.append((one, np.clip(gaussian_filter(there.astype(np.float32), 0.7) * 1.6 - 0.3, 0, 1)))
    return out


def solid(color, there):
    color = color.copy()
    color[..., 1] = np.maximum(color[..., 1], LEAST)
    return color * there[..., None]


def save(name, picture):
    Image.fromarray((picture.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / name, optimize=True)
    print(name, picture.shape, float((picture.max(2) > 0).mean()))


def main():
    rng = np.random.default_rng(12)
    flakes = cells(sys.argv[1])
    air = np.zeros((1024, 1024, 3), np.float32)
    # Dark and spread flat, a flake in the air is a moth: curled pale ones,
    # turned over, in their place.
    loose = list(flakes)
    for dark, curled in ((14, 6), (5, 15), (8, 4)):
        loose[dark] = tuple(part[::-1] for part in flakes[curled])
    for k, (color, there) in enumerate(loose):
        y, x = (k // 4) * 256, (k % 4) * 256
        there = there.copy()
        there[:5] = there[-5:] = 0
        there[:, :5] = there[:, -5:] = 0
        air[y : y + 256, x : x + 256] = solid(color, there)
    save("ashen-shroud-air.png", air)

    # The caked border of the charcoal, turned to lie along the edge.
    coal = Image.open(sys.argv[2]).convert("RGB")
    w, h = coal.size
    cake = coal.crop((int(0.05 * w), int(0.05 * h), int(0.19 * w), int(0.95 * h))).transpose(Image.ROTATE_270)
    cake = np.asarray(cake.resize((W // 2, 90), Image.LANCZOS), np.float32) / 255
    cake = np.concatenate([cake, cake[:, ::-1]], 1)
    # Torn: a line of large and small bites.
    line = sum(a * gaussian_filter1d(rng.standard_normal(W), s, mode="wrap") * s**0.5 for s, a in ((90, 16), (22, 12), (6, 9), (1.5, 6)))
    tall = np.clip(20 + line, 2, 86)
    rows = np.arange(90)[::-1, None]
    there = np.clip((tall[None] - rows) / 2 + 0.5, 0, 1)
    out = np.zeros((H, W, 3), np.float32)

    def lay(color, there, x, foot):
        """Over what is there; `foot` is how far it is sunk under the edge."""
        ht, wd = there.shape
        color = solid(color, np.ones_like(there))
        for row in range(ht):
            y = H - ht + row + foot
            if 0 <= y < H:
                at = (x + np.arange(wd)) % W
                m = there[row][:, None]
                out[y, at] = out[y, at] * (1 - m) + color[row] * m

    def flake(low, high):
        color, there = flakes[rng.integers(16)]
        big = int(rng.uniform(low, high))
        turn, wide = rng.uniform(0, 360), int(big * rng.uniform(0.7, 1.5))
        both = np.dstack([color * there[..., None], there])
        both = np.dstack([np.asarray(Image.fromarray(both[..., k]).rotate(turn, Image.BICUBIC).resize((wide, big), Image.LANCZOS)) for k in range(4)]).clip(0, 1)
        color = both[..., :3] / np.maximum(both[..., 3:], 0.05)
        # Darker toward its foot, where it is still charred.
        color = color * np.linspace(1.0, 0.35, big)[:, None, None]
        lay(color, both[..., 3], int(rng.integers(W)), int(big * rng.uniform(0.25, 0.6)))

    for _ in range(16):
        flake(110, 240)
    lay(cake * 0.9, there, 0, 0)
    for _ in range(26):
        flake(40, 110)
    out[:3] = 0
    out[out.max(2) < LEAST * 0.5] = 0
    save("ashen-shroud-fringe.png", out)


main()
