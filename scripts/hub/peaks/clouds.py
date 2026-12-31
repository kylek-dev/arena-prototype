"""The dusk sky's cloud banks as a real layer of cloud, marched through. Where
they lie and how big they are comes from the same noise as `paint_dusk`; its
fine octaves are left out, because that noise is squeezed to one side and drew
every fine fold out into the same long streak. The detail is round 3D noise."""
import numpy as np
from sky import *; from sky import _h
CUT = .582; R0 = 7.6; LOW, HIGH = -.10, .34
@njit(parallel=True)
def plan(n):
    """How far inside a bank each point of the layer lies: <0 outside."""
    o = np.empty((n, n), np.float32)
    for j in prange(n):
        for i in range(n):
            x0 = ((i + .5) / n * 2 - 1) * R0; y0 = ((j + .5) / n * 2 - 1) * R0
            wx = fbm(x0 * .6 + 11, y0 * .6, 3, 57) - .5; wy = fbm(x0 * .6, y0 * .6 + 23, 3, 63) - .5
            x = x0 * .8 + y0 * .35 + wx * 1.1; y = y0 * 1.5 - x0 * .5 + wy * 1.1
            o[j, i] = (fbm(x, y, 3, 51) * .875 + .5 * .125 - CUT) / .10
    return o
@njit(fastmath=True)
def m2(m, x, y):
    n = m.shape[0]; u = (x / R0 + 1) * .5 * n - .5; v = (y / R0 + 1) * .5 * n - .5
    if u < 0 or v < 0 or u > n - 2 or v > n - 2: return -9.
    i = int(u); j = int(v); fx = u - i; fy = v - j
    return (m[j, i] * (1 - fx) + m[j, i + 1] * fx) * (1 - fy) + (m[j + 1, i] * (1 - fx) + m[j + 1, i + 1] * fx) * fy
@njit(fastmath=True)
def t3(t, x, y, z):
    n = t.shape[0]; x = (x - np.floor(x)) * n; y = (y - np.floor(y)) * n; z = (z - np.floor(z)) * n; i = int(x); j = int(y); k = int(z); fx = x - i; fy = y - j; fz = z - k
    fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy); fz = fz * fz * (3 - 2 * fz)
    i %= n; j %= n; k %= n; a = (i + 1) % n; b = (j + 1) % n; c = (k + 1) % n
    p = (t[i, j, k] * (1 - fx) + t[a, j, k] * fx) * (1 - fy) + (t[i, b, k] * (1 - fx) + t[a, b, k] * fx) * fy
    q = (t[i, j, c] * (1 - fx) + t[a, j, c] * fx) * (1 - fy) + (t[i, b, c] * (1 - fx) + t[a, b, c] * fx) * fy
    return p * (1 - fz) + q * fz
@njit(fastmath=True)
def body(x, y, h, M, Q, V, fine_):
    """Density 0..1 at a point of the layer; Q puffs, V soft noise."""
    a = m2(M, x, y)
    if a < -1.4: return 0.
    # Torn: the points themselves are stirred, alike in every direction.
    wx = t3(V, x / 1.9, y / 1.9, h / 1.9) + .5 * t3(V, x / .7 + .3, y / .7, h / .7); wy = t3(V, x / 1.9 + .5, y / 1.9 + .2, h / 1.9) + .5 * t3(V, x / .7, y / .7 + .6, h / .7 + .4)
    X = x + wx * .055; Y = y + wy * .055
    e = (t3(Q, X / 1.9, Y / 1.9, h / 1.5) - .42) * 3.6
    q = min(a, 2.2) * .75 + e
    # Flat below, heaped above.
    q -= max(h - .02, 0.) / .30 * 2.6 + max(-h - .01, 0.) / .09 * 2.6
    if q < -1.3: return 0.
    q += (t3(Q, X / .55 + .3, Y / .55, h / .5) - .42) * 2.1
    if fine_:
        q += (t3(Q, X / .17, Y / .17 + .4, h / .16) - .42) * .95 + t3(V, x / .22, y / .22, h / .22) * .28
        q += (t3(Q, x / .055, y / .055 + .4, h / .055) - .42) * .28
    return min(max(q * .62, 0.), 1.)
