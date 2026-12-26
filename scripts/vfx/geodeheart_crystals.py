"""Raw amethyst growing out of rock along a blade's edge (ADR 0200, Geodeheart).

    ~/dev/blender-5.3/blender -b --factory-startup -t 6 \
        -P scripts/vfx/geodeheart_crystals.py -- render [--samples 160]
    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/geodeheart_crystals.py pack

`render` (Blender 5.3, Cycles) shows low, chunky clusters from the side, 5.6
units long and half of one high, going round without a join: their
color in a dim room, and which way each face looks. `pack` makes of the two

geodeheart-fringe.png  2048 x 512. Upper half: color, sRGB, alpha what is
    there; its bottom row is the blade's edge. Lower half: R, G which way a
    face looks, right and up; B how clear it is; the same alpha. The game
    lights them anew by it.
"""
import math
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/vfx-cache/geodeheart"
LONG, TALL = 5.6, 0.5
FOOT = 0.03


def render(samples):
    import bmesh
    import bpy
    from mathutils import Matrix, Vector

    rng = np.random.default_rng(23)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene

    def material(name, build):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        tree = mat.node_tree
        tree.nodes.clear()
        build(tree, tree.nodes.new("ShaderNodeOutputMaterial"))
        return mat

    def noise(tree, scale, detail):
        n = tree.nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        where = tree.nodes.new("ShaderNodeTexCoord")
        tree.links.new(where.outputs["Object"], n.inputs["Vector"])
        return n.outputs[0]

    def amethyst(tree, out, pale=False):
        new, link = tree.nodes.new, tree.links.new
        glass = new("ShaderNodeBsdfGlass")
        glass.inputs["IOR"].default_value = 1.54
        glass.inputs["Roughness"].default_value = 0.07
        bump = new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.12
        bump.inputs["Distance"].default_value = 0.01
        link(noise(tree, 26, 5), bump.inputs["Height"])
        link(bump.outputs[0], glass.inputs["Normal"])
        # Milky toward its foot and in veils, clear and dark at its point.
        milk = new("ShaderNodeBsdfTranslucent")
        milk.inputs["Color"].default_value = (0.66, 0.60, 0.70, 1) if pale else (0.50, 0.36, 0.62, 1)
        matt = new("ShaderNodeBsdfDiffuse")
        matt.inputs["Color"].default_value = (0.56, 0.51, 0.60, 1) if pale else (0.40, 0.29, 0.50, 1)
        both = new("ShaderNodeMixShader")
        both.inputs[0].default_value = 0.5
        link(milk.outputs[0], both.inputs[1])
        link(matt.outputs[0], both.inputs[2])
        where = new("ShaderNodeTexCoord")
        split = new("ShaderNodeSeparateXYZ")
        link(where.outputs["Generated"], split.inputs[0])
        foot = new("ShaderNodeMapRange")
        foot.inputs["From Min"].default_value, foot.inputs["From Max"].default_value = 0.75, 0.15
        foot.inputs["To Max"].default_value = 0.6 if pale else 0.42
        link(split.outputs["Z"], foot.inputs["Value"])
        veil = new("ShaderNodeMapRange")
        veil.inputs["From Min"].default_value, veil.inputs["From Max"].default_value = 0.52, 0.72
        veil.inputs["To Max"].default_value = 0.35
        link(noise(tree, 13, 6), veil.inputs["Value"])
        much = new("ShaderNodeMath")
        link(foot.outputs[0], much.inputs[0])
        link(veil.outputs[0], much.inputs[1])
        mix = new("ShaderNodeMixShader")
        link(much.outputs[0], mix.inputs[0])
        link(glass.outputs[0], mix.inputs[1])
        link(both.outputs[0], mix.inputs[2])
        link(mix.outputs[0], out.inputs["Surface"])
        deep = new("ShaderNodeVolumeAbsorption")
        deep.inputs["Color"].default_value = (0.70, 0.58, 0.82, 1) if pale else (0.42, 0.13, 0.72, 1)
        deep.inputs["Density"].default_value = 3.0 if pale else 9.0
        link(deep.outputs[0], out.inputs["Volume"])

    def stone(tree, out):
        new, link = tree.nodes.new, tree.links.new
        matt = new("ShaderNodeBsdfPrincipled")
        matt.inputs["Roughness"].default_value = 0.95
        ramp = new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].color = (0.035, 0.034, 0.036, 1)
        ramp.color_ramp.elements[1].color = (0.24, 0.225, 0.215, 1)
        link(noise(tree, 34, 9), ramp.inputs[0])
        link(ramp.outputs[0], matt.inputs["Base Color"])
        link(matt.outputs[0], out.inputs["Surface"])

    crystal, rock = material("Amethyst", amethyst), material("Rock", stone)
    light = material("Pale", lambda tree, out: amethyst(tree, out, True))

    def put(bm, name, matrix, mat, smooth=False):
        mesh = bpy.data.meshes.new(name)
        bm.to_mesh(mesh)
        bm.free()
        mesh.materials.append(mat)
        for p in mesh.polygons:
            p.use_smooth = smooth
        for k in (-1, 0, 1):
            obj = bpy.data.objects.new(f"{name}.{k}", mesh)
            obj.matrix_world = Matrix.Translation((k * LONG, 0, 0)) @ matrix
            scene.collection.objects.link(obj)

    def quartz(long, thick):
        """Six sides and a point: three broad faces and three narrow."""
        bm = bmesh.new()
        turn = (np.arange(6) + rng.uniform(-0.16, 0.16, 6)) / 6 * 2 * math.pi
        wide = thick * rng.uniform(0.84, 1.12, 6)
        neck = long * rng.uniform(0.42, 0.62)
        rings = []
        for z, s in ((-0.5 * long, 0.8), (neck, 1.0)):
            rings.append([bm.verts.new((w * s * math.cos(a), w * s * math.sin(a), z + (0 if z < 0 else (0.16 * thick * (-1) ** i + rng.normal(0, 0.07) * thick)))) for i, (a, w) in enumerate(zip(turn, wide))])
        tip = bm.verts.new((rng.normal(0, 0.14) * thick, rng.normal(0, 0.14) * thick, long))
        bm.faces.new(rings[0][::-1])
        for i in range(6):
            bm.faces.new((rings[0][i], rings[0][(i + 1) % 6], rings[1][(i + 1) % 6], rings[1][i]))
            bm.faces.new((rings[1][i], rings[1][(i + 1) % 6], tip))
        if rng.random() < 0.45:  # a chipped shoulder or point
            way = Vector((rng.normal(0, 0.6), rng.normal(0, 0.6), 1)).normalized()
            at = Vector((0, 0, long * rng.uniform(0.8, 0.95)))
            cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=at, plane_no=way, clear_outer=True)
            bmesh.ops.contextual_create(bm, geom=[e for e in cut["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=thick * 0.035, segments=1, affect="EDGES", clamp_overlap=True)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        return bm

    def lump(size):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=4, radius=size)
        from mathutils import noise as field

        off = Vector(rng.uniform(-50, 50, 3))
        for v in bm.verts:
            p = v.co / size
            v.co *= 1 + 0.34 * field.noise(p * 1.3 + off) + 0.17 * field.noise(p * 3.7 + off) + 0.10 * field.noise(p * 9 + off)
        return bm

    # Where the clusters stand, how high their greatest crystal is.
    # and whether they are pale.
    spots = [(0.95, 0.44, False), (1.24, 0.20, True), (1.9, 0.15, True), (2.35, 0.29, True), (3.88, 0.36, False), (4.12, 0.17, True), (5.0, 0.21, False)]
    count = 0
    for at, high, pale in spots:
        for j in range(int(10 + 26 * high)):
            size = 1.0 if j == 0 else rng.uniform(0.3, 0.85)
            x = at + (0 if j == 0 else rng.normal(0, 0.30 * high + 0.05))
            long = high * size * math.exp(-(((x - at) / 0.34) ** 2))
            if long < 0.05:
                continue
            thick = long * rng.uniform(0.25, 0.38)
            lean = (x - at) * 2.3 + rng.normal(0.08, 0.22)
            y = 0 if j == 0 else rng.normal(0, 0.09)
            matrix = Matrix.Translation((x, y, FOOT - 0.02)) @ Matrix.Rotation(lean, 4, "Y") @ Matrix.Rotation(-y * 3 + rng.normal(0, 0.15), 4, "X") @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z")
            put(quartz(long, thick), f"Crystal{count}", matrix, light if pale != (rng.random() < 0.2) else crystal)
            count += 1
    for k in range(420):
        x = rng.uniform(0, LONG)
        near = min(abs((x - s + LONG / 2) % LONG - LONG / 2) for s, _, _ in spots)
        if near > 0.24 * rng.uniform(0.3, 1):
            continue
        size = 0.018 + 0.075 * rng.random() ** 2.5
        put(lump(size), f"Lump{k}", Matrix.Translation((x, rng.normal(0, 0.055), FOOT - 0.035 + rng.normal(0, 0.012))), rock, True)

    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.location = (LONG / 2, -6, TALL / 2)
    camera.rotation_euler = (math.pi / 2, 0, 0)
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = LONG
    scene.collection.objects.link(camera)
    scene.camera = camera
    # A dim room with a few lit windows for the faces to show.
    for at, size, power in (((0.0, -3.0, 3.2), 1.0, 90), ((LONG + 0.4, -2.4, 1.6), 0.7, 40), ((LONG / 2, 3.0, 2.2), 2.4, 110), ((LONG / 2, -4.0, -1.0), 1.5, 14)):
        lamp = bpy.data.objects.new("Lamp", bpy.data.lights.new("Lamp", "AREA"))
        lamp.data.size, lamp.data.energy = size, power
        lamp.data.shape, lamp.data.size_y = "RECTANGLE", 3.0
        lamp.location = at
        lamp.rotation_euler = (Vector((LONG / 2, 0, 0.2)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(lamp)
    world = bpy.data.worlds.new("Room")
    scene.world = world
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.05, 0.05, 0.06, 1)

    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "CUDA"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "CUDA"
    scene.cycles.device = "GPU"
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 16
    scene.cycles.transmission_bounces = 12
    scene.cycles.sample_clamp_indirect = 6
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = 5734, 512
    scene.view_settings.view_transform = "Raw"
    settings = scene.render.image_settings
    settings.file_format, settings.color_mode, settings.color_depth = "PNG", "RGBA", "16"

    def shoot(name, count):
        scene.cycles.samples = count
        scene.render.filepath = str(WORK / f"{name}.png")
        bpy.ops.render.render(write_still=True)

    shoot("color", samples)

    def facing(tree, out):
        where = tree.nodes.new("ShaderNodeNewGeometry")
        scale = tree.nodes.new("ShaderNodeVectorMath")
        scale.operation = "MULTIPLY_ADD"
        scale.inputs[1].default_value = scale.inputs[2].default_value = (0.5, 0.5, 0.5)
        lit = tree.nodes.new("ShaderNodeEmission")
        tree.links.new(where.outputs["Normal"], scale.inputs[0])
        tree.links.new(scale.outputs[0], lit.inputs["Color"])
        tree.links.new(lit.outputs[0], out.inputs["Surface"])

    def what(value):
        def build(tree, out):
            lit = tree.nodes.new("ShaderNodeEmission")
            lit.inputs["Color"].default_value = (value, value, value, 1)
            tree.links.new(lit.outputs[0], out.inputs["Surface"])

        return build

    scene.cycles.use_denoising = False
    layer = bpy.context.view_layer
    layer.material_override = material("Facing", facing)
    shoot("facing", 24)
    layer.material_override = None
    for mat, value in ((crystal, 1.0), (light, 1.0), (rock, 0.0)):
        mat.node_tree.nodes.clear()
        what(value)(mat.node_tree, mat.node_tree.nodes.new("ShaderNodeOutputMaterial"))
    shoot("clear", 24)


def pack():
    from PIL import Image
    from scipy.ndimage import distance_transform_edt, gaussian_filter

    def load(name):
        return np.asarray(Image.open(WORK / f"{name}.png").convert("RGBA"), np.float32) / 255

    def small(a):
        a = a.reshape(256, 2, a.shape[1], -1).mean(1)
        return np.dstack([np.asarray(Image.fromarray(a[..., c]).resize((2048, 256), Image.BOX)) for c in range(a.shape[2])])

    color, facing, clear = (load(n) for n in ("color", "facing", "clear"))
    cover = facing[..., 3:]
    halves = []
    rgb = np.clip(color[..., :3], 0, 1)
    # Glass throws hard black and white stripes: half of that is enough.
    much = np.maximum(gaussian_filter(cover, (11, 11, 0)), 1e-3)
    rgb = 0.45 * rgb + 0.55 * gaussian_filter(rgb * cover, (11, 11, 0)) / much
    look = np.dstack([facing[..., 0], facing[..., 2], clear[..., 0]])
    alpha = small(cover)
    # The sheet's top is empty: a texture held at its end would draw it on.
    alpha *= np.clip(np.arange(256) / 6 - 0.3, 0, 1)[:, None, None]
    for k, part in enumerate((rgb, look)):
        mean = small(part * cover) / np.maximum(small(cover), 1e-3)
        # Clear texels take their neighbor's color, or edges turn black.
        near = distance_transform_edt(small(cover)[..., 0] < 0.5, return_distances=False, return_indices=True)
        mean = np.where(small(cover) > 0.02, mean, mean[tuple(near)])
        # The file is read as sRGB: both halves are stored so that they come
        # back linear.
        mean = np.where(mean <= 0.0031308, mean * 12.92, 1.055 * np.maximum(mean, 1e-6) ** (1 / 2.4) - 0.055)
        halves.append(np.dstack([mean, alpha]))
    out = np.vstack(halves).clip(0, 1)
    Image.fromarray((out * 255 + 0.5).astype(np.uint8)).save(ROOT / "assets/textures/infusions/geodeheart-fringe.png", optimize=True)
    print(out.shape, "covered", round(float(alpha.mean()), 3))


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    WORK.mkdir(parents=True, exist_ok=True)
    if args[0] == "render":
        render(int(args[args.index("--samples") + 1]) if "--samples" in args else 160)
    else:
        pack()
