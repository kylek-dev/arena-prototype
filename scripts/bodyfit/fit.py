"""Step 5: wrap the scaffold onto the sculpt, driven by the body YAML, the fused landmarks and base/measures.json.
  a. fit target: cloth mask from the sculpt's paint, the top's upper hems smoothed away (heights by joint ratios)
  b. pose the scaffold: global similarity, limbs on the calibrated joints (re-centred on the sculpt's limb
     cross-sections), hands and fingers, feet, head similarity (generalised finished_kit/fit_pose.py)
  c. biharmonic pre-deformation of the head by the face landmarks
  d. symmetric non-rigid ICP with a landmark term, stiffness schedule from the YAML; ears placed rigidly
  g. optional head target (separate head sculpt), fitted to the head region and blended over a neck band
  e. eyelids snapped to the detected lid contours, eye pieces; lips closed on the painted mouth line (of the head target, if any)
  f. loops: the trunks' waist and leg openings flattened onto planes
Writes the finished_kit work files (pose.npz, fit.npz, fit_eyes.npz, eye_parts.npz, regions.npz) so the kit stages
can build a kit GLB.   python fit.py BODY"""
import collections, json, shutil, sys, time
import numpy as np
import scipy.sparse as sp
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree
from scipy.spatial.transform import Rotation
import igl
from common import load_config, base_path, save_json, code_hash, unit, FK
sys.path.insert(0, FK)
from kitlib import vertex_normals, quads_to_tris, bilinear       # noqa: E402
from mh import MH                                                # noqa: E402
from eyelib import eye_loops                                     # noqa: E402
import lmk                                                       # noqa: E402

T0 = time.time()
c = load_config(sys.argv[1]); W_ = c['work']; H = c['height']; REF = base_path(c['base']['reference'])
meas = json.load(open(base_path('measures.json'))); k = H / meas['ref_height']
lm = lmk.load(c); fr = lm['frame']; o_h, u_h = fr['head_o'], fr['head_u']
hp = lambda x=0.0, y=0.0, z=0.0: o_h + np.array([x, y, z]) * u_h            # head units -> work space
log = {}
def say(*a):
    print(*a, flush=True)

# ================= a. fit target
tg = dict(np.load(W_ + 'target.npz')); TV, TF = tg['V'], tg['F']
from PIL import Image
img = np.asarray(Image.open(W_ + 'basecolor.png').convert('RGB'), np.float32) / 255
col = bilinear(img, tg['uv'].astype(np.float64)); inv = tg['inv']
lum = col @ np.array([0.2126, 0.7152, 0.0722]); sat = col.max(1) - col.min(1)
acc = np.bincount(inv, ((lum < 0.42) & (sat < 0.16)).astype(float), len(TV)); cnt = np.bincount(inv, minlength=len(TV))
cloth = acc / np.maximum(cnt, 1) > 0.5
zk, zs = lm['joints']['knee'][2], lm['joints']['shoulder'][2]; jz = lambda t: zk + t * (zs - zk)
cz0, cz1 = jz(meas['body']['cloth_z'][0]), jz(meas['body']['cloth_z'][1]); hem_z = jz(meas['body']['upper_hem_z'])
from scipy.sparse.csgraph import connected_components
n = len(TV); E = np.concatenate([TF[:, [0, 1]], TF[:, [1, 2]], TF[:, [2, 0]]])
A = sp.coo_matrix((np.ones(len(E)), (E[:, 0], E[:, 1])), shape=(n, n)).tocsr(); A = ((A + A.T) > 0).astype(float)
cloth &= (TV[:, 2] > cz0) & (TV[:, 2] < cz1)
for _ in range(2): cloth = (A @ cloth.astype(float)) / np.maximum(A.sum(1).A1, 1) > 0.5
nc, lab = connected_components(A[cloth][:, cloth], directed=False); cc = np.bincount(lab)
keepc = np.zeros(n, bool); keepc[np.where(cloth)[0][cc[lab] > 800]] = True; cloth = keepc
nb = A @ cloth.astype(float); deg = A.sum(1).A1
upper = ((cloth & (nb < deg)) | (~cloth & (nb > 0))) & (TV[:, 2] > hem_z)
d_, _ = cKDTree(TV[upper]).query(TV); band = d_ < 0.016 * k
Lp = sp.diags(1 / np.maximum(deg, 1)) @ A; P_ = TV.copy(); w_ = np.clip((0.016 * k - d_) / (0.006 * k), 0, 1)[:, None]
for _ in range(120): P_ = P_ + w_ * 0.6 * (Lp @ P_ - P_)
TVc = P_
say('a. target: cloth band z %.3f-%.3f, upper hems above z %.3f; %d hem verts, smoothed max %.2f mm' % (cz0, cz1, hem_z, upper.sum(), np.linalg.norm(TVc - TV, axis=1).max() * 1e3))
log['target'] = dict(cloth_z=[cz0, cz1], upper_hem_z=hem_z)
np.savez_compressed(W_ + 'target_clean.npz', V=TVc, F=TF, cloth=cloth, band=band, V_raw=TV)

# ================= b. pose the scaffold (finished_kit/fit_pose.py with the constants replaced)
mh = MH(base_path(c['base']['scaffold'])); Wt = mh.weights(); bn = mh.bone_names; B = {nm: i for i, nm in enumerate(bn)}
TN = vertex_normals(TV, TF); tree = cKDTree(TV)
J = lm['joints']
def frame(d, nn):
    d = unit(d); nn = unit(nn - d * (nn @ d)); return np.stack([d, nn, np.cross(d, nn)], 1)
def swing(a, b):
    a, b = unit(a), unit(b); v = np.cross(a, b); cc_ = a @ b
    if np.linalg.norm(v) < 1e-9: return np.eye(3)
    K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]]); return np.eye(3) + K + K @ K / (1 + cc_)
core = [B[x] for x in ('pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck_01', 'head', 'thigh_l', 'thigh_r', 'calf_l', 'calf_r')]
core_v = np.where(mh.body & (Wt[:, core].sum(1) > 0.9))[0]
s = H / mh.V[mh.body, 2].max(); t = np.zeros(3); Qt = quads_to_tris(mh.Qbody)
for it in range(30):
    P = mh.V[core_v] * s + t; _, j = tree.query(P); C = TV[j]; N = vertex_normals(mh.V * s + t, Qt)[core_v]
    ok = ((TN[j] * N).sum(1) > 0.5) & (np.linalg.norm(C - P, axis=1) < 0.06 * k)
    X = mh.V[core_v][ok]; Y = C[ok]; xm, ym = X.mean(0), Y.mean(0)
    s = ((X - xm) * (Y - ym)).sum() / ((X - xm) ** 2).sum(); t = ym - s * xm; t[0] = 0
G = lambda p: np.asarray(p) * s + t
V0 = G(mh.V); H0 = {nm: G(mh.head[nm]) for nm in bn}; T0_ = {nm: G(mh.tail[nm]) for nm in bn}
def section_centre(Jp, d, side, radius=0.11, half=0.012):
    d = unit(d); idx = np.array(tree.query_ball_point(Jp, radius * k)); P = TV[idx]
    P = P[(np.abs((P - Jp) @ d) < half * k) & (P[:, 0] * side > 0.02 * k)]
    return P.mean(0) if len(P) > 20 else Jp
def src_section(Jp, d, vmask, half=0.012):
    d = unit(d); P = V0[vmask]; P = P[np.abs((P - Jp) @ d) < half * k]
    return P.mean(0) if len(P) > 8 else Jp
T = {nm: (np.eye(3), np.zeros(3)) for nm in bn}
def setT(nm, A_, sp_, dp_): T[nm] = (A_, dp_ - A_ @ sp_)
def descend(nm, A_, sp_, dp_):
    setT(nm, A_, sp_, dp_)
    for ch in bn:
        if mh.parent[ch] == nm: descend(ch, A_, sp_, dp_)
