"""Skin that bends well at the finished female's armpits and elbows, in place (ADR 0179).

    python bends.py [--out FILE.npz]      # FILE: only a look, positions and weights; nothing written to the kit

Armpits: the skin below them hung on the arm almost whole, so a raised arm drew her sides out like wings. What lies off
the arm, towards the ribs, is handed to the spine as its neighbours on the ribs have it.
Elbows: shoulders.py gave the helper of the shoulder some of the skin above the elbow too, which pinched the arm there
as soon as it moved; the upper arm has it back. Upper arm and forearm share the skin of the elbow evenly round the joint,
and it is fuller and smoother: slim.py had made it thin.
All by where a vertex is, so the seams between the pieces stay closed. Run it last, after slim.py and shoulders.py. A kit
that has been through it says so (`asset.extras.bends`) and is refused."""
import os
import sys

import numpy as np
import scipy.sparse as sparse

from gltfkit import accessor, read_glb
from mend import four, write
from slim import KIT, ROOT, normals

# How far off the arm's axis, on the side of the ribs (m): still the arm's, and the ribs' alone.
ARM, RIBS = .038, .118
DOWN = .12, .18                                              # how far down the arm it reaches: whole, and nothing (m)
NEAR = .035                                                  # how far round a vertex its neighbours on the ribs are asked (m)
# The elbow: how far down the arm the shoulder's helper may reach (whole, nothing), half the way over which the arm's two
# bones share the skin and where its middle is, how much fuller, how far round (m), and rounds of smoothing.
HELPER, SHARED, FULLER, ROUND, SMOOTH = (.10, .15), (.04, -.005), .20, .055, 15
SPINE = 'pelvis', 'spine_01', 'spine_02', 'spine_03'


def freed(W, V, names, world):
    """The weights `W` of all the vertices `V`, with the arms' hold on her sides let go."""
    was, W, spine = W, W.copy(), [names.index(n) for n in SPINE]
    for s, sign in (('l', 1), ('r', -1)):
        arm = [names.index(f'{n}_{s}') for n in ('upperarm', 'shoulder')]
        start, end = (world[names.index(f'{n}_{s}')][:3, 3] for n in ('upperarm', 'lowerarm'))
        along = (end - start)[:2] / np.linalg.norm((end - start)[:2])
        inward = np.array([along[1] * sign, -along[0] * sign])      # square to the arm, down and towards the ribs
        off = (V - start)[:, :2] @ inward
        go = np.clip((off - ARM) / (RIBS - ARM), 0, 1)
        go = go * go * (3 - 2 * go) * np.clip((DOWN[1] - (V - start)[:, :2] @ along) / (DOWN[1] - DOWN[0]), 0, 1)
        held = was[:, arm].sum(1)
        mine = np.flatnonzero((go > 0) & (held > 0))
        ribs = np.flatnonzero((was[:, spine].sum(1) > .8) & (V[:, 0] * sign > 0))
        for i in mine:
            near = np.exp(-(((V[ribs] - V[i]) ** 2).sum(1) - ((V[ribs] - V[i]) ** 2).sum(1).min()) / (2 * NEAR ** 2))
            share = near @ was[np.ix_(ribs, spine)]
            W[i, spine] += held[i] * go[i] * share / share.sum()
            W[i, arm] *= 1 - go[i]
    return four(W)


def unit(v):
    return v / np.linalg.norm(v)


def elbows(W, V, names, world):
    """Weights and positions with the elbows made good."""
    W, V, soft = W.copy(), V.copy(), np.zeros(len(V))
    for s, sign in (('l', 1), ('r', -1)):
        upper, fore, helper = (names.index(f'{n}_{s}') for n in ('upperarm', 'lowerarm', 'shoulder'))
        a, b, c = (world[names.index(f'{n}_{s}')][:3, 3] for n in ('upperarm', 'lowerarm', 'hand'))
        mine = (V[:, 0] * sign > 0) & (W[:, [upper, fore, helper]].sum(1) > .5)
        back = W[:, helper] * np.clip(((V - a) @ unit(b - a) - HELPER[0]) / (HELPER[1] - HELPER[0]), 0, 1) * mine
        W[:, helper] -= back
        W[:, upper] += back
        down, along = unit(b - a), unit(c - b)
        t = (V - b) @ unit(down + along)
        half, middle = SHARED
        x = np.clip((t - middle + half) / (2 * half), 0, 1)
        x, both, near = x * x * (3 - 2 * x), W[:, upper] + W[:, fore], mine & (np.abs(t) < .09)
        W[near, upper], W[near, fore] = (both * (1 - x))[near], (both * x)[near]
        axis = np.where(t[:, None] < 0, a + np.outer((V - a) @ down, down), b + np.outer((V - b) @ along, along))
        V += (V - axis) * (FULLER * np.exp(-((t + .02) / ROUND) ** 2) * mine)[:, None]
        x = np.clip(np.where(t < -.025, (t + .025) / .10, (t + .025) / .07), -1, 1)
        soft = np.where(mine, (1 - x * x) ** 2, soft)
    return four(W), V, soft


