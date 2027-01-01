"""Build the spell-effect mesh shapes and export them as one binary glTF.

Run headless (through the machine lock, as every Blender run on this machine):
  nice -n 10 scripts/with-lock.sh --timeout 600 -- \
    ~/dev/blender-5.3/blender -b --factory-startup -P scripts/vfx/build_vfx_shapes.py -- \
    --out assets/vfx/shapes.glb [--blend target/vfx-review/shapes.blend]

Every shape is built from scratch with bmesh, from formulas in this file (original
work, no imported assets, no add-ons). The only randomness is the `seam` zigzag and
the broken shapes, drawn from seeded random.Random, so a rerun writes the same geometry.
The broken shapes have flat facets (a normal a face) for an emitter's `facet` light.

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
    gap         a ragged upright opening facing +Z, hollow behind: U and V across the
                whole of it (-1 to 1 m), a tile a metre
    gap_rim     its broken lip: U around, V the opening's edge -> outward
    crystal     a chipped four-edged crystal, y -1 to 1: a tile a metre on each face
    blade       a knapped blade of glass, 1 m tall, standing 1 m in front (-Z) like the
                middle of `pane`, so `turn` carries it round: U across, V up
    splinters   nine slivers hanging in a circle of 1 m: U across, V along each
    chunk       one lump of glass about 1 m long: a tile a metre on each face
    broken_ring slabs of a ring kicked up, some missing: U around, V inner -> outer
    rift        two crossed upright sheets, 1 by 1: U across, V up
    sliver      one splinter of glass 1 m long about its middle: a tile a metre
    maw         teeth of glass on a ball of 1 m, pointing in: a tile a metre
    slab        a slab of iron, its picture's square 1 m: the `verdict` layer as laid
    dagger      a dagger along X, 1 m long: the iron of the `verdict` layer
    grit        20 small stones in a ball 1 m across: pieces of the `rubble` layer
    licks       seven wide tongues round a body, 1 m tall and 0.4 m out, uneven and
                curled: U across each, V up it (one picture a tongue)
    surge       26 such tongues in a ring of 1 m, up to 0.2 m tall, leaning outward
    hand        a withered forearm and hand, 1 m from its root (y 0) to its fingertips,
                the fingers bent toward +Z: the `verdict` layer's grain
    grasp       five such hands round a body, none alike, their fingers closing on
                what stands in the middle
    bone        a long bone, 1 m along Y about its middle
    ribs        a rib cage about its middle, open in front (-Z), its spine behind
    nail        a square coffin nail along -Z, 1 m, its point ahead
    shroud      eight torn strips of cloth hanging from y 0 to -1 round a body, gathered
                over its crown: U
                across each, the `verdict` layer's torn top their hem
    wrap        one narrow strip of linen once round a trunk, aslant, its ends crossed and
                hanging: about 0.2 out, to be worn several times over
    mantle      bone armor about the middle of a chest: four pairs of broad ribs off the
                body, a spine, a breastbone, a shoulder blade over each shoulder
    clutch      two dead hands, no arms, closed on a skull about its middle
    casket      nine staves of bone shut round a standing body and over its head,
                2 m at the tallest, light and the body seen between them
    crown       three dead hands standing round a head, without forearms
    mire        a field of broken ground, 1 m out to its torn edge: tilted slabs over
                dark soil, the `rubble` layer's stones and its gaps
    headstone   a grave slab 1 tall, broken in three and still holding: the `verdict`
                layer's grain, as the six below
    headstone_iron  the riveted iron edge and strap that bind it
    glower      a narrowed eye in iron, 1 across, open between its lids
    glower_slit     the light between them: the middle of a `glow` layer, brightest at the
                pupil
    candle      a tallow candle on its foot, 1 tall and 1 across
    candle_wax  the wax set round that candle's foot
    flame       a candle's flame, 1 tall: one point of its layer all over
    cut         three crossed sheets along X, 1 m long: U along it, V across each
    broken_dome seven ragged panes of a dome: a tile a metre, laid flat on each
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

import bpy  # first: the pip build only finds bmesh once it is loaded
import bmesh
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

SEED = 1729
TAU = 2.0 * math.pi
MAX_TRIS = 960  # `grasp`, five hands; all others stay under 700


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


class Sheets:
    """Several lattices in one shape, none joined to another."""

    def __init__(self, grids):
        self.grids = grids


def build_mesh(name, made):
    bm = bmesh.new()
    verts = {}
    pos_game = {}
    owner = {}
    grids = made.grids if isinstance(made, Sheets) else [made]

    def vert(grid, i, j):
        k = (grids.index(grid), grid.key(i, j))
        if k not in verts:
            p = grid.pos(i, j)
            verts[k] = bm.verts.new(to_blender(p))
            pos_game[verts[k]] = p
            owner[verts[k]] = grid
        return verts[k]

    uv_layer = bm.loops.layers.uv.new("UVMap")
    for grid in grids:
        for i in range(grid.nu):
            for j in range(grid.nv):
                corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                ring = []
                for c in corners:
                    v = vert(grid, *c)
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
            corner_normals.append(tuple(to_blender(owner[l.vert].normal(pos_game[l.vert], centre))))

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


# ---------------------------------------------------------------- broken shapes

class Facets:
    """Flat faces in the game frame, each a list of (point, uv); `centre` is what
    closed shapes face away from (None: faces keep their winding)."""

    def __init__(self, faces, centre=None):
        self.faces, self.centre = faces, centre


def build_facets(name, facets):
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    for corners in facets.faces:
        face = bm.faces.new([bm.verts.new(to_blender(p)) for p, _ in corners])
        for loop, (_, uv) in zip(face.loops, corners):
            loop[uv_layer].uv = uv
        face.smooth = False
        if facets.centre:
            face.normal_update()
            away = face.calc_center_median() - to_blender(facets.centre(corners) if callable(facets.centre) else facets.centre)
            if face.normal.dot(away) < 0.0:
                face.normal_flip()
    bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    if me.validate(verbose=True):
        raise SystemExit(f"{name}: mesh failed validation")
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def lattice(rows, uvs, closed=True):
    """Quads between rows of points (one list a row, all as long)."""
    faces = []
    for a, b, ua, ub in zip(rows, rows[1:], uvs, uvs[1:]):
        n = len(a)
        for i in range(n if closed else n - 1):
            k = (i + 1) % n
            end = lambda u: (1.0, u[1]) if closed and k == 0 and u[0] == 0.0 else u
            # Two triangles, not a quad: the four corners are rarely in a plane.
            faces.append([(a[i], ua[i]), (a[k], end(ua[k])), (b[k], end(ub[k]))])
            faces.append([(a[i], ua[i]), (b[k], end(ub[k])), (b[i], ub[i])])
    return faces


def opening(count, rng):
    """The torn outline of `gap`: pointed at both ends, kinked, uneven."""
    angles = sorted((i + rng.uniform(-0.36, 0.36)) / count * TAU for i in range(count))
    out = []
    for i, a in enumerate(angles):
        y = math.cos(a)
        wide = 0.40 * abs(math.sin(a)) ** 0.8 * (1.0 + 0.10 * math.sin(3.1 * y + 0.7))
        kink = (0.055 if i % 2 else -0.045) * rng.uniform(0.2, 1.4)
        x = math.copysign(max(wide + kink, 0.015), math.sin(a)) + 0.05 * math.sin(2.3 * y + 1.0)
        out.append((x, y * rng.uniform(0.96, 1.03)))
    return out


def gap():
    rng = random.Random(SEED + 1)
    outline = opening(26, rng)
    # Points strewn inside it, pushed back the more the further from the edge,
    # and joined every which way: breaks with no middle they all run to.
    def inside(x, y):
        odd = False
        for (ax, ay), (bx, by) in zip(outline, outline[1:] + outline[:1]):
            if (ay > y) != (by > y) and x < ax + (y - ay) / (by - ay) * (bx - ax):
                odd = not odd
        return odd

    strewn = []
    for _ in range(4000):
        x, y = rng.uniform(-0.5, 0.5), rng.uniform(-1.0, 1.0)
        near = min(math.hypot(x - px, y - py) for px, py in outline)
        if near > 0.10 and inside(x, y) and all(math.hypot(x - q[0], y - q[1]) > 0.20 for q in strewn):
            strewn.append((x, y, -min(near * 1.3, 0.34) * rng.uniform(0.45, 1.15)))
    points = [(x, y, 0.0) for x, y in outline] + strewn
    n = len(outline)
    flat, _, tris, origin, _, _ = delaunay_2d_cdt(
        [Vector(p[:2]) for p in points], [(i, (i + 1) % n) for i in range(n)], [], 1, 1e-6)
    uv = lambda p: (p[0] * 0.5 + 0.5, p[1] * 0.5 + 0.5)
    # Where the torn edge crosses itself there is a point more, on the edge.
    points = [points[o[0]] if o else (at.x, at.y, 0.0) for at, o in zip(flat, origin)]
    return Facets([[(points[i], uv(points[i])) for i in tri] for tri in tris])


def gap_rim():
    rng = random.Random(SEED + 1)
    outline = opening(26, rng)  # the same one
    rng = random.Random(SEED + 2)
    points = []
    for i, (x, y) in enumerate(outline):
        nx, ny = outline[(i + 1) % len(outline)]
        t = rng.uniform(0.35, 0.65)
        points += [(x, y), (x + (nx - x) * t + rng.uniform(-0.012, 0.012), y + (ny - y) * t)]
    n = len(points)
    inner, ridge, outer = [], [], []
    for i, (x, y) in enumerate(points):
        ax, ay = points[i - 1]
        bx, by = points[(i + 1) % n]
        ox, oy, _ = norm((-(by - ay), bx - ax, 0.0))
        if ox * x + oy * y * 0.3 < 0:
            ox, oy = -ox, -oy
        spike = rng.random() < 0.28
        w_in, w_out = rng.uniform(0.005, 0.035), rng.uniform(0.11, 0.26) if spike else rng.uniform(0.015, 0.075)
        lift = rng.uniform(0.02, 0.07)
        inner.append((x - ox * w_in, y - oy * w_in, rng.uniform(-0.05, 0.0)))
        ridge.append((x + ox * w_out * 0.3, y + oy * w_out * 0.3, lift))
        lean = rng.uniform(-0.05, 0.05) if spike else 0.0
        outer.append((x + ox * w_out - oy * lean, y + oy * w_out + ox * lean, rng.uniform(-0.03, 0.02)))
    uvs = [[(i / n, v) for i in range(n)] for v in (0.0, 0.35, 1.0)]
    return Facets(lattice([inner, ridge, outer], uvs))


def flat_uv(points, normal, shift):
    """UVs in the plane of a face, a tile a metre, V up it as far as it can."""
    n = Vector(normal).normalized()
    up = Vector((0, 1, 0)) if abs(n.y) < 0.95 else Vector((0, 0, 1))
    u = up.cross(n).normalized()
    v = n.cross(u)
    return [(Vector(p).dot(u) + shift[0], Vector(p).dot(v) + shift[1]) for p in points]


def chipped(points, cuts, rng):
    """The hull of `points` with pieces struck off: `cuts` gives planes (a point
    and an outward normal); what is outside each is gone."""
    bm = bmesh.new()
    for p in points:
        bm.verts.new(p)
    bmesh.ops.convex_hull(bm, input=bm.verts[:])
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(1.0), verts=bm.verts[:], edges=bm.edges[:])
    for at, way in cuts:
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-5,
                               plane_co=at, plane_no=way, clear_outer=True)
        rim = [e for e in bm.edges if e.is_boundary]
        if rim:
            bmesh.ops.holes_fill(bm, edges=rim, sides=0)
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=0.004)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    faces = []
    for f in bm.faces:
        ps = [tuple(v.co) for v in f.verts]
        if len(ps) > 2 and f.calc_area() > 1e-6:
            faces.append(list(zip(ps, flat_uv(ps, f.normal, (rng.random(), rng.random())))))
    bm.free()
    return faces


def crystal():
    rng = random.Random(SEED + 3)
    top, low = Vector((0.03, 1.0, -0.02)), Vector((-0.02, -1.0, 0.02))
    belt = []
    for k, (r, y) in enumerate(((0.56, 0.03), (0.50, -0.06), (0.58, 0.05), (0.52, -0.02))):
        a = math.radians(90.0 * k + rng.uniform(-9, 9) + 45.0)
        belt.append(Vector((r * math.sin(a), y, -r * math.cos(a))))
    edges = [(p, q) for p in belt for q in (top, low)] + list(zip(belt, belt[1:] + belt[:1]))
    cuts = []
    for a, b in edges:
        for _ in range(2):
            at = a.lerp(b, rng.uniform(0.12, 0.88))
            # Square to the edge, near enough, so a chip takes the edge alone.
            flat = Vector((at.x, 0.0, at.z)).normalized()
            rise = 0.0 if abs(a.y) < 0.5 and abs(b.y) < 0.5 else math.copysign(0.45, b.y)
            way = (flat + Vector((0.0, rise, 0.0)) + Vector([rng.uniform(-0.20, 0.20) for _ in range(3)])).normalized()
            cuts.append((at - way * rng.uniform(0.012, 0.030), way))
    for tip, sign in ((top, 1.0), (low, -1.0)):
        way = Vector((rng.uniform(-0.7, 0.7), sign, rng.uniform(-0.7, 0.7))).normalized()
        cuts.append((tip - way * 0.07, way))
    return Facets(chipped([top, low] + belt, cuts, rng), (0.0, 0.0, 0.0))


def chunk():
    rng = random.Random(SEED + 4)
    points = [Vector((x * 0.30, y * 0.52, z * 0.22)) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    cuts = []
    for _ in range(15):
        way = Vector((rng.gauss(0, 1), rng.gauss(0, 0.75), rng.gauss(0, 1))).normalized()
        reach = 1.0 / math.sqrt((way.x / 0.27) ** 2 + (way.y / 0.50) ** 2 + (way.z / 0.20) ** 2)
        cuts.append((way * reach * rng.uniform(0.92, 1.2), way))
    return Facets(chipped(points, cuts, rng), (0.0, 0.0, 0.0))


def knapped(rows, across, wide, thick, rng, place):
    """A blade worked from both faces, thin ragged edges round a thick middle:
    `wide(t)` gives its left and right edge, `place` sets it in the world."""
    front, back, uvs = [], [], []
    for i in range(rows + 1):
        t = i / rows
        left, right = wide(t)
        line_f, line_b, line_uv = [], [], []
        for j in range(across + 1):
            s = j / across
            rim = i in (0, rows) or j in (0, across)
            wob = 0.0 if rim else 1.0
            x = left + (right - left) * (s + wob * rng.uniform(-0.28, 0.28) / across)
            y = t + wob * rng.uniform(-0.30, 0.30) / rows
            z = 0.0 if rim else thick * math.sin(math.pi * s) ** 0.6 * rng.uniform(0.45, 1.25)
            zb = 0.0 if rim else thick * math.sin(math.pi * s) ** 0.6 * rng.uniform(0.35, 1.0)
            line_f.append(place(x, y, z))
            line_b.append(place(x, y, -zb))
            line_uv.append((x + 0.5, y))
        front.append(line_f)
        back.append(line_b)
        uvs.append(line_uv)
    shifted = [[(u + 0.37, v + 0.21) for u, v in row] for row in uvs]
    faces = lattice(front, uvs, closed=False) + [list(reversed(f)) for f in lattice(back, shifted, closed=False)]
    area = lambda f: (Vector(f[1][0]) - Vector(f[0][0])).cross(Vector(f[2][0]) - Vector(f[0][0])).length
    return [f for f in faces if area(f) > 1e-6]


def blade():
    rng = random.Random(SEED + 5)
    rows = 13
    chips = [(rng.uniform(-0.055, 0.03), rng.uniform(-0.055, 0.03)) for _ in range(rows + 1)]

    def wide(t):
        a, b = chips[round(t * rows)]
        half = 0.30 * min(t / 0.42, 1.0) ** 0.7 * min((1.0 - t) / 0.50, 1.0) ** 0.85
        lean = 0.07 * math.sin(2.6 * t + 0.4) - 0.03
        ends = 0.0 if t in (0.0, 1.0) else 1.0
        return lean - half - a * ends, lean + half * 0.86 + b * ends

    # Bent a little round the one it guards, outward -Z.
    place = lambda x, y, z: (x * 0.98, y - 0.5, -(1.0 - 0.45 * x * x) - z)
    return Facets(knapped(rows, 5, wide, 0.060, rng, place))


def splinters():
    rng = random.Random(SEED + 6)
    faces = []
    for k in range(9):
        a = (k + rng.uniform(-0.35, 0.35)) / 9 * TAU
        r, y0 = rng.uniform(0.78, 1.08), rng.uniform(-0.42, 0.42)
        long, fat = rng.uniform(0.12, 0.34), rng.uniform(0.025, 0.06)
        axis = Vector((rng.gauss(0, 0.5), 1.0, rng.gauss(0, 0.5))).normalized()
        side = axis.orthogonal().normalized()
        other = axis.cross(side)
        at = Vector((r * math.sin(a), y0, -r * math.cos(a)))
        sides = 4 if k % 2 else 5
        low, top = at - axis * long * rng.uniform(0.35, 0.6), at + axis * long * rng.uniform(0.4, 0.65)
        belt = []
        for j in range(sides):
            w = (j + rng.uniform(-0.25, 0.25)) / sides * TAU
            belt.append(at + (side * math.cos(w) + other * math.sin(w)) * fat * rng.uniform(0.6, 1.5) + axis * long * rng.uniform(-0.15, 0.15))
        for j in range(sides):
            p, q = belt[j], belt[(j + 1) % sides]
            u0, u1 = j / sides + k * 0.31, (j + 1) / sides + k * 0.31
            for tip, v in ((top, 1.0), (low, 0.0)):
                tri = [(tuple(p), (u0, 0.5)), (tuple(q), (u1, 0.5)), (tuple(tip), ((u0 + u1) / 2, v))]
                n = (q - p).cross(tip - p)
                faces.append(tri if n.dot(p + q - at * 2) > 0 else tri[::-1])
    return Facets(faces)


def broken_ring():
    rng = random.Random(SEED + 7)
    faces, u = [], 0.0
    while u < 1.0:
        wide = rng.uniform(0.020, 0.062)
        end = min(u + wide, 1.0)
        if rng.random() > 0.20 and end - u > 0.012:
            gap_ = rng.uniform(0.0008, 0.005)
            a, b = u + gap_, end - gap_
            kick = rng.uniform(0.02, 0.15) * (2.0 if rng.random() < 0.15 else 1.0)
            tip = rng.uniform(-0.5, 0.5) * kick
            row = lambda r, y, spread=0.02: [(r * rng.uniform(1 - spread, 1 + spread), y0) for y0 in y]
            inner = row(rng.uniform(0.70, 0.86), (0.0, 0.0), 0.04)
            crest = row(rng.uniform(0.90, 0.97), (max(kick - tip, 0.01), max(kick + tip, 0.01)))
            foot = row(rng.uniform(0.96, 1.04), (0.0, 0.0), 0.03)
            at = lambda t, ry: (ry[0] * math.sin(TAU * t), ry[1], -ry[0] * math.cos(TAU * t))
            ps = [[at(a, r[0]), at((a + b) / 2 + rng.uniform(-0.3, 0.3) * (b - a), (r[0][0] * rng.uniform(0.97, 1.03), (r[0][1] + r[1][1]) / 2 * rng.uniform(0.7, 1.25))), at(b, r[1])] for r in (inner, crest, foot)]
            uv = [[(a, v), ((a + b) / 2, v), (b, v)] for v in (0.0, 0.7, 1.0)]
            faces += lattice(ps, uv, closed=False)
            # The broken sides, so a kicked slab has a thickness.
            for c, t in ((0, a), (2, b)):
                # U runs on over it, or the layer would smear.
                tri = [(ps[r][c], (t + 0.04 * n, v)) for n, (r, v) in enumerate(((0, 0.0), (1, 0.7), (2, 0.2)))]
                faces.append(tri if c else tri[::-1])
        u = end
    return Facets(faces)


def broken_dome():
    rng = random.Random(SEED + 8)
    faces = []
    panes = [(0.02, 20, 0.36), (0.17, 33, 0.40), (0.33, 17, 0.33), (0.46, 38, 0.36), (0.62, 22, 0.42), (0.78, 36, 0.34), (0.90, 15, 0.27)]
    for turn, lat, half in panes:
        a, l = TAU * (turn + rng.uniform(-0.02, 0.02)), math.radians(lat)
        n = Vector((math.cos(l) * math.sin(a), math.sin(l), -math.cos(l) * math.cos(a)))
        u = Vector((0, 1, 0)).cross(n).normalized()
        v = n.cross(u)
        count = 11
        edge = []
        for k in range(count):
            w = (k + rng.uniform(-0.3, 0.3)) / count * TAU
            r = half * rng.uniform(0.62, 1.18) * (1.0 if k % 2 else 0.86)
            edge.append((r * math.cos(w) * 1.15, r * math.sin(w)))
        mid = [(x * rng.uniform(0.42, 0.62), y * rng.uniform(0.42, 0.62)) for x, y in edge]
        def on(p):
            q = (n + u * p[0] + v * p[1]).normalized() * rng.uniform(0.985, 1.0)
            return (q.x, max(q.y, 0.0), q.z)
        shift = (rng.random(), rng.random())
        uv = lambda p: (p[0] + shift[0], p[1] + shift[1])
        rows = [[on(p) for p in edge], [on(p) for p in mid]]
        faces += lattice(rows, [[uv(p) for p in edge], [uv(p) for p in mid]])
        heart, flat = on((0.0, 0.0)), uv((0.0, 0.0))
        for k in range(count):
            j = (k + 1) % count
            faces.append([(rows[1][k], uv(mid[k])), (rows[1][j], uv(mid[j])), (heart, flat)])
    return Facets(faces, (0.0, 0.0, 0.0))


def shipped(name):
    """The faces of `name` as assets/vfx/shapes.glb has them now."""
    with open("assets/vfx/shapes.glb", "rb") as file:
        data = file.read()
    size = struct.unpack_from("<I", data, 12)[0]
    gltf, blob = json.loads(data[20:20 + size]), data[28 + size:]
    part = next(m for m in gltf["meshes"] if m["name"] == name)["primitives"][0]

    def read(index):
        acc = gltf["accessors"][index]
        view = gltf["bufferViews"][acc["bufferView"]]
        kind = {5123: "H", 5125: "I", 5126: "f"}[acc["componentType"]]
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[acc["type"]]
        at = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        flat = struct.unpack_from(f"<{acc['count'] * wide}{kind}", blob, at)
        return flat if wide == 1 else [flat[i:i + wide] for i in range(0, len(flat), wide)]

    points, uvs = read(part["attributes"]["POSITION"]), read(part["attributes"]["TEXCOORD_0"])
    order = read(part["indices"])
    return Facets([[(points[k], (uvs[k][0], 1.0 - uvs[k][1])) for k in order[i:i + 3]]
                   for i in range(0, len(order), 3)])


def rock(name):
    """A stone render_told.py carved and cut down, its baked light in the
    `rubble` layer; smooth, for that light has its faces in it. Where its cache is
    gone, the shipped file still has the stone."""
    cache = "target/vfx-cache/told/rocks.json"
    if not os.path.exists(cache):
        return shipped(name)
    with open(cache, encoding="utf-8") as file:
        faces = json.load(file)[name]
    corners, uvs = [], []
    for face in faces:
        for x, y, z, u, v in face:
            corners.append((x, y, z))
            uvs.append((u, 1.0 - v))  # the exporter counts V from the top
    return Facets([[(p, uv) for p, uv in zip(corners[i:i + 3], uvs[i:i + 3])] for i in range(0, len(corners), 3)])


def pour():
    """What runs out of a chest: out over its front (-Z) and down to the
    floor 1.3 below, spreading there; two sheets, one bowed the other way,
    so it has a side from every side. U runs down it, a tile a metre."""
    faces = []
    steps, across = 14, 4
    way = [(0.0, 0.02), (0.02, -0.07), (-0.10, -0.15), (-0.34, -0.185), (-0.70, -0.20), (-1.05, -0.22), (-1.24, -0.28), (-1.285, -0.46), (-1.29, -0.72)]
    def on(t):
        t *= len(way) - 1
        i = min(int(t), len(way) - 2)
        f = t - i
        return [a + (b - a) * f for a, b in zip(way[i], way[i + 1])]
    for bow, wide in ((0.10, 1.0), (-0.05, 0.72)):
        rows, uvs, gone, last = [], [], 0.0, None
        for i in range(steps + 1):
            t = i / steps
            y, z = on(t)
            gone += math.dist((y, z), last) if last else 0.0
            last = (y, z)
            half = wide * (0.10 + 0.05 * t + 0.20 * max(0.0, t - 0.72) / 0.28)
            row, uv = [], []
            for j in range(across + 1):
                s = 2 * j / across - 1
                flat = min(1.0, max(0.0, (1 - t) / 0.3))
                row.append((half * s, y + 0.004 * (bow > 0), z - bow * (1 - s * s) * flat))
                uv.append((gone + (0.37 if bow < 0 else 0.0), 0.16 + 0.68 * j / across))
            rows.append(row)
            uvs.append(uv)
        faces += lattice(rows, uvs, closed=False)
    return Facets(faces)


def mat():
    """A sheet on the floor, 1 across, its picture's top forward (-Z)."""
    rows = [[(x / 4 - 0.5, 0.0, z / 4 - 0.5) for x in range(5)] for z in range(5)]
    uvs = [[(x / 4, 1.0 - z / 4) for x in range(5)] for z in range(5)]
    return Facets(lattice(rows, uvs, closed=False))



