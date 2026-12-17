"""Flat-paint renders of a body's raw dense sculpt placed in the work space (kitlib.dense_to_work), for reading
the painted eye outline and for side-by-side review. Cycles on the GPU; the paint is shown unlit (emission).
KIT_BODY=... blender -b --factory-startup -P ref_dense.py -- OUT_DIR name:cx,cy,cz:dx,dy,dz:scale[:w,h] ..."""
import bpy, sys, os
from mathutils import Vector, Matrix
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bodies import BODY, RAW
from cycles_gpu import use_gpu
a = sys.argv[sys.argv.index('--') + 1:]; out = a[0]; os.makedirs(out, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=RAW + BODY['dense'])                      # the importer turns glTF Y-up into Blender Z-up
ob = next(o for o in bpy.context.scene.objects if o.type == 'MESH')
s, dz = BODY['dense_to_low']; g = BODY['game_scale']
ob.matrix_world = Matrix.Diagonal((g, g, g, 1)) @ Matrix.Translation((0, 0, dz)) @ Matrix.Diagonal((s, s, s, 1)) @ ob.matrix_world
for m in ob.data.materials:
    nt = m.node_tree; tex = next(n for n in nt.nodes if n.type == 'TEX_IMAGE'); outn = next(n for n in nt.nodes if n.type == 'OUTPUT_MATERIAL')
    em = nt.nodes.new('ShaderNodeEmission'); nt.links.new(tex.outputs['Color'], em.inputs['Color']); nt.links.new(em.outputs['Emission'], outn.inputs['Surface'])
sc = bpy.context.scene; use_gpu(sc, 16); sc.view_settings.view_transform = 'Standard'
sc.world = bpy.data.worlds.new('w'); sc.world.use_nodes = True
bg = next(n for n in sc.world.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs['Color'].default_value = (0.12, 0.12, 0.13, 1)
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam; cam.data.type = 'ORTHO'
for spec in a[1:]:
    p = spec.split(':'); c = Vector(tuple(map(float, p[1].split(',')))); d = Vector(tuple(map(float, p[2].split(',')))).normalized()
    sc.render.resolution_x, sc.render.resolution_y = tuple(map(int, p[4].split(','))) if len(p) > 4 else (1200, 1200)
    cam.location = c + d * 5; cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); cam.data.ortho_scale = float(p[3])
    sc.render.filepath = os.path.join(out, p[0] + '.png'); bpy.ops.render.render(write_still=True)
