"""Item pictures of a set's pieces for the interface, rendered on the processor from the pieces the game wears.

blender -b --factory-startup -P scripts/gear/icons.py -- SET OUT_DIR [SLOT...]
Writes OUT_DIR/SET-SLOT.png, square and see-through; scripts/gear/pack_icons.py makes the game's files of them."""
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector

SET, OUT, *ONLY = sys.argv[sys.argv.index("--") + 1:]
HERE = os.path.dirname(os.path.abspath(__file__))
PIECES = os.path.join(HERE, "../../assets/gear", SET, "meshy-human-female")
# Turn of the camera (degrees from the front, + to her left), its height, and which side of a pair is shown:
# apart, two bracers would be two specks.
VIEW = {"head": (28, 8, 0), "shoulders": (30, 14, 1), "chest": (18, 6, 0), "shirt": (18, 6, 0), "wrists": (50, 6, 1),
        "hands": (50, 6, 1), "waist": (20, 14, 0), "legs": (16, 4, 0), "feet": (38, 16, 0)}
if SET == "sunwarden":
    VIEW["shoulders"] = (-30, 14, -1)   # the steel one; the other is plain leather
SIZE = 512


def lamp(kind, turn, height, energy, color, size=2.0):
    light = bpy.data.lights.new(kind, "AREA")
    light.energy, light.color, light.size = energy, color, size
    ob = bpy.data.objects.new(kind, light)
    bpy.context.scene.collection.objects.link(ob)
    a = math.radians(turn)
    ob.location = Vector((math.sin(a), -math.cos(a), math.tan(math.radians(height)))) * 3
    ob.rotation_euler = (-ob.location).to_track_quat("-Z", "Y").to_euler()


for slot, (turn, height, side) in VIEW.items():
    if ONLY and slot not in ONLY:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=os.path.join(PIECES, slot + ".glb"))
    points = []
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for ob in [o for o in scene.objects if o.type == "MESH"]:
        # The importer's own ball for the bones, what shows only beside another piece, and a guard's straps.
        if ob.name.startswith("Icosphere") or " when:" in ob.name or (slot == "shoulders" and " unless:" in ob.name):
            ob.hide_render = True
            continue
        if slot == "head" and SET == "sunwarden":
            # A coif is closed behind the face, by a fan the head hides: without a head the picture would show it.
            shell = bmesh.new()
            shell.from_mesh(ob.data)
            bmesh.ops.remove_doubles(shell, verts=shell.verts, dist=1e-5)
            bmesh.ops.delete(shell, geom=[v for v in shell.verts if len(v.link_edges) > 24], context="VERTS")
            shell.to_mesh(ob.data)
            depsgraph = bpy.context.evaluated_depsgraph_get()
            shell.free()
        if side:
            half = bmesh.new()
            half.from_mesh(ob.data)
            away = [v for v in half.verts if (ob.matrix_world @ v.co).x * side < 0.02]
            bmesh.ops.delete(half, geom=away, context="VERTS")
            half.to_mesh(ob.data)
            depsgraph = bpy.context.evaluated_depsgraph_get()
        mesh = ob.evaluated_get(depsgraph).to_mesh()
        co = np.empty(len(mesh.vertices) * 3)
        mesh.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) @ np.array(ob.matrix_world.to_3x3()).T + np.array(ob.matrix_world.translation)
        points.append(co)
    points = np.concatenate(points)
    center = Vector((points.max(0) + points.min(0)) / 2)
    root = bpy.data.objects.new("root", None)
    scene.collection.objects.link(root)
    for ob in list(scene.objects):
        if ob.parent is None and ob is not root:
            ob.parent = root
    root.location = -center
    a, h = math.radians(turn), math.radians(height)
    away = Vector((math.sin(a) * math.cos(h), -math.cos(a) * math.cos(h), math.sin(h)))
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.location = away * 5
    turned = away.to_track_quat("Z", "Y")
    cam.rotation_euler = turned.to_euler()
    flat = (points - np.array(center)) @ np.array(turned.to_matrix())
    low, high = flat.min(0), flat.max(0)
    cam.location += turned @ Vector(((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, 0))
    cam.data.ortho_scale = max(high[0] - low[0], high[1] - low[1]) * 1.08
    lamp("key", turn - 40, 45, 260, (1.0, 0.95, 0.88))
    lamp("fill", turn + 55, 10, 90, (0.75, 0.85, 1.0))
    lamp("rim", turn + 160, 40, 320, (0.85, 0.92, 1.0))
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    next(n for n in world.node_tree.nodes if n.type == "BACKGROUND").inputs[0].default_value = (0.5, 0.52, 0.58, 1)
    scene.world = world
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.view_settings.view_transform = "Standard"
    scene.render.filepath = os.path.join(OUT, f"{SET}-{slot}.png")
    bpy.ops.render.render(write_still=True)
