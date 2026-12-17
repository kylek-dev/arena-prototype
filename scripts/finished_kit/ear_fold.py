"""The ear fold (ADR 0129): a morph target on the head that presses both ears flat against the head, which the game
sets while a head piece (a helmet, a hood) is worn, so the ears stay inside it. -> work/ear_fold.npz (delta per kit
vertex, the zone's weight)   python ear_fold.py   (KIT_BODY picks the body; its settings are BODY['ear_fold'])

Made once for every body with the shared layout: the ear zone is the gear gate's, measured on the reference (male)
head and carried to this body by vertex, and the fold is computed from this body's own shape (ears.py):
1. under the ears, a membrane: the head as it would be without ears;
2. each zone vertex's height above it; the ears are the part standing more than `rise` above it;
3. the ear pressed straight in, along one direction per side (the ear's mean outward normal): every height above
   `rise` (measured along that direction) scaled down so the highest point stands `height` above the membrane. The
   ear keeps its outline seen from the side and its relief, flat and thin (its sheets stay in order); nothing moves
   into the head, and skin at or under `rise` does not move;
   Pressing leans back: each millimetre in also moves `back` millimetres towards the back of the head, so the ear
   lies swept back rather than squashed in place;
4. blended in by the zone's smooth weight, so the head around the ear is untouched, and smoothed (`smooth` rounds)
   inside the zone to iron out creases where the rim curls."""
import numpy as np
from kitlib import *
from mh import MH
import layout
from ears import ear_heights

if not BODY.get('ear_fold'):
    print('ear fold: none for this body'); raise SystemExit
S = BODY['ear_fold']; RISE, HEIGHT, BACK, SMOOTH = S['rise'], S['height'], S['back'], S['smooth']
mh = MH(); L = layout.compute(mh); V = L['V']
e = ear_heights(V, L['Q'], L['region'], L['names']); R, w, h, n = e['R'], e['w'], e['h'], e['n']
M, HT = e['M'], e['HT']; A_, e1, e2 = M[HT[:, 0]], M[HT[:, 1]] - M[HT[:, 0]], M[HT[:, 2]] - M[HT[:, 0]]
def depth_along(o, d):
    """Signed distance from o back along d to the membrane (Moller-Trumbore against every head triangle)."""
    p_ = np.cross(-d, e2); det = (e1 * p_).sum(1); ok = np.abs(det) > 1e-14; iv = np.where(ok, 1 / np.where(ok, det, 1), 0)
    s_ = o - A_; u = (s_ * p_).sum(1) * iv; q_ = np.cross(s_, e1); v = (q_ @ -d) * iv; t = (e2 * q_).sum(1) * iv
    t = t[ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (np.abs(t) < 0.03)]
    return t[np.argmin(np.abs(t))] if len(t) else np.nan
fold = V[R].copy(); side = np.sign(V[R, 0])
for sx in (1, -1):
    on = side == sx
    # pressed straight in along one direction per side (the ear's mean outward normal), so the ear keeps its outline
    # seen from the side and its sheets (the rim's front and back) stay in order
    d = n[on & (h > RISE)].mean(0); d /= np.linalg.norm(d)
    hd = np.array([depth_along(V[i], d) for i in R[on]]); hd = np.where(np.isfinite(hd), hd, h[on])
    hmax = hd.max(); k = (HEIGHT - RISE) / max(hmax - RISE, 1e-9); s = hd > RISE
    press = d - np.array([0, BACK, 0]); press /= press @ d                    # leaning back: each mm in also goes BACK mm back
    fold_s = V[R[on]].copy(); fold_s[s] -= press * ((hd[s] - RISE) * (1 - k))[:, None]; fold[on] = fold_s
    print('%s ear: %d vertices stood up to %.1f mm off the head; pressed in along (%.2f, %.2f, %.2f) to %.1f mm (heights over %.1f mm x%.2f)'
          % ('left' if sx > 0 else 'right', s.sum(), hmax * 1e3, *d, HEIGHT * 1e3, RISE * 1e3, k))
delta = np.zeros_like(V); delta[R] = (fold - V[R]) * w[R][:, None]
# a few rounds of smoothing over the zone (the skin around it fixed) iron out small creases where the rim curls
Q = L['Q']; Eq = np.unique(np.sort(np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]]), 1), axis=0)
nb = [[] for _ in range(len(V))]
for i, j in Eq: nb[i].append(j); nb[j].append(i)
for it in range(SMOOTH):
    delta[R] = 0.5 * delta[R] + 0.5 * np.array([delta[nb[i]].mean(0) for i in R])
moved = np.linalg.norm(delta, axis=1)
print('ear fold: %d vertices in the zone, %d move; largest move %.1f mm' % (len(R), (moved > 1e-5).sum(), moved.max() * 1e3))
np.savez_compressed(KIT + 'work/ear_fold.npz', delta=delta, weight=w, rise=RISE, height=HEIGHT)
print('wrote', KIT + 'work/ear_fold.npz')
