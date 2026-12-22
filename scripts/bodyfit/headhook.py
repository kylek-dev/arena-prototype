"""The head hook: a separately made head sculpt fitted to the head region and blended over the neck band.
target():  the head target in body work space. 'same' is the body sculpt itself (the no-op test). A head file is
           prepared by prep.py/render_views.py/detect.py/landmarks.py --head (OUT/head/work/), aligned by a similarity
           fit of its face landmarks onto the body's, and cut to the head and upper neck (YAML head_hook.keep_below_eye).
weights(): 1 on the Head region, 0 at and below the neck-base loop, rising over the Neck region by graph distance."""
import collections, json
import numpy as np
from PIL import Image
import lmk


def umeyama(X, Y):
    xm, ym = X.mean(0), Y.mean(0); Xc, Yc = X - xm, Y - ym; U, S, Vt = np.linalg.svd(Yc.T @ Xc / len(X))
    d = np.sign(np.linalg.det(U @ Vt)); R = U @ np.diag([1, 1, d]) @ Vt; s = (S * [1, 1, d]).sum() / (Xc ** 2).sum() * len(X)
    return s, R, ym - s * R @ xm


def target(c, lm, body):
    """body: dict(V, F, img, corner_uv) of the body sculpt. Returns the same keys for the head target, its landmarks
    (an lmk.load-like dict in body space) and alignment numbers."""
    if c['head_target'] == 'same':
        return dict(body, lm=lm, align=np.eye(4), info=dict(target='same', align_residual_mm=0.0, landmarks=0))
    hc = dict(c); hc['work'] = c['out'] + 'head/work/'
    hl = lmk.load(hc)
    ids = [i for i, f in hl['face'].items() if f['used'] and lm['face'].get(i, {}).get('used') and i < 468]
    X = np.array([hl['face'][i]['p'] for i in ids]); Y = np.array([lm['face'][i]['p'] for i in ids])
    s, R, t = umeyama(X, Y)
    for _ in range(3):                                           # drop the worst-agreeing tenth (expression and shape differences)
        r = np.linalg.norm(s * X @ R.T + t - Y, axis=1); ok = r <= np.percentile(r, 90); s, R, t = umeyama(X[ok], Y[ok])
    r = np.linalg.norm(s * X @ R.T + t - Y, axis=1)
    tg = np.load(hc['work'] + 'target.npz'); V = s * tg['V'] @ R.T + t; F = tg['F']
    cut = lm['frame']['head_o'][2] - c['head_hook']['keep_below_eye'] * lm['frame']['head_u']
    keepF = V[F].min(1)[:, 2] > cut
    for f in hl['face'].values():
        if f.get('p') is not None: f['p'] = s * R @ np.asarray(f['p']) + t
    hl['frame'] = lmk.frames(hl['face'], {})
    img = np.asarray(Image.open(hc['work'] + 'basecolor.png').convert('RGB'), np.float32) / 255
    M = np.eye(4); M[:3, :3] = s * R; M[:3, 3] = t                              # prepared head -> body space
    return dict(V=V, F=F[keepF], corner_uv=tg['corner_uv'][keepF], img=img, lm=hl, align=M,
                info=dict(target=c['head_target'], scale=float(s), rotation_deg=float(np.degrees(np.arccos(np.clip((np.trace(R) - 1) / 2, -1, 1)))),
                          align_landmarks=len(ids), align_residual_mm=float(np.median(r) * 1e3), align_residual_p90_mm=float(np.percentile(r, 90) * 1e3), cut_z=float(cut)))


def weights(Q, region, names, neck_loop, nb_):
    nbr = collections.defaultdict(set)
    for q in Q:
        for k in range(4): nbr[q[k]].add(q[(k + 1) % 4]); nbr[q[(k + 1) % 4]].add(q[k])
    def dist(seed):
        d = np.full(nb_, np.inf); front = list(seed); d[front] = 0
        while front:
            nxt = []
            for v in front:
                for u in nbr[v]:
                    if d[u] == np.inf: d[u] = d[v] + 1; nxt.append(u)
            front = nxt
        return d
    head_v = np.unique(Q[region == names.index('Head')]); neck_v = np.unique(Q[region == names.index('Neck')])
    d0 = dist(neck_loop); d1 = dist(head_v)
    w = np.zeros(nb_); w[neck_v] = d0[neck_v] / np.maximum(d0[neck_v] + d1[neck_v], 1e-9); w[head_v] = 1.0; w[neck_loop] = 0.0
    return w * w * (3 - 2 * w)                                   # smooth step across the band