for side, sx in (('l', 1), ('r', -1)):
    mir = np.array([sx, 1, 1.0])
    S = H0['upperarm_' + side]; E0 = H0['lowerarm_' + side]; Wr0 = H0['hand_' + side]
    arm_mask = mh.body & (Wt[:, [B[b] for b in bn if b.endswith('_' + side) and not b.startswith(('thigh', 'calf', 'foot', 'ball', 'clavicle'))]].sum(1) > 0.5)
    E0c = src_section(E0, E0 - S, arm_mask); W0c = src_section(Wr0, Wr0 - E0, arm_mask)
    Et = J['elbow'] * mir; Wtt = J['wrist'] * mir; St = J['shoulder'] * mir
    for _ in range(3): Et = section_centre(Et, Et - St, sx); Wtt = section_centre(Wtt, Wtt - Et, sx)
    ns = np.cross(E0c - S, W0c - E0c); nt = np.cross(Et - S, Wtt - Et)
    Ru = frame(Et - S, nt) @ frame(E0c - S, ns).T; su = np.linalg.norm(Et - S) / np.linalg.norm(E0c - S); du = unit(E0c - S)
    setT('upperarm_' + side, Ru @ (np.eye(3) + (su - 1) * np.outer(du, du)), S, S)
    Rl = frame(Wtt - Et, nt) @ frame(W0c - E0c, ns).T; sl = np.linalg.norm(Wtt - Et) / np.linalg.norm(W0c - E0c); dl = unit(W0c - E0c)
    setT('lowerarm_' + side, Rl @ (np.eye(3) + (sl - 1) * np.outer(dl, dl)), E0c, Et)
    descend('hand_' + side, Rl, W0c, Wtt)
    Hh = H0['thigh_' + side]; Kn0 = H0['calf_' + side]; An0 = H0['foot_' + side]
    leg_mask = mh.body & (Wt[:, [B[b + '_' + side] for b in ('thigh', 'calf', 'foot', 'ball')]].sum(1) > 0.5)
    Kn0c = src_section(Kn0, Kn0 - Hh, leg_mask); An0c = src_section(An0, An0 - Kn0, leg_mask)
    Knt = J['knee'] * mir; Ant = J['ankle'] * mir
    for _ in range(3): Knt = section_centre(Knt, Knt - Hh, sx, radius=0.13); Ant = section_centre(Ant, Ant - Knt, sx, radius=0.09)
    Rt_ = swing(Kn0c - Hh, Knt - Hh); st = np.linalg.norm(Knt - Hh) / np.linalg.norm(Kn0c - Hh); dt = unit(Kn0c - Hh)
    setT('thigh_' + side, Rt_ @ (np.eye(3) + (st - 1) * np.outer(dt, dt)), Hh, Hh)
    Rc = swing(Rt_ @ (An0c - Kn0c), Ant - Knt) @ Rt_; sc_ = np.linalg.norm(Ant - Knt) / np.linalg.norm(An0c - Kn0c); dc = unit(An0c - Kn0c)
    setT('calf_' + side, Rc @ (np.eye(3) + (sc_ - 1) * np.outer(dc, dc)), Kn0c, Knt)
    descend('foot_' + side, np.eye(3), An0c, Ant)
    if side == 'l':
        WRIST_T, ELBOW_T = Wtt.copy(), Et.copy()
        log['joints'] = dict(elbow=Et, wrist=Wtt, knee=Knt, ankle=Ant, upperarm_scale=su, forearm_scale=sl, thigh_scale=st, calf_scale=sc_)
def hand_frame(main, normal):
    m = unit(main); nn = unit(normal - m * (normal @ m)); return np.stack([m, np.cross(nn, m), nn], 1)
Wr0 = H0['hand_l']; m_s = H0['middle_01_l'] - Wr0; r_s = H0['index_01_l'] - H0['pinky_01_l']
n_s = np.cross(m_s, r_s); n_s = n_s if n_s[2] < 0 else -n_s; Fs = hand_frame(m_s, n_s)
Wtt = WRIST_T; fore = unit(WRIST_T - ELBOW_T)
tp = TV[(TV[:, 0] > 0.2 * k) & ((TV - Wtt) @ fore > 0.012 * k) & (np.linalg.norm(TV - Wtt, axis=1) < 0.27 * k)]
cH = tp.mean(0); _, _, vt = np.linalg.svd(tp - cH, full_matrices=False)
palms = c['pose']['palms']
if palms == 'auto': palms = 'in' if abs(vt[2][0]) > abs(vt[2][1]) else 'forward'      # the palm normal points sideways or forwards
n_t = (vt[2] if vt[2][0] < 0 else -vt[2]) if palms == 'in' else (vt[2] if vt[2][1] < 0 else -vt[2])
m_t = unit(cH - Wtt); Ft = hand_frame(m_t, n_t); Rh = Ft @ Fs.T
say('b. palms face %s (palm normal %s, %s)' % (palms, vt[2].round(2), 'YAML' if c['pose']['palms'] != 'auto' else 'measured'))
hand_bones = [b for b in bn if b.endswith('_l') and b.split('_')[0] in ('hand', 'index', 'middle', 'ring', 'pinky', 'thumb')]
hv = np.where(mh.body & (Wt[:, [B[b] for b in hand_bones]].sum(1) > 0.6))[0]
hs = ((tp - Wtt) @ Ft[:, 0]).max() / ((V0[hv] - Wr0) @ Fs[:, 0]).max()
Rl_ = Rh @ np.linalg.inv(frame(WRIST_T - ELBOW_T, np.cross(ELBOW_T - H0['upperarm_l'], WRIST_T - ELBOW_T)) @ frame(H0['hand_l'] - H0['lowerarm_l'], np.cross(H0['lowerarm_l'] - H0['upperarm_l'], H0['hand_l'] - H0['lowerarm_l'])).T)
q = Rotation.from_matrix(Rl_).as_quat(); TWIST = 2 * np.arctan2(q[:3] @ fore, q[3]); TWIST = (TWIST + np.pi) % (2 * np.pi) - np.pi
for side, sx in (('l', 1), ('r', -1)):
    Mx = np.diag([sx, 1, 1.0]); A2 = Mx @ (Rh * hs) @ Mx
    for b in [h[:-2] + '_' + side for h in hand_bones]: T[b] = (A2, WRIST_T * np.array([sx, 1, 1.0]) - A2 @ (Wr0 * np.array([sx, 1, 1.0])))
# fingers: the sculpt's fingers separate into pieces beyond the webbing; aim the scaffold's finger chains at them
hand_idx = np.where((TV[:, 0] > 0.2 * k) & ((TV - Wtt) @ fore > 0.0) & (np.linalg.norm(TV - Wtt, axis=1) < 0.27 * k))[0]
hloc = -np.ones(len(TV), int); hloc[hand_idx] = np.arange(len(hand_idx)); HP = TV[hand_idx]
hf = TF[(hloc[TF] >= 0).all(1)]; he = hloc[np.concatenate([hf[:, [0, 1]], hf[:, [1, 2]], hf[:, [2, 0]]])]
S_ = (HP - Wtt) @ Ft[:, 0]; R_ = (HP - Wtt) @ Ft[:, 1]
def pieces(mask, min_n=60):
    idx = np.where(mask)[0]; l_ = -np.ones(len(HP), int); l_[idx] = np.arange(len(idx)); e = l_[he]; e = e[(e >= 0).all(1)]
    ncc, lb = connected_components(sp.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), shape=(len(idx), len(idx))), directed=False)
    return [idx[lb == q_] for q_ in range(ncc) if (lb == q_).sum() >= min_n]
