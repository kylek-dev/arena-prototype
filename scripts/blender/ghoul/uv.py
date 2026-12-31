"""Lays the cut down mesh out flat: charts grown and merged until few seams are left."""

import os
import bpy
import heapq
import numpy as np
import math

W = os.environ['GHOUL_ART'] + '/work/'
bpy.ops.wm.open_mainfile(filepath=W + 'low.blend')
low = bpy.data.objects['Low']
me = low.data
nf = len(me.polygons)
N = np.empty(nf * 3)
me.polygons.foreach_get('normal', N)
N = N.reshape(-1, 3)
A = np.empty(nf)
me.polygons.foreach_get('area', A)
A = np.maximum(A, 1e-9)
L = np.empty(nf * 3, int)
me.loops.foreach_get('vertex_index', L)
T = L.reshape(-1, 3)
edge = {}
for f, t in enumerate(T):
    for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
        edge.setdefault((min(a, b), max(a, b)), []).append(f)
co = np.empty(len(me.vertices) * 3)
me.vertices.foreach_get('co', co)
co = co.reshape(-1, 3)
elen = {e: np.linalg.norm(co[e[0]] - co[e[1]]) for e in edge}
S = {f: N[f] * A[f] for f in range(nf)}
AR = {f: A[f] for f in range(nf)}
P = {
    f: sum(elen[(min(a, b), max(a, b))] for a, b in ((T[f][0], T[f][1]), (T[f][1], T[f][2]), (T[f][2], T[f][0])))
    for f in range(nf)
}
F = {f: [f] for f in range(nf)}
nb = {f: {} for f in range(nf)}
for e, fs in edge.items():
    if len(fs) == 2 and fs[0] != fs[1]:
        a, b = fs
        nb[a][b] = nb[a].get(b, 0) + elen[e]
        nb[b][a] = nb[b].get(a, 0) + elen[e]


def cost(a, b):
    s = S[a] + S[b]
    ar = AR[a] + AR[b]
    n = s / max(np.linalg.norm(s), 1e-12)
    fs = F[a] + F[b]
    d = N[fs] @ n
    aa = A[fs]
    dev = (aa * (1 - d)).sum() / ar
    back = (aa * (d < 0.12)).sum() / ar  # share facing away
    per = P[a] + P[b] - 2 * nb[a][b]
    comp = per * per / (4 * math.pi * ar)
    if back > 0.02 or dev > 0.42 or comp > 14:
        return None
    return dev + 0.012 * comp + 0.03 * math.sqrt(ar)


def disc(a, b):
    fs = T[F[a] + F[b]]
    v = len(np.unique(fs))
    e = set()
    for t in fs:
        for x, y in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            e.add((min(x, y), max(x, y)))
    return v - len(e) + len(fs) == 1


ver = {f: 0 for f in range(nf)}
h = []


def push(a, b):
    c = cost(a, b)
    if c is not None:
        heapq.heappush(h, (c, a, b, ver[a], ver[b]))


for a in range(nf):
    for b in nb[a]:
        if a < b:
            push(a, b)
nid = nf


def join(a, b):
    global nid
    k = nid
    nid += 1
    P[k] = P[a] + P[b] - 2 * nb[a][b]
    S[k] = S[a] + S[b]
    AR[k] = AR[a] + AR[b]
    F[k] = F[a] + F[b]
    ver[k] = 0
    nb[k] = {}
    for o in (a, b):
        for x, l in nb[o].items():
            if x in (a, b):
                continue
            nb[k][x] = nb[k].get(x, 0) + l
            nb[x].pop(o, None)
            nb[x][k] = nb[k][x]
        for D in (F, S, AR, P, nb):
            del D[o]
    return k


while h:
    c, a, b, va, vb = heapq.heappop(h)
    if a not in F or b not in F or not disc(a, b):
        continue
    k = join(a, b)
    for x in nb[k]:
        push(k, x)
