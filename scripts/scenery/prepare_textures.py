"""Prepare the painted texture sets the client's procedural scenery wears.

Reads the pinned Poly Haven CC0 downloads (scripts/proclab/fetch_textures.py
puts them in the gitignored assets/proclab/textures/) and writes, for each
surface, assets/textures/scenery/<name>.jpg and <name>-normal.jpg, which are
tracked and copied by the web build. Ordinary builds never run this.

- colour: a Kuwahara filter flattens photographic grain into brush-like
  patches; ambient occlusion is baked in; the result is pulled most of the
  way to neutral and to one mean brightness, because the client tints every
  surface with palette swatches (docs/ART-DIRECTION.md);
- normal: blurred and renormalized, so it carries form and not noise.

Every filter wraps at the edges, so the sets still tile. Needs numpy and
OpenImageIO; Blender's bundled Python has both:

    ~/dev/blender-5.3/5.3/python/bin/python3.13 -I scripts/scenery/prepare_textures.py
"""

from pathlib import Path
import sys

import numpy as np
import OpenImageIO as oiio

ROOT = Path(__file__).resolve().parent.parent.parent
SOURCE = ROOT / 'assets/proclab/textures'
OUTPUT = ROOT / 'assets/textures/scenery'
SIZE = 1024
# Runtime name -> Poly Haven asset. Keep in step with assets/textures/README.md
# and `Surface::texture` in crates/arena-client/src/scenery.rs.
SETS = {
    'stone': 'rock_08',
    'masonry': 'medieval_blocks_03',
    'cobbles': 'cobblestone_color',
    'roof-tiles': 'clay_roof_tiles_02',
    'slate': 'roof_slates_03',
    'plaster': 'painted_plaster_wall',
    'timber': 'rough_wood',
    'planks': 'weathered_brown_planks',
    'iron': 'rust_coarse_01',
}
RADIUS = 7
PASSES = 2
# How much of the source's own colour survives; the rest is the tint's.
CHROMA = 0.3
# Mean brightness of every colour texture, in linear light. The client
# divides its tints by this.
MEAN = 0.5
LUMA = np.array([0.2126, 0.7152, 0.0722])


def read(path):
    pixels = oiio.ImageBuf(str(path)).get_pixels(oiio.FLOAT)
    return pixels[:, :, :3] if pixels.shape[2] >= 3 else np.repeat(pixels[:, :, :1], 3, 2)


def write(path, pixels):
    path.parent.mkdir(parents=True, exist_ok=True)
    data = (np.clip(pixels, 0, 1) * 255 + 0.5).astype(np.uint8)
    spec = oiio.ImageSpec(data.shape[1], data.shape[0], 3, oiio.UINT8)
    spec.attribute('CompressionQuality', 88)
    out = oiio.ImageOutput.create(str(path))
    out.open(str(path), spec)
    out.write_image(data)
    out.close()


def window_sums(image, size):
    """Sum over every size x size window whose top-left texel is (y, x), wrapping."""
    padded = np.pad(image, ((0, size), (0, size)) + ((0, 0),) * (image.ndim - 2), mode='wrap')
    total = np.cumsum(np.cumsum(padded.astype(np.float64), 0), 1)
    total = np.pad(total, ((1, 0), (1, 0)) + ((0, 0),) * (image.ndim - 2))
    h, w = image.shape[:2]
    return (total[size:size + h, size:size + w] - total[:h, size:size + w]
            - total[size:size + h, :w] + total[:h, :w])


def kuwahara(image, radius):
    size = radius + 1
    count = size * size
    luminance = image @ LUMA
    mean = window_sums(image, size) / count
    spread = window_sums(luminance ** 2, size) / count - (window_sums(luminance, size) / count) ** 2
    best_mean, best_spread = None, None
    for dy in (-radius, 0):
        for dx in (-radius, 0):
            quadrant_mean = np.roll(mean, (-dy, -dx), (0, 1))
            quadrant_spread = np.roll(spread, (-dy, -dx), (0, 1))
            if best_mean is None:
                best_mean, best_spread = quadrant_mean, quadrant_spread
            else:
                better = quadrant_spread < best_spread
                best_mean = np.where(better[:, :, None], quadrant_mean, best_mean)
                best_spread = np.where(better, quadrant_spread, best_spread)
    return best_mean.astype(np.float32)


def blur(image, radius):
    size = 2 * radius + 1
    return (np.roll(window_sums(image, size), (radius, radius), (0, 1)) / (size * size)).astype(np.float32)


def halve(image):
    """A 2x2 box filter, which keeps a tiling image tiling."""
    return (image[0::2, 0::2] + image[1::2, 0::2] + image[0::2, 1::2] + image[1::2, 1::2]) / 4


def shrink(image):
    while image.shape[0] > SIZE:
        image = halve(image)
    return image


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def prepare(name, asset):
    directory = SOURCE / asset
    colour = to_linear(read(directory / 'diff.jpg'))
    for _ in range(PASSES):
        colour = kuwahara(colour, RADIUS)
    # Occlusion (the packed map's red channel), softened so crevices read
    # as painted shade.
    occlusion = blur(read(directory / 'arm.jpg')[:, :, :1], 2)
    colour = colour * (0.45 + 0.55 * occlusion)
    grey = (colour @ LUMA)[:, :, None]
    colour = grey + (colour - grey) * CHROMA
    colour = colour * (MEAN / float((colour @ LUMA).mean()))
    write(OUTPUT / f'{name}.jpg', to_srgb(shrink(colour)))

    normal = blur(blur(read(directory / 'nor.jpg') * 2 - 1, 3), 3)
    normal = shrink(normal)
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-6)
    write(OUTPUT / f'{name}-normal.jpg', normal * 0.5 + 0.5)
    print('prepared', name, 'from', asset)


def main():
    if not SOURCE.is_dir():
        raise SystemExit('run scripts/proclab/fetch_textures.py first')
    for name, asset in SETS.items():
        prepare(name, asset)


if __name__ == '__main__':
    sys.exit(main())
