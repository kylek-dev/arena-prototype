"""Arrange the hub's pieces by hand in Blender: a "Hub" tab in the 3D view's
sidebar (N) that loads `assets/hub/layout.json` into its own scene, adds
pieces, checks them against the walkable square and exports the file back.

Open this file in Blender's Text Editor and press Run Script (or run
`blender --python scripts/hub/hub_layout_blender.py`). The tab stays for the
session. The game reads `assets/hub/layout.json`; rebuild the client
(`./scripts/build-web.sh`) to see an export in game.

- **Load layout** builds the "Hub Layout" scene: the pieces (linked copies
  of the finished models in `assets/hub/models/`, collection "Hub Pieces")
  and a locked reference (the floor, the walkable edge in red, the fountain's
  column, planters, training posts and arrival places, "Hub Reference").
- Move, turn and scale pieces freely. Shift+D or Alt+D duplicates; a
  duplicate is exported as another piece. Delete removes one.
- **Add piece** puts the chosen model at the 3D cursor.
- **Check** selects any piece whose base reaches the walkable square (bodies
  reach the square's edge; only the fountain may stand inside, on its
  column, at the origin and unscaled; the game's tests apply the same rule),
  and pairs of pieces with surfaces lying flush on each other, which would
  flicker in game.
- **Export layout** writes the file, refusing while Check fails.

Bevy axes in the file (x east, y up, z south); Blender's are x east, y north,
z up. Model footprints come from `assets/hub/models/models.json`.
"""

import json
import math
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import intersect_point_tri

SCENE = "Hub Layout"
PIECES = "Hub Pieces"
REFERENCE = "Hub Reference"
# The rules' walkable square (`arena_sim::hub::PLAZA_HALF`, 40 m): bodies'
# surfaces reach its edge.
EDGE = 40.0
# Reference only, mirroring crates/arena-client/src/hub.rs and arena_sim::hub.
AVENUE_HALF = 4.0
# The paving runs this far past the edge, under the walls and gates.
PAVED_BEYOND = 6.0
YARD = ((-14.0, -31.0), (14.0, -18.0))
MOSAIC_RADIUS = 10.0
COLUMNS = [((0.0, 0.0), 4.0), ((-16.0, -16.0), 1.5), ((16.0, -16.0), 1.5),
           ((-16.0, 16.0), 1.5), ((16.0, 16.0), 1.5)]
TRAINING_POSTS = [(-9.0, -24.0), (-3.0, -24.0), (3.0, -24.0), (9.0, -24.0)]
ARRIVALS = ((-5.25, 24.0), (5.25, 30.0))

# Bevy space to Blender space: (x, y, z) -> (x, -z, y), a quarter turn about X.
TO_BLENDER = Matrix.Rotation(math.radians(90.0), 4, "X")
TO_BEVY = TO_BLENDER.inverted()


def repo_root():
    """The repository, from this script's own path (also when it runs from
    the Text Editor, where `__file__` may be only the text's name)."""
    candidates = []
    if "__file__" in globals():
        candidates.append(Path(__file__))
    candidates += [Path(bpy.path.abspath(t.filepath)) for t in bpy.data.texts if t.filepath]
    for path in candidates:
        path = path.resolve() if path.is_absolute() else path
        for parent in [path] + list(path.parents):
            if (parent / "assets/hub/layout.json").is_file():
                return parent
    raise RuntimeError("Open hub_layout_blender.py from the repository's scripts/hub/ folder")


def paths():
    root = repo_root()
    hub = root / "assets/hub"
    return hub / "layout.json", hub / "models", hub / "textures"


def manifest():
    _, models, _ = paths()
    return json.loads((models / "models.json").read_text())


def bevy(location):
    """A Bevy point (x, y, z) in Blender space."""
    return TO_BLENDER @ Vector(location)


def collection(scene, name, locked=False):
    col = bpy.data.collections.get(name) or bpy.data.collections.new(name)
    if col.name not in scene.collection.children:
        scene.collection.children.link(col)
    col.hide_select = locked
    return col


def model_mesh(model_id):
    """The finished model's mesh, imported once and kept (fake user)."""
    name = f"hub:{model_id}"
    mesh = bpy.data.meshes.get(name)
    if mesh is not None:
        return mesh
    _, models, _ = paths()
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(models / f"{model_id}.glb"))
    imported = [o for o in bpy.data.objects if o not in before]
    mesh = next(o for o in imported if o.type == "MESH").data
    mesh.name = name
    mesh.use_fake_user = True
    for obj in imported:
        bpy.data.objects.remove(obj)
    return mesh


