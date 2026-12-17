"""Step 7: the gates. Numbers first (here), then the Blender half (gates_blender.py) on the kit GLB, then
report.json, report.md and a review sheet in OUT/gates/. Thresholds: bodies/defaults.yaml `gates`, a body file
may override one with a reason.
python gates.py BODY [--shipped] [--no-blender]
--shipped measures the shipped male (its work files and the kit in assets/) with the same code: the calibration run."""
import json, os, subprocess, sys
import numpy as np
import igl, cv2
from common import load_config, base_path, save_json, code_hash, ART, FK, HERE
sys.path.insert(0, FK)
from kitlib import quads_to_tris
from mh import MH
import lmk

name = sys.argv[1]; shipped = '--shipped' in sys.argv
c = load_config(name); G = {k: (v['value'] if isinstance(v, dict) and 'value' in v else v) for k, v in c['gates'].items()}
REF = base_path(c['base']['reference']); REPO = os.path.abspath(os.path.join(HERE, '..', '..'))
W = REF if shipped else c['work']
out = os.path.join(ART, 'bodyfit', 'shipped-male' if shipped else name, 'gates') + '/'; os.makedirs(out, exist_ok=True)
kit = os.path.join(REPO, c['base']['reference_kit']) if shipped else c['out'] + 'kit/' + [f for f in os.listdir(c['out'] + 'kit') if f.endswith('.glb')][0]
mh = MH(base_path(c['base']['scaffold'])); body = np.where(mh.body)[0]; loc = -np.ones(len(mh.V), int); loc[body] = np.arange(len(body))
mirror = loc[mh.mirror[body]]; MIR = np.array([-1, 1, 1.0])
fe = np.load(W + 'fit_eyes.npz'); V, Q, keep = fe['V'], fe['Q'], fe['face_keep']; Qk = Q[keep]
rg = np.load(REF + 'regions.npz'); reg = rg['region']; RN = [str(x) for x in rg['names']]
Vpose = np.load(W + 'pose.npz')['V'][body]; fit = np.load(W + 'fit.npz')
tg = np.load(W + 'target_clean.npz'); TV, TF = tg['V'], tg['F']
checks = []; R = dict(body=name, shipped=shipped, kit=kit, code_hash=code_hash(), checks=checks)
def check(gate, ok, detail, value=None, limit=None):
    checks.append(dict(gate=gate, passed=bool(ok), detail=detail, value=value, limit=limit))
    print('%-5s %-34s %s' % ('PASS' if ok else 'FAIL', gate, detail))

# ---- fit distance per region, both ways (no-data zones out: scaffold ears, interiors, the lid's inner ring)
excl = np.zeros(len(V), bool); excl[fit['interior']] = True; excl |= mh.mask('ears')[body]; excl[fe['lid_strip'][1]] = True; excl[mirror[fe['lid_strip'][1]]] = True
d_fs = np.sqrt(igl.point_mesh_squared_distance(V, TV, TF)[0]) * 1e3
ep = np.load(W + 'eye_parts.npz'); cap = ep['cap_V']; capT = np.concatenate([ep['cap_T'], quads_to_tris(ep['cap_Q'])])
Tk = quads_to_tris(Qk); Rk = np.concatenate([reg, reg])
SV = np.concatenate([V, cap, cap * MIR]); ST = np.concatenate([Tk, capT + len(V), capT[:, ::-1] + len(V) + len(cap)])
sample = TV[::3]; d2, ti, _ = igl.point_mesh_squared_distance(sample, SV, ST); d_sf = np.sqrt(d2) * 1e3
if not shipped and os.path.exists(W + 'head_target.npz') and c.get('head_target') not in (None, 'same'):
    # a separate head: the Head region is measured against the head target (cut to the head and upper neck)
    ht = np.load(W + 'head_target.npz'); hv = np.unique(Qk[reg == RN.index('Head')])
    d_fs[hv] = np.sqrt(igl.point_mesh_squared_distance(V[hv], ht['V'], ht['F'])[0]) * 1e3
    hs = ht['V'][np.unique(ht['F'])][::3]; hd2, hti, _ = igl.point_mesh_squared_distance(hs, SV, ST)
    hin = (hti < len(Tk)) & (Rk[np.minimum(hti, len(Tk) - 1)] == RN.index('Head'))
    keep_s = ~((ti < len(Tk)) & (Rk[np.minimum(ti, len(Tk) - 1)] == RN.index('Head'))) & ~(ti >= len(Tk))
    sample = np.concatenate([sample[keep_s], hs[hin]]); d_sf = np.concatenate([d_sf[keep_s], np.sqrt(hd2[hin]) * 1e3]); ti = np.concatenate([ti[keep_s], hti[hin]])
