"""Writes the body with its clips and maps: `export.py -- SIZE OUT.glb`."""

import bmesh
import bpy
import sys
import os

W = os.environ['GHOUL_ART'] + '/work/'
size, out = int(sys.argv[-2]), sys.argv[-1]
bpy.ops.wm.open_mainfile(filepath=W + 'ghoul.blend')
body = [o for o in bpy.data.objects if o.type == 'MESH'][0]
# Flakes of a single triangle, left loose by the cutting, go. A corner keeps its four strongest bones.
body.data.validate()
mesh = bmesh.new()
mesh.from_mesh(body.data)
flakes = [face for face in mesh.faces if all(len(corner.link_faces) == 1 for corner in face.verts)]
bmesh.ops.delete(mesh, geom=flakes, context='FACES')
bones = mesh.verts.layers.deform.active
for corner in mesh.verts:
    held = sorted(corner[bones].items(), key=lambda bone: -bone[1])[:4]
    whole = sum(weight for _, weight in held)
    corner[bones].clear()
    for bone, weight in held:
        corner[bones][bone] = weight / whole
mesh.to_mesh(body.data)
print('flakes', len(flakes))
m = bpy.data.materials.new('Ghoul')
body.data.materials.clear()
body.data.materials.append(m)
m.use_nodes = True
nt = m.node_tree
b = [n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'][0]


def tex(f, srgb=False):
    n = nt.nodes.new('ShaderNodeTexImage')
    n.image = bpy.data.images.load(W + f)
    n.image.colorspace_settings.name = 'sRGB' if srgb else 'Non-Color'
    return n


nt.links.new(tex(f'x_color_{size}.jpg', True).outputs[0], b.inputs['Base Color'])
o = tex(f'x_orm_{size}.jpg')
s = nt.nodes.new('ShaderNodeSeparateColor')
nt.links.new(o.outputs[0], s.inputs[0])
nt.links.new(s.outputs[1], b.inputs['Roughness'])
nt.links.new(s.outputs[2], b.inputs['Metallic'])
nm = nt.nodes.new('ShaderNodeNormalMap')
nt.links.new(tex(f'x_normal_{size}.jpg').outputs[0], nm.inputs['Color'])
nt.links.new(nm.outputs[0], b.inputs['Normal'])
g = bpy.data.node_groups.new('glTF Material Output', 'ShaderNodeTree')
g.interface.new_socket('Occlusion', in_out='INPUT', socket_type='NodeSocketFloat')
gn = nt.nodes.new('ShaderNodeGroup')
gn.node_tree = g
nt.links.new(s.outputs[0], gn.inputs[0])
m.use_backface_culling = True
for o in list(bpy.data.objects):
    if o.type not in ('MESH', 'ARMATURE'):
        bpy.data.objects.remove(o)
for t in body.parent.animation_data.nla_tracks:
    t.mute = False
bpy.ops.export_scene.gltf(
    filepath=out,
    export_format='GLB',
    export_image_format='AUTO',
    export_animations=True,
    export_animation_mode='NLA_TRACKS',
    export_tangents=False,
    export_skins=True,
    export_influence_nb=4,
    export_optimize_animation_size=True,
    export_force_sampling=True,
    export_morph=False,
    export_yup=True,
    export_def_bones=False,
    export_extras=False,
    export_frame_range=False,
    export_anim_slide_to_zero=True,
)
