"""Author the base-side data once, from the scaffold and the shipped male (run on the male's landmarks):
  base/landmarks.json  MediaPipe face id -> point on the base mesh (3 base vertices + barycentric weights), and
                       the left/right twin of every id (from the male's symmetric face)
  base/measures.json   every constant the male was hand-built with, as a ratio: skeletal joints along lines between
                       body keypoints, head boxes in head units (head frame, lmk.py), body heights between joints,
                       scaffold-pose sizes as fractions of height
python author_base.py [--compare human-female]   (the comparison prints the female's hand-set constants in the same ratios)"""
import json, sys
import numpy as np
import igl
from common import load_config, base_path, save_json, FK
sys.path.insert(0, FK)
import lmk

REF_H = 1.81
c = load_config('human-male'); ref = base_path('art:human-male-kit/work/')
raw = json.load(open(c['work'] + 'landmarks.json'))
# --- left/right twins: the male face is symmetric, so a point's twin is the point nearest its mirror image
L = c['landmarks']
pts = {}
for k, f in raw['face'].items():
    r, _, _ = lmk.pick(f, int(k), L)
    if r is not None: pts[int(k)] = np.array(r['p'])
ids = np.array(sorted(pts)); P = np.array([pts[i] for i in ids])
from scipy.spatial import cKDTree
d, j = cKDTree(P).query(P * lmk.MIR)
mirror = {int(i): int(ids[jj]) for i, dd, jj in zip(ids, d, j) if dd < 0.003}
mirror = {i: m for i, m in mirror.items() if mirror.get(m) == i}             # mutual pairs only
print('mirror pairs: %d ids paired (%d on the midline)' % (len(mirror), sum(1 for i, m in mirror.items() if i == m)))
base = dict(mirror=mirror)
lm = lmk.load(c, base)
# --- face ids onto the shipped male's surface fit (fit.npz, before the eye and mouth stages move the lids and lips),
# within 2.5 mm of it. Eye, iris and lip points are left to the eye and mouth stages.
fe = np.load(ref + 'fit_eyes.npz'); V, Q, keep = np.load(ref + 'fit.npz')['V'], fe['Q'], fe['face_keep']
T = np.concatenate([Q[keep][:, [0, 1, 2]], Q[keep][:, [0, 2, 3]]])
face_map = {}
use = [i for i, f in lm['face'].items() if f['used'] and i not in lmk.PREFER_TEX]
FP = np.array([lm['face'][i]['p'] for i in use])
dd, ti, cp = igl.point_mesh_squared_distance(FP, V, T)
bc = igl.barycentric_coordinates_tri(cp, V[T[ti, 0]], V[T[ti, 1]], V[T[ti, 2]])
for k, i in enumerate(use):
    if np.sqrt(dd[k]) > 0.0025: continue
    face_map[i] = dict(v=T[ti[k]].tolist(), w=np.round(bc[k], 6).tolist(), dist_mm=round(float(np.sqrt(dd[k]) * 1e3), 3))
print('face points mapped to the base: %d (median distance to the shipped fit %.2f mm)' % (len(face_map), np.median([m['dist_mm'] for m in face_map.values()])))
base['face'] = face_map
save_json(base_path('landmarks.json'), base)

# --- measures: the male's hand-set constants as ratios
sys.path.insert(0, FK)
from bodies import BODIES


