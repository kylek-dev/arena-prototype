"""Hairstyles in motion: how far each piece passes into the body in the clips, and review renders of clip frames.
blender -b --factory-startup -P hair_clips.py -- KIT.glb OUT_DIR [--styles Hair_A,Hair_B] [--clips Idle,Move_Forward,Attack,Cast]
        [--frames N] [--render side,back] [--hair r,g,b] [--skin r,g,b] [--centre z] [--scale s]
For every style (default: every Hair_* node) and N evenly spaced frames of each clip: the piece's vertices that lie
inside the body (Body_* pieces; a ray crosses them an odd number of times) deeper than 1 mm and were not inside it in the rest pose (a
piece's edge is sunk into the scalp on purpose), by body piece, with the deepest; and the piece's triangles that cross
a body triangle and did not at rest. -> OUT_DIR/hair_clips.json.
--render: Cycles (CUDA) frames of every clip from those views, upper body, brows hidden, hair and skin tinted the
way the game does -> OUT_DIR/<style>_<clip>_<view>_<k>.png"""
import bpy, json, os, sys
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
a = sys.argv[sys.argv.index('--') + 1:]; glb, out = a[0], a[1]
opt = lambda k, d: a[a.index(k) + 1] if k in a else d
os.makedirs(out, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=glb)
sc = bpy.context.scene; arm = next(o for o in sc.objects if o.type == 'ARMATURE'); arm.hide_render = True
meshes = {o.name: o for o in sc.objects if o.type == 'MESH'}
body = [o for n, o in sorted(meshes.items()) if n.startswith('Body_')]
styles = opt('--styles', ','.join(sorted(n for n in meshes if n.startswith('Hair_')))).split(',')
clips = opt('--clips', 'Idle,Move_Forward,Attack,Cast').split(','); nf = int(opt('--frames', 4))


def evaluated(objs):
    dg = bpy.context.evaluated_depsgraph_get(); P, T, R = [], [], []
    for ri, o in enumerate(objs):
        ev = o.evaluated_get(dg); me = ev.to_mesh(); mw = o.matrix_world; base = len(P)
        P += [tuple(mw @ v.co) for v in me.vertices]
        for p in me.polygons:
            vs = list(p.vertices)
            for i in range(1, len(vs) - 1): T.append((base + vs[0], base + vs[i], base + vs[i + 1])); R.append(ri)
        ev.to_mesh_clear()
    return np.array(P), np.array(T), np.array(R)


def measure(hair):
    """Per hair vertex: depth inside the body (0 outside) and the body piece; crossing hair triangles."""
    P, T, R = evaluated(body); H, HT, _ = evaluated([hair])
    bvh = BVHTree.FromPolygons([tuple(p) for p in P], [tuple(t) for t in T], all_triangles=True)
    depth = np.zeros(len(H)); part = -np.ones(len(H), int); up = Vector((0.05, 0.03, 1.0)).normalized()
    for i, h in enumerate(H):
        loc, nrm, fi, dist = bvh.find_nearest(Vector(h), 0.05)
        if loc is None: continue
        # inside: a ray up and out crosses the body an odd number of times (the head is closed above, and the neck
        # opens into it); the nearest face's normal alone misleads beside a thin flap such as an ear
        o, n = Vector(h), 0
        while n < 40:
            hit = bvh.ray_cast(o, up, 3.0)
            if hit[0] is None: break
            n += 1; o = hit[0] + up * 1e-5
        if n % 2: depth[i] = dist; part[i] = R[fi]
    hb = BVHTree.FromPolygons([tuple(p) for p in H], [tuple(t) for t in HT], all_triangles=True)
    crossing = {i for i, _ in hb.overlap(bvh)}
    return depth, part, crossing, H


def use_clip(act):
    ad = arm.animation_data or arm.animation_data_create(); ad.action = act
    if getattr(act, 'slots', None) and len(act.slots): ad.action_slot = act.slots[0]
    return act.frame_range


def frames(act):
    f0, f1 = use_clip(act); return [int(round(f0 + (f1 - f0) * k / max(nf - 1, 1))) for k in range(nf)]