@njit(parallel=True, fastmath=True)
def march_sky(D, M, Q, V, J, dens_):
    """For each way: light reaching the eye (0..1 of the glow), how open it lies to the sky, what is left of the sky behind."""
    n = D.shape[0]; o = np.zeros((n, n, 3), np.float32); o[..., 2] = 1.
    l = np.array([SUN[0], -.10, SUN[2]]); l /= (l @ l) ** .5; f = np.array([.02, .05, .10, .19, .34])
    for j in prange(n):
        for i in range(n):
            up = D[j, i, 1]
            if up < .012: continue
            g = 1. / (up + .16); N = 56; dh = (HIGH - LOW) / N; T = 1.; L = 0.; A = 0.; ds = dh * min(g, 3.2)
            for k in range(N):
                h = LOW + (k + J[j % 512, i % 512]) * dh; r = (1.2 + h) * g; x = D[j, i, 0] * r; y = D[j, i, 2] * r
                a = body(x, y, h, M, Q, V, True)
                if a <= 0: continue
                tau = 0.; b = 0.
                for m in range(5):
                    tau += body(x + l[0] * f[m], y + l[2] * f[m], h + l[1] * f[m], M, Q, V, m < 2) * (f[m] - b); b = f[m]
                s = .72 * np.exp(-tau * dens_ * .85) + .28 * np.exp(-tau * dens_ * .16)
                w = T * (1 - np.exp(-a * dens_ * ds)); L += w * s; A += w * min(max(.45 + (h + .05) / .3 * .55 - a * .25, .1), 1.); T *= np.exp(-a * dens_ * ds)
                if T < .01: break
            o[j, i, 0] = L; o[j, i, 1] = A; o[j, i, 2] = T
    return o
@njit(parallel=True)
def paint(D, C):
    n = D.shape[0]; o = np.empty((n, n, 3), np.float32)
    for j in prange(n):
        for i in range(n):
            d = np.array([float(D[j, i, 0]), float(D[j, i, 1]), float(D[j, i, 2])]); up = d[1]; west = west_of(d); col = sky(d, 2); a = 1 - C[j, i, 2]
            if a > .001:
                facing = max(d[0] * SUN[0] + d[1] * SUN[1] + d[2] * SUN[2], 0.); fade = ss(.02, .16, up); L = C[j, i, 0] / a; A = C[j, i, 1] / a
                bod = lerp(P[N4], P[OB7], .5 + .3 * west); glow = lerp(lerp(P[N8], P[EMB4], .5 * west), P[GOLD4], facing ** 5 * .6)
                warm = min(max(L * 1.75 - .10, 0.), 1.25) * (1 - ss(.25, .75, up))
                cc = lerp(bod * (.62 + .60 * A), glow * (.86 + .22 * L), min(warm * (.18 + .75 * west * west), 1.))
                col = lerp(col, cc, a * fade * .92)
            o[j, i] = lerp(col, mist_of(west), (1 - ss(-.01, .10, up)) * .42)
    return o
_K = {}
def cloud_face(f, n, puff, dens_=26.):
    if not _K:
        r = np.random.default_rng(8); V = np.zeros((128,) * 3, np.float32)
        from scipy.ndimage import zoom
        for c, a in ((8, 1.), (16, .5), (32, .25)):
            g = r.standard_normal((c,) * 3); g = np.pad(g, 3, mode='wrap'); k = 128 // c; V += zoom(g, k, order=3, mode='grid-wrap', grid_mode=True)[3 * k:-3 * k, 3 * k:-3 * k, 3 * k:-3 * k] * a
        _K.update(M=plan(4096), V=V, J=r.random((512, 512)).astype(np.float32), Q=puff)
    D = dirs(f, n)
    return paint(D, march_sky(D, _K['M'], _K['Q'], _K['V'], _K['J'], dens_))
if __name__ == '__main__':
    import sys, cv2, time; from fog import puff3
    t = time.time(); n = int(sys.argv[2]); F = [cloud_face(f, n, puff3()) for f in range(6)]; print(time.time() - t)
    v = [look(F, e, 60, 1000, 640) for e in ((-55, 2, 35), (-60, 35, 25), (-60, 25, -20), (80, 25, 5))]
    cv2.imwrite(sys.argv[1], (np.vstack([np.hstack(v[:2]), np.hstack(v[2:])])[..., ::-1] * 255).clip(0, 255).astype('uint8'))