thumb = None
for c_ in np.arange(0.16, 0.02, -0.004) * k:
    ps = pieces(S_ > c_, 40); big = max(ps, key=len) if ps else []
    sd = [p for p in ps if p is not big and S_[p].max() < S_.max() - 0.03 * k]
    if sd: thumb = max(sd, key=len)
    elif thumb is not None and len(ps) == 1: break
assert thumb is not None, 'could not separate the thumb on the sculpt hand'
not_thumb = np.ones(len(HP), bool); not_thumb[thumb] = False; fallback = None
for s_cut in np.arange(0.105, 0.175, 0.004) * k:
    fingers = pieces((S_ > s_cut) & not_thumb)
    if len(fingers) >= 3: break
    if len(fingers) == 2 and fallback is None: fallback = (s_cut, fingers)
if len(fingers) < 3 and fallback is not None:
    s_cut, fingers = fallback; cf = fingers.pop(int(np.argmax([len(f) for f in fingers]))); r = R_[cf]; cen = np.quantile(r, [1 / 6, 1 / 2, 5 / 6])
    for _ in range(30): lb = np.argmin(np.abs(r[:, None] - cen[None]), 1); cen = np.array([r[lb == i].mean() for i in range(3)])
    fingers += [cf[lb == i] for i in range(3)]
assert len(fingers) in (3, 4), 'could not separate the fingers (%d pieces)' % len(fingers)
while len(fingers) < 4:
    bi = max(range(len(fingers)), key=lambda i: len(fingers[i])); cf = fingers.pop(bi); r = R_[cf]; lo_, hi_ = r.min(), r.max()
    for _ in range(20): mid = (lo_ + hi_) / 2; lo_, hi_ = r[r < mid].mean(), r[r >= mid].mean()
    fingers += [cf[r < (lo_ + hi_) / 2], cf[r >= (lo_ + hi_) / 2]]
fingers.sort(key=lambda cf: -R_[cf].mean())
def digit(cf):
    P = HP[cf]; cen = P.mean(0); _, _, vt_ = np.linalg.svd(P - cen, full_matrices=False); d = vt_[0] if vt_[0] @ Ft[:, 0] > 0 else -vt_[0]
    tt = (P - cen) @ d; return d, P[tt > tt.max() - 0.004 * k].mean(0) + d * 0.001 * k
tgt_digits = dict(zip(('index', 'middle', 'ring', 'pinky'), map(digit, fingers))); tgt_digits['thumb'] = digit(thumb)
A_h, b_h = T['hand_l']
for name, (d_t, tip_t) in tgt_digits.items():
    B0 = A_h @ H0[name + '_01_l'] + b_h; Tn = A_h @ T0_[name + '_03_l'] + b_h; Ln = np.linalg.norm(Tn - B0)
    Rf = swing(Tn - B0, d_t); Bn = tip_t - d_t * Ln
    for side, sx in (('l', 1), ('r', -1)):
        Mx = np.diag([sx, 1, 1.0]); A2 = Mx @ (Rf @ A_h) @ Mx; t2 = Mx @ (Rf @ (b_h - B0) + Bn)
        for kk in ('_01_', '_02_', '_03_'): T[name + kk + side] = (A2, t2)
fv = np.where(mh.body & (Wt[:, [B['foot_l'], B['ball_l']]].sum(1) > 0.6))[0]
tf = TV[(TV[:, 0] > 0.02 * k) & (TV[:, 2] < 0.10 * k)]
fs = (tf[:, 1].max() - tf[:, 1].min()) / (V0[fv, 1].max() - V0[fv, 1].min())
src_anchor = np.array([V0[fv, 0].mean(), V0[fv, 1].max(), V0[fv, 2].min()]); dst_anchor = np.array([tf[:, 0].mean(), tf[:, 1].max(), 0.0])
for side, sx in (('l', 1), ('r', -1)):
    mir = np.array([sx, 1, 1.0])
    for b in ('foot_' + side, 'ball_' + side): T[b] = (np.eye(3) * fs, dst_anchor * mir - fs * src_anchor * mir)
hd = np.where(mh.body & (Wt[:, B['head']] > 0.8))[0]; sh, th = 1.0, np.zeros(3)
for it in range(60):
    P = V0[hd] * sh + th; _, j = tree.query(P); C = TV[j]; Nn = vertex_normals(V0 * sh + th, Qt)[hd]
    dist = np.linalg.norm(C - P, axis=1); ok = ((TN[j] * Nn).sum(1) > 0.6) & (dist < max(0.012 * k, np.percentile(dist, 80)))
    X = V0[hd][ok]; Y = C[ok]; xm, ym = X.mean(0), Y.mean(0)
    sh = ((X - xm) * (Y - ym)).sum() / ((X - xm) ** 2).sum(); th = ym - sh * xm; th[0] = 0
T['head'] = (np.eye(3) * sh, th)
def lbs(V):
    out = np.zeros_like(V)
    for nm in bn:
        A_, b_ = T[nm]; P = V @ A_.T + b_
        if nm.startswith('lowerarm_'):
            sx = 1 if nm.endswith('_l') else -1; mir = np.array([sx, 1, 1.0]); Ee, ax = ELBOW_T * mir, fore * mir; Ln = np.linalg.norm(WRIST_T - ELBOW_T)
            tt = np.clip((P - Ee) @ ax / Ln, 0, 1) * TWIST * sx; rel = P - Ee; par = np.outer(rel @ ax, ax); perp = rel - par
            P = Ee + par + perp * np.cos(tt)[:, None] + np.cross(ax, perp) * np.sin(tt)[:, None]
        out += Wt[:, [B[nm]]] * P
    return out
Vpose = lbs(V0); Vpose = (Vpose + Vpose[mh.mirror] * np.array([-1, 1, 1.0])) / 2
np.savez_compressed(W_ + 'pose.npz', V=Vpose, Q=mh.Qbody, global_scale=s, head_scale=sh)
say('b. posed: global scale %.4f, head scale %.3f, hand scale %.3f, forearm twist %.1f deg, foot scale %.3f (%.0fs)' % (s, sh, hs, np.degrees(TWIST), fs, time.time() - T0))
log['pose'] = dict(global_scale=s, head_scale=sh, hand_scale=hs, twist_deg=np.degrees(TWIST), foot_scale=fs, palms=palms)

# ================= c. biharmonic pre-deformation of the head by the face landmarks
body = np.where(mh.body)[0]; nb_ = len(body); loc = -np.ones(len(mh.V), int); loc[body] = np.arange(nb_)
Q = loc[mh.Qbody]; Ftri = quads_to_tris(Q); Vb = Vpose[body].copy(); mirror = loc[mh.mirror[body]]; MIR = np.array([-1, 1, 1.0])
base = json.load(open(base_path('landmarks.json')))
lm_ids = [i for i in map(int, base['face']) if lm['face'].get(i, {}).get('used')]
lv = np.array([base['face'][str(i)]['v'] for i in lm_ids]); lw = np.array([base['face'][str(i)]['w'] for i in lm_ids])
lp = np.array([lm['face'][i]['p'] for i in lm_ids])
Lsel = sp.csr_matrix((lw.ravel(), (np.repeat(np.arange(len(lm_ids)), 3), lv.ravel())), shape=(len(lm_ids), nb_))
head_w = Wt[body, B['head']] + Wt[body, B['neck_01']]
free = np.where(head_w > 0.5)[0]; fixed = np.where(head_w <= 0.5)[0]
Lc = -igl.cotmatrix(Vb, Ftri); Mm = igl.massmatrix(Vb, Ftri, igl.MASSMATRIX_TYPE_VORONOI)
Qb = (Lc.T @ sp.diags(1 / np.maximum(Mm.diagonal(), 1e-12)) @ Lc).tocsr()
wpd = c['solver']['predeform']['weight']
res0 = lp - Lsel @ Vb
Af = (Qb[free][:, free] + wpd * Lsel[:, free].T @ Lsel[:, free] + 1e-6 * sp.eye(len(free))).tocsc()   # tiny ridge: unreferenced vertices
D = np.zeros_like(Vb); D[free] = splu(Af).solve(wpd * Lsel[:, free].T @ res0)
D = (D + D[mirror] * MIR) / 2
Vb = Vb + D
say('c. pre-deformation: %d face landmarks; residual %.2f -> %.2f mm (median), largest move %.1f mm' % (
    len(lm_ids), np.median(np.linalg.norm(res0, axis=1)) * 1e3, np.median(np.linalg.norm(lp - Lsel @ Vb, axis=1)) * 1e3, np.linalg.norm(D, axis=1).max() * 1e3))