on_cap = ti >= len(Tk); tri_r = np.where(on_cap, RN.index('Head'), Rk[np.minimum(ti, len(Tk) - 1)])
tri_ex = np.zeros(len(ti), bool); tri_ex[~on_cap] = excl[Tk[ti[~on_cap]]].any(1)
R['fit_distance'] = {}
for i, rn in enumerate(RN):
    v = np.unique(Qk[reg == i]); v = v[~excl[v]]; s_ = (tri_r == i) & ~tri_ex
    a, b = d_fs[v], d_sf[s_]
    R['fit_distance'][rn] = dict(fit_to_sculpt_p95=np.percentile(a, 95), fit_to_sculpt_max=a.max(), sculpt_to_fit_p95=np.percentile(b, 95), sculpt_to_fit_max=b.max(), n_fit=len(a), n_sculpt=len(b))
    lim, lmax = G['fit_region_limits'].get(rn, (G['fit_p95_head_mm'] if rn == 'Head' else G['fit_p95_body_mm'], G['fit_max_mm']))
    worst = max(np.percentile(a, 95), np.percentile(b, 95)); mx = max(a.max(), b.max())
    check('fit distance ' + rn, worst <= lim and mx <= lmax, 'p95 %.2f / %.2f mm (fit->sculpt / sculpt->fit), max %.1f / %.1f mm; limits p95 %.2f, max %.1f'
          % (np.percentile(a, 95), np.percentile(b, 95), a.max(), b.max(), lim, lmax), [worst, mx], [lim, lmax])
