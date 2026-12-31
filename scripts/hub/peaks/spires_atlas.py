"""The near towers' own picture, cut from fog.py's `only=1` run as the hub's eye
sees each, and how a point of a tower finds its place on it.
spires_atlas.py PREFIX OUT.png PARAMS.json"""
import sys, json, numpy as np, cv2; from pathlib import Path; from PIL import Image
from scipy.ndimage import distance_transform_edt as edt
W = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks'); pre, out, par = sys.argv[1:4]
AX = [((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)), None, None, ((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0))]
B = lambda v: np.array([v[0], v[2], v[1]], float)
F = {f: np.load(f'{pre}.{f}.npz') for f in (0, 1, 4, 5) if Path(f'{pre}.{f}.npz').exists()}
P = {k: v for k, v in json.load(open(Path(__file__).resolve().parent / 'place.json')).items() if k.startswith('spire')}
D = 33.; tiles = []; prm = {}
for name, (x, y) in P.items():
    v = np.load(W / f'data/{name}_mesh.npz')['v']; v = v[v[:, 2] > -.31]; a = np.arctan2(-x, y); c, s = np.cos(a), np.sin(a)
    q = np.stack([v[:, 0] * c - v[:, 1] * s + x, v[:, 0] * s + v[:, 1] * c + y, v[:, 2]], 1)
    fw = np.array([x, y, -.10]); fw /= np.linalg.norm(fw); r = np.cross(fw, [0, 0, 1]); r /= np.linalg.norm(r); u = np.cross(r, fw)
    g = np.stack([q @ r, q @ u], 1) / (q @ fw)[:, None]; lo, hi = g.min(0) - .006, g.max(0) + .006; dens = D * 57.2958; w, h = (np.ceil((hi - lo) * dens / 8) * 8).astype(int); hi = lo + np.array([w, h]) / dens
    prm[name] = dict(fw=fw.tolist(), r=r.tolist(), u=u.tolist(), lo=lo.tolist(), hi=hi.tolist(), w=int(w), h=int(h)); gx = lo[0] + (np.arange(w) + .5) / dens; gy = hi[1] - (np.arange(h) + .5) / dens
    d = fw + gx[None, :, None] * r + gy[:, None, None] * u; col = np.zeros((h, w, 3), np.float32); m = np.zeros((h, w), np.float32)
    for f, z in F.items():
        ax = [B(k) for k in AX[f]]; k = d @ ax[0]; U = (d @ ax[1]) / k; V = (d @ ax[2]) / k; ins = (k > 0) & (abs(U) < 1) & (abs(V) < 1); n = z['m'].shape[0]
        mx = ((U + 1) / 2 * n - .5).astype(np.float32); my = ((1 - V) / 2 * n - .5).astype(np.float32); near = np.linalg.norm(z['pos'][..., :2] - [x, y], axis=-1) < .45; mk = (z['m'] & near).astype(np.float32)
        cc = cv2.remap(z['c'] * mk[..., None], mx, my, cv2.INTER_LINEAR); mm = cv2.remap(mk, mx, my, cv2.INTER_LINEAR); col += np.where(ins[..., None], cc, 0); m += np.where(ins, mm, 0)
    good = m > .75; ix = edt(~good, return_distances=False, return_indices=True); col = col / np.maximum(m, 1e-3)[..., None]; tiles.append(col[ix[0], ix[1]]); print(name, w, h, good.mean().round(2))
H = max(t.shape[0] for t in tiles); at = 0
A = np.concatenate([np.pad(t, ((0, H - t.shape[0]), (0, 0), (0, 0)), mode='edge') for t in tiles], 1)
for k in prm: prm[k]['at'] = at; at += prm[k]['w']; prm[k]['W'] = A.shape[1]; prm[k]['H'] = H
Image.fromarray(np.clip(A * 255 + .5, 0, 255).astype('uint8')).save(out); json.dump(prm, open(par, 'w')); print(A.shape)
