"""A generated bust with a hairstyle on it, taken apart: what is hair, and what of it stands clear of her head (ADR 0188).

The busts were generated from her own bald head, so once hair_fit.py has laid one on her, `Bust` only has to take out the last
millimetre: the bust's bare skin is drawn onto hers and the hair goes along. `standing` is the hair that has a body of its
own; what lies closer than that is not cut out but painted on her scalp (`layer`), from the same picture, so the
piece ends in the middle of its own paint and its edge cannot be seen."""
import os
import subprocess

import igl
import numpy as np
from PIL import Image
from scipy import ndimage, sparse
from scipy.spatial import cKDTree

from hair_mesh import by_ear, normals, parts_of, plane, smooth, weld

HERE = os.path.dirname(os.path.abspath(__file__))
BLENDER = os.environ.get('BLENDER', os.path.expanduser('~/dev/blender-5.3/blender'))
MM = 1e-3


def hairness(rgb):
    """0 for her painted skin to 1 for hair: hair is darker, and less red for its lightness."""
    lum = rgb @ np.array([.2126, .7152, .0722])
    red = np.log((rgb[..., 0] + .02) / (rgb[..., 2] + .02))
    return smooth(.45 - lum - (red - .42) * .5, -.075, .06)


def averaging(F, n):
    """A matrix that replaces a value at each corner by the mean over its neighbours and itself."""
    E = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
    A = sparse.coo_matrix((np.ones(len(E)), (E[:, 0], E[:, 1])), shape=(n, n)).tocsr()
    A = ((A + A.T) > 0).astype(np.float32) + sparse.eye(n, dtype=np.float32, format='csr')
    return sparse.diags(1 / np.asarray(A.sum(1)).ravel()) @ A


def spread(A, x, rounds):
    for _ in range(rounds):
        x = A @ x
    return x


class Bust:
    def __init__(self, fit, paint, head, shaved=()):
        d = np.load(fit)
        V, F, ok = weld(d['V'], d['F'], 1e-7)
        self.V, self.F, self.CUV = V, F, d['UV'][d['F'][ok]].astype(np.float32)
        self.tex = np.asarray(Image.open(paint).convert('RGB'), np.float32) / 255
        c = self.sample(self.CUV.reshape(-1, 2))
        n = np.maximum(np.bincount(F.ravel(), minlength=len(V)), 1)
        self.rgb = np.stack([np.bincount(F.ravel(), c[:, k], len(V)) / n for k in range(3)], 1)
        self.hair = hairness(self.rgb)
        self.shaved = np.zeros(len(V), bool)
        self.V = self.V + self.onto(head)
        for _ in range(2 if len(shaved) else 0):                              # shaved sides are her scalp too
            self.shaved = self.close_cropped(head, shaved)
            self.V = self.V + self.onto(head)
        self.V = self.V + self.onto(head, wide=.006, reach=.004)

    def sample(self, uv):
        """The paint at texture coordinates, or, once it has been made solid, at places on the bust as it was."""
        if uv.shape[1] == 3:
            V, F, CUV = self.first
            _, f, C = igl.point_mesh_squared_distance(uv.astype(float), V, F)
            L = igl.barycentric_coordinates_tri(C, V[F[f, 0]], V[F[f, 1]], V[F[f, 2]])
            uv = (CUV[f] * np.clip(np.nan_to_num(L, nan=1 / 3), 0, 1)[..., None]).sum(1)
        h, w = self.tex.shape[:2]
        x, y = uv[:, 0] % 1 * w - .5, uv[:, 1] % 1 * h - .5
        x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
        fx, fy = (x - x0)[:, None].astype(np.float32), (y - y0)[:, None].astype(np.float32)
        t = lambda i, j: self.tex[j % h, i % w]
        return (t(x0, y0) * (1 - fx) + t(x0 + 1, y0) * fx) * (1 - fy) + (t(x0, y0 + 1) * (1 - fx) + t(x0 + 1, y0 + 1) * fx) * fy

    def close_cropped(self, head, seeds, off=.006):
        """The corners of shaved sides: what lies flat along the skull, round the seeds."""
        V, F = self.V, self.F
        n = len(V)
        near = np.where((V[:, 2] > 1.58))[0]
        _, _, C, skin = head.nearest(V[near])
        A = averaging(F, n)
        N = spread(A, normals(V, F), 12)
        N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9)
        ok = np.zeros(n)
        ok[near] = ((N[near] * skin).sum(1) > .93) & (np.linalg.norm(V[near] - C, axis=1) < off) & (by_ear(plane(V[near])[0]) > 1.02)
        ok = spread(A, ok, 12) > .75
        G = F[ok[F].all(1)]
        lab = parts_of(G, n)
        keep = {lab[np.linalg.norm(V[G].mean(1) - s, axis=1).argmin()] for s in np.array(seeds)}
        out = np.zeros(n)
        out[G[np.isin(lab, list(keep))]] = 1
        return spread(A, out, 14) > .12                                       # as wide as it was before the narrowing

    def onto(self, head, wide=.009, reach=.008):
        """How far every corner moves so that the bust's bare skin lies on hers: even over a centimetre, nothing far off."""
        V = self.V
        rng = np.random.default_rng(0)
        i = np.where(((self.hair < .1) | self.shaved) & (V[:, 2] > 1.50))[0]
        i = rng.choice(i, min(len(i), 60000), replace=False)
        f, L, C, n = head.nearest(V[i])
        N = normals(V, self.F)[i]
        ok = (np.linalg.norm(C - V[i], axis=1) < reach) & ((N * n).sum(1) > .7)
        i, D = i[ok], (C - V[i])[ok]
        cell = np.round(V[i] / .003).astype(int)                              # one point for each 3 mm, so all skin counts alike
        _, k = np.unique(cell, axis=0, return_inverse=True)
        k, m = k.ravel(), k.max() + 1
        mean = lambda a: np.stack([np.bincount(k, a[:, j], m) for j in range(3)], 1) / np.bincount(k, minlength=m)[:, None]
        X, D = mean(V[i]), mean(D)
        d, j = cKDTree(X).query(V, k=48, workers=-1)
        w = np.exp(-(d / wide) ** 2)
        return (D[j] * w[..., None]).sum(1) / (w.sum(1) + .3)[:, None]


