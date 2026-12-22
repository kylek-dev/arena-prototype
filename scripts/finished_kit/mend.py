"""Mends a finished kit's shoulders, in place, after build_kit.py and run_hair.sh (ADR 0140).

    python mend.py [human-male] [human-female]

Three faults that only an arm far from the rest pose shows:

- **skin weights**: under the arm and round the shoulder the hold passed from the chest to the arm within a vertex
  or two, so a raised arm stretched some edges ninefold and crushed the faces beside them. The weights are averaged
  along the surface there, most under the arm, fading out over 15 cm.
- **normal map**: the bake left a few hard, clipped texels in each armpit, which light as dents. They are refilled
  from the good ones round them.
- **the painted top** (`keep_top`): its neckline and armholes were painted in the sculpt's pose and frayed. They are
  redrawn on the body as it ships: one smooth curve each, the two armholes alike, with a 10 mm sewn hem.

Running it twice changes nothing more: weights and textures start from the art workspace's masters and from the
weights kept beside them (`work/mend_weights.npz`)."""
import io
import json
import os
import struct
import sys

import cv2
import numpy as np
import scipy.sparse as sp
from PIL import Image
from scipy import ndimage
from scipy.sparse.csgraph import connected_components, dijkstra
from scipy.spatial import cKDTree

from bodies import ART, BODIES
from gltfkit import accessor, read_glb

KITS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../assets/characters/kits')
SIZE = 2048


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Body:
    """The kit's skin, welded across regions and UV seams."""

    def __init__(self, path):
        self.doc, self.bin = read_glb(path)
        doc = self.doc
        self.names = [doc['nodes'][j]['name'] for j in doc['skins'][0]['joints']]
        self.prims = [p for n in doc['nodes'] if n.get('name', '').startswith('Body_') and 'mesh' in n
                      for p in doc['meshes'][n['mesh']]['primitives']]
        get = lambda p, k: accessor(doc, self.bin, p['attributes'][k])
        self.count = [len(get(p, 'POSITION')) for p in self.prims]
        start = np.r_[0, np.cumsum(self.count)]
        position = np.concatenate([get(p, 'POSITION') for p in self.prims]).astype(float)
        faces = np.concatenate([accessor(doc, self.bin, p['indices']).astype(int).reshape(-1, 3) + s
                                for p, s in zip(self.prims, start)])
        _, first, self.weld = np.unique(np.round(position * 1e5).astype(int), axis=0, return_index=True,
                                        return_inverse=True)
        self.weld = self.weld.ravel()
        self.V, f = position[first], self.weld[faces]
        self.T = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
        joints = np.concatenate([get(p, 'JOINTS_0') for p in self.prims]).astype(int)[first]
        weights = np.concatenate([get(p, 'WEIGHTS_0') for p in self.prims]).astype(float)[first]
        self.W = np.zeros((len(first), len(self.names)))
        for k in range(4):
            np.add.at(self.W, (np.arange(len(first)), joints[:, k]), weights[:, k])
        self.W /= self.W.sum(1, keepdims=True)

    def surface(self, size):
        """Where each texel of the body's own material lies on the body (glTF axes; nan off it)."""
        out = np.full((size, size, 3), np.nan)
        for p in self.prims:
            if self.doc['materials'][p['material']]['name'] != 'Skin':
                continue
            at = p['attributes']
            v = accessor(self.doc, self.bin, at['POSITION']).astype(float)
            uv = accessor(self.doc, self.bin, at['TEXCOORD_0']).astype(float) * size - 0.5
            for t in accessor(self.doc, self.bin, p['indices']).astype(int).reshape(-1, 3):
                a, b, c = uv[t]
                m = np.array([b - a, c - a]).T
                if abs(np.linalg.det(m)) < 1e-12:
                    continue
                lo = np.maximum(np.floor(uv[t].min(0)).astype(int) - 1, 0)
                hi = np.minimum(np.ceil(uv[t].max(0)).astype(int) + 2, size)
                x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
                w = np.einsum('ij,xyj->xyi', np.linalg.inv(m), np.stack([x, y], -1) - a)
                w0 = 1 - w.sum(-1)
                ok = (w0 > -.02) & (w[..., 0] > -.02) & (w[..., 1] > -.02)
                out[y[ok], x[ok]] = w0[ok][:, None] * v[t[0]] + w[ok][:, :1] * v[t[1]] + w[ok][:, 1:] * v[t[2]]
        return out


