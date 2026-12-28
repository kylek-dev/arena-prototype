"""Build the Sunwarden's two-handed hammer for the game from Meshy's dense model.

The dense model is taken apart where the pieces meet, put right and set in the hand socket's frame (ADR 0053: +Y up the
haft to the head, +Z the striking faces, +X = Y x Z, the origin where the right hand holds):
- its lean is turned out of it, so the haft runs straight up +Y;
- the haft keeps its length and its two grips, one for each hand, and is thinned a little towards what a fist closes
  around (the user, 2026-12-27: not longer, and the model's own hilt);
- the cloth strip, which hung sideways, hangs down along the haft.
The low mesh is made for each piece: the head and the strip reduced, the haft turned from its own profile. Colour and
normals are baked from the dense pieces. The head is the `Glow` child (ADR 0150), so mark_glow.py has nothing to choose.

  ~/dev/blender-5.3/blender -b --factory-startup -P scripts/weapons/build_sunwarden_hammer.py -- RAW.glb OUT.glb [WORK.blend]
"""
import math
import os
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np

NAME = 'sunwarden-hammer'
raw, out, *work = sys.argv[sys.argv.index('--') + 1:]

# In the dense model's own units and axes once straight: x runs from the spike to the pommel.
NECK = -0.362            # the head ends and the haft's collar begins
KNOT = -0.225            # where the strip is tied
# In metres.
SCALE = 0.58             # 1.11 m from the spike to the pommel
POMMEL = -0.48           # the pommel's end below the hand
THIN = 0.74              # the haft's thickness against the model's own
HEAD_TRIS, STRIP_TRIS = 3000, 420
SIDES = 16
SIZE = 1024


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=raw)
dense = next(o for o in bpy.data.objects if o.type == 'MESH')
material = dense.active_material
me = dense.data
co = np.empty(len(me.vertices) * 3); me.vertices.foreach_get('co', co); co = co.reshape(-1, 3)
co = np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)                         # back to the file's axes, y up
tri = np.empty(len(me.polygons) * 3, int); me.polygons.foreach_get('vertices', tri); tri = tri.reshape(-1, 3)
uv = np.empty(len(me.loops) * 2); me.uv_layers.active.data.foreach_get('uv', uv); uv = uv.reshape(-1, 3, 2)

# Straighten: the haft's middle line, from slices clear of the cloth.
xs = np.arange(-0.10, 0.84, 0.02)
mid = np.array([(lambda s: (s[:, 1].min() + s[:, 1].max()) / 2)(co[np.abs(co[:, 0] - x) < 0.006]) for x in xs])
slope, level = np.polyfit(xs, mid, 1)
lean = math.atan(slope)
c, s = math.cos(lean), math.sin(lean)
p = co - [0, level, 0]
co = np.stack([c * p[:, 0] + s * p[:, 1], -s * p[:, 0] + c * p[:, 1], p[:, 2]], 1)
print(f'leaned {math.degrees(lean):.1f} degrees; now x {co[:, 0].min():.3f}..{co[:, 0].max():.3f}')

at = co[tri].mean(1)
round_haft = np.hypot(at[:, 1], at[:, 2])
strip = (at[:, 0] > -0.325) & (at[:, 0] < 0.05) & (at[:, 1] < -0.066) & (round_haft > 0.066)
head = (at[:, 0] < NECK) & ~strip
haft = ~head & ~strip
print('faces: head', head.sum(), 'haft', haft.sum(), 'strip', strip.sum())


def to_socket(q):
    """x to the pommel, y the striking face, z through: the socket's X, Y, Z."""
    return np.stack([-q[:, 2], -q[:, 0], q[:, 1]], 1)


end = co[:, 0].max()


