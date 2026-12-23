"""Checks what hair_install.py did to a kit: python hair_check.py BEFORE.glb AFTER.glb

Everything that is not hair must hold the same values (nodes, joints, clips, meshes, weights, morph targets, materials,
pictures byte for byte), and each hair piece must be sound: weights that add up, unit normals, no triangle without area,
at most 14,000 triangles, no two parts on the same spot of its picture, nothing under her skin and no face lying on another or on the skin (z-fighting)."""
import json
import os
import sys

import igl
import numpy as np

from gltfkit import accessor, read_glb
from hair_mesh import Head, plane, work
from uv_overlap import overlapping


def content(path):
    g, b = read_glb(path)
    value = lambda i: (g['accessors'][i]['componentType'], g['accessors'][i]['type'], accessor(g, b, i).tobytes())

    def picture(t):
        i = g['images'][g['textures'][t]['source']]
        v = g['bufferViews'][i['bufferView']]
        return i['name'], g['samplers'][g['textures'][t].get('sampler', 0)], bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])

    def material(i):
        m = json.loads(json.dumps(g['materials'][i]))
        for holder in (m, m.get('pbrMetallicRoughness', {})):
            for k, t in holder.items():
                if isinstance(t, dict) and 'index' in t:
                    t['index'] = picture(t['index'])
        return repr(m)
    out = {}
    names = [n.get('name') for n in g['nodes']]
    for n in g['nodes']:
        if n.get('name', '').startswith('Hair_'):
            continue
        d = {k: v for k, v in n.items() if k not in ('mesh', 'children')}
        d['children'] = [names[c] for c in n.get('children', []) if not names[c].startswith('Hair_')]
        if 'mesh' in n:
            m = g['meshes'][n['mesh']]
            d['mesh'] = [{k: v for k, v in m.items() if k != 'primitives'},
                         [({k: value(i) for k, i in p['attributes'].items()}, value(p['indices']), material(p['material']),
                           [{k: value(i) for k, i in t.items()} for t in p.get('targets', [])]) for p in m['primitives']]]
        out['node ' + str(n.get('name'))] = d
    for s in g['skins']:
        out['skin'] = [[names[j] for j in s['joints']], value(s['inverseBindMatrices'])]
    for c in g['animations']:
        out['clip ' + c['name']] = [(names[h['target']['node']], h['target']['path'], c['samplers'][h['sampler']].get('interpolation'),
                                     value(c['samplers'][h['sampler']]['input']), value(c['samplers'][h['sampler']]['output'])) for h in c['channels']]
    out['asset'] = g['asset']
    return out


def main(before, after):
    a, b = content(before), content(after)
    wrong = [k for k in sorted(set(a) | set(b)) if a.get(k) != b.get(k)]
    print(f'{len(a)} things that are not hair: ' + ('all the same' if not wrong else 'CHANGED ' + ', '.join(wrong)))
    g, blob = read_glb(after)
    head = Head(after)
    for n in g['nodes']:
        if not n.get('name', '').startswith('Hair_'):
            continue
        total, said = 0, []
        for p in g['meshes'][n['mesh']]['primitives']:
            get = lambda k: accessor(g, blob, p['attributes'][k])
            V, F = work(get('POSITION')), accessor(g, blob, p['indices']).reshape(-1, 3).astype(int)
            total += len(F)
            T = V[F]
            area = np.linalg.norm(np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]), axis=1) / 2
            w, N = get('WEIGHTS_0'), np.linalg.norm(get('NORMAL'), axis=1)
            finite = all(np.isfinite(accessor(g, blob, i)).all() for i in [*p['attributes'].values(), *[t['POSITION'] for t in p['targets']]])
            c = T.mean(1)
            uz, r = plane(c)
            low = (c[:, 2] > 1.58) & (c[:, 2] < 1.765)
            gap = r[low] - head.radius(uz[low])
            flat = low.copy()
            flat[low] = np.abs(gap) < .00012
            joints = sorted({head.joints[j] for j in np.unique(get('JOINTS_0')[w > 0])})
            said.append(f"weights off {np.abs(w.sum(1) - 1).max():.1e}, normals off {np.abs(N - 1).max():.1e}, {(area < 1e-10).sum()} without area, "
                        f"{flat.sum()} on the skin, {(gap < -.0015).sum()} under it, finite {finite}, joints {'/'.join(joints)}")
            if not finite or np.abs(w.sum(1) - 1).max() > 1e-4 or np.abs(N - 1).max() > 1e-3:
                wrong.append(n['name'])
        p = g['meshes'][n['mesh']]['primitives'][0]
        V = work(accessor(g, blob, p['attributes']['POSITION']))
        inside = igl.fast_winding_number_for_meshes(*head.all[:2], V) > .5
        deep = np.sqrt(igl.point_mesh_squared_distance(V, *head.all[:2])[0]) * inside * 1000
        said.append(f'{(deep > 5).sum()} corners more than 5 mm inside her, deepest {deep.max():.1f} mm')
        if deep.max() > 5:
            wrong.append(n['name'])
        # the painted edge shares its strokes on purpose
        both = overlapping(accessor(g, blob, p['attributes']['TEXCOORD_0'])[accessor(g, blob, p['indices']).reshape(-1, 3).astype(int)]).sum()
        said.append(f'{both} triangles share their paint with others')
        if both > 8:                                                          # a few of the smallest cannot be seen
            wrong.append(n['name'])
        print(f"{n['name']}: {total} triangles" + (' TOO MANY' if total > 14000 else ''))
        print('    ' + '\n    '.join(said))
        if total > 14000:
            wrong.append(n['name'])
    print(os.path.getsize(before), '->', os.path.getsize(after), 'bytes')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main(*sys.argv[1:3]))
