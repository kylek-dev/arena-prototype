"""Puts the female's hairstyles (hair_build.py, ADR 0182) into her kit, in place.

    python hair_edges.py [KIT.glb] [--out DIR] [--pieces DIR] [--only Braid,Bob]

Replaces the hair nodes and the Hair_Scalp material, adds the new styles, and enters them in the kit.json beside the
GLB: group `hair`, materials, morphNodes, triangles. With --out the changed kit goes to that directory and the given
one stays. Everything else keeps its bytes: clips, weights, other meshes, textures, and whatever tint the brows have.
It can run before or after any other script that changes the kit, and again."""
import io
import json
import os
import sys

import igl
import numpy as np
from PIL import Image
from scipy import ndimage

from bodies import ART
from gltfkit import read_glb, write_glb
from hair_rim import Head, by_ear, compact, look, plane, rims, smooth
from hair_turn import POSES, above, posed, sewn, turned

KITS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../assets/characters/kits')
STYLES = [('Braid', 'Braid'), ('Bob', 'Bob'), ('Pixie', 'Pixie'), ('Bun', 'Bun'),
          ('Ponytail', 'High ponytail'), ('Crown', 'Crown braid'), ('LongLoose', 'Long')]
SKIN_NEAR, SKIN_FAR = .008, .020                       # build_kit.py: hair by the skin moves with it, further out with Head
JPEG = dict(colour=(90, 2), normal=(95, 0))
FACES = ['Broad', 'Lean', 'Rugged']


def gltf(p):
    return np.stack([p[..., 0], p[..., 2], -p[..., 1]], -1)


class Kit:
    def __init__(self, path):
        self.doc, self.bin = read_glb(path)

    def view(self, data, target=None):
        self.bin += b'\0' * (-len(self.bin) % 4)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(data))
        if target:
            v['target'] = target
        self.bin += data
        self.doc['bufferViews'].append(v)
        return len(self.doc['bufferViews']) - 1

    def array(self, a, kind, ctype=5126, target=34962, bounds=False):
        a = np.ascontiguousarray(a, {5126: '<f4', 5123: '<u2', 5125: '<u4'}[ctype])
        d = dict(bufferView=self.view(a.tobytes(), target), componentType=ctype, count=len(a), type=kind)
        if bounds:
            d['min'], d['max'] = a.min(0).tolist(), a.max(0).tolist()
        self.doc['accessors'].append(d)
        return len(self.doc['accessors']) - 1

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
                  JOINTS_0=self.array(J, 'VEC4', 5123), WEIGHTS_0=self.array(W, 'VEC4'))
        return dict(attributes=at, indices=self.array(F.ravel(), 'SCALAR', 5123, 34963), material=material,
                    targets=[dict(POSITION=self.array(gltf(morphs[:, k]), 'VEC3', bounds=True)) for k in range(3)])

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
        users = [a for a in g['accessors'] if 'bufferView' in a] + [i for i in g['images'] if 'bufferView' in i]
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


