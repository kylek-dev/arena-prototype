"""Close-up pictures of a kit's hairstyles, on the CPU, lit and tinted the way the game does it.

blender -b --factory-startup -P hair_views.py -- KIT.glb OUT_DIR [--styles Hair_Waves,...] [--views ear_l,front,...]
        [--tint 'blonde=#c9a86a,dark=#3a2a20'] [--size 480] [--samples 24] [--skin '#rrggbb'] [--muscle 0..1] [--face NAME] [--clip NAME:FRACTION,...] [--turn left,right,down,up] [--flat]

Triangles that face away are not drawn, as in the game (a hole or a flipped piece shows). OUT_DIR/<style>_<tint>_<view>.png,
or with --clip <style>_<tint>_<clip>-<frame>_<view>.png. --turn: the head 45 degrees to a side or nodded 30, a third of it in
the neck; the camera goes with the head but for the nape and the whole figure. hair_sheet.py puts them on one sheet."""
import os
import sys
from math import radians

import bpy
from mathutils import Matrix, Vector

a = sys.argv[sys.argv.index('--') + 1:]
glb, out = a[0], a[1]
opt = lambda k, d: a[a.index(k) + 1] if k in a else d
SIZE, SAMPLES = int(opt('--size', 480)), int(opt('--samples', 24))
# view: where it looks (x left of her, y forward is minus, z up), from which side, metres across, lens distance
VIEWS = {
    'front': ((0, 0, 1.70), (0, -1, .08), .30), 'hairline': ((0, -.05, 1.735), (.1, -1, .25), .16),
    'temple_l': ((.055, -.05, 1.69), (.9, -1, .12), .15), 'temple_r': ((-.055, -.05, 1.69), (-.9, -1, .12), .15),
    'ear_l': ((.07, .02, 1.66), (1, -.08, .05), .15), 'ear_r': ((-.07, .02, 1.66), (-1, -.08, .05), .15),
    'ear34_l': ((.07, .02, 1.66), (1, .9, .1), .16), 'ear34_r': ((-.07, .02, 1.66), (-1, .9, .1), .16),
    'nape': ((0, .06, 1.60), (.0, 1, .0), .20), 'back': ((0, 0, 1.66), (0, 1, .12), .36),
    'side_l': ((0, .02, 1.68), (1, 0, .05), .36), 'side_r': ((0, .02, 1.68), (-1, 0, .05), .36),
    '34': ((0, 0, 1.68), (.8, -1, .12), .34), '34_r': ((0, 0, 1.68), (-.8, -1, .12), .34),
    'back34': ((0, .02, 1.66), (.8, 1, .2), .38), 'top': ((0, .02, 1.72), (.15, -.5, 1), .32),
    'long_back': ((0, .02, 1.52), (0, 1, .08), .66), 'long_side': ((0, .02, 1.52), (1, 0, .05), .66),
    'long_34': ((0, .02, 1.52), (.8, 1, .1), .66), 'long_front': ((0, .0, 1.52), (.35, -1, .05), .66),
    'game': ((0, 0, 1.0), (.5, 1, .42), 2.6), 'game_front': ((0, 0, 1.0), (.5, -1, .3), 2.6),
}
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=glb)
sc = bpy.context.scene
arm = next(o for o in sc.objects if o.type == 'ARMATURE')
arm.hide_render = True
meshes = {o.name: o for o in sc.objects if o.type == 'MESH'}
for n, o in meshes.items():
    if n.startswith(('Icosphere', 'Brows_')) and n != 'Brows_Natural':
        o.hide_render = True
