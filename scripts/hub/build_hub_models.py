"""Build the hub's finished models from raw Meshy downloads (Blender, headless).

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_hub_models.py [-- ID ...]

Reads `assets/hub/source/meshy/*.glb` (gitignored; provenance in
`assets/hub/source/concepts/PROVENANCE.md`) and writes, for each model:

- `assets/hub/models/<id>.glb`: metres, origin at the centre of its base,
  front facing +Z (glTF), rough and non-metallic, base colour and normal map
  embedded as JPEG;
- an entry in `assets/hub/models/models.json` with its finished size, which
  the client's placement reads;
- review renders beside a 1.8 m figure in `assets/hub/source/qa/` (gitignored).

Meshy's UV islands are packed edge to edge with smeared fill between them.
At hub distances mips reach only a level or two, so the bleed stays a few
texels wide and the UVs are kept as generated (unlike the character kits).
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "assets/hub/source/meshy"
OUT = ROOT / "assets/hub/models"
QA = ROOT / "assets/hub/source/qa"

# fit: which finished dimension sets the uniform scale (Blender axes after
# import: x across, y depth, z up), and its length in metres.
MODELS = {
    "fountain": {"raw": "A1-fountain-m7.glb", "fit": ("across", 7.5), "colour": 2048},
    "arena-gate": {"raw": "A2-arena-gate.glb", "fit": ("across", 20.0), "colour": 2048},
    "colosseum-bay": {"raw": "A3-colosseum-bay.glb", "fit": ("up", 28.0), "colour": 1024,
                      "fix": "arch_backing"},
    # The arrival gate: towers well above the 7.5 m walls, full-size
    # textures (only half its atlas is stone), stone matched to the walls',
    # and its towers measured so the walls can run into them.
    "town-gate": {"raw": "A4-town-gate.glb", "fit": ("across", 24.0), "colour": 2048,
                  "normal": 2048, "match_stone": "A5-wall-segment.glb", "towers": True},
    "city-wall": {"raw": "A5-wall-segment.glb", "fit": ("up", 7.5), "colour": 1024,
                  "fix": "wall_hole"},
    "wall-tower": {"raw": "A6-wall-tower.glb", "fit": ("up", 16.0), "colour": 1024},
}
NORMAL_SIZE = 1024
ROUGHNESS = 0.9
def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def swatch(swatch_id):
    """A palette swatch (docs/palette.json) as linear RGB."""
    families = json.loads((ROOT / "docs/palette.json").read_text())["families"]
    hex_value = next(s["hex"] for f in families for s in f["swatches"] if s["id"] == swatch_id)
    return tuple(srgb_to_linear(int(hex_value[i : i + 2], 16) / 255) for i in (1, 3, 5))


# The shadowed interior seen through the colosseum's open arches.
INTERIOR = swatch("night-6")


def fix_wall_hole(obj):
    """A5: Meshy left the wall face open between the arrow slits, with an
    internal diagonal triangle (908) and a ledge (492) showing through as a
    dark wedge. Remove both and close the face with a quad whose UVs borrow
    the brickwork one hole-height below (the face is a single affine chart).
    Coordinates are the raw file's (Blender axes, before scaling)."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.faces.ensure_lookup_table()
    uv = bm.loops.layers.uv.active
    bogus = [bm.faces[908], bm.faces[492]]
    if abs(bogus[0].normal.z + 0.86) > 0.02 or abs(bogus[1].normal.z - 1.0) > 0.02:
        raise ValueError("A5 raw mesh changed: re-check the wall hole fix")
    ref = bm.faces[2296]
    (xa, za, ua), (xb, zb, ub), (xc, zc, uc) = [
        (l.vert.co.x, l.vert.co.z, l[uv].uv.copy()) for l in ref.loops
    ]
    inverse = Matrix(((xb - xa, xc - xa), (zb - za, zc - za))).inverted()

    def to_uv(x, z):
        s, t = inverse @ Vector((x - xa, z - za))
        return ua + (ub - ua) * s + (uc - ua) * t

    front = -0.098
    corners = [(-0.2195, -0.046), (0.221, -0.046), (0.221, 0.0595), (-0.2195, 0.0595)]
    verts = []
    for x, z in corners:
        vert = min(bm.verts, key=lambda v: (v.co - Vector((x, front, z))).length)
        if (vert.co - Vector((x, front, z))).length > 0.002:
            raise ValueError("A5 raw mesh changed: hole corner not found")
        verts.append(vert)
    bmesh.ops.delete(bm, geom=bogus, context="FACES_ONLY")
    face = bm.faces.new(verts)
    for loop in face.loops:
        loop[uv].uv = to_uv(loop.vert.co.x, loop.vert.co.z - 0.1045)
    bm.normal_update()
    if face.normal.y > -0.99:
        raise ValueError("A5 patch faces the wrong way")
    bm.to_mesh(obj.data)
    bm.free()