def reload_meshes():
    for mesh in [m for m in bpy.data.meshes if m.name.startswith("hub:")]:
        mesh.use_fake_user = False
        mesh.name = mesh.name + ".old"


def place(col, model_id, matrix_bevy, name=None):
    obj = bpy.data.objects.new(name or model_id, model_mesh(model_id))
    obj["hub_model"] = model_id
    obj.matrix_world = TO_BLENDER @ matrix_bevy @ TO_BEVY
    col.objects.link(obj)
    return obj


def bevy_matrix(obj):
    return TO_BEVY @ obj.matrix_world @ TO_BLENDER


# ---- reference ---------------------------------------------------------------

def textured(name, image_name, tile, offset=(0.0, 0.0)):
    material = bpy.data.materials.get(name)
    if material:
        return material
    _, _, textures = paths()
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    tree = material.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Roughness"].default_value = 0.9
    coords = tree.nodes.new("ShaderNodeTexCoord")
    mapping = tree.nodes.new("ShaderNodeMapping")
    image = tree.nodes.new("ShaderNodeTexImage")
    image.image = bpy.data.images.load(str(textures / image_name), check_existing=True)
    mapping.inputs["Scale"].default_value = (1 / tile, 1 / tile, 1)
    mapping.inputs["Location"].default_value = (*offset, 0)
    tree.links.new(coords.outputs["Object"], mapping.inputs["Vector"])
    tree.links.new(mapping.outputs[0], image.inputs["Vector"])
    tree.links.new(image.outputs["Color"], bsdf.inputs["Base Color"])
    return material


def flat(name, rgba):
    material = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Emission Color"].default_value = rgba
    bsdf.inputs["Emission Strength"].default_value = 0.6
    material.diffuse_color = rgba
    return material


def mesh_object(col, name, verts, faces, material):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([bevy(v) for v in verts], [], faces)
    mesh.materials.append(material)
    obj = bpy.data.objects.new(name, mesh)
    col.objects.link(obj)
    return obj


def rect(col, name, lo, hi, y, material):
    (x0, z0), (x1, z1) = lo, hi
    return mesh_object(col, name, [(x0, y, z1), (x1, y, z1), (x1, y, z0), (x0, y, z0)],
                       [(0, 1, 2, 3)], material)


def ring(col, name, centre, radius, width, y, material, segments=48):
    cx, cz = centre
    verts = []
    for i in range(segments):
        a = math.tau * i / segments
        for r in (radius - width, radius):
            verts.append((cx + r * math.cos(a), y, cz + r * math.sin(a)))
    faces = [(2 * i, 2 * i + 1, 2 * ((i + 1) % segments) + 1, 2 * ((i + 1) % segments))
             for i in range(segments)]
    return mesh_object(col, name, verts, faces, material)


def build_reference(scene):
    col = collection(scene, REFERENCE, locked=True)
    for obj in list(col.objects):
        bpy.data.objects.remove(obj)
    e = EDGE
    paved = e + PAVED_BEYOND
    rect(col, "floor", (-paved, -paved), (paved, paved), 0.0,
         textured("hub flagstone", "flagstone.jpg", 5.0))
    cobble = textured("hub cobble", "cobble.jpg", 3.0)
    rect(col, "avenue north", (-AVENUE_HALF, -paved), (AVENUE_HALF, YARD[0][1]), 0.01, cobble)
    rect(col, "avenue south", (-AVENUE_HALF, YARD[1][1]), (AVENUE_HALF, paved), 0.01, cobble)
    rect(col, "avenue east-west", (-paved, -AVENUE_HALF), (paved, AVENUE_HALF), 0.01, cobble)
    rect(col, "road to town", (-AVENUE_HALF, paved), (AVENUE_HALF, paved + 30.0), -0.01, cobble)
    rect(col, "training yard", YARD[0], YARD[1], 0.01, textured("hub sand", "sand.jpg", 6.0))
    mosaic = bpy.data.materials.get("hub mosaic") or textured(
        "hub mosaic", "mosaic.jpg", 1 / 0.04825, (0.5, 0.5))
    disc = bmesh.new()
    bmesh.ops.create_circle(disc, cap_ends=True, segments=96, radius=MOSAIC_RADIUS)
    mesh = bpy.data.meshes.new("mosaic")
    disc.to_mesh(mesh)
    disc.free()
    mesh.materials.append(mosaic)
    obj = bpy.data.objects.new("mosaic", mesh)
    obj.location.z = 0.03
    col.objects.link(obj)
    red = flat("hub edge", (0.9, 0.08, 0.05, 1.0))
    # The walkable edge: a red band just inside it. Pieces stand outside.
    band = 0.25
    for name, lo, hi in [
        ("edge north", (-e, -e), (e, -e + band)), ("edge south", (-e, e - band), (e, e)),
        ("edge west", (-e, -e), (-e + band, e)), ("edge east", (e - band, -e), (e, e)),
    ]:
        rect(col, name, lo, hi, 0.05, red)
    marks = flat("hub gameplay", (0.95, 0.7, 0.1, 1.0))
    for i, (centre, radius) in enumerate(COLUMNS):
        ring(col, "fountain column" if i == 0 else f"planter {i}", centre, radius, 0.15, 0.06, marks)
    for i, post in enumerate(TRAINING_POSTS):
        ring(col, f"training post {i + 1}", post, 0.5, 0.5, 0.06, marks, 16)
    rect(col, "arrivals", ARRIVALS[0], ARRIVALS[1], 0.04, flat("hub arrivals", (0.3, 0.55, 0.95, 1.0)))
    sun = bpy.data.objects.get("Hub Sun")
    if sun is None:
        sun = bpy.data.objects.new("Hub Sun", bpy.data.lights.new("Hub Sun", "SUN"))
        sun.data.energy = 3.5
        sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
    if sun.name not in col.objects:
        col.objects.link(sun)


