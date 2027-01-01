"""Build the wall of bone that Ossuary raises (ADR 0232) from two raw models.

    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/build_bone_wall.py

Reads `assets/vfx/source/bone-wall-a.glb` and `bone-wall-b.glb` (gitignored;
provenance in `assets/provenance/spell-effects.md`): two free-standing
segments of packed bones. Each is fitted to the box the rules stop bodies at
(3 m high, 0.6 m thick, its own width along the wall), reduced with
meshoptimizer, given UVs of its own, and its colour, shade and relief are
baked back on. Writes

- `assets/vfx/bone-wall.glb`: for each segment (`a`, `b`) a mesh whole
  (`a-0`), cracked (`a-1`) and broken open (`a-2`), and the pieces it falls
  into (`a-p00`...), and two loose bones (`bone-long`, `bone-rib`) for its
  joins and its top; the segments and pieces all in the segment's own space: along x, up y, its foot
  sunk a little under the floor;
- `assets/vfx/bone-wall.json`: each segment's width, and its pieces' middles;
- `assets/textures/scenery/bone-wall.jpg` and `bone-wall-normal.jpg`: the two
  segments side by side, over a strip of the earth inside them.

What is missing from a broken wall shows the packed earth of its core, never
the other side: the wall stops sight until it falls.
"""

import json
import math
import random
import subprocess
import sys
import tempfile
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets/vfx/source"
OUT = ROOT / "assets/vfx/bone-wall.glb"
DATA = ROOT / "assets/vfx/bone-wall.json"
TEXTURE = ROOT / "assets/textures/scenery/bone-wall.jpg"
NORMAL = ROOT / "assets/textures/scenery/bone-wall-normal.jpg"

GLTFPACK = ["npx", "--yes", "gltfpack@1.3.0"]
HEIGHT = 3.0
THICK = 0.6
SUNK = 0.1
TRIANGLES = 7000
# A segment's share of the sheet, in pixels: its front, back and two ends
# beside each other, its top over them.
WIDE, TALL = 1792, 1488
# The share of each tile's height, at its foot, that is the core's earth.
EARTH = 0.1
REACH = 0.05
# How dark the baked hollows are, and the whole: the sun here is strong.
SHADE = 0.85
TONE = 1.0
# How much of the second segment's own colour gives way to the first's.
MATCHED = 0.85

# What is broken out, by stage: (along, up, size, side) of each bite in
# metres; side 0 goes through the top from both sides.
BITES = {
    "a": [
        [(0.30, 1.75, 0.36, -1), (-0.38, 1.05, 0.30, 1), (-0.62, 2.95, 0.42, 0)],
        [(-0.45, 0.95, 0.40, -1), (0.42, 2.05, 0.42, 1), (0.25, 2.98, 0.55, 0), (-0.10, 2.25, 0.34, -1),
         (-0.20, 1.60, 0.36, 1)],
    ],
    "b": [
        [(-0.30, 1.35, 0.36, -1), (0.32, 2.10, 0.32, 1), (0.55, 2.95, 0.40, 0)],
        [(0.35, 2.20, 0.42, -1), (-0.30, 1.20, 0.42, 1), (-0.35, 3.0, 0.60, 0), (0.30, 0.75, 0.32, -1),
         (0.25, 1.15, 0.30, 1)],
    ],
}


def only(obj):
    for other in bpy.context.scene.objects:
        other.select_set(other is obj)
    bpy.context.view_layer.objects.active = obj


def imported(path):
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.context.scene.objects if o not in before]
    obj = next(o for o in new if o.type == "MESH")
    world = obj.matrix_world.copy()
    obj.parent = None
    obj.matrix_world = world
    only(obj)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for other in new:
        if other is not obj:
            bpy.data.objects.remove(other)
    return obj


