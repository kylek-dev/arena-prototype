"""Bakes the full model's color, roughness, normals and hollows onto the cut down one."""

import os
import bpy

W = os.environ['GHOUL_ART'] + '/work/'
bpy.ops.wm.open_mainfile(filepath=W + 'low.blend')
high, low = bpy.data.objects['High'], bpy.data.objects['Low']
for x in low.modifiers:
    x.show_render = x.show_viewport = False
s = bpy.context.scene
s.render.engine = 'CYCLES'
p = bpy.context.preferences.addons['cycles'].preferences
for kind in ('OPTIX', 'CUDA'):
    try:
        p.compute_device_type = kind
    except TypeError:
        continue
    p.get_devices()
    d = [x for x in p.devices if x.type == kind]
    if d:
        for x in p.devices:
            x.use = x.type == kind
        break
s.cycles.device = 'GPU'
print('DEVICE', kind)
hm = high.data.materials[0]
nt = hm.node_tree
bsdf = [n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'][0]
out = [n for n in nt.nodes if n.type == 'OUTPUT_MATERIAL'][0]
src = {k: bsdf.inputs[k].links[0].from_socket for k in ('Base Color', 'Roughness', 'Metallic') if bsdf.inputs[k].links}
print({k: v.node.name for k, v in src.items()})
em = nt.nodes.new('ShaderNodeEmission')
S = 2048
lm = bpy.data.materials.new('Ghoul')
low.data.materials.append(lm)
lm.use_nodes = True
tn = lm.node_tree.nodes.new('ShaderNodeTexImage')
lm.node_tree.nodes.active = tn
tn.select = True
bpy.ops.object.select_all(action='DESELECT')
high.select_set(True)
low.select_set(True)
bpy.context.view_layer.objects.active = low


def bake(name, kind, sock=None, samples=4, srgb=False):
    im = bpy.data.images.new(name, S, S, float_buffer=False, is_data=not srgb)
    tn.image = im
    if sock:
        nt.links.new(sock, em.inputs['Color'])
        nt.links.new(em.outputs[0], out.inputs['Surface'])
    else:
        nt.links.new(bsdf.outputs[0], out.inputs['Surface'])
    s.cycles.samples = samples
    try:
        bpy.ops.object.bake(
            type=kind,
            use_selected_to_active=True,
            cage_extrusion=0.012,
            max_ray_distance=0.03,
            margin=12,
            margin_type='EXTEND',
            normal_space='TANGENT',
            use_clear=True,
        )
    except RuntimeError as e:
        print('BAKE FAIL', name, e)
        raise
    im.filepath_raw = W + name + '.png'
    im.file_format = 'PNG'
    im.save()
    print('baked', name, flush=True)


bake('g_color', 'EMIT', src['Base Color'], srgb=True)
bake('g_rough', 'EMIT', src['Roughness'])
if 'Metallic' in src:
    bake('g_metal', 'EMIT', src['Metallic'])
bake('g_normal', 'NORMAL', samples=16)
bake('g_ao', 'AO', samples=96)
