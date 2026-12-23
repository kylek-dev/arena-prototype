"""Builds the female's hairstyles (ADR 0188) from the generated busts, for hair_install.py to install.

    ~/dev/warrior/.venv/bin/python hair_build.py [Waves Mohawk ...] [--to DIR]

A style has three parts, all made from the same picture of its bust (hair_bust.py): the hair that has a body of its own, cut out
where it leaves the scalp and reduced in Blender; the bands that hold it, which keep their own colour; and her scalp with the
rest of the hair painted on it, the hairline and shaved sides among it. -> DIR/<Style>.npz, <Style>.png (grey), <Style>_n.png
(normals), <Style>_s.png (the scalp: grey, and how much of it is hair). DIR is $PITBORN_ART/hair-new/pieces, the busts
as hair_fit.py laid them on her are in $PITBORN_ART/hair-new/work. The kit is only read, for her head."""
import os
import sys

import igl
import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.spatial import cKDTree

from bodies import ART
from hair_bust import MM, Around, Bust, aside, averaging, blender, hairness, lifted, place, reduced, solid, spread, standing
from hair_mesh import Head, by_ear, compact, cut, flipped, normals, parts_of, plane, rims, seen, smooth

HERE = os.path.dirname(os.path.abspath(__file__))
KIT = os.path.join(HERE, '../../assets/characters/kits/meshy-human-female/meshy-human-female.glb')
RAW = ART + '/hair-new/'
LUM = np.array([.2126, .7152, .0722])
GREY = np.array([.80, .80, .78])                         # hairAtlas in web/src/domain/appearance.ts
SUNK, CLEAR = .6, 1.0                                    # mm: how deep the piece's edge goes into the skin, where hair gets a body


class Style:
    res, tris, scalp = 2048, 7000, 1024                  # the picture's side, triangles asked for, the scalp's picture
    colour = 1536                                        # the side of the colour as it goes into the kit
    shaved = ()                                          # a spot on each shaved side
    close = 0                                            # mm: partings up to this wide are closed
    thick = 6.0
    feather, contrast = 2.6, 1.25                        # mm of fine hairs past the hairline; how deep the paint's lights and darks go
    calm = 0                                             # how much of its neighbourhood's light the darkest texel keeps
    slits = 0                                            # mm: gaps between locks up to this wide are filled (hair_bust.solid)
    wisps, low = 12, 1.545                               # mm of thin strands painted past the hairline; where the paint ends below
    replaces = ()                                        # the styles of ADR 0182 whose wearers get this one

    def band(self, b):
        """Above 0 on what holds the hair and is not hair, by its paint."""

    @staticmethod
    def dark(b, there, less, rounds=8, sign=1, even=3):
        """The corners among `there` that are painted darker than `less`, as one even patch."""
        A = averaging(b.F, len(b.V))
        g = np.where(there, np.clip((less - spread(A, b.rgb @ LUM, even)) * sign / .02, -3, 3), -3)
        return spread(A, g, rounds)


class SideShave(Style):
    bust, label, tris = 'sideshave', 'Side shave', 9000
    replaces = ('Bob',)
    shaved, close = ((.075, 0, 1.73),), 5


class Dreads(Style):
    bust, label, tris = 'dreads', 'Dreadlocks', 12600
    slits, feather, contrast, calm = 1.0, 0, 1.0, .8

    def band(self, b):
        cord = np.array([(.097, 1.797), (.115, 1.76), (.128, 1.725), (.15, 1.718), (.172, 1.712)])
        P, near = b.V[:, 1:], np.full(len(b.V), 9.)
        for p, q in zip(cord[:-1], cord[1:]):
            t = np.clip((P - p) @ (q - p) / ((q - p) @ (q - p)), 0, 1)
            near = np.minimum(near, np.linalg.norm(P - p - t[:, None] * (q - p), axis=1))
        return self.dark(b, near < .0105, .292, 10, even=22)


class Waves(Style):
    bust, label, tris = 'waves', 'Long waves', 11800
    replaces = ('LongLoose',)
    colour = 2048


