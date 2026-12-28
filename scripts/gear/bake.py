"""Carries the dense meshes' surface onto the game mesh's texture sheet, on the processor.

blender -b --factory-startup -P bake.py -- WORK_DIR [--size N] [--ao-samples 96]

Reads low.npz and dense_<group>.npz (`build.py` of a piece); each group is baked against its own dense twin alone, so
no part prints on its neighbour, and occlusion sees them all but those that move away (`ao_from`). Writes float16 arrays into WORK_DIR/baked.npz:
normal (tangent space), world (dense normal), position, ao, attr (as the dense files name them), mat, cover."""
import argparse
import os
import sys
import time

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gearlib import use_gpu

ap = argparse.ArgumentParser()
ap.add_argument("work")
ap.add_argument("--size", type=int, default=0)
ap.add_argument("--ao-samples", type=int, default=96)
a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
low = np.load(os.path.join(a.work, "low.npz"))
size = a.size or int(low["size"])
REACH = {"backing": .0045, "dome": .0034, **{f"plate_{i}": .0030 for i in (1, 2, 3)},
         **{f"{p}_rim": .0038 for p in ("dome", "plate_1", "plate_2", "plate_3")}, "stitches": .0012, "staples": .0012, "rivets": .0014, "pin": .0010, "buckle": .0014}
if "reach" in low:                                 # forge.py says it itself
    REACH = {str(g): float(x) for g, x in zip(low["groups"], low["reach"])}

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = "CYCLES"
use_gpu(sc)
sc.cycles.use_denoising = False
sc.world = bpy.data.worlds.new("w")
sc.world.light_settings.distance = .06            # how far away a neighbour still shades


def obj(name, v, f, st=None):
    me = bpy.data.meshes.new(name)
    f = np.asarray(f)
    if f.shape[1] == 4:
        n = np.where(f[:, 2] == f[:, 3], 3, 4)
        keep = ~(np.repeat(n == 3, 4) & (np.tile(np.arange(4), len(f)) == 3))
    else:
        n, keep = np.full(len(f), 3), np.ones(f.size, bool)
    loops = f.ravel()[keep]
    me.vertices.add(len(v)); me.vertices.foreach_set("co", np.asarray(v, np.float32).ravel())
    me.loops.add(len(loops)); me.loops.foreach_set("vertex_index", loops.astype(np.int32))
    me.polygons.add(len(n)); me.polygons.foreach_set("loop_start", np.r_[0, np.cumsum(n)[:-1]].astype(np.int32))
    if st is not None:
        me.uv_layers.new(name="UVMap").data.foreach_set("uv", st.reshape(-1, 2)[keep].astype(np.float32).ravel())
    me.update(calc_edges=True)
    me.shade_smooth()
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    return o


def emission(name, build):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out, em = nt.nodes.new("ShaderNodeOutputMaterial"), nt.nodes.new("ShaderNodeEmission")
    nt.links.new(em.outputs[0], out.inputs[0])
    nt.links.new(build(nt), em.inputs[0])
    return m


def attribute(nt, name):
    n = nt.nodes.new("ShaderNodeAttribute")
    n.attribute_name = name
    return n.outputs["Color"]


def shifted(nt, socket):
    """Emission shows nothing below zero: halve and lift."""
    n = nt.nodes.new("ShaderNodeVectorMath")
    n.operation = "MULTIPLY_ADD"
    n.inputs[1].default_value = (.25,) * 3
    n.inputs[2].default_value = (.5,) * 3
    nt.links.new(socket, n.inputs[0])
    return n.outputs[0]


groups = [str(g) for g in low["groups"]]
dense, keys = {}, None
for g in groups:
    d = np.load(os.path.join(a.work, f"dense_{g}.npz"))
    o = obj("dense_" + g, d["v"], d["f"])
    keys = [str(k) for k in d["keys"]]
    x = np.c_[d["attr"], np.zeros((len(d["v"]), 8 - d["attr"].shape[1]), np.float32), d["mat"] / 8.0].astype(np.float32)
    for i in range(3):
        at = o.data.attributes.new(f"a{i}", "FLOAT_COLOR", "POINT")
        at.data.foreach_set("color", np.c_[x[:, 3 * i:3 * i + 3], np.ones(len(x))].astype(np.float32).ravel())
    dense[g] = o
