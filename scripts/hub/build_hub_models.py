"""Build the hub's finished models from raw Meshy downloads (Blender, headless).

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_hub_models.py [-- ID ...]

Reads `assets/hub/source/meshy/*.glb` (gitignored; provenance in
`assets/hub/source/concepts/PROVENANCE.md`) and writes, for each model:

- `assets/hub/models/<id>.glb`: metres, origin at the centre of its base,
  front facing +Z (glTF), rough and non-metallic, base colour and normal map
  embedded as JPEG, and for models with `occlusion` a baked ambient
  occlusion map;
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
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "assets/hub/source/meshy"
OUT = ROOT / "assets/hub/models"
QA = ROOT / "assets/hub/source/qa"

NEW_MODELS = "../tiles/new-models/Meshy_AI_{}_20261209_{}.glb"
NEW_GRAIN = "../tiles/new-grain/Meshy_AI_{}_20261210_{}.glb"

# fit: which finished dimension sets the uniform scale (Blender axes after
# import: x across, y depth, z up), and its length in metres.
MODELS = {
    # The Realistic Cherry Maple: made by the user in the Meshy app (7.6M
    # triangles), one in each planter round the fountain, the rules'
    # planters. Reduced by meshoptimizer and its look baked back on
    # (`rebake`): edge collapse cannot reduce its tangled foliage. `base`
    # records how far its trunk and roots reach from its axis below that
    # height, which the client checks against the planter.
    "maple-tree": {"raw": "../new/meshy/Meshy_AI_Realistic_Cherry_Maple_Tree_Model_20261121_image-to-3d-texture.blend",
                   "fit": ("up", 8.5), "colour": 2048, "normal": 1024,
                   "decimate": 80000, "rebake": True, "occlusion": 1024, "base": 0.6},
    # The Wooden Training Dummy: made by the user in the Meshy app (24.5k
    # triangles), drawn in place of the hub's training enemies (the rules'
    # TRAINING_POSTS). A fighter's height; reduced by edge collapse.
    "training-dummy": {"raw": "../new/meshy/Meshy_AI_Wooden_Training_Dummy_20261204_texture.blend",
                       "fit": ("up", 2.0), "colour": 1024, "normal": 512, "decimate": 12000,
                       "occlusion": 512},
    # Planting and farm goods the user made in the Meshy app to dress the
    # town (ADR 0084), in place of code-built blobs. Hay and the hedge came
    # light and textured; the herbs, the flower box and the topiary came as
    # a full textured mesh and an untextured low-poly remesh of it, whose
    # UVs the full mesh's look is baked onto (`low`, with `rebake`).
    "hay-bale": {"front": "half", "raw": NEW_MODELS.format("Bound_Hay_Bale", "texture"), "fit": ("across", 1.1),
                 "colour": 1024, "normal": 512, "occlusion": 512},
    "hay-bales": {"front": "half", "raw": NEW_MODELS.format("Bound_Hay_Bales", "texture"), "fit": ("across", 1.5),
                  "colour": 1024, "normal": 512, "occlusion": 512},
    "hedge": {"front": "half", "raw": NEW_MODELS.format("Sunlit_Hedge", "texture"), "fit": ("across", 2.0),
              "colour": 1024, "normal": 512, "occlusion": 512},
    "herb-bundles": {"front": "half", "raw": NEW_MODELS.format("Hanging_Herb_Bundles", "texture"), "fit": ("across", 1.6),
                     "low": NEW_MODELS.format("Hanging_Herb_Bundles", "generate_low_poly"), "rebake": True, "reduce": 8000,
                     "colour": 1024, "normal": 512},
    "flower-box": {"front": "half", "raw": NEW_MODELS.format("Rustic_Garden_Bloom_Box", "texture"), "fit": ("across", 1.5),
                   "low": NEW_MODELS.format("Rustic_Garden_Bloom_Box", "generate_low_poly"), "rebake": True, "reduce": 10000,
                   "colour": 1024, "normal": 512, "occlusion": 512},
    "topiary": {"front": "half", "raw": NEW_MODELS.format("Topiary_Tower", "texture"), "fit": ("up", 1.9),
                "low": NEW_MODELS.format("Topiary_Tower", "generate_low_poly"), "rebake": True,
                "colour": 1024, "normal": 512, "occlusion": 512},
    # The user's well (Meshy, 2026-12-10, light and textured as it came).
    "well": {"front": "half", "raw": "../tiles/new-models/Meshy_AI_well_20260927_texture.glb", "fit": ("up", 2.6),
             "colour": 1024, "normal": 512, "occlusion": 512},
    # Grain sacks the user made for the carts and goods piles (ADR 0086), in
    # place of rounded boxes: full mesh plus low-poly remesh, as above.
    "grain-sack": {"front": "half", "raw": NEW_GRAIN.format("Burlap_Treasure_Sack", "texture"), "fit": ("up", 0.85),
                   "low": NEW_GRAIN.format("Burlap_Treasure_Sack", "generate_low_poly"), "rebake": True, "reduce": 5000,
                   "colour": 1024, "normal": 512, "occlusion": 512},
    "grain-sack-open": {"front": "half", "raw": NEW_GRAIN.format("Harvest_Sack", "texture"), "fit": ("across", 0.9),
                        "low": NEW_GRAIN.format("Harvest_Sack", "generate_low_poly"), "rebake": True, "reduce": 6000,
                        "colour": 1024, "normal": 512, "occlusion": 512},
    "grain-sacks": {"front": "half", "raw": NEW_GRAIN.format("Harvest_Sacks", "texture"), "fit": ("across", 1.3),
                    "low": NEW_GRAIN.format("Harvest_Sacks", "generate_low_poly"), "rebake": True, "reduce": 8000,
                    "colour": 1024, "normal": 512, "occlusion": 512},
    # The hub's stations (ADR 0193), generated with Meshy from concepts made
    # for them. They are looked at from an arm's length, so they keep their
    # own metal and roughness (`pbr`) and a 4K colour map. `glow` gives the
    # part the client moves a material of its own: the mirror's glass, and
    # what is molten in the forge. `fires` stand on the raw model (x, y, z,
    # width in finished metres). `solids` are the camera's boxes, in the
    # finished model's glTF metres.
    "mirror-of-unmaking": {"front": "half", "raw": "mirror-2-raw.glb", "fit": ("up", 4.4), "weld": True,
                           "decimate": 40000, "glow": "glass", "pbr": 1024,
                           "colour": 4096, "normal": 2048, "occlusion": 1024,
                           "solids": [[-0.9, 0.0, -0.25, 0.9, 4.4, 0.25]]},
    "soul-forge": {"front": "half", "raw": "forge-2-raw.glb", "fit": ("up", 3.3), "weld": True,
                   "decimate": 60000, "glow": "embers", "pbr": 1024,
                   "colour": 4096, "normal": 2048, "occlusion": 1024,
                   "fires": [(-0.19, -0.12, -0.2, 0.55), (0.2, 0.3, -0.2, 0.55)],
                   "solids": [[-1.71, 0.0, -0.72, 1.71, 3.3, 0.31], [-1.2, 0.0, -1.39, 1.2, 1.5, 1.04]]},
    # The Black Minster's statues and the armoured dummy (ADR 0195), made in
    # Meshy on 2026-12-24 from concepts drawn for them.
    "gargoyle": {"front": "half", "raw": "minster/gargoyle.glb", "fit": ("up", 1.5), "colour": 1024, "normal": 1024, "occlusion": 512},
    "iron-dummy": {"front": "half", "raw": "minster/iron-dummy.glb", "fit": ("up", 2.15), "colour": 1024, "normal": 1024, "occlusion": 512},
}
# The user's props came from a sunny town: each one's colour map is
# multiplied by this (linear) in its material, so they sit in the close's
# dusk without a second copy of the map (`-- --tint` sets them on the built
# models).
TINTS = {
    "maple-tree": (0.38, 0.29, 0.28),
    "training-dummy": (0.62, 0.56, 0.52),
    "hay-bale": (0.32, 0.30, 0.31),
    "hay-bales": (0.32, 0.30, 0.31),
    "grain-sack": (0.38, 0.36, 0.37),
    "grain-sack-open": (0.38, 0.36, 0.37),
    "grain-sacks": (0.38, 0.36, 0.37),
    "well": (0.24, 0.27, 0.33),
    "hedge": (0.22, 0.18, 0.20),
    "topiary": (0.22, 0.18, 0.20),
    "flower-box": (0.32, 0.28, 0.35),
    "herb-bundles": (0.33, 0.32, 0.33),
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


def weld(obj):
    """Join the vertices the glTF importer split at UV seams, so edge
    collapse cannot open the seams. UVs are per corner and stay."""
    bpy.ops.mesh.customdata_custom_splitnormals_clear()
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    for face in bm.faces:
        face.smooth = True
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def crisp(obj):
    """Edges past 35 degrees shade hard and wide faces shade flat. Edge
    collapse eats the raw mesh's small bevels, and without them the shading
    of one step would smear over the next."""
    obj.data.set_sharp_from_angle(angle=math.radians(35))
    weigh = obj.modifiers.new("weigh", "WEIGHTED_NORMAL")
    weigh.mode = "FACE_AREA_WITH_ANGLE"
    weigh.keep_sharp = True
    weigh.weight = 80
    bpy.ops.object.modifier_apply(modifier=weigh.name)


def open_uvs(obj):
    """Gives the few faces edge collapse left without area in the texture
    one pixel of it, so each has a tangent."""
    layer = obj.data.uv_layers.active.data
    for face in obj.data.polygons:
        a, b, c = (layer[i].uv for i in face.loop_indices)
        if abs((b - a).cross(c - a)) < 1e-9:
            middle = (a + b + c) / 3
            for loop, (u, v) in zip(face.loop_indices, ((0, 0), (1, 0), (0, 1))):
                layer[loop].uv = middle + Vector((u, v)) / 4096


def glow_material(obj, suffix):
    """A copy of the model's material as its second, for `glow` parts; the
    client finds it by the end of its name (`stations.rs`)."""
    material = obj.data.materials[0].copy()
    material.name = f"{obj.name}-{suffix}"
    obj.data.materials.append(material)
    return material


def glow_glass(obj):
    """The mirror's two flat faces of glass, in the raw file's axes, with
    UVs across it and up it from 0 to 1 and no texture of their own."""
    material = glow_material(obj, "glass")
    mesh = obj.data
    planes = (-0.0158, 0.0174)  # where the raw mesh has them, front and back
    panes = [p for p in mesh.polygons
             if abs(p.normal.y) > 0.97 and abs(p.center.x) < 0.26 and -0.8 < p.center.z < 0.45
             and min(abs(p.center.y - y) for y in planes) < 0.003]
    if not 20 < len(panes) < 6000:
        raise ValueError(f"the mirror's glass is {len(panes)} faces: the raw mesh changed")
    corners = [mesh.vertices[v].co for p in panes for v in p.vertices]
    low = Vector((min(c.x for c in corners), 0, min(c.z for c in corners)))
    high = Vector((max(c.x for c in corners), 0, max(c.z for c in corners)))
    layer = mesh.uv_layers.active.data
    for pane in panes:
        pane.material_index = 1
        # Each pane lies exactly in one plane, without the shading of the
        # frame round it: the glass must not ripple.
        pane.use_smooth = False
        for v in pane.vertices:
            mesh.vertices[v].co.y = min(planes, key=lambda y: abs(y - pane.center.y))
        for loop in pane.loop_indices:
            co = mesh.vertices[mesh.loops[loop].vertex_index].co
            layer[loop].uv = ((co.x - low.x) / (high.x - low.x), (co.z - low.z) / (high.z - low.z))
    tree = material.node_tree
    for node in [n for n in tree.nodes if n.type not in ("BSDF_PRINCIPLED", "OUTPUT_MATERIAL")]:
        tree.nodes.remove(node)
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*swatch("obsidian-1"), 1.0)
    bsdf.inputs["Roughness"].default_value = 0.15
    print("glass", len(panes), "faces", tuple(low), tuple(high))


def glow_embers(obj):
    """The forge's molten faces, by the colour map at each face and its
    corners, grown by one ring so no hot edge is cut."""
    import numpy

    mesh = obj.data
    bsdf = next(n for n in mesh.materials[0].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    image = bsdf.inputs["Base Color"].links[0].from_node.image
    width, height = image.size
    pixels = numpy.empty(width * height * 4, numpy.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(height, width, 4)
    uv = mesh.uv_layers.active.data

    def hot(u, v):
        r, _, b, _ = pixels[int(v % 1 * height) % height, int(u % 1 * width) % width]
        return r > 0.55 and r - b > 0.3

    molten = set()
    for face in mesh.polygons:
        points = [uv[i].uv for i in face.loop_indices]
        middle = sum(points, Vector((0.0, 0.0))) / len(points)
        tries = [middle, *(middle.lerp(p, t) for p in points for t in (0.45, 0.85))]
        if any(hot(*p) for p in tries):
            molten.add(face.index)
    glow_material(obj, "embers")
    ring = {v for i in molten for v in mesh.polygons[i].vertices}
    count = 0
    for face in mesh.polygons:
        if face.index in molten or any(v in ring for v in face.vertices):
            face.material_index = 1
            count += 1
    if not 500 < count < len(mesh.polygons) * 2 // 3:
        raise ValueError(f"the forge's embers are {count} faces: the raw mesh changed")
    print("embers", count, "faces")


GLOWS = {"glass": glow_glass, "embers": glow_embers}

# Meshy's smart topology builds a model from separate parts, and some lie
# flush on others: two surfaces facing the same way in one plane, which
# flicker in game (z-fighting). Found as in the blender-asset-qa check:
# triangles facing the same way within FLUSH of each other that overlap.
FLUSH = 0.005
LIFT = 0.008
STUBBORN = 4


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


# Faces turned into the building: open behind, covered in front. Rays
# reach this far and leave a little above the face.
INWARD_RAYS = 12
INWARD_REACH = 3.0


def turn_outward(obj):
    """Flip faces that face into the model. Smart topology meshes (C1) have
    a few loose panels wound inside out: lit from the wrong side and baked
    as fully occluded, they show as dark triangles on the plaster. A face
    whose own side is nearly all covered within INWARD_REACH while its back
    is nearly all open is turned round. Returns how many were."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    tree = BVHTree.FromBMesh(bm)
    # A fixed spread of directions about +Z, tilted onto each normal.
    golden = math.pi * (3 - math.sqrt(5))
    spread = []
    for i in range(INWARD_RAYS):
        z = 0.3 + 0.7 * (i + 0.5) / INWARD_RAYS
        r = math.sqrt(1 - z * z)
        spread.append(Vector((r * math.cos(i * golden), r * math.sin(i * golden), z)))

    def open_share(point, normal):
        turn = Vector((0, 0, 1)).rotation_difference(normal)
        start = point + normal * 0.002
        hits = sum(tree.ray_cast(start, turn @ d, INWARD_REACH)[0] is not None for d in spread)
        return 1 - hits / INWARD_RAYS

    turned = [
        face for face in bm.faces
        if face.calc_area() > 1e-6
        and open_share(face.calc_center_median(), face.normal) < 0.25
        and open_share(face.calc_center_median(), -face.normal) > 0.75
    ]
    bmesh.ops.reverse_faces(bm, faces=turned, flip_multires=False)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    if turned:
        print(f"{obj.name}: turned {len(turned)} inward faces outward")
    return len(turned)