def evened(body):
    """The body's weights with the shoulders evened out, and the two armpits."""
    V, W, names, N = body.V, body.W, body.names, len(body.V)
    e = np.unique(np.sort(np.concatenate([body.T[:, [0, 1]], body.T[:, [1, 2]], body.T[:, [2, 0]]]), 1), axis=0)
    length = np.maximum(np.linalg.norm(V[e[:, 0]] - V[e[:, 1]], axis=1), 1e-4)
    along = sp.coo_matrix((length, (e[:, 0], e[:, 1])), shape=(N, N)).tocsr()
    along = along + along.T
    mean = sp.coo_matrix((1 / np.maximum(length, .004), (e[:, 0], e[:, 1])), shape=(N, N)).tocsr()
    mean = mean + mean.T
    mean = sp.diags(1 / np.asarray(mean.sum(1)).ravel()) @ mean
    held = lambda *joints: W[:, [names.index(j) for j in joints]].sum(1)
    spine = held('spine_01', 'spine_02', 'spine_03')

    def averaged(X, share, rounds):
        share = share[:, None]
        for _ in range(rounds):
            X = X * (1 - .5 * share) + .5 * share * (mean @ X)
        return X
    pits, under, ring = [], np.zeros(N), np.full(N, 9.)
    for s, out in (('l', 1), ('r', -1)):
        arm, collar = held(f'upperarm_{s}'), held(f'clavicle_{s}')
        meet = np.where((arm > .25) & (arm < .75) & (spine > .2) & (V[:, 0] * out > .05))[0]
        pit = meet[np.argsort(V[meet, 1])[:8]]
        pits.append(V[pit].mean(0))
        d = dijkstra(along, indices=pit, min_only=True)
        under = np.maximum(under, 1 - np.clip((d / .16 - .45) / .55, 0, 1))
        round_it = np.where((arm > .35) & (arm < .65) & (spine + held('clavicle_l', 'clavicle_r') > .2))[0]
        ring = np.minimum(ring, dijkstra(along, indices=round_it, min_only=True))
        top = np.where((collar > .4) & (collar < .6) & (V[:, 1] > 1.36))[0]
        if len(top):
            ring = np.minimum(ring, dijkstra(along, indices=top, min_only=True) + .03)
    X = averaged(W, under * under * (3 - 2 * under), 25)
    X = four(X)
    r = 1 - np.clip((ring / .15 - .4) / .6, 0, 1)
    X = averaged(X, r * r * (3 - 2 * r) * np.clip(1 - held('neck_01', 'Head') / .5, 0, 1), 30)
    return four(X), pits


def four(W):
    """At most four joints a vertex, adding up to one."""
    i = np.argsort(-W, 1)[:, :4]
    w = np.take_along_axis(W, i, 1)
    w[w < 1e-4] = 0
    out = np.zeros_like(W)
    np.put_along_axis(out, i, w / w.sum(1, keepdims=True), 1)
    return out


def filled(image, good):
    i = ndimage.distance_transform_edt(~good, return_distances=False, return_indices=True)
    return image[i[0], i[1]]


def unit(n):
    return n / np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-9)


