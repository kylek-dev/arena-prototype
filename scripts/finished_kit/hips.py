"""Evens the skin round a finished kit's hips, in place, after mend.py (ADR 0142).

    python hips.py [human-female]

A leg turned far out or bent far folded the cloth and the skin at the hip joint into a bulge: the hold passed from
pelvis to thigh within a vertex or two. The weights of the trunks are averaged along the surface there, fading out
over 20 cm, and not at all from the waistband up, where the cloth meets the belly.

Running it twice changes nothing more: it starts from the weights kept in the art workspace
(`work/hips_weights.npz`)."""
import os
import sys

import numpy as np

from bodies import ART, BODIES
from gltfkit import accessor, read_glb
from mend import KITS, four, write

PARTS = ('Trunks',)
ROUNDS, REACH = 110, 0.2
# Metres from the floor: full below the first, untouched from the second up.
WAIST = (1.0, 1.06)


def evened(V, faces, W, names):
    """The weights `W` of a surface with pelvis and thighs evened into each other."""
    _, first, weld = np.unique(np.round(V * 1e5).astype(int), axis=0, return_index=True, return_inverse=True)
    weld = weld.ravel()
    U, X, f = V[first], W[first], weld[faces]
    e = np.unique(np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), 1), axis=0)
    e = e[e[:, 0] != e[:, 1]]
    mean = np.zeros((len(U), len(U)))
    near = 1 / np.maximum(np.linalg.norm(U[e[:, 0]] - U[e[:, 1]], axis=1), .004)
    mean[e[:, 0], e[:, 1]] = mean[e[:, 1], e[:, 0]] = near
    mean /= np.maximum(mean.sum(1, keepdims=True), 1e-9)
    share = np.zeros(len(U))
    for s in 'lr':
        thigh = X[:, names.index(f'thigh_{s}')]
        joint = U[(thigh > .35) & (thigh < .65)]
        if len(joint):
            away = np.linalg.norm(U[:, None] - joint[None], axis=2).min(1)
            share = np.maximum(share, 1 - np.clip((away / REACH - .4) / .6, 0, 1))
    share *= np.clip((WAIST[1] - U[:, 1]) / (WAIST[1] - WAIST[0]), 0, 1)
    share = (share * share * (3 - 2 * share))[:, None]
    for _ in range(ROUNDS):
        X = X * (1 - .5 * share) + .5 * share * (mean @ X)
    return four(X)[weld]


def hips(name):
    spec = BODIES[name]
    path = os.path.join(KITS, spec['kit_id'], spec['kit_id'] + '.glb')
    kept = os.path.join(ART, spec['build'], 'work/hips_weights.npz')
    doc, blob = read_glb(path)
    names = [doc['nodes'][j]['name'] for j in doc['skins'][0]['joints']]
    before, now, views = dict(np.load(kept)) if os.path.exists(kept) else {}, {}, {}
    print(spec['kit_id'])
    for node in doc['nodes']:
        part = node.get('name')
        if part not in PARTS or 'mesh' not in node:
            continue
        prims = doc['meshes'][node['mesh']]['primitives']
        get = lambda key: [accessor(doc, blob, p['attributes'][key]) for p in prims]
        count = [len(v) for v in get('POSITION')]
        start = np.r_[0, np.cumsum(count)]
        V = np.concatenate(get('POSITION')).astype(float)
        faces = np.concatenate([accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3) + s
                                for p, s in zip(prims, start)])
        joints, weights = np.concatenate(get('JOINTS_0')).astype(int), np.concatenate(get('WEIGHTS_0')).astype(float)
        W = np.zeros((len(V), len(names)))
        for k in range(4):
            np.add.at(W, (np.arange(len(V)), joints[:, k]), weights[:, k])
        if f'{part}_V' in before and np.array_equal(before[f'{part}_V'], V):
            W = before[f'{part}_W']
        now[f'{part}_V'], now[f'{part}_W'] = V, W
        X = evened(V, faces, W, names)
        print(f'  {part}: {(np.abs(X - W).max(1) > 1e-3).sum()} of {len(V)} vertices evened')
        for p, a, b in zip(prims, start, start[1:]):
            order = np.argsort(-X[a:b], 1, kind='stable')[:, :4]
            value = np.take_along_axis(X[a:b], order, 1)
            order[value == 0] = 0
            for key, data in (('JOINTS_0', order), ('WEIGHTS_0', value)):
                at = doc['accessors'][p['attributes'][key]]
                view = doc['bufferViews'][at['bufferView']]
                kind = {5121: np.uint8, 5123: np.uint16, 5126: np.float32}[at['componentType']]
                assert at['componentType'] == 5126 or key == 'JOINTS_0', 'weights are floats in a kit'
                assert not at.get('byteOffset') and not view.get('byteStride')
                assert view['byteLength'] == (b - a) * 4 * kind().nbytes
                views[at['bufferView']] = data.astype(kind).tobytes()
    np.savez_compressed(kept, **now)
    print(f'  wrote {os.path.relpath(path)}: {write(path, doc, blob, views):,} bytes')


if __name__ == '__main__':
    for each in sys.argv[1:] or ['human-female']:
        hips(each)
