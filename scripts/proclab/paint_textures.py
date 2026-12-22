"""Turn the lab's photographed texture sets into a painted-looking variant.

Research tooling for docs/research/procedural-environments.md. Reads
assets/proclab/textures/<set>/ and writes assets/proclab/textures_painted/<set>/:

- colour: a Kuwahara filter (each texel takes the mean of whichever
  neighbouring quadrant varies least), which flattens photographic grain into
  brush-like patches with crisp edges, then a lift in saturation;
- normal: blurred and renormalized, so it carries form and not noise;
- roughness: blurred and pushed toward matte; occlusion and height unchanged.

Every filter wraps at the edges, so the sets still tile. Needs numpy and
OpenImageIO; Blender's bundled Python has both:

    ~/dev/blender-5.3/5.3/python/bin/python3.13 -I scripts/proclab/paint_textures.py
"""

from pathlib import Path
import sys

import numpy as np
import OpenImageIO as oiio

ROOT = Path(__file__).resolve().parent.parent.parent
SOURCE = ROOT / 'assets/proclab/textures'
OUTPUT = ROOT / 'assets/proclab/textures_painted'
RADIUS = 7
PASSES = 2
SATURATION = 1.3


def read(path):
    pixels = oiio.ImageBuf(str(path)).get_pixels(oiio.FLOAT)
    return pixels[:, :, :3] if pixels.shape[2] >= 3 else np.repeat(pixels[:, :, :1], 3, 2)


def write(path, pixels):
    path.parent.mkdir(parents=True, exist_ok=True)
    data = (np.clip(pixels, 0, 1) * 255 + 0.5).astype(np.uint8)
    spec = oiio.ImageSpec(data.shape[1], data.shape[0], 3, oiio.UINT8)
    spec.attribute('CompressionQuality', 92)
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
    luminance = image @ np.array([0.2126, 0.7152, 0.0722])
    mean = window_sums(image, size) / count
    spread = window_sums(luminance ** 2, size) / count - (window_sums(luminance, size) / count) ** 2
    best_mean, best_spread = None, None
    # The four quadrants that share the texel as a corner.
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


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def paint(directory):
    name = directory.name
    colour = to_linear(read(directory / 'diff.jpg'))
    for _ in range(PASSES):
        colour = kuwahara(colour, RADIUS)
    grey = (colour @ np.array([0.2126, 0.7152, 0.0722]))[:, :, None]
    write(OUTPUT / name / 'diff.jpg', to_srgb(grey + (colour - grey) * SATURATION))

    normal = blur(blur(read(directory / 'nor.jpg') * 2 - 1, 3), 3)
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-6)
    write(OUTPUT / name / 'nor.jpg', normal * 0.5 + 0.5)

    packed = read(directory / 'arm.jpg')
    packed[:, :, 1] = np.clip(blur(packed[:, :, 1:2], 4)[:, :, 0] * 0.6 + 0.36, 0, 1)
    write(OUTPUT / name / 'arm.jpg', packed)
    write(OUTPUT / name / 'disp.jpg', read(directory / 'disp.jpg'))
    print('painted', name)


def main():
    if not SOURCE.is_dir():
        raise SystemExit('run scripts/proclab/fetch_textures.py first')
    for directory in sorted(SOURCE.iterdir()):
        paint(directory)


if __name__ == '__main__':
    sys.exit(main())