# ---- layout file -------------------------------------------------------------

def load_layout():
    layout_path, _, _ = paths()
    scene = bpy.data.scenes.get(SCENE) or bpy.data.scenes.new(SCENE)
    bpy.context.window.scene = scene
    scene.unit_settings.system = "METRIC"
    reload_meshes()
    build_reference(scene)
    col = collection(scene, PIECES)
    for obj in list(col.objects):
        bpy.data.objects.remove(obj)
    pieces = json.loads(layout_path.read_text())["pieces"]
    counts = {}
    for piece in pieces:
        model_id = piece["model"]
        counts[model_id] = counts.get(model_id, 0) + 1
        x, y, z, w = piece["rotation"]
        matrix = Matrix.LocRotScale(Vector(piece["translation"]),
                                    Quaternion((w, x, y, z)), Vector(piece["scale"]))
        place(col, model_id, matrix, f"{model_id}.{counts[model_id]:03d}")
    for mesh in [m for m in bpy.data.meshes if m.name.endswith(".old") and m.users == 0]:
        bpy.data.meshes.remove(mesh)
    return len(pieces)


def footprint(model_id, matrix, sizes):
    """The base's four corners on the floor, Bevy (x, z)."""
    sx, _, sz = sizes[model_id]["size"]
    corners = []
    for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        p = matrix @ Vector((x * sx / 2, 0.0, z * sz / 2))
        corners.append((p.x, p.z))
    return corners


def overlaps_square(quad, half):
    """Separating axes between a convex quad and |x|, |z| <= half."""
    square = [(-half, -half), (half, -half), (half, half), (-half, half)]
    axes = [(1.0, 0.0), (0.0, 1.0)]
    for i in range(4):
        (ax, az), (bx, bz) = quad[i], quad[(i + 1) % 4]
        axes.append((az - bz, bx - ax))
    for ax, az in axes:
        a = [x * ax + z * az for x, z in quad]
        b = [x * ax + z * az for x, z in square]
        if not (min(a) < max(b) and min(b) < max(a)):
            return False
    return True


# Two pieces' surfaces closer than this, facing the same way, flicker.
FLUSH = 0.005


