"""Eroded alpine massifs (original): uplift painted along crest lines, carved by
rivers (stream power, implicit, on a priority-flood order) and held by a slope
limit that differs with the rock. Writes data/<name>.npz: z (km), L (km), pos."""
import sys, time, json, numpy as np, numba as nb, cv2
from numba import njit
from pathlib import Path
CUTS = []; VARY = [0.]   # big gullies carved into the uplift; broad change of rock along a face
OUT = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks') / 'data'

def noise(n, cells, seed, octaves=5, gain=0.5, ridged=False):
    """Fractal gradient-like noise from smooth upsampled random grids."""
    rng = np.random.default_rng(seed); out = np.zeros((n, n), np.float32); a = 1.; tot = 0
    c = cells
    for _ in range(octaves):
        m = int(np.ceil(c)) + 4
        g = rng.standard_normal((m, m)).astype(np.float32)
        ox, oy = rng.random(2)
        xs = (np.arange(n) + .5) / n * c + 1 + ox; ys = (np.arange(n) + .5) / n * c + 1 + oy
        mx, my = np.meshgrid(xs.astype(np.float32), ys.astype(np.float32))
        s = cv2.remap(g, mx, my, cv2.INTER_CUBIC)
        if ridged: s = 1 - 2 * np.abs(s)
        out += a * s; tot += a; a *= gain; c *= 2.03
        if c > n / 2: break
    return out / tot

@njit(cache=True)
def _push(hk, hv, size, k, v):
    i = size
    while i > 0:
        p = (i - 1) >> 1
        if hk[p] <= k: break
        hk[i] = hk[p]; hv[i] = hv[p]; i = p
    hk[i] = k; hv[i] = v
    return size + 1
@njit(cache=True)
def _pop(hk, hv, size):
    k0 = hk[0]; v0 = hv[0]; size -= 1; k = hk[size]; v = hv[size]; i = 0
    while True:
        c = 2 * i + 1
        if c >= size: break
        if c + 1 < size and hk[c + 1] < hk[c]: c += 1
        if hk[c] >= k: break
        hk[i] = hk[c]; hv[i] = hv[c]; i = c
    hk[i] = k; hv[i] = v
    return k0, v0, size

@njit(cache=True)
def erode(z, U, K, talus, dx, dt, steps, m, seed):
    n = z.shape[0]; N = n * n
    dxs = np.array([-1, 0, 1, -1, 1, -1, 0, 1]); dys = np.array([-1, -1, -1, 0, 0, 1, 1, 1])
    dist = np.array([1.41421356, 1, 1.41421356, 1, 1, 1.41421356, 1, 1.41421356]) * dx
    hk = np.empty(N + 8, np.float64); hv = np.empty(N + 8, np.int64)
    order = np.empty(N, np.int64); rec = np.empty(N, np.int64); rd = np.empty(N, np.float64)
    fill = np.empty(N, np.float64); A = np.empty(N, np.float64); zf = z.ravel(); Uf = U.ravel(); Kf = K.ravel(); Tf = talus.ravel()
    np.random.seed(seed)
    for s in range(steps):
        for i in range(N): zf[i] += Uf[i] * dt
        done = np.zeros(N, np.bool_); size = 0; cnt = 0
        for i in range(n):
            for j in (i, (n - 1) * n + i, i * n, i * n + n - 1):
                if not done[j]:
                    done[j] = True; fill[j] = zf[j]; rec[j] = j; rd[j] = dx; size = _push(hk, hv, size, zf[j], j)
        while size > 0:
            k, v, size = _pop(hk, hv, size); order[cnt] = v; cnt += 1
            y = v // n; x = v % n
            if rec[v] != v:                       # steepest way down, a little at random
                best = 0.; 
                for d in range(8):
                    X = x + dxs[d]; Y = y + dys[d]
                    if X < 0 or Y < 0 or X >= n or Y >= n: continue
                    w = Y * n + X
                    if done[w] and fill[w] < k:
                        g = (k - fill[w]) / dist[d] * (0.75 + 0.5 * np.random.random())
                        if g > best: best = g; rec[v] = w; rd[v] = dist[d]
            for d in range(8):
                X = x + dxs[d]; Y = y + dys[d]
                if X < 0 or Y < 0 or X >= n or Y >= n: continue
                w = Y * n + X
                if not done[w]:
                    done[w] = True; rec[w] = v; rd[w] = dist[d]
                    fill[w] = zf[w] if zf[w] > k else k + 1e-9
                    size = _push(hk, hv, size, fill[w], w)
        A[:] = dx * dx
        for c in range(N - 1, -1, -1):
            v = order[c]
            if rec[v] != v: A[rec[v]] += A[v]
        for c in range(N):
            v = order[c]; r = rec[v]
            if r == v: continue
            F = Kf[v] * dt * A[v] ** m / rd[v]
            nz = (zf[v] + F * zf[r]) / (1 + F) if zf[v] > zf[r] else zf[v]
            top = zf[r] + Tf[v] * rd[v]
            zf[v] = nz if nz < top else top
    return A.copy().reshape(n, n)

