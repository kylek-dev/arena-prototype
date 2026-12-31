"""Gives the finished female whole index and middle fingers, in place (ADR 0228).

    python fingers.py [--kit DIR]

Her sculpt has both fingers in one lump. `fit_pose.py` split it across the middle and aimed the index finger into its
neighbour, and the fit then drew both skins onto the one lump: on either hand the index finger had no end of its own.
Here both take the male kit's fingers, which are the same mesh: joint by joint onto her own knuckles, to her length and
as thick as her ring finger, the index finger beside the middle one (`BESIDE`). Joints, weights, texture coordinates and
the vertices' number and order stay, so every clip, hold and piece of armor still fits; a finger's joints then lie a
little to one side of its middle, along the line they bend round.

A kit that has them says so (`asset.extras.fingers`) and is refused: start from the kit as it was. Run it after
`slim.py`, any time. Gloves made from her hands before it follow with `scripts/gear/refit_gloves.py`."""
import os
import sys

import numpy as np
import scipy.sparse as sp
from scipy.sparse.linalg import lsqr

from gltfkit import accessor, read_glb
from mend import KITS, smooth, write
from slim import normals

# How far her fingers' second and last joints and their ends lie to the thumb's side of the middle knuckle (m).
BESIDE = {'index': (.0240, .0163, .0130), 'middle': (-.0045, -.0060, -.0070)}
# As thick as the male's, by the finger's own joint.
THICK = {'index': (1.02, .95, .92), 'middle': (.98, .94, .92)}
WEB = .026                       # how far down the first bone the web between two fingers reaches (m)
ROUND = 2                        # rings of points round the fingers' own that give way a little
unit = lambda v: v / np.linalg.norm(v)