def fit(obj):
    """Scales the segment to the wall's box; its width along the wall."""
    mesh = obj.data
    at = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", at)
    at = at.reshape(-1, 3)
    low, high = at.min(0), at.max(0)
    tall = high[2] - low[2]
    # The body: clear of the mound at its foot and the loose ends on top.
    body = at[(at[:, 2] > low[2] + 0.3 * tall) & (at[:, 2] < low[2] + 0.85 * tall)]
    left, right = np.percentile(body[:, 0], [0.5, 99.5])
    front, back = np.percentile(body[:, 1], [2, 98])
    grow = (HEIGHT + SUNK + 0.06) / tall
    at[:, 0] = (at[:, 0] - (left + right) / 2) * grow
    at[:, 1] = (at[:, 1] - (front + back) / 2) * THICK / (back - front)
    at[:, 2] = (at[:, 2] - low[2]) * grow - SUNK
    width = (right - left) * grow
    # The mound spreads less: what stops a body is the box.
    for axis, half in ((0, width / 2), (1, THICK / 2)):
        over = np.abs(at[:, axis]) - half
        at[:, axis] = np.where(over > 0, np.sign(at[:, axis]) * (half + over * 0.35), at[:, axis])
    mesh.vertices.foreach_set("co", at.ravel())
    mesh.update()
    print(f"FIT {obj.name}: width {width:.2f} m, deepest {np.abs(at[:, 1]).max():.2f}")
    return float(width)


def reduced(obj, name):
    triangles = sum(len(p.vertices) - 2 for p in obj.data.polygons) if len(obj.data.polygons) < 10 else len(obj.data.loops) // 3
    with tempfile.TemporaryDirectory() as folder:
        high, low = f"{folder}/high.glb", f"{folder}/low.glb"
        only(obj)
        bpy.ops.export_scene.gltf(filepath=high, export_format="GLB", use_selection=True,
                                  export_materials="NONE", export_texcoords=False, export_normals=False)
        subprocess.run([*GLTFPACK, "-i", high, "-o", low, "-si", f"{TRIANGLES / triangles:.7f}", "-sa", "-noq"],
                       check=True, cwd=folder)
        small = imported(low)
    small.name = name
    small.data.materials.clear()
    only(small)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=1e-4)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.shade_smooth()
    print(f"REDUCED {name}: {len(small.data.polygons)} triangles")
    return small


def gpu():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "CUDA"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "CUDA"
    scene.cycles.device = "GPU" if any(d.use for d in prefs.devices) else "CPU"
    print("DEVICE", scene.cycles.device)


def baked(high, low):
    """The source's colour, shade and relief on the reduced one's UVs."""
    scene = bpy.context.scene
    material = bpy.data.materials.new("bake")
    material.use_nodes = True
    tree = material.node_tree
    low.data.materials.append(material)
    low.visible_diffuse = low.visible_shadow = low.visible_glossy = False
    bake = scene.render.bake
    bake.use_selected_to_active = True
    bake.cage_extrusion = REACH
    bake.max_ray_distance = 2 * REACH
    bake.margin = 12
    scene.world = scene.world or bpy.data.worlds.new("world")
    scene.world.light_settings.distance = 0.3
    for other in scene.objects:
        other.select_set(other in (high, low))
    bpy.context.view_layer.objects.active = low
    made = {}
    for kind, samples in (("DIFFUSE", 4), ("AO", 48), ("NORMAL", 4)):
        image = bpy.data.images.new(kind, WIDE, TALL, alpha=False, float_buffer=kind != "DIFFUSE")
        if kind != "DIFFUSE":
            image.colorspace_settings.name = "Non-Color"
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        tree.nodes.active = node
        scene.cycles.samples = samples
        if kind == "DIFFUSE":
            bake.use_pass_direct = bake.use_pass_indirect = False
            bake.use_pass_color = True
        bpy.ops.object.bake(type=kind, use_clear=True)
        pixels = np.empty(WIDE * TALL * 4, np.float32)
        image.pixels.foreach_get(pixels)
        made[kind] = pixels.reshape(TALL, WIDE, 4)[:, :, :3]
        print("BAKED", kind, made[kind].mean((0, 1)))
    low.data.materials.clear()
    bake.use_selected_to_active = False
    return made