def cut():
    """Three sheets through one line, 1 long and 1 across, 60 degrees apart round
    it: a flash of an edge that stands in the world and is a line from any side."""
    faces = []
    for sheet in range(3):
        turn = math.radians(90.0 + 60.0 * sheet)
        y, z = math.sin(turn), math.cos(turn)
        rows = [[(x, y * v, z * v) for x in (-0.5, 0.5)] for v in (-0.5, 0.5)]
        uvs = [[(x, 0.5 - v) for x in (0.0, 1.0)] for v in (-0.5, 0.5)]
        faces += lattice(rows, uvs, closed=False)
    return Facets(faces)


def rift():
    """Two upright sheets through one line, square to each other: a rip in the air
    whose first sheet lies across the way it was made (Z) and whose second is what
    shows of it from the side."""
    faces = []
    for ax, az in ((1.0, 0.0), (0.0, 1.0)):
        rows = [[(ax * u, y, az * u) for u in (-0.5, 0.5)] for y in (-0.5, 0.5)]
        uvs = [[(u, v) for u in (0.0, 1.0)] for v in (1.0, 0.0)]
        faces += lattice(rows, uvs, closed=False)
    return Facets(faces)


def spike(top, low, belt, rng):
    """A solid from `top` to `low` round the points of `belt`."""
    middle = (Vector(top) + Vector(low)) / 2
    faces = []
    for p, q in zip(belt, belt[1:] + belt[:1]):
        for end in (top, low):
            ps = [Vector(p), Vector(q), Vector(end)]
            normal = (ps[1] - ps[0]).cross(ps[2] - ps[0])
            if normal.dot(sum(ps, Vector()) / 3 - middle) < 0:
                ps.reverse()
                normal = -normal
            faces.append(list(zip([tuple(v) for v in ps], flat_uv(ps, normal, (rng.random(), rng.random())))))
    return faces


