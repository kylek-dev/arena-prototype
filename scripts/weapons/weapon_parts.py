"""Shared steps of the scripts that turn Meshy's dense weapons into game weapons (build_class_weapons.py; Blender 5.3).

A dense model stays one surface while its points are moved: `slim` draws a shaft in towards its own middle line, whatever
way it bends. The low mesh is the moved surface reduced, so it keeps the model's shapes; colour and normals are baked from
the dense one. `finish` lays out the UVs, bakes, cuts the `Glow` child off (ADR 0150) with the shading unbroken across
the cut, and writes the GLB in the hand socket's frame (ADR 0053).
"""
import math
import os
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import delaunay_2d_cdt

SIZE = 1024
UNSEEN = (1, 0, 1, 1)          # what the colour sheet holds before the bake: no weapon is magenta


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Dense:
    """A raw model: `co` its points in the file's axes (y up), `tri` its faces, `uv` their corners, `tint` a face's colour."""

    def __init__(self, path):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=path)
        o = next(o for o in bpy.data.objects if o.type == 'MESH')
        me = o.data
        self.material = o.active_material
        co = np.empty(len(me.vertices) * 3); me.vertices.foreach_get('co', co); co = co.reshape(-1, 3)
        co = np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)
        tri = np.empty(len(me.polygons) * 3, int); me.polygons.foreach_get('vertices', tri)
        uv = np.empty(len(me.loops) * 2); me.uv_layers.active.data.foreach_get('uv', uv)
        self.uv = uv.reshape(-1, 3, 2)
        # One point for each place: the file splits them where its UVs are cut.
        _, first, same = np.unique(np.round(co, 6), axis=0, return_index=True, return_inverse=True)
        self.co, self.tri = co[first], same.ravel()[tri].reshape(-1, 3)
        bpy.data.objects.remove(o)
        shader = next(n for n in self.material.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
        image = shader.inputs['Base Color'].links[0].from_node.image
        w, h = image.size
        p = np.empty(w * h * 4, np.float32); image.pixels.foreach_get(p); p = p.reshape(h, w, 4)
        at = self.uv.mean(1) % 1
        self.tint = p[np.minimum((at[:, 1] * h).astype(int), h - 1), np.minimum((at[:, 0] * w).astype(int), w - 1), :3]

    @property
    def middle(self):
        return self.co[self.tri].mean(1)


def nearest(points, line):
    """For each point the place on `line` (n x 3) nearest to it, and how far along the line that is (0..n-1)."""
    a, d = line[:-1], np.diff(line, axis=0)
    length = (d * d).sum(1)
    best, along = np.empty_like(points), np.empty(len(points))
    for k in range(0, len(points), 20000):
        p = points[k:k + 20000]
        t = np.clip(((p[:, None] - a) * d).sum(-1) / length, 0, 1)
        q = a + t[..., None] * d
        i = ((p[:, None] - q) ** 2).sum(-1).argmin(1)
        r = np.arange(len(p))
        best[k:k + 20000], along[k:k + 20000] = q[r, i], i + t[r, i]
    return best, along


def resample(line, count=240):
    """A line through few points, rounded and evenly spaced."""
    line = np.asarray(line, float)
    for _ in range(3):
        a, b = line[:-1], line[1:]
        line = np.concatenate([line[:1], np.stack([a * .75 + b * .25, a * .25 + b * .75], 1).reshape(-1, 3), line[-1:]])
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    at = np.linspace(0, s[-1], count)
    return np.stack([np.interp(at, s, line[:, k]) for k in range(3)], 1)


def slim(points, line, factor, depth):
    """Draw points in towards `line`: what lies within `depth` of it is scaled by `factor`, what stands further out
    moves in as it is. Both are given along the line, as n values or one."""
    middle, along = nearest(points, line)
    n = np.arange(len(line))
    f = np.interp(along, n, np.broadcast_to(factor, len(line)))
    d = np.interp(along, n, np.broadcast_to(depth, len(line)))
    out = points - middle
    r = np.linalg.norm(out, axis=1)
    return middle + out * (1 - (1 - f) * np.minimum(r, d) / np.maximum(r, 1e-9))[:, None]


def keep_relief(points, old, line, factor, where, share=1.0):
    """Give what `slim` drew in its own relief back: windings and cords stand as far off the core as they did. `old`: the
    points before, `factor` as in `slim`, `where` (0..1 a point) how much of it."""
    middle, along = nearest(old, line)
    out = old - middle
    r = np.linalg.norm(out, axis=1)
    step = np.clip(along.astype(int), 0, len(line) - 1)
    core = np.full(len(line), np.nan)
    for k in np.unique(step[where > 0]):
        core[k] = np.quantile(r[step == k], .12)
    known = np.nonzero(~np.isnan(core))[0]
    core = np.convolve(np.pad(np.interp(np.arange(len(line)), known, core[known]), 4, 'edge'), np.ones(9) / 9, 'valid')
    f = np.interp(along, np.arange(len(line)), np.broadcast_to(factor, len(line)))
    e = np.clip(r - np.interp(along, np.arange(len(line)), core), 0, 0.011) * (1 - f) * where * share
    return points + out / np.maximum(r, 1e-9)[:, None] * e[:, None]


def tufts(points, dense, where, deep, seed=5):
    """Roughen the faces `where` of the dense model along their normals: moss, for the normal map to have."""
    t = dense.tri[where]
    n = np.zeros_like(points); face = np.cross(points[t[:, 1]] - points[t[:, 0]], points[t[:, 2]] - points[t[:, 0]])
    for k in range(3):
        np.add.at(n, t[:, k], face)
    n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
    noise = np.random.default_rng(seed).uniform(-1, 1, len(points))
    total, count = np.zeros(len(points)), np.zeros(len(points))          # a little of its neighbours': tufts, not needles
    for a in range(3):
        for b in range(3):
            np.add.at(total, t[:, a], noise[t[:, b]]); np.add.at(count, t[:, a], 1)
    return points + n * (deep * 2 * total / np.maximum(count, 1))[:, None]


def cord(name, dense, faces, line, radius, lay, knots=(), sides=6, step=0.013):
    """A twisted cord laid along `line` (socket frame, m), (high, low): the high one of three strands, in the colours of
    the dense model's `faces` (`lay`: its points to the socket). `knots`: (place on the line 0..1, radius)."""
    def tube(line, r, around, strands, widen=None):
        t = np.gradient(line, axis=0); t /= np.linalg.norm(t, axis=1)[:, None]
        n = np.cross(t[0], (1, 0, 0) if abs(t[0][0]) < .8 else (0, 1, 0)); n /= np.linalg.norm(n)
        ways = []
        for k in range(len(line)):                                       # the frame carried along without a twist
            n = n - t[k] * (n @ t[k]); n /= np.linalg.norm(n); ways.append(n)
        n = np.array(ways); b = np.cross(t, n)
        a = np.linspace(0, 2 * np.pi, around, endpoint=False)
        s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        wide = r * (np.ones(len(line)) if widen is None else widen)
        rr = wide[:, None] * (0.76 + 0.24 * np.abs(np.cos(1.5 * (a[None] - s[:, None] / r * 0.75))) if strands else np.ones((len(line), around)))
        v = line[:, None] + (np.cos(a)[None, :, None] * n[:, None] + np.sin(a)[None, :, None] * b[:, None]) * rr[..., None]
        i = np.arange(len(line) - 1)[:, None] * around + np.arange(around); j = np.arange(len(line) - 1)[:, None] * around + (np.arange(around) + 1) % around
        f = np.concatenate([np.stack([i, j, j + around], -1).reshape(-1, 3), np.stack([i, j + around, i + around], -1).reshape(-1, 3)])
        m = len(line) * around
        caps = [(m, (k + 1) % around, k) for k in range(around)] + [(m + 1, m - around + k, m - around + (k + 1) % around) for k in range(around)]
        return np.concatenate([v.reshape(-1, 3), line[[0, -1]]]), np.concatenate([f, caps])

    def build(name, parts):
        v, f, n = [], [], 0
        for a, b in parts:
            v.append(a); f.append(np.asarray(b) + n); n += len(a)
        v, f = np.concatenate(v), np.concatenate(f)
        m = bpy.data.meshes.new(name); m.from_pydata(np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1).tolist(), [], f.tolist()); m.shade_smooth()
        return link(name, m), v, f
    length = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
    fine, rough = resample(line, int(length / 0.0012)), resample(line, max(6, int(length / step)))
    high, low = [tube(fine, radius, 30, True)], [tube(rough, radius * .97, sides, False)]
    ball = bmesh.new(); bmesh.ops.create_icosphere(ball, subdivisions=1, radius=1); ball.verts.ensure_lookup_table()
    round_v, round_f = np.array([v.co[:] for v in ball.verts]), [[v.index for v in f.verts] for f in ball.faces]; ball.free()
    for where, big in knots:
        at = fine[min(int(where * len(fine)), len(fine) - 1)]
        a = np.linspace(0, 2 * np.pi, 160)
        ring = np.stack([np.sin(a) + 2 * np.sin(2 * a), np.cos(a) - 2 * np.cos(2 * a), -1.1 * np.sin(3 * a)], 1) / 3   # a trefoil
        high.append(tube(at + ring * (big - radius * .8), radius * .92, 24, True))
        low.append((at + round_v * big * 1.06, round_f))
    high, v, f = build('high ' + name, high); low, _, _ = build(name, low)
    # Each face in the colour of a raw one, as far round and along: the raw winding, once every 6 cm.
    raw = dense.uv[faces]; at = lay(dense.middle[faces]); order = np.argsort(at[:, 1]); raw = raw[order]
    middle = v[f].mean(1); pick = (np.random.default_rng(3).integers(0, 400, len(f)) + (middle[:, 1] - middle[:, 1].min()) / 0.06 * len(raw)).astype(int) % len(raw)
    high.data.uv_layers.new(name='raw').data.foreach_set('uv', np.repeat(raw[pick][:, :1], 3, 1).ravel())
    high.data.materials.append(dense.material)
    return high, low


