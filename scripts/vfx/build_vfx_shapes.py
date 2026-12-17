"""Build the spell-effect mesh shapes and export them as one binary glTF.

Run headless (through the machine lock, as every Blender run on this machine):
  nice -n 10 scripts/with-lock.sh --timeout 600 -- \
    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/build_vfx_shapes.py -- \
    --out assets/vfx/shapes.glb [--blend target/vfx-review/shapes.blend]

Every shape is built from scratch with bmesh, from formulas in this file (original
work, no imported assets, no add-ons). The only randomness is the `seam` zigzag,
drawn from random.Random(SEED), so a rerun writes the same geometry.

Frames and conventions
- Coordinates are written in the GAME frame: +Y up, -Z forward, +X right, metres.
  Blender is Z-up; the glTF exporter's Y-up conversion maps Blender (x, y, z) to
  glTF (x, z, -y), so a game point (gx, gy, gz) is placed at Blender (gx, -gz, gy).
- Angles around Y use `heading`: 0 deg points to -Z (forward), +90 deg to +X (right).
  Ring, cone, shell, dome and swirl run around in that direction (clockwise seen
  from above).
- UVs: elongated shapes have U along the length (0 at the start, 1 at the end) and
  V across; the game scrolls textures along U. Closed loops repeat their seam
  vertex in the glTF (U or V = 1.0 at the seam end) so the coordinate never wraps
  back inside a face. In Blender the seam is welded and only the UVs differ, so the
  exporter splits it there and nowhere else, and normals stay smooth across it.
    crescent  U along the arc (-90 deg end -> +90 deg end), V inner edge -> outer edge
    swirl     U along the spiral bottom -> top, V lower edge -> upper edge
    ring      U around, V inner radius -> outer radius
    cone      U around, V apex -> rim.  NOTE: the length axis of the cone is V, so
              effects that scroll "outward" along a cone must scroll V, not U.
    beam      U along the tube y=0 -> y=1, V around
    seam      U along the height bottom -> top, V left edge -> right edge
    shell     U around, V bottom pole -> top pole
    pane      U along the arc (-50 deg, the -X side, -> +50 deg), V bottom -> top
    dome      U around, V base rim -> top pole
- Counts: "rings" and "segments along" count spans, not vertex rows (beam 8 spans =
  9 vertex rings; cone 6 spans from the apex; shell 12 latitude spans pole to pole;
  dome 8 spans base to pole). Crescent, swirl, ring and seam have 3 vertex rows across
  (edges plus a mid line). The crescent and seam tips are single vertices.
- Swirl: the lower edge starts at y=0 and the upper edge ends at y=1 (centre line from
  y=0.033 to y=0.967); its width is 30% at the ends and full from 25% to 75% along.
- Seen from the normal side, crescent, ring and beam UVs read unmirrored; the others
  read mirrored (U/V directions are fixed above, so this follows from them). Use a
  non-directional texture or flip U in the material if a shape needs readable text.
- Normals are analytic per corner (custom normals): outward for the curved shapes,
  +Y for crescent and ring, +Z for seam. Face winding matches them.
- Export holds POSITION, NORMAL, TEXCOORD_0 and indices only: no materials,
  tangents, colours, animations, cameras or lights. Each object and its mesh carry
  the shape name, which becomes the glTF mesh name the game looks up.
"""
import json
import math
import os
import random
import struct
import sys

import bmesh
import bpy
from mathutils import Vector

SEED = 1729
TAU = 2.0 * math.pi
MAX_TRIS = 700


# ---------------------------------------------------------------- helpers

def heading(theta):
    """Unit direction in the game XZ plane: 0 -> -Z, +pi/2 -> +X."""
    return math.sin(theta), -math.cos(theta)


def to_blender(p):
    gx, gy, gz = p
    return Vector((gx, -gz, gy))