def crest(n, L, lines, seed, wob):
    """Painted uplift: 1 on the crest lines, falling to 0 at their width."""
    ax = (np.arange(n) + .5) / n * L - L / 2; X, Y = np.meshgrid(ax, ax)
    X = X + noise(n, L / 2.2, seed + 1, 4) * wob; Y = Y + noise(n, L / 2.2, seed + 2, 4) * wob
    U = np.zeros((n, n))
    for pts in lines:
        for (x0, y0, h0, w0), (x1, y1, h1, w1) in zip(pts[:-1], pts[1:]):
            dx, dy = x1 - x0, y1 - y0; t = np.clip(((X - x0) * dx + (Y - y0) * dy) / (dx * dx + dy * dy), 0, 1)
            d = np.hypot(X - x0 - t * dx, Y - y0 - t * dy); w = w0 + t * (w1 - w0); h = h0 + t * (h1 - h0)
            U = np.maximum(U, h * np.clip(1 - d / w, 0, 1) ** 1.25)
    for pts in CUTS:
        c = np.zeros((n, n))
        for (x0, y0, h0, w0), (x1, y1, h1, w1) in zip(pts[:-1], pts[1:]):
            dx, dy = x1 - x0, y1 - y0; t = np.clip(((X - x0) * dx + (Y - y0) * dy) / (dx * dx + dy * dy), 0, 1)
            d = np.hypot(X - x0 - t * dx, Y - y0 - t * dy); w = w0 + t * (w1 - w0); c = np.maximum(c, (h0 + t * (h1 - h0)) * np.clip(1 - d / w, 0, 1) ** .9)
        U = U * (1 - c)
    return U

def build(name, L, lines, top, seed, sizes, steps, talus=(38, 66), wob=.5, k=1.0, base=-.6, lift=1.):
    for _ in range(4):
        z, s, A = grow(name, L, lines, top, seed, sizes, steps, talus, wob, k, base, lift)
        if .88 < s < 1.14: break
        lift *= s ** 1.1
    np.savez(OUT / f'{name}.npz', z=z.astype(np.float32), A=A.astype(np.float32), L=L)
    return z
def grow(name, L, lines, top, seed, sizes, steps, talus, wob, k, base, lift):
    t0 = time.time(); z = None; A = None
    for lvl, (n, st) in enumerate(zip(sizes, steps)):
        U = crest(n, L, lines, seed, wob) * (1 + .22 * noise(n, L * 1.2, seed + 3, 4)) * lift
        e = np.minimum(np.arange(n), n - 1 - np.arange(n)) / n; e = np.clip(e / .07 - .15, 0, 1); U = np.maximum(U, 0) * e[None] * e[:, None]
        rock = noise(n, L * 1.4, seed + 5, 6, .6) + VARY[0] * noise(n, L * .75, seed + 8, 3)
        ang = np.clip(talus[0] + (talus[1] - talus[0]) * (.42 + .42 * rock), talus[0] - 6, talus[1] + 6)
        # Fans at the foot, walls under the crest: a mountain's own hollow line.
        hi = np.clip(U / U.max() / .55, 0, 1); ang = ang * (.62 + .56 * hi ** .8)
        T = np.tan(np.radians(ang)); K = k * np.exp(VARY[0] * .9 * noise(n, L * .9, seed + 9, 3)) * np.exp(.45 * noise(n, L * 1.6, seed + 6, 5, .6))
        dx = L / n
        if z is None: z = U * .05 + rng_small(n, seed) * .004
        else:
            z = cv2.resize(z, (n, n), interpolation=cv2.INTER_CUBIC) + noise(n, n / 7, seed + 20 + lvl, 2) * dx * .30
        z = np.ascontiguousarray(z.astype(np.float64))
        A = erode(z, U, K, T, dx, .05, st, .45, seed + lvl)
        print(name, n, round(time.time() - t0, 1), 's top', round(z.max(), 3), flush=True)
    s = (top - base) / z.max()
    print(name, 'scale', round(s, 2))
    return z * s + base, s, A
def rng_small(n, seed): return np.random.default_rng(seed).random((n, n))

def shade(z, L, az=150, el=25):
    dx = L / z.shape[0]; gy, gx = np.gradient(z, dx); nz = 1 / np.sqrt(1 + gx * gx + gy * gy)
    a, e = np.radians(az), np.radians(el)
    return np.clip((-gx * np.cos(a) * np.cos(e) - gy * np.sin(a) * np.cos(e) + np.sin(e)) * nz, 0, 1)