class Shag(Style):
    bust, label, tris = 'shag', 'Shag', 12600
    slits, wisps, contrast, calm = 2.6, 2, .75, .92
    replaces = ('Pixie',)


class Mohawk(Style):
    bust, label, tris = 'mohawk', 'Braided mohawk', 10000
    low = 1.583
    replaces = ('Braid',)
    shaved = (.075, 0, 1.73), (-.075, 0, 1.73)

    def band(self, b):
        x, y, z = b.V.T
        return self.dark(b, (z > 1.512) & (z < 1.550) & (np.abs(x) < .03) & (y > .078), .205, 12)


class HighTail(Style):
    bust, label, tris = 'ponytail', 'High ponytail', 9500
    wisps = 4
    replaces = ('Ponytail',)

    def band(self, b):
        x, y, z = b.V.T
        along = .374 * y + .927 * z                                           # a cuff, leaning back with the tail
        g = np.minimum(along - 1.6655, 1.6898 - along) / .0006
        inside = np.hypot(x, .927 * y - .374 * z + .6115) < .031               # not the tail that falls behind it
        return np.where(inside & (z > 1.75), np.clip(g, -3, 3), -3)


class LowBun(Style):
    bust, label, tris = 'lowbun', 'Low bun', 9500
    replaces = ('Bun', 'Crown')

    def band(self, b):
        x, y, z = b.V.T
        return self.dark(b, (z > 1.61) & (z < 1.67) & (x < -.015) & (x > -.062) & (y > .065), .58, 2, -1)


STYLES = {c.__name__: c for c in (Waves, SideShave, Dreads, Shag, Mohawk, HighTail, LowBun)}


def evened(V, F, rounds=80, rings=6):
    """The cut's edge without its small teeth and bites; the surface behind it goes along."""
    from scipy import sparse
    e = rims(F)
    e = np.concatenate([e, e[:, ::-1]])
    L = sparse.csr_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), shape=(len(V), len(V)))
    r = np.unique(e)
    L = sparse.diags(1 / np.maximum(np.asarray(L.sum(1)).ravel(), 1)) @ L
    X = V.copy()
    for _ in range(rounds):
        X[r] += .5 * ((L @ X)[r] - X[r])
    move, A = np.zeros_like(V), averaging(F, len(V))
    move[r] = X[r] - V[r]
    fixed = move[r].copy()
    for _ in range(rings):
        move = A @ move
        move[r] = fixed
    return V + move


def body(head, b, st):
    """The hair that stands clear of her, its edge sunk into the skin. -> V, F, CUV and the band's value at each corner."""
    band = st.band(b)
    band = np.full(len(b.V), -9.) if band is None else band
    grown = Around().of(ndimage.distance_transform_edt(~natural(head)) * Around(Style.scalp).px, Around().uv(b.V)[0])
    face = (grown > 6) & (b.V[:, 1] < 0) & (b.V[:, 2] < 1.70) & (b.V[:, 2] > 1.52)
    g, d, p = standing(head, b, clear=CLEAR, thick=st.thick, face=face, held=band > -1.5)
    V, F, CUV, d, band = cut(b.V, b.F, b.CUV, g, d, band)
    lab = parts_of(F, len(V))
    area = np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1) / 2
    size = np.bincount(lab, area)[lab]
    keep = size > np.where(np.bincount(lab, V[F][:, :, 2].mean(1) * area)[lab] / size < 1.5, 2.5e-3, 1.2e-4)   # low down: scraps of her top
    most = np.zeros(lab.max() + 1)
    np.maximum.at(most, lab, d[F].max(1))
    keep &= (most[lab] > 4.5) | (band[F].max(1) > 0)                         # her skin in the shade of a lock
    CUV = CUV[keep]
    V, F, d, band = compact(V, F[keep], d, band)
    V = evened(V, F)
    rim = cKDTree(V[np.unique(rims(F))])
    near = smooth(rim.query(V, workers=-1)[0] / MM, 2, 5)
    low = np.where((d < 6) & (near < 1))[0]                                   # down into the skin over the last millimetres
    _, _, C, N = head.nearest(V[low], 'all')
    V[low] -= N * ((CLEAR + SUNK) * (1 - smooth(d[low], CLEAR, CLEAR + 3.5)) * (1 - near[low]) * MM)[:, None]
    V = aside(head, V)
    ok = seen(V, F, head.all[:2], margin=12 if st.slits else 2)
    CUV = CUV[ok]
    V, F, d, band = compact(V, F[ok], d, band)
    return V, F, CUV, band


