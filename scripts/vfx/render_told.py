"""Stone, steel and torn matter for the effects that tell what a blow does
(the Nightblade's; tinted by the look that uses them, so shared by any).

    target/tools/bpy-env/bin/python scripts/vfx/render_told.py [NAME ...] \
        [--out target/vfx-cache/told] [--samples 160]
    (or: blender -b --factory-startup -P scripts/vfx/render_told.py -- ...)

Blender 5.3, Cycles, original work: every shape is made here from seeded noise.
Each picture is linear light on nothing (`NAME.npy`, [y, x, light and cover]);
make_effect_textures.py turns it into a layer. `rubble` also writes
`rocks.json`: four stones cut down from the carved ones, their light baked
onto them, that build_vfx_shapes.py puts in shapes.glb.

- rubble: the four stones' baked skins, a quarter of the picture each;
- stones: a handful of the same stones and their grit, thrown;
- crater: a stone floor struck from above, its slabs broken and tipped;
- wound:  a hole torn through something, its edge in ragged strands;
- pour:   ropes of thick black matter running along U (tiles along U);
- gobs:   the same matter flung, its heads toward +U;
- cleft:  a long clean cut, open, running from its lower lip;
- scar:   the same cut shut, its lips drawn together by black thread;
- verdict: a falling blade of black iron, its chipped edge down;
- word:   half a ring of written signs, broken at both ends;
- crossed: two short curved daggers, crossed;
- reel:   strands wrenched round a point, seen from above;
- drag:   a shadow stuck to two heels and drawn out behind them (down).
"""
import argparse
import json
import math
import sys
from pathlib import Path

import bpy  # first: the pip build only finds bmesh once it is loaded
import bmesh
import numpy as np
from mathutils import Euler, Matrix, Vector, noise

NAMES = ["rubble", "stones", "crater", "wound", "pour", "gobs", "cleft", "scar",
         "verdict", "word", "crossed", "reel", "drag"]
LOW_TRIS = 170