def sliver():
    rng = random.Random(SEED + 31)
    belt = [(-0.17, -0.10, 0.012), (0.02, 0.06, 0.05), (0.15, 0.13, -0.01), (0.01, -0.05, -0.045)]
    return Facets(spike((0.05, 0.5, 0.0), (-0.03, -0.5, 0.01), belt, rng))


def maw():
    rng = random.Random(SEED + 32)
    faces, count = [], 34
    for k in range(count):
        y = 1.0 - 2.0 * (k + 0.5) / count + rng.uniform(-0.03, 0.03)
        turn = k * 2.399963 + rng.uniform(-0.25, 0.25)
        ring = math.sqrt(max(0.0, 1.0 - y * y))
        out = Vector((ring * math.sin(turn), y, -ring * math.cos(turn)))
        side = out.cross(Vector((0, 1, 0))).normalized()
        up = side.cross(out)
        roll = rng.uniform(-0.9, 0.9)
        side, up = side * math.cos(roll) + up * math.sin(roll), up * math.cos(roll) - side * math.sin(roll)
        root = out * rng.uniform(0.98, 1.12)
        point = root - out * rng.uniform(0.22, 0.5) + up * rng.uniform(-0.34, 0.34)
        wide, thick = rng.uniform(0.05, 0.10), rng.uniform(0.14, 0.26)
        neck = root - out * 0.08
        belt = [neck + side * wide, neck + up * thick, neck - side * wide * 0.7, neck - up * thick * 0.8]
        faces += spike(point, root + out * 0.05, belt, rng)
    return Facets(faces)


