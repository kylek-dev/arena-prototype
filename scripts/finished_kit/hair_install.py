"""Puts the female's hairstyles (hair_build.py, ADR 0188) into her kit, in place.

    python hair_install.py [KIT.glb] [--out DIR] [--pieces DIR] [--only Waves,LowBun]

Every `Hair_*` node of the kit goes and the styles below come, with their entries in the kit.json beside the GLB: group
`hair` in this order (the first is what a look without a style of this kit gets), materials, morphNodes, faceTargets, triangles.
With --out the changed kit goes to that directory and the given one stays. All else keeps its bytes. A kit that has its faces
(female_faces.py) gives each style its share of them. It takes weights from the skin of the kit it is given, so run it
again after those change; it can run again at any time."""
import io
import json
import os
import sys

import igl
import numpy as np
from PIL import Image
from scipy.spatial import cKDTree

from bodies import ART
from gltfkit import accessor, read_glb, write_glb
from hair_build import KIT, STYLES
from hair_mesh import Head, smooth
from hair_turn import POSES, posed, turned

JPEG = dict(colour=(80, 2), normal=(84, 2))
NORMALS = 1024                                          # the strands are in the paint; the shape needs fewer pixels
FACES = ['Broad', 'Lean', 'Rugged']
LEATHER = [.060, .040, .028, 1]                        # what the grey paint of bands is multiplied with (linear)
LIFT = .0005                                           # the painted scalp lies this far above the skin


def gltf(p):
    return np.stack([p[..., 0], p[..., 2], -p[..., 1]], -1)