hair = [n for n in meshes if n.startswith('Hair_')]
lin = lambda c: c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4
rgb = lambda h: [int(h.lstrip('#')[i:i + 2], 16) / 255 for i in (0, 2, 4)]
ATLAS = {'Hair_': (.8, .8, .78), 'Brows_': (.8, .8, .78)}
mixers, skins = [], []
for m in bpy.data.materials:
    if not m.node_tree:
        continue
    nt = m.node_tree
    b = next((n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'), None)
    if not b:
        continue
    b.inputs['Specular IOR Level'].default_value = .5
    if m.name.startswith(('Hair_', 'Brows_', 'Eye_Iris', 'Skin', 'Eyelid')) and not m.name.endswith('_Band') and b.inputs['Base Color'].links:
        src = b.inputs['Base Color'].links[0].from_socket
        mx = nt.nodes.new('ShaderNodeMix')
        mx.data_type, mx.blend_type = 'RGBA', 'MULTIPLY'
        mx.inputs[0].default_value = 1
        a_in, b_in = [i for i in mx.inputs if i.type == 'RGBA'][:2]
        nt.links.new(src, a_in)
        nt.links.new(next(o for o in mx.outputs if o.type == 'RGBA'), b.inputs['Base Color'])
        if m.name.startswith(('Skin', 'Eyelid')):
            skins.append(b_in)
        elif m.name.startswith('Eye'):
            b_in.default_value = (.2, .1, .05, 1)
        else:
            mixers.append(b_in)
    if '--flat' in a and b.inputs['Base Color'].links:                        # the paint alone, unlit
        end, glow = next(n for n in nt.nodes if n.type == 'OUTPUT_MATERIAL' and n.inputs[0].links), nt.nodes.new('ShaderNodeEmission')
        nt.links.new(b.inputs['Base Color'].links[0].from_socket, glow.inputs[0])
        if not b.inputs['Alpha'].links:
            nt.links.new(glow.outputs[0], end.inputs[0])
    if m.use_backface_culling and not m.name.startswith(('Skin', 'Eye', 'Mouth')):       # back faces are not drawn
        end = next(n for n in nt.nodes if n.type == 'OUTPUT_MATERIAL' and n.inputs[0].links)
        surf = end.inputs[0].links[0].from_socket
        geo, clear, mix = (nt.nodes.new(k) for k in ('ShaderNodeNewGeometry', 'ShaderNodeBsdfTransparent', 'ShaderNodeMixShader'))
        nt.links.new(geo.outputs['Backfacing'], mix.inputs[0])
        nt.links.new(surf, mix.inputs[1])
        nt.links.new(clear.outputs[0], mix.inputs[2])
        nt.links.new(mix.outputs[0], end.inputs[0])
sc.render.engine = 'CYCLES'
if '--gpu' in a:
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from cycles_gpu import use_gpu
    use_gpu(sc, SAMPLES)
sc.cycles.samples, sc.cycles.use_denoising, sc.cycles.max_bounces = SAMPLES, True, 6
sc.cycles.transparent_max_bounces = 16
sc.render.use_persistent_data = True
sc.view_settings.view_transform = 'Standard'
sc.world = bpy.data.worlds.new('w')
bg = next(n for n in sc.world.node_tree.nodes if n.type == 'BACKGROUND')
bg.inputs['Color'].default_value, bg.inputs['Strength'].default_value = (.5, .52, .56, 1), .85
sun = bpy.data.objects.new('key', bpy.data.lights.new('key', 'SUN'))
sun.data.energy, sun.data.angle = 3.0, .15
sc.collection.objects.link(sun)
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam'))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.lens, cam.data.clip_start = 85, .01
arm.data.pose_position = 'REST'
for b_in in skins:
    b_in.default_value = (*[lin(c) / lin(t) for c, t in zip(rgb(opt('--skin', '#dbab8f')), (.86, .62, .48))], 1) if '--skin' in a else (1, 1, 1, 1)
for o in meshes.values():
    for key, value in (('Muscle', float(opt('--muscle', 0))), (opt('--face', ''), 1)):
        if o.data.shape_keys and key in o.data.shape_keys.key_blocks:
            o.data.shape_keys.key_blocks[key].value = value
os.makedirs(out, exist_ok=True)
sc.render.resolution_x = sc.render.resolution_y = SIZE


TURN = []


def turn(way):
    axis, degrees = dict(left=('Z', 45), right=('Z', -45), down=('X', 30), up=('X', -30))[way]
    arm.data.pose_position = 'POSE'
    arm.animation_data_clear()
    for b in arm.pose.bones:
        b.matrix_basis = Matrix()
    bpy.context.view_layer.update()
    for name, share in (('neck_01', 1 / 3), ('Head', 2 / 3)):
        b = arm.pose.bones[name]
        at = Matrix.Translation(b.matrix.translation)
        b.matrix = at @ Matrix.Rotation(radians(degrees * share), 4, axis) @ at.inverted() @ b.matrix
        bpy.context.view_layer.update()
    TURN[:] = [Matrix.Rotation(radians(degrees), 3, axis)]


def shot(name, view):
    c, d, across = VIEWS[view]
    d = Vector(d).normalized()
    c = Vector(c)
    if arm.data.pose_position == 'POSE' and across < 2:       # follow the head
        head = arm.matrix_world @ arm.pose.bones['Head'].head - arm.matrix_world @ arm.data.bones['Head'].head_local
        c += head
    if TURN and view.startswith(('ear', 'temple', 'hairline')):
        d = TURN[0] @ d
        c = arm.pose.bones['Head'].matrix @ arm.data.bones['Head'].matrix_local.inverted() @ Vector(VIEWS[view][0])
    cam.location = c + d * across * cam.data.lens / 36
    cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
    side = Vector((-d.y, d.x, 0)).normalized()                # the sun over the camera's shoulder
    sun.rotation_euler = (-(d * .9 + side * .6 + Vector((0, 0, .9)))).to_track_quat('-Z', 'Y').to_euler()
    sc.render.filepath = os.path.join(out, name + '_' + view + '.png')
    bpy.ops.render.render(write_still=True)


styles = opt('--styles', ','.join(hair)).split(',')
views = opt('--views', 'front,hairline,temple_l,temple_r,ear_l,ear_r,ear34_l,ear34_r,nape,back').split(',')
tints = [t.split('=') for t in opt('--tint', 'blonde=#c9a86a').split(',')]
poses = [p.split(':') for p in opt('--clip', '').split(',') if p]
for tag, colour in tints:
    tint = [lin(c) / lin(t) for c, t in zip(rgb(colour), ATLAS['Hair_'])]
    for s in mixers:
        s.default_value = (*tint, 1)
    for h in styles:
        for n in hair:
            meshes[n].hide_render = n != h
        for way in [w for w in opt('--turn', '').split(',') if w]:
            turn(way)
            for v in views:
                shot(f'{h}_{tag}_{way}', v)
        for clip, frame in [] if '--turn' in a else poses or [(None, None)]:
            if clip:
                arm.data.pose_position = 'POSE'
                act = bpy.data.actions[clip]
                for t in arm.animation_data.nla_tracks:
                    t.mute = True
                arm.animation_data.action = act
                if not arm.animation_data.action_slot:
                    arm.animation_data.action_slot = act.slots[0]
                lo, hi = act.frame_range
                sc.frame_set(round(lo + float(frame) * (hi - lo)))
                bpy.context.view_layer.update()
            for v in views:
                shot(f'{h}_{tag}' + (f'_{clip}-{frame}' if clip else ''), v)
