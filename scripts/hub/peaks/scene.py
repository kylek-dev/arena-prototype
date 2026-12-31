"""Headless Blender: the range as meshes, six cube faces rendered to EXR.
blender -b --factory-startup -P scene.py -- OUTDIR SIZE SAMPLES [faces] [--save F]"""
import bpy, sys, numpy as np, math
from mathutils import Matrix, Vector
from pathlib import Path
W = Path(__import__('os').environ.get('PEAKS_WORK') or Path.home() / 'pitborn-art/hub/peaks')
a = sys.argv[sys.argv.index('--') + 1:]
out, size, spp = Path(a[0]), int(a[1]), int(a[2]); faces = [int(c) for c in (a[3] if len(a) > 3 and a[3][0] != '-' else '01345')]
out.mkdir(parents=True, exist_ok=True)
FOG = -.28
import json
PLACE = {n: p for n, p in json.load(open(Path(__file__).resolve().parent / 'place.json')).items() if (W / f'data/{n}_f.npz').exists() or (W / f'data/{n}_mesh.npz').exists()}  # x east, y north (km), turn
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene

def terrain(name, x, y, turn, small=1., tall=1., top=None):
    d = np.load(W / f'data/{name}_f.npz'); z = d['z'] * tall; L = float(d['L']) * small; n = z.shape[0]
    if top is not None: z = z - z.max() + top
    ax = ((np.arange(n) + .5) / n * L - L / 2).astype(np.float32); X, Y = np.meshgrid(ax, ax)
    keep = z > FOG - .16
    k = keep[:-1, :-1] | keep[1:, :-1] | keep[:-1, 1:] | keep[1:, 1:]
    i = np.arange(n * n).reshape(n, n); q = np.stack([i[:-1, :-1][k], i[:-1, 1:][k], i[1:, 1:][k], i[1:, :-1][k]], 1)
    used, inv = np.unique(q, return_inverse=True); q = inv.reshape(-1, 4).astype(np.int32)
    co = np.stack([X.ravel()[used], Y.ravel()[used], z.ravel()[used]], 1).astype(np.float32)
    me = bpy.data.meshes.new(name); me.vertices.add(len(co)); me.vertices.foreach_set('co', co.ravel())
    me.loops.add(q.size); me.loops.foreach_set('vertex_index', q.ravel()); me.polygons.add(len(q))
    me.polygons.foreach_set('loop_start', np.arange(len(q), dtype=np.int32) * 4)
    # Snow lies in hollows and not on ribs: how far a point lies under its surroundings.
    s = np.pad(z, 24, mode='edge').astype(np.float64)
    def box(r):
        c = np.cumsum(np.cumsum(np.pad(s, ((1, 0), (1, 0))), 0), 1); w = 2 * r + 1
        m = (c[w:, w:] - c[:-w, w:] - c[w:, :-w] + c[:-w, :-w]) / w ** 2; o = 24 - r
        return m[o:o + n, o:o + n]
    dx = L / n
    r = 4 if name == 'far' else 9; h = r // 2 + 1; b = box(r); b = (b + np.roll(b, h, 0) + np.roll(b, -h, 0) + np.roll(b, h, 1) + np.roll(b, -h, 1)) / 5; gy, gx = np.gradient(b, dx)
    for nm, v in (('hollow', (box(3) - z) / (dx * 3)), ('basin', (box(18) - z) / (dx * 18)), ('lie', 1 / np.sqrt(1 + gx * gx + gy * gy))):
        v = v.astype(np.float32).ravel()[used]
        me.attributes.new(nm, 'FLOAT', 'POINT').data.foreach_set('value', v)
    me.update(calc_edges=True); me.shade_smooth()
    ob = bpy.data.objects.new(name, me); sc.collection.objects.link(ob)
    ob.location = (x, y, 0); ob.rotation_euler[2] = math.radians(turn); me.materials.append(rock(L / n, name))
    print(name, len(co), 'verts', flush=True)