# ---- flips and collapse against the posed scaffold
def tri_n(P, T): n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); a = np.linalg.norm(n, axis=1); return n / np.maximum(a[:, None], 1e-20), a / 2
nf, af = tri_n(V, Tk); npz, ap = tri_n(Vpose, Tk)
flips = int(((nf * npz).sum(1) < 0).sum()); coll = int((af / np.maximum(ap, 1e-20) < G['collapse_ratio']).sum())
fl_where = np.unique(Rk[((nf * npz).sum(1) < 0)]).tolist(); co_where = np.unique(Rk[af / np.maximum(ap, 1e-20) < G['collapse_ratio']]).tolist()
check('flipped triangles', flips <= G['flips'], '%d (in %s; limit %d)' % (flips, [RN[i] for i in fl_where], G['flips']), flips, G['flips'])
check('collapsed triangles', coll <= G['collapsed'], '%d under %.1f of their posed area (in %s; limit %d)' % (coll, G['collapse_ratio'], [RN[i] for i in co_where], G['collapsed']), coll, G['collapsed'])
# ---- symmetry
sym = np.linalg.norm(V - V[mirror] * MIR, axis=1).max() * 1e3
check('symmetry', sym <= G['symmetry_mm'], 'max %.4f mm (limit %.2f)' % (sym, G['symmetry_mm']), sym, G['symmetry_mm'])
# ---- UV stretch against the posed scaffold
m = mh.body[mh.Q].all(1); uvq = mh.loop_uv.reshape(-1, 4, 2)[m][keep]; UVt = np.concatenate([uvq[:, [0, 1, 2]], uvq[:, [0, 2, 3]]])
e1, e2 = UVt[:, 1] - UVt[:, 0], UVt[:, 2] - UVt[:, 0]; auv = 0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]); ok_ = auv > 1e-12
sf = af[ok_] / auv[ok_]; sp_ = ap[ok_] / auv[ok_]; st = (sf / np.median(sf)) / np.maximum(sp_ / np.median(sp_), 1e-12)
st = np.maximum(st, 1 / np.maximum(st, 1e-12)); p99 = np.percentile(st, 99)
check('UV stretch', p99 <= G['uv_stretch_p99'], 'p99 %.2f of the posed scaffold\'s (limit %.1f)' % (p99, G['uv_stretch_p99']), p99, G['uv_stretch_p99'])
# ---- loops
lo_, up_, seg, tt = fe['mouth_lower'], fe['mouth_upper'], fe['mouth_seg'], fe['mouth_t']
gap = np.linalg.norm(V[up_] - (V[lo_][seg] * (1 - tt[:, None]) + V[lo_][np.minimum(seg + 1, len(lo_) - 1)] * tt[:, None]), axis=1).max() * 1e3
check('lip closure', gap <= G['lip_gap_mm'], 'upper lip edge on the lower: max gap %.4f mm (limit %.2f)' % (gap, G['lip_gap_mm']), gap, G['lip_gap_mm'])
mr, ir = fe['lid_strip']; poly = (V[mr][:, [0, 2]] * 1e5).astype(np.float32).reshape(-1, 1, 2)
inside = all(cv2.pointPolygonTest(poly, (float(x * 1e5), float(z * 1e5)), False) >= 0 for x, z in V[ir][:, [0, 2]])
def simple(Pp):
    n_ = len(Pp)
    for i in range(n_):
        for j in range(i + 2, n_):
            if i == 0 and j == n_ - 1: continue
            a1, a2, b1, b2 = Pp[i], Pp[(i + 1) % n_], Pp[j], Pp[(j + 1) % n_]
            d = lambda p, q, r: (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            if d(a1, a2, b1) * d(a1, a2, b2) < 0 and d(b1, b2, a1) * d(b1, b2, a2) < 0: return False
    return True
smp = simple(V[mr][:, [0, 2]])
check('eyelid loop', inside and smp, 'margin ring %s; lid inner ring %s it' % ('simple' if smp else 'CROSSES ITSELF', 'inside' if inside else 'NOT inside'), None, None)
for ln in ('waist', 'trunks_hem_L'):
    Pp = V[rg['loop_' + ln]]; cc = Pp.mean(0); nrm = np.linalg.svd(Pp - cc)[2][2]; pl = np.abs((Pp - cc) @ nrm).max() * 1e3
    check('loop planarity ' + ln, pl <= G['loop_planarity_mm'], 'max %.3f mm off its plane (limit %.1f)' % (pl, G['loop_planarity_mm']), pl, G['loop_planarity_mm'])
# ---- landmarks
base = json.load(open(base_path('landmarks.json')))
lw_c = c if not shipped else load_config('human-male')
lm = lmk.load(lw_c, base)
ids = [i for i in map(int, base['face']) if lm['face'].get(i, {}).get('used')]
lv = np.array([base['face'][str(i)]['v'] for i in ids]); lw = np.array([base['face'][str(i)]['w'] for i in ids])
if os.path.exists(W + 'head_target.npz') and c.get('head_target') not in (None, 'same'):    # a separate head: its own (aligned) landmarks
    ht_ = np.load(W + 'head_target.npz'); hp_ = dict(zip(ht_['lm_ids'].tolist(), ht_['lm_p']))
    for i in hp_: lm['face'].setdefault(i, {}).update(p=hp_[i])
    ids = [i for i in ids if i in hp_]; lv = np.array([base['face'][str(i)]['v'] for i in ids]); lw = np.array([base['face'][str(i)]['w'] for i in ids])
Vl = np.load(W + 'fit_head.npz')['V'] if (os.path.exists(W + 'fit_head.npz') and c.get('head_target') not in (None, 'same')) else fit['V']   # with a separate head: after the head pass
res = np.linalg.norm((Vl[lv] * lw[..., None]).sum(1) - np.array([lm['face'][i]['p'] for i in ids]), axis=1) * 1e3
low = [i for i in ids if lm['face'][i]['conf'] < c['landmarks']['min_confidence'] or lm['face'][i]['inliers'] < c['landmarks']['min_views']]
check('landmark residual', np.percentile(res, 95) <= G['landmark_p95_mm'] and not low,
      '%d face landmarks: residual median %.2f, p95 %.2f mm (limit %.1f); %d used below confidence; %d YAML overrides; detection: face %d/%d views, pose %d/%d views'
      % (len(ids), np.median(res), np.percentile(res, 95), G['landmark_p95_mm'], len(low), lm['overrides'], lm['detection']['face_found'], lm['detection']['face_views'],
         lm['detection']['pose_found'], lm['detection']['pose_views']), np.percentile(res, 95), G['landmark_p95_mm'])
R['landmarks'] = dict(used=len(ids), overrides=lm['overrides'], disagreeing_passes=sum(1 for f in lm['face'].values() if f.get('disagree')), detection=lm['detection'],
                      joints={k: v for k, v in lm['joints'].items()})
# ---- head hook (neck seam)
if not shipped:
    hk = json.load(open(W + 'fit_log.json')).get('head_hook', {})
    if hk.get('target'):
        if hk['target'] == 'same':                                            # the no-op: nothing may move
            check('neck seam', hk['head_move_mm'] <= G['head_hook_move_mm'] and hk['seam_gap_mm'] <= G['neck_seam_gap_mm'],
                  'target same: head moved max %.3f mm, band off the fit by %.3f mm (limits: move %.1f, %.1f)' % (hk['head_move_mm'], hk['seam_gap_mm'], G['head_hook_move_mm'], G['neck_seam_gap_mm']),
                  hk['seam_gap_mm'], G['neck_seam_gap_mm'])
        else:                                                                 # a different head: no open gap (one mesh), no step (PILOT.md)
            check('neck seam', hk['band_gradient'] <= hk['head_gradient'],
                  'target %s: one connected mesh (no open gap); displacement gradient across the band %.3f (max), at most the head fit\'s own %.3f (p99); '
                  'the band lies between the two fits, up to %.2f mm from each (they differ by %.2f mm p95)' % (hk['target'], hk['band_gradient'], hk['head_gradient'], hk['seam_gap_mm'], hk['seam_mismatch_p95_mm']),
                  hk['band_gradient'], hk['head_gradient'])
        R['head_hook'] = hk
# ---- male regression (pass rule 1)
if name == 'human-male' and not shipped:
    S = np.load(REF + 'fit_eyes.npz')['V']; d = np.linalg.norm(V - S, axis=1) * 1e3; R['regression'] = {}
    for i, rn in enumerate(RN):
        v = np.unique(Qk[reg == i]); lim = (1.5, 5.0) if rn == 'Head' else (3.0, 12.0)
        R['regression'][rn] = dict(p95=np.percentile(d[v], 95), max=d[v].max())
        check('regression ' + rn, np.percentile(d[v], 95) <= lim[0] and d[v].max() <= lim[1], 'to the shipped fit: p95 %.2f mm, max %.2f mm (limits %.1f, %.0f)' % (np.percentile(d[v], 95), d[v].max(), *lim))
    lv_ = np.concatenate([fe['lid_strip'][0], mirror[fe['lid_strip'][0]], fe['mouth_lower'], fe['mouth_upper']])
    check('regression eyelid and lip loops', np.percentile(d[lv_], 95) <= 1.5 and d[lv_].max() <= 3.0, 'p95 %.2f mm, max %.2f mm (limits 1.5, 3)' % (np.percentile(d[lv_], 95), d[lv_].max()))
    sr = json.load(open(os.path.join(ART, 'bodyfit', 'shipped-male', 'gates', 'report.json')))
    worse = {rn: R['fit_distance'][rn]['fit_to_sculpt_p95'] - sr['fit_distance'][rn]['fit_to_sculpt_p95'] for rn in RN}
    check('regression fit to sculpt vs shipped', max(worse.values()) <= 0.3, 'largest p95 increase over the shipped fit %.2f mm (%s; limit 0.3)' % (max(worse.values()), max(worse, key=worse.get)))
# ---- Blender: self-intersection, face presets, clip frames, review renders
if '--no-blender' not in sys.argv:
    mc = [V[lo_[0]].tolist(), (V[lo_[0]] * MIR).tolist()]
    args = json.dumps(dict(mouth_corners=mc, frames=4, height=c['height']))
    r = subprocess.run([os.path.expanduser('~/dev/blender-5.3/blender'), '-b', '--factory-startup', '--python-exit-code', '1', '-P', os.path.join(HERE, 'gates_blender.py'), '--', kit, out, args],
                       capture_output=True, text=True)
    if r.returncode: sys.exit(r.stdout[-3000:] + r.stderr[-3000:])
bg = json.load(open(out + 'blender_gates.json')); R['blender'] = bg
check('self-intersection (rest)', bg['rest']['elsewhere'] <= G['self_intersections_rest'],
      '%d crossing triangle pairs outside the mouth corners, %d at them (limit %d outside); %s' % (bg['rest']['elsewhere'], bg['rest']['mouth_corners'], G['self_intersections_rest'], bg['rest']['where'][:4]), bg['rest']['elsewhere'], G['self_intersections_rest'])
for kname, v in bg['shape_keys'].items():
    lim = G['face_preset_new_crossings'].get(kname, 0)
    check('face preset ' + kname, v['new_crossings'] <= lim and v['flips'] == 0, 'new crossings %d (limit %d), flips %d (limit 0)' % (v['new_crossings'], lim, v['flips']))
tot = sum(sum(v) for v in bg['clips'].values())
if not shipped:
    sr = json.load(open(os.path.join(ART, 'bodyfit', 'shipped-male', 'gates', 'report.json')))['blender']['clips']; stot = sum(sum(v) for v in sr.values())
    lim = stot * G['clip_intersections_vs_male']
    check('clip frames', tot <= lim, '%d non-neighbour crossings over %d frames; shipped male %d (limit %.0f); worst clip %s' % (tot, sum(len(v) for v in bg['clips'].values()), stot, lim, max(bg['clips'], key=lambda k: sum(bg['clips'][k]))), tot, lim)
else:
    check('clip frames', True, '%d non-neighbour crossings over %d frames (the shipped baseline)' % (tot, sum(len(v) for v in bg['clips'].values())), tot, None)
shots = [out + 'review_%s.png' % v for v in ('front', 'side', 'back', 'face')]
if all(os.path.exists(s) for s in shots):
    from PIL import Image
    ims = [Image.open(s).convert('RGB') for s in shots]; h = 700; ims = [im.resize((int(im.width * h / im.height), h)) for im in ims]
    sheet = Image.new('RGB', (sum(im.width for im in ims), h)); x = 0
    for im in ims: sheet.paste(im, (x, 0)); x += im.width
    sheet.save(out + 'sheet.png'); R['sheet'] = out + 'sheet.png'
R['passed'] = all(ch['passed'] for ch in checks)
save_json(out + 'report.json', R)
with open(out + 'report.md', 'w') as f:
    f.write('# Gate report: %s%s\n\nKit: `%s`. Code hash `%s`. **%s** (%d of %d checks pass).\n\n| Gate | Result | Detail |\n| --- | --- | --- |\n'
            % (name, ' (shipped)' if shipped else '', kit, R['code_hash'], 'PASSED' if R['passed'] else 'FAILED', sum(ch['passed'] for ch in checks), len(checks)))
    for ch in checks: f.write('| %s | %s | %s |\n' % (ch['gate'], 'pass' if ch['passed'] else '**FAIL**', ch['detail'].replace('|', '/')))
    if R.get('sheet'): f.write('\nReview sheet: `%s`\n' % R['sheet'])
print('%s: %d of %d checks pass -> %sreport.md' % ('PASSED' if R['passed'] else 'FAILED', sum(ch['passed'] for ch in checks), len(checks), out))
