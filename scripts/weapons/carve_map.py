"""Bake the map of a weapon's carving that infusions are set into (crates/arena-client/src/weapon_glow/carved.rs).

From the build's work file (build_sunwarden_hammer.py's WORK.blend), whose dense head and low `Glow` part lie on each
other: R how deep a place is carved (the emblem whole, other grooves less), G its distance from the emblem (1: 0.25 m),
B its distance from the nearest crack (1: 0.012 m). Cracks are drawn in space, so they know no seam.

  blender -b --factory-startup -P scripts/weapons/carve_map.py -- WORK.blend HIGH LOW NAME EMBLEM_RADIUS
writes assets/textures/infusions/carved-NAME.png. The emblem is looked for on the part's two broad sides, by itself.

A weapon without an emblem names the place its infusion starts from instead of EMBLEM_RADIUS (socket frame, metres):
  --seat [about=x|y|z,A,B,R] [x=LO,HI] [y=LO,HI] [z=LO,HI] [floor=F]
is what lies within R of the line along that axis through A, B (its other two coordinates, in order) and between the
limits given. HIGH and LOW may be several, joined with +. Its carving counts as the emblem; with floor=1 so does its smooth surface, as a bell's band or a glass.
  [jag=J]  its limits stray by up to J (m), so that what fills it ends as matter does and not along a line
  [whole=D]  for a weapon covered from head to foot (`whole` in its `[weapons.<name>] glow`): LOW is all of it. G is then
no distance in metres but how thin the infusion has become: true close to the seat, 1 at D (m) from it. The cracks run
along the shaft there, as wood splits, and grooves are carved less the thinner it is.
Bakes on the graphics card with KIT_CYCLES_DEVICE=CUDA, else on the processor.
"""
import os
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import noise
from mathutils.kdtree import KDTree

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/finished_kit'))
from cycles_gpu import use_gpu  # noqa: E402

options = dict(part.split('=') for part in sys.argv if part.startswith(('jag=', 'whole=')))
WHOLE, STRAY = float(options.get('whole', 0)), float(options.get('jag', 0))
work, high_name, low_name, name, radius, *seat = sys.argv[sys.argv.index('--') + 1:]
radius = None if radius == '--seat' else float(radius)
SIZE = 1024
CAVITY = 0.016       # how near a wall must be for a place to count as carved (m)
FIELDS = 13.0        # crack fields to the metre
JAG = 0.042          # how far a crack strays (m)
FAR, NEAR = 0.25, 0.012

bpy.ops.wm.open_mainfile(filepath=work)
scene = bpy.context.scene
highs, lows = [[bpy.data.objects[n] for n in names.split('+')] for names in (high_name, low_name)]
if len(lows) > 1:
    # The parts of one weapon share one sheet.
    bpy.ops.object.select_all(action='DESELECT')
    for o in lows:
        o.hide_set(False); o.select_set(True)
    bpy.context.view_layer.objects.active = lows[0]
    bpy.ops.object.join()
low = lows[0]
if os.environ.get('KIT_CYCLES_DEVICE') == 'CUDA':
    use_gpu(scene, 48)
else:
    scene.render.engine = 'CYCLES'; scene.cycles.device = 'CPU'; scene.cycles.samples = 48
for o in scene.objects:
    o.hide_render = o not in (*highs, low)
image = bpy.data.images.new('map', SIZE, SIZE, float_buffer=True)
image.colorspace_settings.name = 'Non-Color'
nodes = low.active_material.node_tree.nodes
target = nodes.new('ShaderNodeTexImage'); target.image = image; nodes.active = target
tree = highs[0].active_material.node_tree
emission = tree.nodes.new('ShaderNodeEmission')
tree.links.new(emission.outputs[0], next(n for n in tree.nodes if n.type == 'OUTPUT_MATERIAL').inputs[0])
settings = scene.render.bake
settings.use_selected_to_active = True; settings.cage_extrusion = 0.010; settings.max_ray_distance = 0.020
settings.margin = 0