def reduced(V, F, tris, clean=0):
    """Blender's edge collapse."""
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        np.savez(t + '/a.npz', V=V, F=F)
        blender(t + '/a.npz', t + '/b.npz', '-', '--reduce', '--tris', tris, *(('--clean', clean) if clean else ()))
        r = np.load(t + '/b.npz')
        return r['V'], r['F']


def blender(*args):
    r = subprocess.run([os.path.join(HERE, '../with-lock.sh'), '--mem', '9G', '--timeout', '900', '--', BLENDER, '-b', '--factory-startup', '-P', os.path.join(HERE, 'hair_low.py'), '--', *map(str, args)],
                       capture_output=True, text=True)
    if r.returncode or 'Error' in r.stdout + r.stderr:
        print(r.stdout[-3000:], r.stderr[-3000:])
        raise SystemExit('blender failed')
    return r.stdout


def grown(ok, F, n, rings):
    for _ in range(rings):
        v = np.zeros(n, bool)
        v[F[ok]] = True
        ok = v[F].any(1)
    return ok


def standing(head, b, clear=1.0, thick=6.0, cloth=.175, even=3, face=None, held=None):
    """Millimetres by which each corner of the bust is hair with a body of its own (negative: skin, clothes, or hair so close
    to the scalp that it is painted). `face`: corners where no hair grows, only passes over; `held`: those of a band."""
    V, F, n = b.V, b.F, len(b.V)
    A = averaging(F, n)
    d2, at, C = igl.point_mesh_squared_distance(V, *head.all[:2])
    within = igl.fast_winding_number_for_meshes(*head.all[:2], V) > .5
    d = np.sqrt(d2) / MM * np.where(within, -1, 1)
    p = spread(A, b.hair, 4)
    lum = spread(A, b.rgb @ np.array([.2126, .7152, .0722]), 4)
    uz, _ = plane(V)
    ear = by_ear(uz) < 1.12
    worn = (V[:, 2] < 1.55) & (lum < cloth)
    worn |= (V[:, 2] < 1.55) & (d < 9) & (p < .35)
    if held is not None:                                                      # a band is as dark as cloth
        worn &= ~held
        p = np.where(held, 1, p)
    g = np.minimum(d - clear, (p - .5) * 6)
    middle = (V[:, 1] < -.03) & (np.abs(V[:, 0]) < .06) & (V[:, 2] < 1.72) & (V[:, 2] > 1.52)
    off = (d > thick) & ~ear & ~worn & (~middle | (p > .2) | (d > 2 * thick)) & ((V[:, 2] > 1.55) | (p > .3))
    g = np.where(off, np.maximum(g, 2), g)
    x = np.abs(V[:, 0])                                                       # her painted eyes and lashes are as dark as hair
    eyes = (x > .010) & (x < .056) & (V[:, 2] > 1.642) & (V[:, 2] < 1.684) & (V[:, 1] < -.03) & (d < 4.5)
    if face is not None:                                                      # her cheek in the shade of a lock that hangs before it
        S, T = head.all[:2]
        out = np.cross(S[T[at, 1]] - S[T[at, 0]], S[T[at, 2]] - S[T[at, 0]])
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-20)
        facing = (spread(A, normals(V, F), 4) * out).sum(1)
        g[face & (d < 2.6) & (facing > .5)] = -4
        g[face & (np.abs(V[:, 0]) > .034) & (d > .4) & (facing < -.2)] = 2    # the lock's own back, whatever its colour
    g[worn | b.shaved | eyes] = -4
    # patches of skin colour inside the hair (the shade in a fold, light on an edge) are hair
    out = np.where((g[F] < 0).all(1))[0]
    lab = parts_of(F[out], n)
    size = np.bincount(lab)
    area = np.linalg.norm(np.cross(V[F[out, 1]] - V[F[out, 0]], V[F[out, 2]] - V[F[out, 0]]), axis=1) / 2
    far = np.zeros(size.shape)
    np.maximum.at(far, lab, d[F[out]].max(1))
    small = (np.bincount(lab, area) < 2.0e-4)[lab] & (far[lab] > clear) & ~eyes[F[out]].any(1)
    g[np.unique(F[out[small]])] = 1.5
    g = spread(A, np.clip(g, -4, 4), even)
    g[eyes] = np.minimum(g[eyes], -1)
    return g, d, p


