"""Make Adder's Weep's blade strip (ADR 0200) from one painting.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/adders_weep_blade.py PAINTING.png

The painting is a flat piece of steel eaten by acid, bile lying on it along
both edges. It is laid down four times, turned each time so that no two
neighbors are alike, and joined where they differ least. The bile takes the
green the infusion always had, by how light the painting is there.

adders-weep-color.png  its color, sRGB
adders-weep-data.png   linear: R how high it stands, G how much light comes through
                       (thin bile, bubble rims), B how deep the bile is (0: bare
                       metal)
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_fill_holes, distance_transform_edt, gaussian_filter, label

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions"
JOIN = 220
SIZE = (768, 2400)
# The blade's own edges in the painting, and its rows for a square texel.
LEFT, RIGHT = 40, 738
LONG = 4560


def join(a, b):
    """`b` under `a`, over JOIN rows, along the path of least difference."""
    end, start = a[-JOIN:], b[:JOIN]
    cost = gaussian_filter(np.abs(end - start).sum(2), 1.5)
    best = cost.copy()
    for x in range(1, best.shape[1]):
        above = np.pad(best[:, x - 1], 1, constant_values=np.inf)
        best[:, x] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    y = int(np.argmin(best[12:-12, -1])) + 12
    path = []
    for x in range(best.shape[1] - 1, -1, -1):
        path.append(y)
        if x:
            low = max(y - 1, 0)
            y = low + int(np.argmin(best[low : y + 2, x - 1]))
    path = np.array(path[::-1])
    much = np.clip((np.arange(JOIN)[:, None] - path[None]) / 8 + 0.5, 0, 1)[..., None]
    return np.vstack([a[:-JOIN], end * (1 - much) + start * much, b[JOIN:]])


def near(mask, far):
    """Within `far` texels of `mask`."""
    return distance_transform_edt(~mask) <= far


def large(mask, texels):
    parts, _ = label(mask)
    return (np.bincount(parts.ravel()) > texels)[parts] & mask


def bile(art):
    """Where the bile lies on the painting."""
    soft = gaussian_filter(art, (1.5, 1.5, 0))
    r, g, b = soft[..., 0], soft[..., 1], soft[..., 2]
    green = (g - r > 0.012) & (g - b > -0.03) | (np.minimum(r, g) - b > 0.09) & (g > r * 0.9)
    # Where it is deep it is nearly black, but smooth and never purple.
    grain = gaussian_filter(np.abs(art.mean(2) - gaussian_filter(art.mean(2), 3)), 6)
    wide = gaussian_filter(art, (6, 6, 0))
    green |= (wide[..., 1] - wide[..., 0] > 0.0) & (wide.max(2) < 0.17) & (grain < 0.012)
    green = large(green, 500)
    # Its pale reflections and the bubbles in it belong to it.
    green = ~near(~near(green, 9), 9)
    parts, _ = label(~green)
    small = np.bincount(parts.ravel()) < 5000
    small[0] = False
    green |= small[parts]
    green = gaussian_filter(green.astype(np.float32), 6) > 0.5
    return large(green, 700)


def main():
    art = Image.open(sys.argv[1]).convert("RGB").crop((LEFT, 0, RIGHT, 1376))
    art = art.resize((768, round(1376 * 768 / art.width)), Image.LANCZOS)
    art = np.asarray(art, np.float32) / 255
    # The white behind its nibbled edges is no metal.
    side = np.abs(np.linspace(-1, 1, 768))[None]
    white = near((art.min(2) > 0.6) & (side > 0.86), 5)
    art = np.where(white[..., None], 0.05, art)
    body = bile(art).astype(np.float32)[..., None]
    art = np.dstack([art, body])
    turns = [art, art[:, ::-1], art[::-1], art[::-1, ::-1]]
    # In each, other bubbles have gone dark: no cluster is seen twice alike.
    rng = np.random.default_rng(11)
    for k, turn in enumerate(turns):
        lot = gaussian_filter(rng.standard_normal(turn.shape[:2]), 75)
        lot = (lot - lot.min()) / np.ptp(lot)
        keep = 0.10 + 0.90 * np.clip((lot - 0.50) / 0.16, 0, 1)
        dark = 1 - (1 - keep) * gaussian_filter(turn[..., 3], 4)
        turns[k] = np.dstack([turn[..., :3] * dark[..., None], turn[..., 3]])
    strip = turns[0]
    for turn in turns[1:] + turns[:1]:
        strip = join(strip, turn)
    half = art.shape[0] // 2
    strip = strip[half : strip.shape[0] - (art.shape[0] - half)]
    strip = np.dstack([
        np.asarray(Image.fromarray(strip[..., k]).resize((768, LONG), Image.LANCZOS)) for k in range(4)])
    wrap = ("wrap", "nearest")
    strip, wet = strip[..., :3], np.clip(gaussian_filter(strip[..., 3], 1.2, mode=wrap), 0, 1)
    light = strip @ np.array([0.3, 0.55, 0.15], np.float32)
    body = wet > 0.5
    deep = distance_transform_edt(body)
    dome = gaussian_filter(np.sqrt(1 - (1 - np.clip(deep / 22, 0, 1)) ** 2), 1.5, mode=wrap)

    # What the painter lit in it: rims, bubbles, the thin yellow places. Its
    # wide gray reflections are taken out; the game has its own.
    gray = strip.max(2) - strip.min(2)
    pale = np.clip((light - 0.25) / 0.25, 0, 1) * np.clip((0.16 - gray) / 0.1, 0, 1)
    pale = gaussian_filter(pale, 5, mode=wrap)
    value = light * (1 - 0.75 * pale)
    yellow = np.clip((np.minimum(strip[..., 0], strip[..., 1]) - strip[..., 2]) / 0.3, 0, 1)
    stops = np.array([0.0, 0.10, 0.24, 0.42, 0.75])
    ramp = np.array([[0.004, 0.030, 0.018], [0.016, 0.105, 0.045], [0.10, 0.27, 0.075],
                     [0.38, 0.55, 0.13], [0.74, 0.86, 0.42]])
    tone = value * 0.85 + 0.16 * yellow
    green = np.dstack([np.interp(tone, stops, ramp[:, k]) for k in range(3)])
    metal = light[..., None] * np.array([0.80, 0.90, 0.82]) * 0.40 + strip * np.array([0.06, 0.06, 0.05])
    metal = np.clip(metal, 0, 0.42)
    # Wet and stained for a little way round the bile.
    stain = gaussian_filter(wet, 16, mode=wrap)[..., None] * (1 - wet[..., None])
    metal = metal * (1 - 0.7 * stain) + np.array([0.03, 0.085, 0.03]) * stain
    color = metal * (1 - wet[..., None]) + green * wet[..., None]

    fine = light - gaussian_filter(light, 14, mode=wrap)
    height = 0.3 + (0.9 * (1 - wet) + 0.45 * wet) * fine + 0.5 * dome
    through = np.clip(np.interp(tone, [0.08, 0.45], [0, 1]), 0, 1) * wet

    def save(picture, name):
        picture = Image.fromarray((np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8))
        picture.resize(SIZE, Image.LANCZOS).save(OUT / f"adders-weep-{name}.png", optimize=True)

    save(color, "color")
    save(np.dstack([height, through, wet * (0.35 + 0.65 * dome)]), "data")


main()