def link(name, mesh):
    o = bpy.data.objects.new(name, mesh); bpy.context.scene.collection.objects.link(o)
    return o


def piece(name, dense, faces, points):
    """The dense model's `faces`, with every point where `points` (socket frame, metres) puts it."""
    used, index = np.unique(dense.tri[faces], return_inverse=True)
    v = points[used]
    m = bpy.data.meshes.new(name)
    m.from_pydata(np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1).tolist(), [], index.reshape(-1, 3).tolist())
    m.uv_layers.new(name='raw').data.foreach_set('uv', dense.uv[faces].ravel())
    m.materials.append(dense.material)
    m.shade_smooth()
    return link(name, m)


def paint_new(bm, new):
    """Give faces made over an opening the colour of its rim."""
    layer = bm.loops.layers.uv.active
    for f in new:
        for l in f.loops:
            old = next((k for k in l.vert.link_loops if k.face not in new), None)
            if old is not None:
                l[layer].uv = old[layer].uv
        # A face over many cuts of the raw texture would show all that lies between: one corner's colour for the whole.
        for l in f.loops:
            l[layer].uv = f.loops[0][layer].uv


def largest(o, count=1):
    """Only the `count` largest of a piece's separate parts: a cut leaves crumbs."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    left, parts = set(bm.verts), []
    while left:
        todo = [left.pop()]; part = list(todo)
        while todo:
            for e in todo.pop().link_edges:
                for v in e.verts:
                    if v in left:
                        left.discard(v); todo.append(v); part.append(v)
        parts.append(part)
    parts.sort(key=len)
    bmesh.ops.delete(bm, geom=[v for part in parts[:-count] for v in part], context='VERTS')
    bm.to_mesh(o.data); bm.free()


def close(o):
    """Close a piece's openings, where it was cut from its neighbours."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    was = set(bm.faces)
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0)
    # Facing as their neighbours do: two faces run along the edge between them in opposite ways.
    for f in set(bm.faces) - was:
        for l in f.loops:
            old = [k for k in l.edge.link_loops if k.face in was]
            if old and old[0].vert is l.vert:
                f.normal_flip()
                break
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    paint_new(bm, set(bm.faces) - was)
    bm.to_mesh(o.data); bm.free(); o.data.shade_smooth()