def slab():
    """The iron of the `verdict` layer as a thing: 1 its picture's side, upright
    and across, 0.07 thick, its foot cut on the slant; its torn top is the
    picture's own. Its edges wear the iron of its face."""
    left, right, top = 146 / 512, 366 / 512, 88 / 512
    foot = lambda s: (462 - (462 - 396) * s) / 512
    thick, faces = 0.035, []
    at = lambda px, py, z: ((px - 0.5, 0.5 - py, z), (px, 1.0 - py))
    across, down = 2, 2
    grid = [[(left + (right - left) * i / across, top + (foot(i / across) - top) * j / down) for i in range(across + 1)] for j in range(down + 1)]
    for z in (thick, -thick):
        rows = [[at(x, y, z)[0] for x, y in row] for row in grid]
        uvs = [[at(x, y, z)[1] for x, y in row] for row in grid]
        faces += lattice(rows, uvs, closed=False)
    lines = [([r[0] for r in grid], (0.09, 0.0)), ([r[-1] for r in grid], (-0.09, 0.0)), (grid[-1], (0.0, -0.09))]
    for line, (dx, dy) in lines:
        rows = [[(x - 0.5, 0.5 - y, z) for x, y in line] for z in (thick, -thick)]
        uvs = [[(x + dx * k, 1.0 - (y + dy * k)) for x, y in line] for k in (0.3, 1.0)]
        faces += lattice(rows, uvs, closed=False)
    return Facets(faces, (0.0, 0.04, 0.0))


def dagger():
    """A short blade along +X, 1 from pommel to point: ridged on both sides,
    a guard, a grip. All of it wears the iron of the `verdict` layer."""
    faces = []
    uv = lambda p: (0.5 + 0.42 * p[0], 0.56 + 0.8 * p[1] + 0.8 * p[2])
    def rings(rings_):
        for a, b in zip(rings_, rings_[1:]):
            n = len(a)
            for i in range(n):
                k = (i + 1) % n
                for tri in ((a[i], a[k], b[k]), (a[i], b[k], b[i])):
                    if (Vector(tri[1]) - Vector(tri[0])).cross(Vector(tri[2]) - Vector(tri[0])).length > 1e-7:
                        middle = sum(tri_p[0] for tri_p in tri) / 3
                        faces.append(([(p, uv(p)) for p in tri], middle))
    # The blade: four faces a length, edge up and down, ridge to both sides.
    cut = lambda x, h, t, lean=0.0: [(x, h + lean, 0.0), (x, lean, t), (x, -h + lean, 0.0), (x, lean, -t)]
    rings([cut(-0.16, 0.0, 0.0), cut(-0.16, 0.050, 0.017), cut(0.02, 0.058, 0.018), cut(0.22, 0.052, 0.016, 0.004), cut(0.38, 0.034, 0.011, 0.008), cut(0.50, 0.0, 0.0, 0.014)])
    # The guard, the grip and the pommel.
    box = lambda x, h, t: [(x, h, t), (x, -h, t), (x, -h, -t), (x, h, -t)]
    rings([box(-0.195, 0.0, 0.0), box(-0.195, 0.085, 0.022), box(-0.155, 0.105, 0.022), box(-0.155, 0.0, 0.0)])
    rings([box(-0.44, 0.0, 0.0), box(-0.44, 0.017, 0.015), box(-0.31, 0.022, 0.019), box(-0.18, 0.016, 0.014), box(-0.18, 0.0, 0.0)])
    rings([box(-0.50, 0.0, 0.0), box(-0.485, 0.030, 0.026), box(-0.445, 0.030, 0.026), box(-0.43, 0.0, 0.0)])
    turned = []
    for corners, x in faces:
        a, b, c = (Vector(p) for p, _ in corners)
        out = (a + b + c) / 3 - Vector((x, 0.0, 0.0))
        # The caps face along the blade: away from the middle of their part.
        flat = (b - a).cross(c - a)
        if abs(flat.normalized().x) > 0.95:
            out = Vector((1.0 if any(abs(x - at) < 1e-3 for at in (-0.155, -0.18, -0.43)) else -1.0, 0.0, 0.0))
        turned.append(corners if flat.dot(out) > 0 else corners[::-1])
    return Facets(turned)


def tongue(theta, out, wide, tall, lean, curl, skew, turn):
    """One wide tongue standing `out` from the middle at `theta`: hollow like a
    petal, broad below its middle, leaning out by `lean` and bending by `curl`
    toward its tip. `turn` (radians) turns it about its own middle, so a ring of
    them never shows only edges at its sides."""
    across, up = 2, 5

    def pos(i, j):
        s, t = 2 * i / across - 1, j / up
        half = wide / 2 * (0.7 + 0.5 * math.sin(math.pi * min(t * 1.3, 1.0))) * (1 - 0.35 * t ** 3)
        far = out + lean * t ** 1.7 - 0.12 * wide * s * s + s * half * math.sin(turn)
        side = s * half * math.cos(turn) + curl * t * t
        dx, dz = heading(theta)
        ax, az = heading(theta + math.pi / 2)
        return (far * dx + side * ax, tall * t + skew * s * tall * (1 - t), far * dz + side * az)

    # The sheet's own way out at each of its points (`sheer` reads it).
    ways = {}
    for i in range(across + 1):
        for j in range(up + 1):
            a, b = pos(max(i - 1, 0), j), pos(min(i + 1, across), j)
            c, d = pos(i, max(j - 1, 0)), pos(i, min(j + 1, up))
            u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(c, d)]
            n = norm((u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]))
            dx, dz = heading(theta)
            ways[pos(i, j)] = n if n[0] * dx + n[2] * dz >= 0 else tuple(-x for x in n)
    return Grid(across, up, pos, lambda i, j: (i / across, j / up), lambda p, centre: ways.get(p) or radial_normal(p, centre))


def tongues(count, out, wide, tall, lean, turn, seed):
    """Tongues round the middle, no two of a size, some close together."""
    rng = random.Random(SEED + seed)
    made = []
    for k in range(count):
        big = 0.45 + 0.55 * rng.random() ** 0.8
        made.append(tongue(
            TAU * (k + rng.uniform(-0.38, 0.38)) / count, out * rng.uniform(0.82, 1.1), wide * (0.65 + 0.5 * big),
            tall * big, lean * rng.uniform(0.3, 1.4), wide * rng.choice((-1, 1)) * rng.uniform(0.25, 0.7), rng.uniform(-0.05, 0.05),
            turn * rng.choice((-1, 1)) * rng.uniform(0.6, 1.2)))
    return Sheets(made)


def licks():
    return tongues(7, 0.42, 0.8, 1.0, 0.14, 0.8, 10)


def surge():
    return tongues(26, 0.92, 0.32, 0.2, 0.1, 0.3, 11)


def grit():
    """Broken stone thrown up: 20 bits of unlike size in a ball of 1 across,
    fewer toward its middle, each wearing a piece of the `rubble` layer."""
    rng = random.Random(SEED + 9)
    faces = []
    for k in range(20):
        way = Vector([rng.gauss(0, 1) for _ in range(3)]).normalized()
        at = way * 0.5 * rng.uniform(0.35, 1.0)
        big = 0.020 + 0.050 * rng.random() ** 2.6
        turn = Vector([rng.gauss(0, 1) for _ in range(3)]).normalized()
        side = turn.orthogonal().normalized()
        other = turn.cross(side)
        spin = lambda x, y, z: at + (side * x + turn * y + other * z) * big
        r = lambda: rng.uniform(0.6, 1.25)
        belt = [spin(r(), rng.uniform(-.3, .3), 0.2), spin(0.2, rng.uniform(-.3, .3), r()), spin(-r(), rng.uniform(-.3, .3), -0.2), spin(-0.2, rng.uniform(-.3, .3), -r())]
        tips = [spin(rng.uniform(-.3, .3), r() * 0.8, 0.0), spin(rng.uniform(-.3, .3), -r() * 0.8, 0.0)]
        u, v = rng.uniform(0.1, 0.8), rng.uniform(0.1, 0.8)
        for tip in tips:
            for j in range(4):
                p, q = belt[j], belt[(j + 1) % 4]
                tri = [(tuple(p), (u, v)), (tuple(q), (u + 0.1, v)), (tuple(tip), (u + 0.05, v + 0.1))]
                n = (q - p).cross(tip - p)
                faces.append(tri if n.dot((p + q + tip) / 3 - at) > 0 else tri[::-1])
    return Facets(faces)


