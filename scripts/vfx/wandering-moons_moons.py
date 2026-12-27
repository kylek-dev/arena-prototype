"""Broken moons and the dust behind them (ADR 0200, Wandering Moons).

    ~/dev/blender-5.3/blender -b --factory-startup -t 6 \
        -P scripts/vfx/wandering-moons_moons.py -- render
    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/wandering-moons_moons.py pack

`render` (Blender 5.3, Cycles) makes four lumps of moon, cratered, each with a
piece broken out, and shows which way their surface looks and how light it is
without any lamp. `pack` makes

wandering-moons-air.png  2048 x 768. Four moons in a row, 512 each: R, G which
    way the surface looks, right and up; B how light it is; alpha what is
    there. Under them a strip of dust that goes round from right to left:
    alpha how thick, B how light. The game lights the moons by it.
"""
import math
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/vfx-cache/wandering-moons"


def render():
    import bpy
    from mathutils import Vector, noise

    rng = np.random.default_rng(4)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene

    def moon(k, bite):
        """A ball with craters pushed in; `bite` broken out of it."""
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=8, radius=1)
        obj = bpy.context.object
        mesh = obj.data
        n = len(mesh.vertices)
        at = np.empty(n * 3)
        mesh.vertices.foreach_get("co", at)
        at = at.reshape(-1, 3)
        ways = at / np.linalg.norm(at, axis=1, keepdims=True)
        high = np.zeros(n)
        pale = np.full(n, 0.5)
        count = 170
        sizes = 0.055 * rng.uniform(0.01, 1, count) ** -0.45
        for size in np.sort(np.minimum(sizes, 0.42))[::-1]:
            c = rng.normal(size=3)
            c /= np.linalg.norm(c)
            d = np.arccos(np.clip(ways @ c, -1, 1)) / size
            bowl = np.where(d < 1, 1.25 * d**2.3 - 1.0, 0.25 * np.exp(-(((d - 1) / 0.3))))
            near = d < 2.5
            old = np.where(d < 1, 0.6, 0.0)
            high = np.where(near, high * (1 - old) + bowl * size * 0.36, high)
            if rng.random() < 0.25:
                pale += 0.22 * np.exp(-((d / 1.7) ** 2))
        off = Vector(rng.uniform(-30, 30, 3))
        rough = np.array([noise.fractal(Vector(w) * 5 + off, 0.6, 2.2, 7) for w in ways])
        seas = np.array([noise.noise(Vector(w) * 1.3 + off) for w in ways])
        high += 0.010 * rough
        pale += 0.16 * rough - 0.22 * np.clip(seas * 3, 0, 1)
        r = 1 + high
        # Broken: beyond a crooked plane there is nothing, and what is left
        # there is raw.
        for way, far in bite:
            way = np.array(way) / np.linalg.norm(way)
            along = np.maximum(ways @ way, 0.02)
            cut = far / along
            # The broken face is rough where it is, not along the eye's way to
            # the middle: found in a few steps.
            for _ in range(7):
                on = ways * np.minimum(cut, 1.2)[:, None]
                ragged = np.array([noise.fractal(Vector(p) * 3.1 - off, 0.75, 2.1, 7) for p in on])
                cut = 0.5 * cut + 0.5 * (far + 0.075 * ragged) / along
            broken = cut < r
            r = np.minimum(r, cut)
            pale = np.where(broken, 0.34 + 0.20 * ragged, pale)
        mesh.vertices.foreach_set("co", (ways * r[:, None]).ravel())
        layer = mesh.color_attributes.new("pale", "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", np.repeat(np.clip(pale, 0.05, 1), 4))
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        mesh.update()
        obj.location = (k * 2.4, 0, 0)
        return obj

    moons = [
        moon(0, [((0.9, -0.55, -0.55), 0.42)]),
        moon(1, [((-0.8, -0.6, 0.6), 0.55), ((0.3, -0.3, -1), 0.72)]),
        moon(2, [((0.7, -0.4, 0.9), 0.25)]),
        moon(3, [((-0.7, -0.8, -0.35), 0.50)]),
    ]
    mat = bpy.data.materials.new("Moon")
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    out = tree.nodes.new("ShaderNodeOutputMaterial")
    pale = tree.nodes.new("ShaderNodeAttribute")
    pale.attribute_name = "pale"
    # How open to the sky it is: pits are dark whatever lights it.
    sky = tree.nodes.new("ShaderNodeAmbientOcclusion")
    sky.inputs["Distance"].default_value = 0.35
    sky.samples = 32
    much = tree.nodes.new("ShaderNodeMath")
    much.operation = "MULTIPLY"
    tree.links.new(pale.outputs["Fac"], much.inputs[0])
    tree.links.new(sky.outputs["AO"], much.inputs[1])
    show = tree.nodes.new("ShaderNodeEmission")
    tree.links.new(much.outputs[0], show.inputs["Color"])
    tree.links.new(show.outputs[0], out.inputs["Surface"])
    for m in moons:
        m.data.materials.append(mat)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.location = (3.6, -9, 0)
    camera.rotation_euler = (math.pi / 2, 0, 0)
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = 9.6
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "CUDA"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "CUDA"
    scene.cycles.device = "GPU"
    scene.cycles.samples = 32
    scene.cycles.use_denoising = False
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = 4096, 1024
    scene.view_settings.view_transform = "Raw"
    settings = scene.render.image_settings
    settings.file_format, settings.color_mode, settings.color_depth = "PNG", "RGBA", "16"

    def shoot(name):
        scene.render.filepath = str(WORK / f"{name}.png")
        bpy.ops.render.render(write_still=True)

    shoot("pale")
    where = tree.nodes.new("ShaderNodeNewGeometry")
    scale = tree.nodes.new("ShaderNodeVectorMath")
    scale.operation = "MULTIPLY_ADD"
    scale.inputs[1].default_value = scale.inputs[2].default_value = (0.5, 0.5, 0.5)
    tree.links.new(where.outputs["Normal"], scale.inputs[0])
    tree.links.new(scale.outputs[0], show.inputs["Color"])
    shoot("facing")


