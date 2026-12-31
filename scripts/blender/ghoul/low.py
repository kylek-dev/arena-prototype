"""Cuts the full model down to the 12,000 triangles of the game, and gives them the weights of the rigged copy."""

import os
import bpy
import bmesh
import numpy as np
import math

W = os.environ['GHOUL_ART'] + '/work/'
bpy.ops.wm.open_mainfile(filepath=W + 'high.blend')
high = [o for o in bpy.data.objects if o.type == 'MESH'][0]
high.name = 'High'
for o in list(bpy.data.objects):
    if o is not high:
        bpy.data.objects.remove(o)
high.data.transform(high.matrix_world)
high.matrix_world.identity()
bpy.ops.import_scene.gltf(filepath=W + 'rigged.glb')
rig = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
rm = [o for o in bpy.data.objects if o.type == 'MESH' and o is not high and o.vertex_groups][0]
if rig.animation_data:
    rig.animation_data_clear()
for p in rig.pose.bones:
    p.matrix_basis.identity()
bpy.context.view_layer.update()
rc = np.array([rm.matrix_world @ v.co for v in rm.data.vertices])
hc = np.empty(len(high.data.vertices) * 3)
high.data.vertices.foreach_get('co', hc)
hc = hc.reshape(-1, 3)
print('rig bounds', rc.min(0), rc.max(0), 'high', hc.min(0), hc.max(0))
s = (rc.max(0)[2] - rc.min(0)[2]) / (hc.max(0)[2] - hc.min(0)[2])
t = rc.min(0) - hc.min(0) * s
print('scale', s, 'move', t, 'mismatch', np.abs(hc.max(0) * s + t - rc.max(0)).max())
hc = hc * s + t
high.data.vertices.foreach_set('co', hc.ravel())
high.data.update()
low = high.copy()
low.data = high.data.copy()
low.name = 'Low'
bpy.context.scene.collection.objects.link(low)
bpy.ops.object.select_all(action='DESELECT')
low.select_set(True)
bpy.context.view_layer.objects.active = low


def dec(o, n, weights=None):
    m = o.modifiers.new('d', 'DECIMATE')
    f = len(o.data.polygons)
    m.ratio = min(1, n / f)
    if weights:
        m.vertex_group = weights
        m.vertex_group_factor = 1.0
        m.invert_vertex_group = True
    bpy.ops.object.modifier_apply(modifier='d')


dec(low, 60000)
B = {b.name: (rig.matrix_world @ b.head_local, rig.matrix_world @ b.tail_local) for b in rig.data.bones}
g = low.vertex_groups.new(name='keep')
head = B['Head'][0]
hip = B['Hips'][0].z
for v in low.data.vertices:
    z = v.co.z
    w = 0.2
    if z > head.z - 0.05:
        w = 0.38 if v.co.y < head.y - 0.02 else 0.0  # the face; the hair costs enough as it is
    elif z > hip + 0.05:
        w = 0.24  # chest and shoulders
    elif 0.56 < z <= hip + 0.05 and abs(v.co.x) < 0.27:
        w = 0.27  # the cloth and the thighs under it
    if any((v.co - B[h][0]).length < 0.24 and z < B[h][0].z + 0.03 for h in ('LeftHand', 'RightHand')):
        w = 0.24
    g.add([v.index], w, 'REPLACE')
dec(low, 12000, 'keep')
low.vertex_groups.clear()
bm = bmesh.new()
bm.from_mesh(low.data)
bmesh.ops.dissolve_degenerate(bm, dist=1e-5, edges=bm.edges)
bmesh.ops.triangulate(bm, faces=bm.faces)
print(
    'low',
    len(bm.faces),
    'boundary',
    sum(e.is_boundary for e in bm.edges),
    'nonman',
    sum(not e.is_manifold for e in bm.edges),
)
bm.to_mesh(low.data)
bm.free()
for p in low.data.polygons:
    p.use_smooth = True
while len(low.data.uv_layers):
    low.data.uv_layers.remove(low.data.uv_layers[0])
low.data.uv_layers.new(name='UVMap')
bpy.ops.object.mode_set(mode='EDIT')
bpy.ops.mesh.select_all(action='SELECT')
bpy.ops.uv.smart_project(
    angle_limit=math.radians(66), island_margin=0.003, area_weight=0.6, correct_aspect=True, scale_to_bounds=False
)
bpy.ops.uv.average_islands_scale()
bpy.ops.uv.pack_islands(margin=0.003, rotate=True)
bpy.ops.object.mode_set(mode='OBJECT')
# weights: nearest place on the rig's own mesh
for gr in rm.vertex_groups:
    low.vertex_groups.new(name=gr.name)
m = low.modifiers.new('w', 'DATA_TRANSFER')
m.object = rm
m.use_vert_data = True
m.data_types_verts = {'VGROUP_WEIGHTS'}
m.vert_mapping = 'POLYINTERP_NEAREST'
m.layers_vgroup_select_src = 'ALL'
m.layers_vgroup_select_dst = 'NAME'
bpy.ops.object.modifier_apply(modifier='w')
low.data.materials.clear()
bpy.data.objects.remove(rm)
mod = low.modifiers.new('Armature', 'ARMATURE')
mod.object = rig
low.parent = rig
low.matrix_parent_inverse = rig.matrix_world.inverted()
bpy.ops.file.pack_all()
bpy.ops.wm.save_as_mainfile(filepath=W + 'low.blend')