def neighbours(V, faces):
    """The first vertex at each place, which place each vertex is at, and what takes the mean of a place's neighbours."""
    _, first, same = np.unique(np.round(V, 5), axis=0, return_index=True, return_inverse=True)
    same = same.ravel()
    f = same[faces]
    e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    near = sparse.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (len(first), len(first))).tocsr()
    near = ((near + near.T) > 0).astype(float)
    return first, same, sparse.diags(1 / np.maximum(np.asarray(near.sum(1)).ravel(), 1)) @ near


def smoothed(V, was, faces, soft):
    """`V` evened out where `soft`, without shrinking; `was`: the places by which vertices of different pieces are one."""
    first, same, mean = neighbours(was, faces)
    X, k = V[first].copy(), soft[first][:, None]
    for _ in range(SMOOTH):
        for much in (.5, -.42):
            X = X + much * k * (mean @ X - X)
    return np.where(soft[:, None] > 0, X[same], V)


def main():
    path = os.path.join(ROOT, KIT)
    doc, blob = read_glb(path)
    if 'bends' in doc['asset'].get('extras', {}):
        raise SystemExit(f'{KIT} has been through this already')
    skin, = doc['skins']
    names = [doc['nodes'][j]['name'] for j in skin['joints']]
    world = np.linalg.inv(accessor(doc, blob, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float))
    prims, Vs, Ws, Fs = [], [], [], []
    for node in doc['nodes']:
        if 'mesh' in node and node['name'].startswith(('Body_', 'Trunks')):
            for p in doc['meshes'][node['mesh']]['primitives']:
                get = lambda key: accessor(doc, blob, p['attributes'][key])  # noqa: B023, E731
                V, joints, weights = get('POSITION').astype(float), get('JOINTS_0').astype(int), get('WEIGHTS_0').astype(float)
                W = np.zeros((len(V), len(names)))
                for k in range(4):
                    np.add.at(W, (np.arange(len(V)), joints[:, k]), weights[:, k])
                Fs.append(accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3) + sum(map(len, Vs)))
                prims.append(p)
                Vs.append(V)
                Ws.append(W)
    V, W, F = np.concatenate(Vs), np.concatenate(Ws), np.concatenate(Fs)
    X, Y, soft = elbows(freed(W, V, names, world), V, names, world)
    Y = smoothed(Y, V, F, soft)
    print(f'{(np.abs(X - W).max(1) > 1e-3).sum()} vertices hang otherwise, {(np.abs(Y - V).max(1) > 1e-5).sum()} moved by up to {1000 * np.linalg.norm(Y - V, axis=1).max():.1f} mm')
    if '--out' in sys.argv:
        np.savez(sys.argv[sys.argv.index('--out') + 1], V=V, Y=Y, W=X, names=np.array(names))
        return
    views, start = {}, 0
    turned = normals(Y, F) - normals(V, F)
    for p, own in zip(prims, Vs):
        x, y = X[start:start + len(own)], Y[start:start + len(own)]
        normal = accessor(doc, blob, p['attributes']['NORMAL']).astype(float) + turned[start:start + len(own)]
        normal /= np.linalg.norm(normal, axis=1)[:, None]
        start += len(own)
        order = np.argsort(-x, 1, kind='stable')[:, :4]
        value = np.take_along_axis(x, order, 1)
        order[value == 0] = 0
        for key, data in (('JOINTS_0', order), ('WEIGHTS_0', value)):
            at = doc['accessors'][p['attributes'][key]]
            view = doc['bufferViews'][at['bufferView']]
            kind = {5121: np.uint8, 5123: np.uint16, 5126: np.float32}[at['componentType']]
            assert at['componentType'] == 5126 or key == 'JOINTS_0', 'weights are floats in a kit'
            assert not at.get('byteOffset') and not view.get('byteStride') and view['byteLength'] == len(own) * 4 * kind().nbytes
            views[at['bufferView']] = data.astype(kind).tobytes()
        for key, data in (('POSITION', y), ('NORMAL', normal)) if np.abs(y - own).max() > 1e-6 else ():
            at, data = doc['accessors'][p['attributes'][key]], data.astype(np.float32)
            views[at['bufferView']] = data.tobytes()
            if 'min' in at:
                at['min'], at['max'] = data.min(0).tolist(), data.max(0).tolist()
    doc['asset'].setdefault('extras', {})['bends'] = True
    print(f'{KIT}: {write(path, doc, blob, views):,} bytes')


if __name__ == '__main__':
    main()