def edge(head, V, F):
    """The reduced piece without needles, its rim laid evenly under the skin. -> V, F, normals, how near the rim each corner is"""
    lab = parts_of(F, len(V))
    V, F = compact(V, F[np.bincount(lab)[lab] >= 12])
    V, F = compact(V, flipped(V, F))
    r = np.unique(rims(F))
    _, _, C, N = head.nearest(V[r], 'all')
    h = ((V[r] - C) * N).sum(1)
    on = np.linalg.norm(V[r] - C, axis=1) < .003
    V[r[on]] += N[on] * (-SUNK * MM - h[on])[:, None]
    n = normals(V, F)
    on = np.where(on)[0][(n[r[on]] * N[on]).sum(1) > .5]                      # a lock's edge keeps its own
    n[r[on]] = N[on]
    return V, F, n


class Tone:
    """The bust's paint as the grey that hair colours are multiplied with: its lights and darks, evenly lit on average."""

    def __init__(self, lum, contrast=1.25):
        self.mid, self.contrast = lum.mean(), contrast
        self.gain = GREY[0] / self.mid
        for _ in range(40):
            self.gain *= GREY[0] / self(lum).mean()

    def __call__(self, lum):
        g = self.mid * (lum / self.mid) ** self.contrast * self.gain
        g = np.where(g > .90, .90 + .10 * np.tanh((g - .90) / .10), g)
        return np.where(g < .40, .24 + g * .4, g)                             # what no light reached is painted near black: not here


def closest(P, V, F):
    d2, f, C = igl.point_mesh_squared_distance(P, V, F)
    L = igl.barycentric_coordinates_tri(C, V[F[f, 0]], V[F[f, 1]], V[F[f, 2]])
    L[~np.isfinite(L).all(1)] = 1 / 3
    return np.sqrt(d2), f, np.clip(L, 0, 1)


def filled(img, m):
    i = ndimage.distance_transform_edt(~m, return_distances=False, return_indices=True)
    return img[i[0], i[1]]


def paint(b, V, F, UV, dense, res):
    """The piece's own picture: luminance, and which texels are the piece's."""
    from kitlib import raster
    DV, DF, DU = dense
    tid, bary = raster(UV, res)
    m = tid >= 0
    P = np.einsum('nk,nkj->nj', bary[m].astype(float), V[F[tid[m]]])
    _, f, L = closest(P, DV, DF)
    c = b.sample((DU[f] * L[..., None]).sum(1))
    h = hairness(c)
    lum = c @ LUM
    if (h < .9).any():                                                        # skin that shone through takes the next hair's paint
        pick = np.random.default_rng(0).permutation(DF.size)[:600000]
        vc = b.sample(DU.reshape(DF.size, -1)[pick])
        good = hairness(vc) > .97
        pick, vc = pick[good], vc[good]
        X = DV[DF.ravel()[pick]]
        k = h < .97
        d, i = cKDTree(X).query(P[k], k=6)
        w = 1 / np.maximum(d, 1e-4)
        near = ((vc @ LUM)[i] * w).sum(1) / w.sum(1)
        t = smooth(h[k], .6, .97)
        lum[k] = near * (1 - t) + lum[k] * t
    img = np.zeros((res, res), np.float32)
    img[m] = lum
    return img, m


