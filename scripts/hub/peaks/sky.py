"""The dusk sky of `paint_dusk` (crates/arena-textures/src/sky.rs) without its
hills and mist sea: the same noise, colours and banks, with finer torn edges
and light. `old=True` gives the picture as it is in the game."""
import numpy as np, numba as nb
from numba import njit, prange
def _h(c): return np.array([(c >> 16 & 255), (c >> 8 & 255), c & 255], np.float64) / 255
P = np.array([_h(c) for c in (0x5c5b66, 0x4a4954, 0x37363f, 0x8b7a62, 0xf0583a, 0xff8a6e, 0xffc257, 0x111a23, 0x18212c, 0x1e2834, 0x252f3b, 0x3b4452, 0x4f5a6a, 0x5f6b7c, 0x575d72, 0x142545, 0xa86b42)])
OB9, OB8, OB7, SAND4, EMB4, EMB5, GOLD4, N2, N3, N4, N5, N7, N8, N9, ST2, SKY1, WOOD3 = range(17)
ROSE = np.array([.500, .446, .446])      # where the game's picture has a sandy grey that turned olive
SUN = np.array([-.8191520, .1, .4393852]); SUN = SUN / np.linalg.norm(SUN)

@njit(inline='always')
def ss(a, b, x):
    t = (x - a) / (b - a); t = 0. if t < 0 else 1. if t > 1 else t
    return t * t * (3 - 2 * t)
@njit
def _hash(x, y, seed):
    m = np.uint64(0xFFFFFFFF)
    h = ((np.uint64(x & 0xFFFFFFFF) * np.uint64(0x8DA6B343)) & m) ^ ((np.uint64(y & 0xFFFFFFFF) * np.uint64(0xD8163841)) & m) ^ ((np.uint64(seed) * np.uint64(0xCB1AB31F)) & m)
    h ^= h >> np.uint64(13); h = (h * np.uint64(0x85EBCA6B)) & m; h ^= h >> np.uint64(16)
    return float(h & np.uint64(0xFFFFFF)) / 16777216.
@njit
def vnoise(x, y, seed):
    ix = int(np.floor(x)); iy = int(np.floor(y)); fx = x - ix; fy = y - iy
    u = fx * fx * (3 - 2 * fx); v = fy * fy * (3 - 2 * fy)
    a = _hash(ix, iy, seed); b = _hash(ix + 1, iy, seed); c = _hash(ix, iy + 1, seed); d = _hash(ix + 1, iy + 1, seed)
    return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
@njit
def fbm(x, y, o, seed):
    s = 0.; a = .5; t = 0.
    for i in range(o):
        s += vnoise(x, y, seed + i) * a; t += a
        x, y = x * 1.6 - y * 1.2 + 17., x * 1.2 + y * 1.6 + 5.; a *= .5
    return s / t
@njit
def fine(x, y, first, last, seed, gain):
    """Octaves `first`..`last` of the same noise, about 0, a little louder."""
    s = 0.; a = .5
    for i in range(last):
        if i >= first: s += (vnoise(x, y, seed + i) - .5) * a
        x, y = x * 1.6 - y * 1.2 + 17., x * 1.2 + y * 1.6 + 5.
        a *= .5 if i < first else gain
    return s
@njit
def lerp(a, b, t): return a + (b - a) * t
@njit
def mist_of(west):
    return lerp(lerp(P[OB8], P[N9], .45), P[WOOD3], ss(.55, 1., west) * .42)
@njit
def west_of(d):
    l = max((d[0] * d[0] + d[2] * d[2]) ** .5, 1e-4)
    return ss(-.9, 1., (d[0] * SUN[0] + d[2] * SUN[2]) / l / (SUN[0] ** 2 + SUN[2] ** 2) ** .5)