def bake(socket):
    tree.links.new(socket, emission.inputs[0])
    bpy.ops.object.select_all(action='DESELECT')
    for high in highs:
        high.select_set(True)
    low.select_set(True); bpy.context.view_layer.objects.active = low
    bpy.ops.object.bake(type='EMIT')
    a = np.empty(SIZE * SIZE * 4, np.float32); image.pixels.foreach_get(a)
    return a.reshape(SIZE, SIZE, 4)[..., :3].copy()


hidden = tree.nodes.new('ShaderNodeAmbientOcclusion'); hidden.samples = 16; hidden.only_local = True
hidden.inputs['Distance'].default_value = CAVITY
open_sky = bake(hidden.outputs['Color'])[..., 0]
scene.cycles.samples = 1
at = bake(tree.nodes.new('ShaderNodeNewGeometry').outputs['Position'])
inside = np.abs(at).sum(-1) > 0.02


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def emblem_of():
    # The emblem: the carving in the middle of the broad sides (Blender: x through the part, z up the haft).
    half = np.abs(at[inside][:, 0]).max()
    broad = inside & (np.abs(at[..., 0]) > half * 0.62) & (np.abs(at[..., 1]) < radius * 1.3)
    cut = broad & (open_sky < 0.6)
    middle = np.median(at[cut][:, 1:], axis=0)
    for _ in range(9):
        near = cut & (np.hypot(at[..., 1] - middle[0], at[..., 2] - middle[1]) < radius * 1.1)
        middle = np.array([(np.percentile(at[near][:, k], 2) + np.percentile(at[near][:, k], 98)) / 2 for k in (1, 2)])
    out = np.hypot(at[..., 1] - middle[0], at[..., 2] - middle[1])
    emblem = smooth(0.93, 0.45, open_sky) * broad * smooth(radius * 1.2, radius * 1.09, out)
    groove = smooth(0.8, 0.2, open_sky) * inside * (out > radius * 1.18) * 0.45
    return emblem, groove, middle


def seat_of():
    # The socket's X, Y, Z from Blender's; soft for 4 mm at its limits.
    here = [at[..., 0], at[..., 2], -at[..., 1]]
    within, floor = inside.astype(float), 0.0
    if STRAY:
        stray = np.zeros((SIZE, SIZE, 3))
        for y, x in np.argwhere(inside):
            stray[y, x] = noise.turbulence_vector(at[y, x] * 22.0, 4, False)
        here = [v + stray[..., k] * STRAY for k, v in enumerate(here)]
    for part in seat:
        if part.split('=')[0] in options:
            continue
        key, values = part.split('=')
        if key == 'about':
            axis, a, b, r = values.split(',')
            p, q = [here[k] for k in range(3) if 'xyz'[k] != axis]
            within = within * smooth(float(r) + 0.002, float(r) - 0.002, np.hypot(p - float(a), q - float(b)))
        elif key == 'floor':
            floor = float(values)
        else:
            lo, hi = map(float, values.split(','))
            v = here['xyz'.index(key)]
            within = within * smooth(lo - 0.002, lo + 0.002, v) * smooth(hi + 0.002, hi - 0.002, v)
    emblem = np.maximum(smooth(0.93, 0.45, open_sky), floor) * within
    groove = smooth(0.8, 0.2, open_sky) * inside * (1 - within) * 0.45
    return emblem, groove, at[within > 0.5].mean(0)


emblem, groove, middle = seat_of() if radius is None else emblem_of()

seeds = at[emblem > 0.5]
print(f'emblem at {middle.round(4)}, {len(seeds)} texels')


def tree_of(points):
    kd = KDTree(len(points))
    for i, p in enumerate(points):
        kd.insert(p, i)
    kd.balance()
    return kd