def lay(q):
    """The haft: thinned between its collar and its pommel."""
    thin = THIN + (1.02 - THIN) * (1 - smooth(q[:, 0], NECK + 0.032, NECK + 0.062))
    thin = thin + (0.88 - THIN) * smooth(q[:, 0], end - 0.10, end - 0.08)
    return np.stack([q[:, 0] - NECK, q[:, 1] * thin, q[:, 2] * thin], 1) * SCALE


def hang(q):
    """The strip: turned to run down the haft, flat against it, its tied end under the knot."""
    top = q[:, 1].max()
    down, across, through = top - q[:, 1], q[:, 0], q[:, 2]
    # It hung straight while the haft leaned: the lean out of it again.
    across = across + down * math.tan(lean)
    across = across - np.median(across[down < 0.03])
    through = through - np.median(through[down < 0.03])
    scale = SCALE
    knot = (KNOT - NECK) * SCALE
    # The haft's side there, then a little further out as it falls.
    away = 0.052 * SCALE * THIN + 0.003 + 0.05 * down * scale
    return np.stack([knot + down * scale, across * scale, away + through * scale * 0.8], 1)


shift_y = POMMEL + (end - NECK) * SCALE                                       # the neck's height above the hand


def dense_piece(name, faces, place):
    used, index = np.unique(tri[faces], return_inverse=True)
    v = to_socket(place(co[used]))
    v[:, 1] += shift_y
    m = bpy.data.meshes.new(name)
    m.from_pydata((v @ np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]])).tolist(), [], index.reshape(-1, 3).tolist())
    m.uv_layers.new(name='raw').data.foreach_set('uv', uv[faces].ravel())
    m.materials.append(material)
    o = bpy.data.objects.new(name, m)
    scene.collection.objects.link(o)
    bm = bmesh.new(); bm.from_mesh(m)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-6)
    bm.to_mesh(m); bm.free()
    m.shade_smooth()
    return o


def join(objects, name):
    bpy.ops.object.select_all(action='DESELECT')
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    if len(objects) > 1:
        bpy.ops.object.join()
    objects[0].name = name
    return objects[0]


def points(o):
    v = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get('co', v); return v.reshape(-1, 3)


bpy.data.objects.remove(dense)
high_head = dense_piece('high head', head, lambda q: (q - [NECK, 0, 0]) * SCALE)
high_strip = dense_piece('high strip', strip, hang)
high_haft = dense_piece('high haft', haft, lay)


def reduce(source, tris, name):
    o = source.copy(); o.data = source.data.copy(); o.name = name; scene.collection.objects.link(o)
    o.data.materials.clear()
    m = o.modifiers.new('less', 'DECIMATE'); m.ratio = tris / len(o.data.polygons); m.use_collapse_triangulate = True
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=m.name)
    while o.data.uv_layers:
        o.data.uv_layers.remove(o.data.uv_layers[0])
    return o


