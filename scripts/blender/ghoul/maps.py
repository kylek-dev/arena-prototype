"""Writes the baked maps as the game takes them, at each size asked for: `maps.py SIZE...`."""

import os
import sys
import numpy as np
from PIL import Image

W = os.environ['GHOUL_ART'] + '/work/'
for size in map(int, sys.argv[1:]):
    one = lambda k: Image.open(f'{W}g_{k}.png').convert('RGB').resize((size, size), Image.LANCZOS)
    one('color').save(f'{W}x_color_{size}.jpg', quality=92, subsampling=0)
    n = np.asarray(one('normal'), np.float32) / 127.5 - 1
    n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-6)
    Image.fromarray(((n + 1) * 127.5).round().astype('uint8')).save(
        f'{W}x_normal_{size}.jpg', quality=94, subsampling=0
    )
    a, r = np.asarray(one('ao'))[..., 0], np.asarray(one('rough'))[..., 0]
    Image.fromarray(np.dstack([a, r, np.zeros_like(a)])).save(f'{W}x_orm_{size}.jpg', quality=90, subsampling=0)