log['predeform'] = dict(landmarks=len(lm_ids), residual_before_mm=np.median(np.linalg.norm(res0, axis=1)) * 1e3)

# ================= d. non-rigid ICP (finished_kit/fit_nicp.py) with a landmark term
TFN = np.cross(TVc[TF[:, 1]] - TVc[TF[:, 0]], TVc[TF[:, 2]] - TVc[TF[:, 0]]); TFN /= np.linalg.norm(TFN, axis=1, keepdims=True)
nbr = collections.defaultdict(set)
for qq in Q:
    for kk in range(4): nbr[qq[kk]].add(qq[(kk + 1) % 4]); nbr[qq[(kk + 1) % 4]].add(qq[kk])
ear = mh.mask('ears')[body] & (Vb[:, 0] > 0); ear_i = np.where(ear)[0]
N0 = vertex_normals(Vb, Ftri); Vall = Vpose.copy(); Vall[body] = Vb
occ_src = np.where(mh.body | mh.mask('helper-l-eye') | mh.mask('helper-r-eye') | mh.mask('helper-upper-teeth') | mh.mask('helper-lower-teeth') | mh.mask('helper-tongue'))[0]
tree_all = cKDTree(Vall[occ_src]); interior = np.zeros(nb_, bool)
for i in np.where(Wt[body, B['head']] > 0.5)[0]:
    p, nn = Vb[i], N0[i]; js = tree_all.query_ball_point(p + nn * 0.012 * k, 0.014 * k)
    if not js: continue
    r = Vall[occ_src[js]] - p; along = r @ nn; lat = np.linalg.norm(r - np.outer(along, nn), axis=1)
    interior[i] = np.any((along > 0.0025 * k) & (lat < 0.0045 * k))
interior |= interior[mirror]
no_data = interior.copy(); no_data[ear_i] = True; no_data[mirror[ear_i]] = True
Eg = np.unique(np.sort(np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]]), axis=1), axis=0); ne = len(Eg)
rows = np.repeat(np.arange(ne * 4), 2); k4 = np.tile(np.arange(4), ne)
cols = np.stack([Eg[:, 0].repeat(4) * 4 + k4, Eg[:, 1].repeat(4) * 4 + k4], 1).reshape(-1)
vals = np.tile(np.array([1, 1, 1, 1.0]), ne).repeat(2) * np.tile([-1.0, 1.0], ne * 4)
MG = sp.csr_matrix((vals, (rows, cols)), shape=(ne * 4, nb_ * 4)); MGtMG = (MG.T @ MG).tocsc()
def hom(Vx):
    return sp.csr_matrix((np.concatenate([Vx, np.ones((len(Vx), 1))], 1).reshape(-1), (np.arange(len(Vx)).repeat(4), np.arange(len(Vx) * 4))), shape=(len(Vx), len(Vx) * 4))
Dm = hom(Vb); DL = Lsel @ Dm                                       # landmark rows: barycentric mix of the vertex rows
def correspond(P, max_dist, cos_min, mask=None):
    Nv = vertex_normals(P, Ftri); d2, fi, Cp = igl.point_mesh_squared_distance(P, TVc, TF)
    w = ((TFN[fi] * Nv).sum(1) > cos_min) & (np.sqrt(d2) < max_dist) & ~no_data
    if mask is not None: w &= mask
    return (Cp + Cp[mirror] * MIR) / 2, (w & w[mirror]).astype(float), np.sqrt(d2)
def nicp(P0, Xs, schedule, inner, target_lp, data_mask=None, anchor=None, DL_=None, Lsel_=None, Dm_=None):
    X = Xs; P = P0.copy(); DL_ = DL if DL_ is None else DL_; Lsel_ = Lsel if Lsel_ is None else Lsel_; Dm = globals()['Dm'] if Dm_ is None else Dm_
    for alpha, md, cmin, wl in schedule:
        for _ in range(inner):
            U, w, dist = correspond(P, md * H, cmin, data_mask)
            Wd = sp.diags(w); Ahs = alpha ** 2 * MGtMG + Dm.T @ (Wd @ Wd) @ Dm; rhs = Dm.T @ ((w ** 2)[:, None] * U)
            if wl > 0 and len(target_lp): Ahs = Ahs + wl ** 2 * DL_.T @ DL_; rhs = rhs + wl ** 2 * DL_.T @ target_lp
            if anchor is not None:                                    # vertices held where they are (head pass)
                Wa = sp.diags(anchor); Ahs = Ahs + Dm.T @ (Wa @ Wa) @ Dm; rhs = rhs + Dm.T @ ((anchor ** 2)[:, None] * P0)
            Xn = splu(Ahs.tocsc()).solve(rhs); Pn = Dm @ Xn; step = np.linalg.norm(Pn - P, axis=1).max(); X, P = Xn, Pn
            if step < 2e-4: break
        say('   alpha %5.1f  used %5d/%d  median %.2f mm  p95 %.2f mm  landmarks median %.2f mm  (%.0fs)' % (
            alpha, int(w.sum()), nb_, np.median(dist[w > 0]) * 1e3, np.percentile(dist[w > 0], 95) * 1e3,
            np.median(np.linalg.norm(Lsel_ @ P - target_lp, axis=1)) * 1e3 if len(target_lp) else 0, time.time() - T0))
    return (P + P[mirror] * MIR) / 2, X
X0 = np.tile(np.concatenate([np.eye(3), np.zeros((1, 3))]), (nb_, 1))
P, X = nicp(Vb, X0, c['solver']['nicp'], c['solver']['nicp_inner'], lp)
# ears: one scaled rigid piece on the sculpt's ear (box in head units, base/measures.json)
def umeyama(Xa, Ya):
    xm, ym = Xa.mean(0), Ya.mean(0); Xc, Yc = Xa - xm, Ya - ym; U_, S__, Vt_ = np.linalg.svd(Yc.T @ Xc / len(Xa))
    dd = np.sign(np.linalg.det(U_ @ Vt_)); R = U_ @ np.diag([1, 1, dd]) @ Vt_; sc2 = (S__ * [1, 1, dd]).sum() / (Xc ** 2).sum() * len(Xa)
    return sc2, R, ym - sc2 * R @ xm
