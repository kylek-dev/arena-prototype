"""Gives the finished female the morph target `Muscle`, in place: 0 is her body as it is, 1 an athlete's (ADR 0183).

    python muscle.py [--kit DIR]      # DIR: a folder with the GLB and kit.json to change, by default the installed kit

Her body is the MakeHuman scaffold's mesh, vertex for vertex, so the scaffold's own muscle shapes (CC0) say where each
muscle lies. They are turned from the scaffold's pose into hers, mixed by `MIX` and added to the girth that slim.py took
away. The muscles that slim.py took out of the skin's relief come back as far as the vertices can hold them: in the
target's normals (`RELIEF`). Nothing moves at hands, feet and head, so their meshes stay as they are.

Vertices at one place get one move and one turn, so the seams between the pieces stay closed at every value. All else in
the kit stays as it is, to the bit. A kit that has the target is refused. Run it after slim.py and bends.py; it needs
nothing of the hair. Its sources lie in the art workspace: `muscle-work/src` (the scaffold's shapes), the scaffold and its
fit to her, and the kit before slim.py."""
import gzip
import io
import json
import os
import sys

import numpy as np
import scipy.sparse as sparse
from PIL import Image
from scipy.ndimage import gaussian_filter
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree

from bodies import ART
from gltfkit import accessor, read_glb
from mend import write
from slim import KIT, ROOT

SHAPES = os.path.join(ART, 'muscle-work/src')
FIT = os.path.join(ART, 'bodyfit/human-female-head/stage/human-female-kit/work')
BEFORE = os.path.join(ART, 'dagger-run/kit-before-slim.glb')
NAME = 'Muscle'
SHAPE = 'universal-{}-young-maxmuscle-averageweight'
# Shapes of one muscle group each, and how much: her legs and the breadth of her back, where the others do little.
GROUPS = {'l-upperleg-muscle-incr': 1.0, 'r-upperleg-muscle-incr': 1.0, 'l-lowerleg-muscle-incr': .6, 'r-lowerleg-muscle-incr': .6,
          'torso-muscle-dorsi-incr': .35}
STILL = 'Body_Hands', 'Body_Feet', 'Body_Head'               # what stays, and how far from it the muscles are whole (m)
RAMP = {'Body_Hands': .10, 'Body_Feet': .10, 'Body_Head': .07}
LIMBS = 'upperarm', 'lowerarm', 'shoulder', 'thigh', 'calf'
# How much of the shapes: the woman's and the man's, on the limbs and on the trunk; and of the girth slim.py took.
MIX = {'female': (1.0, .3), 'male': (.8, 1.0)}
GIRTH = 1.0
DEEPER = .3                                                  # what is as fine as a muscle, times 1 + this
EVEN = 2                                                     # rounds of smoothing before that: the scaffold is coarse
# Where less of it is wanted, and what is left there: between the thighs, which brush in a run; at the outer hip, where
# the hands hang; at the bust and the armpit, which would crease; between the shoulder blades, where sheathed daggers
# rest 4 mm off her.
INNER, HIP, BUST, PIT, BACK = .1, .12, .4, .5, .1
RELIEF = 1.6                                                 # the lost relief in the normals, times this
WIDE = .004                                                  # relief finer than this share of the picture is left out
OFF = .0025                                                  # her shorts stand off her skin (m)


