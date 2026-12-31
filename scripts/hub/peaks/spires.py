"""Near rock towers as true 3D: leaning columns of jointed rock, stepped along
tilted beds, broken block by block, with rubble at the foot. Local axes: x to
the viewer's right, y away from the hub, z up (km). Writes data/<n>_mesh.npz."""
import sys, os, json, time, math, numpy as np; sys.path.insert(0, os.path.dirname(__file__))
from numba import njit, prange
from scipy import ndimage as ni
from skimage.measure import marching_cubes
from pathlib import Path
D = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks') / 'data'
# column: foot x,y,z, head x,y,z, half widths at the foot and head, depth/width, turn of its section
R = {
 # A leaning horn with a split head, a long broken shoulder to the left.
 'spire_a': dict(seed=12, bed=(.34, -.12), box=(.24, .17, -.42, .14), cols=[
   (-.02,0,-.42, .056,.004,.045, .150,.046, .8, .3), (.0,.01,-.42, .086,.012,.072, .130,.034, .8, 1.3),
   (-.085,-.01,-.42, -.045,.0,-.050, .115,.050, .9, .1), (-.14,.0,-.42, -.125,-.005,-.150, .080,.042, 1., .7), (.10,-.02,-.42, .112,-.02,-.120, .090,.040, .9, .5)]),
 # The great one: a broad bastion with a blunt slanted top, steps down to the right.
 'spire_b': dict(seed=18, bed=(-.26, .16), box=(.31, .22, -.42, .21), cols=[
   (-.03,0,-.42, -.052,.0,.112, .165,.082, .9, .2), (.03,.02,-.42, -.005,.02,.058, .150,.060, .8, .8), (.10,-.01,-.42, .066,-.01,.000, .120,.050, .9, .5),
   (.17,-.01,-.42, .150,-.02,-.095, .100,.046, 1., 1.), (-.14,-.02,-.42, -.150,-.02,-.060, .095,.042, .9, .1), (-.21,0,-.42, -.215,0,-.18, .07,.04, 1., .6)]),
 # A stump snapped off flat, a gap, and a lower fang leaning away.
 'spire_c': dict(seed=31, bed=(.14, .22), box=(.27, .18, -.42, .10), cols=[
   (-.06,0,-.42, -.030,.0,.040, .130,.070, .8, .6), (.095,.01,-.42, .125,.01,-.060, .090,.034, .9, .2), (.02,.0,-.42, .035,.0,-.12, .10,.05, 1., .9), (-.16,.0,-.42, -.135,.0,-.10, .085,.045, 1., .3)]),
}
@njit
def hh(i, j, k, s):
    h = (i * 374761393 + j * 668265263 + k * 2147483647 + s * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1103515245) & 0xFFFFFFFF; h ^= h >> 16; h = (h * 1540483477) & 0xFFFFFFFF; h ^= h >> 15
    return (h & 0xFFFFFF) / 16777216.
@njit
def cell(x, y, z, s):
    """The value of the block this point is in, and how near the joint is."""
    i = int(math.floor(x)); j = int(math.floor(y)); k = int(math.floor(z)); b = 9.; b2 = 9.; v = 0.
    for a in range(-1, 2):
        for c in range(-1, 2):
            for e in range(-1, 2):
                I = i + a; J = j + c; K = k + e
                px = I + .5 + .8 * (hh(I, J, K, s) - .5) - x; py = J + .5 + .8 * (hh(I, J, K, s + 1) - .5) - y; pz = K + .5 + .6 * (hh(I, J, K, s + 2) - .5) - z
                d = math.sqrt(px * px + py * py + pz * pz)
                if d < b: b2 = b; b = d; v = hh(I, J, K, s + 3)
                elif d < b2: b2 = d
    return v, b2 - b
@njit
def vn(x, y, z, s):
    i = int(math.floor(x)); j = int(math.floor(y)); k = int(math.floor(z)); fx = x - i; fy = y - j; fz = z - k; r = 0.
    fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy); fz = fz * fz * (3 - 2 * fz)
    for a in range(2):
        for b in range(2):
            for c in range(2): r += (fx if a else 1 - fx) * (fy if b else 1 - fy) * (fz if c else 1 - fz) * hh(i + a, j + b, k + c, s)
    return r - .5
