"""Build the crystals that grow on an infused blade (ADR 0200) as real geometry.

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/build_ice_crystals.py -- \
        [--out assets/vfx/ice.glb]

Six single crystals of broken ice, each its own shape: uneven sides, a point
off its axis, snapped or chipped, every edge bevelled so that it catches the
light. Original work, from formulas and fixed seeds only: a rerun writes the
same file. No rendering.

A crystal stands on the origin along the game's +Y, 1 m tall, its foot a
little below (it is sunk into the blade); `weapon_glow` sizes, places and
joins them. Normals are flat, one a face. UV: U how far up it is (0 the
foot, 1 the point), V 1 on a bevel and 0 on a face.
"""
import argparse
import json
import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

# How thick each is for its length, how many sides, how many breaks.
SHAPES = (
    ("ice_spear", 0.115, 5, 0),
    ("ice_great", 0.150, 6, 1),
    ("ice_blade", 0.170, 4, 1),
    ("ice_snapped", 0.190, 5, 2),
    ("ice_stub", 0.300, 6, 2),
    ("ice_needle", 0.080, 4, 0),
)
FOOT = -0.12
BEVEL = 0.085


def crystal(name, thick, sides, breaks, seed):
    rng = random.Random(seed)
    bm = bmesh.new()
    turns = [(k + rng.uniform(-0.3, 0.3)) / sides * 2 * math.pi for k in range(sides)]
    wide = [thick * rng.uniform(0.72, 1.15) for _ in range(sides)]
    flat = rng.uniform(0.6, 0.85)
    shoulder = rng.uniform(0.52, 0.7)
    rings = []
    for up, scale in ((FOOT, 0.82), (0.05, 1.0), (shoulder, rng.uniform(0.66, 0.86))):
        ring = []
        for a, w in zip(turns, wide):
            # The shoulder is not level: each side ends where it likes.
            z = up + (rng.uniform(-0.11, 0.11) if up == shoulder else 0.0)
            ring.append(bm.verts.new((w * scale * math.cos(a), w * scale * flat * math.sin(a), z)))
        rings.append(ring)
    point = bm.verts.new((rng.gauss(0, 0.3) * thick, rng.gauss(0, 0.3) * thick, 1.0))
    bm.faces.new(rings[0][::-1])
    for low, high in zip(rings[:-1], rings[1:]):
        for k in range(sides):
            bm.faces.new((low[k], low[(k + 1) % sides], high[(k + 1) % sides], high[k]))
    for k in range(sides):
        bm.faces.new((rings[-1][k], rings[-1][(k + 1) % sides], point))
    for _ in range(breaks):
        way = Vector((rng.gauss(0, 0.6), rng.gauss(0, 0.6), rng.uniform(0.45, 1.0))).normalized()
        at = Vector((0, 0, rng.uniform(0.68, 0.9))) + way * thick * 0.2
        cut = bmesh.ops.bisect_plane(
            bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=at, plane_no=way, clear_outer=True)
        bmesh.ops.contextual_create(bm, geom=[e for e in cut["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
    # Four corners a face at least lie in one plane before the bevel.
    bmesh.ops.connect_verts_nonplanar(bm, angle_limit=0.002, faces=bm.faces)
    before = {f for f in bm.faces}
    sharp = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > 0.2]
    made = bmesh.ops.bevel(
        bm, geom=sharp, offset=thick * BEVEL, segments=1, affect="EDGES", clamp_overlap=True)
    bevels = set(made["faces"]) - before
    top = max(v.co.z for v in bm.verts)
    for v in bm.verts:
        if v.co.z > 0:
            v.co.z /= top
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    uv = bm.loops.layers.uv.new("UVMap")
    for face in bm.faces:
        face.smooth = False
        for loop in face.loops:
            # The exporter turns V over; the game reads 1 on a bevel.
            loop[uv].uv = (max(loop.vert.co.z, 0.0), 0.0 if face in bevels else 1.0)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    open_edges = sum(1 for e in bm.edges if not e.is_manifold)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return {"name": name, "triangles": len(mesh.polygons), "open_edges": open_edges,
            "wide": round(max(math.hypot(v.co.x, v.co.y) for v in mesh.vertices), 3)}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="assets/vfx/ice.glb")
    parser.add_argument("--blend", default="")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    report = [crystal(*shape, seed=40 + k) for k, shape in enumerate(SHAPES)]
    out = Path(args.out).resolve()
    if args.blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(Path(args.blend).resolve()), copy=True)
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_yup=True, export_materials="NONE",
        export_animations=False, export_normals=True, export_texcoords=True)
    print(json.dumps({"crystals": report, "bytes": out.stat().st_size}))
    if any(r["open_edges"] for r in report):
        sys.exit("a crystal is not closed")


main()