def lift_flush_parts(obj, stubborn=False):
    """Move the smaller part of each flush pair LIFT out along the shared
    normal, rigidly, until no pair is left. Parts are faces joined through
    edges or through vertices at the same place (Meshy splits a part's
    vertices at its UV seams, which must not tear). A pair inside one part
    lifts just that face and its seam twins. Returns the pairs found first.

    With `stubborn`, a face still flush after STUBBORN lifts of its own is
    deleted instead: thin plates stacked closer than LIFT (B1's smeared
    window) otherwise push each other out of the wall pass after pass. Its
    partner lies in the same plane facing the same way, so it covers them."""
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
    face_lifts = {}
    dropped = 0
    for _ in range(60):
        pairs = coplanar_pairs(bm)
        first = len(pairs) if first is None else first
        if not pairs:
            break
        bm.faces.ensure_lookup_table()
        push = {}
        faces = {}

        doomed = set()

        def lift_face(face, other):
            # Lift the face's corners that its partner does not share.
            if stubborn and face_lifts.get(face, 0) >= STUBBORN:
                doomed.add(face)
                return
            face_lifts[face] = face_lifts.get(face, 0) + 1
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
        doomed -= set(duplicates)
        dropped += len(doomed)
        bmesh.ops.delete(bm, geom=duplicates + list(doomed), context="FACES_ONLY")
        bm.normal_update()
    remaining = coplanar_pairs(bm)
    bm.faces.ensure_lookup_table()
    where = [tuple(round(c, 2) for c in bm.faces[i].calc_center_median()) for i, _ in sorted(remaining)[:8]]
    left = len(remaining)
    bm.to_mesh(obj.data)
    bm.free()
    if left:
        raise ValueError(f"{obj.name}: {left} flush face pairs left after lifting, at {where}")
    if dropped:
        print(f"{obj.name}: deleted {dropped} stubborn flush faces")
    return first