def flush_pairs(objects):
    """Pairs of pieces with surfaces lying flush on each other (they would
    z-fight in game), with how many triangles of the first are flush.
    Bottoms resting on the ground are never seen and are skipped."""
    shapes = {}
    for obj in objects:
        mesh = obj.data
        mesh.calc_loop_triangles()
        world = obj.matrix_world
        verts = [world @ v.co for v in mesh.vertices]
        tris = [tuple(t.vertices) for t in mesh.loop_triangles]
        lo = Vector((min(v.x for v in verts), min(v.y for v in verts), min(v.z for v in verts)))
        hi = Vector((max(v.x for v in verts), max(v.y for v in verts), max(v.z for v in verts)))
        shapes[obj.name] = (verts, tris, lo, hi, None)
    found = []
    names = sorted(shapes)
    for i, a in enumerate(names):
        va, ta, la, ha, _ = shapes[a]
        for b in names[i + 1:]:
            vb, tb, lb, hb, tree = shapes[b]
            lo = Vector([max(la[k], lb[k]) - FLUSH for k in range(3)])
            hi = Vector([min(ha[k], hb[k]) + FLUSH for k in range(3)])
            if any(lo[k] > hi[k] for k in range(3)):
                continue
            if tree is None:
                tree = BVHTree.FromPolygons(vb, tb)
                shapes[b] = (vb, tb, lb, hb, tree)
            count = 0
            for tri in ta:
                p0, p1, p2 = (va[k] for k in tri)
                centre = (p0 + p1 + p2) / 3
                if any(centre[k] < lo[k] or centre[k] > hi[k] for k in range(3)):
                    continue
                normal = (p1 - p0).cross(p2 - p0)
                if normal.length < 1e-9:
                    continue
                normal.normalize()
                if normal.z < -0.9 and centre.z < 0.15:
                    continue
                hit = False
                for point in (centre, centre.lerp(p0, 0.6), centre.lerp(p1, 0.6), centre.lerp(p2, 0.6)):
                    for _, _, index, _ in tree.find_nearest_range(point, FLUSH):
                        q0, q1, q2 = (vb[k] for k in tb[index])
                        other = (q1 - q0).cross(q2 - q0)
                        if other.length < 1e-9:
                            continue
                        other.normalize()
                        if normal.dot(other) < 0.999:
                            continue
                        projected = point - other * other.dot(point - q0)
                        if intersect_point_tri(projected, q0, q1, q2):
                            hit = True
                            break
                    if hit:
                        break
                count += hit
            if count:
                found.append((a, b, count))
    return found


def problems(scene):
    # World matrices lag edits made outside a transform tool until an update.
    bpy.context.view_layer.update()
    sizes = manifest()
    found = []
    col = bpy.data.collections.get(PIECES)
    objects = [o for o in col.objects if "hub_model" in o] if col else []
    fountains = [o for o in objects if o["hub_model"] == "fountain"]
    if len(fountains) != 1:
        found.append((None, f"{len(fountains)} fountains (exactly one, at the origin)"))
    for obj in objects:
        model_id = obj["hub_model"]
        if model_id not in sizes:
            found.append((obj, f"{obj.name}: unknown model {model_id}"))
            continue
        matrix = bevy_matrix(obj)
        location, rotation, scale = matrix.decompose()
        if model_id == "fountain":
            upright = (rotation @ Vector((0, 1, 0))).y > 0.9999
            if location.length > 0.01 or not upright or (scale - Vector((1, 1, 1))).length > 0.002:
                found.append((obj, f"{obj.name}: the fountain stays at the origin, upright, unscaled"))
            continue
        if min(scale) <= 0.25 or max(scale) >= 4.0:
            found.append((obj, f"{obj.name}: scale {tuple(round(s, 2) for s in scale)} outside 0.25-4"))
        if overlaps_square(footprint(model_id, matrix, sizes), EDGE - 0.001):
            found.append((obj, f"{obj.name}: reaches the walkable square"))
    by_name = {o.name: o for o in objects}
    for a, b, count in flush_pairs(objects):
        message = f"{a} and {b} would flicker ({count} faces flush): nudge one a few cm"
        found.append((by_name[a], message))
        found.append((by_name[b], None))
    return objects, found


def export_layout():
    layout_path, _, _ = paths()
    scene = bpy.data.scenes[SCENE]
    objects, found = problems(scene)
    if found:
        return None, found
    order = list(manifest())
    entries = []
    for obj in objects:
        location, rotation, scale = bevy_matrix(obj).decompose()
        rotation.normalize()
        if rotation.w < 0:
            rotation.negate()
        entries.append({
            "model": obj["hub_model"],
            "translation": [round(c, 3) + 0.0 for c in location],
            "rotation": [round(c, 6) + 0.0 for c in (rotation.x, rotation.y, rotation.z, rotation.w)],
            "scale": [round(c, 4) + 0.0 for c in scale],
        })
    entries.sort(key=lambda p: (order.index(p["model"]) if p["model"] in order else 99,
                                p["translation"][2], p["translation"][0]))
    lines = ["{", '  "version": 1,', '  "pieces": [']
    lines += ["    " + json.dumps(p) + ("," if i < len(entries) - 1 else "")
              for i, p in enumerate(entries)]
    lines += ["  ]", "}"]
    layout_path.write_text("\n".join(lines) + "\n")
    return len(entries), []


