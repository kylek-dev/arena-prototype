"""Blender half of the gates, on the kit GLB the game would load:
  - self-intersections of the welded body (Body_* pieces) in the rest pose, split into near the mouth corners / elsewhere
  - each face preset (Body_Head shape key) at 1.0: new self-intersections and flipped triangles against the rest pose
  - clip frames: intersections between body parts that are not neighbours, N frames of every clip
  - review renders (front, side, back, face; Cycles on the GPU) unless --no-render
blender -b --factory-startup -P gates_blender.py -- KIT.glb OUT_DIR ARGS_JSON
ARGS_JSON: {"mouth_corners": [[x,y,z],[x,y,z]], "frames": 4, "height": H}  -> OUT_DIR/blender_gates.json, OUT_DIR/review_*.png"""
import bpy, json, os, sys
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

a = sys.argv[sys.argv.index('--') + 1:]; glb, out, args = a[0], a[1], json.loads(a[2]); render = '--no-render' not in a
os.makedirs(out, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=glb)
sc = bpy.context.scene; arm = next(o for o in sc.objects if o.type == 'ARMATURE')
body = sorted([o for o in sc.objects if o.type == 'MESH' and o.name.startswith('Body_')], key=lambda o: o.name)
head = next(o for o in body if o.name.startswith('Body_Head'))


def tris():
    """Evaluated triangles of the body pieces, with vertices welded across the pieces' seams, and the piece of each."""
    dg = bpy.context.evaluated_depsgraph_get(); P, T, R = [], [], []
    for ri, o in enumerate(body):
        ev = o.evaluated_get(dg); me = ev.to_mesh(); mw = o.matrix_world; base = len(P)
        P += [tuple(mw @ v.co) for v in me.vertices]
        for p in me.polygons:
            vs = list(p.vertices)
            for i in range(1, len(vs) - 1): T.append((base + vs[0], base + vs[i], base + vs[i + 1])); R.append(ri)
        ev.to_mesh_clear()
    P = np.array(P); T = np.array(T)
    _, first, inv = np.unique(np.round(P * 1e5).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    return P, inv.reshape(-1)[T], np.array(R)


def crossings(P, Tw, Ti):
    bvh = BVHTree.FromPolygons([tuple(p) for p in P], [tuple(t) for t in Ti], all_triangles=True)
    out = []
    for i, j in bvh.overlap(bvh):
        if i < j and not (set(Tw[i]) & set(Tw[j])): out.append((i, j))
    return out


def normals(P, T):
    n = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-20)


arm.data.pose_position = 'REST'; bpy.context.view_layer.update()
_, Tw, R = tris()                       # welded vertex ids per triangle: triangles sharing one are neighbours, not crossings
def unwelded():
    dg = bpy.context.evaluated_depsgraph_get(); P, T = [], []
    for o in body:
        ev = o.evaluated_get(dg); me = ev.to_mesh(); mw = o.matrix_world; base = len(P)
        P += [tuple(mw @ v.co) for v in me.vertices]
        for p in me.polygons:
            vs = list(p.vertices)
            for i in range(1, len(vs) - 1): T.append((base + vs[0], base + vs[i], base + vs[i + 1]))
        ev.to_mesh_clear()
    return np.array(P), np.array(T)
P0, T0 = unwelded()
mc = np.array(args['mouth_corners'])
def classify(P, T, pairs):
    c = P[T[[i for i, _ in pairs]]].mean(1) if pairs else np.zeros((0, 3))
    near = np.array([np.min(np.linalg.norm(mc - x, axis=1)) < 0.006 for x in c], bool)
    return int(near.sum()), int((~near).sum()), [ (body[R[i]].name, body[R[j]].name, np.round(P[T[i]].mean(0), 3).tolist()) for (i, j), nr in zip(pairs, near) if not nr][:12]
