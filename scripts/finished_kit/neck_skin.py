"""Takes the hard colour edges out of the finished female's neck, in place (ADR 0184).

    python neck_skin.py [--kit DIR]      # DIR: a folder with the GLB to change, by default the installed kit

The generated paint left the borders of its own patches on her neck: darker and lighter fields with straight, hard
edges, beside the throat and at the nape. And the head has a picture of its own (`Skin_Head`), painted later, which met
the neck's (`Skin`) with up to 33 of 255 levels between them. Relief and vertex normals were whole.

The neck's colours are found again from the differences between neighbouring texels: all as painted, but for those that
make up a hard border, and none across a seam. What is left over spreads evenly over the neck. Outside the zone (the
collarbones, 12 mm above the jaw's seam, 42 mm behind it, the ears, the top) the paint is held. The throat's cords and
the shadow under the jaw stay, and the fine grain everywhere.

It changes those two pictures and nothing else, written with their own JPEG tables, so texels it leaves alone stay (a
few move by a level or two). It may run before or after the other scripts. A kit it has mended is refused."""
import io
import os
import sys

import cv2
import numpy as np
import scipy.sparse as sp
from PIL import Image, JpegImagePlugin
from scipy import ndimage
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree

from gltfkit import accessor, read_glb
from mend import write
from slim import KIT as INSTALLED, ROOT

LOW, UP, JAW = 1.488, .042, .012      # the neck from this height (m), up to this far beyond the head's seam, less on the jaw
EDGE, WEAK = 7., 3.                    # levels of 255 within REACH texels that make a border, and that continue one
THROAT, AXIS = 46., -.045               # degrees either side of straight ahead, round the neck's middle
CLOTH = 95.                            # darker than this is the top


class Paint:
    """One of the skin's colour pictures: its texels, and where on her each lies."""
    def __init__(self, doc, blob, material):
        self.doc, self.material = doc, material
        index = next(i for i, m in enumerate(doc['materials']) if m['name'] == material)
        texture = doc['materials'][index]['pbrMetallicRoughness']['baseColorTexture']['index']
        self.view = doc['images'][doc['textures'][texture]['source']]['bufferView']
        v = doc['bufferViews'][self.view]
        self.file = Image.open(io.BytesIO(bytes(blob[v.get('byteOffset', 0):][:v['byteLength']])))
        self.colour = np.asarray(self.file.convert('RGB'), np.float32)
        n = self.size = len(self.colour)
        self.place, self.normal, self.ear = np.full((n, n, 3), np.nan, np.float32), np.zeros((n, n, 3), np.float32), np.zeros((n, n), np.float32)
        self.used = np.zeros((n, n), bool)
        get = lambda i: accessor(doc, blob, i).astype(float)
        for mesh in (doc['meshes'][q['mesh']] for q in doc['nodes'] if q.get('name', '').startswith('Body_') and 'mesh' in q):
            for p in mesh['primitives']:
                if p['material'] != index:
                    continue
                V, N, uv = (get(p['attributes'][k]) for k in ('POSITION', 'NORMAL', 'TEXCOORD_0'))
                names = mesh.get('extras', {}).get('targetNames', [])
                fold = np.zeros(len(V))
                if 'EarFold' in names:
                    fold = (np.abs(get(p['targets'][names.index('EarFold')]['POSITION'])).max(1) > 1e-5).astype(float)
                self.lay(V, N, fold, uv * n - .5, accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3))
        self.on = np.isfinite(self.place[..., 0])

    def lay(self, V, N, fold, uv, F):
        for t in F:
            a, b, c = uv[t]
            m = np.array([b - a, c - a]).T
            if abs(np.linalg.det(m)) < 1e-9:
                continue
            lo = np.maximum(np.floor(uv[t].min(0)).astype(int), 0)
            hi = np.minimum(np.ceil(uv[t].max(0)).astype(int) + 1, self.size)
            x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
            w = np.einsum('ij,xyj->xyi', np.linalg.inv(m), np.stack([x, y], -1) - a)
            w = np.concatenate([1 - w.sum(-1, keepdims=True), w], -1)
            ok = (w > -1e-6).all(-1)
            if V[t, 1].max() < 1.3:                                          # only that it is hers
                self.place[y[ok], x[ok]] = 0
                continue
            self.place[y[ok], x[ok]] = w[ok] @ V[t]
            self.normal[y[ok], x[ok]] = w[ok] @ N[t]
            self.ear[y[ok], x[ok]] = w[ok] @ fold[t]

    def zone(self, far):
        """The neck's texels, those free to change, and how strong a border runs through each. `far`: from the head's seam (m)."""
        P, skin = self.place, self.on & (self.colour.max(2) > CLOTH)
        skin = ~ndimage.binary_dilation(self.on & ~skin, iterations=2) & skin
        skin &= np.nan_to_num(P[..., 1]) > LOW - .02
        if self.material == 'Skin':
            free = skin & (P[..., 1] > LOW) & (np.abs(P[..., 0]) < .12)
        else:
            # Behind the jaw as far as UP; before it only its underside and a narrow strip.
            jaw = (P[..., 2] > -.012) & (self.normal[..., 1] > -.35)
            free = skin & (far < np.where(jaw, JAW, UP)) & (self.ear < .01)
        i = ndimage.distance_transform_edt(~skin, return_distances=False, return_indices=True)
        self.soft = cv2.GaussianBlur(self.colour[i[0], i[1]], (0, 0), 1.3)
        step = np.max([np.abs(np.roll(self.soft, -2, k) - np.roll(self.soft, 2, k)).max(2) for k in (0, 1)], 0)
        piece, n = ndimage.label((step > WEAK) & skin, np.ones((3, 3)))
        strong = ndimage.maximum(step, piece, np.arange(n + 1)) > EDGE
        strong[0] = False
        self.border = cv2.GaussianBlur(np.where(strong[piece], np.clip((step - WEAK) / (EDGE - WEAK) * 2, 0, 1), 0).astype(np.float32), (0, 0), 1)
        # The throat's cords and the shadow under the jaw are painted well: there only the seam is joined.
        x, _, z = np.moveaxis(np.nan_to_num(P), -1, 0)
        front = np.degrees(np.arctan2(np.abs(x), z - AXIS))
        self.border = np.clip(self.border * 1.5, 0, 1) * np.clip((front - THROAT) / 8, 0, 1)
        return skin, free


