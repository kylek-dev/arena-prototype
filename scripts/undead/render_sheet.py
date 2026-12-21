"""Review sheet of a kit GLB (runs in Blender 5.3's Python).

    blender -b --factory-startup --python render_sheet.py -- KIT.glb OUT.png [HAIR] [IMAGE=FILE ...]

Renders the kit's rest pose (front, back three-quarter, face) on flat grey
with EEVEE and the Standard view transform, and writes them side by side.
HAIR names the one hair node shown (none by default); every other optional
piece (other hair, beards, extra brows) is hidden. IMAGE=FILE replaces the
GLB image named IMAGE with FILE (a complexion or eye glow variant).
"""
import math
import os
import sys
import tempfile

import bpy
import numpy as np
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
src, out = argv[0], argv[1]
swaps = dict(a.split('=', 1) for a in argv[2:] if '=' in a)
rest = [a for a in argv[2:] if '=' not in a]
hair = rest[0] if rest else None

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
for name, path in swaps.items():
    # The GLB's images are packed: the texture nodes are pointed at the file instead.
    old, new = bpy.data.images[name], bpy.data.images.load(path)
    for mat in bpy.data.materials:
        for node in mat.node_tree.nodes if mat.node_tree else ():
            if node.type == 'TEX_IMAGE' and node.image == old:
                node.image = new
shown_brows = 'Brows_Fine'
for ob in bpy.data.objects:
    if ob.type != 'MESH':
        continue
    name = ob.name
    optional = name.startswith(('Hair_', 'Beard_', 'Brows_'))
    keep = name == hair or name == shown_brows
    if optional and not keep:
        ob.hide_render = True
# Hair is tinted in the game (its textures are near-white greys): an ash
# grey here, as an undead player might choose.
for mat in bpy.data.materials:
    if mat.name.startswith(('Hair_', 'Brows_')) and mat.use_nodes:
        bsdf = mat.node_tree.nodes.get('Principled BSDF')
        tex = next((n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE'), None)
        if bsdf and tex:
            tint = mat.node_tree.nodes.new('ShaderNodeMix')
            tint.data_type = 'RGBA'
            tint.blend_type = 'MULTIPLY'
            tint.inputs[0].default_value = 1.0
            mat.node_tree.links.new(tex.outputs['Color'], tint.inputs[6])
            tint.inputs[7].default_value = (0.36, 0.36, 0.35, 1)
            mat.node_tree.links.new(tint.outputs[2], bsdf.inputs['Base Color'])
# The scene.
scene = bpy.context.scene
scene.render.engine = 'BLENDER_EEVEE'
scene.view_settings.view_transform = 'Standard'
scene.view_settings.look = 'None'
world = bpy.data.worlds.new('w')
scene.world = world
world.node_tree.nodes['Background'].inputs[0].default_value = (0.18, 0.18, 0.19, 1)
world.node_tree.nodes['Background'].inputs[1].default_value = 0.9
sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN'))
sun.data.energy = 2.2
sun.rotation_euler = (math.radians(50), math.radians(0), math.radians(25))
scene.collection.objects.link(sun)
rim = bpy.data.objects.new('rim', bpy.data.lights.new('rim', 'SUN'))
rim.data.energy = 1.2
rim.rotation_euler = (math.radians(70), math.radians(0), math.radians(200))
scene.collection.objects.link(rim)
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam'))
scene.collection.objects.link(cam)
scene.camera = cam
scene.render.film_transparent = False

# glTF +Z forward / +Y up becomes Blender -Y forward / +Z up.
meshes = [o for o in bpy.data.objects if o.type == 'MESH' and not o.hide_render]
top = max((o.matrix_world @ Vector(c)).z for o in meshes for c in o.bound_box)
eye = next((o for o in meshes if o.name.startswith('Eyes')), None)
face_z = top - 0.1 if eye is None else max((eye.matrix_world @ Vector(c)).z for c in eye.bound_box)


def shot(location, target, lens, w, h):
    cam.location = Vector(location)
    d = Vector(target) - cam.location
    cam.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()
    cam.data.lens = lens
    scene.render.resolution_x, scene.render.resolution_y = w, h
    path = tempfile.mktemp(suffix='.png')
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(path)
    px = np.empty(w * h * 4, np.float32)
    image.pixels.foreach_get(px)
    bpy.data.images.remove(image)
    os.unlink(path)
    return px.reshape(h, w, 4)


mid = top / 2
H = 900
views = [
    shot((0, -3.5, mid), (0, 0, mid), 50, 480, H),
    shot((2.4, 2.5, mid + 0.15), (0, 0, mid), 50, 480, H),
    shot((-2.5, -2.4, mid + 0.1), (0, 0, mid), 50, 480, H),
    shot((0.32, -0.62, face_z - 0.02), (0, 0.0, face_z - 0.04), 50, 560, H),
]
sheet = np.concatenate(views, 1)
h, w = sheet.shape[:2]
image = bpy.data.images.new('sheet', w, h)
image.pixels.foreach_set(sheet.ravel())
image.file_format = 'PNG'
image.filepath_raw = out
image.save()
print('sheet', out)
