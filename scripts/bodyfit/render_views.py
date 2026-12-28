"""Step 2 (Blender, Cycles on the GPU): render the sculpt from several views for the landmark detectors, twice
each: with its paint ('tex') and plain grey shaded ('plain'), because painted lines fool texture-based
detectors. Body views go round the body; head views spread over yaw and pitch.
blender -b --factory-startup -P render_views.py -- SCULPT.glb TRANSFORM.json OUT_DIR VIEWS_JSON
VIEWS_JSON: {"body": [azimuths], "head_yaw": [...], "head_pitch": [...], "res": [body_w, body_h, head], "head_only": false}
Writes OUT_DIR/<view>_<pass>.png and OUT_DIR/cameras.json (world matrix, focal length in pixels)."""
import bpy, json, math, os, sys
import numpy as np
from mathutils import Matrix, Vector

a = sys.argv[sys.argv.index('--') + 1:]
glb, tfile, out, views = a[0], a[1], a[2], json.loads(a[3])
os.makedirs(out, exist_ok=True)
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'finished_kit'))
from cycles_gpu import use_gpu

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=glb)
tf = json.load(open(tfile)); s = tf['scale']; off = tf['offset']; H = tf['height']
mesh = next(o for o in sc.objects if o.type == 'MESH')
for o in list(sc.objects):
    if o.type != 'MESH': bpy.data.objects.remove(o)
mesh.parent = None
mesh.matrix_world = Matrix.Translation(Vector(off)) @ Matrix.Scale(s, 4) @ mesh.matrix_world
bpy.context.view_layer.update()
co = np.array([mesh.matrix_world @ v.co for v in mesh.data.vertices])
head = co[co[:, 2] > 0.88 * H]; hc = Vector((0.0, float(np.median(head[:, 1])), float(head[:, 2].min() + head[:, 2].max()) / 2))
if views.get('head_only'):          # a head sculpt (a bust): the head is its top 0.24 m
    head = co[co[:, 2] > H - 0.24]; hc = Vector((0.0, float(np.median(head[:, 1])), H - 0.12))
use_gpu(sc, 24)
sc.cycles.use_denoising = True
try: sc.cycles.denoiser = 'OPENIMAGEDENOISE'; sc.cycles.denoising_use_gpu = True    # denoise on the GPU too
except (TypeError, AttributeError): pass
sc.view_settings.view_transform = 'Standard'
sc.world = bpy.data.worlds.new('w'); sc.world.use_nodes = True
bg = next(n for n in sc.world.node_tree.nodes if n.type == 'BACKGROUND')
grey = bpy.data.materials.new('plain'); grey.use_nodes = True
b = next(n for n in grey.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Base Color'].default_value = (0.55, 0.55, 0.55, 1); b.inputs['Roughness'].default_value = 0.6
key = bpy.data.objects.new('key', bpy.data.lights.new('key', 'AREA')); key.data.size = 3.0; sc.collection.objects.link(key)
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
cam.data.sensor_fit = 'VERTICAL'; cam.data.sensor_height = 24.0
cams = {}


def aim(loc, target):
    cam.location = loc; cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler()


def shoot(name, loc, target, lens, w, h):
    aim(loc, target); cam.data.lens = lens
    sc.render.resolution_x, sc.render.resolution_y = w, h
    key.location = Vector(loc) + Vector((0.8, 0, 1.2)); key.rotation_euler = (Vector(target) - key.location).to_track_quat('-Z', 'Y').to_euler()
    bpy.context.view_layer.update()
    for pas in ('tex', 'plain'):
        if pas == 'tex':      # paint under even light: what a photo-trained detector expects of skin and eyes
            sc.view_layers[0].material_override = None; key.data.energy = 0; bg.inputs['Color'].default_value = (1, 1, 1, 1); bg.inputs['Strength'].default_value = 1.0
        else:                 # shape only: grey under a soft key light
            sc.view_layers[0].material_override = grey; key.data.energy = 12 * (Vector(loc) - Vector(target)).length ** 2; bg.inputs['Color'].default_value = (0.6, 0.62, 0.66, 1); bg.inputs['Strength'].default_value = 0.5
        sc.render.filepath = os.path.join(out, f'{name}_{pas}.png'); bpy.ops.render.render(write_still=True)
    f_px = lens / 24.0 * h
    cams[name] = dict(matrix=[list(r) for r in cam.matrix_world], f_px=f_px, w=w, h=h)


bw, bh, hr = views['res']
for az in views['body']:            # azimuth 0 = in front of the character (-Y); positive turns towards its left (+X)
    r = 1.85 * H; t = math.radians(az)
    shoot(f'body{az:03d}', (r * math.sin(t), -r * math.cos(t), 0.5 * H), (0, 0, 0.5 * H), 35, bw, bh)
for yaw in views['head_yaw']:
    for pitch in views['head_pitch']:
        r = 0.9 * H; t, p = math.radians(yaw), math.radians(pitch)
        loc = hc + Vector((r * math.cos(p) * math.sin(t), -r * math.cos(p) * math.cos(t), r * math.sin(p)))
        shoot(f'head_y{yaw:+03d}_p{pitch:+03d}', tuple(loc), tuple(hc), 85, hr, hr)
json.dump(cams, open(os.path.join(out, 'cameras.json'), 'w'), indent=1)
print('rendered %d views x 2 passes' % len(cams))
