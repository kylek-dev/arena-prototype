"""Stills of weapons in a body's right hand at the game's scale, for review.

  KIT_CYCLES_DEVICE=CUDA blender -b --factory-startup -P scripts/weapons/weapon_in_hand.py -- OUT_PREFIX [--clip Idle]
      [--frame 0.0] [--hold HOLD.json] [--stand] [--spin DEGREES] [--size W] MODEL.glb ...
The human female's kit in the clip's pose, the weapon on her `socket_weapon_r` as the game hangs it. `--hold`: her fingers
closed on the grip and the grip seated in them, from `hold_of.py` (one file for each model, its name's {} the model's). `--stand` lifts the forearm until the weapon stands upright with its foot on the ground,
turned `--spin` about itself. Blender 5.3.
"""
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/finished_kit'))
from cycles_gpu import use_gpu  # noqa: E402

args = sys.argv[sys.argv.index('--') + 1:]


def option(name, default):
    if name in args:
        k = args.index(name); value = args[k + 1]; del args[k:k + 2]
        return value
    return default


clip, frame, size = option('--clip', 'Idle'), float(option('--frame', '0')), int(option('--size', '1100'))
spin = float(option('--spin', '0'))
holds = option('--hold', None)
stand = '--stand' in args
if stand:
    args.remove('--stand')
prefix, *models = args
for model in models:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=str(ROOT / 'assets/characters/kits/meshy-human-female/meshy-human-female.glb'))
    body = list(bpy.data.objects)
    rig = next(o for o in body if o.type == 'ARMATURE')
    action = next(a for a in bpy.data.actions if a.name.split('_Armature')[0] == clip or a.name == clip)
    for track in list(rig.animation_data.nla_tracks):
        rig.animation_data.nla_tracks.remove(track)
    rig.animation_data.action = action
    if action.slots:
        rig.animation_data.action_slot = action.slots[0]
    scene.frame_set(int(action.frame_range[0] + frame * (action.frame_range[1] - action.frame_range[0])))
    bpy.context.view_layer.update()
    bones = {b.name: b for b in rig.pose.bones}
    seat = Matrix.Identity(4)
    if holds:
        hold = json.loads(Path(holds.replace('{}', Path(model).stem)).read_text())
        seat = Matrix(hold['seat'])
        rig.animation_data.action = None
        for name, turned in hold['fingers'].items():
            b = bones[name]; local = Matrix(turned)
            b.matrix = b.parent.matrix @ local
            bpy.context.view_layer.update()

    y_up = Matrix.Rotation(-math.pi / 2, 4, 'X')

    def held():
        bpy.context.view_layer.update()
        if 'socket_weapon_r' in bones:
            return rig.matrix_world @ bones['socket_weapon_r'].matrix @ seat
        return bpy.data.objects['socket_weapon_r'].matrix_world @ y_up.inverted() @ seat   # imported Z up
    bpy.ops.import_scene.gltf(filepath=model)
    weapon = [o for o in bpy.context.selected_objects]
    root = next(o for o in weapon if o.parent is None)
    # Bones and nodes lie in Blender's axes with the bone's own Y up it, as glTF's node axes are: undo the file's turn.
    if stand:
        rig.animation_data.action = None

        def turn(name, q):
            b = bones[name]; m = rig.matrix_world @ b.matrix
            b.matrix = rig.matrix_world.inverted() @ (Matrix.Translation(m.translation) @ q.to_matrix().to_4x4()
                                                      @ Matrix.Translation(-m.translation) @ m)
            bpy.context.view_layer.update()
        foot = -min((o.matrix_world @ v.co).z for o in weapon if o.type == 'MESH' for v in o.data.vertices) + .01
        for _ in range(60):
            if held().translation.z >= foot:
                break
            turn('lowerarm_r', Quaternion((1, 0, 0), math.radians(-2)))
        now = held().to_3x3()
        up, front = (now @ Vector((0, 1, 0))).normalized(), (now @ Vector((0, 0, 1))).normalized()
        q = up.rotation_difference(Vector((0, 0, 1)))
        front = q @ front; goal = Quaternion((0, 0, 1), math.radians(spin)) @ Vector((0, -1, 0))
        turn('hand_r', Quaternion((0, 0, 1), math.atan2(goal.y, goal.x) - math.atan2(front.y, front.x)) @ q)
    root.matrix_world = held() @ y_up
    bpy.context.view_layer.update()
    print('grip at', tuple(round(c, 3) for c in held().translation))
    use_gpu(scene, 32)
    world = bpy.data.worlds.new('w'); scene.world = world
    next(n for n in world.node_tree.nodes if n.type == 'BACKGROUND').inputs[0].default_value = (.42, .43, .45, 1)
    scene.view_settings.view_transform = 'Standard'
    sun = bpy.data.objects.new('s', bpy.data.lights.new('s', 'SUN')); scene.collection.objects.link(sun)
    sun.data.energy = 3.0; sun.data.angle = .2; sun.rotation_euler = (.9, 0, -.6)
    camera = bpy.data.objects.new('c', bpy.data.cameras.new('c')); scene.collection.objects.link(camera)
    scene.camera = camera; camera.data.lens = 84
    look = Vector((-.12, 0, 1.06)); camera.location = look + Vector((-2.2, -5.2, .5))
    camera.rotation_euler = (look - camera.location).to_track_quat('-Z', 'Y').to_euler()
    scene.render.resolution_x = size; scene.render.resolution_y = int(size * 1.15)
    scene.render.filepath = f'{prefix}{Path(model).stem}.png'
    bpy.ops.render.render(write_still=True)