def add_arch_backing(obj):
    """A3: the arches are open right through the bay. Close them with a dark
    wall at mid-depth, a second material, so the backdrop never shows sky."""
    lo, hi = bounds(obj)
    mesh = bpy.data.meshes.new("ArchBacking")
    inset = 0.02 * (hi.x - lo.x)
    y = (lo.y + hi.y) / 2
    top = lo.z + 0.92 * (hi.z - lo.z)
    mesh.from_pydata(
        [(lo.x + inset, y, lo.z), (hi.x - inset, y, lo.z), (hi.x - inset, y, top), (lo.x + inset, y, top)],
        [],
        [(0, 1, 2, 3)],
    )
    material = bpy.data.materials.new("ArchInterior")
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*INTERIOR, 1.0)
    bsdf.inputs["Roughness"].default_value = 1.0
    mesh.materials.append(material)
    backing = bpy.data.objects.new("ArchBacking", mesh)
    bpy.context.scene.collection.objects.link(backing)
    bpy.ops.object.select_all(action="DESELECT")
    backing.select_set(True)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.join()


FIXES = {"wall_hole": fix_wall_hole, "arch_backing": add_arch_backing}

# Meshy's smart topology builds a model from separate parts, and some lie
# flush on others: two surfaces facing the same way in one plane, which
# flicker in game (z-fighting). Found as in the blender-asset-qa check:
# triangles facing the same way within FLUSH of each other that overlap.
FLUSH = 0.005
LIFT = 0.008


def coplanar_pairs(bm):
    from mathutils.bvhtree import BVHTree
    from mathutils.geometry import intersect_point_tri

    bm.faces.ensure_lookup_table()
    tree = BVHTree.FromBMesh(bm)
    pairs = set()
    for face in bm.faces:
        if face.calc_area() < 1e-8:
            continue
        corners = [v.co for v in face.verts]
        centre = face.calc_center_median()
        for point in [centre] + [centre.lerp(c, 0.6) for c in corners]:
            for _, _, index, _ in tree.find_nearest_range(point, FLUSH):
                other = bm.faces[index]
                # Neighbours count too: a point inside this face lies in a
                # neighbour only where the two fold over each other.
                if other is face:
                    continue
                if face.normal.dot(other.normal) < 0.999:
                    continue
                a, b, c = (v.co for v in other.verts[:3])
                projected = point - other.normal * other.normal.dot(point - a)
                if intersect_point_tri(projected, a, b, c):
                    pairs.add((min(face.index, other.index), max(face.index, other.index)))
    return pairs