def decimate(obj, target):
    """Reduce a dense Meshy mesh to about `target` triangles by edge
    collapse, which keeps its UVs and shapes (Meshy's own low-poly remesh
    does not)."""
    triangles = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    if triangles <= target:
        return
    modifier = obj.modifiers.new("decimate", "DECIMATE")
    modifier.decimate_type = "COLLAPSE"
    modifier.ratio = target / triangles
    modifier.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier=modifier.name)


GLTFPACK = ["npx", "--yes", "gltfpack@1.3.0"]
# How far a rebaked surface looks for the source's, in the source's units
# (before `fit`; Meshy models come about 2 units across).
REBAKE_REACH = 0.04


def rebake(obj, spec):
    """Reduce a model whose mesh edge collapse cannot touch and bake its
    look back on. A foliage mesh tangles into tens of thousands of loops
    (Blender's collapse keeps topology, so it stops early and spends what
    it can on the trunk) and Meshy's UVs cut it into tiny charts (a
    simplifier that keeps UVs stops early too). So meshoptimizer reduces the
    shape alone to `decimate` triangles, the reduced mesh gets UVs of its
    own, and its colour and normal maps are baked from the full source.
    Returns the reduced object, carrying the source's name."""
    import subprocess
    import tempfile

    scene = bpy.context.scene
    if "low" in spec:
        # The user's own low-poly remesh of the same model (Meshy's, with
        # UVs but no colour): it is the bake target, as it stands.
        before = set(scene.objects)
        bpy.ops.import_scene.gltf(filepath=str(RAW / spec["low"]))
        reduced = next(o for o in scene.objects if o not in before and o.type == "MESH")
        for other in [o for o in scene.objects if o not in (obj, reduced)]:
            bpy.data.objects.remove(other)
        reduced.parent = None
        for other in scene.objects:
            other.select_set(other is reduced)
        bpy.context.view_layer.objects.active = reduced
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        return bake_onto(obj, reduced, spec)
    target = spec["decimate"]
    triangles = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    with tempfile.TemporaryDirectory() as folder:
        high = f"{folder}/high.glb"
        low = f"{folder}/low.glb"
        for other in scene.objects:
            other.select_set(other is obj)
        bpy.ops.export_scene.gltf(filepath=high, export_format="GLB", use_selection=True,
                                  export_materials="NONE", export_texcoords=False, export_normals=False)
        subprocess.run([*GLTFPACK, "-i", high, "-o", low, "-si", f"{target / triangles:.6f}", "-sa", "-noq"],
                       check=True, cwd=folder)
        before = set(scene.objects)
        bpy.ops.import_scene.gltf(filepath=low)
        reduced = next(o for o in scene.objects if o not in before and o.type == "MESH")
    for other in [o for o in scene.objects if o not in (obj, reduced)]:
        bpy.data.objects.remove(other)
    reduced.parent = None
    for other in scene.objects:
        other.select_set(other is reduced)
    bpy.context.view_layer.objects.active = reduced
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.003)
    bpy.ops.object.mode_set(mode="OBJECT")
    return bake_onto(obj, reduced, spec)