def bridge(o):
    """Join a piece's two largest openings with one another: the bare belt where something was wound round it."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    left, loops = {e for e in bm.edges if e.is_boundary}, []
    while left:
        todo = [left.pop()]; loop = list(todo)
        while todo:
            for v in todo.pop().verts:
                for e in v.link_edges:
                    if e in left:
                        left.discard(e); todo.append(e); loop.append(e)
        loops.append(loop)
    loops.sort(key=len, reverse=True)
    print('openings', [len(x) for x in loops])
    bmesh.ops.bridge_loops(bm, edges=loops[0] + loops[1])
    for loop in loops[2:]:
        bmesh.ops.holes_fill(bm, edges=loop, sides=0)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(o.data); bm.free(); o.data.shade_smooth()


def skirt(o, to):
    """Carry a piece's openings on as a rim of new faces, out of sight in its neighbour: `to(points)`, socket frame."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    was = set(bm.faces)
    made = bmesh.ops.extrude_edge_only(bm, edges=[e for e in bm.edges if e.is_boundary])['geom']
    for v in made:
        if isinstance(v, bmesh.types.BMVert):
            x, y, z = to(np.array([v.co.x, v.co.z, -v.co.y]))
            v.co = (x, -z, y)
    # Facing as their neighbours do: two faces run along the edge between them in opposite ways.
    for f in set(bm.faces) - was:
        for l in f.loops:
            old = [k for k in l.edge.link_loops if k.face in was]
            if old and old[0].vert is l.vert:
                f.normal_flip()
                break
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    paint_new(bm, set(bm.faces) - was)
    bm.to_mesh(o.data); bm.free(); o.data.shade_smooth()