@njit(parallel=True)
def field(xs, ys, zs, cols, bed, seed):
    F = np.empty((len(xs), len(ys), len(zs)), np.float32)
    for a in prange(len(xs)):
        for b in range(len(ys)):
            for c in range(len(zs)):
                x = xs[a]; y = ys[b]; z = zs[c]
                X = x + .016 * vn(x * 9, y * 9, z * 7, seed + 40); Y = y + .016 * vn(x * 9, y * 9, z * 7, seed + 41); Z = z + .02 * vn(x * 8, y * 8, z * 8, seed + 42)
                s = Z + bed[0] * X + bed[1] * Y
                # Beds: hard ones stand out, soft ones lie back.
                q = s / .052 + .7 * vn(x * 5, y * 5, 0., seed + 43); l = math.floor(q); f = q - l
                w = hh(int(l), 0, 0, seed + 50); w2 = hh(int(l) + 1, 0, 0, seed + 50); t = min(max((f - .82) / .18, 0.), 1.); ledge = w + (w2 - w) * t
                q2 = s / .0135; l2 = math.floor(q2); thin = hh(int(l2), 1, 0, seed + 51) - .5
                d = 9.
                for m in range(cols.shape[0]):
                    C = cols[m]; h = (Z - C[2]) / (C[5] - C[2]); hc = min(max(h, 0.), 1.)
                    ox = X - (C[0] + (C[3] - C[0]) * hc); oy = Y - (C[1] + (C[4] - C[1]) * hc); cs = math.cos(C[9]); sn = math.sin(C[9])
                    u = abs(ox * cs + oy * sn); v = abs(-ox * sn + oy * cs) / C[8]
                    r = C[6] + (C[7] - C[6]) * hc ** .8; r *= .90 + .20 * ledge * (1.2 - hc)
                    k = -9.
                    # Seven faces, each its own way round and its own steepness.
                    for e in range(7):
                        az = (e + .75 * hh(m, e, 0, seed + 80)) / 7 * 6.2832 + C[9]; tilt = .13 * (hh(m, e, 1, seed + 81) - .5) * (Z - C[2]) * 1.; out_ = r * (.82 + .36 * hh(m, e, 2, seed + 82))
                        k = max(k, ox * math.cos(az) + oy * math.sin(az) / C[8] - out_ + tilt)
                    # A slanted break for a head.
                    top = (Z - C[5] + (ox * (.45 if m % 2 else -.6) + oy * .3) * .8) * .8
                    top = max(top, Z - C[5] - .020 - .25 * oy)
                    g_ = max(k, top); e_ = max(.022 - abs(d - g_), 0.) / .022; d = min(d, g_) - e_ * e_ * .0055
                # Joints: whole blocks have gone, or stand proud.
                A = X * .94 + Y * .34; B = Y * .94 - X * .34
                v1, g1 = cell(A / .055, B / .055, s / .130, seed); v2, g2 = cell(A / .022 + 7, B / .022, s / .046, seed + 9); v3, g3 = cell(A / .0105, B / .0105 + 3, s / .017, seed + 19)
                d += (v1 - .45) * .026 + (v2 - .5) * .0095 + (v3 - .5) * .0040 + thin * .0030
                d += max(.07 - g1, 0.) * .07 + max(.08 - g2, 0.) * .025
                d += .0035 * vn(x * 60, y * 60, z * 60, seed + 60) + .0025 * vn(x * 150, y * 150, z * 150, seed + 61)
                # Rubble banked at the foot.
                rr = math.sqrt(x * x + 1.5 * y * y); foot = (z + .315 + (rr - .13) * .75 + .05 * vn(x * 14, y * 14, 0., seed + 70)) * .8 + (v2 - .5) * .022 + (v3 - .5) * .009
                F[a, b, c] = min(d, foot)
    return F
def make(n, c=.00125):
    t = time.time(); r = R[n]; bx, by, z0, z1 = r['box']; xs, ys, zs = np.arange(-bx, bx, c), np.arange(-by, by, c), np.arange(z0, z1, c)
    F = field(xs, ys, zs, np.array(r['cols'], float), np.array(r['bed'], float), r['seed'])
    lab, k = ni.label(F < 0); big = np.bincount(lab.ravel())[1:].argmax() + 1; F[(F < 0) & (lab != big)] = c; del lab
    F[0] = F[-1] = c; F[:, 0] = F[:, -1] = c
    G = ni.gaussian_filter(np.clip(F, -6 * c, 6 * c), .65); v, f, _, _ = marching_cubes(G, 0.); at = {}
    occ = (F < 0).astype(np.float32); s = lambda A: ni.map_coordinates(A, v.T, order=1, mode='nearest').astype(np.float32)
    at['hollow'] = (s(ni.gaussian_filter(occ, 3)) - .5) * 1.0; at['basin'] = (s(ni.gaussian_filter(occ, 12)) - .5) * .9
    B = ni.gaussian_filter(occ, 3.5); g = [-s(q) for q in np.gradient(B)]; at['lie'] = np.clip(g[2] / np.sqrt(sum(q * q for q in g) + 1e-12), 0, 1).astype(np.float32)
    v = v * c + [xs[0], ys[0], zs[0]]; np.savez(D / f'{n}_mesh.npz', v=v.astype(np.float32), f=f[:, ::-1].astype(np.int32), cell=c, **at); print(n, len(v), 'top', v[:, 2].max().round(3), round(time.time() - t), 's', flush=True)
if __name__ == '__main__':
    for n in sys.argv[1:] or R: make(n)
