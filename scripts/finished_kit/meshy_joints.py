"""Joint estimates for a body without a rigged low export (BODY['low'] is None): the joints fit_pose.py
uses (upperarm, lowerarm, hand, thigh, calf, foot; left side, mirrored for the right) measured on the
sculpt itself, in the same format as the rigged export's work/meshy_joints.json.

Each limb is traced as a tube: thin cross-sections perpendicular to its own local direction, stepping
from the upper arm (thigh) to the hand (foot). The wrist and the ankle are the narrowest sections just
before the hand and the foot widen; the shoulder sits on the arm's line, a fixed height above the armpit;
the elbow is a forearm's length above the wrist, the ankle a little below the narrowest section and the
knee between hip and ankle, at the male body's proportions (calibrated on its rigged export), scaled by height.
fit_pose.py then re-centres the elbow, wrist, knee and ankle on the sculpt's cross-sections.
python meshy_joints.py [OUT.json]  -> work/meshy_joints.json (+ work/meshy_joints_trace.json for review)"""
import json, sys
import numpy as np
from scipy.spatial import cKDTree
from kitlib import *

tg = np.load(KIT + 'work/target.npz'); TV, TF = tg['V'], tg['F']; ftree = cKDTree(TV[TF].mean(1))
H = BODY['height']; k = H / 1.81                          # proportions measured on the male are scaled by height
unit = lambda v: v / np.linalg.norm(v)
# calibrated on the male body, whose rigged export has joints: forearm length (elbow to wrist), the ankle joint's
# drop below the leg's narrowest section, and the knee's place between hip and ankle, |H-K| / (|H-K| + |K-A|)
FOREARM, ANKLE_DROP, KNEE_F = 0.2627, 0.028, 0.462


def section(c, d, rad):
    """Where the plane through c perpendicular to d cuts the sculpt, near c: the centroid of the cut's
    segments (by length) and the cut's mean radius. Segments farther than 1.4 mean radii from the centre
    (another part of the body) are dropped, re-centring twice."""
    f = TF[ftree.query_ball_point(c, rad + 0.01)]
    if not len(f): return None, None
    s_ = (TV[f] - c) @ d; cross = (s_.min(1) < 0) & (s_.max(1) > 0); f, s_ = f[cross], s_[cross]
    if len(f) < 8: return None, None
    seg = []
    for (a, b) in ((0, 1), (1, 2), (2, 0)):
        t = s_[:, a] / np.where(s_[:, a] == s_[:, b], 1, s_[:, a] - s_[:, b]); ok = (s_[:, a] * s_[:, b] < 0)
        seg.append(np.where(ok[:, None], TV[f[:, a]] + t[:, None] * (TV[f[:, b]] - TV[f[:, a]]), np.nan))
    seg = np.stack(seg, 1); pts = [row[~np.isnan(row[:, 0])] for row in seg]
    S = np.array([p[:2] for p in pts if len(p) >= 2]); mid = S.mean(1); ln = np.linalg.norm(S[:, 1] - S[:, 0], axis=1)
    m = c; keep = np.linalg.norm(mid - c, axis=1) < rad
    for _ in range(3):
        if ln[keep].sum() == 0: return None, None
        m = (mid[keep] * ln[keep, None]).sum(0) / ln[keep].sum()
        dist = np.linalg.norm(mid - m, axis=1); keep = dist < 1.4 * (dist[keep] * ln[keep]).sum() / ln[keep].sum()
    dist = np.linalg.norm(mid[keep] - m, axis=1); return m, (dist * ln[keep]).sum() / ln[keep].sum()


def trace(c, d, step, n, rad, side_x=0.0):
    out = []
    for _ in range(n):
        m, r = section(c, d, rad)
        if m is None or m[0] < side_x or np.linalg.norm(m - c) > 0.02: break      # past the tip, or onto another part
        out.append((m, r))
        if len(out) >= 3: d = unit(0.7 * d + 0.3 * unit(out[-1][0] - out[-3][0]))
        c = m + d * step
    return out