class Around:
    """The head as seen from a point inside it, laid out flat: distance from the crown's middle is the angle from it. Head and
    combed hair are one value for each spot of it. The scalp's painted layer has its texture coordinates from it."""
    CENTRE, UP, WIDEST = np.array([0, .015, 1.665]), np.array([0, 1, 2.]) / 5 ** .5, np.radians(140)
    SIDE = np.array([1., 0, 0])
    BACK = np.cross(UP, SIDE)                                                 # right-handed: UP, SIDE, BACK

    def __init__(self, size=700):
        self.size = size

    def uv(self, P):
        X = P - self.CENTRE
        r = np.linalg.norm(X, axis=-1)
        a, s, t = X @ self.UP, X @ self.SIDE, X @ self.BACK
        angle = np.arctan2(np.hypot(s, t), a) / self.WIDEST / 2
        turn = np.arctan2(t, s)
        return np.stack([.5 + angle * np.cos(turn), .5 + angle * np.sin(turn)], -1), r

    def of(self, img, uv, order=1):
        n = img.shape[0]
        return ndimage.map_coordinates(img, [np.clip(uv[..., 1] * n - .5, 0, n - 1), np.clip(uv[..., 0] * n - .5, 0, n - 1)], order=order)

    def outer(self, V, F, *values):
        """Pictures of how far out a surface goes, and of corner values there."""
        area = np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1) / 2
        n = np.clip(np.ceil(area / .0004 ** 2).astype(int), 1, 4000)
        f = np.repeat(np.arange(len(F)), n)
        q = np.random.default_rng(0).random((len(f), 2))
        s = np.sqrt(q[:, 0])
        L = np.stack([1 - s, s * (1 - q[:, 1]), s * q[:, 1]], 1)
        uv, r = self.uv(np.einsum('nk,nkj->nj', L, V[F[f]]))
        ok = (uv > 0).all(1) & (uv < 1).all(1)
        x, y = (uv[ok] * self.size).astype(int).T
        o = np.argsort(r[ok])
        out = []
        for v in (r, *[(L * v[F[f]]).sum(1) for v in values]):
            img = np.full((self.size, self.size), np.nan)
            img[y[o], x[o]] = v[ok][o]
            i = ndimage.distance_transform_edt(np.isnan(img), return_distances=False, return_indices=True)
            out.append(img[i[0], i[1]])
        return out

    @property
    def px(self):
        """Millimetres of scalp for a pixel, about."""
        return 2 * self.WIDEST * 85 / self.size