def ratios(lm, B, rig=None):
    fr = lm['frame']; o, u = fr['head_o'], fr['head_u']; kp = lm['kp']
    hx = lambda x: (x - o[0]) / u; hy = lambda y: (y - o[1]) / u; hz = lambda z: (z - o[2]) / u
    out = {}
    if rig is not None:                                                     # joint = keypoint a + t (keypoint b - keypoint a)
        J = {}
        for name, (rj, a, b) in dict(shoulder=('upperarm_l', 'wrist', 'shoulder'), elbow=('lowerarm_l', 'shoulder', 'wrist'), wrist=('hand_l', 'elbow', 'wrist'),
                                     hip=('thigh_l', 'knee', 'hip'), knee=('calf_l', 'hip', 'ankle'), ankle=('foot_l', 'knee', 'ankle')).items():
            C, A, Bp = kp[name], kp[a], kp[b]; Fm = lmk.limb_frame(A, Bp)
            X = (np.array(rig[rj]) + np.array(rig[rj[:-1] + 'r']) * lmk.MIR) / 2          # left and mirrored right, as fit_pose.py used them
            t = (Fm.T @ (X - C)) / np.linalg.norm(Bp - A)
            J[name] = [name, a, b, np.round(t, 4).tolist()]
            print('  joint %-8s = its keypoint + (%+.4f, %+.4f, %+.4f) x |%s -> %s| along, forward, sideways' % (name, *t, a, b))
        out['joints'] = J
    ex, eh, ez, ezh = B['eye_window']
    out['head'] = dict(eye_window=[hx(ex), eh / u, hz(ez), ezh / u], eye_front_y=hy(-0.03),
                       mouth_z=[hz(B['mouth_z'][0]), hz(B['mouth_z'][1])], mouth_half_x=0.05 / u, mouth_front_y=hy(-0.04),
                       ear_box=[hx(B['ear_box'][0]), hz(B['ear_box'][1]), hz(B['ear_box'][2]), hy(B['ear_box'][3]), hy(B['ear_box'][4])],
                       skull_z=hz(B['skull_z']))
    if 'joints' in lm and lm['joints']:
        jz = lambda z: (z - lm['joints']['knee'][2]) / (lm['joints']['shoulder'][2] - lm['joints']['knee'][2])
        out['body'] = dict(axis=['knee', 'shoulder'], cloth_z=[jz(B['cloth_z'][0]), jz(B['cloth_z'][1])], upper_hem_z=jz(B['upper_hem_z']))
    return out


rig = json.load(open(ref + 'meshy_joints.json'))
M = ratios(lm, BODIES['human-male'], rig)
meas = dict(joints=M['joints'], ref_height=REF_H)
save_json(base_path('measures.json'), meas)
lm = lmk.load(c, base)                                                       # now with the joints
M = ratios(lm, BODIES['human-male'])
# lid margins: where the hand-read margin of the shipped male (eye_outline.json) lies relative to the detected contour,
# per arc-length step, in head units; and the iris radius against the detected one
eo = json.load(open(ref + 'eye_outline.json')); u = lm['frame']['head_u']
(cu, _), (cl, _) = lmk.lid_curves(lm)
M['head']['lid_offset_upper'] = (lmk.resample(np.array(eo['upper']) * 1e-3, len(cu)) - cu) / u
M['head']['lid_offset_lower'] = (lmk.resample(np.array(eo['lower']) * 1e-3, len(cl)) - cl) / u
ir = np.mean([np.linalg.norm(lm['face'][i]['p'][[0, 2]] - lm['face'][lmk.IRIS_C]['p'][[0, 2]]) for i in lmk.IRIS_RING])
M['head']['iris_radius_scale'] = eo['iris_radius'] * 1e-3 / ir
M['head']['iris_offset'] = (np.array(eo['iris_centre']) * 1e-3 - lm['face'][lmk.IRIS_C]['p'][[0, 2]]) / u
meas.update(head={k: np.round(v, 4).tolist() for k, v in M['head'].items()}, body={k: (np.round(v, 4).tolist() if k != 'axis' else v) for k, v in M['body'].items()})
meas['notes'] = ('joints: skeletal joint = its keypoint + |b - a| (t0 along a->b, t1 forward, t2 sideways in the limb frame), calibrated on the male rigged export. head: head units (origin on the '
                 'midline at the eye line, unit = outer eye corner distance). body: ratio from the knee to the shoulder joint height. '
                 'Pose-stage sizes are fractions of height (ref_height).')
save_json(base_path('measures.json'), meas)
print(json.dumps({k: {kk: vv for kk, vv in meas[k].items() if not kk.startswith('lid_')} for k in ('head', 'body')}, indent=None))
if '--compare' in sys.argv:
    other = sys.argv[sys.argv.index('--compare') + 1]
    co = load_config(other); lo = lmk.load(co, base)
    Mo = ratios(lo, BODIES[other])
    print('the hand-set constants of %s in the same ratios:' % other)
    for sec in ('head', 'body'):
        for k, v in Mo[sec].items():
            if k == 'axis': continue
            if k in meas[sec]: print('  %-14s male %s  %s %s' % (k, np.round(meas[sec][k], 3), other, np.round(v, 3)))