def tower(name, x, y):
    """A near tower from spires.py, its left and right as the hub sees them."""
    d = np.load(W / f'data/{name}_mesh.npz'); v, f = d['v'], d['f']; me = bpy.data.meshes.new(name); me.vertices.add(len(v)); me.vertices.foreach_set('co', v.ravel())
    me.loops.add(f.size); me.loops.foreach_set('vertex_index', f.ravel()); me.polygons.add(len(f)); me.polygons.foreach_set('loop_start', np.arange(len(f), dtype=np.int32) * 3)
    for nm in ('hollow', 'basin', 'lie'): me.attributes.new(nm, 'FLOAT', 'POINT').data.foreach_set('value', d[nm])
    me.update(calc_edges=True); me.shade_smooth(); ob = bpy.data.objects.new(name, me); sc.collection.objects.link(ob)
    ob.location = (x, y, 0); ob.rotation_euler[2] = math.atan2(-x, y); me.materials.append(rock(float(d['cell']) * 1.6, name)); print(name, len(v), 'verts', flush=True)

def rock(cell, name):
    m = bpy.data.materials.new('rock_' + name); m.use_nodes = True; t = m.node_tree; N = t.nodes; N.clear()
    def node(kind, **k):
        o = N.new(kind)
        for a, b in k.items(): setattr(o, a, b)
        return o
    def link(a, b): t.links.new(a, b)
    def math_(op, a, b=None, c=None, clamp=False):
        o = node('ShaderNodeMath', operation=op, use_clamp=clamp)
        for i, v in enumerate((a, b, c)):
            if v is None: continue
            if isinstance(v, (int, float)): o.inputs[i].default_value = v
            else: link(v, o.inputs[i])
        return o.outputs[0]
    geo = node('ShaderNodeNewGeometry'); sep = node('ShaderNodeSeparateXYZ'); link(geo.outputs['Normal'], sep.inputs[0])
    pos = node('ShaderNodeSeparateXYZ'); link(geo.outputs['Position'], pos.inputs[0])
    def noise(scale, detail=6, rough=.6, stretch=None, dist=0):
        o = node('ShaderNodeTexNoise'); o.inputs['Scale'].default_value = scale; o.inputs['Detail'].default_value = detail; o.inputs['Roughness'].default_value = rough; o.inputs['Distortion'].default_value = dist
        if stretch:
            mp = node('ShaderNodeMapping'); mp.inputs['Scale'].default_value = stretch; mp.inputs['Rotation'].default_value = (.22, .13, 0); link(geo.outputs['Position'], mp.inputs[0]); link(mp.outputs[0], o.inputs['Vector'])
        else: link(geo.outputs['Position'], o.inputs['Vector'])
        return o.outputs[0]
    at = lambda n: node('ShaderNodeAttribute', attribute_name=n).outputs['Fac']
    near = False; u = 1 / cell  # one texture cell a mesh cell
    big = noise(1.4, 5); mid = noise(u / 14, 6, .65); fine = noise(u / 3, 4, .7); beds = noise(u / 16, 6, .62, (.35, .35, 5.), .4)
    # Snow: what is flat enough, more in hollows, on the cold side (away from the sun), and higher up.
    cold = math_('MULTIPLY_ADD', sep.outputs[0], .10, math_('MULTIPLY', sep.outputs[1], -.05))
    s = math_('ADD', math_('MULTIPLY_ADD', at('lie'), .60, math_('MULTIPLY', sep.outputs[2], .40)), cold)
    rills = name == 'west'      # its even gullies drew even lines of snow: ledges and broad patches break them
    s = math_('MULTIPLY_ADD', at('hollow'), .03 if rills else .16, s); s = math_('MULTIPLY_ADD', at('basin'), .40 if rills else .30, s)
    s = math_('MULTIPLY_ADD', math_('SUBTRACT', mid, .5), .30 if rills else .20, s); s = math_('MULTIPLY_ADD', math_('SUBTRACT', fine, .5), .10, s)
    s = math_('MULTIPLY_ADD', math_('SUBTRACT', beds, .5), .34 if rills else .13, s)
    s = math_('MULTIPLY_ADD', math_('SUBTRACT', big, .5), .30 if rills else .16, s)
    s = math_('MULTIPLY_ADD', pos.outputs[2], .10 if not near else .0, s)
    r = node('ShaderNodeMapRange', interpolation_type='SMOOTHSTEP'); link(s, r.inputs[0]); lo = .575 if name == "far" else .435 if name.startswith('spire') else .555 if not near else .50
    r.inputs[1].default_value = lo; r.inputs[2].default_value = lo + .085
    snow = r.outputs[0]
    ramp = node('ShaderNodeValToRGB'); link(math_('MULTIPLY_ADD', beds, .7, math_('MULTIPLY', fine, .3)), ramp.inputs[0])
    e = ramp.color_ramp.elements; e[0].position = .33; e[0].color = (.020, .023, .029, 1); e[1].position = .68; e[1].color = (.092, .094, .102, 1)
    if name.startswith('spire'): e[0].color = (.045, .050, .061, 1); e[1].color = (.135, .142, .158, 1)     # near rock shows its faces
    mix = node('ShaderNodeMix', data_type='RGBA'); link(snow, mix.inputs['Factor']); c = [i for i in mix.inputs if i.type == 'RGBA']; link(ramp.outputs[0], c[0]); c[1].default_value = (.74, .79, .86, 1)
    bump = node('ShaderNodeBump'); bump.inputs['Distance'].default_value = cell * 1.6; link(math_('MULTIPLY_ADD', beds, 1.3, fine), bump.inputs['Height'])
    link(math_('SUBTRACT', 1., math_('MULTIPLY', snow, .85)), bump.inputs['Strength'])
    b = node('ShaderNodeBsdfDiffuse'); link([o for o in mix.outputs if o.type == 'RGBA'][0], b.inputs['Color']); link(bump.outputs[0], b.inputs['Normal'])
    o = node('ShaderNodeOutputMaterial'); link(b.outputs[0], o.inputs[0]); return m

