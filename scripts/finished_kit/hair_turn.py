"""Does her skin come through a hairstyle's edge when she moves her head? python hair_turn.py KIT.glb [Hair_LowBun ...]

Turns the head 45 degrees each way and nods it 30 up and 30 down, a third of it in the neck, and all of the turn in the
head alone. For the corners that lie within 3 mm of the skin at rest: how far their height above that spot of skin
changes. Edge corners that sink leave notches, others that rise show a gap. Exit code 1 if more than two
corners of a painted hairline go under it; free locks may slide into the neck beneath the others, and are only told."""
import sys

import igl
import numpy as np

from gltfkit import accessor, read_glb
from hair_mesh import Head, work


def turned(kit, axis, degrees, neck):
    """Skinning matrices (work space) with the head turned about `axis`, the share `neck` of it by the neck bone."""
    out = np.tile(np.eye(4), (len(kit.joints), 1, 1))
    g, b = kit.doc, kit.bin
    inv = accessor(g, b, g['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
    at = lambda name: work(np.linalg.inv(inv[kit.joints.index(name)])[None, :3, 3])[0]
    up = {n: g['nodes'][n].get('children', []) for n in range(len(g['nodes']))}

    def below(n):
        return [n] + [x for c in up[n] for x in below(c)]
    index = {n: i for i, n in enumerate(g['skins'][0]['joints'])}
    for name, share in (('Head', 1 - neck), ('neck_01', neck)):               # the head's own turn first, then the neck's
        a = np.radians(degrees * share)
        k = np.asarray(axis, float)
        K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
        R = np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K
        M = np.eye(4)
        M[:3, :3], M[:3, 3] = R, at(name) - R @ at(name)
        node = g['skins'][0]['joints'][kit.joints.index(name)]
        for n in below(node):
            if n in index:
                out[index[n]] = M @ out[index[n]]
    return out


def posed(P, J, W, M):
    T = np.einsum('nk,nkij->nij', W, M[J])
    return np.einsum('nij,nj->ni', T[:, :3, :3], P) + T[:, :3, 3]


def above(X, S, F):
    """Height of points over the skin nearest to them (metres, negative inside)."""
    return igl.signed_distance(X, S, F)[0]


def sewn(V, F):
    """The triangles without the seams the pictures need: one corner for all in the same place."""
    _, first, i = np.unique(np.round(V * 1e5).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    F = first[i.ravel()][F]
    return F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 2] != F[:, 0])]


POSES = {f'{n} {"with the neck" if s else "head alone"}': (a, d, s) for s in (1 / 3, 0) for n, a, d in
         (('left', (0, 0, 1), 45), ('right', (0, 0, 1), -45), ('down', (1, 0, 0), 30), ('up', (1, 0, 0), -30))}


def main(path, styles):
    kit = Head(path)
    V, F, N, J, W, _ = kit.all
    F = sewn(V, F)
    fine, bad = {k: (posed(V, J, W, turned(kit, *p)), turned(kit, *p)) for k, p in POSES.items()}, []
    for n in kit.doc['nodes']:
        if not n.get('name', '').startswith('Hair_') or styles and n['name'] not in styles:
            continue
        for p in kit.doc['meshes'][n['mesh']]['primitives']:
            painted = kit.doc['materials'][p['material']]['name'].endswith('_Scalp')
            get = lambda a: accessor(kit.doc, kit.bin, p['attributes'][a])
            P, PJ, PW = work(get('POSITION')), get('JOINTS_0').astype(int), get('WEIGHTS_0').astype(float)
            _, _, C = igl.point_mesh_squared_distance(P, V, F)
            rest = above(P, V, F) * 1000
            near = (np.abs(rest) < 3) & (np.linalg.norm(P - C, axis=1) * 1000 < 3.2)
            over = near & (rest > .1)
            worst = []
            for name, (S, M) in fine.items():
                h = above(posed(P, PJ, PW, M), S, F) * 1000
                worst.append((np.abs(h - rest)[near].max(initial=0), (over & (h < 0)).sum(), name, P[near][np.abs(h - rest)[near].argmax()] if near.any() else 0))
            d, _, name, spot = max(worst, key=lambda x: x[0])
            under = max(x[1] for x in worst)
            print(f"{n['name']} {'scalp' if painted else 'hair '}: {near.sum()} corners by the skin, moved at most {d:.2f} mm against it ({name}, at {np.round(spot, 3).tolist()}), "
                  f'{under} go under it')
            if painted and under > 2:
                bad.append(n['name'])
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], sys.argv[2:]))