class Body:
    """The pieces of a kit that make her body, as one."""
    def __init__(self, path):
        self.doc, self.blob = doc, blob = read_glb(path)
        skin, = doc['skins']
        self.names = [doc['nodes'][j]['name'] for j in skin['joints']]
        self.prims, self.V, self.N, self.UV, self.W, self.F = [], [], [], [], [], []
        start = 0
        for node in doc['nodes']:
            if 'mesh' not in node or not node['name'].startswith(('Body_', 'Trunks')):
                continue
            for p in doc['meshes'][node['mesh']]['primitives']:
                V, N, UV, J, W = (accessor(doc, blob, p['attributes'][k]) for k in ('POSITION', 'NORMAL', 'TEXCOORD_0', 'JOINTS_0', 'WEIGHTS_0'))
                held = np.zeros((len(V), len(self.names)))
                for k in range(4):
                    np.add.at(held, (np.arange(len(V)), J[:, k].astype(int)), W[:, k])
                self.prims.append((node['name'], p, slice(start, start + len(V))))
                self.F.append(accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3) + start)
                start += len(V)
                for table, value in ((self.V, V), (self.N, N), (self.UV, UV), (self.W, held)):
                    table.append(value.astype(float))
        self.V, self.N, self.UV, self.W, self.F = map(np.concatenate, (self.V, self.N, self.UV, self.W, self.F))

    def picture(self, primitive):
        """The relief a piece wears, -1 to 1."""
        doc = self.doc
        image = doc['images'][doc['textures'][doc['materials'][primitive['material']]['normalTexture']['index']]['source']]
        view = doc['bufferViews'][image['bufferView']]
        start = view.get('byteOffset', 0)
        data = Image.open(io.BytesIO(bytes(self.blob[start:start + view['byteLength']]))).convert('RGB')
        return np.asarray(data, np.float32)[..., :2] / 127.5 - 1


class Places:
    """The places of the vertices: those at one place are one."""
    def __init__(self, V, F):
        _, self.first, same = np.unique(np.round(V, 6), axis=0, return_index=True, return_inverse=True)
        self.same, self.count = same.ravel(), len(self.first)
        f = self.same[F]
        e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
        e = np.unique(np.sort(e[e[:, 0] != e[:, 1]], 1), axis=0)
        P, joined = V[self.first], (self.count, self.count)
        far = sparse.coo_matrix((np.linalg.norm(P[e[:, 0]] - P[e[:, 1]], axis=1), e.T), joined).tocsr()
        self.far = far + far.T
        near = sparse.coo_matrix((np.ones(len(e)), e.T), joined).tocsr()
        near = near + near.T
        self.near = sparse.diags(1 / np.maximum(np.asarray(near.sum(1)).ravel(), 1)) @ near

    def one(self, x):
        """The mean of `x` at each place."""
        return np.stack([np.bincount(self.same, c, self.count) for c in x.T], 1) / np.bincount(self.same)[:, None]

    def normals(self, V, F):
        """Of the places, with the vertices at `V`."""
        face, out = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), np.zeros((self.count, 3))
        for k in range(3):
            np.add.at(out, self.same[F[:, k]], face)
        return out / np.maximum(np.linalg.norm(out, axis=1), 1e-12)[:, None]

    def smooth(self, x, rounds):
        for _ in range(rounds):
            x = .5 * x + .5 * (self.near @ x)
        return x


def upright(v):
    """The scaffold's axes to glTF's."""
    return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1).astype(float)


def shapes():
    """Her body as fitted, and the scaffold's shapes there, turned as her skin is turned from the scaffold's."""
    base, fit = np.load(os.path.join(FIT, 'mh_base.npz')), np.load(os.path.join(FIT, 'fit_rest.npz'))
    X = upright(fit['V'])
    n, Q, P = len(X), fit['Q'], upright(base['V'][:len(X)])
    e = np.concatenate([Q[:, [k, (k + 1) % 4]] for k in range(4)])
    near = sparse.coo_matrix((np.ones(len(e)), e.T), (n, n)).tocsr()
    near = near + near.T
    near = (near @ near @ near + near).tocsr()
    turn = np.zeros((n, 3, 3))
    for i in range(n):
        k = near.indices[near.indptr[i]:near.indptr[i + 1]]
        p, x = P[k] - P[k].mean(0), X[k] - X[k].mean(0)
        u, _, v = np.linalg.svd(x.T @ p)
        size = np.clip(np.sqrt((x ** 2).sum() / (p ** 2).sum()), .9, 1.2)
        turn[i] = size * (u * [1, 1, np.sign(np.linalg.det(u @ v))]) @ v

    def shape(name):
        d = np.zeros((n, 3))
        with gzip.open(os.path.join(SHAPES, name + '.target.gz'), 'rt') as f:
            for line in f:
                v = line.split()
                if len(v) == 4 and v[0].isdigit() and int(v[0]) < n:
                    d[int(v[0])] = [float(c) / 10 for c in v[1:]]       # decimetres
        return np.einsum('nab,nb->na', turn, d)
    return X, {body: shape(SHAPE.format(body)) for body in MIX} | {name: shape(name) for name in GROUPS}