# ---------------------------------------------------------------- bone, dead hands and cloth

def limb(path, girths, around, uv, place=lambda p: p):
    """A closed tube along `path` (its ends shut), `girths` its half width and half
    thickness at each point; the first is across the frame's side, which starts
    along X. `uv` is the (u, v, du, dv) piece of a layer it wears, V along it."""
    path = [Vector(p) for p in path]
    girths = [g if isinstance(g, tuple) else (g, g) for g in girths]
    side, rows = Vector((1.0, 0.0, 0.0)), []
    for k, p in enumerate(path):
        way = (path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)]).normalized()
        side = (side - way * side.dot(way)).normalized()
        rows.append((p, side, way.cross(side), girths[k]))
    rows = [(rows[0][0], *rows[0][1:3], (0.0, 0.0))] + rows + [(rows[-1][0], *rows[-1][1:3], (0.0, 0.0))]
    last = len(rows) - 1
    ways = {}

    def pos(i, j):
        p, a, b, (wide, thick) = rows[j]
        turn = TAU * (i % around) / around
        at = p + a * math.cos(turn) * wide + b * math.sin(turn) * thick
        out = a * math.cos(turn) * max(thick, 1e-4) + b * math.sin(turn) * max(wide, 1e-4)
        if j in (0, last):
            out = (rows[1][0] - rows[2][0]) if j == 0 else (rows[last - 1][0] - rows[last - 2][0])
        at = tuple(place(at))
        ways[at] = norm(tuple(Vector(place(p + out.normalized())) - Vector(place(p))))
        return at

    def normal(p, centre):
        if p in ways:
            return ways[p]
        near = min(ways, key=lambda q: sum((a - b) ** 2 for a, b in zip(p, q)))
        return ways[near]

    def key(i, j):
        return ("end", j) if j in (0, last) else (i % around, j)

    u, v, du, dv = uv
    # There and back, so the grain meets itself round the back.
    return Grid(around, last, pos, lambda i, j: (u + du * (1 - abs(2 * i / around - 1)), v + dv * j / last), normal, key)


GRAIN = (0.36, 0.22, 0.24, 0.5)  # the plain middle of the `verdict` layer


def dead_hand(rng, bend, splay, place, fine, stout=1.0, stub=False):
    """A forearm out of the ground and a long, knuckled hand on it, 1 m tall;
    `bend` (degrees) is how far each finger joint closes toward +Z. A `stub` has
    no forearm, only a torn wrist."""
    r = lambda a, b: rng.uniform(a, b)
    sway = r(-0.05, 0.05)
    wrist = Vector((sway, 0.50, 0.0))
    arm = [(-sway, -0.12, -0.05), (0.004, 0.17, -0.045), (0.0, 0.32, -0.03), wrist]
    if stub:
        parts = [limb([wrist - Vector((0.012, 0.14, 0.012)), wrist - Vector((0, 0.07, 0.006)), wrist], [(0.010 * stout, 0.008 * stout), (0.029 * stout, 0.022 * stout), (0.027 * stout, 0.020 * stout)], 5, GRAIN, place)]
    else:
        parts = [limb(arm, [(0.034 * stout, 0.032 * stout), (0.052 * stout, 0.040 * stout), (0.040 * stout, 0.030 * stout), (0.027 * stout, 0.020 * stout)], 6 if fine else 5, GRAIN, place)]
    tip = wrist + Vector((0.0, 0.19, 0.035))
    parts.append(limb([wrist - Vector((0, 0.03, 0)), wrist + Vector((0, 0.09, 0.0)), tip], [(0.038 * stout, 0.026 * stout), (0.075 * stout, 0.028 * stout), (0.082 * stout, 0.020 * stout)], 6 if fine else 5, GRAIN, place))
    for k in range(4):
        across = (k - 1.5) / 1.5
        at = tip + Vector((across * 0.066 * stout, -0.012 - 0.018 * across * across, 0.0))
        lean = math.radians(splay * across + r(-5, 5))
        tilt, long = math.radians(12 + r(-6, 10)), (0.100, 0.118, 0.112, 0.088)[k] * r(0.92, 1.1)
        path = [at]
        for joint, share in enumerate((1.0, 0.72, 0.62)):
            way = Vector((math.sin(lean) * math.cos(tilt), math.cos(lean) * math.cos(tilt), math.sin(tilt)))
            if fine:
                path.append(path[-1] + way * long * share * 0.5)
            path.append(path[-1] + way * long * share * (0.5 if fine else 1.0))
            tilt += math.radians(bend * r(0.8, 1.25))
        thick = [0.021, 0.014, 0.020, 0.012, 0.017, 0.012, 0.004] if fine else [0.021, 0.018, 0.015, 0.004]
        parts.append(limb(path, [t * stout for t in thick], 4 if fine else 3, GRAIN, place))
    side = rng.choice((-1, 1))
    base = wrist + Vector((side * 0.05, 0.05, 0.01))
    path = [base, base + Vector((side * 0.065, 0.06, 0.045)), base + Vector((side * 0.075, 0.125, 0.105)), base + Vector((side * 0.05, 0.165, 0.165))]
    parts.append(limb(path, [t * stout for t in (0.022, 0.018, 0.015, 0.004)], 4 if fine else 3, GRAIN, place))
    return parts


def hand():
    rng = random.Random(SEED + 40)
    return Sheets(dead_hand(rng, 26.0, 13.0, lambda p: p, True, 1.2))


def grasp():
    """Five arms out of the floor, leaning in from uneven places and heights."""
    rng = random.Random(SEED + 43)
    parts = []
    for turn, out, tall, bend in ((12, 0.34, 0.98, 34), (80, 0.27, 0.56, 46), (148, 0.40, 1.13, 28), (214, 0.27, 0.68, 48), (296, 0.38, 0.84, 38)):
        theta = math.radians(turn)
        lean, roll = rng.uniform(0.16, 0.30), rng.uniform(-0.25, 0.25)

        def place(p, theta=theta, out=out, tall=tall, lean=lean, roll=roll):
            x, y, z = (c * tall for c in p)
            x, y = x * math.cos(roll) - y * math.sin(roll), y * math.cos(roll) + x * math.sin(roll)
            y, z = y * math.cos(lean) - z * math.sin(lean), z * math.cos(lean) + y * math.sin(lean)
            dx, dz = heading(theta)
            ax, az = heading(theta + math.pi / 2)
            far = out - z
            return Vector((dx * far - ax * x, y - 0.06, dz * far - az * x))

        parts += dead_hand(rng, bend, 17.0, place, False, rng.uniform(0.92, 1.3))
    return Sheets(parts)


def bone():
    path = [(0.0, -0.5, 0.0), (0.012, -0.44, 0.0), (0.006, -0.34, 0.0), (0.02, 0.0, 0.012), (0.004, 0.33, 0.0), (0.0, 0.43, 0.0), (0.012, 0.5, 0.0)]
    return limb(path, [(0.05, 0.035), (0.085, 0.055), (0.036, 0.034), (0.029, 0.029), (0.036, 0.034), (0.075, 0.052), (0.06, 0.05)], 7, GRAIN)


def ribs():
    rng = random.Random(SEED + 41)
    back = [0.42 - 0.07 * k for k in range(13)]  # a knuckle at every second point
    parts = [limb([(0.0, y, 0.265 - 0.05 * abs(y) + 0.02 * (k % 2)) for k, y in enumerate(back)], [(0.05, 0.04) if k % 2 else (0.022, 0.022) for k in range(13)], 5, GRAIN)]
    for k in range(5):
        for side in (-1, 1):
            high = 0.37 - 0.15 * k + rng.uniform(-0.035, 0.035)
            wide, deep = (0.25, 0.31, 0.335, 0.33, 0.30)[k], (0.20, 0.25, 0.27, 0.26, 0.22)[k]
            end = (150, 158, 150, 128, 96)[k] + rng.uniform(-14, 8) - (62 if (k, side) in ((1, 1), (3, -1)) else 0)
            path = []
            for j in range(8):
                turn = math.radians(6 + (end - 6) * j / 7)
                drop = (0.19 - 0.02 * k) * (j / 7) - 0.03 * math.sin(math.pi * j / 7) + 0.05 * (j / 7) ** 2
                path.append((side * wide * math.sin(turn), high - drop, deep * math.cos(turn)))
            parts.append(limb(path, [(0.022, 0.030), (0.016, 0.026), (0.015, 0.027), (0.016, 0.029), (0.016, 0.029), (0.015, 0.026), (0.013, 0.021), (0.006, 0.010)], 4, GRAIN))
    return Sheets(parts)


def nail():
    shaft = [(0.0, 0.0, 0.46), (0.004, 0.0, 0.1), (0.0, 0.006, -0.25), (0.0, 0.0, -0.5)]
    head = [(0.0, 0.0, 0.5), (0.0, 0.0, 0.485), (0.0, 0.0, 0.45), (0.0, 0.0, 0.435)]
    return Sheets([limb(shaft, [0.034, 0.030, 0.021, 0.002], 4, GRAIN),
                   limb(head, [(0.07, 0.055), (0.105, 0.09), (0.11, 0.095), (0.085, 0.07)], 6, GRAIN)])