def outline(mask):
    """The borders of a mask's parts, each a ring of cell corners, walked with the mask on the left."""
    m = np.pad(mask, 1)
    y, x = np.nonzero(m)
    step = {}
    for dy, dx, a, b in ((-1, 0, (0, 0), (1, 0)), (0, 1, (1, 0), (1, 1)), (1, 0, (1, 1), (0, 1)), (0, -1, (0, 1), (0, 0))):
        k = ~m[y + dy, x + dx]
        for i, j in zip(x[k], y[k]):
            step.setdefault((i + a[0], j + a[1]), []).append((i + b[0], j + b[1]))
    rings = []
    while step:
        start = at = next(iter(step)); ring = []
        while True:
            ring.append(at)
            ways = step[at]; to = ways.pop()
            if not ways:
                del step[at]
            at = to
            if at == start or at not in step:
                break
        rings.append(np.array(ring, float) - 1)
    return sorted(rings, key=len, reverse=True)


def fewer(ring, off):
    """A ring with only the points it bends at, true to `off`."""
    ring = (ring + np.roll(ring, 1, 0) + np.roll(ring, -1, 0)) / 3                 # the cells' own steps out of it
    keep = np.zeros(len(ring), bool)
    far = int(np.linalg.norm(ring - ring[0], axis=1).argmax()); keep[[0, far]] = True
    todo, closed = [(0, far), (far, len(ring))], np.concatenate([ring, ring[:1]])
    while todo:
        a, b = todo.pop()
        if b - a < 2:
            continue
        d = closed[b] - closed[a]
        away = np.abs(d[0] * (closed[a:b, 1] - closed[a, 1]) - d[1] * (closed[a:b, 0] - closed[a, 0])) / max(np.linalg.norm(d), 1e-9)
        if away.max() > off:
            k = a + int(away.argmax()); keep[k] = True; todo += [(a, k), (k, b)]
    return ring[keep]


