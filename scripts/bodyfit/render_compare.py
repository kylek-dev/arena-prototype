"""Blender: the raw head target and the fitted kit's face, same cameras (front, three-quarter), game tints applied
(eyes, brows; skin 'Natural' is untinted).  blender -b --factory-startup -P render_compare.py -- ARGS_JSON
ARGS_JSON: {"kit": glb, "head": glb, "head_tf": transform.json, "align": [[4x4]], "centre": [x,y,z], "out": dir,
            "tints": {"Eye_Iris": [r,g,b], "Brows": [r,g,b]}}  -> out/cmp_{raw,kit}_{front,threequarter}.png"""
import bpy, json, math, sys
from mathutils import Matrix, Vector
a = json.loads(sys.argv[sys.argv.index('--') + 1])
sys.path.insert(0, a['finished_kit'])
from cycles_gpu import use_gpu                                              # noqa: E402  (Cycles on the GPU, never CPU)


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
    sc.render.engine = 'CYCLES'; use_gpu(sc, 64); sc.cycles.use_denoising = True
    try: sc.cycles.denoiser = 'OPENIMAGEDENOISE'; sc.cycles.denoising_use_gpu = True
    except Exception: pass
    sc.render.resolution_x, sc.render.resolution_y = 700, 800; sc.view_settings.view_transform = 'Standard'
    w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (0.065, 0.07, 0.08, 1); w.node_tree.nodes['Background'].inputs[1].default_value = 1.0
    c = Vector(a['centre'])
    for name, loc, energy, size in (('key', (-0.5, -1.2, 0.6), 22, 0.8), ('fill', (0.7, -1.0, 0.1), 9, 1.0), ('rim', (0.2, 0.8, 0.5), 8, 0.6)):
        ld = bpy.data.lights.new(name, 'AREA'); ld.energy = energy; ld.size = size; o = bpy.data.objects.new(name, ld); sc.collection.objects.link(o)
        o.location = c + Vector(loc); o.rotation_euler = (c - o.location).to_track_quat('-Z', 'Y').to_euler()
    return sc


def shoot(sc, tag):
    c = Vector(a['centre']); cam = bpy.data.objects.get('cam') or bpy.data.objects.new('cam', bpy.data.cameras.new('cam'))
    if cam.name not in sc.collection.objects: sc.collection.objects.link(cam)
    sc.camera = cam; cam.data.lens = 85
    for view, yaw in (('front', 0), ('threequarter', 35)):
        t = math.radians(yaw); cam.location = c + Vector((-math.sin(t) * 0.78, -math.cos(t) * 0.78, 0.0))
        cam.rotation_euler = (c - cam.location).to_track_quat('-Z', 'Y').to_euler()
        sc.render.filepath = a['out'] + 'cmp_%s_%s.png' % (tag, view); bpy.ops.render.render(write_still=True)


def tint(mat, rgb):
    nt = mat.node_tree; bs = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'); inp = bs.inputs['Base Color']
    if not inp.links: return
    src = inp.links[0].from_socket; mx = nt.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'; mx.blend_type = 'MULTIPLY'; mx.inputs[0].default_value = 1.0
    nt.links.new(src, mx.inputs[6]); mx.inputs[7].default_value = (*rgb, 1); nt.links.new(mx.outputs[2], inp)


# raw head target, placed in body space (prep transform, then the landmark alignment)
sc = fresh(); bpy.ops.import_scene.gltf(filepath=a['head']); tf = json.load(open(a['head_tf']))
for o in [o for o in sc.objects if o.type == 'MESH']:
    o.matrix_world = Matrix(a['align']) @ Matrix.Translation(Vector(tf['offset'])) @ Matrix.Scale(tf['scale'], 4) @ o.matrix_world
shoot(sc, 'raw')
# the kit (rest pose), tinted as the game would
sc = fresh(); bpy.ops.import_scene.gltf(filepath=a['kit'])
for o in sc.objects:
    if o.type == 'MESH' and (o.name.startswith('Brows_') and o.name != a.get('brows', 'Brows_Natural')): o.hide_render = True
for m in bpy.data.materials:
    for k, rgb in a['tints'].items():
        if m.name.startswith(k) and m.use_nodes: tint(m, rgb)
for o in sc.objects:
    if o.type == 'ARMATURE': o.data.pose_position = 'REST'
shoot(sc, 'kit')