def from_seam(paint, seam):
    """How far each texel of the neck and lower head lies from the points `seam` (m)."""
    near = paint.on & (np.nan_to_num(paint.place[..., 1]) > 1.4)
    out = np.full(near.shape, 9.)
    out[near] = cKDTree(seam).query(paint.place[near])[0]
    return out


def repaired(paints, far):
    """The colours of the neck again from their own differences, but for those at borders, and one across the seams."""
    zones = [p.zone(f) for p, f in zip(paints, far)]
    start, number = 0, []
    for skin, _ in zones:
        k = np.full(skin.shape, -1)
        k[skin] = np.arange(skin.sum()) + start
        start += skin.sum()
        number.append(k)
    a, b, share, wish = [], [], [], []
    for p, k in zip(paints, number):
        for one, two in ((np.s_[:, :-1], np.s_[:, 1:]), (np.s_[:-1], np.s_[1:])):
            both = (k[one] >= 0) & (k[two] >= 0)
            a.append(k[one][both])
            b.append(k[two][both])
            m = np.maximum(p.border[one], p.border[two])[both][:, None]
            wish.append((p.colour[two] - p.colour[one])[both] - m * (p.soft[two] - p.soft[one])[both])
            length = np.linalg.norm(p.place[two][both] - p.place[one][both], axis=1)
            share.append(1 / np.maximum(length, 2e-4))
    # Across a seam: each texel on an island's rim and the nearest one on another rim are the same skin.
    rims = [(k >= 0) & (ndimage.uniform_filter(p.on.astype(np.float32), 3) < .999) for p, k in zip(paints, number)]
    P = np.concatenate([p.place[r] for p, r in zip(paints, rims)])
    at = np.concatenate([np.c_[np.argwhere(r), np.full(r.sum(), 1e5 * i)] for i, r in enumerate(rims)])
    ids = np.concatenate([k[r] for k, r in zip(number, rims)])
    d, j = cKDTree(P).query(P, k=24, distance_upper_bound=.0016)
    j = np.minimum(j, len(P) - 1)
    other = np.isfinite(d) & (np.linalg.norm(at[j] - at[:, None], axis=2) > 24)
    has = other.any(1)
    first = j[np.arange(len(j)), other.argmax(1)]
    a.append(ids[has])
    b.append(ids[first[has]])
    wish.append(np.zeros((has.sum(), 3)))
    share.append(np.full(has.sum(), np.median(np.concatenate(share))))
    print(f'{start:,} texels, {has.sum()} of them joined across seams')
    a, b, wish, w = (np.concatenate(x) for x in (a, b, wish, share))
    w /= w.mean()
    free = np.concatenate([f[s] for s, f in zones])
    now = np.concatenate([p.colour[s] for p, (s, _) in zip(paints, zones)]).astype(float)
    D = sp.csr_matrix((np.r_[-np.ones(len(a)), np.ones(len(a))], (np.tile(np.arange(len(a)), 2), np.r_[a, b])), shape=(len(a), start))
    A, W = D[:, free], sp.diags(w)
    left = (A.T @ W @ A + 1e-7 * sp.eye(free.sum())).tocsc()
    new = now.copy()
    new[free] = splu(left).solve(np.asarray(A.T @ W @ (wish - D[:, ~free] @ now[~free]) + 1e-7 * now[free]))
    out, i = [], 0
    for p, (skin, _) in zip(paints, zones):
        c = p.colour.astype(float).copy()
        c[skin] = new[i:i + skin.sum()]
        i += skin.sum()
        out.append(c)
    return out, [f for _, f in zones]


