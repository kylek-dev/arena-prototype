"""The sea of fog as a real volume, marched through on the CPU round the rendered
range, under the dusk sky; writes the six faces of the hub's cube picture.
fog.py RENDERDIR OUT.png SIZE [key=value ...]     (km; x east, y north, z up)"""
import sys, os, time; sys.path.insert(0, os.path.dirname(__file__))
from sky import *; from clouds import cloud_face; import cv2
from pathlib import Path
from PIL import Image
W = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks')
C = dict(level=-.28, swell=.055, puff=1., air=36., low=15., gold=1., cold=1., seed=5, wisps=1., towers=1., only=0.)
S3 = np.array([SUN[0], SUN[2], SUN[1]])

def tile2(n, cells, seed):
    """Tiling noise in -1..1."""
    g = np.random.default_rng(seed).standard_normal((cells, cells)).astype(np.float32)
    g = np.pad(g, 3, mode='wrap'); t = (np.arange(n) + .5) / n * cells + 2.5; x, y = np.meshgrid(t.astype(np.float32), t.astype(np.float32))
    r = cv2.remap(g, x, y, cv2.INTER_CUBIC); k = max(n // cells // 24, 1)      # remap rounds to 1/32 of a cell: smooth the steps
    return cv2.GaussianBlur(np.pad(r, 8 * k, mode='wrap'), (0, 0), 1.5 * k)[8 * k:-8 * k, 8 * k:-8 * k]
def puffs3(n, cells, seed):
    """Tiling round puffs (inverted cell noise), 0..1."""
    r = np.random.default_rng(seed); p = r.random((cells,) * 3 + (3,)); out = np.full((n, n, n), 9., np.float32); t = (np.arange(n) + .5) / n * cells
    i = np.floor(t).astype(int); f = t - i
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            for c in (-1, 0, 1):
                q = p[np.ix_((i + a) % cells, (i + b) % cells, (i + c) % cells)]
                d = (q[..., 0] + a - f[:, None, None]) ** 2 + (q[..., 1] + b - f[None, :, None]) ** 2 + (q[..., 2] + c - f[None, None, :]) ** 2
                out = np.minimum(out, d)
    return np.clip(1 - np.sqrt(out), 0, 1).astype(np.float32)
def puff3(n=128, seed=3): return (puffs3(n, 5, seed) * .56 + puffs3(n, 11, seed + 1) * .29 + puffs3(n, 23, seed + 2) * .15).astype(np.float32)
def puff2(n, cells, seed):
    r = np.random.default_rng(seed); p = r.random((cells, cells, 2)); w = r.random((cells, cells)) * .5 + .5; out = np.zeros((n, n), np.float32); t = (np.arange(n) + .5) / n * cells; i = np.floor(t).astype(int); f = t - i
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            ix = np.ix_((i + a) % cells, (i + b) % cells); q = p[ix]
            d = (q[..., 0] + a - f[:, None]) ** 2 + (q[..., 1] + b - f[None]) ** 2
            out = np.maximum(out, w[ix] * np.sqrt(np.clip(1 - d, 0, 1)))
    return out

@njit(fastmath=True)
def s2(t, x, y):
    n = t.shape[0]; x = (x - np.floor(x)) * n - .5; y = (y - np.floor(y)) * n - .5; i = int(np.floor(x)); j = int(np.floor(y)); fx = x - i; fy = y - j
    i0 = i % n; j0 = j % n; i1 = (i + 1) % n; j1 = (j + 1) % n
    return (t[j0, i0] * (1 - fx) + t[j0, i1] * fx) * (1 - fy) + (t[j1, i0] * (1 - fx) + t[j1, i1] * fx) * fy
@njit(fastmath=True)
def s3(t, x, y, z):
    n = t.shape[0]; x = (x - np.floor(x)) * n; y = (y - np.floor(y)) * n; z = (z - np.floor(z)) * n; i = int(x); j = int(y); k = int(z); fx = x - i; fy = y - j; fz = z - k
    i %= n; j %= n; k %= n; a = (i + 1) % n; b = (j + 1) % n; c = (k + 1) % n
    p = (t[i, j, k] * (1 - fx) + t[a, j, k] * fx) * (1 - fy) + (t[i, b, k] * (1 - fx) + t[a, b, k] * fx) * fy
    q = (t[i, j, c] * (1 - fx) + t[a, j, c] * fx) * (1 - fy) + (t[i, b, c] * (1 - fx) + t[a, b, c] * fx) * fy
    return p * (1 - fz) + q * fz
@njit(fastmath=True)
def smap(m, L, x, y):
    n = m.shape[0]; u = (x + L / 2) / L * n - .5; v = (y + L / 2) / L * n - .5
    u = min(max(u, 0.), n - 1.001); v = min(max(v, 0.), n - 1.001); i = int(u); j = int(v); fx = u - i; fy = v - j
    return (m[j, i] * (1 - fx) + m[j, i + 1] * fx) * (1 - fy) + (m[j + 1, i] * (1 - fx) + m[j + 1, i + 1] * fx) * fy

@njit(fastmath=True)
def smooth(x, y, G, c):
    N2D, HB, L = G[0], G[3], G[5]; X = x + s2(N2D, x / 13. + .3, y / 13.) * .5; Y = y + s2(N2D, x / 13., y / 13. + .6) * .5
    return c[0] + c[1] * (1.1 * s2(N2D, X / 21., Y / 21.) + .55 * s2(N2D, X / 7.3 + .2, Y / 5.1)) + min(max(smap(HB, L, x, y) - c[0] + .30, 0.), .5) * .26
@njit(fastmath=True)
def top(x, y, t, G, c, cheap):
    """Height of the fog's top: slow swells, banks piled on the slopes, heaps on heaps."""
    N2D, P2D, HB, L = G[0], G[1], G[3], G[5]
    wx = s2(N2D, x / 13. + .3, y / 13.) * .5; wy = s2(N2D, x / 13., y / 13. + .6) * .5
    X = x + wx; Y = y + wy
    h = c[0] + c[1] * (1.1 * s2(N2D, X / 21., Y / 21.) + .55 * s2(N2D, X / 7.3 + .2, Y / 5.1))
    h += min(max(smap(HB, L, x, y) - c[0] + .30, 0.), .5) * .26      # banks on the slopes
    p = s2(P2D, X / 9.7, Y / 8.3) * .145
    if not cheap or t < 9: p += s2(P2D, (.80 * X + .6 * Y) / 3.9 + .37, (.8 * Y - .6 * X) / 3.5 + .11) * .082
    if t < 9 and not cheap: p += s2(P2D, (.5 * X - .866 * Y) / 1.55 + .71, (.5 * Y + .866 * X) / 1.45 + .53) * .044
    if t < 3.5: p += s2(P2D, (.94 * X + .34 * Y) / .61 + .21, (.94 * Y - .34 * X) / .57 + .83) * .015 * min((3.5 - t) / 1.5, 1.)
    return h + (p - .124) * c[2]
@njit(fastmath=True)
def shape(x, y, z, t, G, c):
    """How deep under the fog's surface (km, <0 above it), heaps and all, and the plain depth."""
    if t < 5.5:      # stirred in 3D, so that no wall of a trough is a straight curtain
        k = min((5.5 - t) / 2., 1.); q = G[2]
        wx = s3(q, x / .62, y / .62 + .2, z / .50) - .42 + .45 * (s3(q, x / .21 + .5, y / .21, z / .19) - .42); wy = s3(q, x / .62 + .4, y / .62 + .7, z / .50 + .5) - .42 + .45 * (s3(q, x / .21, y / .21 + .3, z / .19 + .5) - .42)
        x += wx * .085 * k; y += wy * .085 * k
    h = top(x, y, t, G, c, False) - z; f = smap(G[6], G[5], x, y); h += f * .030
    if h < -.17: return h, h, f
    e = s3(G[2], x / 1.15, y / 1.15, z / .8) - .42
    if t < 6: e += (s3(G[2], x / .31 + .3, y / .31, z / .24) - .42) * .42
    if t < 3.4: e += (s3(G[2], x / .092, y / .092 + .4, z / .075) - .42) * .15 * min(max((3.4 - t) / .8, 0.), 1.)
    if t < 1.5: e += (s3(G[2], x / .034 + .2, y / .034, z / .030) - .42) * .085 * min(max((1.5 - t) / .6, 0.), 1.)
    if t < .8: e += (s3(G[2], x / .0135 + .2, y / .0135, z / .0125) - .42) * .042 * min(max((.8 - t) / .3, 0.), 1.)
    if t < .6: e += (s3(G[2], x / .0052 + .6, y / .0052, z / .0050) - .42) * .016 * min(max((.6 - t) / .2, 0.), 1.)
    return h + e * .100 * c[2], h, f
@njit(fastmath=True)
def dens(x, y, z, t, G, c):
    q, h, f = shape(x, y, z, t, G, c)
    if h < -.17 and f < .02: return 0., h
    veil = np.exp(min(h, 0.) / .035) * max(s2(G[0], x / 5. + .4, y / 5.) + .35, 0.) * 1.3
    if f >= .02:     # mist drawn up round the towers' feet, in curls
        u = s3(G[2], x / .33 + .2 * s3(G[2], x / .4, y / .4, z / .3), y / .33, z / .27 + .3) + .4 * s3(G[2], x / .11, y / .11, z / .10); veil += min(f, 1.) * np.exp(min(h, 0.) / .040) * max(u - .50, 0.) * 75.
    if q <= 0: return veil, h
    n = min(max((1.3 - t) / .7, 0.), 1.)      # right below, the heaps have a skin: soft fog looked out of focus
    return min(q / (.013 - .009 * n), 1.) * (60. + 190. * n) + veil, h

@njit(parallel=True, fastmath=True)
def march(D, bg, tmax, hit, G, c, amb, sunc, hazec, S, J, warm, phase, do):
    n = D.shape[0]; out = np.empty((n, n, 3), np.float32); L = G[5]
    for j in prange(n):
        for i in range(n):
            out[j, i] = bg[j, i]
            if not do[j, i]: continue
            dx, dy, dz = D[j, i, 0], D[j, i, 1], D[j, i, 2]; col0 = 0.; col1 = 0.; col2 = 0.; T = 1.
            ceil = c[0] + .30; end = tmax[j, i] if hit[j, i] else 60.
            t = .05
            if dz < 0: t = max(t, (ceil) / dz) if ceil < 0 else t
            elif dz < .07 or (hit[j, i] and end < 3.6): t = .9; end = min(end, 14.)       # mist and banks reach a little over the eye's own height
            else: t = 99.
            stp = max(.004, t * .011); t += stp * J[j % J.shape[0], i % J.shape[1]]
            w = warm[j, i]; ph = phase[j, i]; k = 0
            while t < end and T > .012 and k < 900:
                k += 1; x = dx * t; y = dy * t; z = dz * t
                if z < c[0] - .55: break
                a, h = dens(x, y, z, t, G, c); stp = max(.0011, t * .0065) if t < .8 else max(.0045, t * .0065)
                if a <= .02:
                    t += max(stp, min((-h - .17) * .5, stp * 5) if h < -.18 else stp); continue
                # The sun, through the fog and past the peaks.
                tau = 0.; u = .012
                for m in range(6):
                    px = x + S3[0] * u; py = y + S3[1] * u; pz = z + S3[2] * u; hh = top(px, py, t, G, c, True) - pz
                    if hh > 0: tau += min(hh / .02, 1.) * u * .75
                    u *= 2.05
                sh = smap(S, L, x, y); lit = min(max((z - sh) / .06 + .5, 0.), 1.)
                s = (np.exp(-tau * 42.) * .82 + .18 * np.exp(-tau * 5.)) * lit * w * ph
                # Sky light fails in the troughs and under the top.
                ao = np.exp(-max(h, 0.) * 16.); lev = min(max((z - smooth(x, y, G, c) + .10) / .17, 0.), 1.)
                near = min(max((4.8 - t) / 1.6, 0.), 1.); ns = 0.; nz = 1.
                if near < 1.:
                    e = max(.022, t * .006); ch = t > 6.; h0 = top(x, y, t, G, c, ch); gx = (top(x + e, y, t, G, c, ch) - h0) / e; gy = (top(x, y + e, t, G, c, ch) - h0) / e
                    r_ = np.sqrt(1 + gx * gx + gy * gy); ns = (S3[2] - gx * S3[0] - gy * S3[1]) / r_
                if near > 0.:     # near by, the slope of the heaps themselves, in all three directions
                    e = max(.005, t * .011); q0 = shape(x, y, z, t, G, c)[0]; gx = shape(x + e, y, z, t, G, c)[0] - q0; gy = shape(x, y + e, z, t, G, c)[0] - q0; gz = shape(x, y, z + e, t, G, c)[0] - q0
                    r_ = np.sqrt(gx * gx + gy * gy + gz * gz) + 1e-9; n3 = -(gx * S3[0] + gy * S3[1] + gz * S3[2]) / r_; ns = ns * (1 - near) + n3 * near; nz = 1 - near + near * (.80 - .28 * gz / r_)
                s *= min(max(.10 + 2.5 * ns, .02), 1.7)
                ab = min(max(.76 + 1.0 * ns, .40), 1.3) * nz * (.16 + .84 * lev * lev) * (.35 + .65 * ao)
                da = 1 - np.exp(-a * stp); hz = 1 - np.exp(-t / c[3] - t / c[4] * .5)
                r0 = amb[0] * ab + sunc[0] * s; r1 = amb[1] * ab + sunc[1] * s; r2 = amb[2] * ab + sunc[2] * s
                col0 += T * da * (r0 + (hazec[j, i, 0] - r0) * hz); col1 += T * da * (r1 + (hazec[j, i, 1] - r1) * hz); col2 += T * da * (r2 + (hazec[j, i, 2] - r2) * hz)
                T *= 1 - da; t += stp
            if T <= .012: T = 0.
            b = bg[j, i]
            out[j, i, 0] = col0 + T * b[0]; out[j, i, 1] = col1 + T * b[1]; out[j, i, 2] = col2 + T * b[2]
    return out

@njit(parallel=True)
def low_sky(D):
    """The colour of far air this way: the sky just over the horizon."""
    n = D.shape[0]; o = np.empty((n, n, 3), np.float32); w = np.empty((n, n), np.float32)
    for j in prange(n):
        for i in range(n):
            d = np.array([float(D[j, i, 0]), 0., float(D[j, i, 1])]); l = max((d[0] ** 2 + d[2] ** 2) ** .5, 1e-3)
            q = np.array([d[0] / l, .0, d[2] / l]); s = sky(q, False); m = lerp(lerp(P[OB8], P[N9], .45), np.array([.52, .34, .36]), ss(.55, 1., west_of(q)) * .45); o[j, i] = m + (s - m) * .55; w[j, i] = west_of(q)
    return o, w

def ground():
    """All tiles in one map, for what the peaks shade and where the fog piles up."""
    f = W / 'data/ground.npz'; src = sorted((W / 'data').glob('*_f.npz')) + sorted((W / 'data').glob('*_mesh.npz'))
    if f.exists() and f.stat().st_mtime > max([p.stat().st_mtime for p in src] + [(Path(__file__).resolve().parent / 'place.json').stat().st_mtime]): d = np.load(f); return d['H'], d['HB'], d['S'], float(d['L']), d['F']
    import json; L = 60.; n = 3000; ax = ((np.arange(n) + .5) / n * L - L / 2).astype(np.float32); X, Y = np.meshgrid(ax, ax); H = np.full((n, n), -1., np.float32)
    for name, (x, y, a, *small) in ((k, q) for k, q in json.load(open(Path(__file__).resolve().parent / 'place.json')).items() if not k.startswith('spire')):
        if small or not (W / f'data/{name}_f.npz').exists(): continue
        d = np.load(W / f'data/{name}_f.npz'); z = d['z']; l = float(d['L']); m = z.shape[0]; c, s = np.cos(np.radians(a)), np.sin(np.radians(a))
        k = max(1., (L / n) / (l / m)); z = cv2.GaussianBlur(z, (0, 0), k * .5)
        u = ((X - x) * c + (Y - y) * s + l / 2) / l * m - .5; v = (-(X - x) * s + (Y - y) * c + l / 2) / l * m - .5
        H = np.maximum(H, cv2.remap(z, u.astype(np.float32), v.astype(np.float32), cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT, borderValue=-1.))
    HB = cv2.GaussianBlur(np.maximum(H, -.6), (0, 0), .22 / (L / n))      # before the towers: the fog must not bury them
    F = np.zeros((n, n), np.float32)
    for name, (x, y, *_) in json.load(open(Path(__file__).resolve().parent / 'place.json')).items():
        if not name.startswith('spire'): continue
        v = np.load(W / f'data/{name}_mesh.npz')['v']; v = v[v[:, 2] > -.33]; a = np.arctan2(-x, y); c, s = np.cos(a), np.sin(a)
        i = (((v[:, 0] * c - v[:, 1] * s + x) + L / 2) / L * n).astype(int); j = (((v[:, 0] * s + v[:, 1] * c + y) + L / 2) / L * n).astype(int); np.maximum.at(H, (j, i), v[:, 2]); F[j, i] = 1
    F = np.clip(cv2.GaussianBlur(F, (0, 0), .055 / (L / n)) * 1.7, 0, 1.2)
    S = np.full_like(H, -9.); e = S3[2] / np.hypot(S3[0], S3[1]); ux, uy = S3[:2] / np.hypot(S3[0], S3[1])
    ix, iy = np.meshgrid(np.arange(n, dtype=np.float32), np.arange(n, dtype=np.float32)); t = .05
    while t < 16:
        S = np.maximum(S, cv2.remap(H, ix + ux * t / L * n, iy + uy * t / L * n, cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT, borderValue=-1.) - t * e); t *= 1.03; t += .01
    S = cv2.GaussianBlur(S, (0, 0), 2.5); np.savez(f, H=H, HB=HB, S=S, L=L, F=F); return H, HB, S, L, F

def puffs2():
    f = W / 'data/puffs2.npz'
    if not f.exists():
        P = puff2(4096, 9, 11) * .55 + puff2(4096, 21, 12) * .28 + puff2(4096, 47, 13) * .17
        P = cv2.GaussianBlur(np.pad(P, 32, mode='wrap'), (0, 0), 3)[32:-32, 32:-32]
        np.savez(f, P=P.astype(np.float32), N=(tile2(4096, 6, 1) * .7 + tile2(4096, 17, 2) * .3).astype(np.float32))
    d = np.load(f); return d['P'], d['N']
def main(rd, out, n, **o):
    c = {**C, **o}; t0 = time.time(); H, HB, S, L, F = ground()
    if c['towers'] < .5: F = F * 0
    P2, N2 = puffs2()
    G = (N2, P2, puff3(), HB, H, L, F)
    cc = np.array([c['level'], c['swell'], c['puff'], c['air'], c['low']]); J = np.random.default_rng(1).random((512, 512)).astype(np.float32)
    amb = np.array([.066, .088, .134]) * c['cold']; sunc = np.array([.44, .190, .122]) * c['gold']; faces = []
    masks = {}
    for f in range(6):
        if c['only'] and not (Path(rd) / f'face{f}.npz').exists(): continue
        d = dirs(f, n); D = d[..., [0, 2, 1]]            # to x east, y north, z up
        bg = sk0 = lin(cloud_face(f, n, G[2])).astype(np.float32); hz, west = low_sky(D); hz = lin(hz).astype(np.float32); cosg = (D * S3.astype(np.float32)).sum(-1)
        warm = (.27 + .73 * west ** 2.2).astype(np.float32); phase = (.62 + 1.1 * np.clip(cosg, 0, 1) ** 6).astype(np.float32)
        tm = np.full((n, n), 99., np.float32); hit = np.zeros((n, n), bool); p = Path(rd) / f'face{f}.npz'
        if p.exists():
            q = np.load(p); a = q['a'][..., None]; pos = q['pos']; k = np.maximum(a, 1e-3); sun = q['sun'].astype(np.float32) / k; gw = q['glow'].astype(np.float32) / k; sk = q['sky'].astype(np.float32) / k
            bad = (np.abs(pos).sum(-1) < .02); from scipy.ndimage import distance_transform_edt as edt
            ix = edt(bad | (a[..., 0] < .02), return_distances=False, return_indices=True); pos = pos[ix[0], ix[1]]   # an edge pixel whose first ray missed
            t = np.linalg.norm(pos, axis=-1); z = pos[..., 2]; hit = a[..., 0] > .5; tm = np.where(hit, t, 99.).astype(np.float32)
            glow = (np.array([1.15, .43, .20]) * (west[..., None] ** 1.5) + np.array([.30, .125, .125]) * (1 - west[..., None]) * np.maximum(ss_(.15, .95, z), (t < 3.6) * ss_(-.3, .12, z) * .28)[..., None]) * c['gold']
            nor = q['nor'].astype(np.float32)[ix[0], ix[1]]; form = np.clip(.78 + .55 * (nor * np.array([-.36, .91, .2])).sum(-1), .38, 1.35)[..., None]
            n0 = q['nor'].astype(np.float32)[ix[0], ix[1]]; rim = np.clip((n0 * S3).sum(-1) + .14, 0, 1) * west ** 1.5 * np.where(t < 3.6, 4. * np.clip((n0 * S3).sum(-1), 0, 1), ss_(.0, .9, z)); sk = sk * np.where(t < 3.6, 1.45, 1.)[..., None]
            col = sk * rim[..., None] * np.array([.62, .25, .12]) + sun * glow * 1.25; sk = sk * form * (1 + .28 * west[..., None] + .75 * (1 - west[..., None])); col = col + gw * np.where(t < 3.6, .35, 1.)[..., None] * (np.array([.062, .044, .050]) * west[..., None] + np.array([.045, .034, .042]) * (1 - west[..., None])) * c['gold'] + sk * np.clip(sk.mean(-1, keepdims=True) / .75, .25, 1.3) ** .45 * np.array([.062, .082, .124]) * c['cold']
            tower = np.clip((3.6 - t) / .4, 0, 1); tau = t / c['air'] + t / c['low'] * np.exp(-np.maximum(z - c['level'], 0) / .22) * .9 + tower * (.26 + .32 * np.exp(-np.maximum(z - c['level'], 0) / .10))
            edge = (a[..., 0] > .004) & (a[..., 0] < .995); al = a.astype(np.float32)
            h = (1 - np.exp(-tau))[..., None]; hc = hz * .28 + np.array([.080, .083, .116]) * .72 * (.8 + .5 * west[..., None]); col = col * (1 - h) + hc * h
            if c['only']:     # the near towers alone, for their own picture
                m = (a[..., 0] > .5) & (t < 3.6); r = march(D, col.astype(np.float32), t.astype(np.float32), m, G, cc, amb, sunc, hz, S, J, warm, phase, m)
                np.savez(Path(out).with_suffix(f'.{f}.npz'), c=np.where(m[..., None], srgb(r), 0).astype(np.float32), m=m, pos=pos.astype(np.float32)); print('towers', f, int(m.sum()), flush=True); continue
            # An edge pixel is part rock, part what lies behind it: each is marched for itself.
            ok = a[..., 0] > .004; tm = np.where(ok, t, 99.).astype(np.float32); r = march(D, np.where(ok[..., None], col, bg).astype(np.float32), tm, ok, G, cc, amb, sunc, hz, S, J, warm, phase, np.ones((n, n), bool))
            r1 = march(D, bg, tm * 0 + 99, ok & False, G, cc, amb, sunc, hz, S, J, warm, phase, edge); r = np.where(edge[..., None], r1 * (1 - al) + r * al, r)
        else: r = march(D, bg, tm, hit, G, cc, amb, sunc, hz, S, J, warm, phase, np.ones((n, n), bool))
        faces.append(srgb(r).astype(np.float32)); print('face', f, round(time.time() - t0), 's', flush=True)
    if c['only']: return
    print('bad', sum(int(np.isnan(q).sum()) for q in faces)); r = np.random.default_rng(2); px = np.vstack(faces); dith = r.random(px.shape[:2] + (1,)) - r.random(px.shape[:2] + (1,))
    Image.fromarray(np.clip(px * 255 + .5 + dith * .7, 0, 255).astype('uint8')).save(out); return faces
def ss_(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
if __name__ == '__main__': main(sys.argv[1], sys.argv[2], int(sys.argv[3]), **{k: float(v) for k, v in (a.split('=') for a in sys.argv[4:])})
