"""Step 1: the sculpt in work space (scaled to the YAML height, soles at z = 0, centred in x), welded, with
its paint per vertex.  python prep.py BODY  -> work/target.npz, work/basecolor.png, work/transform.json"""
import sys
import numpy as np
from common import load_config, load_sculpt, sculpt_transform, save_json, FK
sys.path.insert(0, FK)
from kitlib import weld, bilinear      # noqa: E402

c = load_config(sys.argv[1])
if '--head' in sys.argv:            # a separate head sculpt: its own work dir; scaled roughly (top of the head at the
    import os                       # body's height, shoulders about 0.40 m wide), headhook.py aligns it on the landmarks later
    from common import ART
    c['sculpt'] = os.path.join(ART, c['head_target']); c['work'] = c['out'] + 'head/work/'; os.makedirs(c['work'], exist_ok=True)
P, UV, F, img = load_sculpt(c['sculpt'])
s, off = sculpt_transform(P, c['height'])
if '--head' in sys.argv:
    lo_, hi_ = P.min(0), P.max(0); s = 0.40 * c['height'] / 1.77 / (hi_[0] - lo_[0])     # a bust: its shoulders about 0.40 m wide
    off = np.array([-(lo_[0] + hi_[0]) / 2 * s, -(lo_[1] + hi_[1]) / 2 * s, c['height'] - hi_[2] * s])
V = P * s + off
if '--head' in sys.argv:            # the head's own midline to x = 0 (the landmark fusion mirrors left and right about it)
    import igl
    Fd = F[np.isin(F, np.where(V[:, 2] > V[:, 2].max() - 0.6 * np.ptp(V[:, 2]))[0]).all(1)]       # the head and neck, not the bust's shoulders
    Ps = V[np.unique(Fd)][::15]; dx = 0.0
    for it in range(40):                                                    # plane x = dx: midpoints of each point and its mirror twin
        Pm = Ps.copy(); Pm[:, 0] = 2 * dx - Pm[:, 0]; tw = igl.point_mesh_squared_distance(Pm, V, Fd)[2]
        far = np.abs(Ps[:, 0] - tw[:, 0]) > 0.02; dx_new = float(np.median((Ps[far, 0] + tw[far, 0]) / 2))
        if abs(dx_new - dx) < 1e-6: break
        dx = dx_new
    asym = np.linalg.norm(igl.point_mesh_squared_distance(Pm, V, Fd)[2] - Pm, axis=1)
    off = off - np.array([dx, 0, 0]); V = P * s + off
    print('head midline: moved %.2f mm in x (%d iterations); left-right asymmetry about it p50 %.2f, p95 %.2f mm' % (-dx * 1e3, it + 1, np.median(asym) * 1e3, np.percentile(asym, 95) * 1e3))
Vw, Fw, inv, ok = weld(V, F)
tex = np.asarray(img, np.float32) / 255
col = bilinear(tex, UV)
cnt = np.bincount(inv, minlength=len(Vw)).astype(float)
colw = np.stack([np.bincount(inv, col[:, k], len(Vw)) for k in range(3)], 1) / np.maximum(cnt, 1)[:, None]
img.save(c['work'] + 'basecolor.png')
np.savez_compressed(c['work'] + 'target.npz', V=Vw, F=Fw, color=colw.astype(np.float32), corner_uv=UV[F[ok]].astype(np.float32),
                    split_index=F[ok], inv=inv, uv=UV.astype(np.float32))
save_json(c['work'] + 'transform.json', dict(scale=s, offset=off, height=c['height']))
print('sculpt: %d verts -> %d welded, %d tris; scale %.5f offset %s; bounds %s %s' % (len(P), len(Vw), len(Fw), s, off.round(4), Vw.min(0).round(3), Vw.max(0).round(3)))