def fringe(rng, wide, tall):
    """The core's earth: dark clods, and broken ends of bone in it. Colour
    (sRGB) and height."""
    def clouds(cell):
        # Tiles along the strip, so a face may lie anywhere on it.
        gx, gy = wide // cell, tall // cell + 2
        grid = rng.random((gy, gx))
        y, x = np.mgrid[0:tall, 0:wide] / cell
        ix, iy = x.astype(int), y.astype(int)
        fx, fy = x - ix, y - iy
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        g = lambda a, b: grid[a % gy, b % gx]
        return ((g(iy, ix) * (1 - fx) + g(iy, ix + 1) * fx) * (1 - fy)
                + (g(iy + 1, ix) * (1 - fx) + g(iy + 1, ix + 1) * fx) * fy)

    height = 0.5 * clouds(48) + 0.3 * clouds(16) + 0.2 * clouds(6)
    earth = np.array([0.155, 0.125, 0.105])[None, None] * (0.45 + 1.1 * height[..., None])
    y, x = np.mgrid[0:tall, 0:wide]
    for _ in range(wide // 34):
        cx, cy = rng.random() * wide, rng.random() * tall
        r, squash, turn = rng.uniform(7, 15), rng.uniform(0.6, 1), rng.random() * math.pi
        dx = (x - cx + wide / 2) % wide - wide / 2
        dy = y - cy
        u = dx * math.cos(turn) + dy * math.sin(turn)
        v = (dy * math.cos(turn) - dx * math.sin(turn)) / squash
        d = np.hypot(u, v) / r * (0.85 + 0.3 * clouds(12))
        rim = np.clip((1 - d) * 5, 0, 1)
        marrow = np.clip((0.55 - d) * 5, 0, 1)
        bone = np.array([0.36, 0.30, 0.22]) * (0.6 + 0.5 * height[..., None])
        inside = np.array([0.17, 0.12, 0.09])
        ends = bone * (1 - marrow[..., None]) + inside * marrow[..., None]
        earth = earth * (1 - rim[..., None]) + ends * rim[..., None]
        height = height * (1 - rim) + (0.9 - 0.6 * marrow) * rim
    return earth, height


def write_textures(bakes):
    rng = np.random.default_rng(232)
    foot = int(round(TALL * EARTH))
    sheet = np.zeros((TALL, 2 * WIDE, 3), np.float32)
    first = None
    for n, made in enumerate(bakes):
        # Blender hands the colour's pixels back as they are stored (sRGB).
        linear = made["DIFFUSE"].clip(0, 1) ** 2.2
        mean = linear[linear.sum(-1) > 0.01].mean(0)
        first = mean if first is None else first
        linear = linear * (first / mean) ** MATCHED * TONE
        shade = np.clip(made["AO"], 0, 1) ** SHADE
        sheet[:, n * WIDE:(n + 1) * WIDE] = (linear * (0.12 + 0.88 * shade)).clip(0, 1) ** (1 / 2.2)
    earth, height = fringe(rng, 2 * WIDE, foot)
    sheet[:foot] = earth
    wide = np.concatenate([made["NORMAL"] for made in bakes], 1)
    dy, dx = np.gradient(height * 5)
    bumps = np.stack([-dx, -dy, np.ones_like(dx)], -1)
    wide[:foot] = bumps / np.linalg.norm(bumps, axis=-1, keepdims=True) * 0.5 + 0.5
    # The relief at half the size.
    wide = wide.reshape(TALL // 2, 2, WIDE, 2, 3).mean((1, 3))
    for pixels, path, quality in ((sheet, TEXTURE, 90), (wide, NORMAL, 90)):
        h, w, _ = pixels.shape
        image = bpy.data.images.new(path.stem, w, h, alpha=False)
        # As data: what is given is what is stored.
        image.colorspace_settings.name = "Non-Color"
        image.pixels.foreach_set(np.concatenate([pixels, np.ones((h, w, 1), np.float32)], -1).astype(np.float32).ravel())
        image.file_format = "JPEG"
        image.filepath_raw = str(path)
        image.save(quality=quality)
        print("WROTE", path, path.stat().st_size)


def unwrapped(obj, width):
    """Lays the segment out as it is seen: its front, back, ends and top, each
    looked at squarely, so its bones stay whole on the sheet (thousands of
    small scraps blur to black at a distance). Returns the faces nothing
    hides: the ones behind them take the colour of what lies before them."""
    mesh = obj.data
    layer = mesh.uv_layers.new(name="UVMap")
    gap = 0.03
    across = max(abs(v.co.x) for v in mesh.vertices) * 2 + gap
    deep = max(abs(v.co.y) for v in mesh.vertices) * 2 + gap
    low = min(v.co.z for v in mesh.vertices)
    tall = max(v.co.z for v in mesh.vertices) - low + gap
    scale = min(WIDE / (2 * across + 2 * deep), TALL * (1 - EARTH) / (tall + deep))
    print(f"SHEET {obj.name}: {scale:.0f} pixels a metre")
    bm = bmesh.new()
    bm.from_mesh(mesh)
    tree = BVHTree.FromBMesh(bm)
    bm.free()
    shown = []
    for face in mesh.polygons:
        n, c = face.normal, face.center
        if n.z > 0.75 and c.z > HEIGHT - 0.45:
            side, way = "top", Vector((0, 0, 1))
        elif abs(n.x) > 0.7 and abs(c.x) > width / 2 - 0.22 and n.x * c.x > 0:
            side, way = ("right", Vector((1, 0, 0))) if n.x > 0 else ("left", Vector((-1, 0, 0)))
        elif n.y < 0:
            side, way = "front", Vector((0, -1, 0))
        else:
            side, way = "back", Vector((0, 1, 0))
        if tree.ray_cast(c + way * 0.004, way)[0] is None:
            shown.append(face.index)
        for at in face.loop_indices:
            x, y, z = mesh.vertices[mesh.loops[at].vertex_index].co
            u, v = {
                "front": (across / 2 + x, z - low),
                "back": (across * 1.5 - x, z - low),
                "right": (2 * across + deep / 2 + y, z - low),
                "left": (2 * across + deep * 1.5 - y, z - low),
                "top": (across / 2 + x, tall + deep / 2 + y),
            }[side]
            layer.data[at].uv = ((u + gap / 2) * scale / WIDE, EARTH + (v + gap / 2) * scale / TALL)
    return shown


def onto_sheet(obj, n):
    for loop in obj.data.uv_layers.active.data:
        loop.uv.x = (loop.uv.x + n) / 2


def earthen(rng, across):
    """A place on the strip of earth for something `across` metres wide, and
    how long a metre is there."""
    u = 1 / 7.5
    return rng.random() * max(1 - across * u, 0.01), u, EARTH / 0.42


def copied(obj, name):
    other = obj.copy()
    other.data = obj.data.copy()
    other.name = other.data.name = name
    bpy.context.scene.collection.objects.link(other)
    return other


def core(bm, width, bites, rng):
    """The packed earth inside, where a bite shows it."""
    uv = bm.loops.layers.uv.active
    half, deep, top = width / 2 - 0.07, 0.17, HEIGHT - 0.28
    nx, nz = 12, 20

    def at(ix, iz, side):
        x, z = -half + 2 * half * ix / nx, -SUNK + (top + SUNK) * iz / nz
        y = side * deep
        for bx, bz, size, of in bites:
            near = math.hypot(x - bx, z - bz) / size
            if of == 0 and abs(x - bx) < size * 1.2 and z > bz - size:
                z = min(z, bz - size * (0.8 - 0.35 * (x - bx) / size))
            elif of == side and near < 1:
                y -= side * 0.10 * (1 - near * near)
        push = noise.noise(Vector((x * 5, side * 3.1, z * 5))) * 0.05
        return bm.verts.new((x + push, y + side * push, z + push * 0.5))

    def face(corners):
        try:
            made = bm.faces.new(corners)
        except ValueError:
            return
        made.smooth = True
        u0, along, up = earthen(rng, 0.3)
        v0 = rng.random() * 0.25
        origin = corners[0].co
        for loop in made.loops:
            d = loop.vert.co - origin
            loop[uv].uv = (u0 + abs(d.x + d.y) * along, min((v0 + abs(d.z)) * up, EARTH * 0.98))

    grids = {side: [[at(ix, iz, side) for iz in range(nz + 1)] for ix in range(nx + 1)] for side in (-1, 1)}
    for side, grid in grids.items():
        for ix in range(nx):
            for iz in range(nz):
                ring = [grid[ix][iz], grid[ix + 1][iz], grid[ix + 1][iz + 1], grid[ix][iz + 1]]
                face(ring if side < 0 else ring[::-1])
    front, back = grids[-1], grids[1]
    for ix in range(nx):
        face([front[ix][nz], front[ix + 1][nz], back[ix + 1][nz], back[ix][nz]])
    for iz in range(nz):
        face([back[0][iz], front[0][iz], front[0][iz + 1], back[0][iz + 1]])
        face([front[nx][iz], back[nx][iz], back[nx][iz + 1], front[nx][iz + 1]])


def damaged(obj, name, width, bites, rng):
    other = copied(obj, name)
    bm = bmesh.new()
    bm.from_mesh(other.data)
    gone = []
    for face in bm.faces:
        x, y, z = face.calc_center_median()
        rough = 1 + 0.45 * noise.noise(Vector((x * 7, y * 7, z * 7)))
        for bx, bz, size, side in bites:
            if side == 0:
                hit = z > bz - size * rough * max(1 - ((x - bx) / (size * 1.3)) ** 2, 0) and abs(x - bx) < size * 1.3
            else:
                hit = y * side > 0.02 and math.hypot(x - bx, z - bz) < size * rough
            if hit:
                gone.append(face)
                break
    bmesh.ops.delete(bm, geom=gone, context="FACES")
    core(bm, width, bites, rng)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(other.data)
    bm.free()
    print(f"DAMAGED {name}: {len(gone)} faces out, {len(other.data.polygons)} left")
    return other


# A clean long bone of the first segment on the sheet, for loose ones: from
# one knuckle to the other, and across (u, u, v, v).
SHAFT = (228 / 2576, 356 / 2576, 1 - 289 / 1070, 1 - 264 / 1070)
# Half width along a long bone, its knuckles at both ends, and along a rib.
LONG = [(0.0, 0.055), (0.05, 0.085), (0.12, 0.06), (0.25, 0.036), (0.6, 0.033), (0.86, 0.052), (0.95, 0.078), (1.0, 0.05)]
# The same long bone with fewer rows, for the many in a broken side.
COARSE = [(0.0, 0.07), (0.1, 0.085), (0.28, 0.042), (0.72, 0.04), (0.92, 0.08), (1.0, 0.055)]
RIB = [(0.0, 0.045), (0.06, 0.036), (0.3, 0.028), (0.6, 0.027), (0.85, 0.022), (1.0, 0.008)]


def bone(bm, start, way, length, rng, curve=0.0, shape=LONG, around=6):
    """Adds one loose bone from `start` along `way`."""
    uv = bm.loops.layers.uv.active
    way = way.normalized()
    side = way.orthogonal().normalized()
    other = way.cross(side)
    turn, low = rng.random() * math.tau, rng.uniform(0.0, 0.1)
    bend = side * math.cos(turn) + other * math.sin(turn)
    rows = []
    for t, girth in shape:
        middle = start + way * (length * t) + bend * (curve * length * 4 * t * (1 - t))
        rough = [girth * length * rng.uniform(0.86, 1.14) for _ in range(around)]
        rows.append([bm.verts.new(middle + side * (math.cos(math.tau * i / around) * rough[i])
                                  + other * (math.sin(math.tau * i / around) * rough[i] * 0.85)) for i in range(around)])
    u0, u1, v0, v1 = SHAFT

    def face(corners):
        made = bm.faces.new([vert for vert, _, _ in corners])
        made.smooth = True
        for loop, (_, t, i) in zip(made.loops, corners):
            across = low + (0.9 - low) * (1 - abs(2 * i / around - 1))
            loop[uv].uv = (u0 + (u1 - u0) * t, v0 + (v1 - v0) * across)

    for k in range(len(rows) - 1):
        t, n = shape[k][0], shape[k + 1][0]
        for i in range(around):
            j = (i + 1) % around
            face([(rows[k][i], t, i), (rows[k][j], t, i + 1), (rows[k + 1][j], n, i + 1), (rows[k + 1][i], n, i)])
    face([(rows[0][i], 0.02, i) for i in reversed(range(around))])
    face([(rows[-1][i], 0.98, i) for i in range(around)])


def loose(name, rng, **shape):
    """A bone by itself, a metre long about its middle, along x."""
    bm = bmesh.new()
    bm.loops.layers.uv.new("UVMap")
    bone(bm, Vector((-0.5, 0, 0)), Vector((1, 0, 0)), 1.0, rng, **shape)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    made = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(made)
    return made


def heap(name, rng):
    """A metre of earth broken up along the foot: along x, its back at z 0
    in the wall, its torn front lying out on the floor."""
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    u0, along, up = earthen(rng, 1.3)
    rows, steps = [], 15
    for i in range(steps + 1):
        x = i / steps
        ends = min(1.0, 4.0 * min(x, 1 - x) + 0.25)
        out, high = rng.uniform(0.07, 0.24) * ends, rng.uniform(0.06, 0.22) * ends
        jog = rng.uniform(-0.02, 0.02)
        rows.append([bm.verts.new((x * 1.24 - 0.62 + jog * k, -y, z)) for k, (y, z) in enumerate((
            (-0.06, high), (out * 0.35, high * rng.uniform(0.7, 1.0)), (out * 0.75, high * rng.uniform(0.2, 0.6)), (out, -0.03)))])
    for i in range(steps):
        for k in range(3):
            face = bm.faces.new((rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]))
            for loop in face.loops:
                x, y, z = loop.vert.co
                loop[uv].uv = (u0 + (x + 0.62) * along, min((0.3 + y) * up, EARTH * 0.98))
    bm.normal_update()
    if sum(face.normal.z for face in bm.faces) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
    # Broken clods, each face its own.
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    made = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(made)
    return made


def cut(bm, point, normal, rng):
    """What lies before the plane, closed with a face of earth."""
    half = bm.copy()
    uv = half.loops.layers.uv.active
    geometry = half.verts[:] + half.edges[:] + half.faces[:]
    made = bmesh.ops.bisect_plane(half, geom=geometry, plane_co=point, plane_no=normal, clear_outer=True)
    edge = [v.co.copy() for v in made["geom_cut"] if isinstance(v, bmesh.types.BMVert)]
    if len(edge) < 3:
        return half
    across = normal.orthogonal().normalized()
    other = normal.cross(across)
    flat = sorted({(round((p - point).dot(across), 4), round((p - point).dot(other), 4)) for p in edge})

    def chain(points):
        out = []
        for p in points:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    hull = chain(flat) + chain(flat[::-1])
    if len(hull) < 3:
        return half
    mx, my = (sum(p[i] for p in hull) / len(hull) for i in (0, 1))
    ring = []
    for px, py in hull:
        px, py = mx + (px - mx) * 0.94, my + (py - my) * 0.94
        ring.append(half.verts.new(point + across * px + other * py))
    # A hump of earth, not a clean slice.
    middle = half.verts.new(point + across * mx + other * my + normal * rng.uniform(0.04, 0.09))
    u0, along, up = earthen(rng, 1.0)
    least = (min(p[0] for p in hull), min(p[1] for p in hull))
    for i, vert in enumerate(ring):
        face = half.faces.new((vert, ring[(i + 1) % len(ring)], middle))
        face.normal_update()
        if face.normal.dot(normal) < 0:
            face.normal_flip()
        for loop in face.loops:
            d = loop.vert.co - point
            loop[uv].uv = (u0 + (d.dot(across) - least[0]) * along,
                           min((d.dot(other) - least[1]) * up * 0.5, EARTH * 0.98))
    return half


def strewn(bm, sides, rng):
    """Bones broken off in each broken side of a piece, so none is flat."""
    for point, normal in sides:
        across = normal.orthogonal().normalized()
        other = normal.cross(across)
        near = [v.co - point for v in bm.verts if abs((v.co - point).dot(normal)) < 0.03]
        if len(near) < 3:
            continue
        spans = [(min(d.dot(way) for d in near), max(d.dot(way) for d in near)) for way in (across, other)]
        for n in range(4):
            share = ((n % 2 + rng.uniform(0.25, 0.75)) / 2, (n // 2 + rng.uniform(0.25, 0.75)) / 2)
            at = point + sum((way * (low + (high - low) * part)
                              for way, (low, high), part in zip((across, other), spans, share)), Vector())
            way = (across * rng.uniform(-1, 1) + other * rng.uniform(-1, 1)).normalized()
            way = (way + normal * rng.uniform(-0.1, 0.45)).normalized()
            length = rng.uniform(0.38, 0.62)
            bone(bm, at + normal * rng.uniform(0.02, 0.07) - way * length * 0.5, way, length, rng,
                 curve=rng.choice((0.0, 0.0, 0.15)), shape=COARSE, around=4)


def pieces(obj, letter, width, rng):
    """The segment in a dozen: three stacks, each broken four times across."""
    whole = bmesh.new()
    whole.from_mesh(obj.data)
    made, middles = [], []

    def tilted(axis):
        way = Vector(axis) + Vector((rng.uniform(-0.3, 0.3), rng.uniform(-0.25, 0.25), rng.uniform(-0.3, 0.3)))
        return way.normalized()

    # Each with the planes it was broken along.
    stacks, rest, sides = [], whole, []
    for share in (-1 / 6, 1 / 6):
        at, way = Vector((width * share + rng.uniform(-0.1, 0.1), 0, 1.5)), tilted((1, 0, 0))
        stacks.append((cut(rest, at, way, rng), [*sides, (at, way)]))
        rest, sides = cut(rest, at, -way, rng), [(at, -way)]
    stacks.append((rest, sides))
    for stack, sides in stacks:
        below = []
        for up in (0.75, 1.45, 2.2):
            at, way = Vector((0, 0, up + rng.uniform(-0.18, 0.18))), tilted((0, 0, 1))
            made.append((cut(stack, at, way, rng), [*sides, *below, (at, way)]))
            stack, below = cut(stack, at, -way, rng), [(at, -way)]
        made.append((stack, [*sides, *below]))
    out = []
    for bm, sides in made:
        if len(bm.faces) < 12:
            continue
        strewn(bm, sides, rng)
        name = f"{letter}-p{len(out):02d}"
        mesh = bpy.data.meshes.new(name)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bm.to_mesh(mesh)
        piece = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(piece)
        corners = np.array([v.co for v in mesh.vertices])
        x, y, z = (corners.min(0) + corners.max(0)) / 2
        middles.append([round(float(c), 3) for c in (x, z, -y)])
        out.append(piece)
    print(f"PIECES {letter}: {len(out)}, {sum(len(o.data.polygons) for o in out)} triangles")
    return out, middles


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    gpu()
    built, data, bakes = [], {"segments": []}, []
    for n, letter in enumerate("ab"):
        rng = random.Random(40 + n)
        high = imported(SOURCE / f"bone-wall-{letter}.glb")
        width = fit(high)
        whole = reduced(high, f"{letter}-0")
        shown = set(unwrapped(whole, width))
        seen = copied(whole, "seen")
        bm = bmesh.new()
        bm.from_mesh(seen.data)
        # The normals stay those of the whole.
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in shown], context="FACES_ONLY")
        bm.to_mesh(seen.data)
        bm.free()
        seen.data.normals_split_custom_set_from_vertices([v.normal for v in whole.data.vertices][:len(seen.data.vertices)])
        # Or it shades the source wherever it lies over it.
        whole.hide_render = True
        bakes.append(baked(high, seen))
        whole.hide_render = False
        bpy.data.objects.remove(seen)
        bpy.data.objects.remove(high)
        bpy.ops.outliner.orphans_purge(do_recursive=True)
        onto_sheet(whole, n)
        whole.data.name = f"{letter}-0"
        first, more = BITES[letter]
        built += [whole, damaged(whole, f"{letter}-1", width, first, rng),
                  damaged(whole, f"{letter}-2", width, first + more, rng)]
        broken, middles = pieces(whole, letter, width, rng)
        built += broken
        data["segments"].append({"width": round(width, 3), "pieces": middles})
    rng = random.Random(44)
    built += [loose("bone-long", rng), loose("bone-rib", rng, curve=0.22, shape=RIB),
              heap("earth", rng)]
    write_textures(bakes)
    DATA.write_text(json.dumps(data, indent=1) + "\n")
    for obj in bpy.context.scene.objects:
        obj.select_set(obj in built)
    bpy.ops.export_scene.gltf(filepath=str(OUT), export_format="GLB", use_selection=True, export_materials="NONE",
                              export_tangents=True, export_animations=False, export_yup=True)
    print("WROTE", OUT, OUT.stat().st_size)
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / "target/vfx-cache/bone-wall.blend"))


main()
sys.stdout.flush()