class Hand:
    """One kit's `Body_Hands`, and the frame of one of its hands: along the palm, to the thumb, out of the palm."""

    def __init__(self, path):
        self.doc, self.blob = doc, blob = read_glb(path)
        node = next(n for n in doc['nodes'] if n.get('name') == 'Body_Hands')
        self.primitive, = doc['meshes'][node['mesh']]['primitives']
        get = lambda k: accessor(doc, blob, self.primitive['attributes'][k])
        self.V, self.N = get('POSITION').astype(float), get('NORMAL').astype(float)
        self.T = accessor(doc, blob, self.primitive['indices']).astype(int).reshape(-1, 3)
        names = [doc['nodes'][j]['name'] for j in doc['skins'][0]['joints']]
        world = np.linalg.inv(accessor(doc, blob, doc['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float))
        self.at = {n: m[:3, 3] for n, m in zip(names, world)}
        joints, weights = get('JOINTS_0').astype(int), get('WEIGHTS_0').astype(float)
        self.W = {n: (weights * (joints == i)).sum(1) for i, n in enumerate(names)}

    def frame(self, s):
        wrist = self.at[f'hand_{s}']
        along = unit(self.at[f'middle_01_{s}'] - wrist)
        thumb = self.at[f'index_01_{s}'] - self.at[f'pinky_01_{s}']
        thumb = unit(thumb - along * (thumb @ along))
        out = np.cross(along, thumb)
        return np.stack([along, thumb, out * -np.sign(out[0] * wrist[0])])      # palms face the body at rest

    def chain(self, finger, s):
        """A finger's three joints and its end, in the hand's frame."""
        names = [f'{finger}_0{i}_{s}' for i in (1, 2, 3)] + [f'{finger}_04_leaf_{s}']
        return (np.array([self.at[n] for n in names]) - self.at[f'hand_{s}']) @ self.frame(s).T


def bones(p):
    """The three bones' own axes: along the bone, to the thumb, out of the palm."""
    out = []
    for a, b in zip(p, p[1:]):
        x = unit(b - a)
        z = unit(np.array([0, 0, 1.]) - x * x[2])
        out.append(np.stack([x, np.cross(z, x) * np.sign(np.cross(z, x)[1]), z]))
    return out


def fingered(her, him):
    """Where her hands' vertices go: the fingers onto their bones, and the knuckles and webs evened between those and the
    skin that stays, in the forms the male's have there."""
    _, first, same = np.unique(np.round(her.V, 5), axis=0, return_index=True, return_inverse=True)
    same = same.reshape(-1)
    assert np.abs(him.V - him.V[first][same]).max() < 1e-4, 'the hands are not sewn alike'
    e = np.concatenate([same[her.T[:, [0, 1]]], same[her.T[:, [1, 2]]], same[her.T[:, [2, 0]]]])
    e = np.unique(np.sort(e[e[:, 0] != e[:, 1]], 1), axis=0)
    n = len(first)
    ring = sp.coo_matrix((np.ones(2 * len(e)), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), shape=(n, n)).tocsr()
    bend = sp.identity(n) - sp.diags(1 / np.asarray(ring.sum(1)).ravel()) @ ring         # each point from the middle of those round it
    V, his = her.V[first], him.V[first]
    W = {k: w[first] for k, w in her.W.items()}
    out = V.copy()
    for s in 'lr':
        mine, his_ = (V - her.at[f'hand_{s}']) @ her.frame(s).T, (his - him.at[f'hand_{s}']) @ him.frame(s).T
        wide = [np.ptp([h.chain(f, s)[0, 1] for f in ('index', 'pinky')]) for h in (her, him)]
        to, held, own = np.zeros_like(mine), np.zeros(n), np.zeros(n, bool)
        for finger, beside in BESIDE.items():
            p, q = him.chain(finger, s), her.chain(finger, s)
            q[1:, 1] = beside
            for i, (a, b) in enumerate(zip(bones(p), bones(q))):
                w = W[f'{finger}_0{i + 1}_{s}']
                long = np.linalg.norm(q[i + 1] - q[i]) / np.linalg.norm(p[i + 1] - p[i])
                x = (his_ - p[i]) @ a.T
                to += w[:, None] * (q[i] + x * [long, THICK[finger][i], THICK[finger][i]] @ b)
                held += w
                own |= (w > .5) & (x[:, 0] > (WEB if i == 0 else -1)) & (held > .98)
        to += (1 - held)[:, None] * his_ * [1, wide[0] / wide[1], 1]
        near = held > .02
        for _ in range(ROUND):
            near = near | (ring @ near > 0)
        free = np.flatnonzero(near & ~own)
        rows = np.flatnonzero(near | (ring @ near > 0))
        k = smooth(held, .1, .8)[:, None]
        want = (bend @ to) * k + (bend @ mine) * (1 - k)
        new = np.where(own[:, None], to, mine)
        fixed = new.copy()
        fixed[free] = 0
        A = bend.tocsr()[rows]
        new[free] = np.stack([lsqr(A[:, free], c, atol=1e-10, btol=1e-10, iter_lim=20000)[0] for c in (want[rows] - A @ fixed).T], 1)
        moved = own | np.isin(np.arange(n), free)
        out[moved] = (her.at[f'hand_{s}'] + new @ her.frame(s))[moved]
    out = np.where((out == V).all(1)[same, None], her.V, out[same])
    return out


def main():
    folder = sys.argv[sys.argv.index('--kit') + 1] if '--kit' in sys.argv else os.path.join(KITS, 'meshy-human-female')
    path = os.path.join(folder, os.path.basename(os.path.normpath(folder)) + '.glb')
    her, him = Hand(path), Hand(os.path.join(KITS, 'meshy-human-male/meshy-human-male.glb'))
    doc = her.doc
    if 'fingers' in doc['asset'].get('extras', {}):
        raise SystemExit(f'{path} has its fingers already: start from the one before it')
    assert np.array_equal(her.T, him.T), 'the hands are not one mesh'
    V = fingered(her, him)
    N = her.N + normals(V, her.T) - normals(her.V, her.T)             # the shading it had, turned as the skin turned
    still = np.abs(normals(V, her.T) - normals(her.V, her.T)).max(1) < 1e-9
    N /= np.linalg.norm(N, axis=1)[:, None]
    N[still] = her.N[still]
    views = {}
    for key, value in (('POSITION', V), ('NORMAL', N)):
        at = doc['accessors'][her.primitive['attributes'][key]]
        view = doc['bufferViews'][at['bufferView']]
        assert at['componentType'] == 5126 and not at.get('byteOffset') and not view.get('byteStride') and view['byteLength'] == 12 * len(V)
        views[at['bufferView']] = value.astype(np.float32).tobytes()
        if 'min' in at:
            at['min'], at['max'] = (f(value.astype(np.float32), 0).tolist() for f in (np.min, np.max))
    doc['asset'].setdefault('extras', {})['fingers'] = 1
    d = np.linalg.norm(V - her.V, axis=1)
    print(f'{(d > 0).sum()} of {len(V)} vertices of the hands moved, up to {1000 * d.max():.1f} mm; {write(path, doc, her.blob, views):,} bytes')


if __name__ == '__main__':
    main()