@njit(cache=True)
def drops(z, count, seed, dx, life=48, inertia=.2, cap=1.6, dep=.2, ero=.10, evap=.03, minslope=.01):
    """Rain: loose drops cut gullies and lay down fans (heights in cells)."""
    n = z.shape[0]; np.random.seed(seed)
    for _ in range(count):
        x = np.random.random() * (n - 3) + 1; y = np.random.random() * (n - 3) + 1
        vx = vy = 0.; v = 1.; w = 1.; s = 0.
        for _ in range(life):
            i = int(x); j = int(y); fx = x - i; fy = y - j
            a = z[j, i]; b = z[j, i + 1]; c = z[j + 1, i]; d = z[j + 1, i + 1]
            gx = (b - a) * (1 - fy) + (d - c) * fy; gy = (c - a) * (1 - fx) + (d - b) * fx
            h = a * (1 - fx) * (1 - fy) + b * fx * (1 - fy) + c * (1 - fx) * fy + d * fx * fy
            vx = vx * inertia - gx * (1 - inertia); vy = vy * inertia - gy * (1 - inertia)
            l = (vx * vx + vy * vy) ** .5
            if l < 1e-9: break
            vx /= l; vy /= l; x += vx; y += vy
            if x < 1 or y < 1 or x >= n - 2 or y >= n - 2: break
            i2 = int(x); j2 = int(y); ux = x - i2; uy = y - j2
            h2 = z[j2, i2] * (1 - ux) * (1 - uy) + z[j2, i2 + 1] * ux * (1 - uy) + z[j2 + 1, i2] * (1 - ux) * uy + z[j2 + 1, i2 + 1] * ux * uy
            dh = h2 - h; carry = max(-dh, minslope) * v * w * cap
            if s > carry or dh > 0:
                q = min(min(dh, s) if dh > 0 else (s - carry) * dep, .12)
                s -= q
            else:
                q = -min(min((carry - s) * ero, -dh * .5), .12)
                s -= q
            z[j, i] += q * (1 - fx) * (1 - fy); z[j, i + 1] += q * fx * (1 - fy)
            z[j + 1, i] += q * (1 - fx) * fy; z[j + 1, i + 1] += q * fx * fy
            v = min((max(v * v - dh * 2, 0.)) ** .5, 4.); w *= 1 - evap

def finish(name, crag=1., seed=1, n_out=None, rain=.6):
    """Crags on the steep faces (broken strata, blocks), then rain gullies."""
    d = np.load(OUT / f'{name}.npz'); z = d['z'].astype(np.float64); L = float(d['L']); n = z.shape[0]
    if n_out and n_out != n: z = cv2.resize(z, (n_out, n_out), interpolation=cv2.INTER_CUBIC); n = n_out
    dx = L / n
    b = cv2.GaussianBlur(z, (0, 0), 1.2); gy, gx = np.gradient(b, dx); sl = np.degrees(np.arctan(np.hypot(gx, gy)))
    steep = np.clip((sl - 33) / 18, 0, 1)
    warp = noise(n, L * 1.5, seed + 1, 5)
    # Strata: tilted beds, some hard, some soft; they show only on steep rock.
    bed = z * 1 + (np.arange(n)[None] * .28 + np.arange(n)[:, None] * .17) * dx + warp * .10
    t = bed / .085; f = t - np.floor(t); st = (np.clip(f / .72, 0, 1) - f)
    t2 = bed / .031; f2 = t2 - np.floor(t2); st = st * .085 + (np.clip(f2 / .7, 0, 1) - f2) * .031 * .8
    hard = np.clip(.5 + 1.3 * noise(n, L * 2.2, seed + 2, 4), 0, 1)
    z = z + crag * steep * st * hard * .9
    # Blocks and buttresses at several sizes.
    for c, a in ((L * 5, .040), (L * 14, .017), (L * 34, .0070), (L * 80, .0032)):
        if c < n / 2.5: z += crag * a * (steep * .85 + .15) * noise(n, c, seed + int(c), 2, .5, True)
    q = z / dx; drops(q, int(n * n * rain), seed, dx); z = q * dx
    # No face steeper than rock stands.
    for _ in range(6):
        for ax in (0, 1):
            lim = 2.9 * dx; d1 = np.diff(z, axis=ax); e = np.clip(np.abs(d1) - lim, 0, None) * np.sign(d1) * .25
            if ax: z[:, :-1] += e; z[:, 1:] -= e
            else: z[:-1] += e; z[1:] -= e
    z = z * .8 + cv2.GaussianBlur(z, (0, 0), .8) * .2
    e = np.minimum(np.arange(n), n - 1 - np.arange(n)) / n; e = np.clip(e / .03 - .1, 0, 1); lo = z[n // 2, 3]; z = np.minimum(z, lo + (z - lo) * e[None] * e[:, None])
    np.savez(OUT / f'{name}_f.npz', z=z.astype(np.float32), L=L); return z