def shroud():
    """Strips of a winding sheet, each folded along its fall, none as long as the next."""
    rng = random.Random(SEED + 42)
    parts = []
    for k in range(8):
        theta = TAU * (k + rng.uniform(-0.3, 0.3)) / 8
        wide, long = rng.uniform(0.24, 0.42), rng.uniform(0.45, 1.0)
        out, flare = rng.uniform(0.90, 1.05), rng.uniform(0.02, 0.16)
        waves, fold, slant = rng.uniform(1.2, 2.2), rng.uniform(0.02, 0.045), rng.uniform(-0.12, 0.12)
        start = rng.uniform(0.32, 0.6)

        def pos(i, j, theta=theta, wide=wide, long=long, out=out, flare=flare, waves=waves, fold=fold, slant=slant):
            s, t = 2 * i / 4 - 1, j / 6
            angle = theta + s * wide / 0.6 + slant * t
            hem = long * (1 + 0.16 * math.sin(3.1 * s + theta * 5) * t)
            far = 0.30 * out * (0.55 + 0.45 * min(1.0, t * 4)) + flare * t * t + fold * math.sin(math.pi * waves * s + 2.2 * t + theta) * min(1.0, 2 * t + 0.2)
            dx, dz = heading(angle)
            # Gathered over the crown, so nothing shows from above.
            up = 0.13 * max(0.0, 1 - 4 * t)
            far *= 1 - 0.92 * max(0.0, 1 - 6 * t)
            return (far * dx, up - hem * t, far * dz)

        ways = {}
        for i in range(5):
            for j in range(7):
                a, b, c, d = pos(max(i - 1, 0), j), pos(min(i + 1, 4), j), pos(i, max(j - 1, 0)), pos(i, min(j + 1, 6))
                n = (Vector(b) - Vector(a)).cross(Vector(d) - Vector(c)).normalized()
                p = pos(i, j)
                ways[p] = tuple(n) if n.x * p[0] + n.z * p[2] >= 0 else tuple(-n)
        parts.append(Grid(4, 6, pos, lambda i, j, start=start: (start + 0.05 * (i / 4 - 0.5), 0.55 + 0.09 * j / 6),
                          lambda p, centre, ways=ways: ways.get(p) or radial_normal(p, centre)))
    return Sheets(parts)


def wrap():
    rng = random.Random(SEED + 44)
    steps, turns = 30, 1.12

    def pos(i, j):
        t = i / steps
        theta = math.pi * 0.86 + TAU * turns * t
        dx, dz = heading(theta)
        loose = max(0.0, abs(2 * t - 1) - 0.86) / 0.14  # its two ends hang free
        far = 1.0 + 0.05 * math.sin(3 * theta + 0.6) + 0.10 * t + 0.25 * loose
        mid = 0.085 * dz + 0.03 * math.sin(theta * 2.3) - 0.10 * loose * loose
        wide = 0.060 + 0.012 * math.sin(theta * 3.7)
        return (0.200 * far * dx, mid + wide * (j - 0.5), 0.150 * far * dz)

    return Sheets([Grid(steps, 1, pos, lambda i, j: (0.37 + 0.2 * abs((i % 12) / 6 - 1), 0.25 + 0.12 * j), radial_normal)])


def mantle():
    """Few and large: what a body wears when bones have closed on it."""
    rng = random.Random(SEED + 45)
    back = [0.27 - 0.075 * k for k in range(8)]
    parts = [limb([(0.0, y, 0.250 + 0.022 * (k % 2)) for k, y in enumerate(back)], [(0.058, 0.034) if k % 2 else (0.026, 0.024) for k in range(8)], 5, GRAIN)]
    for k in range(4):
        for side in (-1, 1):
            high = 0.235 - 0.128 * k + rng.uniform(-0.012, 0.012)
            wide, deep = (0.215, 0.240, 0.238, 0.215)[k], (0.232, 0.262, 0.262, 0.236)[k]
            end = (158, 160, 146, 112)[k] + rng.uniform(-8, 6) - (58 if (k, side) == (2, 1) else 0)
            path, girths = [], []
            for j in range(7):
                t = j / 6
                turn = math.radians(8 + (end - 8) * t)
                drop = 0.10 * t - 0.035 * math.sin(math.pi * t)
                # Squarer than round, as a chest is: it clears the breast and the back.
                path.append((side * wide * abs(math.sin(turn)) ** 0.7, high - drop, math.copysign((deep + (0.105 + 0.45 * max(0.0, high - drop) if math.cos(turn) < 0 else 0.0)) * abs(math.cos(turn)) ** 0.7, math.cos(turn))))
                thick = 0.040 * (0.8 + 0.35 * t) if j < 6 else 0.014
                girths.append((0.017 if j < 6 else 0.008, thick) if 0 < j else (0.02, 0.024))
            parts.append(limb(path, girths, 5, GRAIN))
    # The breastbone: three plates run together, broken off below.
    parts.append(limb([(0.0, 0.225, -0.390), (0.004, 0.16, -0.420), (0.0, 0.075, -0.400), (0.008, -0.01, -0.352), (0.0, -0.085, -0.322)],
                      [(0.020, 0.010), (0.070, 0.022), (0.040, 0.020), (0.052, 0.020), (0.012, 0.008)], 6, GRAIN))
    for side in (-1, 1):
        # A shoulder blade beaten into a dome over the shoulder, its edge broken.
        torn = [rng.uniform(-0.10, 0.10) for _ in range(9)]
        middle = Vector((side * 0.245, 0.185, 0.0))
        lift = Vector((side * math.sin(0.62), math.cos(0.62), 0.0))
        cross = Vector((0.0, 0.0, 1.0)).cross(lift)

        def pos(i, j, out=0.0, torn=torn, middle=middle, lift=lift, cross=cross):
            turn = TAU * (i % 9) / 9
            fall = (1.32 + torn[i % 9]) * j / 3
            way = lift * math.cos(fall) + (cross * math.cos(turn) + Vector((0.0, 0.0, 1.0)) * math.sin(turn)) * math.sin(fall)
            far = 0.150 + out + 0.012 * math.cos(3 * turn) * (j / 3)
            return tuple(middle + Vector((way.x * far, way.y * far, way.z * far * 1.12)))

        face = lambda p, c, middle=middle: norm(tuple(Vector(p) - middle))
        weld = lambda i, j: "top" if j == 0 else (i % 9, j)
        wear = lambda i, j: (0.36 + 0.24 * abs(2 * i / 9 - 1), 0.22 + 0.5 * j / 3)
        parts.append(Grid(9, 3, pos, wear, face, weld))
        parts.append(Grid(9, 3, lambda i, j, pos=pos: pos(i, j, -0.02), wear, lambda p, c, face=face: tuple(-Vector(face(p, c))), weld))
        # Its ridge, a broken spur.
        parts.append(limb([(side * 0.150, 0.300, 0.03), (side * 0.255, 0.345, 0.035), (side * 0.350, 0.325, 0.04), (side * 0.440, 0.375 if side < 0 else 0.335, 0.05)],
                          [(0.014, 0.014), (0.030, 0.026), (0.028, 0.024), (0.004, 0.004)], 4, GRAIN))
    return Sheets(parts)


def clutch():
    """From behind and either side, no two fingers alike; the wrists end in tatters."""
    rng = random.Random(SEED + 46)
    parts = []
    for side, about, tall, tip in ((-1, 104, 0.47, 0.62), (1, 118, 0.44, 0.30)):
        dx, dz = heading(math.radians(side * about))
        out = Vector((dx, 0.0, dz))
        up = (Vector((0.0, math.cos(tip), 0.0)) + Vector((0.0, 0.0, -math.sin(tip)))).normalized()
        up = (up - out * up.dot(out)).normalized()
        across = up.cross(-out)

        def place(p, out=out, up=up, across=across, tall=tall):
            x, y, z = p
            return out * (0.150 - z * tall) + up * ((y - 0.66) * tall - 0.01) + across * (x * tall)

        parts += dead_hand(rng, 30.0, 17.0, place, False, 1.2, stub=True)
    return Sheets(parts)


def crown():
    """Three dead hands standing round a head, open to the sky, torn off at the wrist."""
    rng = random.Random(SEED + 49)
    parts = []
    for turn, out, tall, bend in ((28, 0.36, 0.86, 34), (150, 0.40, 1.05, 28), (262, 0.35, 0.72, 44)):
        dx, dz = heading(math.radians(turn))
        ax, az = heading(math.radians(turn + 90))
        lean = rng.uniform(0.12, 0.26)

        def place(p, dx=dx, dz=dz, ax=ax, az=az, out=out, tall=tall, lean=lean):
            x, y, z = p[0] * tall, (p[1] - 0.36) * tall, p[2] * tall
            y, z = y * math.cos(lean) - z * math.sin(lean), z * math.cos(lean) + y * math.sin(lean)
            far = out - z
            return Vector((dx * far - ax * x, y, dz * far - az * x))

        parts += dead_hand(rng, bend, 17.0, place, False, 1.35, stub=True)
    return Sheets(parts)


def casket():
    """Nine staves of bone shut round a body, bent in over its head, none like the next."""
    rng = random.Random(SEED + 48)
    parts = []
    for k in range(9):
        theta = TAU * (k + 0.5 + rng.uniform(-0.16, 0.16)) / 9
        tall, twist = rng.uniform(1.78, 2.00) - (0.62 if k in (2, 6) else 0.0), rng.uniform(-0.12, 0.12)
        c, d = math.cos(theta), math.sin(theta)

        def place(p, c=c, d=d):
            # Built in front (-Z), then turned about the body.
            x, y, z = p
            return Vector((x * c - z * d, y, x * d + z * c))

        path, girths = [], []
        for j in range(6):
            t = j / 5
            far = (0.36, 0.45, 0.47, 0.43, 0.30, 0.10)[j] + rng.uniform(-0.02, 0.02)
            path.append((twist * t + 0.03 * math.sin(5 * t + k), -0.03 + tall * t, -far))
            # Knuckled: thick at the foot and past the middle, narrow between.
            girths.append(((0.105, 0.066, 0.078, 0.108, 0.070, 0.012)[j] * rng.uniform(0.88, 1.12), (0.052, 0.036, 0.040, 0.050, 0.034, 0.008)[j]))
        parts.append(limb(path, girths, 5, GRAIN, place))
    return Sheets(parts)