# ---- arm: start in the upper arm just below the armpit (the first height where the arm stands free of the torso)
L = TV[TV[:, 0] > 0.0]; armpit = None
for z in np.arange(1.45, 1.0, -0.005):
    b = np.sort(L[np.abs(L[:, 2] - z) < 0.004, 0]); g = np.where(np.diff(b) > 0.02)[0]
    if len(g): armpit = z; x0 = b[g[-1] + 1:]; break
arm0 = TV[(np.abs(TV[:, 2] - (armpit - 0.04)) < 0.004) & (TV[:, 0] > x0.min() + 0.01)]
start = arm0.mean(0); arm1 = TV[(np.abs(TV[:, 2] - (armpit - 0.10)) < 0.004) & (TV[:, 0] > x0.min() + 0.03)]
arm = trace(start, unit(arm1.mean(0) - start), 0.005, 200, 0.06, side_x=0.15)
C = np.array([m for m, r in arm]); R = np.array([r for m, r in arm])
s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(C, axis=0), axis=1))])
def narrowest(R, i0, i1):
    """The first narrowing between i0 and i1 that the limb widens again after (by 12 % within 50 mm)."""
    for i in range(i0, i1):
        if R[i] <= R[max(i - 6, 0):i + 7].min() and R[i + 1:i + 11].max() > R[i] * 1.12: return i
    raise SystemExit('no narrowing found')
iw = narrowest(R, int(len(R) * 0.3), len(R) - 11); wrist = C[iw]
up = unit(C[0] - C[min(12, len(C) - 1)])                              # the arm's line, continued upwards
shoulder = C[0] + up * ((armpit + 0.147 * k) - C[0][2]) / up[2]
elbow = C[np.argmin(np.abs(np.linalg.norm(C - wrist, axis=1) - FOREARM * k) + 1e3 * (np.arange(len(C)) > iw))]   # on the arm's own centre line
print('armpit z %.3f; arm traced over %.0f mm, %d sections; wrist at %.0f mm (radius %.1f mm)' % (armpit, s[-1] * 1e3, len(C), s[iw] * 1e3, R[iw] * 1e3))

# ---- leg: from the upper thigh down to the foot
th = TV[(np.abs(TV[:, 2] - 0.80 * k) < 0.004) & (TV[:, 0] > 0.02) & (TV[:, 0] < 0.3)]
leg = trace(th.mean(0), np.array([0, 0, -1.0]), 0.005, 200, 0.12, side_x=0.0)
C2 = np.array([m for m, r in leg]); R2 = np.array([r for m, r in leg])
sel = np.where((C2[:, 2] > 0.07 * k) & (C2[:, 2] < 0.25 * k))[0]
ia = sel[np.argmin(R2[sel])]; ankle = C2[np.argmin(np.abs(C2[:, 2] - (C2[ia][2] - ANKLE_DROP * k)))]
hip_z = 0.964 * k                                                     # the male rigged export's hip height, scaled
knee = C2[np.argmin(np.abs(C2[:, 2] - (ankle[2] + (hip_z - ankle[2]) * (1 - KNEE_F))))]
hip = np.array([C2[0][0], 0.044 * k, hip_z])                         # not used by fit_pose.py (the scaffold's hip stays)
print('leg traced to z %.3f; ankle at z %.3f (radius %.1f mm)' % (C2[-1][2], ankle[2], R2[ia] * 1e3))

J = dict(upperarm_l=shoulder, lowerarm_l=elbow, hand_l=wrist, thigh_l=hip, calf_l=knee, foot_l=ankle)
out = {}
for n, p in J.items():
    out[n] = np.round(p, 5).tolist(); out[n.replace('_l', '_r')] = np.round(p * np.array([-1, 1, 1.0]), 5).tolist()
    print('  %-11s %s' % (n, np.round(p, 4)))
dst = sys.argv[1] if len(sys.argv) > 1 else KIT + 'work/meshy_joints.json'
json.dump(out, open(dst, 'w'), indent=1)
json.dump(dict(arm=C.round(4).tolist(), arm_r=R.round(4).tolist(), leg=C2.round(4).tolist(), leg_r=R2.round(4).tolist()), open(dst.replace('.json', '_trace.json'), 'w'))
