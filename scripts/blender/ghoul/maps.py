"""Writes the baked maps as the game takes them, at each size asked for: `maps.py SIZE...`.

What lies between the charts is filled from them: seen from afar the smaller copies of a texture mix it in, and
black there means shiny, so the body's edges sparkled. A normal that points into the body, where a ray of the bake
met the far side of the cloth, is turned back out.
"""

import os
import sys

import numpy as np
from PIL import Image

WORK = os.environ['GHOUL_ART'] + '/work/'


def baked(name):
    return np.asarray(Image.open(f'{WORK}g_{name}.png').convert('RGB'), np.float32) / 255


def filled(image, known):
    """`image` where `known` (0 or 1), and elsewhere the mean of what is known around it, as wide as it takes."""
    if known.all() or known.shape[0] == 1:
        return image
    side = known.shape[0] // 2
    quarters = known.reshape(side, 2, side, 2, 1)
    count = quarters.sum((1, 3))
    small = (image[..., None, :].reshape(side, 2, side, 2, -1) * quarters).sum((1, 3)) / np.maximum(count, 1)
    small = filled(small, (count > 0).astype(np.float32))
    return np.where(known > 0, image, small.repeat(2, 0).repeat(2, 1))


def save(image, name, size, quality):
    picture = Image.fromarray((image.clip(0, 1) * 255).round().astype('uint8'))
    picture.resize((size, size), Image.LANCZOS).save(
        f'{WORK}x_{name}_{size}.jpg', quality=quality, subsampling=0
    )


rough = baked('rough')
known = (rough[..., :1] > 0).astype(np.float32)
color = filled(baked('color'), known)
normal = baked('normal') * 2 - 1
normal[..., 2] = np.maximum(normal[..., 2], 0.25)
normal = filled(normal, known)
normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-6)
surface = np.dstack([baked('ao')[..., 0], rough[..., 0], np.zeros(rough.shape[:2], np.float32)])
surface = filled(surface, known)
for size in map(int, sys.argv[1:]):
    save(color, 'color', size, 92)
    save(normal / 2 + 0.5, 'normal', size, 94)
    save(surface, 'orm', size, 90)