def strokes(width=512, height=256, seed=5):
    """The painted hairline: fine strokes that start scattered at the bottom of v (0, clear) and close up towards v = 1.
    It repeats sideways."""
    rng = np.random.default_rng(seed)
    S = 2
    a, g = np.zeros((height * S, width * S)), np.full((height * S, width * S), .60)
    y = np.arange(height * S)
    v = (y + .5) / (height * S)
    n = 1100
    start = np.sort(rng.beta(2.2, 1.3, n) * .84)[::-1]
    for i in range(n):
        t = np.clip((v - start[i]) / (1 - start[i]), 0, 1)
        x = rng.uniform(0, width * S) + rng.normal(0, 60) * S * (1 - v) + rng.normal(0, 7) * S * np.sin(t * 3)
        half = S * rng.uniform(.8, 2.2) * smooth(t, 0, .6)
        tone, full = np.clip(rng.normal(.64, .07), .45, .82), rng.uniform(.35, .85)
        for dx in range(-3 * S, 3 * S + 1):
            c = np.clip(half - abs(dx) + .5, 0, 1) * (t > 0)
            ix = (np.floor(x).astype(int) + dx) % (width * S)
            keep = c > 0
            a[y[keep], ix[keep]] = np.maximum(a[y[keep], ix[keep]], c[keep] * full * smooth(t[keep], 0, .5))
            w = c[keep] * .8
            g[y[keep], ix[keep]] = g[y[keep], ix[keep]] * (1 - w) + tone * w
    soft = smooth(v, .12, .84)[:, None]                                       # under them the skin darkens evenly
    a = np.maximum(1 - (1 - a * .8) * (1 - soft ** 1.6), smooth(v, .6, .84)[:, None])
    down = lambda m: m.reshape(height, S, width, S).mean((1, 3))
    a, g = down(a), down(g)
    a = ndimage.gaussian_filter(a, .7, mode=('nearest', 'wrap'))
    a[0] = 0
    rgb = g[..., None] * np.array([1, 1, .76 / .78])
    return Image.fromarray((np.clip(np.dstack([rgb, a]), 0, 1) * 255 + .5).astype(np.uint8), 'RGBA')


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

    def clear(self, P, N, gap=.00015, most=.0012):
        """The painted hairline's weights, and its corners raised where a turn of the head would sink them in the skin."""
        V, F, _, J, W, _ = self.h.skull
        F = sewn(V, F)
        lift = np.zeros(len(P))
        for _ in range(4):
            i, w, _ = self.weights(P + N * lift[:, None], [])
            low = np.min([above(posed(P + N * lift[:, None], i, w, turned(self.h, *pose)), posed(V, J, W, turned(self.h, *pose)), F)
                          for pose in POSES.values()], 0)
            lift = np.clip(lift + np.maximum(gap - low, 0), 0, most)
        P = P + N * lift[:, None]
        return *self.weights(P, []), P

    def weights(self, P, hang, tail=None):
        """As build_kit.py: by the skin like the skin, 20 mm out rigid on the head. What is combed to the head goes by head
        and neck (the nape's hair lies on the neck), locks that hang free by the head alone, or they tear where one side
        of them is nearer the neck; further down they follow neck and back. `tail`: a braid, turned slice by slice."""
        combed = not len(hang) or bool(hang[1])
        d, w, morph = self.of('skull' if combed else 'head', P)
        t = np.clip((SKIN_FAR - d) / (SKIN_FAR - SKIN_NEAR), 0, 1)[:, None]
        w = w * t
        w[:, self.at] += 1 - t[:, 0]
        fit = np.ones(len(P), bool) if combed else P[:, 2] > 1.60
        if len(hang):
            back = hang[2]
            X, high = P.copy(), self.of('head', P)[0]
            if tail is not None and tail.any():
                z = np.round(P[tail, 2] / .01).astype(int)
                k = np.unique(z)
                for a in (0, 1):
                    X[tail, a] = np.interp(P[tail, 2], k * .01, ndimage.gaussian_filter1d([P[tail, a][z == i].mean() for i in k], 1.5))
                fit &= ~tail
            on = self.of('body', X)[1]
            if back:                                                          # lies on the back: raised arms leave it alone
                arms = np.array([j.startswith(('shoulder', 'clavicle', 'upperarm', 'lowerarm', 'hand')) for j in self.h.joints])
                on[:, self.h.joints.index('spine_03')] += on[:, arms].sum(1)
                on[:, arms] = 0
                # and turns with head, neck and back in that order over a hand's length, or it folds at the neck
                neck = np.zeros(self.n)
                neck[self.h.joints.index('neck_01')] = 1
                lies = (1 - smooth(self.of('body', X)[0], .008, .035)) * smooth(1.55 - P[:, 2], 0, .04)
                on = neck + (on - neck) * np.maximum(1 - smooth(P[:, 2], 1.40, 1.60), lies)[:, None]
                t = (1 - smooth(P[:, 2], 1.44, 1.69)) * np.clip((high - .010) / .025, 0, 1)
                if tail is not None and tail.any():
                    t = np.where(tail, 1 - smooth(P[:, 2], 1.44, 1.69), 0)
                    w[tail] = np.eye(self.n)[self.at]
            else:
                on = np.eye(self.n)[[self.h.joints.index('neck_01')]]             # ends above the shoulders: no part of theirs
                t = .6 * (1 - smooth(P[:, 2], 1.49, 1.68)) * np.clip((high - .010) / .025, 0, 1)
            w = w * (1 - t[:, None]) + on * t[:, None]
        i = np.argsort(-w, 1)[:, :4]
        w = np.take_along_axis(w, i, 1)
        w[w < 1e-3] = 0
        w /= w.sum(1, keepdims=True)
        i[w == 0] = 0
        w = np.where(fit[:, None], self.held(P, i, w), w)
        return i, w.astype(np.float32), morph


def roots(head, field):
    """Her own scalp under a parting, painted as roots, a little above the skin. -> V, N, UV, F."""
    V, F, N = head.head[:3]
    uz, _ = plane(V)
    f = look(field, np.stack([uz[:, 0], np.minimum(uz[:, 1], 1.795)], 1))
    side = (V[:, 2] > 1.645) & (np.abs(uz[:, 0]) > .045) & (by_ear(uz) > 1.0)   # where locks stand off at the temples
    ok = (f > -3) & ((V[:, 2] > 1.712) | side) & (V[:, 1] < .045)
    F = F[ok[F].all(1)]
    V, F, N, f, uz = compact(V, F, N, f, uz)
    edge = np.unique(rims(F))
    v = smooth(f, .5, 6)
    out = np.zeros(len(V), bool)
    out[edge] = True
    v[out & (V[:, 2] < 1.76)] = 0
    return V + N * .0007, N, np.stack([uz[:, 0] / .04, v], 1), F