def plate(name, dense, faces, root, lay, bevel, cell=0.0012):
    """A flat blade made anew from the dense one's outline and thickness: closed, both sides, a true edge all round.
    `root(x, y)`: where it goes on out of sight; `lay`: raw points to the socket; `bevel`: how wide its edge is (raw)."""
    c = dense.co[dense.tri[faces]]
    weights = np.array([(a, b, 6 - a - b) for a in range(7) for b in range(7 - a)]) / 6
    p = np.concatenate([np.einsum('k,nkj->nj', w, c) for w in weights])
    lo = p[:, :2].min(0) - 4 * cell
    w, h = np.ceil((p[:, :2].max(0) - lo) / cell).astype(int) + 40
    x, y = ((p[:, :2] - lo) / cell).astype(int).T
    deep = np.zeros((h, w)); np.maximum.at(deep, (y, x), np.abs(p[:, 2]))
    gx, gy = np.meshgrid(lo[0] + (np.arange(w) + .5) * cell, lo[1] + (np.arange(h) + .5) * cell)
    solid = (deep > 0) | root(gx, gy)
    outside = np.zeros_like(solid); outside[0] = outside[-1] = outside[:, 0] = outside[:, -1] = True
    while True:                                                                    # what is not reached from outside is inside
        more = outside.copy()
        for axis in (0, 1):
            for way in (1, -1):
                more |= np.roll(more, way, axis) & ~solid
        if (more == outside).all():
            break
        outside = more
    solid = ~outside
    inner = solid.copy()
    for k in range(round(bevel / cell)):
        near = [np.roll(inner, way, axis) for axis in (0, 1) for way in (1, -1)]
        if k % 2:
            near += [np.roll(np.roll(inner, i, 0), j, 1) for i in (1, -1) for j in (1, -1)]
        inner &= np.logical_and.reduce(near)
    flat, edges = [], []
    for mask, off in ((solid, 0.6), (inner, 0.9)):
        for ring in outline(mask):
            if len(ring) < 60:
                continue
            ring = fewer(ring, off); n = len(flat)
            flat += [(q, mask is inner) for q in ring]
            edges += [(n + i, n + (i + 1) % len(ring)) for i in range(len(ring))]
    made = delaunay_2d_cdt([Vector(q) for q, _ in flat], edges, [], 0, 1e-6)
    v, f = np.array(made[0]), [t for t in made[2]]
    centre = v[np.array(f)].mean(1)
    f = np.array(f)[solid[np.minimum(centre[:, 1].astype(int), h - 1), np.minimum(centre[:, 0].astype(int), w - 1)]]
    rim = np.array([all(not flat[i][1] for i in origin) for origin in made[3]])
    # Where the blade is too narrow for a face of its own (its tip), a point between lifts the sides off each other.
    narrow = rim[f].all(1)
    if narrow.any():
        n = len(v); extra = np.arange(narrow.sum()) + n
        v = np.concatenate([v, v[f[narrow]].mean(1)]); rim = np.concatenate([rim, np.zeros(len(extra), bool)])
        f = np.concatenate([f[~narrow], *(np.column_stack([f[narrow][:, i], f[narrow][:, (i + 1) % 3], extra]) for i in range(3))])
    thick = np.zeros(len(v))
    for i in np.nonzero(~rim)[0]:
        a, b = v[i].astype(int); near = deep[max(b - 5, 0):b + 6, max(a - 5, 0):a + 6]
        thick[i] = np.median(near[near > 0]) if (near > 0).any() else np.nan
    thick[np.isnan(thick)] = np.nanmedian(thick[~rim])
    n = len(v); at = lo + v * cell
    front = np.concatenate([at, thick[:, None]], 1); back = front * (1, 1, -1)
    other = np.where(rim, np.arange(n), np.arange(n) + n)                             # both sides meet in the edge
    q = lay(np.concatenate([front, back]))
    m = bpy.data.meshes.new(name)
    m.from_pydata(np.stack([q[:, 0], -q[:, 2], q[:, 1]], 1).tolist(), [], np.concatenate([f, other[f][:, ::-1]]).tolist())
    o = link(name, m)
    bm = bmesh.new(); bm.from_mesh(m)
    bmesh.ops.delete(bm, geom=[k for k in bm.verts if not k.link_faces], context='VERTS')
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for f in bm.faces:
        f.smooth = True
    for e in bm.edges:                                      # a hard edge: smoothed over it, the bake looks past the blade
        e.smooth = not e.is_manifold or e.calc_face_angle() < 1
    bm.to_mesh(m); bm.free()
    print(f'{name}: {len(m.polygons)} triangles from an outline of {int(rim.sum())} points')
    return o