def place_ears(P, TVx, TFx):
    """The scaffold's ear as one scaled rigid piece on the sculpt's ear (box in head units), feathered over four rings."""
    eb = meas['head']['ear_box']; ex = hp(x=eb[0])[0]; ez0, ez1 = hp(z=eb[1])[2], hp(z=eb[2])[2]; ey0, ey1 = hp(y=eb[3])[1], hp(y=eb[4])[1]
    skull_z = hp(z=meas['head']['skull_z'])[2]
    box = TVx[np.unique(TFx)]; box = box[(box[:, 0] > ex) & (box[:, 2] > ez0) & (box[:, 2] < ez1) & (box[:, 1] > ey0) & (box[:, 1] < ey1)]
    skull = Ftri[~ear[Ftri].any(1) & (P[Ftri][:, :, 0].min(1) > 0.03 * k) & (P[Ftri][:, :, 2].min(1) > skull_z)]
    dsk = np.sqrt(igl.point_mesh_squared_distance(box, P, skull)[0]); TE = box[dsk > 0.003 * k]
    E0 = P[ear_i].copy(); sE, RE, tE = 1.0, np.eye(3), np.zeros(3); te_tree = cKDTree(TE)
    for it in range(60):
        cur = sE * E0 @ RE.T + tE; _, j = te_tree.query(cur); _, kk = cKDTree(cur).query(TE)
        sE, RE, tE = umeyama(np.concatenate([E0, E0[kk]]), np.concatenate([TE[j], TE]))
    we = ear.astype(float); front = set(ear_i.tolist()); feather = []
    for ring_w in (0.8, 0.6, 0.4, 0.2):
        nxt = {u for v in front for u in nbr[v] if we[u] == 0}
        for u in nxt: we[u] = ring_w
        feather += list(nxt); front = nxt
    sel = np.where(we > 0)[0]; sel = sel[P[sel, 0] > 0]; p_ = P[sel]; P = P.copy()
    P[sel] = p_ + we[sel, None] * (sE * p_ @ RE.T + tE - p_)
    fz = np.array([v for v in feather if P[v, 0] > 0]); P[fz] = igl.point_mesh_squared_distance(P[fz], TVx, TFx)[2]
    P[mirror[sel]] = P[sel] * MIR
    say('   ears: box x > %.3f, z %.3f-%.3f, y %.3f-%.3f: %d sculpt points, scale %.2f' % (ex, ez0, ez1, ey0, ey1, len(TE), sE))
    return P
P = place_ears(P, TVc, TF)
helpers = np.where(~mh.body)[0]; _, j = cKDTree(Vb).query(Vpose[helpers])
Xr = X.reshape(nb_, 4, 3); out = Vpose.copy(); out[body] = P
out[helpers] = np.einsum('ij,ijk->ik', np.concatenate([Vpose[helpers], np.ones((len(helpers), 1))], 1), Xr[j])
d2, _, _ = igl.point_mesh_squared_distance(P, TVc, TF); dfit = np.sqrt(d2) * 1e3
np.savez_compressed(W_ + 'fit.npz', V=P, Q=Q, Vall=out, interior=interior, dist=dfit)
say('d. fit: median %.2f p90 %.2f p99 %.2f max %.1f mm (%.0fs)' % (np.median(dfit), np.percentile(dfit, 90), np.percentile(dfit, 99), dfit.max(), time.time() - T0))


ref_fe = np.load(REF + 'fit_eyes.npz'); face_keep_base = ref_fe['face_keep']
# ================= g. head target (optional): the head region fitted to a separate head sculpt, blended over the neck band;
# the eye and mouth stages then read the head target's shape, landmarks and paint
rg = np.load(REF + 'regions.npz'); hook = dict(target=c.get('head_target'))
if c.get('head_target'):
    import headhook
    HT = headhook.target(c, lm, dict(V=TVc, F=TF, img=img, corner_uv=tg['corner_uv']))
    wb = headhook.weights(Q[face_keep_base], rg['region'], [str(x) for x in rg['names']], rg['loop_neck_base'], nb_)
    hids = [i for i in lm_ids if HT['lm']['face'].get(i, {}).get('used')]
    hsel = sp.csr_matrix((np.array([base['face'][str(i)]['w'] for i in hids]).ravel(), (np.repeat(np.arange(len(hids)), 3), np.array([base['face'][str(i)]['v'] for i in hids]).ravel())), shape=(len(hids), nb_))
    hlp = np.array([HT['lm']['face'][i]['p'] for i in hids]).reshape(-1, 3)
    body_tgt = (TV, TVc, TF, TFN)
    # The head pass runs twice from the body fit, onto the body sculpt and onto the head target, and the head region takes
    # the difference: the solver's own further settling cancels, so an identical target changes nothing.
    Dh = hom(P); bsel = Lsel; blp = lp
    def head_pass(sel_, lp_):
        Ph_, _ = nicp(P, None, c['head_hook']['nicp'], c['solver']['nicp_inner'], lp_, data_mask=wb > 0, anchor=np.where(wb > 0, 0.0, 10.0), DL_=sel_ @ Dh, Lsel_=sel_, Dm_=Dh)
        return place_ears(Ph_, TVc, TF)
    Pb = head_pass(bsel, blp)
    TV = TVc = HT['V']; TF = HT['F']
    TFN = np.cross(TVc[TF[:, 1]] - TVc[TF[:, 0]], TVc[TF[:, 2]] - TVc[TF[:, 0]]); TFN /= np.maximum(np.linalg.norm(TFN, axis=1, keepdims=True), 1e-20)
    say('g. head target %s: %s' % (c['head_target'], {k_: (round(v_, 3) if isinstance(v_, float) else v_) for k_, v_ in HT['info'].items()}))
    Ph = P + head_pass(hsel, hlp) - Pb
    Pn = P + wb[:, None] * (Ph - P)
    band = np.where((wb > 0) & (wb < 1))[0]; hv = np.where(wb > 0)[0]
    Tk_ = quads_to_tris(Q[face_keep_base])
    gap = np.minimum(np.sqrt(igl.point_mesh_squared_distance(Pn[band], P, Tk_)[0]), np.sqrt(igl.point_mesh_squared_distance(Pn[band], Ph, Tk_)[0]))
    hook.update(HT['info'], head_move_mm=float(np.linalg.norm(Pn[hv] - P[hv], axis=1).max() * 1e3), seam_gap_mm=float(gap.max() * 1e3),
                seam_mismatch_p95_mm=float(np.percentile(np.linalg.norm(Ph[band] - P[band], axis=1), 95) * 1e3), band_vertices=len(band),
                head_fit_p95_mm=float(np.percentile(np.sqrt(igl.point_mesh_squared_distance(Pn[np.where(wb == 1)[0]], TVc, TF)[0]), 95) * 1e3))
    # the seam: one connected mesh, so no open gap; a step would show as the blend changing the shape faster across the
    # band than the head fit itself does anywhere in the head: displacement gradient |d_i - d_j| / |x_i - x_j| over edges
    dsp_n, dsp_h = Pn - P, Ph - P; ln_ = np.linalg.norm(P[Eg[:, 0]] - P[Eg[:, 1]], axis=1)
    inb = (wb[Eg] > 0).any(1) & (wb[Eg] < 1).any(1); inh = (wb[Eg] == 1).all(1)
    hook.update(band_gradient=float((np.linalg.norm(dsp_n[Eg[inb, 0]] - dsp_n[Eg[inb, 1]], axis=1) / ln_[inb]).max()),
                head_gradient=float(np.percentile(np.linalg.norm(dsp_h[Eg[inh, 0]] - dsp_h[Eg[inh, 1]], axis=1) / ln_[inh], 99)) if inh.any() else 0.0)   # p99: the ears' rigid placement left out
    say('g. head blended: head moved up to %.3f mm; band off both fits by up to %.3f mm; the two fits differ by %.2f mm (p95) over %d band vertices; displacement gradient across the band %.3f (max), in the head %.3f (p99)' % (hook['head_move_mm'], hook['seam_gap_mm'], hook['seam_mismatch_p95_mm'], len(band), hook['band_gradient'], hook['head_gradient']))
    np.savez_compressed(W_ + 'head_target.npz', V=HT['V'], F=HT['F'], corner_uv=HT['corner_uv'], blend=wb, lm_ids=np.array(hids), lm_p=hlp, align=HT['align'])
    np.savez_compressed(W_ + 'fit_head.npz', V=Pn)                                 # the fit after the head pass, before the eye and mouth stages
    P = Pn; img = HT['img']; tg = dict(tg, corner_uv=HT['corner_uv']); lm = HT['lm']; fr = lm['frame']; o_h, u_h = fr['head_o'], fr['head_u']
log['head_hook'] = hook