def install(path, out, pieces, styles=STYLES):
    kit = Kit(path)
    g = kit.doc
    head = Head(path)
    skin = Skin(head)
    group = [n for n in g['nodes'] if n.get('name', '').startswith('Hair_')]
    parent = next(n for n in g['nodes'] if any(g['nodes'][c].get('name') == 'Hair_Braid' for c in n.get('children', []))) \
        if any(g['nodes'][c].get('name') == 'Hair_Braid' for n in g['nodes'] for c in n.get('children', [])) else None
    sampler = dict(magFilter=9729, minFilter=9987, wrapS=10497, wrapT=33071)
    if sampler not in g['samplers']:
        g['samplers'].append(sampler)
    named = {m['name']: i for i, m in enumerate(g['materials'])}

    def material(name, **new):
        m = dict(name=name, pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=.9, baseColorFactor=[1, 1, 1, 1]))
        m['pbrMetallicRoughness']['baseColorTexture'] = dict(index=new.pop('colour'))
        m.update(new)
        if name in named:
            g['materials'][named[name]] = m
        else:
            named[name] = len(g['materials'])
            g['materials'].append(m)
        return named[name]
    scalp = material('Hair_Scalp', colour=kit.picture(strokes(), 'Hair_Scalp_BaseColor', sampler=g['samplers'].index(sampler)), alphaMode='BLEND')
    triangles = {}
    for name, _ in styles:
        d = np.load(f'{pieces}/{name}.npz')
        node = 'Hair_' + name
        tex = [kit.picture(Image.open(f'{pieces}/{name}{s}.png'), f'{node}_{t}', JPEG[k]) for s, t, k in (('', 'BaseColor', 'colour'), ('_n', 'Normal', 'normal'))]
        mat = material(node, colour=tex[0], normalTexture=dict(index=tex[1]), doubleSided=True)
        c = d['F'].ravel()
        uv = d['UV'].reshape(-1, 2)
        _, first, inv = np.unique(np.concatenate([c[:, None], np.round(uv * 1e5).astype(np.int64)], 1), axis=0, return_index=True, return_inverse=True)
        P = d['V'][c[first]]
        J, W, M = skin.weights(d['V'], d['hang'], d['tail'])
        prims = [kit.primitive(P, d['N'][c[first]], uv[first], J[c[first]], W[c[first]], inv.reshape(-1, 3), mat, M[c[first]])]
        sv, sf, su = d['strip_v'], d['strip_f'], d['strip_uv']
        sn = head.nearest(sv)[3]
        if d['layer']:
            rv, rn, ru, rf = roots(head, d['field'].astype(float))
            sf, sv, sn, su = np.concatenate([sf, rf + len(sv)]), np.concatenate([sv, rv]), np.concatenate([sn, rn]), np.concatenate([su, ru])
        J, W, M, sv = skin.clear(sv, sn)
        prims.append(kit.primitive(sv, sn, su, J, W, sf, scalp, M))
        triangles[node] = len(d['F']) + len(sf)
        assert triangles[node] <= 8000, f'{node}: {triangles[node]} triangles, over the 8000 of a piece (ADR 0053)'
        mesh = dict(name=node, primitives=prims, weights=[0.0] * 3, extras=dict(targetNames=FACES))
        old = next((n for n in group if n['name'] == node), None)
        if old:
            g['meshes'][old['mesh']] = mesh
        else:
            like = group[0]
            g['meshes'].append(mesh)
            g['nodes'].append({**{k: v for k, v in like.items() if k not in ('children',)}, 'name': node, 'mesh': len(g['meshes']) - 1})
            i = len(g['nodes']) - 1
            (parent['children'] if parent else g['scenes'][g.get('scene', 0)]['nodes']).append(i)
        print(f'{node}: {len(d["F"])} + {len(sf)} triangles')
    kit.tidy()
    os.makedirs(os.path.dirname(out), exist_ok=True)
    write_glb(out + '.part', g, kit.bin)
    os.replace(out + '.part', out)

    k = json.load(open(os.path.join(os.path.dirname(path), 'kit.json')))
    known = {o['id']: o for o in k['groups']['hair']}
    for name, label in styles:
        node = 'Hair_' + name
        if node not in known:
            k['groups']['hair'].append(dict(id=node, label=label, nodes=[node]))
        k['materials'].setdefault(node, dict(tint='hair'))
        if node not in k['morphNodes']:
            last = max(i for i, n in enumerate(k['morphNodes']) if n.startswith('Hair_'))
            k['morphNodes'].insert(last + 1, node)
        k['triangles'][node] = triangles[node]
    k['materials'].setdefault('Hair_Scalp', dict(tint='hair'))
    with open(os.path.join(os.path.dirname(out), 'kit.json'), 'w') as f:
        f.write(json.dumps(k, indent=1))
    print('wrote', out, os.path.getsize(out))


if __name__ == '__main__':
    a = sys.argv[1:]
    opt = lambda k, d: a[a.index(k) + 1] if k in a else d
    path = a[0] if a and not a[0].startswith('--') else os.path.join(KITS, 'meshy-human-female/meshy-human-female.glb')
    to = opt('--out', None)
    only = opt('--only', None)
    install(path, os.path.join(to, os.path.basename(path)) if to else path, opt('--pieces', ART + '/hair-work/pieces'),
            [s for s in STYLES if not only or s[0] in only.split(',')])