def mirror(o, at, axes):
    """Keep one side of a piece from `at` and mirror it to the other, for each (axis, sign) of `axes` (socket: 0 X, 2 Z)."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    turn = lambda v: (v[0], -v[2], v[1])
    for axis, sign in axes:
        way = np.eye(3)[axis] * sign
        geom = [*bm.verts, *bm.edges, *bm.faces]
        bmesh.ops.bisect_plane(bm, geom=geom, plane_co=turn(at), plane_no=turn(way), dist=1e-6, clear_inner=True)
        both = bmesh.ops.duplicate(bm, geom=[*bm.verts, *bm.edges, *bm.faces])['geom']
        centre, across = turn(at), 0 if axis == 0 else 1
        for v in both:
            if isinstance(v, bmesh.types.BMVert):
                v.co[across] = 2 * centre[across] - v.co[across]
        bmesh.ops.reverse_faces(bm, faces=[f for f in both if isinstance(f, bmesh.types.BMFace)])
        bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if abs(v.co[across] - centre[across]) < 1e-5], dist=2e-5)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(o.data); bm.free(); o.data.shade_smooth()


def points(o):
    v = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get('co', v); return v.reshape(-1, 3)


def reduce(source, tris, name, weight=None):
    """A copy with about `tris` triangles; `weight(points)` (0..1) is how much a place may lose."""
    o = source.copy(); o.data = source.data.copy(); o.name = name; bpy.context.scene.collection.objects.link(o)
    o.data.materials.clear()
    m = o.modifiers.new('less', 'DECIMATE'); m.ratio = tris / len(o.data.polygons); m.use_collapse_triangulate = True
    if weight is not None:
        g = o.vertex_groups.new(name='less'); w = np.round(weight(points(o)), 1)
        for value in np.unique(w):
            g.add(np.nonzero(w == value)[0].tolist(), float(value), 'REPLACE')
        m.vertex_group = 'less'; m.vertex_group_factor = 1.0
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=m.name)
    o.vertex_groups.clear()
    while o.data.uv_layers:
        o.data.uv_layers.remove(o.data.uv_layers[0])
    # Slivers and leftovers of the reduction.
    bm = bmesh.new(); bm.from_mesh(o.data)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=5e-5)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(o.data); bm.free()
    return o


def cut(o, at, way):
    """Lay a straight row of edges through a low mesh: a plane through `at` across `way` (socket frame)."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    turn = lambda v: (v[0], -v[2], v[1])
    bmesh.ops.bisect_plane(bm, geom=[*bm.verts, *bm.edges, *bm.faces], plane_co=turn(at), plane_no=turn(way), dist=2e-4)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=3e-4)                  # corners it only just missed
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(o.data); bm.free()


def settle(*lows, gap=0.0011):
    """Push what lies just under another surface, facing the same way, further in: so near they would flicker."""
    for turn in range(4):
        co, tris, whose = [], [], []
        for k, o in enumerate(lows):
            t = np.empty(len(o.data.polygons) * 3, int); o.data.polygons.foreach_get('vertices', t)
            tris.append(t.reshape(-1, 3) + sum(map(len, co))); co.append(points(o)); whose += [k] * len(co[-1])
        starts = np.r_[0, np.cumsum([len(c) for c in co])]
        co, tris = np.concatenate(co), np.concatenate(tris)
        n = np.cross(co[tris[:, 1]] - co[tris[:, 0]], co[tris[:, 2]] - co[tris[:, 0]])
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
        tree = BVHTree.FromPolygons(co.tolist(), tris.tolist(), epsilon=0.0)
        place = np.unique(np.round(co, 6), axis=0, return_inverse=True)[1].ravel()[tris]
        move = {}
        for i, t in enumerate(tris):
            for w in ((1 / 3, 1 / 3, 1 / 3), (.6, .2, .2), (.2, .6, .2), (.2, .2, .6)):
                p = np.asarray(w) @ co[t]
                for _, _, j, _ in tree.find_nearest_range(p.tolist(), gap):
                    if j == i or n[i] @ n[j] < 0.98 or set(place[i]) & set(place[j]):
                        continue
                    below = i if (p - co[tris[j][0]]) @ n[j] <= 0 else j
                    for v in tris[below]:
                        move[v] = -n[below]
        if not move:
            break
        for v, way in move.items():
            k = whose[v]
            lows[k].data.vertices[v - starts[k]].co += Vector(way * 0.0009)
    print(f'settled in {turn} turns, {len(move)} points left, {sum(map(unfold, lows))} folds closed')


def unfold(o, gap=0.001):
    """Close slivers folded flat over a triangle they touch at one corner: the sliver's shortest side becomes a point."""
    bm = bmesh.new(); bm.from_mesh(o.data); bm.faces.ensure_lookup_table(); bm.normal_update()
    tree, folded = BVHTree.FromBMesh(bm, epsilon=0.0), set()
    for f in bm.faces:
        middle = f.calc_center_median()
        for p in (middle, *(middle.lerp(v.co, .6) for v in f.verts)):
            for _, _, j, _ in tree.find_nearest_range(p, gap):
                g = bm.faces[j]
                if len(set(f.verts) & set(g.verts)) == 1 and f.normal.dot(g.normal) > 0.999 and all(
                        (l.link_loop_next.vert.co - l.vert.co).cross(p - l.vert.co).dot(g.normal) >= 0 for l in g.loops):
                    folded.add(min(f, g, key=lambda k: k.calc_area()))
    if folded:
        bmesh.ops.collapse(bm, edges=list({min(f.edges, key=lambda e: e.calc_length()) for f in folded}))
        bm.to_mesh(o.data)
    bm.free()
    return len(folded)


def choose(*objects):
    bpy.ops.object.select_all(action='DESELECT')
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]


