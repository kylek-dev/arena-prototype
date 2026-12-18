"""Step 4: back-project the 2D detections onto the sculpt and fuse the views.
Face points: the camera ray's first hit on the head. Body keypoints: the middle of the first chord the ray
cuts through the limb (entry and exit), i.e. a point inside the joint. Each landmark is the mean of the views
that agree with the median within the YAML tolerance; its confidence is inliers / views that saw it.
Body keypoints are fused left and right together (|x|), so a left/right swap in a back view cannot hurt.
python landmarks.py BODY  -> work/landmarks.json"""
import json, sys
import numpy as np
import igl
from common import load_config, save_json

c = load_config(sys.argv[1]); L = c['landmarks']; H = c['height']
if '--head' in sys.argv: c['work'] = c['out'] + 'head/work/'
tg = np.load(c['work'] + 'target.npz'); TV, TF = tg['V'], tg['F']
det = json.load(open(c['work'] + 'views/detections.json')); cams = json.load(open(c['work'] + 'views/cameras.json'))
headF = TF[TV[TF].mean(1)[:, 2] > 0.80 * H]


def ray(view, px, py):
    cm = cams[view.rsplit('_', 1)[0]]; M = np.array(cm['matrix']); f = cm['f_px']
    d = M[:3, :3] @ np.array([(px - cm['w'] / 2) / f, -(py - cm['h'] / 2) / f, -1.0])
    return M[:3, 3], d / np.linalg.norm(d)


def hits(o, d, F):
    return [o + d * h[4] for h in igl.ray_mesh_intersect(o[None], d[None], TV, F)]


_vidx = {}
def view_index(view, F, cell=4.0):
    """Triangles bucketed by their projected centroid (pixel cells) for one camera; big ones kept apart."""
    key = view.rsplit('_', 1)[0]
    if key in _vidx: return _vidx[key]
    cm = cams[key]; M = np.array(cm['matrix']); f = cm['f_px']; q = (TV - M[:3, 3]) @ M[:3, :3]
    pxy = np.c_[cm['w'] / 2 + f * q[:, 0] / -q[:, 2], cm['h'] / 2 - f * q[:, 1] / -q[:, 2]]
    tp = pxy[F]; ext = (tp.max(1) - tp.min(1)).max(1); big = np.where(ext > cell)[0]
    cid = np.floor(tp.mean(1) / cell).astype(int); order = np.lexsort((cid[:, 1], cid[:, 0]))
    keys = cid[order]; ukeys, start = np.unique(keys, axis=0, return_index=True)
    buckets = {tuple(k_): order[a:b] for k_, a, b in zip(ukeys, start, list(start[1:]) + [len(order)])}
    _vidx[key] = (buckets, big, cell); return _vidx[key]


def first_hit(view, px, py, o, d, F):
    """Exact first ray hit (Moller-Trumbore) among the triangles projecting near the pixel. igl.ray_mesh_intersect
    misses most front-face hits on very dense meshes (the 1.3M-triangle head bust), so faces use this."""
    buckets, big, cell = view_index(view, F); cx, cy = int(np.floor(px / cell)), int(np.floor(py / cell))
    cand = [buckets.get((cx + i, cy + j)) for i in (-1, 0, 1) for j in (-1, 0, 1)]
    cand = np.concatenate([c_ for c_ in cand if c_ is not None] + [big]).astype(int)
    if not len(cand): return None
    T = TV[F[cand]]; e1, e2 = T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]; pv = np.cross(d, e2); det_ = (e1 * pv).sum(1)
    ok = np.abs(det_) > 1e-14; inv = np.where(ok, 1 / np.where(ok, det_, 1), 0); tv = o - T[:, 0]
    u = (tv * pv).sum(1) * inv; qv = np.cross(tv, e1); v = (qv @ d) * inv; t = (qv * e2).sum(1) * inv
    hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)
    if not hit.any(): return None
    k_ = np.where(hit)[0][np.argmin(t[hit])]; return cand[k_], t[k_]


def facing_hit(view, px, py, o, d, F):
    """The first hit if the surface there faces the camera within the YAML angle (grazing views slide)."""
    h = first_hit(view, px, py, o, d, F)
    if h is None: return None
    t = F[h[0]]; n = np.cross(TV[t[1]] - TV[t[0]], TV[t[2]] - TV[t[0]]); n /= np.linalg.norm(n)
    return o + d * h[1] if abs(n @ d) >= L['face_min_facing'] else None      # either winding (some GLBs wind inwards)


def fuse(pts, tol):
    pts = np.array(pts)
    if len(pts) == 0: return None
    m = np.median(pts, 0)
    for _ in range(3):
        ok = np.linalg.norm(pts - m, axis=1) < tol
        if not ok.any(): break
        m = pts[ok].mean(0)
    ok = np.linalg.norm(pts - m, axis=1) < tol
    return dict(p=m, views=len(pts), inliers=int(ok.sum()), conf=float(ok.mean()),
                spread_mm=float(np.linalg.norm(pts[ok] - m, axis=1).mean() * 1e3) if ok.any() else None)