def natural(head):
    """Where hair grows on her head, as a picture of `Around`: the combed hair of the ponytail's bust, without its loose strands."""
    n, path = Style.scalp, RAW + 'work/natural.npy'
    if os.path.exists(path):
        return np.load(path)
    b = Bust(RAW + 'work/ponytail_fit.npz', RAW + 'busts/ponytail_base_color.png', head)
    P, _, _ = ground(head, n)
    _, f, L = closest(P, b.V, b.F)
    a = hairness(b.sample((b.CUV[f] * L[..., None]).sum(1))).reshape(n, n) > .5
    a &= (P[:, 2].reshape(n, n) > 1.55) & (by_ear(plane(P)[0]).reshape(n, n) > 1)
    r = 11 / (2 * Around.WIDEST * 85 / n)
    a = ndimage.distance_transform_edt(a) > r
    lab, _ = ndimage.label(a)
    a = lab == np.bincount(lab[a & (P[:, 2].reshape(n, n) > 1.74)]).argmax()
    a = ndimage.binary_fill_holes(ndimage.distance_transform_edt(~a) < r)
    y, x = (np.mgrid[:n, :n] + .5) / n
    a &= y > .222 + .8 * np.maximum(np.abs(x - .5) - .06, 0)                  # nor their roots, at the forehead
    np.save(path, a)
    return a


def ground(head, n):
    """The points of her skin in a picture of `Around`, row by row. -> points, `Around`, places of the skull's corners in it"""
    A, B = Around(), Around(n)
    SV, SF = head.skull[:2]
    y, x = np.mgrid[:n, :n]
    skin, = A.outer(SV, SF)
    return place(B, A.of(ndimage.gaussian_filter(skin, .8), np.stack([(x + .5) / n, (y + .5) / n], -1))), B, A.uv(SV)[0]