def join(objects, name):
    choose(*objects)
    if len(objects) > 1:
        bpy.ops.object.join()
    objects[0].name = name
    return objects[0]


def unwrap(o, angle=62):
    if not o.data.uv_layers:
        o.data.uv_layers.new(name='UVMap')
        choose(o); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT')
        bpy.ops.uv.smart_project(angle_limit=math.radians(angle), island_margin=0.0)
        bpy.ops.object.mode_set(mode='OBJECT')
    o.data.shade_smooth()
    # Hard where the paint is cut anyway and the surface turns sharply.
    bm = bmesh.new(); bm.from_mesh(o.data); layer = bm.loops.layers.uv.active
    for e in bm.edges:
        if len(e.link_faces) == 2 and e.calc_face_angle() > math.radians(50):
            sides = [{tuple(np.round(l[layer].uv, 5)) for l in f.loops if l.vert in e.verts} for f in e.link_faces]
            e.smooth = sides[0] == sides[1]
    bm.to_mesh(o.data); bm.free()


def fill_unseen(p):
    """Texels no ray reached (alpha 0) take the colour about them, from ever smaller pictures of the rest."""
    levels = [p]
    while levels[-1].shape[0] > 1:
        a = levels[-1]
        w = a[..., 3:]
        total = sum(w[i::2, j::2] for i in (0, 1) for j in (0, 1))
        colour = sum((a[..., :3] * w)[i::2, j::2] for i in (0, 1) for j in (0, 1)) / np.maximum(total, 1e-6)
        levels.append(np.concatenate([colour, np.minimum(total, 1)], -1))
    for fine, coarse in zip(levels[-2::-1], levels[::-1]):
        up = coarse.repeat(2, 0).repeat(2, 1)
        fine[..., :3] = fine[..., :3] * fine[..., 3:] + up[..., :3] * (1 - fine[..., 3:])
        fine[..., 3] = 1
    return levels[0]


