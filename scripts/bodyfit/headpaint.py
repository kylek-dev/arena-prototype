"""Step 6b (only with a separate head target): the head target's paint onto the kit, so the face's likeness comes from
its paint. In the kit's master skin UV space (finished_kit/textures.py crops the head texture from it), each texel of
the head UV island is placed on the fitted surface, moved to the nearest point of the aligned head target, and takes
that point's paint. It is blended with the body's own paint by the head hook's weights (1 on the head, 0 below the
neck band), after a per-channel gain that matches the head paint to the body paint inside the band.
Brows (YAML head_hook.brows): 'paint' keeps the head's painted brows in the skin (the shared brow layer's quads, the
male's, do not cover a brow that sits higher or longer; its options then add a second brow); 'layer' takes them out of the
skin (inpainted) into the brow layer (brows.py, painted brow kept, coverage by darkness) so 'None' shows bare skin. Then brows.py and build_kit.py run again in the stage.
python headpaint.py BODY   (after kit.py)  -> OUT/kit/<kit_id>.glb with the head paint, OUT/head/headpaint.json"""
import json, os, shutil, subprocess, sys
import numpy as np, igl, cv2
from PIL import Image
from common import load_config, FK

c = load_config(sys.argv[1]); out = c['out']; stage = out + 'stage/'
sys.path.insert(0, FK)
os.environ['PITBORN_ART'] = stage.rstrip('/'); os.environ['KIT_BODY'] = c['kit_body']
import layout                                                                   # noqa: E402  (reads the stage)
from kitlib import KIT, REF_KIT, bilinear                                       # noqa: E402
L = layout.compute()
fe = np.load(c['work'] + 'fit_eyes.npz'); V = fe['V']                          # the fit, in the head target's space
ht = np.load(c['work'] + 'head_target.npz'); wv = ht['blend']
himg = np.asarray(Image.open(out + 'head/work/basecolor.png').convert('RGB'), np.float32) / 255
load = lambda p: np.asarray(Image.open(p).convert('RGB'), np.float32) / 255
skin0, dense0 = load(KIT + 'work/tex_skin.png'), load(KIT + 'work/bake_dense.png'); R = skin0.shape[0]
use = L['use_head_tex']; Q = L['Q'][use]; uvq = L['uvq'][use]
px = np.stack([uvq[..., 0] * R - 0.5, (1 - uvq[..., 1]) * R - 0.5], -1)       # master pixels (rows run down)
brow_q = {tuple(q) for q in np.load((REF_KIT or KIT) + 'work/brows.npz')['quads'].tolist()}

# rasterise the head island in the master: texel -> (triangle's 3 vertices, barycentrics), and whether it is a brow quad
pts, wts, vid, isb = [], [], [], []
for f in range(len(Q)):
    for tri in ((0, 1, 2), (0, 2, 3)):
        a, b, d = px[f, tri[0]], px[f, tri[1]], px[f, tri[2]]
        x0, y0 = np.floor(np.minimum(np.minimum(a, b), d)).astype(int); x1, y1 = np.ceil(np.maximum(np.maximum(a, b), d)).astype(int)
        xs, ys = np.meshgrid(np.arange(max(x0, 0), min(x1, R - 1) + 1), np.arange(max(y0, 0), min(y1, R - 1) + 1))
        p = np.stack([xs.ravel(), ys.ravel()], 1).astype(float); M = np.array([b - a, d - a]).T
        if abs(np.linalg.det(M)) < 1e-9: continue
        l12 = np.linalg.solve(M, (p - a).T).T; l0 = 1 - l12.sum(1); ok = (l0 >= -1e-3) & (l12 >= -1e-3).all(1)
        if ok.any():
            pts.append(p[ok].astype(int)); wts.append(np.c_[l0[ok], l12[ok]]); vid.append(np.tile(Q[f, list(tri)], (ok.sum(), 1)))
            isb.append(np.full(ok.sum(), tuple(Q[f]) in brow_q))
pts, wts, vid, isb = np.concatenate(pts), np.concatenate(wts), np.concatenate(vid), np.concatenate(isb)
X = (V[vid] * wts[..., None]).sum(1); w = (wv[vid] * wts).sum(1)
_, ti, C = igl.point_mesh_squared_distance(X, ht['V'], ht['F'])
T3 = ht['V'][ht['F'][ti]]; bc = igl.barycentric_coordinates_tri(C, T3[:, 0].copy(), T3[:, 1].copy(), T3[:, 2].copy())
col = bilinear(himg, (ht['corner_uv'][ti] * bc[..., None]).sum(1))           # glTF UVs (v down), as prep.py samples them
base = skin0[pts[:, 1], pts[:, 0]]
band = (w > 0.05) & (w < 0.95)
gain = base[band].mean(0) / np.maximum(col[band].mean(0), 1e-3); col = np.clip(col * gain, 0, 1)