acts = {c: next((x for x in bpy.data.actions if x.name == c or x.name.startswith(c + '_')), None) for c in clips}
res = {}
for s in styles:
    hair = meshes[s]; arm.data.pose_position = 'REST'; bpy.context.view_layer.update()
    d0, _, c0, _ = measure(hair); inside0 = d0 > 0
    r = res[s] = dict(rest_inside=int(inside0.sum()), rest_crossing=len(c0), clips={})
    arm.data.pose_position = 'POSE'
    for c, act in acts.items():
        if act is None: print('missing clip', c); continue
        rows = []
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update(); d, p, cr, H = measure(hair)
            new = (d > 0.001) & ~inside0
            by = {body[k].name: int((new & (p == k)).sum()) for k in np.unique(p[new])}
            rows.append(dict(frame=f, inside=int(new.sum()), deepest_mm=round(float(d[new].max() * 1e3), 1) if new.any() else 0.0,
                             by_part=by, crossing_tris=len(cr - c0), where=np.round(H[new][np.argsort(-d[new])][:4], 3).tolist()))
        r['clips'][c] = rows
        print('%s %-14s inside >1 mm (new): %s  deepest mm %s  new crossing triangles %s' % (
            s, c, [x['inside'] for x in rows], [x['deepest_mm'] for x in rows], [x['crossing_tris'] for x in rows]))
    r['worst'] = max((x['inside'] for v in r['clips'].values() for x in v), default=0)
    r['deepest_mm'] = max((x['deepest_mm'] for v in r['clips'].values() for x in v), default=0.0)
json.dump(res, open(os.path.join(out, 'hair_clips.json'), 'w'), indent=1)

views = [v for v in opt('--render', '').split(',') if v]
if views:
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from cycles_gpu import use_gpu
    use_gpu(sc, 32); sc.cycles.use_denoising = True
    lin = lambda t: tuple(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in t)
    def tint(prefix_, rgb):
        for m in bpy.data.materials:
            if m.name.startswith(prefix_):
                b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); src = b.inputs['Base Color'].links[0].from_socket
                mx = m.node_tree.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'; mx.blend_type = 'MULTIPLY'; mx.inputs['Factor'].default_value = 1; mx.inputs['B'].default_value = (*rgb, 1)
                m.node_tree.links.new(src, mx.inputs['A']); m.node_tree.links.new(mx.outputs['Result'], b.inputs['Base Color'])
    tint('Hair_', lin([float(x) for x in opt('--hair', '0.46,0.31,0.19').split(',')]))
    if '--skin' in a: tint('Skin', lin([float(x) for x in opt('--skin', '1,1,1').split(',')]))
    tint('Eye_Iris', (0.20, 0.10, 0.05))
    sc.view_settings.view_transform = 'Standard'; sc.world = bpy.data.worlds.new('w'); sc.world.use_nodes = True
    bg = next(n for n in sc.world.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs['Color'].default_value = (0.5, 0.52, 0.56, 1); bg.inputs['Strength'].default_value = 0.9
    sun = bpy.data.objects.new('key', bpy.data.lights.new('key', 'SUN')); sun.data.energy = 3.0; sun.data.angle = 0.3; sun.rotation_euler = (0.9, 0.15, 0.6); sc.collection.objects.link(sun)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam; cam.data.type = 'ORTHO'
    cam.data.ortho_scale = float(opt('--scale', 0.95)); cz = float(opt('--centre', 1.30))
    sc.render.resolution_x, sc.render.resolution_y = 520, 620
    DIR = {'side': (1, -0.05, 0.05), 'back': (-0.3, 1, 0.15), 'front': (0, -1, 0.05), '34': (0.65, -1, 0.15), 'backside': (0.8, 1, 0.1)}
    for s in styles:
        for o in sc.objects:
            if o.type == 'MESH': o.hide_render = o.name.startswith(('Brows_', 'Icosphere', 'Beard_')) or (o.name.startswith('Hair_') and o.name != s)
        for c, act in acts.items():
            if act is None: continue
            for k, f in enumerate(frames(act)):
                sc.frame_set(f)
                for v in views:
                    d = Vector(DIR[v]).normalized(); cam.location = Vector((0, 0, cz)) + d * 6; cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
                    sc.render.filepath = os.path.join(out, f'{s}_{c}_{v}_{k}.png'); bpy.ops.render.render(write_still=True)
