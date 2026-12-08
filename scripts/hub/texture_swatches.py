"""Render every building texture set on a lit panel (Blender, headless).

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/texture_swatches.py [-- NAME ...]

For approving the sets `convert_building_textures.py` makes: each set in
`assets/hub/textures/buildings/sets.json` covers a panel two repeats wide
and high, with its normal map (and glow), under a low sun from the upper
left so the relief shows. Writes `assets/hub/source/qa/swatch-<name>.png`
(gitignored).
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
SETS = ROOT / "assets/hub/textures/buildings"
QA = ROOT / "assets/hub/source/qa"


def material(name, entry):
    m = bpy.data.materials.new(name)
    if m.node_tree is None:
        m.use_nodes = True
    tree = m.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    colour = tree.nodes.new("ShaderNodeTexImage")
    colour.image = bpy.data.images.load(str(SETS / entry["colour"]))
    tree.links.new(colour.outputs["Color"], bsdf.inputs["Base Color"])
    normal = tree.nodes.new("ShaderNodeTexImage")
    normal.image = bpy.data.images.load(str(SETS / entry["normal"]))
    normal.image.colorspace_settings.name = "Non-Color"
    mapper = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(normal.outputs["Color"], mapper.inputs["Color"])
    tree.links.new(mapper.outputs["Normal"], bsdf.inputs["Normal"])
    if "glow" in entry:
        glow = tree.nodes.new("ShaderNodeTexImage")
        glow.image = bpy.data.images.load(str(SETS / entry["glow"]))
        tree.links.new(glow.outputs["Color"], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = 3.0
    bsdf.inputs["Roughness"].default_value = entry["roughness"]
    bsdf.inputs["Metallic"].default_value = entry["metallic"]
    return m


def panel(entry, mat):
    mx, my = entry["metres"]
    w, h = 2 * mx, 2 * my
    mesh = bpy.data.meshes.new("panel")
    # Upright, facing -Y; UVs in repeats.
    mesh.from_pydata([(-w / 2, 0, 0), (w / 2, 0, 0), (w / 2, 0, h), (-w / 2, 0, h)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new(name="UVMap")
    for loop, (u, v) in zip(uv.data, [(0, 0), (2, 0), (2, 2), (0, 2)]):
        loop.uv = (u, v)
    mesh.materials.append(mat)
    obj = bpy.data.objects.new("panel", mesh)
    bpy.context.scene.collection.objects.link(obj)
    return w, h


def render(name, entry):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = scene.render.resolution_y = 512
    scene.view_settings.view_transform = "AgX"
    world = bpy.data.worlds.new("w")
    scene.world = world
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs[0].default_value = (0.55, 0.62, 0.72, 1)
    background.inputs[1].default_value = 0.5
    w, h = panel(entry, material(name, entry))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4.0
    # From the upper left and in front, fairly low, so relief casts.
    sun.rotation_euler = (math.radians(65), 0, math.radians(-40))
    scene.collection.objects.link(sun)
    camera = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = max(w, h) * 1.02
    camera.location = (0, -10, h / 2)
    camera.rotation_euler = (Vector((0, 0, h / 2)) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.filepath = str(QA / f"swatch-{name}.png")
    bpy.ops.render.render(write_still=True)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    catalogue = json.loads((SETS / "sets.json").read_text())
    QA.mkdir(parents=True, exist_ok=True)
    # The decal sheet isn't a tiling set: its pieces are checked over grey by the converter's --sheet.
    for name in argv or [n for n, entry in catalogue.items() if entry["kind"] != "decals"]:
        render(name, catalogue[name])
        print("SWATCH", name)


if __name__ == "__main__":
    main()