geo = lambda out: (lambda nt: shifted(nt, nt.nodes.new("ShaderNodeNewGeometry").outputs[out]))
PASSES = {"position": emission("position", geo("Position")), "world": emission("world", geo("Normal")),
          **{f"a{i}": emission(f"a{i}", lambda nt, i=i: attribute(nt, f"a{i}")) for i in range(3)}}
for o in dense.values():
    o.data.materials.append(PASSES["position"])
lows = {}
bm = bpy.data.materials.new("target")
bm.use_nodes = True
node = bm.node_tree.nodes.new("ShaderNodeTexImage")
bm.node_tree.nodes.active = node
for i, g in enumerate(groups):
    s = low["group"] == i
    # the game mesh is smooth all over, each part by itself: its normals come from the whole mesh's corners
    lows[g] = obj("low_" + g, low["v"], low["f"][s], low["st"][s])
    lows[g].data.materials.append(bm)

# the normals the maps are made for, which the game's file must carry (one a corner, the file's own order)
whole = obj("whole", low["v"], low["f"])
vn = np.zeros((len(low["v"]), 3), np.float32)
whole.data.vertex_normals.foreach_get("vector", (flat := np.empty(vn.size, np.float32)))
np.save(os.path.join(a.work, "normals.npy"), flat.reshape(-1, 3))
bpy.data.objects.remove(whole)

b = sc.render.bake
b.use_selected_to_active, b.margin, b.use_clear = True, 0, False


def bake(kind, res, samples, everything=False, blank=(0, 0, 0, 0)):
    im = bpy.data.images.new("t", res, res, alpha=True, float_buffer=True)
    im.colorspace_settings.name = "Non-Color"
    im.pixels.foreach_set(np.tile(np.array(blank, np.float32), res * res))
    node.image = im
    sc.cycles.samples = samples
    for g in groups:
        for q, o in dense.items():
            o.hide_render = not (q == g or everything and ("ao_from" not in low or bool(low["ao_from"][groups.index(g), groups.index(q)])))
        for q, o in lows.items():
            o.hide_render = q != g
        bpy.ops.object.select_all(action="DESELECT")
        dense[g].select_set(True)
        lows[g].select_set(True)
        bpy.context.view_layer.objects.active = lows[g]
        b.cage_extrusion = REACH.get(g, .0022)
        b.max_ray_distance = 2.4 * REACH.get(g, .0022)
        bpy.ops.object.bake(type=kind, normal_space="TANGENT") if kind == "NORMAL" else bpy.ops.object.bake(type=kind)
    p = np.empty(res * res * 4, np.float32)
    im.pixels.foreach_get(p)
    bpy.data.images.remove(im)
    return p.reshape(res, res, 4)[::-1]               # row 0 at the top, as image files


t0 = time.time()
out = {}
n = bake("NORMAL", size, 1)
out["normal"] = (n[..., :3] * 2 - 1).astype(np.float16)
out["cover"] = n[..., 3] > .5
print("normal", round(time.time() - t0), "s; covered", round(float(out["cover"].mean()), 3), flush=True)
attrs = []
for name, m in PASSES.items():
    for o in dense.values():
        o.data.materials[0] = m
    x = bake("EMIT", size, 1)[..., :3]
    if name in ("position", "world"):
        out[name] = ((x - .5) * 4).astype(np.float32 if name == "position" else np.float16)
    else:
        attrs.append(x.astype(np.float16))
    print(name, round(time.time() - t0), "s", flush=True)
attrs = np.concatenate(attrs, -1)
out["attr"], out["mat"] = attrs[..., :len(keys)], np.round(attrs[..., 8] * 8).astype(np.uint8)
x = bake("AO", size // 2, a.ao_samples, everything=True, blank=(1, 1, 1, 0))
out["ao"] = x[..., 0].astype(np.float16)
out["ao_cover"] = x[..., 3] > .5
# where no ray met the dense surface there is nothing to paint: the texels beside it are used
missed = out["cover"] & (out["position"].min(-1) < -1.9)
print(f"missed {missed.sum()} of {out['cover'].sum()} texels")
out["cover"] &= ~missed
out["ao_cover"] &= ~missed.reshape(size // 2, 2, size // 2, 2).any((1, 3))
print("ao", round(time.time() - t0), "s", flush=True)
np.savez(os.path.join(a.work, "baked.npz"), keys=keys, density=low["density"] * size / float(low["size"]), **out)