def padded(colour, on, changed, wide=24):
    """The margin round the islands filled with the new colours, for the smaller pictures the engine makes."""
    far, i = ndimage.distance_transform_edt(~on, return_indices=True)
    take = ~on & (far <= wide) & changed[i[0], i[1]]
    colour[take] = colour[i[0], i[1]][take]
    return colour, changed | take


def main():
    folder = sys.argv[sys.argv.index('--kit') + 1] if '--kit' in sys.argv else os.path.join(ROOT, os.path.dirname(INSTALLED))
    path = os.path.join(folder, os.path.basename(INSTALLED))
    doc, blob = read_glb(path)
    extras = doc['asset'].setdefault('extras', {})
    if 'neckSkin' in extras:
        raise SystemExit(f'{path} has the mended neck already')
    paints = body, head = [Paint(doc, blob, m) for m in ('Skin', 'Skin_Head')]
    rim = lambda p: p.place[p.on & (np.nan_to_num(p.place[..., 1]) > 1.4) & (ndimage.uniform_filter(p.on.astype(np.float32), 3) < .999)]
    seam = rim(head)
    seam = seam[cKDTree(rim(body)).query(seam)[0] < .0015]
    new, free = repaired(paints, [from_seam(p, seam) for p in paints])
    views = {}
    for p, c, f in zip(paints, new, free):
        c, touched = padded(c, p.on, f)
        out = io.BytesIO()
        c = np.clip(np.where(touched[..., None], c, p.colour) + .5, 0, 255).astype(np.uint8)
        Image.fromarray(c).save(out, 'JPEG', qtables=p.file.quantization, subsampling=JpegImagePlugin.get_sampling(p.file))
        views[p.view] = out.getvalue()
        back = np.asarray(Image.open(io.BytesIO(out.getvalue())), float)
        off = np.abs(back - p.colour).max(2)
        print(f'{p.material}: {f.sum():,} texels free, moved {off[f].mean():.1f} levels on average, {off[f].max():.0f} at most; '
              f'elsewhere {(off[~touched] > 0).mean():.2%} moved, {off[~touched & ~cv2.dilate(touched.astype(np.uint8), np.ones((33, 33))).astype(bool)].max():.0f} at most')
        skin = p.on & (p.colour.max(2) > CLOTH)
        print('  average of the skin', p.colour[skin].mean(0, dtype=float).round(2), '->', back[skin].mean(0).round(2))
    extras['neckSkin'] = 1
    print(f'{path}: {write(path, doc, blob, views):,} bytes')


if __name__ == '__main__':
    main()
