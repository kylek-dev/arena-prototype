"""The near towers for the game: one mesh in metres round the court, only what
can be seen from it, with their places on the picture of spires_atlas.py.
blender -b -P spires_game.py -- PARAMS.json OUT.glb TRIANGLES [--save F.blend]"""
import bpy, bmesh, sys, json, math, numpy as np; from pathlib import Path
W = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks'); a = sys.argv[sys.argv.index('--') + 1:]; prm = json.load(open(a[0])); each = int(a[2])
P = json.load(open(Path(__file__).resolve().parent / 'place.json')); bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; obs = []
for name, p in prm.items():
    x, y = P[name]; d = np.load(W / f'data/{name}_mesh.npz'); v, f = d['v'], d['f']; t = math.atan2(-x, y); c, s = math.cos(t), math.sin(t)
    q = np.stack([v[:, 0] * c - v[:, 1] * s + x, v[:, 0] * s + v[:, 1] * c + y, v[:, 2]], 1) * 1000
    # Only what stands out of the fog, and only what faces the court.
    tri = q[f]; n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]); n /= np.linalg.norm(n, axis=1)[:, None] + 1e-12; m = tri.mean(1); e = -m / np.linalg.norm(m, axis=1)[:, None]
    if np.mean((n * (m - q.mean(0))).sum(1)) < 0: f = f[:, ::-1]
    f = f[m[:, 2] > -300]; me = bpy.data.meshes.new(name); u, inv = np.unique(f, return_inverse=True); me.vertices.add(len(u)); me.vertices.foreach_set('co', q[u].astype(np.float32).ravel()); inv = inv.reshape(-1, 3)
    me.loops.add(inv.size); me.loops.foreach_set('vertex_index', inv.ravel().astype(np.int32)); me.polygons.add(len(inv)); me.polygons.foreach_set('loop_start', np.arange(len(inv), dtype=np.int32) * 3); me.update(calc_edges=True); me.validate()
    ob = bpy.data.objects.new(name, me); sc.collection.objects.link(ob); bpy.context.view_layer.objects.active = ob
    k = ob.modifiers.new('d', 'DECIMATE'); k.ratio = each * 2.1 / len(inv); bpy.ops.object.modifier_apply(modifier='d')
    b = bmesh.new(); b.from_mesh(me); away = [q for q in b.faces if q.normal.dot(-q.calc_center_median().normalized()) < -.12]; bmesh.ops.delete(b, geom=away, context='FACES')
    bmesh.ops.dissolve_degenerate(b, dist=.05, edges=b.edges); bmesh.ops.triangulate(b, faces=b.faces)
    # Crumbs left by the cut.
    b.faces.ensure_lookup_table(); seen = set(); [setattr(g, 'tag', False) for g in b.faces]
    for q in b.faces:
        if q in seen: continue
        part = [q]; seen.add(q)
        for g in part:
            for ed in g.edges:
                for h in ed.link_faces:
                    if h not in seen: seen.add(h); part.append(h)
        if sum(g.calc_area() for g in part) < 60: [setattr(g, 'tag', True) for g in part]
    bmesh.ops.delete(b, geom=[g for g in b.faces if g.tag], context='FACES')
    uv = b.loops.layers.uv.new('UVMap'); fw, r, u_ = (np.array(p[k]) for k in ('fw', 'r', 'u'))
    for g in b.faces:
        for l in g.loops:
            w = np.array(l.vert.co); h = w @ fw; gx, gy = w @ r / h, w @ u_ / h
            l[uv].uv = ((p['at'] + (gx - p['lo'][0]) / (p['hi'][0] - p['lo'][0]) * p['w']) / p['W'], 1 - (p['hi'][1] - gy) / (p['hi'][1] - p['lo'][1]) * p['h'] / p['H'])
    b.to_mesh(me); b.free(); obs.append(ob); print(name, len(me.polygons), 'triangles', flush=True)
for o in obs: o.select_set(True)
bpy.context.view_layer.objects.active = obs[0]; bpy.ops.object.join(); o = bpy.context.object; o.name = o.data.name = 'spires'
if '--save' in a: bpy.ops.wm.save_as_mainfile(filepath=a[a.index('--save') + 1])
bpy.ops.export_scene.gltf(filepath=a[1], export_format='GLB', export_normals=False, export_materials='NONE', export_yup=True, use_selection=True, export_animations=False)