for n, p in PLACE.items():
    if n.startswith('spire') and '--no-towers' in a: continue
    (tower if n.startswith('spire') else terrain)(n, *p)
# The hub's sun (`dusk_sun`), in the frame the cube picture is painted in.
sx, sy, sz = -.81915 , .1, .43937
sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN')); sc.collection.objects.link(sun)
sun.data.energy = math.pi; sun.data.angle = math.radians(1.2); sun.data.color = (1, 1, 1); sun.data.lightgroup if hasattr(sun.data, 'lightgroup') else None
sun.rotation_mode = 'QUATERNION'; sun.rotation_quaternion = Vector((sx, sz, sy)).to_track_quat('Z', 'Y')
w = bpy.data.worlds.new('sky'); sc.world = w; w.use_nodes = True; t = w.node_tree; bg = next(n for n in t.nodes if n.type == 'BACKGROUND')
bg.inputs[0].default_value = (1, 1, 1, 1); bg.inputs[1].default_value = 1.
# Light from above only counts for more than from the fog below.
g = t.nodes.new('ShaderNodeNewGeometry'); sp = t.nodes.new('ShaderNodeSeparateXYZ'); mr = t.nodes.new('ShaderNodeMapRange'); t.links.new(g.outputs['Incoming'], sp.inputs[0])
mr.inputs[1].default_value = .35; mr.inputs[2].default_value = -.8; mr.inputs[3].default_value = .30; mr.inputs[4].default_value = 1.35
t.links.new(sp.outputs[2], mr.inputs[0]); t.links.new(mr.outputs[0], bg.inputs[1])
# The sunset's glow, a broad low light round the sun.
gl = bpy.data.objects.new('glow', bpy.data.lights.new('glow', 'SUN')); sc.collection.objects.link(gl); gl.data.energy = math.pi; gl.data.angle = math.radians(75)
gl.rotation_mode = 'QUATERNION'; gl.rotation_quaternion = Vector((sx, sz, .42)).to_track_quat('Z', 'Y')
vl = sc.view_layers[0]
for n in ('sun', 'sky', 'glow'): vl.lightgroups.add(name=n)
sun.lightgroup = 'sun'; gl.lightgroup = 'glow'; w.lightgroup = 'sky'
vl.use_pass_position = True; vl.use_pass_normal = True
sc.render.engine = 'CYCLES'; c = sc.cycles; c.samples = spp; c.use_adaptive_sampling = True; c.adaptive_threshold = .02; c.use_denoising = False
c.max_bounces = 3; c.diffuse_bounces = 2; c.pixel_filter_type = 'BLACKMAN_HARRIS'; c.filter_width = 1.3
p = bpy.context.preferences.addons['cycles'].preferences; c.device = 'CPU'
for kind in ('OPTIX', 'CUDA'):
    try: p.compute_device_type = kind; p.get_devices()
    except Exception as e: continue
    ds = [d for d in p.devices if d.type == kind]
    if ds:
        for d in p.devices: d.use = d.type == kind
        c.device = 'GPU'; print('device', kind, flush=True); break