def warped(p):
    """Below the head the fields lie long and slim down the shaft."""
    if not WHOLE:
        return p
    p = np.asarray(p, float)
    down = np.clip(SHAFT - p[..., 2], 0, None)
    slim = 1 + 1.2 * smooth(0, 0.20, down)
    return np.stack([p[..., 0] * slim, p[..., 1] * slim, p[..., 2] + 0.62 * down], -1)


SHAFT = at[emblem > 0.5][:, 2].min() - 0.02
places = np.argwhere(inside)
emblem_tree = tree_of(seeds[:: max(1, len(seeds) // 20000)])
spread = warped(at[inside])
low_at, high_at = spread.min(0) - 0.15, spread.max(0) + 0.15
random = np.random.default_rng(7)
count = int(np.prod((high_at - low_at) * FIELDS))
fields = random.uniform(low_at, high_at, (count, 3))
field_tree = tree_of(fields)
reach = np.ones((SIZE, SIZE), np.float32); crack = np.ones((SIZE, SIZE), np.float32)
field = np.full((SIZE, SIZE), -1)
for y, x in places:
    p = at[y, x]
    reach[y, x] = min(emblem_tree.find(p)[2] / (WHOLE or FAR), 1)
    strayed = np.array(noise.turbulence_vector(p * FIELDS * 1.6, 4, False)) * JAG * 0.5
    field[y, x] = field_tree.find(warped(p) + strayed)[1]
if WHOLE:
    # As far as it is for the first centimetre, then slowly, the whole way down.
    far = reach * WHOLE
    thin = 0.012 * (1 - np.exp(-far / 0.012)) + (FAR - 0.012) * reach ** 1.7
    reach = np.where(inside, np.clip(thin / FAR, 0, 1), 1).astype(np.float32)
    groove = groove * smooth(0.75, 0.15, reach)
if WHOLE:
    # A scrap of one field inside another made a small ring of its own: each place goes with most of those round it.
    some = places[random.permutation(len(places))[: len(places) // 5]]
    near = tree_of([at[y, x] for y, x in some])
    of = [int(field[y, x]) for y, x in some]
    settled = field.copy()
    for y, x in places:
        round_it = [of[i] for _, i, _ in near.find_n(at[y, x], 44)]
        settled[y, x] = max(set(round_it), key=round_it.count)
    field = settled
# A crack is where two fields meet, and every place knows how far it truly is from one: so all are as thin.
lines = []
for axis in (0, 1):
    a, b = [np.take(v, range(SIZE - 1), axis) for v in (field, at)], [np.take(v, range(1, SIZE), axis) for v in (field, at)]
    meet = (a[0] >= 0) & (b[0] >= 0) & (a[0] != b[0]) & (np.linalg.norm(a[1] - b[1], axis=-1) < 0.004)
    lines.append((a[1][meet] + b[1][meet]) / 2)
line_tree = tree_of(np.concatenate(lines))
for y, x in places:
    crack[y, x] = min(line_tree.find(at[y, x])[2] / NEAR, 1)

made = np.stack([np.maximum(emblem, groove), reach, crack], -1)
# Past the islands' edges, so that no smaller picture bleeds.
filled = inside.copy()
for _ in range(10):
    for step, axis in ((1, 0), (-1, 0), (1, 1), (-1, 1)):
        moved, came = np.roll(filled, step, axis), np.roll(made, step, axis)
        new = moved & ~filled
        made[new] = came[new]; filled |= new
picture = bpy.data.images.new(f'carved-{name}', SIZE, SIZE); picture.colorspace_settings.name = 'Non-Color'
picture.pixels.foreach_set(np.concatenate([made, np.ones((SIZE, SIZE, 1))], -1).astype(np.float32).ravel())
picture.filepath_raw = str(ROOT / f'assets/textures/infusions/carved-{name}.png'); picture.file_format = 'PNG'; picture.save()
print('wrote', picture.filepath_raw)