def lifted(head, b, gap=2.4, ears=2.2):
    """Raises hair that lies in her head, where the bust's own skull was smaller than hers, or on an ear that it covers."""
    A = Around()
    band = lambda V: V[:, 2] > 1.54
    skin, = A.outer(*head.skull[:2])
    F = b.F[band(b.V)[b.F].any(1)]
    for _ in range(2):
        out, hair, crop = A.outer(b.V, F, b.hair, b.shaved.astype(float))
        n = A.size
        y, x = np.mgrid[:n, :n]
        full = ndimage.binary_opening(hair > .5, iterations=2) & (crop < .5) & (np.hypot(x - n / 2, y - n / 2) < n * .47)
        inside = ndimage.distance_transform_edt(full) * A.px
        ear = by_ear(plane(place(A, skin))[0]).reshape(n, n) < 1.05
        want = np.where(ear, ears * smooth(inside, 0, 4), gap * smooth(inside, 3, 14))
        lack = np.where(full & (inside > .5), np.maximum(want - (out - skin) / MM, 0), 0)
        lack[lack > 26] = 0
        r = int(round(5 / A.px))
        lack = ndimage.gaussian_filter(ndimage.maximum_filter(lack, 2 * r + 1), r * .8) * smooth(ndimage.gaussian_filter(inside, 2), 0, 4)
        uv, rad = A.uv(b.V)
        ok = band(b.V) & (uv > 0).all(1) & (uv < 1).all(1)
        ok &= rad > A.of(skin, uv) - .020
        up = (b.V - A.CENTRE) / rad[:, None]
        b.V = b.V + up * (A.of(lack, uv) * MM * ok * smooth(b.V[:, 2], 1.545, 1.57))[:, None]
    return b


def solid(b, close, cell=.0008):
    """The bust's outside as one even surface: gaps up to `close` mm wide between two locks are filled. Generated locks are full of
    tunnels and slits, and every one of them costs triangles, tears the paint into another scrap and shows as a hole."""
    from skimage.measure import marching_cubes
    V, F = b.V, b.F
    floor = max(1.37, V[:, 2].min() + .004)
    keep = V[:, 2] > floor - .012
    G = F[keep[F].all(1)]
    lo = V[keep].min(0) - 8 * cell
    shape = np.ceil((V[keep].max(0) + 8 * cell - lo) / cell).astype(int)
    A = V[G]
    n = np.clip(np.ceil(np.linalg.norm(np.cross(A[:, 1] - A[:, 0], A[:, 2] - A[:, 0]), axis=1) / 2 / (cell / 3.2) ** 2).astype(int), 2, 900)
    f = np.repeat(np.arange(len(G)), n)
    r = np.random.default_rng(0).random((len(f), 2))
    q = np.sqrt(r[:, 0])
    P = np.einsum('nk,nkj->nj', np.stack([1 - q, q * (1 - r[:, 1]), q * r[:, 1]], 1), A[f])
    wall = np.zeros(shape, bool)
    wall[tuple(((P - lo) / cell).astype(int).T)] = True
    wall[:, :, :int((floor - lo[2]) / cell)] = True                           # the open bottom of the bust
    r = max(close * MM / 2 / cell, 1.05)
    out = ndimage.distance_transform_edt(~wall).astype(np.float32) > r        # as far as a ball of this size comes from outside
    lab, _ = ndimage.label(out)
    out = lab == lab[-1, -1, -1]
    del lab, wall
    d = ndimage.distance_transform_edt(~out).astype(np.float32) - ndimage.distance_transform_edt(out).astype(np.float32)
    del out
    S, T, _, _ = marching_cubes(ndimage.gaussian_filter(d, .7), r + .2, spacing=(cell,) * 3)
    S = S + lo + cell / 2
    T = T.astype(int)
    if (np.cross(S[T[:, 1]] - S[T[:, 0]], S[T[:, 2]] - S[T[:, 0]]) * S[T[:, 0]]).sum() < 0:
        T = T[:, ::-1]
    lab = parts_of(T, len(S))
    size = np.bincount(lab)
    ok = (size[lab] > 400) & (S[T][:, :, 2].min(1) > floor + .003)
    S, T, _ = weld(S, T[ok], 1e-7)
    M = V[F].mean(1)
    face = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    face /= np.maximum(np.linalg.norm(face, axis=1, keepdims=True), 1e-20)
    tree = cKDTree(M)

    def outside(P, N):
        """The bust's triangle nearest to each point that faces the same way: not the inside of a crack. -> triangle, is there one"""
        _, f, _ = igl.point_mesh_squared_distance(P, V, F)
        ok = (face[f] * N).sum(1) > .35
        no = np.where(~ok)[0]
        _, k = tree.query(P[no], k=24, workers=-1)
        same = (face[k] * N[no][:, None]).sum(2) > .35
        f[no], ok[no] = k[np.arange(len(no)), same.argmax(1)], same.any(1)
        return f, ok
    A = averaging(T, len(S))
    for _ in range(2):                                                        # back onto the locks themselves, evenly
        N = normals(S, T)
        f, ok = outside(S, N)
        move = ((V[F[f, 0]] - S) * face[f]).sum(1) / np.maximum((face[f] * N).sum(1), .35)
        ok &= np.abs(move) < 1.6 * cell
        S = S + N * (spread(A, move * ok, 3) / np.maximum(spread(A, ok.astype(float), 3), .5))[:, None]
    lost = spread(A, 1 - ok.astype(float), 3)[:, None]                        # over cracks, where there was nothing to go back to
    for _ in range(8):
        S = S + (A @ S - S) * np.minimum(lost * 2, 1)
    b.first, b.CUV = (V, F, b.CUV), S[T].astype(np.float32)
    _, f, C = igl.point_mesh_squared_distance(S, V, F)
    i = F[f, np.linalg.norm(V[F[f]] - C[:, None], axis=2).argmin(1)]
    b.rgb, b.hair, b.shaved = b.rgb[i], b.hair[i], b.shaved[i]
    b.V, b.F = S, T
    return b