def bake_onto(obj, reduced, spec):
    """Bake the full source's colour and normals onto a reduced mesh with
    UVs of its own; returns the reduced object, carrying the source's name."""
    scene = bpy.context.scene
    for other in scene.objects:
        other.select_set(other is reduced)
    bpy.context.view_layer.objects.active = reduced
    bpy.ops.object.shade_smooth()
    # A material of its own: colour and normal maps to bake into.
    material = bpy.data.materials.new(f"{obj.name}-rebaked")
    material.use_nodes = True
    tree = material.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    colour = bpy.data.images.new(f"{obj.name}-colour", spec["colour"], spec["colour"], alpha=False)
    normal_size = spec.get("normal", NORMAL_SIZE)
    normal = bpy.data.images.new(f"{obj.name}-normal", normal_size, normal_size, alpha=False)
    normal.colorspace_settings.name = "Non-Color"
    colour_node = tree.nodes.new("ShaderNodeTexImage")
    colour_node.image = colour
    tree.links.new(colour_node.outputs["Color"], bsdf.inputs["Base Color"])
    normal_node = tree.nodes.new("ShaderNodeTexImage")
    normal_node.image = normal
    normal_map = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(normal_node.outputs["Color"], normal_map.inputs["Color"])
    tree.links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    reduced.data.materials.clear()
    reduced.data.materials.append(material)
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    scene.render.bake.use_selected_to_active = True
    scene.render.bake.cage_extrusion = REBAKE_REACH
    scene.render.bake.max_ray_distance = 2 * REBAKE_REACH
    scene.render.bake.margin = 8
    for other in scene.objects:
        other.select_set(other in (obj, reduced))
    bpy.context.view_layer.objects.active = reduced
    for node, kind in ((colour_node, "DIFFUSE"), (normal_node, "NORMAL")):
        for other in tree.nodes:
            other.select = False
        node.select = True
        tree.nodes.active = node
        if kind == "DIFFUSE":
            scene.render.bake.use_pass_direct = False
            scene.render.bake.use_pass_indirect = False
            scene.render.bake.use_pass_color = True
        bpy.ops.object.bake(type=kind, use_clear=True)
    scene.render.bake.use_selected_to_active = False
    for image in (colour, normal):
        image.pack()
    name = obj.name
    bpy.data.objects.remove(obj)
    reduced.name = name
    return reduced