# ---- face: 478 MediaPipe points, fused per render pass (painted lines and bare shape can disagree) and over both
face_pts = {i: {'tex': [], 'plain': []} for i in range(478)}
for v, d in det.items():
    if not d.get('face'): continue
    pas = v.rsplit('_', 1)[1]
    for i, (x, y) in enumerate(d['face']):
        o, dr = ray(v, x, y); h = facing_hit(v, x, y, o, dr, headF)
        if h is not None: face_pts[i][pas].append(h)
tol = L['face_outlier_mm'] * 1e-3
face = {i: dict(tex=fuse(p['tex'], tol), plain=fuse(p['plain'], tol), both=fuse(p['tex'] + p['plain'], tol)) for i, p in face_pts.items()}
# ---- body keypoints (MediaPipe pose ids), left and right fused on the left (+x) side
PAIRS = dict(shoulder=(11, 12), elbow=(13, 14), wrist=(15, 16), hip=(23, 24), knee=(25, 26), ankle=(27, 28), heel=(29, 30), toe=(31, 32))
joint_pts = {k: [] for k in PAIRS}
for v, d in det.items():
    if not d.get('pose'): continue
    for name, ids in PAIRS.items():
        for i in ids:
            x, y, vis = d['pose'][i]
            if vis < L['pose_visibility']: continue
            o, dr = ray(v, x, y); h = hits(o, dr, TF)
            if len(h) >= 2:
                p = (h[0] + h[1]) / 2; p[0] = abs(p[0]); joint_pts[name].append(p)
joints = {k: fuse(p, L['joint_outlier_mm'] * 1e-3) for k, p in joint_pts.items()}
for k, j in joints.items():
    print('  %-8s %s' % (k, 'not found' if j is None else '%s  %d/%d views, spread %.1f mm' % (j['p'].round(4), j['inliers'], j['views'], j['spread_mm'] or -1)))
for pas in ('tex', 'plain', 'both'):
    good = [i for i, f in face.items() if f[pas] and f[pas]['inliers'] >= L['min_views'] and f[pas]['conf'] >= L['min_confidence']]
    print('face, %-5s pass: %d of 478 points usable (>= %d inlier views, confidence >= %.1f); mean view spread %.2f mm'
          % (pas, len(good), L['min_views'], L['min_confidence'], np.mean([face[i][pas]['spread_mm'] for i in good])))
nf = sum(1 for d in det.values() if 'face' in d); nff = sum(1 for d in det.values() if d.get('face'))
npo = sum(1 for d in det.values() if 'pose' in d); npf = sum(1 for d in det.values() if d.get('pose'))
# ---- painted iris vs MediaPipe's iris ring, in the near-frontal textured head views: the radius where the paint
# brightens from iris to eye white (sides only; the lids cover top and bottom), as a ratio of the detector's radius
from PIL import Image
ratios = []
for v, d in det.items():
    if not v.startswith('head') or not v.endswith('_tex') or not d.get('face'): continue
    yaw, pitch = int(v.split('_y')[1].split('_')[0]), int(v.split('_p')[1].split('_')[0])       # head_y+20_p+00_tex
    if abs(yaw) > 20 or pitch != 0: continue
    Lm = np.asarray(Image.open(c['work'] + 'views/' + v + '.png').convert('RGB'), np.float32) @ np.array([0.2126, 0.7152, 0.0722]) / 255
    for cid, ring in ((473, (474, 475, 476, 477)), (468, (469, 470, 471, 472))):
        cx, cy = d['face'][cid]; r = np.mean([np.hypot(d['face'][i][0] - cx, d['face'][i][1] - cy) for i in ring])
        rs = np.linspace(0.2, 1.8, 81) * r; ang = np.radians(np.r_[np.linspace(-35, 35, 15), np.linspace(145, 215, 15)])
        xs = np.clip(np.round(cx + np.cos(ang)[:, None] * rs).astype(int), 0, Lm.shape[1] - 1); ys = np.clip(np.round(cy - np.sin(ang)[:, None] * rs).astype(int), 0, Lm.shape[0] - 1)
        prof = np.convolve(np.pad(np.median(Lm[ys, xs], 0), 2, mode='edge'), np.ones(5) / 5, 'valid'); g = np.gradient(prof); w = (rs > 0.5 * r) & (rs < 1.5 * r)
        ratios.append(rs[w][np.argmax(g[w])] / r)
iris_ratio = float(np.median(ratios)) if ratios else None
print('painted iris / detector iris radius: %s (%d eyes in near-frontal views)' % ('%.3f' % iris_ratio if ratios else 'n/a', len(ratios)))
save_json(c['work'] + 'landmarks.json', dict(face={str(i): f for i, f in face.items()}, joints=joints, iris_paint_ratio=iris_ratio,
                                             detection=dict(face_views=nf, face_found=nff, pose_views=npo, pose_found=npf)))