# scraps go to the neighbour they share most edge with
for lim in (4, 8, 14, 24):
    for a in sorted((f for f in F if len(F[f]) < lim), key=lambda f: len(F[f])):
        if a not in F:
            continue
        for b in sorted(nb[a], key=lambda x: -nb[a][x]):
            s_ = S[a] + S[b]
            n = s_ / max(np.linalg.norm(s_), 1e-12)
            fs = F[a] + F[b]
            back = (A[fs] * (N[fs] @ n < 0)).sum() / A[fs].sum()
            if (back < 0.12 or len(fs) < 24) and disc(a, b):
                join(a, b)
                break
print('charts', len(F), 'under 6 faces', sum(len(f) < 6 for f in F.values()))
ch = np.empty(nf, int)
for i, (k, fs) in enumerate(F.items()):
    ch[fs] = i
for e in me.edges:
    fs = edge[tuple(sorted(e.vertices))]
    e.use_seam = bool(len(fs) != 2 or ch[fs[0]] != ch[fs[1]])
bpy.context.view_layer.objects.active = low
bpy.ops.object.select_all(action='DESELECT')
low.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bpy.ops.mesh.select_all(action='SELECT')
bpy.ops.uv.unwrap(method='MINIMUM_STRETCH', iterations=60, margin=0.002)
bpy.ops.uv.average_islands_scale()
bpy.ops.object.mode_set(mode='OBJECT')
# more room for the face, less for what the cloth hides
uv = np.empty(nf * 6)
me.uv_layers.active.data.foreach_get('uv', uv)
uv = uv.reshape(nf, 3, 2)
from mathutils.bvhtree import BVHTree
from mathutils import Vector

bvh = BVHTree.FromPolygons([Vector(c) for c in co], T.tolist())
rng = np.random.default_rng(1)
D = rng.normal(size=(40, 3))
D /= np.linalg.norm(D, axis=1)[:, None]
C = co[T].mean(1)
rig = bpy.data.objects[low.parent.name]
head = rig.matrix_world @ rig.data.bones['Head'].head_local
for i, (k, fs) in enumerate(F.items()):
    seen = 0
    tot = 0
    for f in fs[:: max(1, len(fs) // 25)]:
        for d in D:
            if d @ N[f] > 0.15:
                tot += 1
                seen += bvh.ray_cast(Vector(C[f] + N[f] * 1e-3), Vector(d))[0] is None
    open_ = seen / max(tot, 1)
    m = 1.0
    c = (C[fs] * A[fs][:, None]).sum(0) / A[fs].sum()
    if c[2] > head.z - 0.04:
        m = 1.35 if c[1] < head.y else 1.0
    if open_ < 0.12:
        m = 0.35
    elif open_ < 0.25:
        m = 0.65
    o = uv[fs].reshape(-1, 2).mean(0)
    uv[fs] = (uv[fs] - o) * m + o
me.uv_layers.active.data.foreach_set('uv', uv.ravel())
bpy.ops.object.mode_set(mode='EDIT')
bpy.ops.mesh.select_all(action='SELECT')
bpy.ops.uv.select_all(action='SELECT')
bpy.ops.uv.pack_islands(margin=0.0035, rotate=True, shape_method='CONCAVE', scale=True)
bpy.ops.object.mode_set(mode='OBJECT')
me.uv_layers.active.data.foreach_get('uv', u := np.empty(nf * 6))
u = u.reshape(nf, 3, 2)
ar = ((u[:, 1, 0] - u[:, 0, 0]) * (u[:, 2, 1] - u[:, 0, 1]) - (u[:, 1, 1] - u[:, 0, 1]) * (u[:, 2, 0] - u[:, 0, 0])) / 2
print('filled', np.abs(ar).sum(), 'flipped', (ar < 0).sum(), 'range', u.min(), u.max())
bpy.ops.wm.save_as_mainfile(filepath=W + 'low.blend')