def moved(now, before, places):
    """How far each place goes."""
    X, shape = shapes()
    tree = cKDTree(X)
    r, i = tree.query(before.V)
    s, j = tree.query(before.V - OFF * before.N)
    i = np.where(s < r, j, i)
    assert np.minimum(r, s).max() < .004, 'not the body that was fitted'
    limb = sum(now.W[:, k] for k, n in enumerate(now.names) if n[:-2] in LIMBS)[:, None]
    d = sum(shape[b][i] * (limb * a + (1 - limb) * t) for b, (a, t) in MIX.items())
    d = d + sum(shape[g][i] * much for g, much in GROUPS.items())
    d = places.one(d)
    d = places.smooth(d, EVEN)
    d = d + DEEPER * (d - places.smooth(d, 6))
    d = d + places.one(GIRTH * (before.V - now.V))
    return d * (calm(now, places) * places.smooth(spared(now, places)[:, None], 4)[:, 0])[:, None]


def spared(now, places):
    """What is left of the muscles, by place, where less is wanted."""
    W, V, N = (places.one(x) for x in (now.W, now.V, now.N))
    of = lambda *bones: sum(W[:, k] for k, n in enumerate(now.names) if n in bones or n[:-2] in bones)  # noqa: E731
    within = lambda x, a, b, c, d: np.interp(x, (a, b, c, d), (0, 1, 1, 0))  # noqa: E731
    side, height = np.sign(V[:, 0]) * N[:, 0], V[:, 1]
    arm = of('upperarm', 'shoulder')
    out = np.ones(places.count)
    for left, where in ((INNER, of('thigh') * np.clip(-side * 1.5, 0, 1)),
                        (HIP, of('pelvis', 'spine_01', 'thigh') * np.clip(side * 1.5 - .3, 0, 1) * within(height, .56, .80, 1.10, 1.26)),
                        (BUST, of('spine_01', 'spine_02', 'spine_03') * np.clip(N[:, 2] * 1.5, 0, 1) * within(height, 1.20, 1.25, 1.36, 1.42)),
                        (PIT, np.clip(4 * arm * (1 - arm), 0, 1) * np.clip(.4 - N[:, 1], 0, 1) * within(height, 1.20, 1.28, 1.36, 1.42)),
                        (BACK, np.clip(-N[:, 2] * 2, 0, 1) * within(np.abs(V[:, 0]), -1, 0, .12, .18) * within(height, 1.18, 1.27, 1.48, 1.55))):
        out *= 1 - (1 - left) * where
    return out


def calm(now, places):
    """1 where the muscles are whole, 0 where nothing moves."""
    out = np.ones(places.count)
    for name in STILL:
        held = np.unique(np.concatenate([places.same[at] for n, _, at in now.prims if n == name]))
        far = dijkstra(places.far, indices=held, min_only=True, limit=RAMP[name])
        x = np.clip(far / RAMP[name], 0, 1)
        out *= x * x * (3 - 2 * x)
    return out


def relief(now, before, places):
    """How the relief that slim.py took would turn the normals."""
    V, F, UV = now.V, now.F, now.UV
    a, b = V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]
    p, q = UV[F[:, 1]] - UV[F[:, 0]], UV[F[:, 2]] - UV[F[:, 0]]
    hand = np.sign(p[:, 0] * q[:, 1] - p[:, 1] * q[:, 0])[:, None]
    across, up = (a * q[:, 1:] - b * p[:, 1:]) * hand, (a * q[:, :1] - b * p[:, :1]) * hand     # along u, and against v
    out, pictures = np.zeros_like(V), {}
    axes = []
    for t in across, up:
        x = np.zeros_like(V)
        for k in range(3):
            np.add.at(x, F[:, k], t)
        x -= (x * now.N).sum(1)[:, None] * now.N
        axes.append(x / np.maximum(np.linalg.norm(x, axis=1), 1e-12)[:, None])
    for (name, p, at), (_, old, _) in zip(now.prims, before.prims):
        if name in STILL:
            continue
        if p['material'] not in pictures:
            lost = before.picture(old) - now.picture(p)
            sigma = lost.shape[0] * WIDE
            pictures[p['material']] = gaussian_filter(lost, (sigma, sigma, 0))
        lost = pictures[p['material']]
        x, y = (np.clip((UV[at, k] % 1 * lost.shape[1 - k]).astype(int), 0, lost.shape[1 - k] - 1) for k in (0, 1))
        got = lost[y, x]
        out[at] = axes[0][at] * got[:, :1] + axes[1][at] * got[:, 1:]
    return places.one(out) * RELIEF * calm(now, places)[:, None]