def armpits(normal, where, pits):
    """`normal` with the bake's broken texels in the armpits refilled."""
    there = np.zeros(normal.shape[:2], bool)
    for pit in pits:
        there |= np.linalg.norm(np.nan_to_num(where, nan=9.) - pit, axis=2) < .085
    there = cv2.dilate(there.astype(np.uint8), np.ones((15, 15), np.uint8)) > 0      # the bake's margin as well
    bad = there & (normal[..., 2] < .86)
    bad = cv2.dilate(bad.astype(np.uint8), cv2.getStructuringElement(2, (13, 13))) > 0
    soft = cv2.GaussianBlur(filled(normal, np.isfinite(where[..., 0]) & ~bad), (0, 0), 6)
    soft[..., :2] *= .6
    share = np.maximum(cv2.GaussianBlur(bad.astype(np.float32), (0, 0), 3), bad)[..., None]
    print(f'  normal map: {bad.sum()} texels refilled in the armpits')
    return unit(normal * (1 - share) + soft * share)


def curve(points, order=4):
    """A closed curve through a ragged loop of points, every part of the loop counting the same."""
    middle = points.mean(0)
    plane = np.linalg.svd(points - middle, full_matrices=False)[2][:2]
    x, y = ((points - middle) @ plane.T).T
    angle = np.arctan2(y, x)
    basis = lambda t: np.stack([np.ones_like(t)] + [f(k * t) for k in range(1, order + 1) for f in (np.cos, np.sin)], 1)
    crowd = np.histogram(angle, 36, (-np.pi, np.pi))[0]
    w = 1 / np.maximum(crowd[np.clip(((angle + np.pi) / (2 * np.pi) * 36).astype(int), 0, 35)], 1)
    for _ in range(6):
        r = w[:, None] ** .5
        found = np.linalg.lstsq(basis(angle) * r, points * r, rcond=None)[0]
        off = np.linalg.norm(basis(angle) @ found - points, axis=1)
        w = w / np.maximum(1, off / .004)
    print(f'  hem: the old edge strayed {off.mean() * 1e3:.1f} mm from the new one, 95% {np.quantile(off, .95) * 1e3:.1f} mm')
    return basis(np.linspace(-np.pi, np.pi, 1400, endpoint=False)) @ found


