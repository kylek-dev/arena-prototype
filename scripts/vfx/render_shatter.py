"""Render the `shatter` flipbook's frames in Blender 5.3 (ADR 0130).

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/render_shatter.py -- \
        [--out target/vfx-cache/shatter] [--size 1024] [--samples 40] [--frames 0-15]

A pane of dark glass, cracked from one struck point into long uneven splinters,
flies apart: each splinter is a real bevelled sliver of glass with its own path
and spin, rendered by Cycles on the processor with motion blur. It mirrors only a
black sky with a few thin bright bands, so faces stay dark and see-through and
the bevels and the flaws inside catch white lines. `make_flipbooks.py` turns the
frames (linear 16-bit PNG: brightness, and alpha where there is glass) into the game's
channels. Everything comes from the seed.
"""
import argparse
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Quaternion, Vector

FRAMES = 16


def arguments():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/vfx-cache/shatter")
    parser.add_argument("--size", type=int, default=1024)
    parser.add_argument("--samples", type=int, default=40)
    parser.add_argument("--frames", default=f"0-{FRAMES - 1}")
    parser.add_argument("--seed", type=int, default=9)
    tail = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    return parser.parse_args(tail)


def splinters(rng):
    """The cracked pane: polygons (lists of x, z), struck at (0, 0)."""
    rays = 27
    angles = np.sort((np.arange(rays) + rng.uniform(-0.42, 0.42, rays)) / rays * 2 * math.pi)
    rings = [0.0, 0.16, 0.38, 0.68, 1.0]
    points = np.zeros((rays, len(rings), 2))
    for k, a in enumerate(angles):
        reach = rng.uniform(0.35, 1.5)
        for j, r in enumerate(rings):
            radius = r * reach * (1 + (rng.uniform(-0.28, 0.28) if 0 < j else 0))
            bend = a + rng.normal(0, 0.05) * (j > 0)
            points[k, j] = radius * math.cos(bend), radius * math.sin(bend)
    out = []
    for k in range(rays):
        n = (k + 1) % rays
        j = 0
        while j < len(rings) - 1:
            # Splinters run along the crack: often two or three rings long.
            span = min(int(rng.choice([1, 2, 3], p=[0.25, 0.4, 0.35])), len(rings) - 1 - j)
            a, b = points[k, j], points[k, j + span]
            c, d = points[n, j + span], points[n, j]
            if rng.uniform() < 0.22 and j > 0:
                pass  # a gap: that piece went to dust
            elif j == 0:
                out.append([a, b, c])
            elif rng.uniform() < 0.7:
                # Split into two slivers along a slanting line.
                t = rng.uniform(0.15, 0.85)
                e = b + (c - b) * t
                out.append([a, b, e])
                out.append([a, e, c, d])
            else:
                out.append([a, b, c, d])
            j += span
    return out


