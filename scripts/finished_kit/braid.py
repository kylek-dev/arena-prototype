"""Takes the scraps of the bust's back off the underside of the female's braid, in place, after hair_low.py's kit is installed.

    python braid.py [KIT.glb]

The braid was cut out of a generated bust by where hair was painted. Between 1.39 and 1.50 m a stack of thin slivers of
her back stayed under it, painted like hair, and showed beside the braid as a pale strip on her top (seen by the user,
2026-12-22). They lie nearer the back than the braid's own round section: `CUT` runs between the two. What the cut opens,
on the side that faces her back, is closed again with the vertices already there. Only the triangle list changes.

Running it twice changes nothing more."""
import os
import sys

import numpy as np

from gltfkit import accessor, read_glb
from mend import KITS, write

NODE = 'Hair_Braid'
# Height, and how far forward (glTF +z, metres) the braid itself reaches there.
CUT = np.array([(1.385, -.1478), (1.40, -.1478), (1.42, -.1418), (1.43, -.1430), (1.44, -.1462), (1.46, -.1380),
                (1.48, -.1300), (1.495, -.1262)])


def welded(V, faces):
    _, ids = np.unique(np.round(V * 1e5).astype(int), axis=0, return_inverse=True)
    return ids.ravel()[faces]


def rims(f):
    """Directed edges that have no face on their other side, start to end."""
    edges = {(int(t[i]), int(t[(i + 1) % 3])) for t in f for i in range(3)}
    return {(a, b) for a, b in edges if (b, a) not in edges}


def pieces(f):
    root = {}

    def find(a):
        while root.setdefault(a, a) != a:
            root[a] = root[root[a]]
            a = root[a]
        return a
    for a, b, c in f:
        root[find(b)] = find(a)
        root[find(c)] = find(a)
    return np.array([find(t[0]) for t in f])


def closed(points, loop):
    """Triangles over a loop: always the corner that makes the shortest new edge."""
    loop, out = list(loop), []
    while len(loop) > 3:
        n = len(loop)
        i = min(range(n), key=lambda i: np.linalg.norm(points[loop[i - 1]] - points[loop[(i + 1) % n]]))
        out.append((loop[i - 1], loop[i], loop[(i + 1) % n]))
        del loop[i]
    return out + ([tuple(loop)] if len(loop) == 3 else [])


def cleaned(V, faces):
    f = welded(V, faces)
    before = rims(f)
    middle = V[faces].mean(1)
    scrap = (middle[:, 1] > CUT[0, 0]) & (middle[:, 1] < CUT[-1, 0]) & (
        middle[:, 2] > np.interp(middle[:, 1], CUT[:, 0], CUT[:, 1]))
    if scrap.sum() < 60:                                    # done before: only its own patches lie there
        return faces, 0, 0
    keep = ~scrap
    low = middle[:, 1] < 1.52
    label = np.full(len(f), -1)
    label[keep] = pieces(f[keep])
    names, sizes = np.unique(label[keep], return_counts=True)
    keep &= ~(np.isin(label, names[sizes < 60]) & low)      # and the crumbs the cut leaves
    # vertices of a hole go back to one vertex of the file each
    back = {}
    for t, w in zip(faces[keep], f[keep]):
        for v, i in zip(t, w):
            back.setdefault(int(i), int(v))
    points = {i: V[v] for i, v in back.items()}
    onward = {}
    now = rims(f[keep])
    opened = {i for edge in now - before for i in edge}     # whole outlines: one may run on into a gap the mesh had
    while more := {i for edge in now if opened & set(edge) for i in edge} - opened:
        opened |= more
    for a, b in sorted(now):
        if a in opened:
            onward.setdefault(a, []).append(b)
    caps = []
    while onward:
        start = min(onward)
        loop, at = [start], start
        while at in onward:
            to = onward[at].pop()
            if not onward[at]:
                del onward[at]
            if to == start:
                caps += [t[::-1] for t in closed(points, loop)]
                break
            if to in loop:                                  # a figure of eight: close its small half
                k = loop.index(to)
                caps += [t[::-1] for t in closed(points, loop[k:])]
                loop = loop[:k + 1]
            else:
                loop.append(to)
            at = to
    caps = np.array([[back[i] for i in t] for t in caps], faces.dtype).reshape(-1, 3)
    return np.concatenate([faces[keep], caps]), int((~keep).sum()), len(caps)


def main(path):
    doc, blob = read_glb(path)
    node = next(n for n in doc['nodes'] if n.get('name') == NODE)
    part = doc['meshes'][node['mesh']]['primitives'][0]
    index = doc['accessors'][part['indices']]
    V = accessor(doc, blob, part['attributes']['POSITION']).astype(float)
    faces = accessor(doc, blob, part['indices']).reshape(-1, 3).astype(np.int64)
    new, gone, caps = cleaned(V, faces)
    print(f'{os.path.basename(path)}: {gone} triangles of scraps gone, {caps} close the underside, {len(new)} left')
    if gone:
        index['count'] = new.size
        kind = {5123: '<u2', 5125: '<u4'}[index['componentType']]
        write(path, doc, blob, {index['bufferView']: new.astype(kind).tobytes()})


if __name__ == '__main__':
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(KITS, 'meshy-human-female/meshy-human-female.glb'))