def scalp(head, b, st):
    """Her own scalp, a hair's breadth above the skin, and the picture of the hair on it. -> corners of the skull used, faces, UV,
    luminance and opacity."""
    SV, SF = head.skull[:2]
    n = st.scalp
    y, x = np.mgrid[:n, :n]
    P, B, uv = ground(head, n)
    far, f, L = closest(P, b.V, b.F)
    c = b.sample((b.CUV[f] * L[..., None]).sum(1)).reshape(n, n, 3)
    a, lum, far = hairness(c), c @ LUM, far.reshape(n, n) / MM
    crop = (b.shaved[b.F[f]] * L).sum(1).reshape(n, n)
    mm = 2 * B.WIDEST * 85 / n
    P = P.reshape(n, n, 3)
    ear = by_ear(plane(P.reshape(-1, 3))[0]).reshape(n, n)
    a[(P[..., 2] < st.low) | (np.hypot(x - n / 2, y - n / 2) > n * .49)] = 0
    a[(P[..., 1] < -.02) & (P[..., 2] < 1.60)] = 0                              # her throat's shadow
    a = a * smooth(ear, .93, 1.0)
    if st.close:
        a = np.maximum(a, ndimage.grey_closing(ndimage.gaussian_filter(a, .5 / mm), size=int(st.close / mm)) * (ear > 1.1))
    raw = a
    a = smooth(a, .15, .85)
    # a lock that only passes over her face is not hair on her skin
    ball = lambda m, r: ndimage.distance_transform_edt(~m) < r / mm
    own = natural(head)
    on = own | (far < 2.5)
    on = ~ball(~ball(on, 4), 4) | on
    a = a * ndimage.gaussian_filter((ball(own, st.wisps) & on).astype(float), .4 / mm)
    lum = filled(lum, ndimage.binary_erosion(a > .93, iterations=1) & (lum < .45))
    # under thick hair nothing of it is seen but between two locks: one even shade
    deep = smooth(ndimage.gaussian_filter(np.minimum(far, 9), 1 / mm), 2.5, 5)
    mid = np.median(lum[a > .5])
    lum = lum * (1 - deep) + mid * .72 * deep
    a = np.maximum(a, deep * (a > .05) * smooth(ndimage.distance_transform_edt(own) * mm, 0, 2))
    small, _ = ndimage.label(a > .15)                                         # crumbs, by the ears above all
    a = a * (np.bincount(small.ravel(), minlength=small.max() + 1)[small] * mm * mm > 60)
    if st.feather:                                                            # short fine hairs along the hairline
        u, v = (x + .5) / n - .5, (y + .5) / n - .5
        r, turn = np.hypot(u, v), np.arctan2(v, u)
        rng = np.random.default_rng(5)
        hairs = ndimage.zoom(ndimage.gaussian_filter1d(rng.random((2400, 60)), .6, axis=0), (1, 4), order=1)
        hairs = (hairs - hairs.mean()) / hairs.std()
        long = ndimage.map_coordinates(hairs, [(turn / (2 * np.pi) + .5) * 2399, r * 1.6 * 239], order=1, mode='nearest')
        away, at = ndimage.distance_transform_edt(a < .5, return_indices=True)
        soft = .8 * smooth(1 - away * mm / (st.feather * np.clip(.8 + .3 * long, .3, 1.5)), 0, 1.1) * (ear > 1.02) * (P[..., 2] > st.low)
        soft *= 1 - ndimage.gaussian_filter(crop, 1 / mm)
        lum = np.where(a < .5, lum[at[0], at[1]], lum)
        a = np.maximum(a, soft)
    if st.shaved:                                                             # stubble: as dense as it is painted, in fine specks
        crop = smooth(ndimage.gaussian_filter(crop, .6 / mm), .3, .7)
        raw = raw * ball(own, 8)                                              # not her eyes and brows
        dense = ndimage.gaussian_filter(raw, 3 / mm)
        dense *= smooth(ndimage.gaussian_filter((raw > .15).astype(float), 4 / mm), .2, .95)
        fine = ndimage.gaussian_filter(np.random.default_rng(3).standard_normal((n, n)), .6)
        fine = np.clip(.5 + fine / fine.std() * .25, 0, 1)
        stubble = .64 * smooth(dense - .22 * fine, 0, .72) * (1 - .22 * fine)
        a, lum = a * (1 - crop) + stubble * crop, lum * (1 - crop) + mid * .72 * crop
    rim = smooth(ndimage.distance_transform_edt(a > .6) * mm, .5, 5)
    lum = np.minimum(lum, mid * (.80 + .35 * rim))                            # there the bust's paint is half skin, and bright
    # corners that carry hair
    most = ndimage.maximum_filter(a, 5)
    T = SF[(np.stack([B.of(most, (uv[SF] * np.array(w)[:, None]).sum(1), 0) for w in
                      ((1, 0, 0), (0, 1, 0), (0, 0, 1), (.5, .5, 0), (0, .5, .5), (.5, 0, .5), (1 / 3, 1 / 3, 1 / 3))], 1) > .01).any(1)]
    T = T[(np.linalg.norm(np.ptp(uv[T], 1), axis=1) < .12) & (SV[T][:, :, 2].min(1) > 1.53)]
    used = np.unique(T)
    to = -np.ones(len(SV), int)
    to[used] = np.arange(len(used))
    return used, to[T], uv[used], lum, a


def unwrapped(V, F, N, res):
    """Texture coordinates of each triangle's corners: charts that lie flat, all of one scale."""
    import xatlas
    atlas = xatlas.Atlas()
    atlas.add_mesh((V * 1000).astype(np.float32), F.astype(np.uint32), N.astype(np.float32))
    charts, pack = xatlas.ChartOptions(), xatlas.PackOptions()
    charts.max_cost, charts.normal_deviation_weight, charts.max_iterations = 6, .6, 4
    pack.resolution, pack.padding, pack.bruteForce = res, 6, True
    atlas.generate(charts, pack)
    _, tri, uv = atlas[0]
    assert atlas.atlas_count == 1 and len(tri) == len(F)
    print(f'  {atlas.chart_count} charts, {atlas.utilization:.0%} of the picture')
    return uv[tri]


