"""Blood thrown and blood burst, solved by Blender's liquid (ADR 0200).

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/sim_blood.py -- \
        --name gout-a [--out target/vfx-cache/blood] [--resolution 150]

Lumps of liquid with a speed of their own are let go together in free fall:
`gout` along the line of a blade that threw them, faster toward its point;
`splash` out of one struck place. They run together, stretch into sheets and
fingers, and tear. Blender 5.3 (Mantaflow, FLIP, with skin tension and thickness). Every
frame's surface is looked at straight on: how thick the blood is there and
which way its face points, written to NAME.npz for pack_infusions.py. Seeds fixed.
"""
import argparse
import math
import shutil
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

FRAMES = 16
SHOTS = {"gout-a": ("gout", 11), "gout-b": ("gout", 23), "gout-c": ("gout", 37),
         "splash-a": ("splash", 5), "splash-b": ("splash", 8)}


def lumps(kind, seed):
    """Where each lump is, how big and how fast (m, m/s)."""
    rng = np.random.default_rng(seed)
    out = []
    fingers = 15 if kind == "gout" else 17
    for k in range(fingers):
        # Each finger is a chain, its head thrown hardest: it draws out.
        u = (k + rng.uniform(-0.35, 0.35)) / (fingers - 1)
        hard = rng.uniform(0.15, 1.0) ** 1.4 * (0.6 + 0.6 * math.sin(k * 1.9 + seed) ** 2)
        thick = rng.uniform(0.6, 1.25)
        links = 3 + int(hard > 0.4) + int(hard > 0.7)
        for j in range(links):
            f = j / (links - 1)
            if kind == "gout":
                # Off a blade swung to the right: a slanting line, bent by the arc.
                way = math.radians(74 - 62 * u + rng.normal(0, 7))
                at = [-0.17 + 0.34 * u, 0.0, -0.10 + 0.20 * u - 0.12 * (u - 0.4) ** 2]
                fast = 0.15 + 1.25 * hard * (0.25 + 0.75 * f)
                wide = 0.5 * (u - 0.5)
                speed = [fast * math.cos(way) + wide - 0.30, rng.normal(0, 0.1), fast * math.sin(way) + 0.2 * (u - 0.5) - 0.28]
            else:
                way = 2 * math.pi * u + rng.normal(0, 0.12)
                at = [0.05 * math.cos(way), 0.0, 0.05 * math.sin(way)]
                fast = 0.12 + 1.15 * hard * (0.2 + 0.8 * f)
                speed = [fast * math.cos(way), rng.normal(-0.1, 0.12), fast * math.sin(way)]
            size = (0.017 + 0.011 * rng.uniform()) * thick * (1.15 - 0.35 * f)
            at = [at[0] + 0.024 * j * math.cos(way) + rng.normal(0, 0.004), rng.normal(0, 0.014), at[2] + 0.024 * j * math.sin(way)]
            out.append((at, max(size, 0.0115), speed))
    # Loose drops ahead of it, and for a splash what stays in the middle.
    for k in range(22):
        u = rng.uniform()
        way = math.radians(80 - 74 * u) if kind == "gout" else 2 * math.pi * u
        at = [-0.17 + 0.34 * u, 0.0, -0.08 + 0.20 * u] if kind == "gout" else [0.0, 0.0, 0.0]
        far, fast = rng.uniform(0.07, 0.11), rng.uniform(0.35, 1.25)
        speed = [fast * math.cos(way), rng.normal(0, 0.1), fast * math.sin(way)]
        if kind == "gout":
            speed = [speed[0] + 0.5 * (u - 0.5) - 0.30, speed[1], speed[2] - 0.28]
        at = [at[0] + far * math.cos(way), rng.normal(0, 0.05), at[2] + far * math.sin(way)]
        out.append((at, rng.uniform(0.008, 0.015), speed))
    if kind == "splash":
        for k in range(9):
            at = rng.normal(0, 0.018, 3)
            out.append((list(at), rng.uniform(0.016, 0.026), [at[0] * 9, 0.0, at[2] * 9]))
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--name", required=True, choices=list(SHOTS))
    parser.add_argument("--out", default="target/vfx-cache/blood")
    parser.add_argument("--resolution", type=int, default=192)
    parser.add_argument("--size", type=int, default=384)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    cache = out / f"cache-{args.name}"
    shutil.rmtree(cache, ignore_errors=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 1, FRAMES
    scene.render.fps = 30
    scene.gravity = (0, 0, -0.5)
    kind, seed = SHOTS[args.name]
    for at, size, speed in lumps(kind, seed):
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=size, location=at)
        flow = bpy.context.object.modifiers.new("Fluid", "FLUID")
        flow.fluid_type = "FLOW"
        f = flow.flow_settings
        f.flow_type, f.flow_behavior = "LIQUID", "GEOMETRY"
        f.use_initial_velocity = True
        f.velocity_coord = speed
    bpy.ops.mesh.primitive_cube_add(size=1)
    box = bpy.context.object
    box.scale = (1.2, 0.6, 1.2)
    bpy.ops.object.transform_apply(scale=True)
    mod = box.modifiers.new("Fluid", "FLUID")
    mod.fluid_type = "DOMAIN"
    d = mod.domain_settings
    d.domain_type = "LIQUID"
    d.cache_directory = str(cache)
    d.cache_type = "ALL"
    d.cache_frame_start, d.cache_frame_end = 1, FRAMES
    d.resolution_max = args.resolution
    d.use_adaptive_timesteps = True
    d.timesteps_max, d.timesteps_min = 6, 2
    d.particle_number, d.particle_randomness = 3, 0.1
    d.flip_ratio = 0.95
    d.use_diffusion = True
    d.surface_tension = 0.03
    d.viscosity_base, d.viscosity_exponent = 1.0, 4
    d.use_mesh = True
    d.mesh_scale = 2
    d.mesh_particle_radius = 1.6
    d.mesh_smoothen_pos, d.mesh_smoothen_neg = 2, 1
    d.mesh_concave_upper, d.mesh_concave_lower = 3.0, 0.4
    print("bake", bpy.ops.fluid.bake_all(), flush=True)
    n = args.size
    half = 0.56
    pictures = np.zeros((FRAMES, n, n, 4), np.float32)
    for frame in range(1, FRAMES + 1):
        scene.frame_set(frame)
        shape = box.evaluated_get(bpy.context.evaluated_depsgraph_get())
        mesh = shape.to_mesh()
        tree = BVHTree.FromPolygons([v.co.copy() for v in mesh.vertices], [tuple(p.vertices) for p in mesh.polygons])
        print("frame", frame, "faces", len(mesh.polygons), flush=True)
        for j in range(n):
            for i in range(n):
                x = (2 * (i + 0.5) / n - 1) * half
                z = (1 - 2 * (j + 0.5) / n) * half
                y, thick, enter, face = -1.0, 0.0, None, None
                for _ in range(24):
                    at, normal, _, _ = tree.ray_cast(Vector((x, y, z)), Vector((0, 1, 0)))
                    if at is None:
                        break
                    if normal.y < 0:
                        enter = at.y if enter is None else enter
                        face = face or normal.copy()
                    elif enter is not None:
                        thick += at.y - enter
                        enter = None
                    y = at.y + 1e-5
                if face is not None:
                    pictures[frame - 1, j, i] = (face.x, face.z, thick, 1)
        shape.to_mesh_clear()
    np.savez_compressed(out / f"{args.name}.npz", pictures=pictures, half=half)
    shutil.rmtree(cache, ignore_errors=True)


main()
