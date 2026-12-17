"""Landmarks as the fitter uses them: the fused detections (landmarks.py), made symmetric (each MediaPipe face
point fused with its mirror twin, from base/landmarks.json), YAML overrides applied, skeletal joints placed by
the base's calibrated ratios between body keypoints (base/measures.json), and the head and body frames that
every other measure is a ratio of."""
import json, os
import numpy as np
from common import base_path

MIR = np.array([-1, 1, 1.0])
# MediaPipe face mesh contours of the subject's left eye (+x), inner corner -> outer corner
EYE_UP = [362, 398, 384, 385, 386, 387, 388, 466, 263]
EYE_LO = [362, 382, 381, 380, 374, 373, 390, 249, 263]
IRIS_C, IRIS_RING = 473, [474, 475, 476, 477]
MOUTH = dict(corner=291, upper_in=13, lower_in=14, upper_out=0, lower_out=17)
# painted features: where the painted and the plain render disagree, the painted one is what the kit shows
LIPS = [61, 146, 91, 181, 84, 17, 314, 405, 321, 375, 291, 185, 40, 39, 37, 0, 267, 269, 270, 409,
        78, 95, 88, 178, 87, 14, 317, 402, 318, 324, 308, 191, 80, 81, 82, 13, 312, 311, 310, 415]
EYES_R = [133, 173, 157, 158, 159, 160, 161, 246, 33, 155, 154, 153, 145, 144, 163, 7]
PREFER_TEX = set(EYE_UP + EYE_LO + EYES_R + LIPS + list(range(468, 478)))


def pick(f, i, L):
    """One fused point per MediaPipe id: both passes together where they agree, else the preferred pass."""
    ok = lambda r: r is not None and r['inliers'] >= L['min_views'] and r['conf'] >= L['min_confidence']
    t, pl, b = f['tex'], f['plain'], f['both']
    if ok(t) and ok(pl) and np.linalg.norm(np.subtract(t['p'], pl['p'])) < L['face_outlier_mm'] * 1e-3:
        return (b if ok(b) else t), 'both', False
    pref, other = ('tex', 'plain') if i in PREFER_TEX else ('plain', 'tex')
    if ok(f[pref]): return f[pref], pref, ok(f[other])
    if ok(f[other]): return f[other], other, False
    return None, None, ok(t) and ok(pl)


def load(c, base=None):
    base = base or json.load(open(base_path('landmarks.json')))
    raw = json.load(open(c['work'] + 'landmarks.json'))
    L = c['landmarks']; mirror = {int(k): v for k, v in base['mirror'].items()}
    face = {}; picked = {}
    for k, f in raw['face'].items():
        picked[int(k)] = pick(f, int(k), L)
    for i, (r, pas, disagree) in picked.items():
        j = mirror.get(i, -1); pts, n_in, n_v = [], 0, 0
        for src, flip in ((picked[i][0], False), (picked[j][0] if j >= 0 and j != i else None, True)):
            if src is None: continue
            pts.append((np.array(src['p']) * (MIR if flip else 1), src['inliers'])); n_in += src['inliers']; n_v += src['views']
        if not pts: face[i] = dict(p=None, used=False, source='not detected', disagree=disagree); continue
        p = sum(q * w for q, w in pts) / sum(w for _, w in pts)
        if j == i: p[0] = 0.0
        face[i] = dict(p=p, conf=n_in / max(n_v, 1), inliers=n_in, used=True, source='detected (%s)' % pas, disagree=disagree,
                       agree_mm=float(np.linalg.norm(pts[0][0] - pts[-1][0]) * 1e3))
    overrides = 0
    for k, o in (c.get('landmark_overrides') or {}).items():
        if str(k).startswith('face_'):
            face[int(k[5:])] = dict(p=np.array(o['p']), conf=1.0, inliers=0, used=True, source='override: ' + o['reason']); overrides += 1
    # skeletal joints from the body keypoints, by the ratios calibrated on the male (base/measures.json)
    meas = json.load(open(base_path('measures.json'))) if os.path.exists(base_path('measures.json')) else dict(joints={})
    kp = {k: (np.array(v['p']) if v else None) for k, v in raw['joints'].items()}
    for k, o in (c.get('landmark_overrides') or {}).items():
        if str(k).startswith('kp_'): kp[k[3:]] = np.array(o['p']); overrides += 1
    joints = {}
    for name, (cj, a, b, t) in meas['joints'].items():
        if kp.get(cj) is None or kp.get(a) is None or kp.get(b) is None: continue      # a head sculpt has no body keypoints
        joints[name] = kp[cj] + limb_frame(kp[a], kp[b]) @ np.array(t) * np.linalg.norm(kp[b] - kp[a])
    for k, o in (c.get('landmark_overrides') or {}).items():
        if str(k).startswith('joint_'): joints[k[6:]] = np.array(o['p']); overrides += 1
    return dict(face=face, kp=kp, kp_raw=raw['joints'], joints=joints, frame=frames(face, joints), overrides=overrides,
                detection=raw['detection'], measures=meas, iris_paint_ratio=raw.get('iris_paint_ratio'))


def limb_frame(a, b):
    """Columns: along the limb a -> b, forward (-y) square to it, sideways."""
    ax = (b - a) / np.linalg.norm(b - a); f = np.array([0, -1.0, 0]); f = f - ax * (f @ ax); f /= np.linalg.norm(f)
    return np.stack([ax, f, np.cross(ax, f)], 1)


def frames(face, joints):
    """Head frame: origin on the midline at the eye line, unit = distance between the outer eye corners.
    Body: heights of the calibrated joints."""
    P = lambda i: face[i]['p']
    inner, outer = P(EYE_UP[0]), P(EYE_UP[-1])
    u = 2 * abs(outer[0])
    o = np.array([0.0, (inner[1] + outer[1]) / 2, (inner[2] + outer[2]) / 2])
    mouth = (P(MOUTH['upper_in']) + P(MOUTH['lower_in'])) / 2
    return dict(head_o=o, head_u=u, eye_inner=inner, eye_outer=outer, mouth=mouth, mouth_corner=P(MOUTH['corner']))


def head_pt(fr, r):
    """A point given in head units (x, y, z relative to the head origin) -> work space."""
    return fr['head_o'] + np.asarray(r, float) * fr['head_u']


def body_z(lm, a, b, t):
    """Height at ratio t from joint a to joint b."""
    return lm['joints'][a][2] + t * (lm['joints'][b][2] - lm['joints'][a][2])


def lid_curves(lm, n=41):
    """The detected lid margins (upper, lower; inner -> outer corner) in (x, z), sampled at n equal arc-length steps,
    and the number of detected points each used."""
    from scipy.interpolate import PchipInterpolator
    out = []
    for ids in (EYE_UP, EYE_LO):
        pts = np.array([lm['face'][i]['p'] for i in ids if lm['face'].get(i, {}).get('used')])
        o = np.argsort(pts[:, 0]); x = np.linspace(pts[o[0], 0], pts[o[-1], 0], 400); z = PchipInterpolator(pts[o, 0], pts[o, 2])(x)
        out.append((resample(np.stack([x, z], 1), n), len(pts)))
    return out


def resample(C, n):
    d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(C, axis=0), axis=1))]); s = np.linspace(0, d[-1], n)
    return np.stack([np.interp(s, d, C[:, 0]), np.interp(s, d, C[:, 1])], 1)