def islands(bm):
    """Vertex index lists of the mesh's connected parts."""
    seen, parts = set(), []
    for start in bm.verts:
        if start.index in seen:
            continue
        seen.add(start.index)
        stack, part = [start], []
        while stack:
            vert = stack.pop()
            part.append(vert.index)
            for edge in vert.link_edges:
                other = edge.other_vert(vert)
                if other.index not in seen:
                    seen.add(other.index)
                    stack.append(other)
        parts.append(part)
    return parts


def front_face(obj):
    """How far the ground floor's front face stands in front of the origin:
    the 80th percentile of the front of the walls 1-3 m up, away from the
    corners (stone relief and fittings stand a little proud of the face)."""
    lo, hi = bounds(obj)
    reach = (hi.x - lo.x) * 0.4
    fronts = sorted(
        -v.co.y for v in obj.data.vertices if 1.0 < v.co.z < 3.0 and abs(v.co.x) < reach
    )
    return fronts[int(len(fronts) * 0.8)]


def bounds(obj):
    bpy.context.view_layer.update()
    obj.data.update()
    pts = [obj.matrix_world @ v.co for v in obj.data.vertices]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


def finish_materials(obj, colour, normal=None, pbr=None):
    """Sizes the maps. Metal and roughness go, unless `pbr` gives the size
    their shared map keeps."""
    normal = normal or NORMAL_SIZE
    for material in obj.data.materials:
        tree = material.node_tree
        bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        if pbr:
            for node in tree.nodes:
                if node.type != "TEX_IMAGE" or not node.outputs[0].links:
                    continue
                target = node.outputs[0].links[0].to_node.type
                size = {"BSDF_PRINCIPLED": colour, "SEPARATE_COLOR": pbr}.get(target, normal)
                if node.image.size[0] != size:
                    node.image.scale(size, size)
                else:
                    # An untouched image is exported as it came, and Meshy's
                    # own JPEG of a 4K map weighs 11 MB; ours, 3.
                    node.image.pixels[0] = node.image.pixels[0]
                    node.image.update()
            continue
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
            # A kit piece's material keeps its own sizes (KIT_COLOUR).
            if target == "BSDF_PRINCIPLED":
                size = material.get("hub_colour", colour)
            else:
                size = material.get("hub_normal", normal)
            if node.image.size[0] != size:
                node.image.scale(size, size)