# ================= e1. eyes (finished_kit/eyes.py: the lid margin now from the detected contours)
from scipy.interpolate import PchipInterpolator
V = P.copy()
(up, nu), (lo, nl) = lmk.lid_curves(lm)
EY = c.get('eyes') or {}
if EY.get('lid_offsets', 'calibrated') == 'calibrated':      # detector -> lid margin, calibrated on the male's hand-read outline
    up = up + np.array(meas['head']['lid_offset_upper']) * u_h; lo = lo + np.array(meas['head']['lid_offset_lower']) * u_h
up[-1] = lo[-1] = (up[-1] + lo[-1]) / 2; up[0] = lo[0] = (up[0] + lo[0]) / 2
ic = lm['face'][lmk.IRIS_C]['p']
iris_mp = float(np.mean([np.linalg.norm(lm['face'][i]['p'][[0, 2]] - ic[[0, 2]]) for i in lmk.IRIS_RING if lm['face'][i]['used']]))
def iris_from_paint(ic, r_mp):
    """The painted iris: its radius is the detector's times the ratio measured in the textured renders (landmarks.py);
    its colour the median paint on the target between 0.45 and 0.85 of that radius (below and beside the centre)."""
    rs = np.linspace(0.2, 1.8, 81) * r_mp; ang = np.radians(np.r_[np.linspace(-35, 35, 15), np.linspace(145, 215, 15)]); allang = np.radians(np.linspace(-170, -10, 33))
    def paint_at(rr, aa):
        Pp = ic[None] + (np.cos(aa)[:, None] * np.array([1.0, 0, 0]) + np.sin(aa)[:, None] * np.array([0, 0, 1.0])) * rr[:, None]
        _, ti_, Cp = igl.point_mesh_squared_distance(Pp, TVc, TF); T3 = TVc[TF[ti_]]
        bc = igl.barycentric_coordinates_tri(Cp, T3[:, 0].copy(), T3[:, 1].copy(), T3[:, 2].copy())
        return bilinear(img, (tg['corner_uv'][ti_] * bc[..., None]).sum(1))
    r_edge = r_mp * lm['iris_paint_ratio']
    RR, AA = np.meshgrid(np.linspace(0.45, 0.85, 9) * r_edge, np.r_[ang, allang]); colr = np.median(paint_at(RR.ravel(), AA.ravel()), 0)
    return r_edge, colr
if EY.get('iris', 'calibrated') == 'paint':
    iris_c = ic[[0, 2]]; iris_r, iris_col = iris_from_paint(ic, iris_mp)
else:
    iris_c = ic[[0, 2]] + np.array(meas['head']['iris_offset']) * u_h; iris_r = iris_mp * meas['head']['iris_radius_scale']; iris_col = None
log['eye'] = dict(upper_points=nu, lower_points=nl, width_mm=(up[-1, 0] - up[0, 0]) * 1e3, iris_centre=iris_c, iris_radius_mm=iris_r * 1e3,
                  iris_radius_detector_mm=iris_mp * 1e3, lid_offsets=EY.get('lid_offsets', 'calibrated'), iris_source=EY.get('iris', 'calibrated'),
                  iris_colour=None if iris_col is None else iris_col.round(3).tolist())
save_json(W_ + 'eye_outline.json', dict(upper=up * 1e3, lower=lo * 1e3, iris_centre=iris_c * 1e3, iris_radius=iris_r * 1e3))
RECESS, LID_IN = 0.0012, 0.0005
ew = meas['head']['eye_window']; ecx, ecz = hp(x=ew[0])[0], hp(z=ew[2])[2]; ehx, ehz = ew[1] * u_h, ew[3] * u_h; efy = hp(y=meas['head']['eye_front_y'])[1]
_c = TVc[TF].mean(1); EF = TF[(np.abs(_c[:, 0] - ecx) < ehx) & (np.abs(_c[:, 2] - ecz) < ehz) & (_c[:, 1] < efy)]
_A, _B, _C = TVc[EF[:, 0]], TVc[EF[:, 1]], TVc[EF[:, 2]]
_den = (_B[:, 2] - _C[:, 2]) * (_A[:, 0] - _C[:, 0]) + (_C[:, 0] - _B[:, 0]) * (_A[:, 2] - _C[:, 2])
def surf_y(x, z, A_=_A, B_=_B, C_=_C, den=_den):
    with np.errstate(divide='ignore', invalid='ignore'):
        l0 = ((B_[:, 2] - C_[:, 2]) * (x - C_[:, 0]) + (C_[:, 0] - B_[:, 0]) * (z - C_[:, 2])) / den
        l1 = ((C_[:, 2] - A_[:, 2]) * (x - C_[:, 0]) + (A_[:, 0] - C_[:, 0]) * (z - C_[:, 2])) / den
    l2 = 1 - l0 - l1; ins = (l0 >= -1e-9) & (l1 >= -1e-9) & (l2 >= -1e-9)
    if not ins.any(): raise RuntimeError('no surface at x=%.4f z=%.4f' % (x, z))
    return (l0[ins] * A_[ins, 1] + l1[ins] * B_[ins, 1] + l2[ins] * C_[ins, 1]).min()
loops = np.load(REF + 'eye_loops_l.npy')
A_l = [list(loops[0])]
for kk in range(1, len(loops)):
    s_ = set(loops[kk].tolist()); A_l.append([next(iter(nbr[v] & s_)) for v in A_l[-1]])
A_l = np.array(A_l); MARGIN, INNER = 10, 11
Vr = mh.V[body]; m = A_l[MARGIN]; j_in, j_out = np.argmin(Vr[m, 0]), np.argmax(Vr[m, 0]); nm_ = len(m)
fwd = [(j_in + i) % nm_ for i in range((j_out - j_in) % nm_ + 1)]; bwd = [(j_in - i) % nm_ for i in range((j_in - j_out) % nm_ + 1)]
upper, lower = (fwd, bwd) if Vr[m[fwd], 2].mean() > Vr[m[bwd], 2].mean() else (bwd, fwd)
def along(Pp):
    dd = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(Pp, axis=0), axis=1))]); return dd / dd[-1]
tgt = np.zeros((nm_, 2))
for chain, curve in ((upper, up), (lower, lo)):
    s1 = along(Vr[m[chain]][:, [0, 2]]); cs = along(curve)
    tgt[chain] = np.stack([np.interp(s1, cs, curve[:, 0]), np.interp(s1, cs, curve[:, 1])], 1)
disp = tgt - V[m][:, [0, 2]]; HOLD = 4
for kk in range(1, HOLD + 1):
    tt = kk / MARGIN; w = tt * tt * (3 - 2 * tt); idx = A_l[kk]
    V[idx] = igl.point_mesh_squared_distance(V[idx] + w * np.stack([disp[:, 0], np.zeros(nm_), disp[:, 1]], 1), TVc, EF)[2]
for jj in range(nm_): V[A_l[MARGIN][jj]] = (tgt[jj, 0], surf_y(tgt[jj, 0], tgt[jj, 1]), tgt[jj, 1])
for kk in range(HOLD + 1, MARGIN):
    s1 = (kk - HOLD) / (MARGIN - HOLD); V[A_l[kk]] = igl.point_mesh_squared_distance(V[A_l[HOLD]] * (1 - s1) + V[A_l[MARGIN]] * s1, TVc, EF)[2]
for it in range(25):
    for kk in range(2, MARGIN):
        idx = A_l[kk]; avg = (V[np.roll(idx, 1)] + V[np.roll(idx, -1)] + V[A_l[kk - 1]] + V[A_l[kk + 1]]) / 4
        V[idx] = igl.point_mesh_squared_distance(V[idx] * 0.5 + avg * 0.5, TVc, EF)[2]
