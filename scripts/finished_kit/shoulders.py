"""Gives a finished kit a helper joint in each shoulder, in place, last of all (ADR 0143).

    python shoulders.py [human-female]

The skin between chest and arm hung on two joints alone. Turned far apart, they average to a point: the shoulder of an
arm swung across the chest lost more than half its volume. `shoulder_l` and `shoulder_r` sit where the upper arm does,
under the collarbone, and take half of the arm's turn; the skin that chest and arm share hangs mostly on them.

Nothing that exists changes its name, place or rest pose, so every clip plays as it did. No clip moves the helpers:
the game does, each frame, after the clips (arena-client's `shoulders.rs`), and `cast_clips.Kit` leaves them out.

Running it twice changes nothing more: a kit that has them starts from the weights kept in the art workspace
(`work/shoulder_weights.npz`)."""
import os
import sys

import numpy as np

from bodies import ART, BODIES
from gltfkit import accessor, parents, read_glb
from mend import KITS, four, write

SIDES = ('l', 'r')
# How far from the joint skin may hang on the helper (m).
REACH = 0.2


def shared(W, V, names, centre):
    """The weights `W`, with what an arm and its chest share handed to the helper, half from each."""
    W = W.copy()
    for s in SIDES:
        arm, helper = names.index(f'upperarm_{s}'), names.index(f'shoulder_{s}')
        w = W[:, arm].copy()
        near = (np.linalg.norm(V - centre[s], axis=1) < REACH) & (w > 0) & (w < 1)
        h = np.where(near, 2 * np.minimum(w, 1 - w), 0)
        W *= (1 - np.divide(h / 2, 1 - w, out=np.zeros_like(h), where=near))[:, None]
        W[:, arm], W[:, helper] = w - h / 2, h
    return four(W)


def add_joints(doc, blob):
    """The two joints at the end of the skin, so no other changes its number; returns the skin's new bind matrices."""
    skin, = doc['skins']
    nodes, above = doc['nodes'], parents(doc)
    at = {nodes[j]['name']: j for j in skin['joints']}
    bind = accessor(doc, blob, skin['inverseBindMatrices'])
    for s in SIDES:
        arm = at[f'upperarm_{s}']
        bind = np.concatenate([bind, bind[[skin['joints'].index(arm)]]])
        place = {key: list(nodes[arm][key]) for key in ('translation', 'rotation') if key in nodes[arm]}
        nodes[above[arm]]['children'].append(len(nodes))
        skin['joints'].append(len(nodes))
        nodes.append({'name': f'shoulder_{s}', **place})
    doc['accessors'][skin['inverseBindMatrices']]['count'] = len(bind)
    return bind


def shoulders(name):
    spec = BODIES[name]
    path = os.path.join(KITS, spec['kit_id'], spec['kit_id'] + '.glb')
    kept = os.path.join(ART, spec['build'], 'work/shoulder_weights.npz')
    doc, blob = read_glb(path)
    skin, = doc['skins']
    names = [doc['nodes'][j]['name'] for j in skin['joints']]
    print(spec['kit_id'])
    views, before, now = {}, None, {}
    if 'shoulder_l' in names:
        before = dict(np.load(kept))
        bind = accessor(doc, blob, skin['inverseBindMatrices'])
    else:
        bind = add_joints(doc, blob)
        views[doc['accessors'][skin['inverseBindMatrices']]['bufferView']] = bind.astype(np.float32).tobytes()
        names = [doc['nodes'][j]['name'] for j in skin['joints']]
    world = np.linalg.inv(bind.reshape(-1, 4, 4).transpose(0, 2, 1).astype(float))
    centre = {s: world[names.index(f'upperarm_{s}')][:3, 3] for s in SIDES}
    handed = 0
    for node in doc['nodes']:
        for n, p in enumerate(doc['meshes'][node['mesh']]['primitives'] if 'mesh' in node else ()):
            get = lambda key: accessor(doc, blob, p['attributes'][key])
            V, key = get('POSITION').astype(float), f'{node["name"]}_{n}'
            if before is None:
                joints, weights = get('JOINTS_0').astype(int), get('WEIGHTS_0').astype(float)
                W = np.zeros((len(V), len(names)))
                for k in range(4):
                    np.add.at(W, (np.arange(len(V)), joints[:, k]), weights[:, k])
            else:
                assert np.array_equal(before[f'{key}_V'], V), f'{key}: not the mesh whose weights were kept'
                W = before[f'{key}_W']
            now[f'{key}_V'], now[f'{key}_W'] = V, W
            X = shared(W, V, names, centre)
            changed = np.abs(X - W).max(1) > 1e-6
            if not changed.any():
                continue
            handed += changed.sum()
            order = np.argsort(-X, 1, kind='stable')[:, :4]
            value = np.take_along_axis(X, order, 1)
            order[value == 0] = 0
            for attribute, data in (('JOINTS_0', order), ('WEIGHTS_0', value)):
                at = doc['accessors'][p['attributes'][attribute]]
                view = doc['bufferViews'][at['bufferView']]
                kind = {5121: np.uint8, 5123: np.uint16, 5126: np.float32}[at['componentType']]
                assert at['componentType'] == 5126 or attribute == 'JOINTS_0', 'weights are floats in a kit'
                assert not at.get('byteOffset') and not view.get('byteStride')
                assert view['byteLength'] == len(V) * 4 * kind().nbytes
                views[at['bufferView']] = data.astype(kind).tobytes()
    np.savez_compressed(kept, **now)
    print(f'  {handed} vertices hang on the helpers')
    print(f'  wrote {os.path.relpath(path)}: {write(path, doc, blob, views):,} bytes')


if __name__ == '__main__':
    for each in sys.argv[1:] or ['human-female']:
        shoulders(each)