def build(name, to):
    st = STYLES[name]()
    head = Head(KIT)
    b = lifted(head, Bust(RAW + f'work/{st.bust}_fit.npz', RAW + f'busts/{st.bust}_base_color.png', head, st.shaved))
    if st.slits:
        b = solid(b, st.slits)
        print(f'{name}: made solid, {len(b.F)} triangles', flush=True)
    V, F, CUV, band = body(head, b, st)
    print(f'{name}: dense {len(F)} triangles', flush=True)
    w = RAW + 'work/' + name
    BV, BF = reduced(V, F, 1000000) if len(F) > 1300000 else (V, F)           # the one that is reduced further and baked from
    np.savez(w + '_dense.npz', V=BV, F=BF)
    held = band[F].mean(1) > 0
    parts = []
    for own in (False, True):
        take = held if own else (band[F] < 1.5).any(1)
        if not take.any():
            continue
        PV, PF, pb = compact(V, F[take], band)
        if held.any():                                                        # the hair goes in under the band
            PV = PV + normals(PV, PF) * (np.where(own, .35, -.8 * np.clip(pb + .5, 0, 1)) * MM)[:, None]
        share = held.mean() * 1.5
        parts.append((own, *reduced(PV, PF, int(st.tris * (share if own else 1)) if held.any() else st.tris, .05)))
    LV, LF, LN, kind = [], [], [], []
    for own, PV, PF in parts:
        PV, PF, PN = edge(head, PV, PF)
        LF.append(PF + sum(map(len, LV)))
        LV.append(PV)
        LN.append(PN)
        kind.append(np.full(len(PF), own))
    LV, LF, LN, kind = map(np.concatenate, (LV, LF, LN, kind))
    np.savez(w + '_low0.npz', V=LV, F=LF, N=LN, UV=unwrapped(LV, LF, LN, st.res))
    blender(w + '_dense.npz', w + '_low.npz', w + '_normal.png', '--low', w + '_low0.npz', '--res', st.res)
    low = np.load(w + '_low.npz')
    V2, F2, UV = low['V'], low['F'], low['UV']
    assert len(V2) == len(LV) and (F2 == LF).all()
    img, m = paint(b, V2, F2, UV, (V, F, CUV), st.res)
    if st.calm:                                                               # dashes and pits of dark paint, not whole shades
        mean = lambda g: ndimage.gaussian_filter(np.where(m, g, 0), 3) / np.maximum(ndimage.gaussian_filter(m.astype(float), 3), 1e-3)
        img = np.where(m, np.maximum(img, st.calm * mean(img)), img)
        img = np.where(m, mean(img) + (img - mean(img)) * .6, img)
    tone = Tone(img[m], st.contrast)
    save = lambda g, path: Image.fromarray((np.clip(g, 0, 1) * 255 + .5).astype(np.uint8)).save(path)
    save(filled(tone(img), m)[..., None] * GREY / GREY[0], f'{to}/{name}.png')
    n = np.array(Image.open(w + '_normal.png').convert('RGB'))
    n[(np.linalg.norm(n / 127.5 - 1, axis=2) < .5) | (n[..., 2] < 90)] = 128, 128, 255     # where the bake met nothing
    n = filled(n, m)
    if st.calm:
        n = ndimage.gaussian_filter(n, (2.4, 2.4, 0))                         # the bust's pits, which light turns into specks
    Image.fromarray(n).save(f'{to}/{name}_n.png')
    used, sf, suv, lum, a = scalp(head, b, st)
    grey = np.where(a > .01, tone(lum), GREY[0])
    a = np.round(a * 24) / 24                                                 # fewer steps, a third smaller
    save(np.dstack([np.repeat(np.round(grey * 24)[..., None] / 24, 3, 2) * GREY / GREY[0], a]), f'{to}/{name}_s.png')
    np.savez_compressed(f'{to}/{name}.npz', V=V2, N=LN, F=F2, UV=UV, band=kind, scalp=used, scalp_f=sf, scalp_uv=suv)
    print(f'  {name}: {len(F2)} triangles ({kind.sum()} of bands), {len(sf)} of scalp; the picture is {m.mean():.0%} full', flush=True)


if __name__ == '__main__':
    a = sys.argv[1:]
    to = RAW + 'pieces'
    if '--to' in a:
        i = a.index('--to')
        to = a[i + 1]
        del a[i:i + 2]
    os.makedirs(to, exist_ok=True)
    for name in a or STYLES:
        build(name, to)
