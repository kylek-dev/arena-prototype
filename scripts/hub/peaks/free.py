"""How freely the painted fog may drift: 0 by the foot of a mountain or tower, 1 out in
the open. Round the court (0..1 from west by north, as peaks.wesl reads it) and outward
by the logarithm of the distance, 100 m to 40 km.  free.py RENDERDIR OUT.png"""
import sys, json, numpy as np, cv2; from pathlib import Path; from PIL import Image
from scipy.ndimage import distance_transform_edt as edt
W = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks'); rd = Path(sys.argv[1]); w, h = 1024, 512
az = ((np.arange(w) + .5) / w - .5) * 2 * np.pi; r = .1 * 400 ** ((np.arange(h) + .5) / h); A, R = np.meshgrid(az, r)
x, y = R * np.cos(A), -R * np.sin(A); d = np.stack([x, np.full_like(x, -.28), y], -1); rock = np.zeros((h, w), bool)      # the cube's frame: x east, y up, z north
AX = {0: ((1, 0, 0), (0, 0, -1), (0, 1, 0)), 1: ((-1, 0, 0), (0, 0, 1), (0, 1, 0)), 4: ((0, 0, 1), (1, 0, 0), (0, 1, 0)), 5: ((0, 0, -1), (-1, 0, 0), (0, 1, 0))}
for f, ax in AX.items():
    q = np.load(rd / f'face{f}.npz'); a, z = q['a'], q['pos'][..., 2]; n = a.shape[0]; k = d @ np.array(ax[0], float); U = (d @ np.array(ax[1], float)) / k; V = (d @ np.array(ax[2], float)) / k
    ins = (k > 0) & (abs(U) < 1) & (abs(V) < 1); m = ((a > .2) & (z > -.31)).astype(np.float32); rock |= ins & (cv2.remap(m, ((U + 1) / 2 * n - .5).astype(np.float32), ((1 - V) / 2 * n - .5).astype(np.float32), cv2.INTER_LINEAR) > .1)
# One step is .35 degrees round, and .67 as much outward for what the drift can cross.
p = np.pad(rock, ((0, 0), (w // 2, w // 2)), mode='wrap'); D = edt(~p, sampling=(.67, .352))[:, w // 2:-w // 2]; s = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1))
free = np.minimum.accumulate(s(1., 10., D), 0)      # nothing moves behind a mountain's foot
for k, (tx, ty) in ((k, v) for k, v in json.load(open(Path(__file__).resolve().parent / 'place.json')).items() if k.startswith('spire')): free *= s(.16, 1.3, np.hypot(x - tx, y - ty))
free = cv2.resize(cv2.GaussianBlur(np.pad(free, ((0, 0), (16, 16)), mode='wrap'), (0, 0), 2)[:, 16:-16].astype(np.float32), (512, 128), interpolation=cv2.INTER_AREA)
Image.fromarray((free * 255 + .5).astype('uint8')).save(sys.argv[2]); print('free', free.mean().round(2))
