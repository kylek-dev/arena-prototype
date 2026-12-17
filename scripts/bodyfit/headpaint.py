"""Step 6b (only with a separate head target): the head target's paint onto the kit's head texture, so the face can be
judged. Each texel of Skin_Head (the head UV island, finished_kit/layout.py crop) is placed on the fitted surface,
moved to the nearest point of the aligned head target, and takes that point's paint. It is blended with the body's
own paint by the head hook's weights (1 on the head, 0 below the neck band), after a per-channel gain that matches
the head paint to the body paint inside the band. Then build_kit.py runs again in the stage.
python headpaint.py BODY   (after kit.py)  -> OUT/kit/<kit_id>.glb with the head paint, OUT/head/skin_head.png"""
import json, os, shutil, subprocess, sys
import numpy as np, igl, cv2
from PIL import Image
from common import load_config, FK

c = load_config(sys.argv[1]); out = c['out']; stage = out + 'stage/'
sys.path.insert(0, FK)
os.environ['PITBORN_ART'] = stage.rstrip('/'); os.environ['KIT_BODY'] = c['kit_body']
import layout                                                                   # noqa: E402  (reads the stage)
from kitlib import KIT, bilinear                                                # noqa: E402
L = layout.compute()
fe = np.load(c['work'] + 'fit_eyes.npz'); V = fe['V']                          # the fit, in the head target's space
ht = np.load(c['work'] + 'head_target.npz'); wv = ht['blend']
himg = np.asarray(Image.open(out + 'head/work/basecolor.png').convert('RGB'), np.float32) / 255
tex_p = KIT + 'tex/skin_head.png'; old = np.asarray(Image.open(tex_p).convert('RGB'), np.float32) / 255; S = old.shape[0]
rect = L['crop_head']; Q = L['Q'][L['use_head_tex']]; uvq = L['uvq'][L['use_head_tex']]
px = np.stack([(uvq[..., 0] - rect[0]) / (rect[2] - rect[0]) * S - 0.5, (rect[3] - uvq[..., 1]) / (rect[3] - rect[1]) * S - 0.5], -1)

# rasterise the head island: texel -> (triangle's 3 vertices, barycentrics)
pts, wts, vid = [], [], []
for f in range(len(Q)):
    for tri in ((0, 1, 2), (0, 2, 3)):
        a, b, d = px[f, tri[0]], px[f, tri[1]], px[f, tri[2]]
        x0, y0 = np.floor(np.minimum(np.minimum(a, b), d)).astype(int); x1, y1 = np.ceil(np.maximum(np.maximum(a, b), d)).astype(int)
        xs, ys = np.meshgrid(np.arange(max(x0, 0), min(x1, S - 1) + 1), np.arange(max(y0, 0), min(y1, S - 1) + 1))
        p = np.stack([xs.ravel(), ys.ravel()], 1).astype(float); M = np.array([b - a, d - a]).T
        if abs(np.linalg.det(M)) < 1e-9: continue
        l12 = np.linalg.solve(M, (p - a).T).T; l0 = 1 - l12.sum(1); ok = (l0 >= -1e-3) & (l12 >= -1e-3).all(1)
        if ok.any():
            pts.append(p[ok].astype(int)); wts.append(np.c_[l0[ok], l12[ok]]); vid.append(np.tile(Q[f, list(tri)], (ok.sum(), 1)))
pts, wts, vid = np.concatenate(pts), np.concatenate(wts), np.concatenate(vid)
X = (V[vid] * wts[..., None]).sum(1); w = (wv[vid] * wts).sum(1)
# nearest point on the head target, its paint
_, ti, C = igl.point_mesh_squared_distance(X, ht['V'], ht['F'])
T3 = ht['V'][ht['F'][ti]]; bc = igl.barycentric_coordinates_tri(C, T3[:, 0].copy(), T3[:, 1].copy(), T3[:, 2].copy())
uv = (ht['corner_uv'][ti] * bc[..., None]).sum(1)
col = bilinear(himg, uv)                                                       # glTF UVs (v down), as prep.py samples them
base = old[pts[:, 1], pts[:, 0]]
band = (w > 0.05) & (w < 0.95)
gain = base[band].mean(0) / np.maximum(col[band].mean(0), 1e-3)
new = old.copy(); new[pts[:, 1], pts[:, 0]] = w[:, None] * np.clip(col * gain, 0, 1) + (1 - w[:, None]) * base
filled = np.zeros((S, S), bool); filled[pts[:, 1], pts[:, 0]] = True
for _ in range(4):                                                              # bleed 4 px into the gutters
    grow = cv2.dilate(filled.astype(np.uint8), np.ones((3, 3), np.uint8)).astype(bool) & ~filled
    if not grow.any(): break
    acc = cv2.blur(new * filled[..., None], (3, 3)); cnt = cv2.blur(filled.astype(np.float32), (3, 3))
    new[grow] = acc[grow] / cnt[grow][:, None]; filled |= grow
Image.fromarray((np.clip(new, 0, 1) * 255 + 0.5).astype(np.uint8)).save(tex_p, optimize=True)
os.makedirs(out + 'head', exist_ok=True); shutil.copy(tex_p, out + 'head/skin_head.png')
info = dict(texels=int(len(pts)), head_texels=int((w >= 0.95).sum()), band_texels=int(band.sum()), gain=gain.round(3).tolist(),
            target_distance_p95_mm=float(np.percentile(np.linalg.norm(C - X, axis=1), 95) * 1e3))
json.dump(info, open(out + 'head/headpaint.json', 'w'), indent=1)
print('head paint: %d texels (%d head, %d in the neck band), colour gain %s, texel-to-target distance p95 %.2f mm' % (
    info['texels'], info['head_texels'], info['band_texels'], info['gain'], info['target_distance_p95_mm']))
py = os.environ.get('KIT_PYTHON', os.path.expanduser('~/dev/warrior/.venv/bin/python'))
r = subprocess.run([py, 'build_kit.py'], cwd=FK, env=dict(os.environ), capture_output=True, text=True)
if r.returncode: sys.exit(r.stdout[-2000:] + r.stderr[-3000:])
kdir = KIT
for f in os.listdir(kdir + 'out'): shutil.copy(kdir + 'out/' + f, out + 'kit/' + f)
print('kit rebuilt with the head paint')
