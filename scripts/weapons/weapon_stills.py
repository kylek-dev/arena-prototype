"""Stills of weapon models beside each other, for review: each GLB from its broad side, its back, its narrow side and end.

  KIT_CYCLES_DEVICE=CUDA blender -b --factory-startup -P scripts/weapons/weapon_stills.py -- OUT_PREFIX [--glow]
      [--views front,back,side,top] [--box x0,x1,y0,y1] [--size W] MODEL.glb ...
Views are named in the file's own axes: front looks down -Z, side down -X, top down -Y. `--box` frames a part (in the
view's right and up, in metres). `--glow` paints the `Glow` part orange, to see where it ends. Blender 5.3.
"""
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'finished_kit'))
from cycles_gpu import use_gpu  # noqa: E402

args = sys.argv[sys.argv.index('--') + 1:]


def option(name, default=None):
    if name in args:
        k = args.index(name); value = args[k + 1]; del args[k:k + 2]
        return value
    return default


views = option('--views', 'front,back,side').split(',')
box = option('--box')
size = int(option('--size', '1400'))
glow = '--glow' in args
if glow:
    args.remove('--glow')
prefix, *models = args
# right, up, towards the camera; in the file's axes (y up)
VIEWS = {'front': ((1, 0, 0), (0, 1, 0), (0, 0, 1)), 'back': ((-1, 0, 0), (0, 1, 0), (0, 0, -1)),
         'side': ((0, 0, -1), (0, 1, 0), (1, 0, 0)), 'left': ((0, 0, 1), (0, 1, 0), (-1, 0, 0)),
         'top': ((1, 0, 0), (0, 0, -1), (0, 1, 0)), 'under': ((1, 0, 0), (0, 0, 1), (0, -1, 0)),
         'quarter': ((.707, 0, -.707), (-.35, .87, -.35), (.61, .5, .61))}


def z_up(v):
    return Vector((v[0], -v[2], v[1]))


for model in models:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=model)
    meshes = [o for o in bpy.data.objects if o.type == 'MESH']
    if glow:
        paint = bpy.data.materials.new('glow'); n = next(x for x in paint.node_tree.nodes if x.type == 'BSDF_PRINCIPLED')
        n.inputs['Base Color'].default_value = (1, .25, .02, 1)
        for o in meshes:
            if o.name.split('.')[0] == 'Glow':
                o.data.materials.clear(); o.data.materials.append(paint)
    points = np.concatenate([np.array([o.matrix_world @ v.co for v in o.data.vertices]) for o in meshes])
    use_gpu(scene, 24)
    world = bpy.data.worlds.new('w'); scene.world = world
    next(n for n in world.node_tree.nodes if n.type == 'BACKGROUND').inputs[0].default_value = (.42, .43, .45, 1)
    scene.view_settings.view_transform = 'Standard'
    scene.render.film_transparent = False
    camera = bpy.data.objects.new('c', bpy.data.cameras.new('c')); scene.collection.objects.link(camera)
    scene.camera = camera; camera.data.type = 'ORTHO'
    sun = bpy.data.objects.new('s', bpy.data.lights.new('s', 'SUN')); scene.collection.objects.link(sun)
    sun.data.energy = 3.0; sun.data.angle = .2
    for view in views:
        right, up, near = (z_up(v).normalized() for v in VIEWS[view])
        turn = Matrix((right, up, near)).transposed()
        flat = points @ np.array(turn)
        lo, hi = flat.min(0), flat.max(0)
        if box:
            b = [float(x) for x in box.split(',')]
            lo[:2], hi[:2] = (b[0], b[2]), (b[1], b[3])
        w, h = (hi - lo)[:2] * 1.04
        middle = (lo + hi) / 2; middle[2] = hi[2] + 2
        camera.matrix_world = Matrix.Translation(turn @ Vector(middle)) @ turn.to_4x4()
        camera.data.ortho_scale = max(w, h); camera.data.clip_end = 20
        scene.render.resolution_x = max(8, int(size * w / max(w, h)))
        scene.render.resolution_y = max(8, int(size * h / max(w, h)))
        sun.matrix_world = (turn @ Matrix.Rotation(-.6, 3, 'X') @ Matrix.Rotation(-.5, 3, 'Y')).to_4x4()
        scene.render.filepath = f'{prefix}{Path(model).stem.replace("Meshy_AI_", "")[:12]}-{view}.png'
        bpy.ops.render.render(write_still=True)