def place(A, radius):
    """The points of a picture of `Around` with these distances, row by row."""
    n = A.size
    y, x = np.mgrid[:n, :n]
    u, v = (x + .5) / n - .5, (y + .5) / n - .5
    angle, turn = np.hypot(u, v) * 2 * A.WIDEST, np.arctan2(v, u)
    d = np.cos(angle)[..., None] * A.UP + np.sin(angle)[..., None] * (np.cos(turn)[..., None] * A.SIDE + np.sin(turn)[..., None] * A.BACK)
    return (A.CENTRE + d * radius[..., None]).reshape(-1, 3)


def aside(head, V, gap=.0032, reach=.009, below=1.57):
    """Moves hair that hangs off neck, shoulders, back and chest where it touches them, evenly with what is round it."""
    BV, BF = head.all[:2]
    low = np.where(V[:, 2] < below)[0]
    if not len(low):
        return V
    V = V.copy()
    for _ in range(6):
        P = V[low]
        d2, f, C = igl.point_mesh_squared_distance(P, BV, BF)
        within = igl.fast_winding_number_for_meshes(BV, BF, P) > .5
        d = np.sqrt(d2) * np.where(within, -1, 1)
        n = np.where((np.abs(d) > 2e-4)[:, None], (P - C) / np.where(np.abs(d) < 1e-9, 1, d)[:, None], 0)
        want = gap * smooth(below - P[:, 2], 0, .02)
        need = np.clip(want - d, 0, .02)
        if need.max() < 2e-4:
            break
        _, k = np.unique(np.round(P / .003).astype(int), axis=0, return_inverse=True)
        k, m = k.ravel(), k.max() + 1
        size = np.bincount(k, minlength=m)
        mean = lambda a: np.stack([np.bincount(k, a[:, j], m) for j in range(3)], 1) / size[:, None]
        X, D = mean(P), mean(n * need[:, None])
        dd, j = cKDTree(X).query(P, k=40, workers=-1)
        w = np.exp(-(dd / reach) ** 2)
        even = (D[j] * w[..., None]).sum(1) / w.sum(1)[:, None]
        most = np.linalg.norm(D[j], axis=2).max(1)
        size = np.linalg.norm(even, axis=1)
        V[low] = P + even * (np.minimum(most, need.max()) / np.maximum(size, 1e-9))[:, None] * (size > 1e-6)[:, None] * .7
    return V