sc.render.resolution_x = sc.render.resolution_y = size; sc.render.resolution_percentage = 100; sc.render.film_transparent = True
sc.render.use_persistent_data = True
im = sc.render.image_settings
try: im.media_type = 'MULTI_LAYER_IMAGE'
except Exception: pass
im.file_format = 'OPEN_EXR_MULTILAYER'; im.color_depth = '32'
cam = bpy.data.objects.new('eye', bpy.data.cameras.new('eye')); sc.collection.objects.link(cam); sc.camera = cam
cam.data.type = 'PERSP'; cam.data.sensor_fit = 'HORIZONTAL'; cam.data.angle = math.pi / 2; cam.data.clip_start = .001; cam.data.clip_end = 200
B = lambda v: Vector((v[0], v[2], v[1]))   # cube frame to Blender's
AX = [((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)), ((0, 1, 0), (1, 0, 0), (0, 0, -1)), ((0, -1, 0), (1, 0, 0), (0, 0, 1)), ((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0))]
if '--save' in a: bpy.ops.wm.save_as_mainfile(filepath=a[a.index('--save') + 1])
for f in faces:
    fw, r, u = map(B, AX[f]); M = Matrix((r, u, -fw)).transposed(); assert M.determinant() > .99, f
    cam.matrix_world = M.to_4x4(); sc.render.filepath = str(out / f'face{f}.exr'); bpy.ops.render.render(write_still=True); print('face', f, flush=True)
import OpenImageIO as oiio
for f in faces:
    i = oiio.ImageInput.open(str(out / f'face{f}.exr')); n = []; px = []; sub = 0
    while i.seek_subimage(sub, 0): n += list(i.spec().channelnames); px.append(i.read_image(sub, 0, 0, i.spec().nchannels, 'float')); sub += 1
    px = np.concatenate(px, -1); i.close()
    if f == faces[0]: print(n)
    def ch(tag, cs): return np.stack([px[..., n.index(next(k for k in n if tag in k and k.endswith('.' + c)))] for c in cs], -1)
    alpha = px[..., n.index(next(k for k in n if 'Combined' in k and k.endswith('.A') and 'sun' not in k and 'sky' not in k))]
    np.savez(out / f'face{f}.npz', sun=ch('Combined_sun', 'RGB').astype(np.float16), glow=ch('Combined_glow', 'RGB').astype(np.float16), sky=ch('Combined_sky', 'RGB').astype(np.float16), pos=ch('Position', 'XYZ').astype(np.float32), nor=ch('Normal', 'XYZ').astype(np.float16), a=alpha.astype(np.float32))
