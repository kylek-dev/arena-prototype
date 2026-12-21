"""Ambient occlusion of a kit's body, baked per material (Blender 5.3, Cycles).

`bake(glb_path, materials, sizes)` imports the kit, keeps only the body,
the underclothes and the head (no hair, brows, beards or eyes, which come
and go with the player's choices), and bakes AO into one image per
material. Returns {material: float array [H, W], top row first}.
"""
import bpy
import numpy as np

KEEP = ('Body_', 'Trunks')


def bake(glb_path, materials, sizes, samples=48):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb_path)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = samples
    scene.cycles.device = 'CPU'
    try:
        prefs = bpy.context.preferences.addons['cycles'].preferences
        prefs.compute_device_type = 'CUDA'
        prefs.get_devices()
        for device in prefs.devices:
            device.use = True
        scene.cycles.device = 'GPU'
    except Exception as error:  # no GPU: the CPU bakes it, slower
        print('bake on CPU:', error)
    for ob in list(bpy.data.objects):
        if ob.type == 'MESH' and not ob.name.startswith(KEEP):
            bpy.data.objects.remove(ob)
    images = {}
    for name in materials:
        size = sizes[name]
        images[name] = bpy.data.images.new(f'ao_{name}', size, size, float_buffer=True)
    meshes = [ob for ob in bpy.data.objects if ob.type == 'MESH']
    # Every material slot gets a selected image node: the bake target of its
    # material, or a throwaway for the others.
    spare = bpy.data.images.new('spare', 64, 64)
    for mat in bpy.data.materials:
        if not mat.use_nodes:
            continue
        node = mat.node_tree.nodes.new('ShaderNodeTexImage')
        base = mat.name.split('.')[0]
        node.image = images.get(base, spare)
        mat.node_tree.nodes.active = node
    # The armature's modifier poses nothing (rest pose); bake as is.
    bpy.ops.object.select_all(action='DESELECT')
    for ob in meshes:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    scene.render.bake.margin = 8
    scene.render.bake.use_clear = True
    bpy.ops.object.bake(type='AO')
    out = {}
    for name, image in images.items():
        w, h = image.size
        px = np.empty(w * h * 4, np.float32)
        image.pixels.foreach_get(px)
        out[name] = px.reshape(h, w, 4)[::-1, :, 0].copy()
    return out