import cv2
poly = (np.concatenate([up, lo[::-1]]) * 1e5).astype(np.float32).reshape(-1, 1, 2)
gx, gz = np.meshgrid(np.linspace(up[0, 0], up[-1, 0], 40), np.linspace(lo[:, 1].min(), up[:, 1].max(), 20))
Gp = np.stack([gx.ravel(), gz.ravel()], 1); Gp = Gp[[cv2.pointPolygonTest(poly, (float(x * 1e5), float(z * 1e5)), False) > 0 for x, z in Gp]]
gy = np.array([surf_y(x, z) for x, z in Gp]); c0 = Gp.mean(0)
basis = lambda Pp: np.stack([np.ones(len(Pp)), Pp[:, 0] - c0[0], Pp[:, 1] - c0[1], (Pp[:, 0] - c0[0]) ** 2, (Pp[:, 0] - c0[0]) * (Pp[:, 1] - c0[1]), (Pp[:, 1] - c0[1]) ** 2], 1)
coef = np.linalg.lstsq(basis(Gp), gy, rcond=None)[0]; eye_y = lambda Pp: basis(np.atleast_2d(Pp)) @ coef + RECESS
cen = np.concatenate([up, lo]).mean(0)
for jj in range(nm_):
    pp = tgt[jj] + LID_IN * (cen - tgt[jj]) / max(np.linalg.norm(cen - tgt[jj]), 1e-9); V[A_l[INNER][jj]] = (pp[0], eye_y(pp)[0], pp[1])
pocket = set(A_l[INNER + 1:].ravel().tolist()); grow = list(pocket); inner_set = set(A_l[INNER].tolist())
while grow:
    v = grow.pop()
    for u in nbr[v]:
        if u not in pocket and u not in inner_set: pocket.add(u); grow.append(u)
pk = np.array(sorted(pocket)); pall = np.zeros(nb_, bool); pall[pk] = True; pall[mirror[pk]] = True; face_keep = ~pall[Q].any(1)
moved = np.unique(A_l[:INNER + 1].ravel()); V[mirror[moved]] = V[moved] * MIR
ref_eye = np.load(REF + 'eye_parts.npz'); cap_Q, cap_T, cap_UV = ref_eye['cap_Q'], ref_eye['cap_T'], ref_eye['cap_UV']   # the base's eye piece layout and UVs
Pin = np.array([[V[v, 0], V[v, 2]] for v in A_l[INNER]]); nrm = (Pin - cen) / np.linalg.norm(Pin - cen, axis=1, keepdims=True)
cp = [cen.copy()]
for tt in [0.4, 0.75, 1.0]:
    for jj in range(nm_): cp.append(cen + tt * (Pin[jj] - cen) + (0.0004 * nrm[jj] if tt == 1.0 else 0))
cp = np.array(cp); cap_V = np.stack([cp[:, 0], eye_y(cp), cp[:, 1]], 1)
SEG = 24; ip = [iris_c.copy()]
for rr in [0.35, 0.7, 1.0]:
    for s1 in range(SEG): a_ = 2 * np.pi * s1 / SEG; ip.append(iris_c + iris_r * rr * np.array([np.cos(a_), np.sin(a_)]))
ip = np.array(ip); iris_V = np.stack([ip[:, 0], eye_y(ip) - 0.0003, ip[:, 1]], 1)
np.savez_compressed(W_ + 'eye_parts.npz', cap_V=cap_V, cap_Q=cap_Q, cap_T=cap_T, cap_UV=cap_UV, iris_V=iris_V, iris_UV=ref_eye['iris_UV'],
                    iris_tris=ref_eye['iris_tris'], iris_quads=ref_eye['iris_quads'], iris_centre=iris_c, iris_radius=iris_r)
say('e. eyes: lid contour from %d upper and %d lower points (%s offsets), %.1f mm wide; iris r %.2f mm (%s; detector %.2f mm)%s; lid margin moved up to %.1f mm' % (nu, nl, EY.get('lid_offsets', 'calibrated'), (up[-1, 0] - up[0, 0]) * 1e3, iris_r * 1e3, EY.get('iris', 'calibrated'), iris_mp * 1e3, '' if iris_col is None else ', colour %s' % iris_col.round(2), np.linalg.norm(disp, axis=1).max() * 1e3))

# ================= e2. closed mouth (finished_kit/mouth.py: the face window now from the mouth landmarks)
lips = mh.mask('lips')[body]; c_b = Vr[lips].mean(0); keep = face_keep.copy(); Qk = Q[keep]
mloops = [Lp_ for Lp_ in eye_loops(Vr, Qk, c_b, reach=0.045) if len(Lp_) == 38]
nbk = collections.defaultdict(set)
for qq in Qk:
    for kk in range(4): nbk[qq[kk]].add(qq[(kk + 1) % 4]); nbk[qq[(kk + 1) % 4]].add(qq[kk])
sets = [set(Lp_) for Lp_ in mloops]
adj = {i: [jj for jj in range(len(mloops)) if jj != i and any(nbk[v] & sets[jj] for v in mloops[i])] for i in range(len(mloops))}
chains = []
for s0 in [i for i, a_ in adj.items() if len(a_) == 1]:
    if any(s0 in ch for ch in chains): continue
    order = [s0]
    while True:
        nx = [jj for jj in adj[order[-1]] if jj not in order]
        if not nx: break
        order.append(nx[0])
    chains.append(order)
zspan = lambda i: np.ptp(Vr[mloops[i]][:, 2]); frontf = lambda ch: Vr[mloops[ch[0]]][:, 1].mean()
lip_chain = min(chains, key=lambda ch: min(frontf(ch), frontf(ch[::-1])))
if zspan(lip_chain[0]) < zspan(lip_chain[-1]): lip_chain = lip_chain[::-1]
AM = [list(mloops[lip_chain[0]])]
for i in lip_chain[1:]:
    s_ = set(mloops[i]); AM.append([next(iter(nbk[v] & s_)) for v in AM[-1]])
AM = np.array(AM); CONTACT = len(AM) - 1
contact = set(AM[CONTACT].tolist()); other = [ch for ch in chains if ch is not lip_chain and set(ch) != set(lip_chain)]
seed = set(v for ch in other for i in ch for v in mloops[i]) - set(AM.ravel().tolist()); pocket = set(seed); grow = list(seed); amset = set(AM.ravel().tolist())
while grow:
    v = grow.pop()
    for u in nbk[v]:
        if u not in pocket and u not in contact and u not in amset: pocket.add(u); grow.append(u)
