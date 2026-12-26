"""Mark the part of each finished weapon that glows (ADR 0150, the user's decision of 2026-12-21).

Every weapon model names the part a weapon glow draws: one or more mesh nodes called `Glow` (or
`Glow.<anything>`, as Blender numbers a second one `Glow.001`). For a blade that is the whole blade, tip
to guard; for a staff, its head or crystal. A `Glow` node is a child of the weapon's root node, keeps
the weapon's own material and is drawn as ordinary steel; the game's glow (`weapon_glow.rs`) draws over
those parts only and never works out where a blade is.

This script marks the finished weapons (`assets/weapons/<id>/<id>.glb`, one mesh in the hand socket's
frame, ADR 0053). Their meshes are one welded piece, so the blade is chosen once here by a rule per
weapon, below, and its faces are split off into the `Glow` child: no face is copied (nothing draws
twice), no vertex moves, and the root node, its origin and the material stay as they were, so the
grip, sockets, stances and swing trails fit as before. Run it again after a weapon is rebuilt: an
existing `Glow` is joined back first, so the rule is applied afresh.

Headless, no rendering:
  ~/dev/blender-5.3/blender -b --factory-startup -P scripts/weapons/mark_glow.py -- [ID ...]
(all of RULES when no id is named), through scripts/with-lock.sh.
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy

ROOT = Path(__file__).resolve().parents[2]
WEAPONS = ROOT / 'assets' / 'weapons'
GLOW = 'Glow'
# Where the blade's foot meets the guard the surface folds inwards by at least this (degrees).
CREASE = 35.0
# A face whose normal leans less than this towards the blade's axis is a steep side of it.
STEEP = 0.7

# Per weapon, where its blade begins, `above` metres up the hand socket's +Y (towards the tip). The
# blade is every face joined, edge to edge, to the tip's face through faces that are either centred
# above `above` or steep (STEEP) and reaching above it: the blade's own foot, running down into the
# guard, is blade; the guard's nearly level top and anything not joined to the blade (a guard's horns
# rising beside it) are not. Chosen once by the model's profile and checked in stills from four sides:
# - gladiator-greatsword: the crossguard spans 0.05-0.117 m (0.25 m across its edge axis); the blade
#   leaves its top face at about 0.11 m and runs to the tip at 1.04 m.
# - moonlit-voidblade: the guard's thick hub spans 0.043-0.105 m; above it the curved blade flares
#   to 0.16 m across its edge axis at 0.11-0.135 m (the blade's own crescent base, as thin as the
#   blade, between the guard's two horns) and runs to the tip at 0.433 m.
# `foot`, where the blade's foot shows below that: from the chosen faces on over the surface to the
# crease where it meets the guard (CREASE), over faces no further from the blade's middle plane than
# `thick` and no lower than `down_to` (m).
RULES = {
    'gladiator-greatsword': {'above': 0.110, 'foot': {'thick': 0.030, 'down_to': 0.100}},
    'moonlit-voidblade': {'above': 0.105, 'foot': {'thick': 0.0109, 'down_to': 0.080}},
}


def socket(v):
    """Blender's imported coordinates back in the hand socket's (glTF's) frame: (x, y, z) = (x, z, -y)."""
    return (v.x, v.z, -v.y)


def mark(identifier):
    rule = RULES[identifier]
    path = WEAPONS / identifier / f'{identifier}.glb'
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    meshes = [o for o in bpy.data.objects if o.type == 'MESH']
    roots = [o for o in meshes if o.parent is None]
    if len(roots) != 1 or any(o.parent not in (None, roots[0]) for o in meshes):
        raise SystemExit(f'{path}: expected one root mesh (and at most its Glow children)')
    root = roots[0]
    if any(o.name.split('.')[0] != GLOW for o in meshes if o is not root):
        raise SystemExit(f'{path}: a child other than {GLOW} parts')
    if root.matrix_world != root.matrix_world.Identity(4):
        raise SystemExit(f'{path}: the root must sit at the socket, unmoved')
    # A weapon marked before: its glow joins the root again, to be chosen afresh.
    old = [o for o in meshes if o is not root]
    if old:
        bpy.ops.object.select_all(action='DESELECT')
        for o in [root, *old]:
            o.select_set(True)
        bpy.context.view_layer.objects.active = root
        bpy.ops.object.join()
    faces = len(root.data.polygons)
    tip = max(socket(v.co)[1] for v in root.data.vertices)

    # The blade: the faces above the guard that are joined to the tip's, so a guard's horns rising
    # past `above` beside the blade stay with the guard.
    bm = bmesh.new()
    bm.from_mesh(root.data)
    def rises(face):
        # Centred above the guard, or a steep face of the blade reaching down into it (its foot);
        # the guard's own top, nearly level, stays with the guard.
        if socket(face.calc_center_median())[1] > rule['above']:
            return True
        top = max(socket(v.co)[1] for v in face.verts)
        return top > rule['above'] and abs(face.normal.z) < STEEP
    above = {f for f in bm.faces if rises(f)}
    start = max(above, key=lambda f: socket(f.calc_center_median())[1])
    # Edges by where they lie: the glTF's vertices are split at UV seams, the surface is not.
    def place(edge):
        return tuple(sorted(tuple(round(c, 6) for c in v.co) for v in edge.verts))
    sharing = {}
    for face in above:
        for edge in face.edges:
            sharing.setdefault(place(edge), []).append(face)
    blade, todo = {start}, [start]
    while todo:
        for edge in todo.pop().edges:
            for face in sharing[place(edge)]:
                if face not in blade:
                    blade.add(face)
                    todo.append(face)
    if foot := rule.get('foot'):
        around = {}
        for face in bm.faces:
            for edge in face.edges:
                around.setdefault(place(edge), []).append(face)
        todo = list(blade)
        while todo:
            face = todo.pop()
            for edge in face.edges:
                for other in around[place(edge)]:
                    corners = [socket(v.co) for v in other.verts]
                    if (other in blade or max(abs(c[0]) for c in corners) > foot['thick']
                            or min(c[1] for c in corners) < foot['down_to']):
                        continue
                    way = other.calc_center_median() - face.calc_center_median()
                    if way.dot(face.normal) > 0 and face.normal.angle(other.normal) > math.radians(CREASE):
                        continue
                    blade.add(other)
                    todo.append(other)
    for element in (*bm.verts, *bm.edges, *bm.faces):
        element.select = False
    for face in blade:
        face.select_set(True)
    bm.select_mode = {'FACE'}
    chosen = len(blade)
    bm.to_mesh(root.data)
    bm.free()
    if not 0 < chosen < faces:
        raise SystemExit(f'{identifier}: the rule chose {chosen} of {faces} faces')

    bpy.ops.object.select_all(action='DESELECT')
    root.select_set(True)
    bpy.context.view_layer.objects.active = root
    # Faces as selected, not every face whose corners happen to be.
    bpy.context.tool_settings.mesh_select_mode = (False, False, True)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.separate(type='SELECTED')
    bpy.ops.object.mode_set(mode='OBJECT')
    glow, = [o for o in bpy.context.selected_objects if o is not root]
    glow.name = GLOW
    glow.data.name = f'{root.data.name} {GLOW}'
    glow.parent = root
    glow.matrix_parent_inverse.identity()
    glow.matrix_basis.identity()

    # Every face is in one part or the other, once; the tip is in the glow; nothing moved.
    assert len(root.data.polygons) + len(glow.data.polygons) == faces
    assert len(glow.data.polygons) == chosen
    assert max(socket(v.co)[1] for v in glow.data.vertices) == tip
    assert [s.material for s in glow.material_slots] == [s.material for s in root.material_slots]
    heel = min(socket(v.co)[1] for v in glow.data.vertices)

    bpy.ops.object.select_all(action='DESELECT')
    bpy.ops.export_scene.gltf(
        filepath=str(path), export_format='GLB', use_selection=False, export_yup=True,
        export_apply=False, export_texcoords=True, export_normals=True, export_tangents=False,
        export_materials='EXPORT', export_image_format='AUTO', export_cameras=False,
        export_lights=False, export_extras=False, export_animations=False,
    )
    print(f'MARKED {identifier}: {GLOW} has {len(glow.data.polygons)} of {faces} faces, '
          f'socket Y {heel:.3f} to the tip at {tip:.3f} m -> {path.relative_to(ROOT)}')


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for identifier in args or sorted(RULES):
        if identifier not in RULES:
            raise SystemExit(f'no rule for {identifier}: add one to RULES')
        mark(identifier)


main()