def hem(colour, normal, where, covered):
    """The painted top's neckline and armholes redrawn. `covered`: how much of each texel the old top took."""
    on = np.isfinite(where[..., 0])
    place = np.nan_to_num(where, nan=9.).astype(np.float32)
    top = (covered > .5) & on
    rim = (cv2.dilate(top.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0) & on & ~top & (place[..., 1] > 1.05)
    P = place[rim]
    pairs = cKDTree(P).query_pairs(.008, output_type='ndarray')
    label = connected_components(sp.coo_matrix((np.ones(len(pairs)), (pairs[:, 0], pairs[:, 1])), shape=(len(P),) * 2),
                                 directed=False)[1]
    loops = [P[label == i] for i in np.argsort(-np.bincount(label))[:3]]
    neck = min(loops, key=lambda q: abs(q[:, 0].mean()))
    left, right = (next(q for q in loops if q is not neck and q[:, 0].mean() * s > 0) for s in (1, -1))
    mirror = np.array([-1, 1, 1.])
    arm, collar = curve(np.concatenate([left, right * mirror])), curve(np.concatenate([neck, neck * mirror]))

    # Metres from the nearest new edge along the body, negative on the cloth.
    d = np.full(on.shape, 9., np.float32)
    zone = on & (place[..., 1] > 1.2) & (np.abs(place[..., 0]) < .3)
    X = place[zone]
    for C in (arm, arm * mirror, collar):
        tree = cKDTree(C)
        along = np.roll(C, -3, 0) - np.roll(C, 3, 0)
        along /= np.linalg.norm(along, axis=1, keepdims=True)
        far, j = tree.query(X)
        near, cloth = far < .028, top[zone]
        sides = []
        for s in (False, True):
            k, total, n = near & (cloth == s), np.zeros((len(C), 3)), np.zeros((len(C), 1))
            np.add.at(total, j[k], X[k])
            np.add.at(n, j[k], 1)
            spread = lambda v: ndimage.uniform_filter1d(v, 61, axis=0, mode='wrap')
            sides.append(spread(total) / np.maximum(spread(n), 1e-6))
        out = sides[0] - sides[1]
        out -= (out * along).sum(1, keepdims=True) * along
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        signed = np.sign(((X - C[j]) * out[j]).sum(1)) * far
        now = d[zone]
        k = (far < .03) & (far < np.abs(now))
        now[k] = signed[k]
        d[zone] = now
    # The arm's inside lies near the edge only through the air: a piece that changes sides touches the side it joins.
    for joins, old in ((top, ~top), (~top, top)):
        flips = on & old & (np.abs(d) < .03) & ((d < 0) == (joins is top))
        piece, n = ndimage.label(flips, np.ones((3, 3)))
        if n:
            touches = np.unique(piece[cv2.dilate((joins & on).astype(np.uint8), np.ones((5, 5), np.uint8)) > 0])
            refused = ~np.isin(np.arange(n + 1), touches) | (ndimage.maximum(np.abs(d), piece, np.arange(n + 1)) > .02)
            refused[0] = False
            d[refused[piece]] = 9.
    hit = np.abs(d) < .03

    frayed = cv2.dilate((on & (covered > .02) & (covered < .98)).astype(np.uint8), np.ones((9, 9), np.uint8)) > 0
    skin = cv2.GaussianBlur(filled(colour, on & ~top & (covered < .01) & ~(hit & (d < .009)) & ~frayed), (0, 0), 4)
    weave = filled(colour, on & top & ~(hit & (d > -.016)) & ~frayed)
    plain = cv2.GaussianBlur(weave, (0, 0), 3)
    weave = plain + (weave - plain) * .6
    s, c = ((1 - smooth(d, .008, .016)) * hit)[..., None], ((1 - smooth(-d, .014, .022)) * hit)[..., None]
    flesh = np.where((top & hit)[..., None], skin, colour * (1 - s) + skin * s)
    cloth = np.where(~top[..., None], weave, colour * (1 - c) + weave * c)
    step = [np.where(np.abs(g) < .02, g, 0) for g in np.gradient(np.where(hit, d, np.nan))]
    texel = np.clip(np.nan_to_num(np.hypot(*step), nan=.0005), .0004, .004)            # metres across one, there
    mm, wide = d * 1e3, 1.1e3 * texel

    def line(at, width):                                                              # never thinner than a texel
        return np.minimum(1, width / wide) * np.exp(-((mm - at) / np.maximum(width, wide)) ** 2) * hit
    cloth = cloth * (1 + .22 * (hit & (mm > -10) & (mm <= 0)) * smooth(-mm, 0, 1.2) - .45 * line(-10, .8)
                     - .35 * line(0, .9))[..., None]
    flesh = flesh * (1 - .20 * np.exp(-np.clip(mm, 0, None) / 2.2) * hit)[..., None]
    share = np.where(hit, 1 - smooth(d / texel, -.9, .9), top)[..., None]
    out = np.where((hit & on)[..., None], flesh * (1 - share) + cloth * share, colour)
    margin = ~on & (cv2.dilate((hit & on).astype(np.uint8), np.ones((33, 33), np.uint8)) > 0)
    out = np.where(margin[..., None], filled(out, on), out)

    half = (normal.shape[1], normal.shape[0])
    small = lambda a: cv2.resize(a.astype(np.float32), half, interpolation=cv2.INTER_AREA)
    d1 = small(np.where(hit, d, .03 * np.where(top, -1, 1)))
    k = SIZE // half[0]
    near = (np.abs(d1) < .026) & on[::k, ::k] & (small(hit) > .99)
    gy, gx = np.gradient(cv2.GaussianBlur(d1, (0, 0), .7))
    g, m1 = np.hypot(gx, gy) + 1e-9, d1 * 1e3

    def height(x):                                                                    # mm: the hem, its roll, its seam
        return (.9 * (1 - smooth(x, -1.1, .9)) + .35 * np.where(x < 0, np.sin(np.pi * np.clip(-x / 10, 0, 1)), 0)
                - .35 * np.exp(-((x + 10) / .9) ** 2))
    reach = np.clip(g * 600, .25, 3.)
    slope = np.clip((height(m1 + reach) - height(m1 - reach)) / (2 * reach), -.9, .9)
    old = (np.exp(-(np.clip(np.abs(m1 + 4) - 12, 0, None) / 4) ** 2) * near)[..., None]
    bent = normal * (1 - old) + cv2.GaussianBlur(normal, (0, 0), 9) * old
    bent[..., 0] -= slope * gx / g * near
    bent[..., 1] += slope * gy / g * near
    return np.clip(out, 0, 1), np.where(near[..., None], unit(bent), normal)


def jpeg(image, quality, subsampling):
    out = io.BytesIO()
    Image.fromarray((image * 255 + .5).astype(np.uint8)).save(out, 'JPEG', quality=quality, subsampling=subsampling)
    return out.getvalue()


def write(path, doc, blob, views):
    """The GLB again with the buffer views in `views` replaced."""
    out = bytearray()
    for i, v in enumerate(doc['bufferViews']):
        start = v.get('byteOffset', 0)
        data = views.get(i, blob[start:start + v['byteLength']])
        out.extend(b'\0' * (-len(out) % 4))
        v['byteOffset'], v['byteLength'] = len(out), len(data)
        out.extend(data)
    out.extend(b'\0' * (-len(out) % 4))
    doc['buffers'][0]['byteLength'] = len(out)
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(out)))
        f.write(struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(out), 0x004E4942) + out)
    return 28 + len(text) + len(out)