class Kit:
    def __init__(self, path):
        self.doc, self.bin = read_glb(path)
        self.none = {}

    def view(self, data, target=None):
        self.bin += b'\0' * (-len(self.bin) % 4)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(data))
        if target:
            v['target'] = target
        self.bin += data
        self.doc['bufferViews'].append(v)
        return len(self.doc['bufferViews']) - 1

    def array(self, a, kind, ctype=5126, target=34962, bounds=False):
        a = np.ascontiguousarray(a, {5126: '<f4', 5123: '<u2', 5125: '<u4', 5121: 'u1'}[ctype])
        d = dict(bufferView=self.view(a.tobytes(), target), componentType=ctype, count=len(a), type=kind)
        if bounds:
            d['min'], d['max'] = a.min(0).tolist(), a.max(0).tolist()
        self.doc['accessors'].append(d)
        return len(self.doc['accessors']) - 1

    def weights(self, W):
        """As sixteen-bit shares of one."""
        w = np.round(W * 65535).astype(int)
        w[np.arange(len(w)), w.argmax(1)] += 65535 - w.sum(1)
        i = self.array(w, 'VEC4', 5123)
        self.doc['accessors'][i]['normalized'] = True
        return i

    def picture(self, img, name, jpeg=None, sampler=0):
        out = io.BytesIO()
        if jpeg:
            img.convert('RGB').save(out, 'JPEG', quality=jpeg[0], subsampling=jpeg[1], optimize=True)
        else:
            img.save(out, 'PNG', optimize=True)
        self.doc['images'].append(dict(name=name, mimeType='image/jpeg' if jpeg else 'image/png', bufferView=self.view(out.getvalue())))
        self.doc['textures'].append(dict(sampler=sampler, source=len(self.doc['images']) - 1))
        return len(self.doc['textures']) - 1

    def primitive(self, P, N, UV, J, W, F, material, morphs):
        at = dict(POSITION=self.array(gltf(P), 'VEC3', bounds=True), NORMAL=self.array(gltf(N), 'VEC3'), TEXCOORD_0=self.array(UV, 'VEC2'),
                  JOINTS_0=self.array(J, 'VEC4', 5121), WEIGHTS_0=self.weights(W))
        return dict(attributes=at, indices=self.array(F.ravel(), 'SCALAR', 5123, 34963), material=material,
                    targets=[dict(POSITION=self.still(morphs[k])) for k in range(len(morphs))])

    def still(self, d):
        """A morph target's moves, only those of the corners that move; one that moves nothing is kept once for a number of corners."""
        d = np.where(np.linalg.norm(d, axis=1, keepdims=True) < 1.5e-4, 0, d).astype('<f4')
        at = np.where(d.any(1))[0].astype('<u2')
        if len(at) > .8 * len(d):
            return self.array(d, 'VEC3', bounds=True)
        if len(at):
            self.doc['accessors'].append(dict(
                componentType=5126, count=len(d), type='VEC3', min=d.min(0).tolist(), max=d.max(0).tolist(),
                sparse=dict(count=len(at), indices=dict(bufferView=self.view(at.tobytes()), componentType=5123), values=dict(bufferView=self.view(d[at].tobytes())))))
            return len(self.doc['accessors']) - 1
        if len(d) not in self.none:
            self.none[len(d)] = self.array(d, 'VEC3', bounds=True)
        return self.none[len(d)]

    def tidy(self):
        """Drops what nothing uses any more, keeping the order of the rest; the bytes kept are copied as they are."""
        g = self.doc

        def prune(items, used):
            to = {o: n for n, o in enumerate(sorted(used))}
            g[items] = [g[items][o] for o in sorted(used)]
            return to
        used = {p['material'] for m in g['meshes'] for p in m['primitives']}
        used |= {i for i, m in enumerate(g['materials']) if not m['name'].startswith('Hair_')}
        to = prune('materials', used)
        for m in g['meshes']:
            for p in m['primitives']:
                p['material'] = to[p['material']]
        slots = lambda: [t for m in g['materials'] for t in (m.get('pbrMetallicRoughness', {}).get('baseColorTexture'), m.get('normalTexture'),
                         m.get('pbrMetallicRoughness', {}).get('metallicRoughnessTexture'), m.get('occlusionTexture'), m.get('emissiveTexture')) if t]
        to = prune('textures', {t['index'] for t in slots()})
        for t in slots():
            t['index'] = to[t['index']]
        to = prune('images', {t['source'] for t in g['textures']})
        for t in g['textures']:
            t['source'] = to[t['source']]
        holders = []
        for m in g['meshes']:
            for p in m['primitives']:
                holders += [(p['attributes'], k) for k in p['attributes']] + [(p, 'indices')] + [(t, k) for t in p.get('targets', []) for k in t]
        for s in g['skins']:
            holders.append((s, 'inverseBindMatrices'))
        for c in g.get('animations', []):
            for s in c['samplers']:
                holders += [(s, 'input'), (s, 'output')]
        to = prune('accessors', {h[k] for h, k in holders})
        for h, k in holders:
            h[k] = to[h[k]]
        users = [a for a in g['accessors'] if 'bufferView' in a] + [i for i in g['images'] if 'bufferView' in i] + \
            [a['sparse'][k] for a in g['accessors'] if 'sparse' in a for k in ('indices', 'values')]
        old, blob = g['bufferViews'], self.bin
        to = prune('bufferViews', {u['bufferView'] for u in users})
        for u in users:
            u['bufferView'] = to[u['bufferView']]
        self.bin = bytearray()
        for v in g['bufferViews']:
            data = blob[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
            self.bin += b'\0' * (-len(self.bin) % 4)
            v['byteOffset'] = len(self.bin)
            self.bin += data


class Skin:
    """Weights and face shapes for points near her head."""

    def __init__(self, head):
        self.h, self.n, self.at = head, len(head.joints), head.joints.index('Head')

    def of(self, which, P):
        V, F, N, J, W, D = getattr(self.h, which)
        d2, f, C = igl.point_mesh_squared_distance(P, V, F)
        L = igl.barycentric_coordinates_tri(C, V[F[f, 0]], V[F[f, 1]], V[F[f, 2]])
        L[~np.isfinite(L).all(1)] = 1 / 3
        L = np.clip(L, 0, 1)
        L /= L.sum(1, keepdims=True)
        out = np.zeros((len(P), self.n))
        for k in range(3):
            np.add.at(out, (np.arange(len(P))[:, None].repeat(4, 1), J[F[f, k]]), W[F[f, k]] * L[:, k:k + 1])
        return np.sqrt(d2), out, np.einsum('nk,nkij->nij', L, D[F[f]])

    def held(self, P, i, w, reach=.003):
        """The weights of what touches the skin, fitted so it keeps its place on it while the head turns and nods: a
        corner within a skin triangle does not move quite as the triangle does."""
        V, F, _, J, W, _ = self.h.skull
        d2, f, C = igl.point_mesh_squared_distance(P, V, F)
        s = np.where(d2 < reach ** 2)[0]
        L = igl.barycentric_coordinates_tri(C[s], V[F[f[s], 0]], V[F[f[s], 1]], V[F[f[s], 2]])
        ok = np.isfinite(L).all(1)
        s, L = s[ok], L[ok]
        T = F[f[s]]

        def frame(S):
            a, b, c = S[T[:, 0]], S[T[:, 1]], S[T[:, 2]]
            n = np.cross(b - a, c - a)
            n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
            return np.einsum('nk,nkj->nj', L, S[T]), n
        at, n = frame(V)
        up = ((P[s] - at) * n).sum(1, keepdims=True)
        side = P[s] - at - up * n
        A, w0 = np.zeros((len(s), 4, 4)), w[s].astype(float)
        for pose in POSES.values():
            M = turned(self.h, *pose)
            at, n = frame(posed(V, J, W, M))
            goal = at + up * n + side
            e = np.einsum('nkij,nj->nki', M[i[s]][:, :, :3, :3], P[s]) + M[i[s]][:, :, :3, 3] - goal[:, None]
            e = np.concatenate([e, 3 * (e * n[:, None]).sum(2, keepdims=True)], 2)          # above all neither in nor out
            A += e @ e.transpose(0, 2, 1)
        used = w0 > 0
        A += np.eye(4) * 1e-6
        # least squares with the sum kept at 1, for the joints in use
        K = np.zeros((len(s), 5, 5))
        K[:, :4, :4] = A * used[:, :, None] * used[:, None] + np.eye(4) * ~used[:, None]
        K[:, :4, 4] = K[:, 4, :4] = used
        r = np.concatenate([1e-6 * w0, np.ones((len(s), 1))], 1)
        x = np.clip(np.linalg.solve(K, r[..., None])[:, :4, 0], 0, 1) * used
        w = w.copy()
        w[s] = x / x.sum(1, keepdims=True)
        return w

    def weights(self, P):
        """Hair by the skin goes with the skin of head and neck, so its edge keeps its place. What stands off goes with the head,
        and further down with neck and back, in that order, by its height alone, so that no lock is torn between two bones: from
        the nape on behind her, from the chin on before her, where locks must turn with the face. Raised arms do not pull it."""
        d, w, _ = self.of('skull', P)
        joint = lambda name: np.eye(self.n)[self.h.joints.index(name)]
        z, front = P[:, 2], smooth(-P[:, 1], -.03, .02)
        first = (1 - front) * 1.655 + front * 1.575                           # where the head begins to lose hold of it
        neck = 1 - smooth(z, first - .125, first)
        back = 1 - smooth(z, first - .235, first - .09)
        free = joint('Head') * ((1 - neck) * (1 - back))[:, None] + joint('neck_01') * (neck * (1 - back))[:, None] + joint('spine_03') * back[:, None]
        near = ((1 - smooth(d, .003, .010)) * smooth(z, 1.56, 1.585))[:, None]
        w = w * near + free * (1 - near)
        i = np.argsort(-w, 1)[:, :4]
        w = np.take_along_axis(w, i, 1)
        w[w < 1e-3] = 0
        w /= w.sum(1, keepdims=True)
        i[w == 0] = 0
        w = np.where((z > 1.575)[:, None], self.held(P, i, w), w)
        return i, w.astype(np.float32)


class Muscles:
    """How far the skin under hair that hangs on neck, shoulders, back and chest rises with the muscle slider (muscle.py)."""

    def __init__(self, head):
        V, M = [], []
        for name in ('Body_Neck', 'Body_Chest', 'Body_Shoulders', 'Body_Abdomen'):
            mesh = head.doc['meshes'][next(n['mesh'] for n in head.doc['nodes'] if n.get('name') == name)]
            names = mesh.get('extras', {}).get('targetNames', [])
            if 'Muscle' in names:
                for p in mesh['primitives']:
                    V.append(accessor(head.doc, head.bin, p['attributes']['POSITION']))
                    M.append(accessor(head.doc, head.bin, p['targets'][names.index('Muscle')]['POSITION']))
        self.tree, self.moves = (cKDTree(np.concatenate(V)), np.concatenate(M)) if V else (None, None)

    def under(self, P):
        """P in glTF space."""
        if self.tree is None:
            return np.zeros((len(P), 3), np.float32)
        d, i = self.tree.query(P, k=24)
        w = np.exp(-((d - d[:, :1]) / .012) ** 2)
        m = (self.moves[i] * w[..., None]).sum(1) / w.sum(1)[:, None]
        m *= ((1 - smooth(d[:, 0], .025, .07)) * smooth(1.60 - P[:, 1], 0, .04))[:, None]
        return m.astype(np.float32)


class Shares:
    """What each of her faces does to hair (female_faces.py); a kit without them gets still targets in the places of the first three."""

    def __init__(self, kit):
        self.names, self.head = FACES, None
        if 'faces' in kit.doc['asset'].get('extras', {}):
            import female_faces
            self.all = female_faces.FACES.values()
            self.names, self.quiet = [f[0] for f in self.all], female_faces.QUIET
            self.head = female_faces.Head(kit.doc, kit.bin)

    def of(self, pieces):
        """pieces: positions (glTF space) -> for each, the moves for each face."""
        if not self.head:
            return [[np.zeros((len(p), 3), np.float32)] * 3 for p in pieces]
        out = [[] for _ in pieces]
        for _, mix, hand in self.all:
            self.head.face(mix, **hand)
            for p, o in zip(pieces, out):
                d = self.head.on_hair(p)
                o.append((d if np.linalg.norm(d, axis=1).max() >= self.quiet else d * 0).astype(np.float32))
        return out


def split(F, UV):
    """Corners of the glTF mesh: one for each place and spot of the picture. -> which corner of F each is, triangles"""
    c = F.ravel()
    _, first, inv = np.unique(np.concatenate([c[:, None], np.round(UV.reshape(-1, 2) * 1e5).astype(np.int64)], 1), axis=0, return_index=True, return_inverse=True)
    return first, inv.reshape(-1, 3)


def install(path, out, pieces, names):
    kit = Kit(path)
    g = kit.doc
    head, skin = Head(path), None
    skin = Skin(head)
    shares, muscles = Shares(kit), Muscles(head)
    olds = [i for i, n in enumerate(g['nodes']) if n.get('name', '').startswith('Hair_')]
    like = {k: v for k, v in g['nodes'][olds[0]].items() if k not in ('children', 'mesh', 'name')}
    parent = next((n for n in g['nodes'] if olds[0] in n.get('children', [])), None) or g['scenes'][g.get('scene', 0)]
    clamp = dict(magFilter=9729, minFilter=9987, wrapS=33071, wrapT=33071)
    if clamp not in g['samplers']:
        g['samplers'].append(clamp)
    clamp = g['samplers'].index(clamp)
    slots = list(olds)
    for i in olds:
        g['meshes'][g['nodes'][i]['mesh']]['primitives'] = []
    free = [g['nodes'][i]['mesh'] for i in olds]
    triangles, materials, muscled = {}, {}, {}

    def material(name, colour, factor=(1, 1, 1, 1), **more):
        g['materials'].append(dict(name=name, pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=.9, baseColorFactor=list(factor),
                                                                        baseColorTexture=dict(index=colour)), **more))
        return len(g['materials']) - 1
    for name in names:
        d, node = np.load(f'{pieces}/{name}.npz'), 'Hair_' + name
        st = STYLES[name]
        colour, normal = (kit.picture(Image.open(f'{pieces}/{name}{s}.png').resize((r, r), Image.LANCZOS), f'{node}_{t}', JPEG[k])
                          for s, t, k, r in (('', 'BaseColor', 'colour', st.colour), ('_n', 'Normal', 'normal', NORMALS)))
        painted = kit.picture(Image.open(f'{pieces}/{name}_s.png'), node + '_Scalp_BaseColor', sampler=clamp)
        J, W = skin.weights(d['V'])
        parts = []
        for band in (False, True):
            f = d['band'] == band
            if f.any():
                first, tri = split(d['F'][f], d['UV'][f])
                c = d['F'][f].ravel()[first]
                mat = material(node + '_Band', colour, LEATHER, normalTexture=dict(index=normal), doubleSided=True) if band else \
                    material(node, colour, normalTexture=dict(index=normal), doubleSided=True)
                parts.append((d['V'][c], d['N'][c], d['UV'][f].reshape(-1, 2)[first], J[c], W[c], tri, mat))
        used = d['scalp']
        SV, _, SN, SJ, SW, _ = head.skull
        parts.append((SV[used] + SN[used] * LIFT, SN[used], d['scalp_uv'], SJ[used], SW[used].astype(np.float32), d['scalp_f'],
                      material(node + '_Scalp', painted, alphaMode='BLEND')))
        moves = shares.of([gltf(p[0]) for p in parts])
        targets, grown = list(shares.names), [muscles.under(gltf(p[0])) for p in parts]
        if max(np.linalg.norm(m, axis=1).max() for m in grown) > .0005:
            muscled[node] = len(targets)
            targets.append('Muscle')
            moves = [m + [n] for m, n in zip(moves, grown)]
        mesh = dict(name=node, primitives=[kit.primitive(*p, m) for p, m in zip(parts, moves)], weights=[0.0] * len(targets), extras=dict(targetNames=targets))
        triangles[node] = sum(len(p[5]) for p in parts)
        materials |= {node: dict(tint='hair'), node + '_Scalp': dict(tint='hair')}
        if slots:
            i, m = slots.pop(0), free.pop(0)
            g['meshes'][m] = mesh
        else:
            g['nodes'].append({})
            g['meshes'].append(mesh)
            i, m = len(g['nodes']) - 1, len(g['meshes']) - 1
            parent.setdefault('children' if 'name' in parent else 'nodes', []).append(i)
        g['nodes'][i] = like | dict(name=node, mesh=m)
        print(f'{node}: {" + ".join(str(len(p[5])) for p in parts)} = {triangles[node]} triangles')
    for i, m in zip(slots, free):                                             # fewer styles than before
        parent['children' if 'name' in parent else 'nodes'].remove(i)
        g['nodes'][i] = dict(name='Unused')
        g['meshes'][m] = json.loads(json.dumps(g['meshes'][g['nodes'][olds[0]]['mesh']]))
    kit.tidy()
    os.makedirs(os.path.dirname(out), exist_ok=True)
    write_glb(out + '.part', g, kit.bin)
    os.replace(out + '.part', out)

    k = json.load(open(os.path.join(os.path.dirname(path), 'kit.json')))
    mine = lambda n: n.startswith('Hair_')
    nodes = ['Hair_' + n for n in names]
    k['groups']['hair'] = [o for o in k['groups']['hair'] if o['id'] == 'none'] + \
        [dict(id='Hair_' + n, label=STYLES[n].label, nodes=['Hair_' + n], replaces=['Hair_' + o for o in STYLES[n].replaces]) for n in names]
    k['materials'] = {n: m for n, m in k['materials'].items() if not mine(n)} | materials
    at = next(i for i, n in enumerate(k['morphNodes']) if mine(n))
    rest = [n for n in k['morphNodes'] if not mine(n)]
    k['morphNodes'] = rest[:at] + nodes + rest[at:]
    k['triangles'] = {n: t for n, t in k['triangles'].items() if not mine(n)} | triangles
    if 'build' in k:
        k['build']['nodes'] = {n: t for n, t in k['build']['nodes'].items() if not mine(n)} | muscled
    if 'faceTargets' in k:
        k['faceTargets'] = {n: t for n, t in k['faceTargets'].items() if not mine(n)} | {n: list(range(len(shares.names))) for n in nodes}
    with open(os.path.join(os.path.dirname(out), 'kit.json'), 'w') as f:
        f.write(json.dumps(k, indent=1))
    print('wrote', out, os.path.getsize(out))


if __name__ == '__main__':
    a = sys.argv[1:]
    opt = lambda k, d: a[a.index(k) + 1] if k in a else d
    path = a[0] if a and not a[0].startswith('--') else KIT
    to = opt('--out', None)
    install(path, os.path.join(to, os.path.basename(path)) if to else path, opt('--pieces', ART + '/hair-new/pieces'),
            opt('--only', ','.join(STYLES)).split(','))