pm = np.zeros(nb_, bool); pm[list(pocket)] = True; keep &= ~pm[Q].any(1)
mz = meas['head']['mouth_z']; mz0, mz1 = hp(z=mz[0])[2], hp(z=mz[1])[2]; mhx = meas['head']['mouth_half_x'] * u_h; mfy = hp(y=meas['head']['mouth_front_y'])[1]
cuv = tg['corner_uv'].astype(np.float64); tc = TV[TF].mean(1)
local = np.where((np.abs(tc[:, 0]) < mhx) & (tc[:, 2] > mz0) & (tc[:, 2] < mz1) & (tc[:, 1] < mfy))[0]; LF = TF[local]
mA, mB, mC = TV[LF[:, 0]], TV[LF[:, 1]], TV[LF[:, 2]]; mden = (mB[:, 2] - mC[:, 2]) * (mA[:, 0] - mC[:, 0]) + (mC[:, 0] - mB[:, 0]) * (mA[:, 2] - mC[:, 2])
msurf = lambda x, z: surf_y(x, z, mA, mB, mC, mden)
zc = V[AM[CONTACT]][:, 2].mean(); xm = np.abs(V[AM[CONTACT]][:, 0]).max()
xs = np.linspace(-xm, xm, 81); zs = np.arange(zc - 0.006 * k, zc + 0.006 * k, 0.0002)
gx, gz = np.meshgrid(xs, zs); Pm = np.stack([gx.ravel(), np.array([msurf(x, z) for x, z in zip(gx.ravel(), gz.ravel())]), gz.ravel()], 1)
_, fi, Cm = igl.point_mesh_squared_distance(Pm, TV, LF)
Lb = igl.barycentric_coordinates_tri(Cm, TV[LF[fi, 0]], TV[LF[fi, 1]], TV[LF[fi, 2]])
mlum = (bilinear(img, np.einsum('nk,nkj->nj', Lb, cuv[local[fi]])) @ np.array([0.2126, 0.7152, 0.0722])).reshape(gz.shape)
mlum = cv2.GaussianBlur(mlum.astype(np.float32), (0, 0), 2); line = zs[np.argmin(mlum, axis=0)]; line = (line + line[::-1]) / 2
coefm = np.polyfit(xs, line, 6); z_line = lambda x: np.polyval(coefm, x)
mm = AM[CONTACT]; nm2 = len(mm); j_a, j_b = int(np.argmax(Vr[mm, 0])), int(np.argmin(Vr[mm, 0]))
fwd = [(j_a + i) % nm2 for i in range((j_b - j_a) % nm2 + 1)]; bwd = [(j_a - i) % nm2 for i in range((j_a - j_b) % nm2 + 1)]
mup, mlo = (fwd, bwd) if Vr[mm[fwd], 2].mean() > Vr[mm[bwd], 2].mean() else (bwd, fwd)
mlo_v, mup_v = mm[mlo], mm[mup]
sym_x = lambda ids: (V[ids, 0] - V[mirror[ids], 0]) / 2
on_line = lambda x: np.array([x, msurf(x, z_line(x)) + 0.0006, z_line(x)])
xl = sym_x(mlo_v); xl[0], xl[-1] = xm, -xm
assert np.all(np.diff(xl) < 0), 'lower lip edge does not run monotonically across the mouth'
Pl = np.array([on_line(x) for x in xl]); Pl = (Pl + Pl[::-1] * MIR) / 2; V[mlo_v] = Pl
xu = np.clip(sym_x(mup_v), -xm, xm); xu[0], xu[-1] = xm, -xm
snap = {int(np.argmin(np.abs(xu[1:-1] - x))) + 1: i for i, x in enumerate(xl) if 0 < i < len(xl) - 1}
seg = np.zeros(len(mup_v), int); tt_ = np.zeros(len(mup_v))
for jj, x in enumerate(xu):
    if jj in snap: seg[jj], tt_[jj] = snap[jj], 0.0
    else:
        i = int(np.clip(np.searchsorted(-xl, -x, side='right') - 1, 0, len(xl) - 2)); seg[jj] = i; tt_[jj] = np.clip((xl[i] - x) / (xl[i] - xl[i + 1]), 0, 1)
seg[-1], tt_[-1] = len(xl) - 2, 1.0
assert np.all(np.argsort(seg + tt_, kind='stable') == np.arange(len(mup_v))), 'upper lip vertices would cross on the line'
V[mup_v] = Pl[seg] * (1 - tt_[:, None]) + Pl[np.minimum(seg + 1, len(xl) - 1)] * tt_[:, None]
HOLDm = max(CONTACT - 4, 1)
for kk in range(HOLDm + 1, CONTACT):
    s1 = (kk - HOLDm) / (CONTACT - HOLDm); V[AM[kk]] = igl.point_mesh_squared_distance(V[AM[HOLDm]] * (1 - s1) + V[AM[CONTACT]] * s1, TV, LF)[2]
for it in range(15):
    for kk in range(HOLDm, CONTACT):
        idx = AM[kk]; avg = (V[np.roll(idx, 1)] + V[np.roll(idx, -1)] + V[AM[kk - 1]] + V[AM[kk + 1]]) / 4
        V[idx] = igl.point_mesh_squared_distance(V[idx] * 0.5 + avg * 0.5, TV, LF)[2]
mv = np.unique(AM[HOLDm:CONTACT].ravel()); V[mv] = (V[mv] + V[mirror[mv]] * MIR) / 2
say('e. mouth: window z %.3f-%.3f; painted line at z %.1f mm (centre), %.1f mm (corners)' % (mz0, mz1, z_line(0) * 1e3, z_line(xm) * 1e3))
idx_choice = dict(Q=Q, face_keep=keep, lid_strip=np.stack([A_l[MARGIN], A_l[INNER]]), upper=np.array(upper), lower=np.array(lower), mouth_lower=mlo_v, mouth_upper=mup_v)
same = {kx: bool(np.array_equal(ref_fe[kx], v)) for kx, v in idx_choice.items()}
assert all(same.values()), 'index choices differ from the base: %s' % same

if c.get('head_target'): TV, TVc, TF, TFN = body_tgt                 # the loops below are on the body sculpt
# ================= f. loops: the trunks' waist and leg openings flattened onto planes (base/loops.json rules)
loops_def = json.load(open(base_path('loops.json')))
from rigdata import scaffold_joints
sj, _ = scaffold_joints(mh, Vpose)
Vbefore = V.copy()
def flatten(loop, normal):
    nn = unit(np.asarray(normal, float)); cl = V[loop].mean(0); Pp = V[loop].copy()
    for _ in range(6): Pp = Pp - np.outer((Pp - cl) @ nn, nn); Pp = igl.point_mesh_squared_distance(Pp, TVc, TF)[2]
    dsp = dict(zip(loop.tolist(), Pp - V[loop])); V[loop] = Pp; frt = set(loop.tolist()); seen = set(frt)
    for _ in range(2):
        nxt = sorted({u for v in frt for u in nbk[v] if u not in seen})
        mvd = np.array([np.mean([dsp[v] for v in nbk[u] if v in dsp], axis=0) * 0.5 for u in nxt])
        newp = np.atleast_2d(igl.point_mesh_squared_distance(V[nxt] + mvd, TVc, TF)[2]); dsp = dict(zip(nxt, newp - V[nxt])); V[nxt] = newp; seen |= set(nxt); frt = set(nxt)
    return float(np.abs((V[loop] - cl) @ nn).max())
log['loops'] = {}
for name, rule in loops_def.items():
    if rule['rule'] != 'plane': continue
    lp_ = rg['loop_' + name]; nn = np.array([0, 0, 1.0]) if rule['normal'] == 'up' else sj[rule['normal'][1]] - sj[rule['normal'][0]]
    before = float(np.ptp((V[lp_] - V[lp_].mean(0)) @ unit(nn))); off = flatten(lp_, nn)
    if rule.get('symmetric'): V[lp_] = (V[lp_] + V[mirror[lp_]] * MIR) / 2
    log['loops'][name] = dict(wandered_mm=before * 1e3, planarity_mm=off * 1e3)
    say('f. loop %-14s wandered %.1f mm, now within %.2f mm of its plane' % (name, before * 1e3, off * 1e3))
touched = np.where(np.linalg.norm(V - Vbefore, axis=1) > 0)[0]; left = touched[Vbefore[touched, 0] > 1e-6]; V[mirror[left]] = V[left] * MIR
V = (V + V[mirror] * MIR) / 2                                   # exact symmetry, the midline included (x = 0)

fe = dict(V=V, Q=Q, face_keep=keep, lid_strip=idx_choice['lid_strip'], upper=np.array(upper), lower=np.array(lower),
          mouth_lower=mlo_v, mouth_upper=mup_v, mouth_seg=seg, mouth_t=tt_)
np.savez_compressed(W_ + 'fit_eyes.npz', **fe)
shutil.copy(REF + 'regions.npz', W_ + 'regions.npz'); shutil.copy(REF + 'regions_report.json', W_ + 'regions_report.json')
log.update(code_hash=code_hash(), seconds=time.time() - T0, landmarks_used=len(lm_ids), overrides=lm['overrides'], detection=lm['detection'])
save_json(W_ + 'fit_log.json', log)
say('fit done in %.0f s (code %s)' % (time.time() - T0, log['code_hash']))