def lift_flush_parts(obj):
    """Move the smaller part of each flush pair LIFT out along the shared
    normal, rigidly, until no pair is left. Parts are faces joined through
    edges or through vertices at the same place (Meshy splits a part's
    vertices at its UV seams, which must not tear). A pair inside one part
    lifts just that face and its seam twins. Returns the pairs found first."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.verts.ensure_lookup_table()
    parent = list(range(len(bm.verts)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    def join(a, b):
        parent[find(a)] = find(b)

    for edge in bm.edges:
        join(edge.verts[0].index, edge.verts[1].index)
    twins = {}
    for vert in bm.verts:
        twins.setdefault(tuple(round(c, 4) for c in vert.co), []).append(vert)
    twin_of = {}
    for group in twins.values():
        for vert in group:
            twin_of[vert.index] = group
        for vert in group[1:]:
            join(vert.index, group[0].index)
    members = {}
    for vert in bm.verts:
        members.setdefault(find(vert.index), []).append(vert)
    area = {}
    for face in bm.faces:
        part = find(face.verts[0].index)
        area[part] = area.get(part, 0.0) + face.calc_area()
    first = None
    moves = {}
    for _ in range(60):
        pairs = coplanar_pairs(bm)
        first = len(pairs) if first is None else first
        if not pairs:
            break
        bm.faces.ensure_lookup_table()
        push = {}
        faces = {}

        def lift_face(face, other):
            # Lift the face's corners that its partner does not share.
            shared = {twin for v in other.verts for twin in twin_of[v.index]}
            faces[face.index] = (face, shared)

        # Each pass lifts one side of a pair only: with three or more
        # surfaces stacked in one plane, a pair whose side already moves
        # waits for the next pass.
        busy = set()
        for i, j in sorted(pairs):
            fi, fj = bm.faces[i], bm.faces[j]
            pi, pj = find(fi.verts[0].index), find(fj.verts[0].index)
            if busy & {("f", i), ("f", j), ("p", pi), ("p", pj)}:
                continue
            busy |= {("f", i), ("f", j)}
            if pi != pj:
                busy |= {("p", pi), ("p", pj)}
            if pi == pj:
                # Folded within one part: lift the smaller face.
                face, other = (fi, fj) if fi.calc_area() <= fj.calc_area() else (fj, fi)
                lift_face(face, other)
                continue
            (mover, face), other = (
                ((pi, fi), fj) if (area[pi], pi) <= (area[pj], pj) else ((pj, fj), fi)
            )
            push.setdefault(mover, []).append((face, other))
        for part, found in push.items():
            # One full lift along each distinct direction the part is flush
            # in. A part flush in opposite directions (its moves cancel) or
            # still flush after a few moves lifts the faces themselves.
            normals = {tuple(round(c, 1) for c in f.normal): f.normal.copy() for f, _ in found}
            offset = sum(normals.values(), Vector()) * LIFT
            if offset.length < 0.5 * LIFT or moves.get(part, 0) >= 3:
                for face, other in found:
                    lift_face(face, other)
                continue
            moves[part] = moves.get(part, 0) + 1
            for vert in members[part]:
                vert.co += offset
        lifted = {}
        duplicates = [face for face, shared in faces.values() if set(face.verts) <= shared]
        for face, shared in faces.values():
            if face in duplicates:
                continue
            for vert in face.verts:
                if vert in shared:
                    continue
                for twin in twin_of[vert.index]:
                    lifted[twin] = face.normal * LIFT
        for vert, offset in lifted.items():
            vert.co += offset
        # A face whose corners all sit on its partner's is a duplicate.
        bmesh.ops.delete(bm, geom=duplicates, context="FACES_ONLY")
        bm.normal_update()
    left = len(coplanar_pairs(bm))
    bm.to_mesh(obj.data)
    bm.free()
    if left:
        raise ValueError(f"{obj.name}: {left} flush face pairs left after lifting")
    return first


def bounds(obj):
    bpy.context.view_layer.update()
    obj.data.update()
    pts = [obj.matrix_world @ v.co for v in obj.data.vertices]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


def stone_mask(rgb):
    """Blue-grey stone: no warmer than blue, little saturation, not dark."""
    import numpy as np

    top, low = rgb.max(axis=-1), rgb.min(axis=-1)
    saturation = (top - low) / (top + 1e-6)
    return (rgb[..., 2] >= rgb[..., 0]) & (saturation < 0.45) & (top > 0.25)


def match_stone(image, reference):
    """Give the stone in `image` the mean colour and contrast of the stone
    in `reference` (both sRGB-encoded base colours), leaving roofs, wood,
    metal and banners as painted. The mask is softened over a few texels."""
    import numpy as np

    def pixels(img):
        width, height = img.size
        data = np.empty(width * height * 4, dtype=np.float32)
        img.pixels.foreach_get(data)
        return data.reshape(height, width, 4)

    ref = pixels(reference)[..., :3]
    target_mean = ref[stone_mask(ref)].mean(axis=0)
    target_std = ref[stone_mask(ref)].std(axis=0).mean()
    data = pixels(image)
    rgb = data[..., :3]
    mask = stone_mask(rgb)
    mean = rgb[mask].mean(axis=0)
    std = rgb[mask].std(axis=0).mean()
    graded = np.clip(target_mean + (rgb - mean) * (target_std / std), 0.0, 1.0)
    weight = mask.astype(np.float32)
    for _ in range(3):
        weight = (weight + np.roll(weight, 1, 0) + np.roll(weight, -1, 0)
                  + np.roll(weight, 1, 1) + np.roll(weight, -1, 1)) / 5.0
    data[..., :3] = rgb + (graded - rgb) * weight[..., None]
    image.pixels.foreach_set(data.ravel())
    image.update()
    return [round(float(c), 3) for c in mean], round(float(std), 3)


def reference_base_colour(raw):
    """The base colour image of another raw model, loaded alongside."""
    before = set(bpy.data.images)
    bpy.ops.import_scene.gltf(filepath=str(RAW / raw))
    for obj in [o for o in bpy.context.scene.objects if o.name.startswith("Mesh") or o.type == "MESH"]:
        if obj.get("hub_model"):
            continue
        bpy.data.objects.remove(obj)
    new = [i for i in bpy.data.images if i not in before]
    colour = [i for i in new if i.colorspace_settings.name == "sRGB"]
    if len(colour) != 1:
        raise ValueError(f"{raw}: expected one colour texture, got {len(colour)}")
    return colour[0]


def measure_towers(obj):
    """The round towers of a gate: their centres' distance from the middle
    and how far their fronts stand behind the model's front (glTF axes,
    metres). Measured just above the plinth, where the towers are round."""
    lo, hi = bounds(obj)
    band = [v.co for v in obj.data.vertices
            if lo.z + 0.12 * (hi.z - lo.z) < v.co.z < lo.z + 0.24 * (hi.z - lo.z)]
    edge = 0.2 * (hi.x - lo.x)
    sides = []
    for sign in (-1, 1):
        tower = [c for c in band if c.x * sign > edge]
        radius = (max(c.y for c in tower) - min(c.y for c in tower)) / 2
        outer = max(c.x * sign for c in tower)
        sides.append((outer - radius, min(c.y for c in tower) - lo.y, radius))
    return {
        "x": round(sum(s[0] for s in sides) / 2, 3),
        "front": round(sum(s[1] for s in sides) / 2, 3),
        "radius": round(sum(s[2] for s in sides) / 2, 3),
    }


def finish_materials(obj, colour, normal=None):
    normal = normal or NORMAL_SIZE
    for material in obj.data.materials:
        tree = material.node_tree
        bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        for socket in ("Metallic", "Roughness"):
            for link in list(bsdf.inputs[socket].links):
                tree.links.remove(link)
        bsdf.inputs["Metallic"].default_value = 0.0
        if material.name != "ArchInterior":
            bsdf.inputs["Roughness"].default_value = ROUGHNESS
        for node in list(tree.nodes):
            if node.type == "SEPARATE_COLOR":
                tree.nodes.remove(node)
        for node in list(tree.nodes):
            if node.type != "TEX_IMAGE":
                continue
            if not node.outputs[0].links:
                tree.nodes.remove(node)
                continue
            target = node.outputs[0].links[0].to_node.type
            size = colour if target == "BSDF_PRINCIPLED" else normal
            if node.image.size[0] != size:
                node.image.scale(size, size)


def build(model_id, spec):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(RAW / spec["raw"]))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if len(meshes) != 1:
        raise ValueError(f"{model_id}: expected one mesh, got {len(meshes)}")
    obj = meshes[0]
    for other in [o for o in bpy.context.scene.objects if o is not obj]:
        bpy.data.objects.remove(other)
    obj.parent = None
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if "fix" in spec:
        FIXES[spec["fix"]](obj)
    axis, length = spec["fit"]
    lo, hi = bounds(obj)
    size = hi - lo
    current = {"across": max(size.x, size.y) if model_id == "fountain" else size.x, "up": size.z}[axis]
    scale = length / current
    centre = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    obj.data.transform(Matrix.Diagonal((scale, scale, scale, 1.0)) @ Matrix.Translation(-centre))
    obj.data.update()
    obj.name = model_id
    obj.data.name = model_id
    obj["hub_model"] = True
    flush = lift_flush_parts(obj)
    graded = None
    if "match_stone" in spec:
        reference = reference_base_colour(spec["match_stone"])
        material = obj.data.materials[0]
        bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        image = bsdf.inputs["Base Color"].links[0].from_node.image
        graded = match_stone(image, reference)
        bpy.data.images.remove(reference)
    towers = measure_towers(obj) if spec.get("towers") else None
    finish_materials(obj, spec["colour"], spec.get("normal"))
    lo, hi = bounds(obj)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{model_id}.glb"),
        export_format="GLB",
        use_selection=False,
        export_yup=True,
        export_apply=True,
        export_image_format="JPEG",
        export_jpeg_quality=90,
        export_materials="EXPORT",
        export_tangents=True,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
        export_extras=False,
    )
    depsgraph = bpy.context.evaluated_depsgraph_get()
    tris = obj.evaluated_get(depsgraph).to_mesh()
    tris.calc_loop_triangles()
    # glTF axes: x across, y up, z depth (front at +z).
    entry = {
        "size": [round(hi.x - lo.x, 3), round(hi.z - lo.z, 3), round(hi.y - lo.y, 3)],
        "triangles": len(tris.loop_triangles),
        "flush_pairs_lifted": flush,
        "colour": spec["colour"],
        "normal": spec.get("normal", NORMAL_SIZE),
        "source": spec["raw"],
    }
    if towers:
        entry["towers"] = towers
    if graded:
        entry["stone_graded_from"] = {"mean": graded[0], "contrast": graded[1]}
    review(model_id, obj)
    return entry


def review(model_id, obj):
    """Front three-quarter and front views beside a 1.8 m figure."""
    scene = bpy.context.scene
    figure = bpy.data.objects.new("figure", bpy.data.meshes.new("figure"))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=16, radius1=0.25, radius2=0.25, depth=1.8)
    bm.to_mesh(figure.data)
    bm.free()
    lo, hi = bounds(obj)
    figure.location = (hi.x + 1.0, lo.y, 0.9)
    scene.collection.objects.link(figure)
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x, scene.render.resolution_y = 1000, 700
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.use_nodes = True
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs[0].default_value = (0.55, 0.62, 0.72, 1)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (math.radians(45), 0, math.radians(25))
    scene.collection.objects.link(sun)
    camera = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    lo, hi = bounds(obj)
    centre = (lo + hi) / 2
    radius = (hi - lo).length / 2 + 1.0
    QA.mkdir(parents=True, exist_ok=True)
    for name, azimuth, elevation in (("front34", -35, 15), ("front", 0, 5)):
        a, e = math.radians(azimuth - 90), math.radians(elevation)
        distance = radius * 2.4
        camera.location = centre + Vector(
            (math.cos(a) * math.cos(e) * distance, math.sin(a) * math.cos(e) * distance, math.sin(e) * distance)
        )
        camera.rotation_euler = (centre - camera.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(QA / f"{model_id}-{name}.png")
        bpy.ops.render.render(write_still=True)


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    wanted = argv or list(MODELS)
    manifest_path = OUT / "models.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    for model_id in wanted:
        manifest[model_id] = build(model_id, MODELS[model_id])
        print("BUILT", model_id, json.dumps(manifest[model_id]))
    manifest_path.write_text(json.dumps(dict(sorted(manifest.items())), indent=2) + "\n")


main()
