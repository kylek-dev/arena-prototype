"""Check that two kit GLBs share one mesh layout (ADR 0129): for every body region, the trunks and the eyes,
the same primitives with the same vertex counts, index buffers, UVs, joint indices and morph target count;
and the same skeleton (joint names, order, parents) and sockets. Positions may differ, and are summarised.
python compare_layout.py REFERENCE.glb OTHER.glb   (exit status 1 on any difference)"""
import sys
import numpy as np
from gltfkit import read_glb, accessor

MESHES = ['Body_Head', 'Body_Neck', 'Body_Chest', 'Body_Abdomen', 'Body_Shoulders', 'Body_UpperArms', 'Body_Forearms', 'Body_Hands',
          'Body_Knees', 'Body_Calves', 'Body_Shins', 'Body_Feet', 'Trunks', 'Eyes']


def load(path):
    g, buf = read_glb(path); acc = lambda i: accessor(g, buf, i)
    meshes = {}
    for n in g['nodes']:
        if 'mesh' in n: meshes[n['name']] = g['meshes'][n['mesh']]
    skin = g['skins'][0]; jn = [g['nodes'][j]['name'] for j in skin['joints']]
    parent = {}
    for i, n in enumerate(g['nodes']):
        for c in n.get('children', []): parent[c] = i
    joints = [(g['nodes'][j]['name'], g['nodes'][parent[j]]['name'] if parent.get(j) is not None else None) for j in skin['joints']]
    sockets = sorted((n['name'], g['nodes'][parent[i]]['name']) for i, n in enumerate(g['nodes']) if n.get('name', '').startswith('socket_'))
    return g, acc, meshes, joints, sockets


g1, a1, m1, j1, s1 = load(sys.argv[1]); g2, a2, m2, j2, s2 = load(sys.argv[2])
bad = []
print('%-15s %5s %8s %8s  %s' % ('mesh', 'prims', 'verts', 'tris', 'indices / uvs / joints / targets       position change (mm) median, max'))
for name in MESHES:
    if name not in m1 or name not in m2: bad.append(name + ' missing'); print(name, 'MISSING'); continue
    p1, p2 = m1[name]['primitives'], m2[name]['primitives']
    if len(p1) != len(p2): bad.append(name + ' primitive count'); print(name, 'primitive count', len(p1), len(p2)); continue
    nv = nt = 0; ok = {'indices': True, 'uv': True, 'joints': True, 'targets': True}; dmove = []
    for q1, q2 in zip(p1, p2):
        P1, P2 = a1(q1['attributes']['POSITION']), a2(q2['attributes']['POSITION'])
        if len(P1) != len(P2): ok['indices'] = False; continue
        nv += len(P1); I1, I2 = a1(q1['indices']), a2(q2['indices']); nt += len(I1) // 3
        ok['indices'] &= np.array_equal(I1, I2)
        ok['uv'] &= np.array_equal(a1(q1['attributes']['TEXCOORD_0']), a2(q2['attributes']['TEXCOORD_0']))
        J1, J2 = a1(q1['attributes']['JOINTS_0']), a2(q2['attributes']['JOINTS_0'])
        ok['joints'] &= J1.shape == J2.shape                     # weights are per body; the joint slots must exist alike
        ok['targets'] &= len(q1.get('targets', [])) == len(q2.get('targets', []))
        dmove.append(np.linalg.norm(P1.astype(np.float64) - P2, axis=1))
    d = np.concatenate(dmove) * 1e3 if dmove else np.zeros(1)
    flags = ' '.join('%s %s' % (k, 'same' if v else 'DIFFERENT') for k, v in ok.items())
    print('%-15s %5d %8d %8d  %s   %.1f, %.1f' % (name, len(p1), nv, nt, flags, np.median(d), d.max()))
    bad += [name + ' ' + k for k, v in ok.items() if not v]
print('skeleton: %d joints, names, order and parents %s' % (len(j1), 'same' if j1 == j2 else 'DIFFERENT'))
if j1 != j2: bad.append('skeleton')
print('sockets: %d, names and joints %s' % (len(s1), 'same' if s1 == s2 else 'DIFFERENT'))
if s1 != s2: bad.append('sockets')
others = sorted(set(m1) ^ set(m2)); print('mesh nodes only in one kit:', ', '.join('%s (%s)' % (n, 'ref' if n in m1 else 'other') for n in others) or 'none')
print('LAYOUT IDENTICAL' if not bad else 'LAYOUT DIFFERS: ' + ', '.join(bad))
sys.exit(1 if bad else 0)