@njit
def sky(d, sharp):      # sharp: 0 as in the game, 1 torn detail, 2 no clouds
    up = d[1]; west = west_of(d); facing = max(d[0] * SUN[0] + d[1] * SUN[1] + d[2] * SUN[2], 0.)
    low = lerp(lerp(lerp(P[OB9], ROSE, ss(.25, .75, west)), P[EMB5], ss(.6, 1., west) * .55), P[GOLD4], facing ** 20 * .6)
    mid = lerp(P[N7], P[ST2], west * .75); high = lerp(P[N3], P[SKY1], .45); c = max(up, 0.)
    col = lerp(lerp(low, mid, ss(.02, .30, c)), high, ss(.18, .80, c))
    wash = fbm(d[0] * 2 + 3, d[2] * 2 + d[1] * 3, 4, 91) - .5
    col = lerp(col, P[N2], min(max(wash * .7, 0.), .3))
    if up > 0 and sharp != 2:
        k = 1.2 / (c + .16); x = d[0] * k; y = d[2] * k
        wx = fbm(x * .6 + 11, y * .6, 3, 57) - .5; wy = fbm(x * .6, y * .6 + 23, 3, 63) - .5
        x, y = x * .8 + y * .35 + wx * 1.1, y * 1.5 - x * .5 + wy * 1.1
        shape = fbm(x, y, 6, 51); fade = ss(.02, .16, up)
        X = x - SUN[0] * .3; Y = y - SUN[2] * .3
        lit = shape - fbm(X, Y, 6, 51); body = lerp(P[N4], P[OB7], .5 + .3 * west)
        glow = lerp(lerp(P[N8], P[EMB4], .5 * west), P[GOLD4], facing ** 5 * .6)
        if not sharp:
            cover = ss(.47, .64, shape) * fade
            warm = ss(-.02, .09, lit) * (1 - ss(.25, .75, up))
            return lerp(col, lerp(body, glow, warm * (.18 + .75 * west * west)), cover * .88)
        # Torn along the wind: fine folds bent by coarser ones, drawn out.
        bx = fbm(x * 3.1 + 5, y * 3.1, 4, 301) - .5; by = fbm(x * 3.1, y * 3.1 + 9, 4, 307) - .5
        xx = x + bx * .16; yy = y + by * .16
        d1 = fine(xx, yy, 2, 11, 51, .60)
        rid = 0.; a = 1.; px = xx * 5.; py = yy * 8.5
        for i in range(6):
            rid += a * (.5 - abs(2 * vnoise(px, py, 331 + i) - 1)); px, py = px * 1.7 - py * 1.1 + 3, px * 1.1 + py * 1.7 + 7; a *= .58
        thick = shape + d1 * .62 + rid * .020
        cover = ss(.485, .60, thick) * fade
        # Light from under and from the sunset's side: broad as before, and on each fold.
        e = .045; fx = xx - SUN[0] * e; fy = yy - SUN[2] * e
        relief = d1 - fine(fx, fy, 2, 10, 51, .60)
        broad = ss(-.02, .09, lit)
        warm = min(max(broad * (.80 + relief * 5.) + relief * 1.2, 0.), 1.15) * (1 - ss(.25, .75, up))
        # Thin edges glow, thick hearts go dark.
        core = ss(.60, .76, thick); warm *= 1.08 - .42 * core
        cc = lerp(body, glow, min(warm * (.18 + .75 * west * west), 1.))
        cc = lerp(cc, P[N3], min(max(.22 * core - relief * 1.6, 0.), .4))
        col = lerp(col, cc, cover * (.80 + .14 * core))
    if sharp == 1: col = lerp(col, mist_of(west), (1 - ss(-.01, .10, up)) * .42)
    return col

@njit
def direction(f, u, v):
    if f == 0: d = np.array([1., -v, -u])
    elif f == 1: d = np.array([-1., -v, u])
    elif f == 2: d = np.array([u, 1., v])
    elif f == 3: d = np.array([u, -1., -v])
    elif f == 4: d = np.array([u, -v, 1.])
    else: d = np.array([-u, -v, -1.])
    return d / (d @ d) ** .5
@njit(parallel=True)
def face(f, n, sharp):
    o = np.empty((n, n, 3), np.float32)
    for y in prange(n):
        for x in range(n):
            o[y, x] = sky(direction(f, (x + .5) / n * 2 - 1, (y + .5) / n * 2 - 1), sharp)
    return o
def dirs(f, n):
    t = (np.arange(n) + .5) / n * 2 - 1; u, v = np.meshgrid(t, t); o = np.ones_like(u)
    d = np.stack([(o, -v, -u), (-o, -v, u), (u, o, v), (u, -o, -v), (u, -v, o), (-u, -v, -o)][f], -1)
    return (d / np.linalg.norm(d, axis=-1, keepdims=True)).astype(np.float32)
def lin(c): return np.where(c <= .04045, c / 12.92, ((np.maximum(c, 0) + .055) / 1.055) ** 2.4)
def srgb(c): c = np.clip(c, 0, 1); return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)
def look(faces, eye, fov, w, h):
    """A flat view into six sRGB faces, `eye` in the game's axes; for tests."""
    import cv2
    f = np.array(eye, float); f /= np.linalg.norm(f); r = np.cross(f, (0, 1, 0)); r /= np.linalg.norm(r); u = np.cross(r, f)
    t = np.tan(np.radians(fov) / 2); X, Y = np.meshgrid(((np.arange(w) + .5) / w * 2 - 1) * t * w / h, (1 - (np.arange(h) + .5) / h * 2) * t)
    d = f + X[..., None] * r + Y[..., None] * u; d = d * (1, 1, -1); n = faces[0].shape[0]
    a = np.abs(d); m = a.argmax(-1); s = np.take_along_axis(d, m[..., None], -1)[..., 0] > 0; k = 1 / a.max(-1)[..., None]; q = d * k; x, y, z = q[..., 0], q[..., 1], q[..., 2]
    out = np.zeros((h, w, 3), np.float32)
    uv = [(-z, -y), (z, -y), (x, z), (x, -z), (x, -y), (-x, -y)]
    for i in range(6):
        sel = (m == i // 2) & (s == (i % 2 == 0))
        if sel.any():
            U, V = uv[i]; im = cv2.remap(faces[i], ((U + 1) / 2 * n - .5).astype(np.float32), ((V + 1) / 2 * n - .5).astype(np.float32), cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
            out[sel] = im[sel]
    return out