# Ambient occlusion baked into a model (ADR 0069): how far, in metres, a
# surface looks for cover. A few metres darkens eaves, window recesses,
# the underside of jetties and the foot of walls, as the sky's light would
# be shaded there; much farther and whole walls go grey.
OCCLUSION_DISTANCE = 2.5
OCCLUSION_SAMPLES = 96
# How much of the baked darkening is kept. The bake sees no bounced light,
# but sunlit cobbles and walls throw some into doorways and under eaves;
# at full strength a shaded doorway went nearly black in the client.
OCCLUSION_STRENGTH = 0.75


def bake_occlusion(obj, size):
    """Bake ambient occlusion onto the model's own UVs, with ground under it,
    and connect it as the glTF occlusion map (the exporter reads the
    "glTF Material Output" group's Occlusion input). Bevy darkens only
    indirect light with it, so sunlit faces keep their full brightness.
    Meshy's atlas gives every face its own texels, so its UVs serve."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = OCCLUSION_SAMPLES
    world = scene.world or bpy.data.worlds.new("bake")
    scene.world = world
    world.light_settings.distance = OCCLUSION_DISTANCE
    ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=200.0)
    bm.to_mesh(ground.data)
    bm.free()
    scene.collection.objects.link(ground)
    image = bpy.data.images.new(f"{obj.name}-occlusion", size, size, alpha=False)
    image.colorspace_settings.name = "Non-Color"
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    for material in obj.data.materials:
        tree = material.node_tree
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        for other in tree.nodes:
            other.select = False
        node.select = True
        tree.nodes.active = node
    for other in scene.objects:
        other.select_set(other is obj)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.bake(type="AO", margin=8, use_clear=True)
    bpy.data.objects.remove(ground)
    pixels = [0.0] * (size * size * 4)
    image.pixels.foreach_get(pixels)
    for i in range(0, len(pixels), 4):
        value = 1.0 - OCCLUSION_STRENGTH * (1.0 - pixels[i])
        pixels[i] = pixels[i + 1] = pixels[i + 2] = value
    image.pixels.foreach_set(pixels)
    image.update()
    for material in obj.data.materials:
        tree = material.node_tree
        node = tree.nodes.active
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(node.outputs["Color"], split.inputs[0])
        output = tree.nodes.new("ShaderNodeGroup")
        output.node_tree = group
        tree.links.new(split.outputs[0], output.inputs["Occlusion"])
    pixels = list(image.pixels[0::4 * 97])
    return round(sum(pixels) / len(pixels), 3)


def build(model_id, spec):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if spec["raw"].endswith(".blend"):
        bpy.ops.wm.open_mainfile(filepath=str(RAW / spec["raw"]))
    else:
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
    if spec.get("weld"):
        weld(obj)
    if spec.get("rebake"):
        obj = rebake(obj, spec)
        if "reduce" in spec:
            # Further, after the bake: edge collapse keeps the baked UVs,
            # and the baked normals keep the detail.
            decimate(obj, spec["reduce"])
    elif "decimate" in spec:
        decimate(obj, spec["decimate"])
    if "glow" in spec:
        obj.name = model_id
        GLOWS[spec["glow"]](obj)
        crisp(obj)
        open_uvs(obj)
    axis, length = spec["fit"]
    lo, hi = bounds(obj)
    size = hi - lo
    current = {"across": size.x, "up": size.z}[axis]
    scale = length / current
    centre = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    obj.data.transform(Matrix.Diagonal((scale, scale, scale, 1.0)) @ Matrix.Translation(-centre))
    obj.data.update()
    for n, (x, y, z, width) in enumerate(spec.get("fires", [])):
        # The client gives an empty of this name flames and a light, as wide
        # as its scale (`fire.rs`).
        fire = bpy.data.objects.new(f"fx-fire-{n + 1}", None)
        fire.location = (Vector((x, y, z)) - centre) * scale
        fire.scale = (width, width, width)
        bpy.context.scene.collection.objects.link(fire)
    if "base" in spec:
        # A tree stands on its trunk, not on the middle of its canopy.
        foot = [v.co for v in obj.data.vertices if v.co.z < spec["base"]]
        middle = Vector(((min(c.x for c in foot) + max(c.x for c in foot)) / 2,
                         (min(c.y for c in foot) + max(c.y for c in foot)) / 2, 0.0))
        obj.data.transform(Matrix.Translation(-middle))
        obj.data.update()
    obj.name = model_id
    obj.data.name = model_id
    obj["hub_model"] = True
    turned = turn_outward(obj) if spec.get("outward") else None
    flush = lift_flush_parts(obj, stubborn=spec.get("stubborn", False))
    # `front` True measures the ground floor's front face; a number gives
    # it, for a building whose front is not one wall.
    front = spec.get("front")
    front = front_face(obj) if front is True else front
    if front == "half":
        # A prop placed by its middle: its front is half its depth.
        lo, hi = bounds(obj)
        front = (hi.y - lo.y) / 2
    finish_materials(obj, spec["colour"], spec.get("normal"), spec.get("pbr"))
    occlusion = bake_occlusion(obj, spec["occlusion"]) if "occlusion" in spec else None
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
    if occlusion is not None:
        entry["occlusion"] = {"size": spec["occlusion"], "mean": occlusion}
    if turned is not None:
        entry["turned_outward"] = turned
    if "solids" in spec:
        entry["plan"] = {"solids": spec["solids"]}
    if front:
        entry["front"] = round(front, 3)
    if "base" in spec:
        # glTF axes: the base's reach in the ground plane from the model's
        # vertical axis (its origin).
        foot = [v.co for v in obj.data.vertices if v.co.z < spec["base"]]
        entry["base"] = {"below": spec["base"],
                         "radius": round(max(math.hypot(c.x, c.y) for c in foot), 3)}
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


def tint(model_id):
    """Sets a built model's colour factor to its entry in TINTS."""
    sys.path.insert(0, str(Path(__file__).parent))
    import share_textures

    path = OUT / f"{model_id}.glb"
    doc, binary = share_textures.read_glb(path.read_bytes())
    for material in doc["materials"]:
        material.setdefault("pbrMetallicRoughness", {})["baseColorFactor"] = [*TINTS[model_id], 1.0]
    path.write_bytes(share_textures.write_glb(doc, binary))


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if argv == ["--tint"]:
        for model_id in TINTS:
            tint(model_id)
        return
    wanted = argv or list(MODELS)
    manifest_path = OUT / "models.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    # A model whose recipe is gone leaves the game: the client loads every
    # model the manifest lists. Procedural models are another script's
    # (`build_procedural_building.py`), never this one's to remove.
    for model_id in [m for m in manifest if m not in MODELS and "procedural" not in manifest[m]]:
        del manifest[model_id]
        (OUT / f"{model_id}.glb").unlink(missing_ok=True)
        print("REMOVED", model_id)
    for model_id in wanted:
        manifest[model_id] = build(model_id, MODELS[model_id])
        if model_id in TINTS:
            tint(model_id)
        print("BUILT", model_id, json.dumps(manifest[model_id]))
    manifest_path.write_text(json.dumps(dict(sorted(manifest.items())), indent=2) + "\n")


if __name__ == "__main__":
    main()