def turned_haft():
    """The haft from its own profile: the radius every 2 mm, kept only where it turns."""
    v = points(high_haft)                                                  # Blender: z up the haft
    r = np.hypot(v[:, 0], v[:, 1])
    zs = np.arange(v[:, 2].min() + 0.001, v[:, 2].max() - 0.0005, 0.002)
    profile = np.array([[z, np.quantile(r[np.abs(v[:, 2] - z) < 0.0018], 0.72)] for z in zs])
    keep = {0, len(zs) - 1}

    def split(a, b):
        if b - a < 2:
            return
        line = np.interp(profile[a:b + 1, 0], profile[[a, b], 0], profile[[a, b], 1])
        off = np.abs(profile[a:b + 1, 1] - line)
        k = int(off.argmax())
        if off[k] > 0.0009:
            keep.add(a + k); split(a, a + k); split(a + k, b)
    split(0, len(zs) - 1)
    rings = profile[sorted(keep)]
    rings[-1, 0] += 0.006                                                  # up into the head
    print('haft rings', len(rings), 'radius', rings[:, 1].min().round(4), rings[:, 1].max().round(4))
    bm = bmesh.new()
    # A corner's circle lies inside the round it stands for: half the difference outwards.
    wide = 1 / ((1 + math.cos(math.pi / SIDES)) / 2)
    loops = [[bm.verts.new((r * wide * math.cos(2 * math.pi * k / SIDES), r * wide * math.sin(2 * math.pi * k / SIDES), z))
              for k in range(SIDES)] for z, r in rings]
    for a, b in zip(loops, loops[1:]):
        for k in range(SIDES):
            bm.faces.new((a[k], a[(k + 1) % SIDES], b[(k + 1) % SIDES], b[k]))
    foot = bm.verts.new((0, 0, v[:, 2].min()))
    for k in range(SIDES):
        bm.faces.new((loops[0][(k + 1) % SIDES], loops[0][k], foot))
    # Cut for its paint: one line up the back, and across it into lengths that pack well.
    top = rings[-1, 0]; low = rings[0, 0]
    cuts = [low + (top - low) * k / 4 for k in (1, 2, 3)]
    cut_rings = {int(np.abs(rings[:, 0] - z).argmin()) for z in cuts} | {0}
    bm.verts.index_update()
    for e in bm.edges:
        a, b = (x.index for x in e.verts)
        if a < len(rings) * SIDES and b < len(rings) * SIDES:
            if a // SIDES == b // SIDES:
                e.seam = a // SIDES in cut_rings
            else:
                e.seam = a % SIDES == 0 and b % SIDES == 0
    bmesh.ops.triangulate(bm, faces=bm.faces)
    m = bpy.data.meshes.new('haft'); bm.to_mesh(m); bm.free()
    o = bpy.data.objects.new('haft', m); scene.collection.objects.link(o)
    return o


low_head = reduce(high_head, HEAD_TRIS, 'Glow')
low_strip = reduce(high_strip, STRIP_TRIS, 'strip')
low_haft = turned_haft()


def edit(o, *steps):
    bpy.ops.object.select_all(action='DESELECT')
    o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT')
    for step in steps:
        step()
    bpy.ops.object.mode_set(mode='OBJECT')


for o in (low_head, low_strip, low_haft):
    o.data.uv_layers.new(name='UVMap')
for o in (low_head, low_strip):
    edit(o, lambda: bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0.0))
edit(low_haft, lambda: bpy.ops.uv.unwrap(method='ANGLE_BASED', margin=0.0))
for o in (low_head, low_strip, low_haft):
    o.data.shade_smooth()
# Hard where the paint is cut anyway and the surface turns sharply.
bm = bmesh.new(); bm.from_mesh(low_head.data); layer = bm.loops.layers.uv.active
for e in bm.edges:
    if len(e.link_faces) == 2 and e.calc_face_angle() > math.radians(50):
        sides = [{tuple(np.round(l[layer].uv, 5)) for l in f.loops if l.vert in e.verts} for f in e.link_faces]
        e.smooth = sides[0] == sides[1]
bm.to_mesh(low_head.data); bm.free()

bpy.ops.object.select_all(action='DESELECT')
for o in (low_head, low_strip, low_haft):
    o.select_set(True)
bpy.context.view_layer.objects.active = low_head
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.select_all(action='SELECT')
bpy.ops.uv.average_islands_scale()
bpy.ops.uv.pack_islands(rotate=True, margin_method='FRACTION', margin=8 / SIZE)
bpy.ops.object.mode_set(mode='OBJECT')

# The bake, at twice the size and halved after.
baked = bpy.data.materials.new(NAME); nodes = baked.node_tree.nodes
images = {}
for kind, space in (('BaseColor', 'sRGB'), ('Normal', 'Non-Color')):
    image = bpy.data.images.new(f'{NAME}_{kind}', SIZE * 2, SIZE * 2); image.colorspace_settings.name = space
    node = nodes.new('ShaderNodeTexImage'); node.image = image; images[kind] = node