rest_pairs = crossings(P0, Tw, T0); rest_set = set(rest_pairs)
near_m, else_m, where = classify(P0, T0, rest_pairs)
import collections
by_piece = collections.Counter('%s/%s' % tuple(sorted((body[R[i]].name, body[R[j]].name))) for i, j in rest_pairs)
res = dict(rest=dict(total=len(rest_pairs), mouth_corners=near_m, elsewhere=else_m, by_piece=dict(by_piece.most_common()), where=where), triangles=len(T0))
print('rest: %d crossing pairs (%d at the mouth corners)' % (len(rest_pairs), near_m))
# neighbours: pieces that share a welded vertex at rest
nb = set()
wv = {}
for t, r in zip(Tw, R):
    for v in t: wv.setdefault(v, set()).add(r)
for s in wv.values():
    for x in s:
        for y in s: nb.add((x, y))
n0 = normals(P0, T0)
# ---- face presets
keys = [k for k in (head.data.shape_keys.key_blocks if head.data.shape_keys else []) if k.name != 'Basis']
res['shape_keys'] = {}
for k in keys:
    k.value = 1.0; bpy.context.view_layer.update()
    P, T = unwelded(); pairs = crossings(P, Tw, T); new = [p for p in pairs if p not in rest_set]
    flips = int((np.sum(normals(P, T) * n0, 1) < 0).sum())
    res['shape_keys'][k.name] = dict(new_crossings=len(new), flips=flips, where=[np.round(P[T[i]].mean(0), 3).tolist() for i, _ in new[:8]])
    print('shape key %-8s new crossings %d, flips %d' % (k.name, len(new), flips))
    k.value = 0.0
bpy.context.view_layer.update()
# ---- clip frames
arm.data.pose_position = 'POSE'; ad = arm.animation_data or arm.animation_data_create(); res['clips'] = {}
for act in sorted(bpy.data.actions, key=lambda x: x.name):
    ad.action = act
    if getattr(act, 'slots', None) and len(act.slots): ad.action_slot = act.slots[0]
    f0, f1 = act.frame_range; nf = args.get('frames', 4); counts = []
    for i in range(nf):
        sc.frame_set(int(round(f0 + (f1 - f0) * i / max(nf - 1, 1)))); bpy.context.view_layer.update()
        P, T = unwelded(); pairs = crossings(P, Tw, T)
        counts.append(sum(1 for x, y in pairs if (R[x], R[y]) not in nb))
    res['clips'][act.name] = counts
    print('clip %-20s non-neighbour crossings per frame %s' % (act.name, counts))
arm.data.pose_position = 'REST'; ad.action = None; sc.frame_set(0)
json.dump(res, open(os.path.join(out, 'blender_gates.json'), 'w'), indent=1)
if render:
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'finished_kit'))
    from cycles_gpu import use_gpu
    use_gpu(sc, 32); sc.cycles.use_denoising = True
    try: sc.cycles.denoising_use_gpu = True
    except AttributeError: pass
    for o in sc.objects:
        if o.type == 'MESH' and o.name.startswith(('Hair_', 'Beard_', 'Icosphere')): o.hide_render = True
    sc.view_settings.view_transform = 'Standard'; sc.world = bpy.data.worlds.new('w'); sc.world.use_nodes = True
    bg = next(n for n in sc.world.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs['Color'].default_value = (0.5, 0.52, 0.56, 1); bg.inputs['Strength'].default_value = 0.8
    sun = bpy.data.objects.new('key', bpy.data.lights.new('key', 'SUN')); sun.data.energy = 3.0; sun.data.angle = 0.3; sun.rotation_euler = (0.9, 0.15, 0.6); sc.collection.objects.link(sun)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    H = args['height']
    for name, loc, tgt, lens, res_ in (('front', (0, -4.2, 0.55 * H), (0, 0, 0.5 * H), 50, (600, 900)), ('side', (4.2, 0, 0.55 * H), (0, 0, 0.5 * H), 50, (600, 900)),
                                       ('back', (0, 4.2, 0.55 * H), (0, 0, 0.5 * H), 50, (600, 900)), ('face', (0.25, -0.95, 0.93 * H), (0, 0, 0.93 * H), 85, (700, 700))):
        cam.location = loc; cam.data.lens = lens; cam.rotation_euler = (Vector(tgt) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler()
        sc.render.resolution_x, sc.render.resolution_y = res_; sc.render.filepath = os.path.join(out, f'review_{name}.png'); bpy.ops.render.render(write_still=True)