def target(now, before):
    """The moves of the vertices, and the turns of their normals."""
    places = Places(now.V, now.F)
    d = moved(now, before, places)[places.same]
    turn = (places.normals(now.V + d, now.F) - places.normals(now.V, now.F) + relief(now, before, places))
    turn = (turn * (calm(now, places) > 0)[:, None])[places.same]            # a piece that stays has its edge as it was
    N = now.N + turn
    N = N / np.linalg.norm(N, axis=1)[:, None] - now.N
    still = np.linalg.norm(d, axis=1) < 2e-6
    d[still] = 0
    N[np.linalg.norm(turn, axis=1) < 1e-5] = 0
    return d.astype(np.float32), N.astype(np.float32)


def main():
    folder = sys.argv[sys.argv.index('--kit') + 1] if '--kit' in sys.argv else os.path.join(ROOT, os.path.dirname(KIT))
    path, manifest = os.path.join(folder, os.path.basename(KIT)), os.path.join(folder, 'kit.json')
    now, before = Body(path), Body(BEFORE)
    doc, blob = now.doc, now.blob
    done = doc['asset'].get('extras', {})
    if 'muscle' in done:
        raise SystemExit(f'{path} has the target already')
    if not {'slimmed', 'bends'} <= set(done):
        raise SystemExit(f'{path}: run slim.py and bends.py first')
    d, N = target(now, before)
    nodes, size = {}, 0

    def add(values, bounds):
        nonlocal size
        blob.extend(b'\0' * (-len(blob) % 4))
        doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': values.nbytes})
        blob.extend(values.astype('<f4').tobytes())
        size += values.nbytes
        entry = {'bufferView': len(doc['bufferViews']) - 1, 'componentType': 5126, 'count': len(values), 'type': 'VEC3'}
        doc['accessors'].append(entry | ({'min': values.min(0).tolist(), 'max': values.max(0).tolist()} if bounds else {}))
        return len(doc['accessors']) - 1

    for name in dict.fromkeys(n for n, _, _ in now.prims):
        mine = [(p, at) for n, p, at in now.prims if n == name]
        far = max(np.linalg.norm(d[at], axis=1).max() for _, at in mine)
        if far == 0 and not any(N[at].any() for _, at in mine):
            continue
        mesh = doc['meshes'][next(n for n in doc['nodes'] if n.get('name') == name)['mesh']]
        for p, at in mine:
            p.setdefault('targets', []).append({'POSITION': add(d[at], True), 'NORMAL': add(N[at], False)})
        names = mesh.setdefault('extras', {}).setdefault('targetNames', [])
        assert len(names) == len(mine[0][0]['targets']) - 1, name
        names.append(NAME)
        if mesh.get('weights'):
            mesh['weights'].append(0.0)
        nodes[name] = len(names) - 1
        print(f'{name}: {sum(at.stop - at.start for _, at in mine)} vertices, moved up to {1000 * far:.1f} mm')
    doc['asset'].setdefault('extras', {})['muscle'] = 1
    with open(manifest) as f:
        entry = json.load(f)
    entry['build'] = {'label': NAME, 'nodes': nodes}
    print(f'{path}: {write(path, doc, blob, {}):,} bytes, {size:,} of them the target')
    with open(manifest, 'w') as f:
        json.dump(entry, f, indent=1)


if __name__ == '__main__':
    main()