for o in (low_head, low_strip, low_haft):
    o.data.materials.clear(); o.data.materials.append(baked)
shader = next(n for n in material.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
output = next(n for n in material.node_tree.nodes if n.type == 'OUTPUT_MATERIAL')
source = shader.inputs['Base Color'].links[0].from_socket
glowing = material.node_tree.nodes.new('ShaderNodeEmission'); material.node_tree.links.new(source, glowing.inputs[0])
scene.render.engine = 'CYCLES'; scene.cycles.device = 'CPU'; scene.cycles.samples = 4
if os.environ.get('KIT_CYCLES_DEVICE') in ('GPU', 'CUDA', 'OPTIX'):
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'finished_kit'))
    from cycles_gpu import use_gpu
    use_gpu(scene, 4)
bake = scene.render.bake
bake.use_selected_to_active = True; bake.margin = 16; bake.use_clear = False
pairs = ((high_head, low_head, 0.010), (high_strip, low_strip, 0.004), (high_haft, low_haft, 0.006))
for kind, mode in (('Normal', 'NORMAL'), ('BaseColor', 'EMIT')):
    link = material.node_tree.links.new((shader if mode == 'NORMAL' else glowing).outputs[0], output.inputs[0])
    nodes.active = images[kind]
    if kind == 'Normal':
        images[kind].image.pixels.foreach_set(np.tile(np.array([.5, .5, 1, 1], np.float32), (SIZE * 2) ** 2))
    for high, low, reach in pairs:
        bake.cage_extrusion = reach; bake.max_ray_distance = reach * 2
        bpy.ops.object.select_all(action='DESELECT')
        for o in scene.objects:
            o.hide_render = o not in (high, low)
        high.select_set(True); low.select_set(True); bpy.context.view_layer.objects.active = low
        bpy.ops.object.bake(type=mode)
    images[kind].image.scale(SIZE, SIZE)
    images[kind].image.file_format = 'JPEG'
    images[kind].image.pack()

principled = next(n for n in nodes if n.type == 'BSDF_PRINCIPLED'); links = baked.node_tree.links
links.new(images['BaseColor'].outputs[0], principled.inputs['Base Color'])
bump = nodes.new('ShaderNodeNormalMap'); links.new(images['Normal'].outputs[0], bump.inputs['Color'])
links.new(bump.outputs[0], principled.inputs['Normal'])
principled.inputs['Metallic'].default_value = 0.0; principled.inputs['Roughness'].default_value = 0.85

# Inside the head the haft draws in, or its side would lie in the head's own and flicker.
inside = points(low_head)[:, 2].min()
for v in low_haft.data.vertices:
    if v.co.z > inside:
        v.co.x *= 0.9; v.co.y *= 0.9
root = join([low_haft, low_strip], NAME); root.data.name = NAME; root.hide_render = False
low_head.parent = root; low_head.data.name = f'{NAME} Glow'
if work:
    bpy.ops.wm.save_as_mainfile(filepath=work[0])
bpy.ops.object.select_all(action='DESELECT')
root.select_set(True); low_head.select_set(True)
Path(out).parent.mkdir(parents=True, exist_ok=True)
bpy.ops.export_scene.gltf(
    filepath=out, export_format='GLB', use_selection=True, export_yup=True, export_apply=False, export_texcoords=True,
    export_normals=True, export_tangents=False, export_materials='EXPORT', export_image_format='JPEG',
    export_image_quality=92, export_cameras=False, export_lights=False, export_extras=False, export_animations=False)
v = np.concatenate([points(root), points(low_head)])
print(f'wrote {out}: {Path(out).stat().st_size / 1e6:.2f} MB, {len(root.data.polygons)} + Glow {len(low_head.data.polygons)}'
      f' triangles; Y {v[:, 2].min():.3f}..{v[:, 2].max():.3f}, Glow from {points(low_head)[:, 2].min():.3f} m')