def to_img(vals, img):
    o = img.copy(); o[pts[:, 1], pts[:, 0]] = vals; return o
with_brows = to_img(w[:, None] * col + (1 - w[:, None]) * base, skin0)
# the head's eye opening (the fit's lid margin, eye_outline.json, left eye; mirrored for the right): skin texels whose
# nearest head point falls inside it would carry eye white or iris onto the lids; they are inpainted from the skin
eo = json.load(open(c['work'] + 'eye_outline.json')); poly = (np.concatenate([np.array(eo['upper']), np.array(eo['lower'])[::-1]]) * 1e-3).astype(np.float32)
ic_, ir_ = np.array(eo['iris_centre']) * 1e-3, eo['iris_radius'] * 1e-3
Cx = np.c_[np.abs(C[:, 0]), C[:, 2]].astype(np.float32); near = (np.abs(Cx[:, 0] - ic_[0]) < 0.03) & (np.abs(Cx[:, 1] - ic_[1]) < 0.02) & (C[:, 1] < X[:, 1] + 0.01)
in_eye = np.zeros(len(C), bool); in_eye[near] = [cv2.pointPolygonTest(poly.reshape(-1, 1, 2), (float(x), float(z)), True) > -0.001 for x, z in Cx[near]]   # and 1 mm round it: the painted opening is a little larger than the detected one
em = np.zeros((R, R), np.uint8); em[pts[in_eye, 1], pts[in_eye, 0]] = 255; em = cv2.dilate(em, np.ones((5, 5), np.uint8))
ys_, xs_ = np.where(em > 0)
if len(ys_):
    pad = 40; y0, y1, x0, x1 = max(ys_.min() - pad, 0), min(ys_.max() + pad, R), max(xs_.min() - pad, 0), min(xs_.max() + pad, R)
    with_brows[y0:y1, x0:x1] = cv2.inpaint((np.clip(with_brows[y0:y1, x0:x1], 0, 1) * 255).astype(np.uint8), em[y0:y1, x0:x1], 9, cv2.INPAINT_TELEA).astype(np.float32) / 255
# the head's eye white: median paint inside the opening, beyond the iris
def eye_paint(G, ic_):
    """The head's paint seen straight from the front at points (x, z) of its eye (exact ray hits, nearest first)."""
    cen = ht['V'][ht['F']].mean(1); sel = (np.abs(cen[:, 0] - ic_[0]) < 0.03) & (np.abs(cen[:, 2] - ic_[1]) < 0.02)
    T = ht['V'][ht['F'][sel]]; CU = ht['corner_uv'][sel]; e1, e2 = T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]; dv = np.array([0, 1.0, 0])
    pv = np.cross(dv, e2); det = (e1 * pv).sum(1); okd = np.abs(det) > 1e-14; inv = 1 / np.where(okd, det, 1); out_ = []
    for x, z in G:
        tv = np.array([x, -1.0, z]) - T[:, 0]; u = (tv * pv).sum(1) * inv; qv = np.cross(tv, e1); v = (qv @ dv) * inv; t = (qv * e2).sum(1) * inv
        hit = okd & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)
        if hit.any():
            k = np.where(hit)[0][np.argmin(t[hit])]; out_.append(bilinear(himg, ((CU[k] * np.array([1 - u[k] - v[k], u[k], v[k]])[:, None]).sum(0))[None])[0])
    return np.array(out_)
gx, gz = np.meshgrid(np.linspace(poly[:, 0].min(), poly[:, 0].max(), 40), np.linspace(poly[:, 1].min(), poly[:, 1].max(), 16))
G = np.c_[gx.ravel(), gz.ravel()]
G = G[[cv2.pointPolygonTest(poly.reshape(-1, 1, 2), (float(x), float(z)), True) > 0.0008 and np.hypot(x - ic_[0], z - ic_[1]) > 1.25 * ir_ for x, z in G]]
sp_ = eye_paint(G, ic_); sclera = np.median(sp_, 0) if len(sp_) > 10 else None       # 0.8 mm inside the opening, beyond the iris
if sclera is not None:                                                         # the eye white sheet recoloured to it (its shading kept)
    ew = np.asarray(Image.open(KIT + 'tex/eye_white.png').convert('RGB'), np.float32) / 255; ref_ = np.median(ew[:, :192].reshape(-1, 3), 0)
    ew[:, :192] = ew[:, :192] * (sclera / np.maximum(ref_, 1e-3))[None, None]      # the right quarter is the catchlight swatch: kept white
    Image.fromarray((np.clip(ew, 0, 1) * 255 + 0.5).astype(np.uint8)).save(KIT + 'tex/eye_white.png')
