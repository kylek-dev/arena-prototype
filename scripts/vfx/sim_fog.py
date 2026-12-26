"""Cold fog that wells off a frozen blade and sinks (ADR 0200), solved by Blender.

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/sim_fog.py -- \
        --outline OUTLINE.npy --out DIR --name calm [--resolution 200]

OUTLINE is the blade's left and right edge at even heights from its point down
to its guard, in blade lengths from its middle line. The blade stands with its
point up at z 0 to 1; its guard and grip are in the fog's way. Smoke heavier
than air (Mantaflow gas) wells out in patches that wander along the blade.
Every kept frame's density goes to NAME.npy as [frame, z, y, x], 0 to 255.

With `--puff SEED` instead of an outline: one cloud off a short piece of the
blade, let go and left to sink, curl and thin, for a flipbook (pack_fog.py).
"""
import argparse
import shutil
import sys
from pathlib import Path

import bpy
import numpy as np

# How heavy, how much spin its curls keep, how fast it thins (frames), stirring.
KINDS = {"calm": (-1.1, 0.1, 30, 0.06), "wild": (-0.9, 0.3, 32, 0.3)}
BOX = (1.5, 0.75, 2.0)
MIDDLE = (0.0, 0.0, 0.25)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--outline")
    p.add_argument("--puff", type=int)
    p.add_argument("--out", required=True)
    p.add_argument("--name", choices=list(KINDS), required=True)
    p.add_argument("--resolution", type=int, default=200)
    p.add_argument("--frames", type=int, default=150)
    p.add_argument("--skip", type=int, default=50)
    p.add_argument("--fine", type=int, default=0)
    a = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
    heavy, curl, thins, stirs = KINDS[a.name]
    puff = a.puff is not None
    if puff:  # torn finer, for it is seen alone
        heavy, curl, stirs = heavy * 0.6, 0.35, 0.5
    name = f"puff-{a.puff}" if puff else a.name
    size, middle = ((0.6, 0.4, 0.8), (0, 0, 0)) if puff else (BOX, MIDDLE)
    out = Path(a.out).resolve()
    cache = out / f"cache-{name}-{a.resolution}"
    shutil.rmtree(cache, ignore_errors=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 1, a.frames
    scene.render.fps = 24

    if puff:
        # A leaf of a strip, bent a little, its own for each seed.
        rng = np.random.default_rng(a.puff)
        u = np.linspace(0, 1, 24)
        bend = 0.03 * np.sin(u * rng.uniform(2, 5) + rng.uniform(0, 6))
        wide = 0.012 + 0.045 * np.sin(u * np.pi) ** 0.7 * (0.7 + 0.3 * np.sin(u * 9 + a.puff))
        edges, z = np.stack([bend - wide, bend + wide], 1), 0.26 - 0.3 * u
    else:
        edges = np.load(a.outline)
        z = np.linspace(1, 0, len(edges))
    n = len(edges)
    at, faces = [], []
    for (left, right), h in zip(edges, z):
        at += [(left, 0.0, h), (right, 0.0, h), (right, 0.03, h), (left, 0.03, h)]
    for k in range(n - 1):
        for j in range(4):
            faces.append((4 * k + j, 4 * k + (j + 1) % 4, 4 * k + 4 + (j + 1) % 4, 4 * k + 4 + j))
    faces += [(0, 3, 2, 1), tuple(4 * n - 4 + j for j in range(4))]
    mesh = bpy.data.meshes.new("Blade")
    mesh.from_pydata(at, [], faces)
    blade = bpy.data.objects.new("Blade", mesh)
    scene.collection.objects.link(blade)
    mod = blade.modifiers.new("Fluid", "FLUID")
    mod.fluid_type = "FLOW"
    f = mod.flow_settings
    f.flow_type, f.flow_behavior = "SMOKE", "INFLOW"
    f.smoke_color = (1, 1, 1)
    f.density, f.temperature = 0.5, 0.0
    f.surface_distance, f.volume_density = 0.6, 0.0
    patches = bpy.data.textures.new("Patches", "CLOUDS")
    patches.noise_scale, patches.noise_depth = 0.13, 2
    patches.contrast, patches.intensity = 4.5, 0.62
    f.use_texture, f.noise_texture = True, patches
    f.texture_map_type, f.texture_size = "AUTO", 1.0
    f.texture_offset = 3.7 * (a.puff or 0)
    f.keyframe_insert("texture_offset", frame=1)
    f.texture_offset += 0.011 * a.frames
    f.keyframe_insert("texture_offset", frame=a.frames)
    f.use_initial_velocity = True
    f.velocity_normal = 0.05
    if puff:
        for frame, on in ((1, True), (12, True), (13, False)):
            f.use_inflow = on
            f.keyframe_insert("use_inflow", frame=frame)

    def way(scale, where):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=12, location=where)
        o = bpy.context.object
        o.scale = scale
        bpy.ops.object.transform_apply(scale=True)
        m = o.modifiers.new("Fluid", "FLUID")
        m.fluid_type = "EFFECTOR"
        m.effector_settings.effector_type = "COLLISION"
    if not puff:
        way((0.21, 0.04, 0.045), (0, 0, -0.05))
        way((0.05, 0.05, 0.24), (0, 0, -0.27))

    bpy.ops.object.effector_add(type="TURBULENCE", location=(0, 0, 0.3 * (not puff)))
    field = bpy.context.object.field
    field.strength, field.size, field.flow, field.seed = stirs, 0.12 if puff else 0.35, 0.0, 7 + (a.puff or 0)

    bpy.ops.mesh.primitive_cube_add(size=1, location=middle)
    box = bpy.context.object
    box.scale = size
    bpy.ops.object.transform_apply(scale=True)
    mod = box.modifiers.new("Fluid", "FLUID")
    mod.fluid_type = "DOMAIN"
    d = mod.domain_settings
    d.domain_type = "GAS"
    d.cache_directory = str(cache)
    d.cache_type = "ALL"
    d.cache_frame_start, d.cache_frame_end = 1, a.frames
    d.resolution_max = a.resolution
    d.use_adaptive_domain = False
    d.alpha, d.beta = heavy, 0.0
    d.vorticity = curl
    d.use_dissolve_smoke, d.use_dissolve_smoke_log, d.dissolve_speed = True, True, thins
    d.use_adaptive_timesteps = True
    d.timesteps_max = 3
    d.time_scale = 0.8
    if a.fine > 1:
        d.use_noise = True
        d.noise_scale, d.noise_strength, d.noise_pos_scale = a.fine, 0.8, 2.0
    bpy.context.view_layer.objects.active = box
    print("bake", bpy.ops.fluid.bake_all(), flush=True)

    kept = []
    for frame in range(a.skip + 1, a.frames + 1):
        scene.frame_set(frame)
        dom = box.evaluated_get(bpy.context.evaluated_depsgraph_get()).modifiers["Fluid"].domain_settings
        x, y, zz = dom.domain_resolution
        grid = np.empty(len(dom.density_grid), np.float32)
        dom.density_grid.foreach_get(grid) if hasattr(dom.density_grid, "foreach_get") else None
        times = round((len(grid) / (x * y * zz)) ** (1 / 3))
        kept.append((grid.reshape(zz * times, y * times, x * times).clip(0, 1) * 255).astype(np.uint8))
    np.save(out / f"{name}-{a.resolution}.npy", np.stack(kept))
    print("kept", np.stack(kept).shape, float(np.mean(kept)), "largest", int(np.max(kept)), flush=True)
    shutil.rmtree(cache, ignore_errors=True)


main()
