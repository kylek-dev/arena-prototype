"""Ice grown on a blade, lit from inside it (ADR 0200).

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/render_ice.py -- \
        [--out target/vfx-cache/ice] [--size 2048] [--samples 200]

A strip that tiles along the blade, like the other skins (make_skins.py): the
steel's middle at its bottom, its edge at a quarter of its height, air above.
The steel is a slab of ice, cracked and clouded inside; out of its edge stand
broken shards in uneven clusters. Blender 5.3, Cycles: real refraction, once
with only the light inside the blade (`inner.png`) and once with only the room
round it (`outer.png`), so that the game can let the inner light breathe;
`cover.png` is where there is anything. Everything comes from the seed.
"""
import argparse
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

LONG = 4.0
EDGE = 0.25


def shard(rng, long, thick):
    """A crystal along +Z: uneven sides, a point off its axis, often broken."""
    bm = bmesh.new()
    n = int(rng.integers(4, 7))
    turn = np.sort((np.arange(n) + rng.uniform(-0.32, 0.32, n)) / n * 2 * math.pi)
    wide = thick * rng.uniform(0.7, 1.15, n)
    rings = []
    for up, scale in ((-0.25, 0.9), (0.0, 1.0), (rng.uniform(0.5, 0.72), rng.uniform(0.62, 0.9))):
        rings.append([bm.verts.new((w * scale * math.cos(a), w * scale * math.sin(a) * 0.8, long * (up + rng.uniform(-0.05, 0.05) * (up > 0.1)))) for a, w in zip(turn, wide)])
    tip = bm.verts.new((rng.normal(0, 0.3) * thick, rng.normal(0, 0.3) * thick, long))
    bm.faces.new(rings[0][::-1])
    for a, b in zip(rings[:-1], rings[1:]):
        for i in range(n):
            bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
    for i in range(n):
        bm.faces.new((rings[-1][i], rings[-1][(i + 1) % n], tip))
    for _ in range(int(rng.integers(0, 3))):  # snapped or chipped
        way = Vector((rng.normal(0, 0.45), rng.normal(0, 0.45), rng.uniform(0.5, 1.0))).normalized()
        at = Vector((0, 0, long * rng.uniform(0.62, 0.93))) + way * thick * 0.25
        cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=at, plane_no=way, clear_outer=True)
        bmesh.ops.contextual_create(bm, geom=[e for e in cut["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=thick * 0.045, segments=1, affect="EDGES", clamp_overlap=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def put(bm, name, matrix, material):
    """Three of it, so that the strip tiles."""
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(material)
    for k in (-1, 0, 1):
        obj = bpy.data.objects.new(f"{name}.{k + 1}", mesh)
        obj.matrix_world = Matrix.Translation((k * LONG, 0, 0)) @ matrix
        bpy.context.collection.objects.link(obj)


def ice(name, frost_low, frost_high, bump):
    """Clear ice, white with rime where noise and its foot say so."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new
    out = new("ShaderNodeOutputMaterial")
    where = new("ShaderNodeNewGeometry")
    # The strip's own noise must tile: a ring in x.
    split = new("ShaderNodeSeparateXYZ")
    link(where.outputs["Position"], split.inputs[0])
    ring = []
    for f in ("SINE", "COSINE"):
        a = new("ShaderNodeMath")
        a.operation = "MULTIPLY"
        a.inputs[1].default_value = 2 * math.pi / LONG
        link(split.outputs["X"], a.inputs[0])
        b = new("ShaderNodeMath")
        b.operation = f
        link(a.outputs[0], b.inputs[0])
        c = new("ShaderNodeMath")
        c.operation = "MULTIPLY"
        c.inputs[1].default_value = LONG / (2 * math.pi)
        link(b.outputs[0], c.inputs[0])
        ring.append(c)
    add = new("ShaderNodeMath")
    link(ring[1].outputs[0], add.inputs[0])
    link(split.outputs["Y"], add.inputs[1])
    at = new("ShaderNodeCombineXYZ")
    link(ring[0].outputs[0], at.inputs[0])
    link(add.outputs[0], at.inputs[1])
    link(split.outputs["Z"], at.inputs[2])

    def grain(scale, detail):
        n = new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        link(at.outputs[0], n.inputs["Vector"])
        return n.outputs[0]

    rough = new("ShaderNodeBump")
    rough.inputs["Strength"].default_value = bump
    rough.inputs["Distance"].default_value = 0.03
    link(grain(9, 4), rough.inputs["Height"])
    clear = new("ShaderNodeBsdfGlass")
    clear.inputs["IOR"].default_value = 1.31
    clear.inputs["Roughness"].default_value = 0.03
    link(rough.outputs[0], clear.inputs["Normal"])
    rime = new("ShaderNodeBsdfTranslucent")
    rime.inputs["Color"].default_value = (0.9, 0.9, 0.9, 1)
    matt = new("ShaderNodeBsdfDiffuse")
    matt.inputs["Color"].default_value = (0.85, 0.85, 0.85, 1)
    both = new("ShaderNodeMixShader")
    both.inputs[0].default_value = 0.45
    link(rime.outputs[0], both.inputs[1])
    link(matt.outputs[0], both.inputs[2])
    # More rime near the edge of the steel, where the shards stand.
    foot = new("ShaderNodeMapRange")
    foot.inputs["From Min"].default_value = EDGE + 0.16
    foot.inputs["From Max"].default_value = EDGE - 0.02
    foot.inputs["To Max"].default_value = 0.16
    link(split.outputs["Z"], foot.inputs["Value"])
    much = new("ShaderNodeMath")
    link(grain(14, 6), much.inputs[0])
    link(foot.outputs[0], much.inputs[1])
    mask = new("ShaderNodeMapRange")
    mask.inputs["From Min"].default_value = frost_low
    mask.inputs["From Max"].default_value = frost_high
    mask.inputs["To Max"].default_value = 0.8
    link(much.outputs[0], mask.inputs["Value"])
    mix = new("ShaderNodeMixShader")
    link(mask.outputs[0], mix.inputs[0])
    link(clear.outputs[0], mix.inputs[1])
    link(both.outputs[0], mix.inputs[2])
    link(mix.outputs[0], out.inputs["Surface"])
    fog = new("ShaderNodeVolumeAbsorption")
    fog.inputs["Color"].default_value = (0.75, 0.75, 0.75, 1)
    fog.inputs["Density"].default_value = 1.6
    # Cold light in the ice itself: seen through the faces, it is bright where
    # the ice is deep. Even, because light that varies inside takes hours;
    # pack_infusions.py makes it fade up the shards and gather in knots.
    lit = new("ShaderNodeEmission")
    lit.name = "Inner"
    lit.inputs["Strength"].default_value = 0.0
    both = new("ShaderNodeAddShader")
    link(fog.outputs[0], both.inputs[0])
    link(lit.outputs[0], both.inputs[1])
    link(both.outputs[0], out.inputs["Volume"])
    return mat


def plain(name, strength=0.0, white=0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    out = tree.nodes.new("ShaderNodeOutputMaterial")
    if strength:
        s = tree.nodes.new("ShaderNodeEmission")
        s.inputs["Strength"].default_value = strength
        tree.links.new(s.outputs[0], out.inputs["Surface"])
    else:  # a crack: a film that catches light and lets most of it by
        a, b, m = (tree.nodes.new(f"ShaderNode{k}") for k in ("BsdfTransparent", "BsdfTranslucent", "MixShader"))
        m.inputs[0].default_value = white
        tree.links.new(a.outputs[0], m.inputs[1])
        tree.links.new(b.outputs[0], m.inputs[2])
        tree.links.new(m.outputs[0], out.inputs["Surface"])
    return mat


def build(rng):
    clear, crusty = ice("Clear", 0.60, 0.80, 0.25), ice("Crust", 0.44, 0.62, 0.8)
    crack = plain("Crack", white=0.4)
    # The blade: a slab, bevelled to its edge.
    bm = bmesh.new()
    half = 0.11
    outline = [(-0.6, -half), (EDGE * 0.45, -half), (EDGE + 0.01, 0.0), (EDGE * 0.45, half), (-0.6, half)]
    a = [bm.verts.new((-LONG * 1.6, y, z)) for z, y in outline]
    b = [bm.verts.new((LONG * 1.6, y, z)) for z, y in outline]
    for i in range(5):
        bm.faces.new((a[i], b[i], b[(i + 1) % 5], a[(i + 1) % 5]))
    bm.faces.new(a[::-1])
    bm.faces.new(b)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("Blade")
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(clear)
    bpy.context.collection.objects.link(bpy.data.objects.new("Blade", mesh))
    # Cracks inside it: crooked, slanting sheets.
    for k in range(34):
        bm = bmesh.new()
        n = 7
        way = rng.uniform(-0.6, 0.6)
        long = rng.uniform(0.1, 0.42)
        row = []
        x = z = 0.0
        for i in range(n):
            row.append((bm.verts.new((x, -0.07 * rng.uniform(0.3, 1), z)), bm.verts.new((x + rng.normal(0, 0.03), 0.07 * rng.uniform(0.3, 1), z + rng.normal(0, 0.03)))))
            bend = way + rng.normal(0, 0.5)
            x += long / n * math.cos(bend)
            z += long / n * math.sin(bend)
        for p, q in zip(row[:-1], row[1:]):
            bm.faces.new((p[0], q[0], q[1], p[1]))
        put(bm, f"Crack{k}", Matrix.Translation((rng.uniform(0, LONG), 0, rng.uniform(-0.02, EDGE * 0.8))), crack)
    # Clusters of shards: few great ones among many small, none alike.
    spots = [0.30, 0.86, 1.22, 1.95, 2.36, 3.05, 3.62]
    great = [0.56, 0.28, 0.42, 0.64, 0.24, 0.50, 0.34]
    count = 0
    for at, big in zip(spots, great):
        lean = rng.normal(0.32, 0.26)
        for j in range(int(rng.integers(6, 11))):
            size = 1.0 if j == 0 else rng.uniform(0.18, 0.7) ** 1.3
            long = big * size
            thick = (0.030 + 0.062 * big * size ** 0.6) * rng.uniform(0.75, 1.2)
            x = at + (0 if j == 0 else rng.normal(0, 0.11 + 0.08 * big))
            tilt = lean + (0 if j == 0 else rng.normal(0, 0.42) + (x - at) * 1.6)
            matrix = Matrix.Translation((x, rng.normal(0, 0.035), EDGE - 0.05)) @ Matrix.Rotation(tilt, 4, "Y") @ Matrix.Rotation(rng.normal(0, 0.35), 4, "X") @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z")
            put(shard(rng, long + 0.05, thick), f"Shard{count}", matrix, clear)
            count += 1
    # Crust along the edge, so that nothing stands on it bare.
    for k in range(120):
        x = rng.uniform(0, LONG)
        near = min(abs((x - s + LONG / 2) % LONG - LONG / 2) for s in spots)
        size = rng.uniform(0.012, 0.045) * (1.5 if near < 0.16 else 0.8)
        matrix = Matrix.Translation((x, rng.normal(0, 0.05), EDGE - 0.03 + rng.normal(0, 0.025))) @ Matrix.Rotation(rng.normal(0.3, 0.7), 4, "Y") @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z")
        put(shard(rng, size * rng.uniform(1.2, 3.2), size), f"Crust{k}", matrix, crusty)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/vfx-cache/ice")
    parser.add_argument("--size", type=int, default=2048)
    parser.add_argument("--samples", type=int, default=200)
    parser.add_argument("--seed", type=int, default=5)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    build(np.random.default_rng(args.seed))
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.location = (LONG / 2, -6, 0.5)
    camera.rotation_euler = (math.pi / 2, 0, 0)
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = LONG
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "CUDA"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "CUDA"
    scene.cycles.device = "GPU"
    scene.cycles.samples = args.samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 20
    scene.cycles.transmission_bounces = 16
    scene.cycles.transparent_max_bounces = 24
    scene.cycles.sample_clamp_indirect = 8
    scene.cycles.seed = 1
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = args.size, args.size // 4
    scene.view_settings.view_transform = "Raw"
    settings = scene.render.image_settings
    settings.file_format, settings.color_mode, settings.color_depth = "PNG", "RGBA", "16"
    world = bpy.data.worlds.new("Room")
    scene.world = world
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    # The room: dark, with a few pale bands, so that faces part from each other.
    tree = world.node_tree
    seen, bands, ramp = (tree.nodes.new(f"ShaderNode{k}") for k in ("TexCoord", "TexWave", "ValToRGB"))
    bands.inputs["Scale"].default_value = 0.9
    bands.inputs["Distortion"].default_value = 4.0
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.62, 1.0
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (0.006, 0.006, 0.006, 1), (0.5, 0.5, 0.5, 1)
    tree.links.new(seen.outputs["Generated"], bands.inputs["Vector"])
    tree.links.new(bands.outputs[0], ramp.inputs["Fac"])
    tree.links.new(ramp.outputs["Color"], back.inputs["Color"])
    out = Path(args.out).resolve()

    lamps = []
    for at, size, power in (((0.2, -2.6, 2.4), 1.1, 60), ((3.9, -1.2, -1.6), 0.8, 16), ((2.0, 2.4, 1.8), 2.2, 45)):
        lamp = bpy.data.objects.new("Lamp", bpy.data.lights.new("Lamp", "AREA"))
        lamp.data.size, lamp.data.energy = size, power
        lamp.location = at
        lamp.rotation_euler = (Vector((2.0, 0, 0.4)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(lamp)
        lamps.append(lamp)
    glows = [m.node_tree.nodes["Inner"] for m in bpy.data.materials if m.use_nodes and "Inner" in m.node_tree.nodes]

    def shoot(name, inner, outer):
        for node in glows:
            node.inputs["Strength"].default_value = 2.2 if inner else 0.0
        for o in lamps:
            o.hide_render = not outer
        back.inputs["Strength"].default_value = 1.0 if outer else 0.0
        scene.render.filepath = str(out / f"{name}.png")
        bpy.ops.render.render(write_still=True)

    shoot("inner", True, False)
    shoot("outer", False, True)
    solid = plain("Solid", strength=1)
    bpy.context.view_layer.material_override = solid
    scene.cycles.samples = 32
    shoot("cover", False, False)


main()