def smoothstep(e0, e1, x):
    t = min(max((x - e0) / (e1 - e0), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def norm(v):
    length = math.sqrt(sum(c * c for c in v))
    return tuple(c / length for c in v)


class Grid:
    """A (nu+1) x (nv+1) lattice of game-frame points with UVs.

    key(i, j) names the vertex a lattice point welds to (a wrapped seam, a pole,
    an apex or a tip shares one key), so the Blender mesh has no duplicates; UVs
    stay per corner. normal(p, face_centre) is the analytic outward normal.
    """

    def __init__(self, nu, nv, pos, uv, normal, key=None):
        self.nu, self.nv = nu, nv
        self.pos, self.uv, self.normal = pos, uv, normal
        self.key = key or (lambda i, j: (i, j))


def build_mesh(name, grid):
    bm = bmesh.new()
    verts = {}
    pos_game = {}

    def vert(i, j):
        k = grid.key(i, j)
        if k not in verts:
            p = grid.pos(i, j)
            verts[k] = bm.verts.new(to_blender(p))
            pos_game[verts[k]] = p
        return verts[k]

    uv_layer = bm.loops.layers.uv.new("UVMap")
    for i in range(grid.nu):
        for j in range(grid.nv):
            corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            ring = []
            for c in corners:
                v = vert(*c)
                uv = grid.uv(*c)
                if ring and ring[-1][0] is v:
                    prev = ring[-1][1]
                    ring[-1] = (v, ((prev[0] + uv[0]) / 2, (prev[1] + uv[1]) / 2))
                    continue
                ring.append((v, uv))
            if len(ring) > 1 and ring[0][0] is ring[-1][0]:
                a, b = ring[0][1], ring[-1][1]
                ring[0] = (ring[0][0], ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2))
                ring.pop()
            if len(ring) < 3:
                continue
            face = bm.faces.new([r[0] for r in ring])
            for loop, (_, uv) in zip(face.loops, ring):
                loop[uv_layer].uv = uv
            # Wind the face so its geometric normal agrees with the analytic one.
            face.normal_update()
            centre = tuple(sum(pos_game[r[0]][k] for r in ring) / len(ring) for k in range(3))
            want = to_blender(grid.normal(centre, centre))
            if face.normal.dot(want) < 0.0:
                face.normal_flip()

    bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
    for f in bm.faces:
        f.smooth = True
    # Analytic custom normals, one per corner (apex/pole corners use the face centre).
    corner_normals = []
    for f in bm.faces:
        centre = tuple(sum(pos_game[l.vert][k] for l in f.loops) / 3.0 for k in range(3))
        for l in f.loops:
            corner_normals.append(tuple(to_blender(grid.normal(pos_game[l.vert], centre))))

    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    if me.validate(verbose=True):
        raise SystemExit(f"{name}: mesh failed validation")
    me.normals_split_custom_set(corner_normals)
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def radial_normal(p, centre):
    """Horizontal outward normal; falls back to the face centre on the axis."""
    x, _, z = p
    if math.hypot(x, z) < 1e-9:
        x, _, z = centre
    return norm((x, 0.0, z))


# ---------------------------------------------------------------- shapes

def crescent():
    segs, across = 40, 2  # 3 vertex rows: inner, middle, outer

    def width(t):
        return 0.28 * math.sin(math.pi * t)

    def pos(i, j):
        t = i / segs
        r = 1.0 - width(t) * (1.0 - j / across)
        dx, dz = heading(math.radians(-90.0 + 180.0 * t))
        return (r * dx, 0.0, r * dz)

    def key(i, j):
        return ("tip", i) if i in (0, segs) else (i, j)

    return Grid(segs, across, pos, lambda i, j: (i / segs, j / across),
                lambda p, c: (0.0, 1.0, 0.0), key)


def swirl():
    segs, across = 60, 2
    turns, r0, r1, w_max = 1.25, 1.0, 0.55, 0.22
    w_end = 0.3 * w_max

    def width(t):
        return w_max * (0.3 + 0.7 * smoothstep(0.0, 0.25, t) * smoothstep(0.0, 0.25, 1.0 - t))

    def centre_line(t):
        # Centre rises so the lower edge starts at y=0 and the upper edge ends at y=1.
        y = w_end / 2 + (1.0 - w_end) * t
        r = r0 + (r1 - r0) * t
        dx, dz = heading(TAU * turns * t)
        return r, y, dx, dz

    def pos(i, j):
        t = i / segs
        r, y, dx, dz = centre_line(t)
        return (r * dx, y + width(t) * (j / across - 0.5), r * dz)

    def normal(p, c):
        # Ribbon spans the tangent and +Y; its normal is horizontal, tangent x Y, outward.
        x, _, z = p
        theta = math.atan2(x, -z)
        # Recover the parameter from height is ambiguous across turns; the radial
        # shrink is slow, so use the helix tangent at this heading and radius.
        r = math.hypot(x, z)
        dr_dtheta = (r1 - r0) / (TAU * turns)
        sx, sz = heading(theta)
        tx, tz = math.cos(theta), math.sin(theta)  # d(heading)/dtheta
        tangent = (dr_dtheta * sx + r * tx, 0.0, dr_dtheta * sz + r * tz)
        n = (-tangent[2], 0.0, tangent[0])  # tangent x (0,1,0) = (-tz, 0, tx)
        if n[0] * sx + n[2] * sz < 0.0:
            n = (-n[0], 0.0, -n[2])
        return norm(n)

    return Grid(segs, across, pos, lambda i, j: (i / segs, j / across), normal)


def ring():
    segs, across = 64, 2  # inner, mid, outer

    def pos(i, j):
        r = 0.72 + 0.28 * j / across
        dx, dz = heading(TAU * i / segs)
        return (r * dx, 0.0, r * dz)

    return Grid(segs, across, pos, lambda i, j: (i / segs, j / across),
                lambda p, c: (0.0, 1.0, 0.0), lambda i, j: (i % segs, j))


def cone():
    segs, rings, k = 32, 6, 0.6

    def pos(i, j):
        y = j / rings
        dx, dz = heading(TAU * i / segs)
        return (k * y * dx, y, k * y * dz)

    def normal(p, c):
        hx, _, hz = radial_normal(p, c)
        return norm((hx, -k, hz))

    def key(i, j):
        return "apex" if j == 0 else (i % segs, j)

    return Grid(segs, rings, pos, lambda i, j: (i / segs, j / rings), normal, key)


def beam():
    along, sides = 8, 16

    def pos(i, j):
        dx, dz = heading(TAU * j / sides)
        return (dx, i / along, dz)

    return Grid(along, sides, pos, lambda i, j: (i / along, j / sides),
                radial_normal, lambda i, j: (i, j % sides))


def seam():
    segs, across = 32, 2  # left edge, centre, right edge
    rng = random.Random(SEED)
    # Zigzag: kinks at irregular spacing, alternating side, irregular size.
    kinks = [(0, 0.0)]
    i, side = 0, rng.choice((-1.0, 1.0))
    while True:
        i += rng.randint(2, 4)
        if i >= segs - 1:
            break
        kinks.append((i, side * rng.uniform(0.025, 0.06)))
        side = -side
    kinks.append((segs, 0.0))
    offset = []
    for n in range(segs + 1):
        for (a, oa), (b, ob) in zip(kinks, kinks[1:]):
            if a <= n <= b:
                offset.append(oa + (ob - oa) * (n - a) / (b - a))
                break
    jitter = [rng.uniform(0.82, 1.0) for _ in range(segs + 1)]
    half = [0.07 * math.sin(math.pi * n / segs) ** 0.75 * jitter[n] for n in range(segs + 1)]

    def pos(i, j):
        return (offset[i] + half[i] * (j / across * 2.0 - 1.0), i / segs, 0.0)

    def key(i, j):
        return ("tip", i) if i in (0, segs) else (i, j)

    return Grid(segs, across, pos, lambda i, j: (i / segs, j / across),
                lambda p, c: (0.0, 0.0, 1.0), key)


def sphere_grid(around, rings, lat0):
    """Latitude from lat0 (radians, -pi/2 is the bottom pole) up to the top pole."""

    def pos(i, j):
        lat = lat0 + (math.pi / 2 - lat0) * j / rings
        dx, dz = heading(TAU * i / around)
        return (math.cos(lat) * dx, math.sin(lat), math.cos(lat) * dz)

    def normal(p, c):
        return norm(p)

    def key(i, j):
        if j == rings:
            return "top"
        if j == 0 and lat0 <= -math.pi / 2 + 1e-12:
            return "bottom"
        return (i % around, j)

    return Grid(around, rings, pos, lambda i, j: (i / around, j / rings), normal, key)


def shell():
    return sphere_grid(24, 12, -math.pi / 2)


def dome():
    return sphere_grid(32, 8, 0.0)


def pane():
    along, up = 20, 6

    def pos(i, j):
        dx, dz = heading(math.radians(-50.0 + 100.0 * i / along))
        return (dx, -0.5 + j / up, dz)

    return Grid(along, up, pos, lambda i, j: (i / along, j / up), radial_normal)


SHAPES = {
    "crescent": crescent,
    "swirl": swirl,
    "ring": ring,
    "cone": cone,
    "beam": beam,
    "seam": seam,
    "shell": shell,
    "pane": pane,
    "dome": dome,
}


# ---------------------------------------------------------------- export + readback

def export(path):
    op = bpy.ops.export_scene.gltf
    known = {p.identifier for p in op.get_rna_type().properties}
    want = dict(
        filepath=path, export_format="GLB", use_selection=False, export_yup=True,
        export_apply=True, export_texcoords=True, export_normals=True, export_tangents=False,
        export_materials="NONE", export_vertex_color="NONE", export_all_vertex_colors=False,
        export_active_vertex_color_when_no_material=False, export_attributes=False,
        export_animations=False, export_cameras=False, export_lights=False, export_extras=False,
        export_skins=False, export_morph=False, export_image_format="NONE",
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
    )
    missing = sorted(set(want) - known)
    if missing:
        raise SystemExit(f"glTF exporter lacks options {missing}")
    result = op(**want)
    if result != {"FINISHED"}:
        raise SystemExit(f"glTF export failed: {result}")


def read_back(path):
    with open(path, "rb") as fh:
        data = fh.read()
    magic, _version, _length = struct.unpack_from("<4sII", data, 0)
    if magic != b"glTF":
        raise SystemExit("not a GLB")
    json_len, json_type = struct.unpack_from("<I4s", data, 12)
    assert json_type == b"JSON"
    gltf = json.loads(data[20:20 + json_len])
    problems = []
    for k in ("materials", "animations", "cameras", "skins", "textures", "images"):
        if gltf.get(k):
            problems.append(f"unexpected top-level {k}")
    if gltf.get("extensionsUsed"):
        problems.append(f"extensions {gltf['extensionsUsed']}")
    names = [m["name"] for m in gltf["meshes"]]
    print("glTF mesh names:", names)
    acc = gltf["accessors"]
    for m in gltf["meshes"]:
        tris = 0
        lo, hi = [math.inf] * 3, [-math.inf] * 3
        for prim in m["primitives"]:
            attrs = sorted(prim["attributes"])
            if attrs != ["NORMAL", "POSITION", "TEXCOORD_0"]:
                problems.append(f"{m['name']}: attributes {attrs}")
            if "material" in prim or prim.get("targets"):
                problems.append(f"{m['name']}: material or morph targets present")
            if prim.get("mode", 4) != 4:
                problems.append(f"{m['name']}: primitive mode {prim.get('mode')}")
            tris += acc[prim["indices"]]["count"] // 3
            pa = acc[prim["attributes"]["POSITION"]]
            lo = [min(a, b) for a, b in zip(lo, pa["min"])]
            hi = [max(a, b) for a, b in zip(hi, pa["max"])]
        if tris > MAX_TRIS:
            problems.append(f"{m['name']}: {tris} triangles > {MAX_TRIS}")
        print(f"  {m['name']:9s} tris={tris:4d}  min=({lo[0]:+.3f}, {lo[1]:+.3f}, {lo[2]:+.3f})"
              f"  max=({hi[0]:+.3f}, {hi[1]:+.3f}, {hi[2]:+.3f})")
    if sorted(names) != sorted(SHAPES):
        problems.append(f"mesh names {names} != {sorted(SHAPES)}")
    for node in gltf["nodes"]:
        for k in ("rotation", "scale", "translation", "matrix"):
            if k in node:
                problems.append(f"node {node.get('name')} has {k}")
    if problems:
        for p in problems:
            print("PROBLEM:", p)
        raise SystemExit(1)
    print("glTF readback OK")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = "assets/vfx/shapes.glb"
    blend = None
    while argv:
        a = argv.pop(0)
        if a == "--out":
            out = argv.pop(0)
        elif a == "--blend":
            blend = argv.pop(0)
        else:
            raise SystemExit(f"unknown argument {a}")
    out = os.path.abspath(out)

    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    for coll in (bpy.data.meshes, bpy.data.materials, bpy.data.cameras, bpy.data.lights):
        for block in list(coll):
            coll.remove(block)

    for name, make in SHAPES.items():
        ob = build_mesh(name, make())
        print(f"built {name}: {len(ob.data.vertices)} verts, {len(ob.data.polygons)} tris")

    os.makedirs(os.path.dirname(out), exist_ok=True)
    export(out)
    read_back(out)
    if blend:
        blend = os.path.abspath(blend)
        os.makedirs(os.path.dirname(blend), exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=blend, compress=False)
        print("saved", blend)


main()