def mend(name):
    spec = BODIES[name]
    path, work = os.path.join(KITS, spec['kit_id'], spec['kit_id'] + '.glb'), os.path.join(ART, spec['build'])
    body = Body(path)
    print(spec['kit_id'])
    kept = os.path.join(work, 'work/mend_weights.npz')
    if os.path.exists(kept) and np.array_equal(np.load(kept)['V'], body.V):
        body.W = np.load(kept)['W']
    else:
        np.savez_compressed(kept, V=body.V, W=body.W)
    W, pits = evened(body)
    print(f'  weights: {(np.abs(W - body.W).max(1) > 1e-4).sum()} of {len(W)} vertices evened')
    views, start = {}, 0
    for p, n in zip(body.prims, body.count):
        w = W[body.weld[start:start + n]]
        start += n
        order = np.argsort(-w, 1, kind='stable')[:, :4]
        value = np.take_along_axis(w, order, 1)
        order[value == 0] = 0
        for key, data in (('JOINTS_0', order), ('WEIGHTS_0', value)):
            a = body.doc['accessors'][p['attributes'][key]]
            v = body.doc['bufferViews'][a['bufferView']]
            kind = {5121: np.uint8, 5123: np.uint16, 5126: np.float32}[a['componentType']]
            assert a['componentType'] == 5126 or key == 'JOINTS_0', 'weights are floats in a kit'
            assert not a.get('byteOffset') and not v.get('byteStride') and v['byteLength'] == n * 4 * kind().nbytes
            views[a['bufferView']] = data.astype(kind).tobytes()

    read = lambda f: np.asarray(Image.open(os.path.join(work, f)).convert('RGB'), np.float32) / 255
    normal = unit(read('tex/skin_body_n.png') * 2 - 1)
    normal = armpits(normal, body.surface(normal.shape[0]), pits)
    images = {}
    if spec['keep_top']:
        covered = np.asarray(Image.open(os.path.join(work, 'qa/mask_top.png')).resize((SIZE, SIZE), Image.BOX), np.float32) / 255
        colour, normal = hem(read('tex/skin_body.png'), normal, body.surface(SIZE), covered)
        images['Skin_BaseColor'] = jpeg(colour, 90, 2)
    images['Skin_Normal'] = jpeg(normal * .5 + .5, 95, 0)
    for image in body.doc['images']:
        if image.get('name') in images:
            views[image['bufferView']] = images[image['name']]
    print(f'  wrote {os.path.relpath(path)}: {write(path, body.doc, body.bin, views):,} bytes')


if __name__ == '__main__':
    for each in sys.argv[1:] or ['human-male', 'human-female']:
        mend(each)