def pack():
    from PIL import Image
    from scipy.ndimage import distance_transform_edt, gaussian_filter

    def load(name):
        return np.asarray(Image.open(WORK / f"{name}.png").convert("RGBA"), np.float32) / 255

    def small(a):
        return a.reshape(512, 2, 2048, 2, -1).mean((1, 3))

    pale, facing = load("pale"), load("facing")
    cover = facing[..., 3:]
    look = np.dstack([facing[..., 0], facing[..., 2], pale[..., 0]])
    alpha = small(cover)
    mean = small(look * cover) / np.maximum(alpha, 1e-3)
    near = distance_transform_edt(alpha[..., 0] < 0.6, return_distances=False, return_indices=True)
    mean = np.where(alpha > 0.3, mean, mean[tuple(near)])

    # Dust: fine grains in threads, thick at the right end's start, all of it
    # even along, for the game thins it.
    rng = np.random.default_rng(9)
    tall, long = 256, 2048
    y = np.linspace(-1, 1, tall)[:, None]
    threads = sum(gaussian_filter(rng.normal(size=(tall, long)), (s, s * 26), mode=("nearest", "wrap")) * s for s in (1.2, 2.5, 6))
    threads /= threads.std()
    clumps = gaussian_filter(rng.normal(size=(tall, long)), (14, 60), mode=("nearest", "wrap"))
    clumps /= clumps.std()
    grain = rng.random((tall, long)) ** 9
    grain = gaussian_filter(grain, (0.55, 0.9), mode=("nearest", "wrap"))
    grain /= grain.max()
    thick = np.exp(-((y / 0.38) ** 2)) * np.clip(0.42 + 0.3 * threads + 0.25 * clumps, 0, 1.4)
    dust = np.clip(thick * (0.42 + 1.5 * grain), 0, 1) * np.clip((1 - np.abs(y)) / 0.15, 0, 1)
    strip = np.dstack([np.full((tall, long), 0.5)] * 2 + [np.clip(0.4 + 0.9 * grain, 0, 1), dust])
    out = np.vstack([np.dstack([mean, alpha]), strip]).clip(0, 1)
    # The file is read as sRGB: stored so that it comes back as it is.
    rgb = out[..., :3]
    out[..., :3] = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-6) ** (1 / 2.4) - 0.055)
    Image.fromarray((out * 255 + 0.5).astype(np.uint8)).save(ROOT / "assets/textures/infusions/wandering-moons-air.png", optimize=True)
    # A look at it, lit from one side.
    n = mean[..., :2] * 2 - 1
    z = np.sqrt(np.clip(1 - (n**2).sum(2), 0, 1))
    lit = np.clip(n[..., 0] * 0.8 + n[..., 1] * 0.45 + z * 0.3, 0, 1) * mean[..., 2] * alpha[..., 0] + 0.02
    Image.fromarray((np.vstack([lit, dust * strip[..., 2]]).clip(0, 1) ** (1 / 2.2) * 255).astype(np.uint8)).save(WORK / "look.png")


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    WORK.mkdir(parents=True, exist_ok=True)
    render() if args[0] == "render" else pack()