# brows out of the skin: in the brow quads (and their mirror, which the rasteriser covers as the same quads' twins),
# paint clearly darker and warmer than the brow zone's own skin is the brow; inpaint it from the skin around it
xb = np.abs(X[:, 0]); zone = isb.copy()
if zone.any():                                                                  # the right brow: texels mirrored onto the left brow quads' extent
    bx0, bx1 = xb[zone].min(), xb[zone].max(); bz0, bz1 = X[zone, 2].min(), X[zone, 2].max()
    zone = (xb >= bx0) & (xb <= bx1) & (X[:, 2] >= bz0) & (X[:, 2] <= bz1) & (X[:, 1] < -0.03)
lum = with_brows[pts[:, 1], pts[:, 0]] @ np.array([0.2126, 0.7152, 0.0722], np.float32)
ref = np.median(lum[zone]) if zone.any() else 0
cv_ = with_brows[pts[:, 1], pts[:, 0]]
dark = zone & (lum < ref - 0.05) & (cv_[:, 0] - cv_[:, 2] > 0.06)
mask = np.zeros((R, R), np.uint8); mask[pts[dark, 1], pts[dark, 0]] = 255
mask = cv2.dilate(cv2.morphologyEx(mask, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)), np.ones((7, 7), np.uint8))
ys, xs = np.where(mask > 0)
BROWS = (c.get('head_hook') or {}).get('brows', 'paint')
if len(ys) and BROWS == 'layer':
    pad = 40; y0, y1, x0, x1 = max(ys.min() - pad, 0), min(ys.max() + pad, R), max(xs.min() - pad, 0), min(xs.max() + pad, R)
    sub = (np.clip(with_brows[y0:y1, x0:x1], 0, 1) * 255).astype(np.uint8)
    no_brows = with_brows.copy(); no_brows[y0:y1, x0:x1] = cv2.inpaint(sub, mask[y0:y1, x0:x1], 15, cv2.INPAINT_TELEA).astype(np.float32) / 255
else:
    no_brows = with_brows
brow_col = np.median(cv_[dark][lum[dark] <= np.percentile(lum[dark], 30)] / gain, 0) if dark.any() else None   # the darkest strokes, the head's own colour
save = lambda img, p: Image.fromarray((np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8)).save(p, optimize=True)
save(no_brows, KIT + 'work/tex_skin.png')                                       # brows.py: the skin under the brow
dense = dense0.copy(); dense[pts[:, 1], pts[:, 0]] = with_brows[pts[:, 1], pts[:, 0]]; save(dense, KIT + 'work/bake_dense.png')   # brows.py: the painted brow
# the head texture, cropped from the master exactly as finished_kit/textures.py does
rect = L['crop_head']; S = 1024
xa, xb_ = rect[0] * R, rect[2] * R; ya, yb = (1 - rect[3]) * R, (1 - rect[1]) * R
Mx = np.array([[(xb_ - xa) / S, 0, xa], [0, (yb - ya) / S, ya]], np.float32)
head_tex = cv2.warpAffine(no_brows, Mx, (S, S), flags=cv2.INTER_AREA | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REPLICATE)
save(head_tex, KIT + 'tex/skin_head.png')
os.makedirs(out + 'head', exist_ok=True); shutil.copy(KIT + 'tex/skin_head.png', out + 'head/skin_head.png')
info = dict(texels=int(len(pts)), head_texels=int((w >= 0.95).sum()), band_texels=int(band.sum()), gain=gain.round(3).tolist(),
            target_distance_p95_mm=float(np.percentile(np.linalg.norm(C - X, axis=1), 95) * 1e3),
            brow_texels=int(dark.sum()), brow_colour=None if brow_col is None else brow_col.round(3).tolist(),
            eye_texels_inpainted=int(in_eye.sum()), sclera_colour=None if sclera is None else sclera.round(3).tolist())
json.dump(info, open(out + 'head/headpaint.json', 'w'), indent=1)
print('head paint: %d master texels (%d head, %d in the neck band), colour gain %s, texel-to-target p95 %.2f mm; brows: %d texels, colour %s; %d eye texels kept off the lids; eye white %s' % (
    info['texels'], info['head_texels'], info['band_texels'], info['gain'], info['target_distance_p95_mm'], info['brow_texels'], info['brow_colour'], info['eye_texels_inpainted'], info['sclera_colour']))
py = os.environ.get('KIT_PYTHON', os.path.expanduser('~/dev/warrior/.venv/bin/python'))
for script in (('brows.py',) if BROWS == 'layer' else ()) + ('build_kit.py',):
    r = subprocess.run([py, script], cwd=FK, env=dict(os.environ, BROW_STROKE='off', BROW_ALPHA='soft'), capture_output=True, text=True)
    print('%s: %s' % (script, (r.stdout.strip().splitlines() or [''])[-1]))
    if r.returncode: sys.exit(r.stdout[-2000:] + r.stderr[-3000:])
for f in os.listdir(KIT + 'out'): shutil.copy(KIT + 'out/' + f, out + 'kit/' + f)
print('kit rebuilt with the head paint and brows')