def finish(name, dense, pairs, glow, out, work=None):
    """`pairs`: (high, low, reach in metres). `glow`: {low's name: None for the whole of it, or a test of face middles in
    the socket frame}; the rest is the root."""
    scene = bpy.context.scene
    lows = [low for _, low, _ in pairs]
    settle(*lows)
    for low in lows:
        unwrap(low)
    choose(*lows)
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, margin_method='FRACTION', margin=6 / SIZE)
    bpy.ops.object.mode_set(mode='OBJECT')

    # The bake, at twice the size and halved after.
    material = dense.material
    baked = bpy.data.materials.new(name); nodes = baked.node_tree.nodes
    images = {}
    for kind, space in (('BaseColor', 'sRGB'), ('Normal', 'Non-Color')):
        image = bpy.data.images.new(f'{name}_{kind}', SIZE * 2, SIZE * 2); image.colorspace_settings.name = space
        node = nodes.new('ShaderNodeTexImage'); node.image = image; images[kind] = node
    for o in lows:
        o.data.materials.clear(); o.data.materials.append(baked)
    shader = next(n for n in material.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    output = next(n for n in material.node_tree.nodes if n.type == 'OUTPUT_MATERIAL')
    source = shader.inputs['Base Color'].links[0].from_socket
    glowing = material.node_tree.nodes.new('ShaderNodeEmission'); material.node_tree.links.new(source, glowing.inputs[0])
    scene.render.engine = 'CYCLES'; scene.cycles.device = 'CPU'; scene.cycles.samples = 4
    if os.environ.get('KIT_CYCLES_DEVICE') == 'CUDA':
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'finished_kit'))
        from cycles_gpu import use_gpu
        use_gpu(scene, 4)
    bake = scene.render.bake
    bake.use_selected_to_active = True; bake.margin = 12; bake.use_clear = False
    for kind, mode in (('Normal', 'NORMAL'), ('BaseColor', 'EMIT')):
        material.node_tree.links.new((shader if mode == 'NORMAL' else glowing).outputs[0], output.inputs[0])
        nodes.active = images[kind]
        images[kind].image.pixels.foreach_set(np.tile(np.array([.5, .5, 1, 1] if kind == 'Normal' else UNSEEN, np.float32), (SIZE * 2) ** 2))
        for high, low, reach in pairs:
            bake.cage_extrusion = reach; bake.max_ray_distance = reach * 2
            for o in scene.objects:
                o.hide_render = o not in (high, low)
            choose(low); high.select_set(True)
            bpy.ops.object.bake(type=mode)
        p = np.empty((SIZE * 2) ** 2 * 4, np.float32); images[kind].image.pixels.foreach_get(p)
        p = p.reshape(SIZE * 2, SIZE * 2, 4)
        if mode == 'NORMAL':
            # No ray's answer, or one from round the corner (tilted by more than 70 degrees): flat.
            p[(p[..., :3].max(-1) < 0.1) | (p[..., 2] < 0.67)] = (.5, .5, 1, 1)
            images[kind].image.pixels.foreach_set(p.ravel())
        else:
            missed = (np.minimum(p[..., 0], p[..., 2]) - p[..., 1] > 0.35) | (p[..., :3].max(-1) == 0)
            for _ in range(2):                                                    # and the texels it runs into
                missed |= np.logical_or.reduce([np.roll(missed, way, axis) for axis in (0, 1) for way in (1, -1)])
            p[..., 3] = ~missed
            print(f'{1 - missed.mean():.0%} of the sheet painted')
            images[kind].image.pixels.foreach_set(fill_unseen(p).astype(np.float32).ravel())
        images[kind].image.scale(SIZE, SIZE)
        images[kind].image.file_format = 'JPEG'
        images[kind].image.pack()
    principled = next(n for n in nodes if n.type == 'BSDF_PRINCIPLED'); links = baked.node_tree.links
    links.new(images['BaseColor'].outputs[0], principled.inputs['Base Color'])
    bump = nodes.new('ShaderNodeNormalMap'); links.new(images['Normal'].outputs[0], bump.inputs['Color'])
    links.new(bump.outputs[0], principled.inputs['Normal'])
    principled.inputs['Metallic'].default_value = 0.0; principled.inputs['Roughness'].default_value = 0.85

    rest, lit = [], []
    for low in lows:
        if low.name not in glow:
            rest.append(low); continue
        test = glow[low.name]
        if test is None:
            lit.append(low); continue
        m = low.data
        n = np.empty(len(m.loops) * 3, np.float32); m.corner_normals.foreach_get('vector', n)
        m.normals_split_custom_set(n.reshape(-1, 3).tolist())             # the cut must not show in the light
        c = np.empty(len(m.polygons) * 3); m.polygons.foreach_get('center', c); c = c.reshape(-1, 3)
        m.polygons.foreach_set('select', test(np.stack([c[:, 0], c[:, 2], -c[:, 1]], 1)))
        m.vertices.foreach_set('select', np.zeros(len(m.vertices), bool)); m.edges.foreach_set('select', np.zeros(len(m.edges), bool))
        choose(low); bpy.context.tool_settings.mesh_select_mode = (False, False, True)
        bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.separate(type='SELECTED'); bpy.ops.object.mode_set(mode='OBJECT')
        rest.append(low); lit += [o for o in bpy.context.selected_objects if o is not low]
    root = join(rest, name); root.data.name = name
    part = join(lit, 'Glow'); part.data.name = f'{name} Glow'
    part.parent = root
    for o in (root, part):
        o.hide_render = False
    if work:
        bpy.ops.wm.save_as_mainfile(filepath=work, compress=True)
    choose(root, part)
    Path(out).parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=out, export_format='GLB', use_selection=True, export_yup=True, export_apply=False, export_texcoords=True,
        export_normals=True, export_tangents=False, export_materials='EXPORT', export_image_format='JPEG',
        export_image_quality=92, export_cameras=False, export_lights=False, export_extras=False, export_animations=False)
    v = np.concatenate([points(root), points(part)])
    lo, hi = v.min(0), v.max(0)
    near = v[np.abs(v[:, 2]) < 0.045]
    print(f'wrote {out}: {Path(out).stat().st_size / 1e6:.2f} MB, {len(root.data.polygons)} + Glow {len(part.data.polygons)} = '
          f'{len(root.data.polygons) + len(part.data.polygons)} triangles; X {lo[0]:.3f}..{hi[0]:.3f}, Y {lo[2]:.3f}..{hi[2]:.3f}, '
          f'Z {-hi[1]:.3f}..{-lo[1]:.3f}; Glow from {points(part)[:, 2].min():.3f} m; in the hand '
          f'{np.ptp(near[:, 0]) * 1000:.0f} x {np.ptp(near[:, 1]) * 1000:.0f} mm, its middle at {near.mean(0)[:2].round(4)}')
