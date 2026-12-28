"""Brings one generated model down to the game's size, for comparison: a reduced mesh with the generator's own colour,
roughness and metal, and its dense surface baked into the normal and occlusion maps, all at `--size`.

blender -b --factory-startup -P meshy_low.py -- MODEL.glb OUT_DIR --tris N [--size 2048]

Writes OUT_DIR/low.npz (the model turned Z up) and OUT_DIR/maps.npz (color, normal, orm); `meshy_place.py` makes PNGs."""
import argparse
import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gearlib import use_gpu

ap = argparse.ArgumentParser()
ap.add_argument("model"); ap.add_argument("out")
ap.add_argument("--tris", type=int, required=True)
ap.add_argument("--size", type=int, default=2048)
a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
os.makedirs(a.out, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a.model)
dense = next(o for o in bpy.data.objects if o.type == "MESH")
bpy.context.view_layer.objects.active = dense
bpy.ops.object.select_all(action="DESELECT")
dense.select_set(True)
bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
tris = lambda o: sum(len(p.vertices) - 2 for p in o.data.polygons)
print("dense", tris(dense), "size", list(dense.dimensions))
low = dense.copy()
low.data = dense.data.copy()
bpy.context.scene.collection.objects.link(low)
bpy.ops.object.select_all(action="DESELECT")
low.select_set(True)
bpy.context.view_layer.objects.active = low
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.remove_doubles(threshold=1e-5)
bpy.ops.object.mode_set(mode="OBJECT")
m = low.modifiers.new("d", "DECIMATE")
m.ratio, m.use_collapse_triangulate, m.delimit = a.tris / tris(low), True, {"UV"}
bpy.ops.object.modifier_apply(modifier="d")
low.data.shade_smooth()
print("low", tris(low))
sc = bpy.context.scene
sc.render.engine = "CYCLES"
use_gpu(sc)
sc.cycles.use_denoising = False
sc.world = bpy.data.worlds.new("w")
src = dense.data.materials[0]
images = {}
for n in src.node_tree.nodes:
    if n.type == "TEX_IMAGE" and n.image:
        to = {l.to_node.type for l in n.outputs[0].links}
        kind = "normal" if "NORMAL_MAP" in to else "orm" if any("SEPARATE" in t or "SEPRGB" in t for t in to) else "color"
        images[kind] = n.image
        print(kind, n.image.name, tuple(n.image.size))
t = bpy.data.materials.new("t")
t.use_nodes = True
node = t.node_tree.nodes.new("ShaderNodeTexImage")
t.node_tree.nodes.active = node
low.data.materials.clear()
low.data.materials.append(t)
b = sc.render.bake
b.use_selected_to_active, b.margin = True, 12
b.cage_extrusion = max(dense.dimensions) * .012
b.max_ray_distance = b.cage_extrusion * 2.2
dense.select_set(True)


def bake(kind, samples):
    im = bpy.data.images.new("b", a.size, a.size, float_buffer=True)
    im.colorspace_settings.name = "Non-Color"
    node.image = im
    sc.cycles.samples = samples
    bpy.ops.object.bake(type=kind, normal_space="TANGENT")
    x = np.empty(a.size * a.size * 4, np.float32)
    im.pixels.foreach_get(x)
    return x.reshape(a.size, a.size, 4)[::-1, :, :3]


def shrunk(im):
    w, h = im.size
    x = np.empty(w * h * 4, np.float32)
    im.pixels.foreach_get(x)
    k = w // a.size
    return x.reshape(h, w, 4)[::-1, :, :3].reshape(a.size, k, a.size, k, 3).mean((1, 3))


out = {"normal": bake("NORMAL", 4), "color": shrunk(images["color"])}
orm = shrunk(images["orm"]) if "orm" in images else np.tile(np.array([1, .6, 0], np.float32), (a.size, a.size, 1))
orm[..., 0] = bake("AO", 48)[..., 0]
out["orm"] = orm
np.savez(os.path.join(a.out, "maps.npz"), **out)
me = low.data
v = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", v)
f = np.array([list(p.vertices) for p in me.polygons])
uv = np.empty(len(me.loops) * 2); me.uv_layers.active.data.foreach_get("uv", uv)
np.savez(os.path.join(a.out, "low.npz"), v=v.reshape(-1, 3), f=f, st=uv.reshape(-1, 3, 2), mat=np.zeros(len(f), int))
