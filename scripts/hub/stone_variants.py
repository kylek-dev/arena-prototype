"""Render every procedural-building palette on a sample wall (Blender, headless).

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/stone_variants.py [-- PALETTE ...]

For choosing a building's colours before building it: each palette in
`build_procedural_building.PALETTES` dresses the same small wall section
(plinth, quoins, a traceried window, string course, cornice, buttress and a
slate roof) and is rendered into `assets/hub/source/qa/palette-<name>.png`
(gitignored). Combine them into one sheet with any image tool.
"""

import importlib.util
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("procedural", HERE / "build_procedural_building.py")
pb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pb)


def sample_wall():
    """A 7 m bay of wall, 7 m high, with a window, a buttress and a roof."""
    b = pb.Builder()
    cut = pb.Builder(500000)
    half, depth, eaves = 3.5, 2.0, 7.8
    front = pb.Facade((0, -depth, 0), pb.X, -pb.Y)
    path = [(-half, -depth), (half, -depth), (half, depth), (-half, depth)]
    b.ring(path, [(-0.05, -0.1), (0.16, -0.1), (0.16, 0.72), (0.0, 0.9), (-0.05, 0.9)], pb.DRESSED)
    b.ring(path, [(-0.05, 4.3), (0.06, 4.3), (0.2, 4.42), (0.2, 4.52), (0.14, 4.6), (-0.05, 4.6)], pb.DRESSED)
    b.ring(path, [(-0.05, eaves - 0.3), (0.1, eaves - 0.3), (0.13, eaves - 0.24), (0.3, eaves - 0.1),
                  (0.3, eaves + 0.02), (-0.05, eaves + 0.02)], pb.DRESSED)
    for sx in (-1, 1):
        pb.quoins(b, (sx * half, -depth), (0, -1), (sx, 0), 0.86, eaves - 0.3)
    pb.window(front, b, cut, -0.9, 1.1, 1.5, 2.9, 1.1)
    pb.window(front, b, cut, -0.9, 1.2, 4.95, 5.8, 1.3, mullion=True)
    pb.buttress(front, b, 1.6, stages=((0.7, 2.6), (0.45, None)), top_z=eaves + 0.02)
    roof = [(-depth - 0.5, eaves - 0.15), (-depth - 0.5, eaves + 0.1), (0, eaves + 0.1 + depth + 0.5), (0, eaves - 0.15)]
    b.solid([Vector((-half - 0.2, y, z)) for y, z in roof], pb.X * (2 * half + 0.4), pb.SLATE, bevel=0)
    walls = pb.Builder(200000)
    walls.box((-half, -depth, -0.1), (half, depth, eaves), pb.WALL, bevel=0)
    return b, [(walls, cut)], depth


def render(obj, path):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x, scene.render.resolution_y = 700, 700
    world = bpy.data.worlds.new("w")
    scene.world = world
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs[0].default_value = (0.55, 0.62, 0.72, 1)
    background.inputs[1].default_value = 0.6
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4.0
    sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
    scene.collection.objects.link(sun)
    camera = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.location = (-5.5, -15.0, 4.0)
    camera.data.lens = 42
    camera.rotation_euler = (Vector((0, 0, 4.2)) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    pb.QA.mkdir(parents=True, exist_ok=True)
    for name in argv or list(pb.PALETTES):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rows = pb.material_rows({})
        materials = pb.make_materials(f"palette-{name}", pb.PALETTES[name], rows)
        trims, solids, _ = sample_wall()
        obj = pb.assemble(f"palette-{name}", materials, trims, solids)
        pb.map_surfaces(obj, rows)
        # The vertex shades are for the game; Blender's preview ignores them.
        render(obj, pb.QA / f"palette-{name}.png")
        print("PALETTE", name)


if __name__ == "__main__":
    main()