def mire():
    """Slabs from uneven cells, each at its own tilt and height, over a bed of soil whose
    edge no compass drew."""
    rng = random.Random(SEED + 47)
    edge = [rng.uniform(-1, 1) for _ in range(5)]

    def reach(theta):
        return 0.90 + 0.05 * math.sin(3 * theta + edge[0] * 3) + 0.035 * math.sin(7 * theta + edge[1] * 3) + 0.02 * math.sin(13 * theta + edge[2] * 3)

    faces, dark = [], (0.34, 0.47)
    bitten = [reach(TAU * k / 40) + (0.02 if k % 2 else -0.045) * rng.uniform(0.3, 1.4) for k in range(40)]
    rim = [(far * math.sin(TAU * k / 40), 0.004, -far * math.cos(TAU * k / 40)) for k, far in enumerate(bitten)]
    for k in range(40):
        a, b = rim[k], rim[(k + 1) % 40]
        faces.append([((0.0, 0.004, 0.0), dark), (b, dark), (a, dark)])
    # Cells: the points of a shaken grid, each cut by the lines halfway to its neighbors.
    step = 0.235
    seeds = []
    for i in range(-5, 6):
        for j in range(-5, 6):
            x, z = (i + (j % 2) * 0.5) * step + rng.uniform(-0.115, 0.115), j * step * 0.9 + rng.uniform(-0.115, 0.115)
            seeds.append((x, z))
    stones = ((0.21, 0.53, 0.14, 0.14), (0.53, 0.53, 0.14, 0.14), (0.20, 0.04, 0.13, 0.12), (0.53, 0.07, 0.15, 0.15))
    for x, z in seeds:
        if math.hypot(x, z) > reach(math.atan2(x, -z)) - 0.055 or rng.random() < 0.10:
            continue
        cell = [(x + c * 0.3, z + d * 0.3) for c, d in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        for u, w in seeds:
            if (u, w) == (x, z) or math.hypot(u - x, w - z) > 0.62:
                continue
            mx, mz, nx, nz = (x + u) / 2, (z + w) / 2, u - x, w - z
            cut = []
            for a, b in zip(cell, cell[1:] + cell[:1]):
                da, db = (a[0] - mx) * nx + (a[1] - mz) * nz, (b[0] - mx) * nx + (b[1] - mz) * nz
                if da <= 0:
                    cut.append(a)
                if da * db < 0:
                    t = da / (da - db)
                    cut.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
            cell = cut
        if len(cell) < 3:
            continue
        # Nothing past the edge: that is where the area ends.
        cell = [(a * min(1.0, 0.96 / max(0.01, math.hypot(a, b))), b * min(1.0, 0.96 / max(0.01, math.hypot(a, b)))) for a, b in cell]
        # Corners nearer each other than a hand are one.
        kept = []
        for p in cell:
            if not kept or math.dist(p, kept[-1]) > 0.045:
                kept.append(p)
        if len(kept) > 3 and math.dist(kept[0], kept[-1]) <= 0.045:
            kept.pop()
        if len(kept) < 3:
            continue
        shrink = rng.uniform(0.76, 0.92)
        high = rng.uniform(0.010, 0.020) + (0.012 if rng.random() < 0.3 else 0.0)
        lean, way = rng.uniform(0.05, 0.20) + (0.16 if rng.random() < 0.3 else 0.0), rng.uniform(0, TAU)
        top = []
        for a, b in kept:
            c, d = (a - x) * shrink, (b - z) * shrink
            top.append((x + c, max(0.007, high + lean * (c * math.cos(way) + d * math.sin(way))), z + d))
        u, v, du, dv = rng.choice(stones)
        wear = lambda p: (u + du * (0.5 + (p[0] - x) / 0.42), v + dv * (0.5 + (p[2] - z) / 0.42))
        faces.append([(p, wear(p)) for p in top])
        for a, b in zip(top, top[1:] + top[:1]):
            low = lambda p: (x + (p[0] - x) * 1.03, 0.0, z + (p[2] - z) * 1.03)
            faces.append([(a, dark), (b, dark), (low(b), dark), (low(a), dark)])

    def under(corners):
        """A point each face looks away from: under its own slab, or under the bed."""
        n = len(corners)
        mx, my, mz = (sum(c[0][k] for c in corners) / n for k in range(3))
        if n == 3 and corners[0][0] == (0.0, 0.004, 0.0) or max(c[0][1] for c in corners) - min(c[0][1] for c in corners) < 0.0001:
            return (mx, -1.0, mz)
        near = min(seeds, key=lambda s: math.hypot(s[0] - mx, s[1] - mz))
        flat = all(c[0][1] > 0.001 for c in corners)
        return (mx, -1.0, mz) if flat else (near[0], my, near[1])

    return Facets(faces, under)


# ---------------------------------------------------------------- emblems and grave candles

def solid(rows, uv, loop=False):
    """A closed thing between rings of points, one way round and all as long: its
    ends shut, or with `loop` its last ring joined to its first. `uv` maps a point."""
    rows = [[tuple(p) for p in row] for row in rows]
    faces, n = [], len(rows[0])
    for a, b in zip(rows, rows[1:] + rows[:1] if loop else rows[1:]):
        for i in range(n):
            k = (i + 1) % n
            faces += [[a[i], a[k], b[k]], [a[i], b[k], b[i]]]
    if not loop:
        for row, way in ((rows[0], -1), (rows[-1], 1)):
            mid = tuple(sum(p[k] for p in row) / n for k in range(3))
            faces += [[mid, row[i], row[(i + 1) % n]][::way] for i in range(n)]
    faces = [f for f in faces if (Vector(f[1]) - Vector(f[0])).cross(Vector(f[2]) - Vector(f[0])).length > 1e-9]
    # Wound one way throughout: outward when it holds a positive volume.
    if sum(Vector(a).dot(Vector(b).cross(Vector(c))) for a, b, c in faces) < 0:
        faces = [f[::-1] for f in faces]
    return [[(p, uv(p)) for p in f] for f in faces]


IRON = lambda p: (0.48 + 0.26 * p[0] + 0.2 * p[2], 0.48 + 0.42 * p[1] + 0.2 * p[2])

# The grave slab's outline, from its chipped corner round over its arch.
STONE = [(0.24, -0.50), (0.34, -0.38), (0.35, -0.05), (0.345, 0.19), (0.28, 0.345), (0.16, 0.455), (0.0, 0.495), (-0.16, 0.455), (-0.28, 0.345), (-0.35, 0.19), (-0.345, -0.15), (-0.35, -0.50), (-0.05, -0.49)]


def headstone():
    """A grave slab broken in three that still holds, each piece a little out of
    its place, chamfered on both sides, 0.09 thick."""
    west, mid, east, top = (-0.348, 0.02), (0.03, 0.10), (0.348, 0.08), (0.07, 0.48)
    low = [(-0.17, -0.045), (-0.06, 0.07)]
    right, up = [(0.13, 0.02), (0.24, 0.11)], [(-0.04, 0.21), (0.08, 0.33)]
    foot = STONE[:3] + [east] + right[::-1] + [mid] + low[::-1] + [west] + STONE[10:]
    left = [west] + low + [mid] + up + [top, STONE[6], STONE[7], STONE[8], STONE[9]]
    side = [mid] + right + [east, STONE[3], STONE[4], STONE[5], top] + up[::-1]
    faces = []
    for poly, (dx, dy, dz), turn in ((foot, (0.0, -0.008, 0.0), 0.0), (left, (-0.008, 0.008, 0.012), 0.02), (side, (0.012, 0.004, -0.012), -0.03)):
        cx, cy = (sum(p[k] for p in poly) / len(poly) for k in (0, 1))
        ring = lambda keep, z: [(cx + dx + (x - cx) * keep * math.cos(turn) - (y - cy) * keep * math.sin(turn), cy + dy + (y - cy) * keep * math.cos(turn) + (x - cx) * keep * math.sin(turn), z + dz) for x, y in poly]
        faces += solid([ring(0.90, -0.045), ring(0.98, -0.022), ring(0.98, 0.022), ring(0.90, 0.045)], IRON)
    return Facets(faces)


def rivet(x, y, z, big=0.024):
    """A square-headed rivet through a thing: its head on both sides, and nothing
    of what the thing hides."""
    ring = lambda r, z: [(x + r * math.cos(a), y + r * math.sin(a), z) for a in (0.5, 0.5 + TAU / 4, 0.5 + TAU / 2, 0.5 + 3 * TAU / 4)]
    faces = []
    for way in (1, -1):
        low, top = ring(big, z * way), ring(big * 0.5, (z + 0.022) * way)
        head = [[top[0], top[1], top[2]], [top[0], top[2], top[3]]]
        for i in range(4):
            k = (i + 1) % 4
            head += [[low[i], low[k], top[k]], [low[i], top[k], top[i]]]
        faces += [[(p, IRON(p)) for p in f[::way]] for f in head]
    return faces


def headstone_iron():
    """What binds it: an iron edge all round but at the chipped corner, riveted,
    and a strap across the crack."""
    path = STONE[1:] + [(0.12, -0.50)]
    rows, faces = [], []
    for k, (x, y) in enumerate(path):
        a, b = path[max(k - 1, 0)], path[min(k + 1, len(path) - 1)]
        tx, ty = b[0] - a[0], b[1] - a[1]
        long = math.hypot(tx, ty)
        nx, ny = ty / long, -tx / long
        rows.append([(x + nx * out, y + ny * out, z) for out, z in ((0.036, 0.030), (0.022, 0.058), (-0.048, 0.064), (-0.048, -0.064), (0.022, -0.058), (0.036, -0.030))])
    faces += solid(rows, IRON)
    for a, b in zip(path, path[1:]):
        far = math.dist(a, b)
        for j in range(1 if far < 0.26 else 2):
            t = (j + 0.5) / (1 if far < 0.26 else 2)
            x, y = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
            faces += rivet(x * 0.965, y * 0.965, 0.060)
    strap = lambda x, y: [(x, y + 0.045, 0.050), (x, y + 0.036, 0.066), (x, y - 0.036, 0.066), (x, y - 0.045, 0.050), (x, y - 0.045, -0.050), (x, y - 0.036, -0.066), (x, y + 0.036, -0.066), (x, y + 0.045, -0.050)]
    faces += solid([strap(-0.33, -0.16), strap(0.0, 0.0), strap(0.33, 0.16)], IRON)
    for x in (-0.22, -0.08, 0.10, 0.22):
        faces += rivet(x, x * 0.485, 0.066)
    return Facets(faces)


def lid(outer, inner, thick):
    """One lid of the eye: ridged iron between its outer edge and the slit."""
    rows = []
    for k, ((ox, oy), (ix, iy)) in enumerate(zip(outer, inner)):
        t = thick * (0.25 + 0.75 * math.sin(math.pi * k / (len(outer) - 1)))
        at = lambda s, z: (ox + (ix - ox) * s, oy + (iy - oy) * s, z)
        rows.append([at(0.0, 0.0), at(0.42, t), at(0.80, t * 0.9), at(1.0, t * 0.45), at(1.0, -t * 0.45), at(0.80, -t * 0.9), at(0.42, -t)])
    return solid(rows, IRON)


def glower():
    """A narrowed eye in black iron, 1 across: a heavy slanting lid, a lower one,
    five barbs, and the bar that is its pupil. Open between the lids."""
    faces = lid([(-0.50, 0.10), (-0.34, 0.205), (-0.12, 0.245), (0.12, 0.215), (0.34, 0.10), (0.52, -0.09)],
                [(-0.42, 0.065), (-0.26, 0.075), (-0.08, 0.070), (0.10, 0.045), (0.26, 0.0), (0.42, -0.065)], 0.075)
    faces += lid([(-0.47, 0.06), (-0.33, -0.08), (-0.12, -0.175), (0.12, -0.195), (0.33, -0.165), (0.50, -0.10)],
                 [(-0.41, 0.050), (-0.26, -0.015), (-0.08, -0.060), (0.10, -0.085), (0.26, -0.090), (0.41, -0.082)], 0.060)
    for (x, y), (tx, ty), wide in (((-0.30, 0.19), (-0.43, 0.36), 0.050), ((-0.06, 0.215), (-0.10, 0.43), 0.058), ((0.18, 0.165), (0.25, 0.345), 0.050), ((-0.16, -0.145), (-0.22, -0.27), 0.036), ((0.14, -0.170), (0.17, -0.32), 0.042)):
        way = Vector((tx - x, ty - y, 0.0)).normalized()
        side = Vector((way.y, -way.x, 0.0))
        ring = lambda p, r: [tuple(Vector((*p, 0.0)) + side * r * a + Vector((0, 0, r * 0.8 * b))) for a, b in ((1, 0), (0, 1), (-1, 0), (0, -1))]
        faces += solid([ring((x, y), wide), ring((x + (tx - x) * 0.5, y + (ty - y) * 0.5), wide * 0.62), ring((tx, ty), 0.002)], IRON)
    bar = lambda y, r: [(0.01 + r, y, 0.0), (0.01, y, r * 1.6), (0.01 - r, y, 0.0), (0.01, y, -r * 1.6)]
    faces += solid([bar(0.085, 0.012), bar(0.0, 0.034), bar(-0.10, 0.012)], IRON)
    return Facets(faces)


def glower_slit():
    """The light between its lids: a lens as long as the slit."""
    top = [(-0.42, 0.06), (-0.26, 0.08), (-0.08, 0.075), (0.10, 0.05), (0.26, 0.005), (0.42, -0.065)]
    low = [(-0.42, 0.05), (-0.26, -0.02), (-0.08, -0.065), (0.10, -0.09), (0.26, -0.095), (0.42, -0.08)]
    rows = [[(x, y, 0.0), (x, (y + v) / 2, 0.02), (x, v, 0.0), (x, (y + v) / 2, -0.02)] for (x, y), (_, v) in zip(top, low)]
    return Facets(solid(rows, lambda p: (0.5 + 0.8 * p[0], 0.5 + 1.3 * p[1])))


def candle():
    """A tallow candle, 1 tall on its foot and 1 across: wax has run down it in
    ropes, and its top is a sunken, uneven lip."""
    rng = random.Random(SEED + 60)
    around = 9
    rope = [rng.choice((0.0, 0.05, 0.13)) for _ in range(around)]
    lip = [rng.uniform(-0.05, 0.02) for _ in range(around)]
    ends = [rng.uniform(0.25, 0.7) for _ in range(around)]

    def ring(y, r, ropes=True, drop=0.0):
        row = []
        for k in range(around):
            a = TAU * k / around
            far = r + (rope[k] * (1.0 if y > ends[k] else 0.25) if ropes else 0.0)
            row.append((far * math.cos(a), y + drop * lip[k], far * math.sin(a)))
        return row

    rows = [ring(-0.06, 0.47), ring(0.30, 0.45), ring(0.62, 0.43), ring(0.90, 0.42, drop=0.6), ring(0.99, 0.38, drop=1.0), ring(0.96, 0.22, False, 0.5), ring(0.925, 0.10, False)]
    return Facets(solid(rows, lambda p: (0.48 + 0.14 * p[0], 0.28 + 0.36 * p[1] + 0.05 * p[2])))


def candle_wax():
    """What has run off it and set: a foot round its base, for a candle 1 across,
    with fingers running outward and down over what it stands on."""
    rng = random.Random(SEED + 61)
    around = 14
    reach = [rng.uniform(0.72, 0.86) if k % 2 else rng.uniform(0.95, 1.5) for k in range(around)]
    fall = [0.10 + 0.55 * max(r - 0.8, 0.0) for r in reach]

    def ring(share, y, drop):
        row = []
        for k in range(around):
            a = TAU * k / around
            far = 0.44 + (reach[k] - 0.44) * share
            row.append((far * math.cos(a), y - drop * fall[k], far * math.sin(a)))
        return row

    rows = [ring(0.0, 0.42, 0.0), ring(0.28, 0.20, 0.0), ring(0.75, 0.10, 0.5), ring(1.0, -0.05, 1.0), ring(0.9, -0.22, 1.1), ring(0.2, -0.35, 0.3)]
    return Facets(solid(rows, lambda p: (0.48 + 0.08 * p[0], 0.45 + 0.1 * p[2] + 0.1 * p[1])))


def flame():
    """A candle's flame, 1 tall from its wick: a drop that leans at its tip."""
    path = [(0.0, 0.0, 0.0), (0.0, 0.10, 0.0), (0.006, 0.26, 0.0), (0.0, 0.48, 0.008), (-0.018, 0.74, 0.0), (0.02, 1.0, -0.01)]
    return limb(path, [0.05, 0.135, 0.175, 0.13, 0.055, 0.003], 8, (0.5, 0.5, 0.0, 0.0))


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
    "gap": gap,
    "gap_rim": gap_rim,
    "crystal": crystal,
    "blade": blade,
    "splinters": splinters,
    "chunk": chunk,
    "broken_ring": broken_ring,
    "broken_dome": broken_dome,
    "rock_a": lambda: rock("rock_a"),
    "rock_b": lambda: rock("rock_b"),
    "rock_c": lambda: rock("rock_c"),
    "rock_d": lambda: rock("rock_d"),
    "pour": pour,
    "mat": mat,
    "cut": cut,
    "rift": rift,
    "sliver": sliver,
    "maw": maw,
    "slab": slab,
    "dagger": dagger,
    "grit": grit,
    "licks": licks,
    "surge": surge,
    "hand": hand,
    "grasp": grasp,
    "bone": bone,
    "ribs": ribs,
    "nail": nail,
    "shroud": shroud,
    "wrap": wrap,
    "mantle": mantle,
    "clutch": clutch,
    "casket": casket,
    "crown": crown,
    "mire": mire,
    "headstone": headstone,
    "headstone_iron": headstone_iron,
    "glower": glower,
    "glower_slit": glower_slit,
    "candle": candle,
    "candle_wax": candle_wax,
    "flame": flame,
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
        print(f"  {m['name']:11s} tris={tris:4d}  min=({lo[0]:+.3f}, {lo[1]:+.3f}, {lo[2]:+.3f})"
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
        made = make()
        ob = (build_facets if isinstance(made, Facets) else build_mesh)(name, made)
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
