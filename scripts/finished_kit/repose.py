"""Stage 7 for a body whose sculpt holds its arms differently from the male kit (BODY['repose']): turn the fitted
arms into the male kit's rest pose, so the kit skeleton (whose arm and hand bind orientations are the male
kit's, skeleton.py) and every clip move this body's arms and hands the way they move the male's, and gear
moves across by vertex correspondence (ADR 0129).

Runs after the bakes (paint and normals are transferred in the sculpt's own pose). Per side, with the
scaffold's skin weights:
  - upper arm: the frame of its direction and the elbow's bend plane is turned onto the male's;
  - forearm: then swung onto the male forearm's direction;
  - hand and fingers: the hand frame (wrist to middle knuckle, index to pinky knuckle) is turned onto the
    male's; the part of that turn about the forearm (palms forward -> palms in) is spread along the forearm
    from elbow to wrist, as in fit_pose.py.
Legs, torso and head are left as fitted (their directions differ from the male's by about a degree).
work/pose.npz, work/fit_eyes.npz -> work/pose_rest.npz, work/fit_rest.npz"""
import numpy as np
from scipy.spatial.transform import Rotation
from kitlib import *
from mh import MH
from rigdata import scaffold_joints

assert BODY['repose'] and REF_KIT, 'only a body with BODY["repose"] is reposed'
mh = MH(); W = mh.weights(); bn = mh.bone_names; B = {n: i for i, n in enumerate(bn)}; body = np.where(mh.body)[0]
Vpose = np.load(KIT + 'work/pose.npz')['V']; fe = dict(np.load(KIT + 'work/fit_eyes.npz'))
Vall = Vpose.copy(); Vall[body] = fe['V']                    # the fitted body, with the scaffold's helpers (joint cubes) as posed
hf, _ = scaffold_joints(mh, Vpose); hm, _ = scaffold_joints(mh, np.load(REF_KIT + 'work/pose.npz')['V'])
unit = lambda v: v / np.linalg.norm(v)
def frame(d, n): d = unit(d); n = unit(n - d * (n @ d)); return np.stack([d, n, np.cross(d, n)], 1)
def swing(a, b):
    a, b = unit(a), unit(b); v = np.cross(a, b); c = a @ b
    if np.linalg.norm(v) < 1e-12: return np.eye(3)
    K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]]); return np.eye(3) + K + K @ K / (1 + c)
def axis_rot(a, ang):
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]]); return np.eye(3) + np.sin(ang) * K + (1 - np.cos(ang)) * K @ K
def hand_frame(h, s):
    m = unit(h['middle_01_' + s] - h['hand_' + s]); r = h['index_01_' + s] - h['pinky_01_' + s]; return frame(m, r)

def repose(P):
    """The arms of P (scaffold vertices, all of them) in the male kit's rest pose."""
    out = np.zeros_like(P); moved = np.zeros(len(bn), bool)
    for s in ('l', 'r'):
        S, E, Wr = hf['upperarm_' + s], hf['lowerarm_' + s], hf['hand_' + s]
        Sm, Em, Wm = hm['upperarm_' + s], hm['lowerarm_' + s], hm['hand_' + s]
        Ru = frame(Em - Sm, np.cross(Em - Sm, Wm - Em)) @ frame(E - S, np.cross(E - S, Wr - E)).T
        Rl = swing(Ru @ (Wr - E), Wm - Em) @ Ru
        Rh = hand_frame(hm, s) @ hand_frame(hf, s).T
        E2 = S + Ru @ (E - S); W2 = E2 + Rl @ (Wr - E); ax = unit(Wm - Em); L = np.linalg.norm(Wr - E)
        q = Rotation.from_matrix(Rh @ Rl.T).as_quat(); tw = 2 * np.arctan2(q[:3] @ ax, q[3]); tw = (tw + np.pi) % (2 * np.pi) - np.pi
        if s == 'l':
            ang = lambda R: np.degrees(Rotation.from_matrix(R).magnitude())
            print('left arm: upper arm turns %.1f deg, forearm %.1f deg, hand %.1f deg (%.1f deg of it about the forearm, spread from elbow to wrist)'
                  % (ang(Ru), ang(Rl), ang(Rh), np.degrees(tw)))
        for b in bn:
            if not b.endswith('_' + s): continue
            base = b[:-2]
            if base == 'upperarm': T = lambda X: (X - S) @ Ru.T + S
            elif base == 'lowerarm':
                def T(X):
                    Y = (X - E) @ Rl.T; t = np.clip(Y @ ax / L, 0, 1) * tw
                    par = np.outer(Y @ ax, ax); perp = Y - par
                    return E2 + par + perp * np.cos(t)[:, None] + np.cross(ax, perp) * np.sin(t)[:, None]
            elif base == 'hand' or base.split('_')[0] in ('index', 'middle', 'ring', 'pinky', 'thumb'): T = lambda X: (X - Wr) @ Rh.T + W2
            else: continue
            out += W[:, [B[b]]] * T(P); moved[B[b]] = True
    out += W[:, ~moved].sum(1, keepdims=True) * P                # every other bone stays
    return out

V2 = repose(Vall)
V2 = (V2 + V2[mh.mirror] * np.array([-1, 1, 1.0])) / 2           # exactly symmetric, as fitted
Vp2 = repose(Vpose); Vp2 = (Vp2 + Vp2[mh.mirror] * np.array([-1, 1, 1.0])) / 2
h2, _ = scaffold_joints(mh, Vp2)
dirs = lambda h, a, b: unit(h[b] - h[a])
for a, b in (('upperarm_l', 'lowerarm_l'), ('lowerarm_l', 'hand_l'), ('hand_l', 'middle_01_l')):
    print('  %s -> %s: %.2f deg from the male kit (was %.1f)' % (a, b, np.degrees(np.arccos(np.clip(dirs(h2, a, b) @ dirs(hm, a, b), -1, 1))),
                                                               np.degrees(np.arccos(np.clip(dirs(hf, a, b) @ dirs(hm, a, b), -1, 1)))))
R_ = hand_frame(h2, 'l') @ hand_frame(hm, 'l').T; print('  hand frame: %.2f deg from the male kit' % np.degrees(Rotation.from_matrix(R_).magnitude()))
out = dict(fe); out['V'] = V2[body]
np.savez_compressed(KIT + 'work/fit_rest.npz', **out)
np.savez_compressed(KIT + 'work/pose_rest.npz', **{**dict(np.load(KIT + 'work/pose.npz')), 'V': Vp2})
moved = np.linalg.norm(V2[body] - fe['V'], axis=1); print('vertices moved: %d (max %.0f mm)' % ((moved > 1e-6).sum(), moved.max() * 1e3))