# ---- UI ----------------------------------------------------------------------

def model_items(_self, _context):
    try:
        return [(m, m, "") for m in manifest()]
    except Exception:  # noqa: BLE001 - the list is only a convenience
        return [("city-wall", "city-wall", "")]


class HUB_OT_load(bpy.types.Operator):
    bl_idname = "hub.load_layout"
    bl_label = "Load layout"
    bl_description = "Build the Hub Layout scene from assets/hub/layout.json (discards unexported changes)"

    def execute(self, context):
        count = load_layout()
        context.window_manager.hub_status = f"Loaded {count} pieces"
        return {"FINISHED"}


class HUB_OT_add(bpy.types.Operator):
    bl_idname = "hub.add_piece"
    bl_label = "Add at cursor"
    bl_description = "Place the chosen model at the 3D cursor"

    def execute(self, context):
        scene = bpy.data.scenes.get(SCENE)
        if scene is None:
            self.report({"ERROR"}, "Load the layout first")
            return {"CANCELLED"}
        model_id = context.window_manager.hub_model
        cursor = TO_BEVY @ scene.cursor.location
        obj = place(collection(scene, PIECES), model_id, Matrix.Translation(cursor))
        for other in context.selected_objects:
            other.select_set(False)
        obj.select_set(True)
        context.view_layer.objects.active = obj
        return {"FINISHED"}


class HUB_OT_check(bpy.types.Operator):
    bl_idname = "hub.check_layout"
    bl_label = "Check"
    bl_description = "Select pieces that reach where bodies walk"

    def execute(self, context):
        scene = bpy.data.scenes.get(SCENE)
        if scene is None:
            self.report({"ERROR"}, "Load the layout first")
            return {"CANCELLED"}
        objects, found = problems(scene)
        for obj in context.selected_objects:
            obj.select_set(False)
        for obj, _ in found:
            if obj is not None:
                obj.select_set(True)
        messages = [m for _, m in found if m]
        status = f"{len(objects)} pieces, {len(messages)} problems"
        context.window_manager.hub_status = status + "".join(f"\n{m}" for m in messages[:8])
        self.report({"WARNING" if found else "INFO"}, status)
        return {"FINISHED"}


class HUB_OT_export(bpy.types.Operator):
    bl_idname = "hub.export_layout"
    bl_label = "Export layout"
    bl_description = "Write assets/hub/layout.json (refused while Check finds problems)"

    def execute(self, context):
        if bpy.data.scenes.get(SCENE) is None:
            self.report({"ERROR"}, "Load the layout first")
            return {"CANCELLED"}
        count, found = export_layout()
        if found:
            for obj in context.selected_objects:
                obj.select_set(False)
            for obj, _ in found:
                if obj is not None:
                    obj.select_set(True)
            messages = [m for _, m in found if m]
            context.window_manager.hub_status = "Not exported:" + "".join(f"\n{m}" for m in messages[:8])
            self.report({"ERROR"}, f"Not exported: {len(messages)} problems (selected)")
            return {"CANCELLED"}
        context.window_manager.hub_status = f"Exported {count} pieces; rebuild the client to see them"
        self.report({"INFO"}, f"Exported {count} pieces")
        return {"FINISHED"}


class HUB_PT_layout(bpy.types.Panel):
    bl_idname = "HUB_PT_layout"
    bl_label = "Hub Layout"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Hub"

    def draw(self, context):
        wm = context.window_manager
        col = self.layout.column(align=True)
        col.operator("hub.load_layout", icon="FILE_REFRESH")
        col.separator()
        col.prop(wm, "hub_model", text="")
        col.operator("hub.add_piece", icon="ADD")
        col.separator()
        col.operator("hub.check_layout", icon="CHECKMARK")
        col.operator("hub.export_layout", icon="EXPORT")
        for line in wm.hub_status.split("\n"):
            if line:
                col.label(text=line)


CLASSES = (HUB_OT_load, HUB_OT_add, HUB_OT_check, HUB_OT_export, HUB_PT_layout)


def register():
    bpy.types.WindowManager.hub_model = bpy.props.EnumProperty(name="Model", items=model_items)
    bpy.types.WindowManager.hub_status = bpy.props.StringProperty(default="")
    for cls in CLASSES:
        if hasattr(bpy.types, cls.__name__):
            bpy.utils.unregister_class(getattr(bpy.types, cls.__name__))
        bpy.utils.register_class(cls)


register()