def clean():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("METAL", "OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        for device in prefs.devices:
            device.use = True
        scene.cycles.device = "GPU"
        break
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Raw"
    scene.world = bpy.data.worlds.new("w")
    return scene


def world(strength):
    node = bpy.context.scene.world
    node.use_nodes = True
    back = next(n for n in node.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (1, 1, 1, 1)
    back.inputs["Strength"].default_value = strength


def sun(way, strength, soft):
    data = bpy.data.lights.new("sun", "SUN")
    data.energy, data.angle = strength, math.radians(soft)
    obj = bpy.data.objects.new("sun", data)
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = Vector(way).to_track_quat("Z", "Y")
    bpy.context.collection.objects.link(obj)


def camera(wide, from_front=False):
    data = bpy.data.cameras.new("cam")
    data.type, data.ortho_scale = "ORTHO", wide
    obj = bpy.data.objects.new("cam", data)
    obj.location = (0, -20, 0) if from_front else (0, 0, 20)
    obj.rotation_euler = (math.pi / 2, 0, 0) if from_front else (0, 0, 0)
    bpy.context.collection.objects.link(obj)
    bpy.context.scene.camera = obj


def shoot(out, name, size, samples):
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    path = out / f"{name}.exr"
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    save(out, name, bpy.data.images.load(str(path)))
    path.unlink()


def save(out, name, image):
    w, h = image.size
    px = np.empty(w * h * 4, np.float32)
    image.pixels.foreach_get(px)
    px = px.reshape(h, w, 4)[::-1]
    np.save(out / f"{name}.npy", np.stack([px[..., :3].mean(-1), px[..., 3]], -1))


def material(name, build):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    build(tree, bsdf)
    return mat


def stone_skin(dust):
    """Dry slate: mottled, pitted, pale where it broke and where dust lies."""
    def build(tree, bsdf):
        new, link = tree.nodes.new, tree.links.new
        coord = new("ShaderNodeTexCoord").outputs["Object"]

        def grain(scale, detail, low, high):
            n = new("ShaderNodeTexNoise")
            n.inputs["Scale"].default_value, n.inputs["Detail"].default_value = scale, detail
            link(coord, n.inputs["Vector"])
            m = new("ShaderNodeMapRange")
            m.inputs["From Min"].default_value, m.inputs["From Max"].default_value = 0.32, 0.68
            m.inputs["To Min"].default_value, m.inputs["To Max"].default_value = low, high
            link(n.outputs["Fac"], m.inputs["Value"])
            return m.outputs["Result"], n.outputs["Fac"]

        def math_(op, a, b):
            n = new("ShaderNodeMath")
            n.operation = op
            for socket, value in zip(n.inputs, (a, b)):
                if isinstance(value, (int, float)):
                    socket.default_value = value
                else:
                    link(value, socket)
            return n.outputs["Value"]
        blotch, _ = grain(3.0, 6, 0.55, 1.25)
        pits, fine = grain(26.0, 8, 0.45, 1.3)
        tone = math_("MULTIPLY", math_("MULTIPLY", blotch, pits), 0.24)
        geometry = new("ShaderNodeNewGeometry")
        up = new("ShaderNodeSeparateXYZ")
        link(geometry.outputs["Normal"], up.inputs["Vector"])
        lying = math_("MULTIPLY", math_("MAXIMUM", up.outputs["Z"], 0.0), math_("MULTIPLY", blotch, dust))
        worn = new("ShaderNodeMapRange")
        worn.inputs["From Min"].default_value, worn.inputs["From Max"].default_value = 0.52, 0.62
        link(geometry.outputs["Pointiness"], worn.inputs["Value"])
        tone = math_("ADD", tone, math_("ADD", lying, math_("MULTIPLY", worn.outputs["Result"], 0.16)))
        both = new("ShaderNodeCombineColor")
        for k in ("Red", "Green", "Blue"):
            link(tone, both.inputs[k])
        link(both.outputs["Color"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = 0.95
        bsdf.inputs["Specular IOR Level"].default_value = 0.1
        bump = new("ShaderNodeBump")
        bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.6, 0.02
        link(fine, bump.inputs["Height"])
        link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return material("stone", build)


def tar_skin():
    """Black and thick, wet enough that its ridges catch light."""
    def build(tree, bsdf):
        bsdf.inputs["Base Color"].default_value = (0.02, 0.02, 0.02, 1)
        bsdf.inputs["Roughness"].default_value = 0.34
        bsdf.inputs["Specular IOR Level"].default_value = 0.8
        grain, bump = tree.nodes.new("ShaderNodeTexNoise"), tree.nodes.new("ShaderNodeBump")
        grain.inputs["Scale"].default_value, grain.inputs["Detail"].default_value = 14.0, 6
        bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.5, 0.03
        tree.links.new(grain.outputs["Fac"], bump.inputs["Height"])
        tree.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return material("tar", build)


def flat(name, value):
    """A surface of one light, whatever falls on it."""
    def build(tree, bsdf):
        glow = tree.nodes.new("ShaderNodeEmission")
        glow.inputs["Color"].default_value = (value,) * 3 + (1,)
        out = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
        tree.links.new(glow.outputs["Emission"], out.inputs["Surface"])
    return material(name, build)


def linked(name, bm, mat, smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    mesh.shade_smooth() if smooth else mesh.shade_flat()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def applied(obj, kind, **settings):
    mod = obj.modifiers.new(kind, kind)
    for key, value in settings.items():
        setattr(mod, key, value)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.ops.object.modifier_apply(modifier=mod.name)


def rough(at, seed):
    """How far a broken stone face stands out here."""
    p = at + Vector((seed * 7.3, seed * 3.1, -seed * 5.7))
    ridge = 1.0 - abs(noise.noise(p * 2.1))
    layers = abs(noise.noise(Vector((p.x * 1.2, p.y * 1.2, p.z * 9.0))))
    return (0.10 * (ridge - 0.7) + 0.055 * noise.noise(p * 4.7) - 0.05 * layers * layers
            + 0.022 * noise.noise(p * 11.0) + 0.010 * noise.noise(p * 27.0))


def carved(k, mat):
    """One stone about a metre long: broken from a slab, never a crystal:
    few big faces, no two alike, every edge knocked off."""
    rng = np.random.default_rng(400 + k)
    half = Vector((rng.uniform(0.36, 0.5), rng.uniform(0.26, 0.4), rng.uniform(0.2, 0.32)))
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * half.x, v.co.y * half.y, v.co.z * half.z)) * rng.uniform(0.86, 1.1)
    for _ in range(7):
        way = Vector(rng.normal(size=3)).normalized()
        reach = sum(abs(way[i]) * half[i] for i in range(3))
        cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=way * reach * rng.uniform(0.60, 0.85), plane_no=way, clear_outer=True)
        bmesh.ops.contextual_create(bm, geom=[e for e in cut["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = linked(f"stone{k}", bm, mat)
    applied(obj, "REMESH", mode="VOXEL", voxel_size=0.011, use_smooth_shade=True)
    applied(obj, "SMOOTH", factor=0.5, iterations=9)
    mesh = obj.data
    moved = [v.co + v.normal * rough(v.co, k + 1) for v in mesh.vertices]
    for v, at in zip(mesh.vertices, moved):
        v.co = at
    mesh.update()
    return obj


def rubble(out, samples):
    world(0.55)
    sun((-0.4, -0.35, 1.0), 2.6, 25)
    mat = stone_skin(0.34)
    scene = bpy.context.scene
    scene.cycles.samples = samples
    image = bpy.data.images.new("bake", 1024, 1024, alpha=True, float_buffer=True)
    node = mat.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    rocks, lows = {}, []
    for k in range(4):
        high = carved(k, mat)
        high.location = (k * 4, 0, 0)
        low = high.copy()
        low.data = high.data.copy()
        bpy.context.collection.objects.link(low)
        applied(low, "DECIMATE", ratio=LOW_TRIS / len(low.data.polygons) / 2)
        applied(low, "TRIANGULATE")
        skin = flat(f"skin{k}", 0.0)
        target = skin.node_tree.nodes.new("ShaderNodeTexImage")
        target.image = image
        skin.node_tree.nodes.active = target
        low.data.materials.clear()
        low.data.materials.append(skin)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0.03)
        bpy.ops.object.mode_set(mode="OBJECT")
        uv = low.data.uv_layers.active.data
        for loop in uv:
            u, v = loop.uv
            loop.uv = ((0.02 + 0.96 * u + k % 2) / 2, (0.02 + 0.96 * v + k // 2) / 2)
        lows.append((high, low))
    for high, low in lows:
        bpy.ops.object.select_all(action="DESELECT")
        high.select_set(True)
        low.select_set(True)
        bpy.context.view_layer.objects.active = low
        low.hide_render = False
        for _, other in lows:  # never in the light of its own stand-in
            other.visible_diffuse = other.visible_shadow = False
        scene.render.bake.use_clear = False
        bpy.ops.object.bake(type="COMBINED", use_selected_to_active=True, cage_extrusion=0.07, max_ray_distance=0.16, margin=10, use_clear=False)
    for k, (_, low) in enumerate(lows):
        mesh = low.data
        uv = mesh.uv_layers.active.data
        # In the game's frame (up +Y, forward -Z); V down from the top.
        rocks[f"rock_{'abcd'[k]}"] = [[[round(c, 5) for c in (p.x, p.z, -p.y)] + [round(uv[i].uv[0], 5), round(1.0 - uv[i].uv[1], 5)]
                                       for i in face.loop_indices for p in (mesh.vertices[mesh.loops[i].vertex_index].co,)] for face in mesh.polygons]
    (out / "rocks.json").write_text(json.dumps(rocks))
    print({name: len(faces) for name, faces in rocks.items()})
    save(out, "rubble", image)


def strewn(rng, protos, at, size):
    obj = protos[int(rng.integers(len(protos)))].copy()
    obj.location = at
    obj.rotation_euler = Euler(rng.uniform(0, math.tau, 3))
    obj.scale = Vector((size,) * 3)
    bpy.context.collection.objects.link(obj)


def stones(out, samples):
    world(0.5)
    sun((-0.5, 0.6, 0.9), 2.8, 12)
    protos = [carved(k, stone_skin(0.2)) for k in range(4)]
    for p in protos:
        p.location = (50, 0, 0)
    rng = np.random.default_rng(71)
    placed = []
    for size in [0.5, 0.42, 0.36, 0.3, 0.27, 0.24, 0.2, 0.18] + [0.13] * 8 + [0.085] * 16 + [0.05] * 40 + [0.03] * 70:
        for _ in range(300):
            a, r = rng.uniform(0, math.tau), 0.86 * rng.uniform(0, 1) ** 0.6
            p = Vector((r * math.cos(a), r * math.sin(a), 0))
            if p.length + size * 0.55 < 0.95 and all((p - q).length > 0.52 * (size + s) for q, s in placed):
                placed.append((p, size))
                strewn(rng, protos, p, size * rng.uniform(0.85, 1.0))
                break
    camera(2.0)
    shoot(out, "stones", (1024, 1024), samples)


def crater(out, samples):
    world(0.42)
    sun((-0.75, 0.6, 0.62), 3.2, 6)
    mat, rng = stone_skin(0.10), np.random.default_rng(29)
    rings = [0.0, 0.16, 0.34, 0.55, 0.78]
    count = [5, 7, 10, 13]
    for ring, n in enumerate(count):
        inner, outer = rings[ring], rings[ring + 1]
        angles = np.sort((np.arange(n) + rng.uniform(-0.46, 0.46, n)) / n * math.tau)
        for i in range(n):
            a, b = angles[i], angles[(i + 1) % n] + (math.tau if i == n - 1 else 0)
            if ring == 3 and rng.random() < 0.34:
                continue  # the break does not reach all the way round
            edge = lambda r, t: Vector((r * math.cos(t), r * math.sin(t), 0))
            far = outer * rng.uniform(0.9, 1.18)
            points = [edge(max(inner, 0.02) * rng.uniform(0.95, 1.1), a), edge(far, a), edge(far * rng.uniform(0.95, 1.12), (a + b) / 2), edge(outer * rng.uniform(0.9, 1.15), b), edge(max(inner, 0.02) * rng.uniform(0.95, 1.1), b)]
            mid = sum(points, Vector()) / len(points)
            bm = bmesh.new()
            low = [bm.verts.new((p - mid) * 0.95 + Vector((0, 0, -0.12))) for p in points]
            top = [bm.verts.new((p - mid) * 0.95) for p in points]
            bm.faces.new(low[::-1])
            bm.faces.new(top)
            for j in range(5):
                bm.faces.new((low[j], low[(j + 1) % 5], top[(j + 1) % 5], top[j]))
            slab = linked("slab", bm, mat)
            applied(slab, "REMESH", mode="VOXEL", voxel_size=0.0075, use_smooth_shade=True)
            applied(slab, "SMOOTH", factor=0.5, iterations=3)
            seed = ring * 20 + i + 3
            for v in slab.data.vertices:
                v.co += v.normal * rough((v.co + mid) * 2.2, seed) * 0.16
            # Driven in at the middle, kicked up toward the rim.
            out_way = mid.normalized()
            lean = [-0.10, -0.28, -0.34, 0.20][ring] * rng.uniform(0.6, 1.5)
            axis = Vector((-out_way.y, out_way.x, 0))
            slab.rotation_mode = "QUATERNION"
            slab.rotation_quaternion = Matrix.Rotation(lean, 3, axis).to_quaternion() @ Euler(rng.normal(0, 0.07, 3)).to_quaternion()
            slab.location = mid + Vector((0, 0, [-0.26, -0.19, -0.09, 0.0][ring] + rng.normal(0, 0.018)))
    # The blow was not square on: the whole break is drawn out and leans.
    for slab in [o for o in bpy.data.objects if o.name.startswith("slab")]:
        x, y, _ = slab.location
        slab.location.x += 0.10 * math.sin(3.1 * y + 0.6) + 0.05 * math.sin(7.0 * y)
        slab.location.y = 0.86 * y + 0.09 * math.sin(2.7 * x + 1.9)
    protos = [carved(k, mat) for k in range(4)]
    for p in protos:
        p.location = (50, 0, 0)
    for _ in range(260):
        r, a = abs(rng.normal(0, 0.42)), rng.uniform(0, math.tau)
        if r < 0.9:
            strewn(rng, protos, (r * math.cos(a), r * math.sin(a), 0.02 - 0.2 * max(0, 0.5 - r)), rng.uniform(0.012, 0.055))
    # The dark under the slabs, ragged at its rim.
    bm = bmesh.new()
    rim = [bm.verts.new((r * math.cos(t), r * math.sin(t), -0.36)) for t in np.linspace(0, math.tau, 40, endpoint=False) for r in (rng.uniform(0.60, 0.80),)]
    bm.faces.new(rim)
    linked("under", bm, flat("dark", 0.004), smooth=False)
    camera(2.0)
    shoot(out, "crater", (1024, 1024), samples)


def rope(points, radii, mat, sides=12):
    """A tube through `points`, as thick at each as `radii` says."""
    bm, rows = bmesh.new(), []
    for i, (p, r) in enumerate(zip(points, radii)):
        along = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        side = along.cross(Vector((0.13, 0.31, 1.0))).normalized()
        other = along.cross(side)
        rows.append([bm.verts.new(p + (side * math.cos(t) + other * math.sin(t)) * r) for t in np.linspace(0, math.tau, sides, endpoint=False)])
    for a, b in zip(rows, rows[1:]):
        for j in range(sides):
            bm.faces.new((a[j], a[(j + 1) % sides], b[(j + 1) % sides], b[j]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return linked("rope", bm, mat)


def wound(out, samples):
    """Seen from the front (-Y), up is +Z."""
    world(0.10)
    sun((-0.7, -0.55, 0.8), 5.0, 10)
    sun((0.9, -0.1, -0.3), 1.6, 20)
    mat, rng = tar_skin(), np.random.default_rng(57)

    def lip(t):
        """The opening: a tall, uneven tear."""
        up, wide = math.sin(t), math.cos(t)
        kink = 0.07 * math.sin(3 * t + 0.8) + 0.05 * math.sin(7 * t + 2.0) + 0.03 * math.sin(13 * t)
        return Vector((0.33 * wide * (1 + kink) + 0.06 * up, 0, 0.55 * up * (1 + kink)))
    bm = bmesh.new()
    bm.faces.new([bm.verts.new(lip(t) * 1.04 + Vector((0, 0.10, 0))) for t in np.linspace(0, math.tau, 90, endpoint=False)])
    linked("deep", bm, flat("deep", 0.0), smooth=False)
    for k in range(230):
        t = rng.uniform(0, math.tau)
        root = lip(t) * rng.uniform(0.86, 1.06)
        way = Vector((root.x * 1.7, 0, root.z)).normalized()
        across = Vector((-way.z, 0, way.x))
        low = max(0.0, -math.sin(t))  # it hangs from the lower lip
        long = rng.uniform(0.07, 0.17) * (1.0 + 1.5 * low * rng.random())
        thick = rng.uniform(0.016, 0.050)
        bend, curl = rng.normal(0, 0.55), rng.uniform(0.1, 0.5)
        sag = rng.uniform(0.02, 0.12) + 0.22 * low
        points, radii = [], []
        for s in np.linspace(0, 1, 14):
            points.append(root + way * long * s * (1 - 0.25 * s) + across * long * bend * s * s
                          + Vector((0, -curl * long * math.sin(2.6 * s), -sag * s * s)))
            radii.append(thick * (1 - s) ** 0.45 * (1 + 0.25 * math.sin(9 * s + k)) + 0.0015)
        rope(points, radii, mat, 9)
    for k in range(9):  # still holding across it
        a = rng.uniform(0.15, 0.85) * math.pi
        p, q = lip(a), lip(-a + rng.normal(0, 0.3))
        points = [p.lerp(q, s) + Vector((0.05 * math.sin(5 * s + k), 0.05 - 0.06 * math.sin(math.pi * s), 0)) for s in np.linspace(0, 1, 26)]
        rope(points, [0.004 + 0.02 * abs(2 * s - 1) ** 3 for s in np.linspace(0, 1, 26)], mat, 8)
    camera(2.3, from_front=True)
    bpy.context.scene.camera.location.z = -0.16
    shoot(out, "wound", (1024, 1024), samples)


def pour(out, samples):
    """Two metres along X that repeat, one across."""
    world(0.10)
    sun((-0.2, 0.75, 0.75), 4.6, 9)
    sun((0.1, -0.9, 0.2), 1.6, 20)
    mat, rng = tar_skin(), np.random.default_rng(91)
    wave = lambda x, terms: sum(a * math.sin(math.pi * n * x + p) for a, n, p in terms)
    xs = np.linspace(-3.0, 3.0, 361)
    for k in range(17):
        thin = k >= 6
        middle = rng.uniform(-0.24, 0.24) if thin else -0.2 + 0.08 * k + rng.normal(0, 0.02)
        path = [(rng.uniform(0.02, 0.06) / n ** 0.8, n, rng.uniform(0, 6.28)) for n in (1, 2, 3)]
        depth = [(rng.uniform(0.02, 0.06), n, rng.uniform(0, 6.28)) for n in (1, 2, 4)]
        fat = [(rng.uniform(0.12, 0.36), n, rng.uniform(0, 6.28)) for n in (1, 2, 3, 5)]
        size = rng.uniform(0.006, 0.014) if thin else rng.uniform(0.034, 0.066)
        points = [Vector((x, middle + wave(x, path), wave(x, depth))) for x in xs]
        radii = [size * max(0.12, 1.0 + wave(x, fat)) for x in xs]
        rope(points, radii, mat)
    camera(2.0)
    shoot(out, "pour", (1024, 1024), samples)


def gobs(out, samples):
    world(0.10)
    sun((-0.3, 0.7, 0.7), 4.6, 9)
    sun((0.1, -0.9, 0.2), 1.6, 20)
    mat, rng = tar_skin(), np.random.default_rng(13)
    for k in range(15):
        big = k < 5
        long = rng.uniform(0.7, 1.35) if big else rng.uniform(0.15, 0.55)
        head = Vector((rng.uniform(0.0, 0.8) if big else rng.uniform(-0.6, 0.85), rng.normal(0, 0.24), 0))
        head.y = max(-0.6, min(0.6, head.y))
        bend, thick = rng.normal(0, 0.14), rng.uniform(0.035, 0.085) if big else rng.uniform(0.012, 0.032)
        points, radii = [], []
        for s in np.linspace(0, 1, 44):  # head to tail: a drop drawn out, necking
            x = max(head.x - long * s, -0.93)
            points.append(Vector((x - 0.0004 * s, head.y * (1 - 0.55 * s) + bend * s * s + 0.02 * math.sin(11 * s + k), 0.05 * math.sin(4 * s + k))))
            lump = 0.45 * math.exp(-((s - 0.42) / 0.07) ** 2) + 0.3 * math.exp(-((s - 0.7) / 0.05) ** 2)
            radii.append(thick * (min(1, (s / 0.08) ** 0.5) * (1 - s) ** 1.3 + lump * (1 - s)) + 0.0012)
        rope(points, radii, mat, 14)
    camera(2.0)
    shoot(out, "gobs", (1024, 1024), samples)


def tapered(points, thick, mat, lumps=0.25, seed=0, ends=(0.5, 1.0), sides=10):
    """A rope thinning to both ends, as fast at each as `ends` says."""
    n = len(points) - 1
    radii = [thick * min(1.0, (i / n * 6 + 0.02)) ** ends[0] * (1.001 - i / n) ** ends[1]
             * (1 + lumps * math.sin(11 * i / n + seed)) + 0.0012 for i in range(n + 1)]
    rope(points, radii, mat, sides)


def slash_line(s):
    """Down from the left to the right, a little bowed; `s` 0 to 1."""
    return Vector((-0.80 + 1.60 * s, 0, 0.30 - 0.60 * s - 0.10 * math.sin(math.pi * s)))


def lips(mat, open_, seed, thick):
    """Both lips of a cut along [`slash_line`], `open_` metres apart."""
    for side in (1, -1):
        points, radii = [], []
        for s in np.linspace(0, 1, 120):
            wide = open_ * math.sin(math.pi * s) ** 0.8
            wander = 0.012 * math.sin(23 * s + seed + side) + 0.008 * math.sin(51 * s + side)
            points.append(slash_line(s) + Vector((0, 0, side * (wide + thick * 0.8) + wander)))
            radii.append(thick * math.sin(math.pi * min(0.999, s + 0.001)) ** 0.5 * (1 + 0.28 * math.sin(37 * s + 3 * side) + 0.2 * math.sin(83 * s + side)) + 0.002)
        rope(points, radii, mat, 12)


def cleft(out, samples):
    world(0.10)
    sun((-0.4, -0.6, 0.9), 4.8, 10)
    mat, rng = tar_skin(), np.random.default_rng(23)
    lips(mat, 0.085, 1.0, 0.026)
    bm = bmesh.new()
    top = [slash_line(s) + Vector((0, 0.06, 0.09 * math.sin(math.pi * s))) for s in np.linspace(0, 1, 60)]
    low = [slash_line(s) + Vector((0, 0.06, -0.09 * math.sin(math.pi * s))) for s in np.linspace(1, 0, 60)][1:-1]
    bm.faces.new([bm.verts.new(p) for p in top + low])
    linked("deep", bm, flat("deep", 0.0), smooth=False)
    for k in range(34):
        s = rng.uniform(0.08, 0.93)
        wide = math.sin(math.pi * s)
        root = slash_line(s) + Vector((0, -0.02, -0.085 * wide))
        long = rng.uniform(0.08, 0.30) + (rng.uniform(0.1, 0.35) * wide if k % 4 == 0 else 0)
        lean = rng.normal(0, 0.03)
        points = [root + Vector((lean * q + 0.008 * math.sin(9 * q + k), -0.03 * math.sin(3 * q), -long * q)) for q in np.linspace(0, 1, 26)]
        thick = rng.uniform(0.008, 0.021)
        radii = [thick * ((1 - q) ** 0.5 * 0.75 + 0.9 * math.exp(-((q - 0.94) / 0.05) ** 2)) + 0.002 for q in np.linspace(0, 1, 26)]
        rope(points, radii, mat, 10)
    camera(2.0, from_front=True)
    shoot(out, "cleft", (1024, 1024), samples)


def scar(out, samples):
    world(0.10)
    sun((-0.4, -0.6, 0.9), 4.8, 10)
    mat, rng = tar_skin(), np.random.default_rng(37)
    lips(mat, 0.0, 2.0, 0.045)
    for k in range(11):
        s = 0.07 + 0.086 * k + rng.normal(0, 0.012)
        mid = slash_line(s)
        reach = rng.uniform(0.13, 0.20) * (0.55 + 0.6 * math.sin(math.pi * s))
        lean = rng.normal(0.1, 0.35)
        points = [mid + Vector((lean * reach * q, -0.11 * (1 - q * q) - 0.01, reach * q)) for q in np.linspace(-1, 1, 26)]
        rope(points, [0.013 * (1 + 0.5 * abs(q) ** 6) for q in np.linspace(-1, 1, 26)], mat, 10)
        for end in (points[0], points[-1]):  # where it goes in
            bpy.ops.mesh.primitive_uv_sphere_add(radius=0.026, location=end + Vector((0, 0.015, 0)), segments=16, ring_count=10)
            bpy.context.object.data.materials.append(mat)
        if k % 3 == 1:
            tail = [points[0] + Vector((0.05 * math.sin(4 * q + k) * q, -0.01, -0.22 * q)) for q in np.linspace(0, 1, 18)]
            tapered(tail, 0.010, mat, seed=k)
    camera(2.0, from_front=True)
    shoot(out, "scar", (1024, 1024), samples)


def iron_skin(rough_, dark):
    """Worked iron, scratched along its length (Z), bright where it is thin."""
    def build(tree, bsdf):
        new, link = tree.nodes.new, tree.links.new
        coord, size, grain, bump = new("ShaderNodeTexCoord"), new("ShaderNodeMapping"), new("ShaderNodeTexNoise"), new("ShaderNodeBump")
        size.inputs["Scale"].default_value = (30, 30, 3.5)
        link(coord.outputs["Object"], size.inputs["Vector"])
        link(size.outputs["Vector"], grain.inputs["Vector"])
        grain.inputs["Detail"].default_value = 8
        bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.45, 0.01
        link(grain.outputs["Fac"], bump.inputs["Height"])
        link(bump.outputs["Normal"], bsdf.inputs["Normal"])
        bsdf.inputs["Base Color"].default_value = (dark,) * 3 + (1,)
        bsdf.inputs["Metallic"].default_value = 0.75
        bsdf.inputs["Roughness"].default_value = rough_
    return material("iron", build)


def sheet(rows, mat, smooth=True):
    """A surface through rows of points."""
    bm = bmesh.new()
    verts = [[bm.verts.new(p) for p in row] for row in rows]
    for a, b in zip(verts, verts[1:]):
        for j in range(len(a) - 1):
            bm.faces.new((a[j], a[j + 1], b[j + 1], b[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return linked("sheet", bm, mat, smooth)


def verdict(out, samples):
    world(0.16)
    sun((-0.8, -0.5, 0.5), 4.0, 12)
    sun((0.5, -0.8, -0.6), 2.2, 12)
    rng, mat = np.random.default_rng(5), iron_skin(0.42, 0.10)
    chips = [(rng.uniform(-0.42, 0.42), rng.uniform(0.012, 0.045), rng.uniform(0.012, 0.03)) for _ in range(16)]
    rows = []
    for x in np.linspace(-0.44, 0.44, 420):
        edge = -0.86 + 0.30 * (x + 0.44) / 0.88  # it falls to one side
        low = edge
        for at, deep, wide in chips:
            low += deep * max(0.0, 1 - (abs(x - at) / wide) ** 1.6)
        top = 0.62 + 0.16 * noise.noise(Vector((x * 4, 0, 3))) + 0.10 * noise.noise(Vector((x * 13, 0, 7))) + 0.05 * noise.noise(Vector((x * 40, 0, 1)))
        row = []
        for q in np.linspace(0, 1, 260):
            z = low + (top - low) * q
            side = min(1.0, (0.44 - abs(x)) / 0.03)
            up = z - edge
            thick = min(0.13, up * 0.72) if up < 0.22 else 0.10 + 0.03 * math.exp(-(up - 0.22) / 0.02)
            groove = 0.035 * math.exp(-((abs(x) - 0.27) / 0.03) ** 2) if up > 0.32 else 0.0
            dent = 0.02 * noise.noise(Vector((x * 5, z * 5, 0))) + 0.008 * noise.noise(Vector((x * 17, z * 17, 4)))
            row.append(Vector((x, -(thick * max(0.0, side) ** 0.5 - groove + dent), z)))
        rows.append(row)
    sheet(rows, mat)
    camera(2.0, from_front=True)
    shoot(out, "verdict", (1024, 1024), samples)


def word(out, samples):
    world(0.55)
    sun((-0.5, -0.6, 0.7), 1.8, 15)
    rng, mat = np.random.default_rng(83), material("chalk", lambda tree, bsdf: bsdf.inputs["Roughness"].__setattr__("default_value", 0.9))
    on = lambda r, a: Vector((r * math.cos(a), 0, r * math.sin(a) - 0.34))
    for r, thick in ((0.90, 0.020), (0.84, 0.007), (0.52, 0.014)):
        a, b = 0.03 + rng.uniform(0, 0.16), math.pi - 0.03 - rng.uniform(0, 0.16)
        points = [on(r * (1 + 0.004 * math.sin(40 * t)), t) for t in np.linspace(a, b, 160)]
        rope(points, [thick * (0.75 + 0.35 * noise.noise(Vector((i * 0.2, r * 9, 0)))) for i in range(160)], mat, 8)
    for k in range(9):  # signs of a few straight strokes each, like cut runes
        a = math.pi * (k + 0.75) / 9.5
        centre, turn = 0.68, a - math.pi / 2
        stem = rng.uniform(-0.03, 0.03)
        strokes = [((stem, -0.12), (stem, 0.12))]
        for _ in range(int(rng.integers(2, 4))):
            y = rng.uniform(-0.09, 0.11)
            strokes.append(((stem, y), (stem + rng.choice((-1, 1)) * rng.uniform(0.05, 0.085), y + rng.uniform(-0.08, 0.08))))
        for (x0, y0), (x1, y1) in strokes:
            at = lambda x, y: on(centre + y, a) + Vector((math.cos(turn), 0, math.sin(turn))) * x
            points = [at(x0 + (x1 - x0) * q, y0 + (y1 - y0) * q) for q in np.linspace(0, 1, 14)]
            rope(points, [0.0155 * (1.15 - 0.6 * q) for q in np.linspace(0, 1, 14)], mat, 8)
    for _ in range(40):  # crumbs off the broken ends
        side = rng.choice((0.0, math.pi))
        p = on(rng.uniform(0.5, 0.95), side) + Vector((rng.normal(0, 0.05), 0, rng.uniform(-0.09, 0.06)))
        bpy.ops.mesh.primitive_ico_sphere_add(radius=rng.uniform(0.004, 0.014), location=p, subdivisions=1)
        bpy.context.object.data.materials.append(mat)
    camera(2.0, from_front=True)
    shoot(out, "word", (1024, 1024), samples)


def dagger(steel, grip, lean, near):
    """A short curved blade, point up, leaning by `lean`, `near` metres before
    the other."""
    place = lambda p: Matrix.Rotation(lean, 3, "Y") @ (p + Vector((0, 0, 0.18))) + Vector((0, -near, 0))
    middle = lambda s: Vector((0.20 * s * s, 0, -0.28 + 1.02 * s))
    rows = []
    for s in np.linspace(0, 1, 200):
        wide = 0.062 * (1 + 0.55 * math.sin(math.pi * min(1, s * 1.15)) - 0.2 * s) * (1 - s ** 5) ** 0.9 + 0.0004
        nick = 0.012 * max(0, noise.noise(Vector((s * 26, 2, 0))) - 0.25)
        rows.append([place(middle(s) + Vector((d * (wide - (nick if d < 0 else 0)), -0.055 * (1 - abs(d)) * (1 - s ** 4), 0))) for d in np.linspace(-1, 1, 25)])
    sheet(rows, steel, smooth=False)
    rope([place(Vector((x, -0.02 - 0.02 * math.cos(6 * x), -0.30 - 1.2 * x * x))) for x in np.linspace(-0.13, 0.13, 20)], [0.026] * 20, steel, 12)
    hold = np.linspace(0, 1, 90)
    rope([place(Vector((-0.05 * q * q, 0, -0.32 - 0.32 * q))) for q in hold], [0.030 + 0.006 * math.sin(75 * q) for q in hold], grip, 14)
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.043, location=place(Vector((-0.055, 0, -0.67))))
    bpy.context.object.data.materials.append(steel)


def crossed(out, samples):
    world(0.22)
    sun((-0.7, -0.45, 0.75), 4.4, 14)
    sun((0.85, -0.5, 0.1), 2.0, 14)
    steel, grip = iron_skin(0.33, 0.42), iron_skin(0.8, 0.05)
    dagger(steel, grip, math.radians(47), 0.0)
    for obj in [o for o in bpy.data.objects if o.type == "MESH"]:
        obj.scale.x, obj.location.x = -obj.scale.x, -obj.location.x
    dagger(steel, grip, math.radians(47), 0.16)
    camera(2.0, from_front=True)
    shoot(out, "crossed", (1024, 1024), samples)


def reel(out, samples):
    world(0.10)
    sun((-0.5, 0.6, 0.7), 4.6, 9)
    mat, rng = tar_skin(), np.random.default_rng(67)
    for k in range(46):
        big = k < 9
        start = math.tau * k / 9 + rng.normal(0, 0.2) if big else rng.uniform(0, math.tau)
        outer = rng.uniform(0.74, 0.92) if big else rng.uniform(0.35, 0.95)
        turn = rng.uniform(1.5, 2.5) if big else rng.uniform(0.5, 1.5)
        inner = outer * (rng.uniform(0.30, 0.45) if big else rng.uniform(0.6, 0.9))
        points = []
        for q in np.linspace(0, 1, 70):  # its head outside, thrown wide
            r = outer + (inner - outer) * q ** 0.8 + 0.014 * math.sin(17 * q + k)
            a = start - turn * q
            points.append(Vector((r * math.cos(a), r * math.sin(a), 0.05 * math.sin(5 * q + k) + (0.0 if big else 0.06))))
        tapered(points, rng.uniform(0.034, 0.06) if big else rng.uniform(0.006, 0.020), mat, 0.3, k, (0.6, 0.8), 12)
    camera(2.0)
    shoot(out, "reel", (1024, 1024), samples)


def drag(out, samples):
    """The heels are near the top (+Y); it is drawn out toward -Y."""
    world(0.10)
    sun((-0.6, 0.5, 0.7), 4.6, 9)
    mat, rng = tar_skin(), np.random.default_rng(41)
    for k in range(44):
        side = -1 if k % 2 else 1
        big = k < 12
        root = Vector((side * 0.17 + rng.normal(0, 0.035), 0.80 + rng.uniform(-0.05, 0.08), 0.02))
        long = rng.uniform(1.0, 1.66) if big else rng.uniform(0.3, 1.2)
        end = root + Vector((-side * 0.06 + rng.normal(0, 0.16), -long, 0))
        sway, thick = rng.normal(0, 0.06), rng.uniform(0.028, 0.052) if big else rng.uniform(0.005, 0.016)
        points = [root.lerp(end, q) + Vector((sway * math.sin(math.pi * q) + 0.015 * math.sin(13 * q + k), 0, 0.05 * math.sin(6 * q + k))) for q in np.linspace(0, 1, 60)]
        tapered(points, thick, mat, 0.35, k, (0.5, 0.75), 12)
        if big:  # it holds on to the floor at its end
            for _ in range(3):
                way = Vector((rng.normal(0, 0.12), -rng.uniform(0.03, 0.14), 0))
                hook = [end + way * q + Vector((0, 0.06 * q * q, 0)) for q in np.linspace(0, 1, 14)]
                tapered(hook, 0.011, mat, seed=k)
    for side in (-1, 1):  # where the feet stand in it
        for _ in range(26):
            a = rng.uniform(0, math.tau)
            way = Vector((math.cos(a) * 0.13, math.sin(a) * 0.10, 0)) * rng.uniform(0.6, 1.3)
            start = Vector((side * 0.17, 0.80, 0.03))
            tapered([start + way * q for q in np.linspace(0, 1, 14)], rng.uniform(0.02, 0.05), mat, seed=a)
    camera(2.0)
    shoot(out, "drag", (1024, 1024), samples)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("names", nargs="*", metavar="NAME")
    parser.add_argument("--out", type=Path, default=Path("target/vfx-cache/told"))
    parser.add_argument("--samples", type=int, default=160)
    args = parser.parse_args(argv)
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    for name in args.names or NAMES:
        clean()
        globals()[name](args.out, args.samples)
        print("made", name)


main()