def glass(name, face, low, high, peak, floor, flaws):
    """Dark glass without the noise of real refraction: it mirrors a black
    sky crossed by thin bright bands (worked out from the mirrored
    direction), over a pane `face` opaque."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new
    out = new("ShaderNodeOutputMaterial")
    # Flaws: shallow curved ridges, as in split ice.
    coords = new("ShaderNodeTexCoord")
    ridges = new("ShaderNodeTexNoise")
    ridges.inputs["Scale"].default_value = 2.2
    ridges.inputs["Detail"].default_value = 0.6
    ridges.inputs["Distortion"].default_value = 2.2
    bump = new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = flaws
    bump.inputs["Distance"].default_value = 0.08
    link(coords.outputs["Object"], ridges.inputs["Vector"])
    link(ridges.outputs[0], bump.inputs["Height"])
    # The direction mirrored in the ridged face.
    look = new("ShaderNodeNewGeometry")
    mirror = new("ShaderNodeVectorMath")
    mirror.operation = "REFLECT"
    link(look.outputs["Incoming"], mirror.inputs[0])
    link(bump.outputs["Normal"], mirror.inputs[1])
    bands = new("ShaderNodeTexWave")
    bands.inputs["Scale"].default_value = 0.8
    bands.inputs["Distortion"].default_value = 2.5
    bands.inputs["Detail"].default_value = 1.0
    link(mirror.outputs[0], bands.inputs["Vector"])
    ramp = new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "EASE"
    ramp.color_ramp.elements[0].position = low
    ramp.color_ramp.elements[0].color = (floor, floor, floor, 1)
    ramp.color_ramp.elements[1].position = high
    ramp.color_ramp.elements[1].color = (peak, peak, peak, 1)
    link(bands.outputs[0], ramp.inputs["Fac"])
    glow = new("ShaderNodeEmission")
    link(ramp.outputs["Color"], glow.inputs["Color"])
    clear = new("ShaderNodeBsdfTransparent")
    mix = new("ShaderNodeMixShader")
    # Opaque where it shines, see-through where it is dark.
    solid = new("ShaderNodeMapRange")
    solid.inputs["From Min"].default_value = 0.0
    solid.inputs["From Max"].default_value = 0.6
    solid.inputs["To Min"].default_value = face
    solid.inputs["To Max"].default_value = 1.0
    link(ramp.outputs["Color"], solid.inputs["Value"])
    link(solid.outputs[0], mix.inputs[0])
    link(clear.outputs[0], mix.inputs[1])
    link(glow.outputs[0], mix.inputs[2])
    link(mix.outputs[0], out.inputs["Surface"])
    return mat


def build(rng):
    panes = glass("Pane", 0.5, 0.72, 1.0, 0.6, 0.01, 0.16)
    edges = glass("Edge", 0.85, 0.2, 0.75, 1.0, 0.2, 0.05)
    for index, outline in enumerate(splinters(rng)):
        outline = [Vector((p[0], 0, p[1])) for p in outline]
        centre = sum(outline, Vector()) / len(outline)
        thick = rng.uniform(0.04, 0.075)
        mesh = bpy.data.meshes.new(f"Splinter{index}")
        bm = bmesh.new()
        # Wedge-shaped: thinner at the far end, so no two faces are parallel.
        front = [bm.verts.new((p - centre) * 0.97 + Vector((0, -thick * rng.uniform(0.2, 0.7), 0))) for p in outline]
        back = [bm.verts.new((p - centre) * rng.uniform(0.9, 1.0) + Vector((0, thick * rng.uniform(0.2, 0.7), 0))) for p in outline]
        bm.faces.new(front)
        bm.faces.new(back[::-1])
        n = len(outline)
        for i in range(n):
            bm.faces.new((front[i], back[i], back[(i + 1) % n], front[(i + 1) % n]))
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=0.016, segments=1, affect="EDGES",
                        clamp_overlap=True, material=1)
        bm.to_mesh(mesh)
        bm.free()
        mesh.materials.append(panes)
        mesh.materials.append(edges)
        obj = bpy.data.objects.new(mesh.name, mesh)
        bpy.context.collection.objects.link(obj)

        radial = Vector((centre.x, 0, centre.z))
        far = radial.length
        push = radial.normalized() if far > 1e-4 else Vector((1, 0, 0))
        push = (push + Vector((rng.normal(0, 0.16), rng.normal(-0.25, 0.4), rng.normal(0, 0.16)))).normalized()
        speed = rng.uniform(0.08, 1.1)
        axis = Vector(rng.normal(0, 1, 3)).normalized()
        spin = rng.uniform(0.4, 2.4) * rng.choice([-1, 1])
        small = rng.uniform(0.75, 1.0)
        obj.rotation_mode = "QUATERNION"
        for frame in range(-1, FRAMES + 1):
            # Thrown hard, then held by the air.
            t = max(frame + 0.35, 0.0) / FRAMES
            gone = (1 - math.exp(-2.6 * t)) / 0.926
            obj.location = centre * 0.5 + push * speed * gone * 1.05 + Vector((0, 0, -0.14 * t * t))
            obj.rotation_quaternion = Quaternion(axis, spin * gone)
            shrink = small * (0.62 + 0.2 * min(1, t * 4)) * (1 - 0.5 * max(0, t - 0.4))
            obj.scale = (shrink,) * 3
            for path in ("location", "rotation_quaternion", "scale"):
                obj.keyframe_insert(path, frame=frame)


def main():
    args = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    rng = np.random.default_rng(args.seed)
    build(rng)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.location = (0, -9, -0.12)
    camera.rotation_euler = (math.pi / 2, 0, 0)
    camera.data.lens_unit = "FOV"
    camera.data.angle = 2 * math.atan(2.0 / 9)
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = args.samples
    scene.cycles.use_denoising = False
    scene.cycles.seed = 1
    scene.cycles.transparent_max_bounces = 32
    scene.render.film_transparent = True
    scene.render.use_motion_blur = True
    scene.render.motion_blur_shutter = 0.7
    scene.render.resolution_x = scene.render.resolution_y = args.size
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "16"
    first, last = (int(v) for v in (args.frames.split("-") * 2)[:2])
    for frame in range(first, last + 1):
        scene.frame_set(frame)
        scene.render.filepath = str(Path(args.out).resolve() / f"{frame:02}.png")
        bpy.ops.render.render(write_still=True)


main()
