"""Render the broken rock on Cinder Fissure's edges (ADR 0200) in Blender.

    blender -b --factory-startup -P scripts/vfx/cinder_rocks.py -- OUT.png PAINTING.png [SEED]

A row of angular lumps, each the hull of a few random points, roughened, standing
out of a straight line; what is at one end comes again at the other, so the row
goes round. The rock's skin is a slab of the blade's own
painting. Lit from outside, and red from the line they stand on. Seen
straight on, 4 wide and 0.34 high, on nothing. Then
scripts/vfx/pack_fire_fringe.py cinder packs it.
"""
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

args = sys.argv[sys.argv.index("--") + 1 :]
rng = random.Random(int(args[2]) if len(args) > 2 else 4)
LONG, TALL = 4.0, 0.34
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

stone = bpy.data.materials.new("basalt")
stone.use_nodes = True
nodes, links = stone.node_tree.nodes, stone.node_tree.links
skin = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
skin.inputs["Roughness"].default_value = 0.75
where = nodes.new("ShaderNodeTexCoord")
# One slab of the painting, laid on from three sides.
whole = bpy.data.images.load(args[1])
W, H = whole.size
x0, x1, y0, y1 = (round(k) for k in (0.18 * W, 0.42 * W, 0.6 * H, 0.81 * H))

pixels = np.array(whole.pixels[:], np.float32).reshape(H, W, whole.channels)[y0:y1, x0:x1, :4]
slab = bpy.data.images.new("slab", x1 - x0, y1 - y0)
slab.pixels = pixels.ravel()
paint = nodes.new("ShaderNodeTexImage")
paint.image, paint.projection, paint.projection_blend, paint.extension = slab, "BOX", 0.2, "MIRROR"
size = nodes.new("ShaderNodeMapping")
size.inputs["Scale"].default_value = (4.2, 4.2, 4.2)
dark = nodes.new("ShaderNodeGamma")
dark.inputs["Gamma"].default_value = 1.25
bump = nodes.new("ShaderNodeBump")
bump.inputs["Strength"].default_value = 1.0
bump.inputs["Distance"].default_value = 0.03
links.new(where.outputs["Object"], size.inputs["Vector"])
links.new(size.outputs[0], paint.inputs["Vector"])
links.new(paint.outputs[0], dark.inputs["Color"])
links.new(dark.outputs[0], skin.inputs["Base Color"])
links.new(paint.outputs[0], bump.inputs["Height"])
links.new(bump.outputs[0], skin.inputs["Normal"])


def rock(x, y, z, wide, high, seed):
    mesh = bmesh.new()
    for _ in range(13):
        p = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1)))
        p *= 1 / max(p.length, 0.75)
        mesh.verts.new((p.x * wide, p.y * 0.1, p.z * high))
    bmesh.ops.convex_hull(mesh, input=mesh.verts)
    bmesh.ops.delete(mesh, geom=[v for v in mesh.verts if not v.link_faces], context="VERTS")
    bmesh.ops.bevel(mesh, geom=mesh.edges[:], offset=0.006, segments=1, affect="EDGES")
    bmesh.ops.triangulate(mesh, faces=mesh.faces[:])
    bmesh.ops.subdivide_edges(mesh, edges=mesh.edges[:], cuts=5, use_grid_fill=True)
    for v in mesh.verts:
        n = noise.multi_fractal(v.co * 16 + Vector((seed, 0, 0)), 0.8, 2.1, 4)
        v.co += v.co.normalized() * max(-0.8, min(n - 0.9, 0.8)) * 0.01
    mesh.transform(Matrix.Rotation(rng.uniform(-0.35, 0.35), 4, "Y"))
    data = bpy.data.meshes.new("rock")
    mesh.to_mesh(data)
    data.materials.append(stone)
    for turn in (-LONG, 0, LONG):
        if -0.4 < x + turn < LONG + 0.4:
            body = bpy.data.objects.new("rock", data)
            body.location = (x + turn, y, z)
            scene.collection.objects.link(body)


def row(count, y, wide, high, seed):
    for k in range(count):
        w, h = rng.uniform(*wide), rng.uniform(*high)
        rock((k + rng.uniform(0.15, 0.85)) * LONG / count, y, rng.uniform(-0.35, 0.05) * h, w, h, seed + k)


row(15, 0.0, (0.1, 0.24), (0.12, 0.3), 100)
row(22, -0.1, (0.05, 0.14), (0.06, 0.17), 200)
row(40, -0.17, (0.02, 0.06), (0.03, 0.08), 300)


def lamp(kind, energy, color, at, size, turn):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = energy, color
    if kind == "AREA":
        data.shape, data.size, data.size_y = "RECTANGLE", *size
    one = bpy.data.objects.new(kind, data)
    one.location, one.rotation_euler = at, turn
    scene.collection.objects.link(one)


lamp("SUN", 5.0, (1, 1, 1), (0, 0, 0), None, (0.75, 0.75, 0.0))
lamp("AREA", 9, (1, 0.17, 0.025), (LONG / 2, -0.3, -0.12), (LONG * 1.6, 0.05), (2.35, 0, 0))
world = bpy.data.worlds.new("w")
scene.world = world
world.use_nodes = True
next(n for n in world.node_tree.nodes if n.type == "BACKGROUND").inputs[0].default_value = (0.13, 0.13, 0.15, 1)
eye = bpy.data.cameras.new("eye")
eye.type, eye.ortho_scale = "ORTHO", LONG
view = bpy.data.objects.new("eye", eye)
view.location, view.rotation_euler = (LONG / 2, -5, TALL / 2), (1.570796, 0, 0)
scene.collection.objects.link(view)
scene.camera = view
scene.render.engine = "CYCLES"
scene.cycles.samples = 96
scene.cycles.use_denoising = False
scene.render.film_transparent = True
scene.view_settings.view_transform = "Standard"
scene.render.resolution_x, scene.render.resolution_y = 3072, round(3072 * TALL / LONG)
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.render.filepath = args[0]
bpy.ops.render.render(write_still=True)
