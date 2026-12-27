"""The Drowned Cathedral's church (ADR 0203): columns, arches, walls, the
window wall, the heap that closes the west end and the ruins beyond.

Run by `build_arena.py`. Blender axes: x east, y north (the game's -z), z up,
metres; the origin is the middle of the floor. The rules' shapes that must
show: columns are hexagons 5 m across their corners (which lie on the x axis)
and 4.33 across their flats, at x ±12 and ±30, y ±15; the floor ends at x ±44
and y ±32; the two chapels are straight rooms 10 wide, 11 deep and 7 high.

A wall's `Facade` stands on the floor's edge (t = 0) and its masonry behind
it, at t = `PLANE`; what stands out of the wall fills the space between, so
nothing below head height reaches over the floor. No two bars of a window
meet as a cross.
"""

from build_procedural_building import *  # noqa: F401,F403
import build_procedural_building as hub
from mathutils import noise as mnoise

COURSE = 0.5  # the wall set's blocks: six courses in its 3 m
PLANE = -0.22
FOOT = -0.6
SPRING = 25.0  # nothing between two columns is lower
HEX = 2.5

SETS = {"wall": "church-wall-cut", "dressed": "plain-stone", "trim": "carved-trim", "gilt": "old-gilt",
        "fire": "coal-bed", "iron": "wrought-iron", "slate": "crag-rock"}


# ------------------------------------------------------------------- parts

# Round upright solids of the part being built: block -> (x, y, radius), for
# `lay_round`, which runs their stone on round them.
ROUND = {}


def tube(b, x, y, r0, r1, z0, z1, material=DRESSED, n=10, phase=0.0, ends="tb"):
    """A round shaft or a moulding of one, shaded smooth. `ends` are the caps
    to be seen, top and bottom; one hidden in other stone is left out."""
    bm = b.bm
    b.count += 1
    low, high = ([bm.verts.new(p) for p in ngon((x, y), r, z, n, phase)] for r, z in ((r0, z0), (r1, z1)))
    sides = [bm.faces.new((low[i], low[(i + 1) % n], high[(i + 1) % n], high[i])) for i in range(n)]
    faces = [*sides, *([bm.faces.new(low[::-1])] if "b" in ends else []), *([bm.faces.new(high)] if "t" in ends else [])]
    for face in sides:
        face.smooth = True
    b.tag(faces, material)
    ROUND[b.count] = (x, y, max(r0, r1))


def lay_round(obj, rows):
    """Round solids wear their stone unrolled, a whole number of times."""
    mesh, blocks = obj.data, obj.data.attributes["block"].data
    uv = mesh.uv_layers["UVMap"]
    for poly in mesh.polygons:
        at = ROUND.get(blocks[poly.index].value)
        if at is None or abs(poly.normal.z) > 0.8:
            continue
        x, y, r = at
        tile = rows[poly.material_index][3]
        turn = max(1, round(2 * math.pi * r / tile[0])) if r > 0.3 else 2 * math.pi * r / tile[0]
        slide = random.Random(blocks[poly.index].value).random()
        middle = math.atan2(poly.center.y - y, poly.center.x - x)
        for li in poly.loop_indices:
            co = mesh.vertices[mesh.loops[li].vertex_index].co
            angle = math.atan2(co.y - y, co.x - x)
            angle += 2 * math.pi * round((middle - angle) / (2 * math.pi))
            uv.data[li].uv = (angle / (2 * math.pi) * turn + slide, co.z / tile[1] + slide)


def moulding(f, b, u, w, spring, R, d0, d1, t0, t1, steps=6, sides=(-1, 1)):
    """A small arch's band, both halves or one, its edges left sharp."""
    c = R - w / 2
    for side in sides:
        arc = lambda r: [(u + side * (c + r * math.cos(a)), spring + r * math.sin(a)) for a in linspace(math.pi, apex_angle(w, R, r), steps)]
        f.prism(b, arc(R + d0) + arc(R + d1)[::-1], t0, t1, DRESSED, bevel=0)


def toned(mesh, loops, shade):
    """Multiplies the baked tone of some corners."""
    colours = mesh.color_attributes["Col"].data
    for li in loops:
        tone = colours[li].color[0] * shade(mesh.vertices[mesh.loops[li].vertex_index].co)
        colours[li].color = (tone, tone, tone, 1.0)


FOOT_SHADE = (0.3, 1.0)  # heights at which upright stone is cut for it


FOOT_FALL = ((-1, 0.42), (0, 0.45), (0.3, 0.66), (1.0, 0.88), (2.0, 1.0))


def shade_feet(obj, cuts=FOOT_SHADE, fall=FOOT_FALL):
    """Stone darkens toward the wet floor: 0.45 at it, all its light from
    2 m up. The faces are cut where the shade bends, but not a shaft's."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    block = bm.faces.layers.int["block"]
    for z in cuts:
        faces = [f for f in bm.faces if f[block] not in ROUND and abs(f.normal.z) < 0.5 and min(v.co.z for v in f.verts) < z - 0.02 and max(v.co.z for v in f.verts) > z + 0.02]
        geometry = list(dict.fromkeys([*faces, *(e for f in faces for e in f.edges), *(v for f in faces for v in f.verts)]))
        if faces:
            bmesh.ops.bisect_plane(bm, geom=geometry, plane_co=(0, 0, z), plane_no=(0, 0, 1), dist=1e-4)
    # Slivers the cuts and booleans left.
    bmesh.ops.dissolve_degenerate(bm, dist=1e-4, edges=bm.edges[:])
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.to_mesh(obj.data)
    bm.free()
    fall = lerp(fall)
    toned(obj.data, range(len(obj.data.loops)), lambda co: fall(co.z))


# Where an eye can be: over the floor and in the chapels.
EYES = [Vector((x, y, z)) for x in (-44, 44) for y in (-43, 43) for z in (0, 25)]


def unseen(obj, hidden=lambda at, normal: False):
    """Takes away the faces that look away from every eye, and the
    `hidden`: they would only take their share of the baked shading."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    # A flat face looks away as a whole, so one corner answers for it.
    away = lambda f: all((eye - f.verts[0].co).dot(f.normal) < -0.05 for eye in EYES)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if away(f) or hidden(f.calc_center_median(), f.normal)], context="FACES")
    bm.to_mesh(obj.data)
    bm.free()


def lay_stone(obj, rows):
    lay_round(obj, rows)
    shade_feet(obj)


def base_and_cap(b, x, y, r, z0, z1, n=10, rings=(), sink=0.0, under=False):
    """A shaft with a moulded foot and a bell capital. The foot goes on down
    by `sink`, into stone that slopes away under it; `under` closes one that
    hangs free."""
    tube(b, x, y, r * 1.5, r * 1.42, z0 - sink, z0 + r * 0.6, n=n, ends="tb" if under else "t")
    tube(b, x, y, r * 1.3, r * 1.05, z0 + r * 0.55, z0 + r * 1.1, n=n, ends="t")
    tube(b, x, y, r, r, z0 + r, z1 - r * 2.0, n=n, ends="")
    for z in rings:
        tube(b, x, y, r * 1.22, r * 1.22, z, z + r * 0.45, n=n)
    tube(b, x, y, r * 1.03, r * 1.5, z1 - r * 2.1, z1 - r * 0.55, n=n, ends="")
    tube(b, x, y, r * 1.6, r * 1.6, z1 - r * 0.6, z1, n=n)


def broken(u0, u1, height, rng, rough=1.0, course=COURSE, coarse=1.0):
    """A ruined wall's top from u0 to u1, about `height`(u): stretches that
    held at one course, worn block by block, and between them the slanting
    faces where a length of wall came away, `rough` metres either way.
    `coarse` makes the blocks larger, for a wall far off."""
    points, u, last = [], u0, None
    most = max(1.0, (u1 - u0) / 3)
    while u < u1 - 1e-6:
        hold = min(most, rng.choice((rng.uniform(0.5, 1.1), rng.uniform(1.1, 2.4), rng.uniform(2.4, 4.4))))
        end = u1 if u + hold > u1 - 0.5 else u + hold
        z = round((height((u + end) / 2) + rng.uniform(-1.3, 1.3) * rough) / course) * course
        s = u
        if last is not None and abs(z - last) > 0.6:
            # The break runs up through joints and across blocks by turns.
            wide = min(0.75, 0.3 * abs(z - last), (end - u) * 0.5)
            steps = max(2, round(abs(z - last) / (0.7 * coarse)))
            shares = sorted(rng.random() for _ in range(steps - 1)) + [1.0]
            for k, share in enumerate(shares):
                points.append((u + wide * share, last + (z - last) * (k + rng.uniform(0.3, 0.95)) / steps))
            s = u + wide + 0.02
        while s < end - 1e-6:
            wide = rng.uniform(0.35, 1.2) * coarse
            e = end if s + wide > end - 0.3 else s + wide
            low = z - rng.choice((0.0, 0.0, 0.0, 0.14, 0.27, 0.5, 0.5, 0.95))
            points += [(s + 0.005, low - rng.uniform(0, 0.09)), (e - 0.005, low - rng.uniform(0, 0.09))]
            s = e
        u, last = end, z
    points[0], points[-1] = (u0, points[0][1]), (u1, points[-1][1])
    return points


def crest(b, f, points, t0, t1, rng, share=0.45, material=WALL, gaps=()):
    """Single stones still lying on a broken top, no two alike; none over the
    `gaps` (from, to), where an opening has taken the wall away."""
    for (a, p), (c, q) in zip(points, points[1:]):
        if c - a < 0.34 or abs(p - q) > 0.12 or rng.random() > share:
            continue
        wide, high = min(c - a, rng.uniform(0.4, 1.0)) / 2, rng.uniform(0.24, 0.5)
        u, z, lean = (a + c) / 2, min(p, q) - 0.07, rng.uniform(-0.12, 0.12)
        at = lambda x, y: (u + x - lean * y, z + y + lean * x)
        bite = rng.uniform(0.0, 0.16)
        front = t1 - rng.uniform(0.02, 0.35)
        outline = [at(-wide, 0), at(wide, 0), at(wide * rng.uniform(0.8, 1.0), high - bite), at(wide * 0.3, high), at(-wide * rng.uniform(0.75, 1.0), high * rng.uniform(0.8, 1.0))]
        back = max(t0 + 0.05, front - rng.uniform(0.5, 1.1))
        # Only now, so that a gap leaves the other stones as they were.
        if not any(u + wide > low and u - wide < end for low, end in gaps):
            f.prism(b, outline, back, front, material, bevel=0.03)


def lerp(points):
    """A height at any u from (u, z) pairs."""
    def at(u):
        for (a, p), (c, q) in zip(points, points[1:]):
            if u <= c:
                return p + (q - p) * max(0.0, (u - a) / (c - a))
        return points[-1][1]
    return at


def wall(f, block, u0, u1, height, t0, t1, seed, rough=1.0, foot=FOOT, b=None, least=0.0, share=0.45, coarse=1.0):
    """A wall solid with a broken top nowhere under `least`, and with `b`
    stones lying on it."""
    solid, rng = Builder(block), random.Random(seed)
    top = [(u, max(z, least)) for u, z in broken(u0, u1, height, rng, rough, coarse=coarse)]
    f.prism(solid, [(u0, foot), (u1, foot)] + top[::-1], t0, t1, WALL, bevel=0)
    if b:
        crest(b, f, top, t0, t1, rng, share)
    return solid


def stone(b, at, size, turn, material=DRESSED, bevel=0.035):
    """A loose block: `size` across, turned by Euler angles."""
    spin = Matrix.Rotation(turn[2], 3, "Z") @ Matrix.Rotation(turn[1], 3, "Y") @ Matrix.Rotation(turn[0], 3, "X")
    x, y, z = (s / 2 for s in size)
    b.solid([Vector(at) + spin @ Vector(p) for p in ((-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z))],
            spin @ Vector((0, 0, 2 * z)), material, bevel)


def hoop(f, b, u, z, r0, r1, t0, t1, n):
    """A ring of one stone in a wall's plane, its hidden back left open."""
    b.count += 1
    loops = [[b.bm.verts.new(f.at(u + r * math.cos(2 * math.pi * k / n), z + r * math.sin(2 * math.pi * k / n), t)) for k in range(n)]
             for r, t in ((r0, t0), (r0, t1), (r1, t1), (r1, t0))]
    faces = []
    for a, (low, high) in enumerate(zip(loops, loops[1:])):
        for k in range(n):
            face = b.bm.faces.new((low[k], low[(k + 1) % n], high[(k + 1) % n], high[k]))
            face.normal_update()
            out = f.normal if a == 1 else (face.calc_center_median() - f.at(u, z, (t0 + t1) / 2)) * (1 if a == 2 else -1)
            if face.normal.dot(out) < 0:
                face.normal_flip()
            faces.append(face)
    b.tag(faces, DRESSED)


def trefoil(f, b, u, z, r, t0, t1):
    hoop(f, b, u, z, r * 0.86, r, t0, t1, 18)
    for q in range(3):
        a = q * 2 * math.pi / 3 + math.pi / 2
        hoop(f, b, u + 0.42 * r * math.cos(a), z + 0.42 * r * math.sin(a), r * 0.32, r * 0.42, t0 + 0.02, t1 - 0.02 - 0.004 * q, 10)


def disc(u, z, r, n=20):
    return [(u + r * math.cos(2 * math.pi * k / n), z + r * math.sin(2 * math.pi * k / n)) for k in range(n)]


def strip(f, b, path, half, t0, t1, material=DRESSED, bevel=0.0):
    """A bar of stone along a curve in a wall's plane; `half` its half width,
    or one at each end."""
    a, c = half if isinstance(half, tuple) else (half, half)
    left, right = [], []
    for k, (u, z) in enumerate(path):
        p, q = path[max(k - 1, 0)], path[min(k + 1, len(path) - 1)]
        d = Vector((q[0] - p[0], q[1] - p[1])).normalized()
        h = a + (c - a) * k / (len(path) - 1)
        left.append((u - d.y * h, z + d.x * h))
        right.append((u + d.y * h, z - d.x * h))
    f.prism(b, right + left[::-1], t0, t1, material, bevel=bevel)


def curve(p0, p1, p2, p3, n=10):
    """A cubic Bezier in (u, z)."""
    at = lambda s, k: (1 - s) ** 3 * p0[k] + 3 * s * (1 - s) ** 2 * p1[k] + 3 * s * s * (1 - s) * p2[k] + s ** 3 * p3[k]
    return [(at(k / n, 0), at(k / n, 1)) for k in range(n + 1)]


# ------------------------------------------------------------------ column

def worn_hexagon(r, rng):
    """The rules' hexagon with its corners knocked off and bites out of its
    edges, none deeper than 8 cm."""
    out = []
    corners = [(p.x, p.y) for p in ngon((0, 0), r, 0, 6, 0.0)]
    for k in range(6):
        p, q = Vector(corners[k]), Vector(corners[(k + 1) % 6])
        d = (q - p).normalized()
        inward = Vector((-d.y, d.x))
        before, after = rng.uniform(0.02, 0.13), rng.uniform(0.02, 0.13)
        out.append(p + d * before)
        if rng.random() < 0.55:
            at, wide, deep = rng.uniform(0.35, 1.9), rng.uniform(0.12, 0.35), rng.uniform(0.03, 0.075)
            out += [p + d * at, p + d * (at + wide * 0.3) + inward * deep, p + d * (at + wide * 0.8) + inward * deep * 0.7, p + d * (at + wide)]
        out.append(q - d * after)
    return out


def leaves(b, x, y, r, z, count, high, turn=0.0):
    """A ring of plain pointed leaves standing round a capital's bell and
    leaning out with it."""
    for k in range(count):
        a = 2 * math.pi * k / count + turn
        d = Vector((math.cos(a), math.sin(a), 0))
        side, up = Vector((-d.y, d.x, 0)), (Z + d * 0.42).normalized()
        half = 0.8 * math.pi * r / count
        foot = Vector((x, y, z)) + d * (r - 0.03)
        b.solid([foot + side * u * half + up * v * high for u, v in ((-0.8, 0), (0.8, 0), (1.0, 0.5), (0, 1.0), (-1.0, 0.5))], d * 0.075, DRESSED, bevel=0)


def column():
    """Eight of these. To 2.6 m the rules' hexagon; then twelve shafts
    round a core, inside it; at 25 m the capitals; above them what is left of
    the wall the arches carried."""
    ROUND.clear()
    b = Builder()
    rng = random.Random(4)
    hexagon = lambda r, z: ngon((0, 0), r, z, 6, 0.0)
    for k, (z0, z1, r) in enumerate(((FOOT, 0.27, 2.5), (0.27, 0.53, 2.495), (0.53, 1.06, 2.455), (1.06, 1.6, 2.475), (1.6, 2.12, 2.45))):
        b.solid([Vector((p.x, p.y, z0)) for p in worn_hexagon(r, rng)], Z * (z1 - z0), WALL if k > 1 else DRESSED, bevel=0.03)
    path = [(p.x, p.y) for p in hexagon(2.46, 0)]
    b.ring(path, [(-0.3, 2.1), (0.03, 2.1), (0.03, 2.2), (-0.02, 2.28), (-0.1, 2.3), (-0.12, 2.42), (-0.17, 2.5), (-0.28, 2.6), (-0.6, 2.6)], DRESSED)
    b.solid(hexagon(2.1, 2.3), Z * 0.29, DRESSED, bevel=0)
    tube(b, 0, 0, 1.55, 1.55, 2.5, 24.6, WALL, n=18, ends="")
    rings = (9.6, 17.4)
    for k in range(6):
        a = math.pi / 3 * k
        x, y = 1.62 * math.cos(a), 1.62 * math.sin(a)
        base_and_cap(b, x, y, 0.42, 2.55, 24.7, n=14, rings=rings, sink=0.2)
        leaves(b, x, y, 0.43, 23.8, 6, 0.42, a)
        leaves(b, x, y, 0.5, 24.06, 6, 0.4, a + math.pi / 6)
        a += math.pi / 6
        x, y = 1.55 * math.cos(a), 1.55 * math.sin(a)
        if k == 4:
            # One slender shaft has lost its middle length, ring to ring.
            tube(b, x, y, 0.4, 0.38, 2.35, 2.71, n=10, ends="t")
            tube(b, x, y, 0.27, 0.27, 2.7, 9.74, n=10, ends="t")
            tube(b, x, y, 0.27, 0.2, 9.7, 10.3, n=10, ends="t")
            base_and_cap(b, x, y, 0.27, 17.2, 24.68, n=10, under=True)
        else:
            base_and_cap(b, x, y, 0.27, 2.55, 24.68, n=10, rings=rings, sink=0.2)
        leaves(b, x, y, 0.28, 24.13, 5, 0.38, a)
    b.solid(hexagon(2.42, 24.66), Z * 0.16, DRESSED, bevel=0.03)
    b.solid(hexagon(2.36, 24.8), Z * 0.17, DRESSED, bevel=0.05)
    f = Facade((0, 0, 0), X, -Y)
    for t0, t1, line in ((-1.1, 0.12, [(-1.9, 33.2), (-0.5, 35.9), (0.4, 35.6), (1.9, 31.0)]), (0.12, 1.1, [(-1.9, 31.5), (-0.7, 33.8), (0.6, 34.6), (1.9, 30.0)])):
        top = [(u, min(z, 36.0)) for u, z in broken(-1.9, 1.9, lerp(line), rng, 0.45)]
        f.prism(b, [(-1.9, 24.9), (1.9, 24.9)] + top[::-1], t0, t1, WALL, bevel=0)
    for s in (-1, 1):
        tube(b, 0, s * 1.2, 0.36, 0.36, 24.9, 29.6 + 0.8 * s, n=10, ends="t")
        for x in (-0.62, 0.62):
            tube(b, x, s * 1.12, 0.2, 0.2, 24.9, 28.3 + s * 0.9 + x, n=8, ends="t")
    b.box((-1.94, -1.32, 25.0), (1.94, 1.32, 25.5), DRESSED, bevel=0.05)
    return b, [], 0.0


# ------------------------------------------------------------------ basket

def basket():
    """A fire basket on its bracket. The origin is on the floor under the
    middle of a column's flat face (y = 0 that face, -y out of it)."""
    b = Builder()
    out = -0.72
    b.box((-0.13, 0.2, 2.75), (0.13, 0.46, 4.2), IRON, bevel=0.012)
    for z in (2.9, 4.05):
        b.box((-0.34, 0.16, z - 0.05), (0.34, 0.3, z + 0.05), IRON, bevel=0.01)
    # The arm springs from the plate, dips under the basket and curls up.
    arm = curve((-0.25, 2.95), (0.2, 2.72), (0.45, 2.9), (0.72, 3.16), 7)
    side = Facade((0, 0, 0), Y, X)
    strip(side, b, [(-p, z) for p, z in arm], 0.035, -0.035, 0.035, IRON)
    strip(side, b, [(-p, z) for p, z in curve((-0.25, 3.98), (0.05, 3.9), (0.22, 3.6), (0.3, 3.28), 6)], 0.022, -0.022, 0.022, IRON)
    frustum(b, (0, out), 0.16, 0.33, 3.12, 3.4, IRON, 12)
    for k in range(12):
        a = 2 * math.pi * k / 12
        c, s = math.cos(a), math.sin(a)
        rod(b, Vector((0.31 * c, out + 0.31 * s, 3.3)), Vector((0.45 * c, out + 0.45 * s, 3.86 + 0.07 * (k % 2))), 0.016, IRON)
    f = Facade((0, out, 0), X, -Y)
    for z, r in ((3.4, 0.345), (3.66, 0.41)):
        for k in range(12):
            a0, a1 = 2 * math.pi * k / 12, 2 * math.pi * (k + 1) / 12
            rod(b, Vector((r * math.cos(a0), out + r * math.sin(a0), z)), Vector((r * math.cos(a1), out + r * math.sin(a1), z)), 0.018, IRON)
    ember_bed(b, 0, out, 3.38, 0.34, 0.13, 8)
    effect("fire", (0, out, 3.48), 0.62)
    return b, [], 0.0


# ------------------------------------------------------------------ arches

ORDERS = ((0.0, 0.55, 0.42, 1.15), (0.5, 1.05, 0.75, 1.25), (1.0, 1.3, 0.93, 1.1))
# (from, to, share standing on the west and on the east side) of a row's
# arches, between the faces of what they spring from; whole is (1, 1).
ARCHES = {
    15: [(13.9, 28.1, 1.0, 1.0), (31.9, 43.9, 0.5, 0.34), (-10.1, 10.1, 0.62, 0.4), (-28.1, -13.9, 0.3, 0.72), (-46.0, -31.9, 0.0, 0.52)],
    -15: [(13.9, 28.1, 1.0, 1.0), (31.9, 43.9, 0.28, 0.55), (-10.1, 10.1, 0.36, 0.7), (-28.1, -13.9, 0.66, 0.22), (-46.0, -31.9, 0.0, 0.3)],
}


def arch_sides(row):
    """Each standing side: (facade, sign, w, R, share, seed)."""
    for k, (x0, x1, west, east) in enumerate(ARCHES[row]):
        w = x1 - x0
        f = Facade(((x0 + x1) / 2, row, 0), X, -Y)
        for sign, share in ((-1, west), (1, east)):
            if share:
                yield f, sign, w, 0.7 * w, share, 100 + row + 7 * k + sign


def arches():
    """The row's arches, whole and broken. Voussoirs in three orders under
    a rag of the wall they carried."""
    b = Builder()
    for row in ARCHES:
        for f, sign, w, R, share, seed in arch_sides(row):
            rng = random.Random(seed)
            c = R - w / 2
            for d0, d1, half, length in ORDERS:
                r0, r1 = R + d0, R + d1
                a0, a1 = apex_angle(w, R, r0), apex_angle(w, R, r1)
                whole = share == 1.0
                end = 1.0 if whole else share + rng.uniform(-0.07, 0.07)
                n = max(1, round(r0 * (math.pi - a0) * end / length))
                for j in range(n):
                    p, q = j / n * end, (j + 1) / n * end
                    at = lambda r, top, s: (c + r * math.cos(math.pi - (math.pi - top) * s), SPRING + 0.02 + r * math.sin(math.pi - (math.pi - top) * s))
                    ragged = 0.0 if whole or j < n - 1 else rng.uniform(-0.03, 0.05)
                    # `at` is for the west half; the sign turns it over.
                    f.prism(b, [(-sign * u, z) for u, z in (at(r0, a0, p), at(r0, a0, q), at(r1, a1, q + ragged), at(r1, a1, p))],
                            -half, half, DRESSED, bevel=0.03 if d0 < 1 else 0)
            # The wall over it.
            r, top = R + 1.1, apex_angle(w, R, R + 1.1)
            reach = share * 0.93
            arc = [(c + r * math.cos(math.pi - (math.pi - top) * reach * k / 9), SPRING + 0.03 + r * math.sin(math.pi - (math.pi - top) * reach * k / 9)) for k in range(10)]
            u0, u1 = arc[0][0], arc[-1][0]
            under = lerp(arc)
            start = 30.5 + rng.uniform(0, 3)
            line = lambda u: max(under(u) + 0.75, start + (arc[-1][1] + 0.8 - start) * ((u - u0) / (u1 - u0)) ** 0.8)
            # Off the courses of the columns and the window wall it runs into.
            ragged = [(u, max(z - 0.13, under(u) + 0.4)) for u, z in broken(u0, u1, line, rng, 0.45)]
            f.prism(b, [(-sign * u, z) for u, z in arc + ragged[::-1]], -0.62, 0.62, WALL, bevel=0)
            crest(b, Facade(f.origin, f.right * -sign, f.normal), ragged, -0.6, 0.6, rng, 0.3)
    return b, [], 0.0


def arches_shadow():
    """The arches for the shadow map: a slab a side."""
    b = Builder()
    for row in ARCHES:
        for f, sign, w, R, share, _ in arch_sides(row):
            c = R - w / 2
            turn = (math.pi - apex_angle(w, R, R)) * share
            inner = [(c + R * math.cos(math.pi - turn * k / 4), SPRING + 0.1 + R * math.sin(math.pi - turn * k / 4)) for k in range(5)]
            u0, (u1, z1) = inner[0][0] - 0.9, inner[-1]
            f.prism(b, [(-sign * u, z) for u, z in inner + [(u1, z1 + 1.6), (u0, max(31.0, z1 * 0.5 + 16))]], -0.7, 0.7, DRESSED, bevel=0)
    return b, [], 0.0


# ------------------------------------------------------------------ aisles

GATE = (16.0, 26.0)  # along both walls, whose u runs opposite ways
BAYS_AT = [-44 + 6 * k for k in range(10)] + [26, 32, 38]
WALL_TOP = 9.0
BACK = -2.5


def pier(b, f, u, top=8.55):
    """A bay's divider: a shaft between two rolls on a flat strip."""
    f.prism(b, rect(u - 0.42, FOOT, u + 0.42, top), PLANE - 0.1, -0.13, WALL, bevel=0.02)
    f.profile(b, [(PLANE - 0.1, FOOT), (-0.012, FOOT), (-0.012, 0.5), (-0.1, 0.68), (PLANE - 0.1, 0.68)], u - 0.5, u + 0.5, DRESSED, bevel=0.015)
    p = f.at(u, 0, -0.15)
    base_and_cap(b, p.x, p.y, 0.085, 0.66, top - 0.02, n=8, rings=(5.36,))


def bay(b, cut, f, u0, seed):
    """Six metres of wall: three blind arches on a bench, a string course,
    and over it one of several fillings."""
    rng = random.Random(seed)
    u0 += 0.5
    wide = 5.0
    f.profile(b, [(PLANE - 0.1, FOOT), (-0.02, FOOT), (-0.02, 0.44), (-0.06, 0.5), (PLANE - 0.1, 0.5)], u0 - 0.02, u0 + wide + 0.02, DRESSED, bevel=0.02)
    n = rng.choice((2, 3, 3, 3, 4))
    step = wide / n
    w = step - 0.26
    spring = 5.0 - 0.2 - w * 0.9
    gone = rng.randrange(n) if rng.random() < 0.4 else None
    for k in range(n):
        u = u0 + step * (k + 0.5)
        arch = arch_outline(w, 0.52, spring, w, 0.0, steps=7)
        if k == gone:
            # A shoulder of this one has fallen in: its stones lie in the
            # recess, behind the floor's edge.
            side = rng.choice((-1, 1))
            crown = [p for p in arch[:8] if p[0] < -0.02]
            out, up = w / 2 + 0.09, spring + 0.9 * w
            torn = [(0.02, up - 0.02), (0.1 * w, up + 0.14), (0.27 * w, up + 0.02), (0.33 * w, up + 0.1), (0.42 * w, up - 0.24), (out, up - 0.3),
                    (out - 0.05, spring + 0.32 * w), (out + 0.02, spring + 0.1), (w / 2, spring - 0.12), (w / 2, 0.52)]
            f.prism(cut, [(u + side * p, z) for p, z in crown + torn], -0.62, 0.2, WALL, bevel=0)
            moulding(f, b, u, w, spring, w, -0.02, 0.1, -0.64, -0.05, sides=(-side,))
            for _ in range(rng.randint(4, 7)):
                size = (rng.uniform(0.2, 0.42), rng.uniform(0.16, 0.3), rng.uniform(0.14, 0.24))
                at = f.at(u + side * rng.uniform(-0.1, 0.36) * w, 0.5 + size[2] * rng.uniform(0.3, 1.1), -0.37)
                stone(b, at, size, (rng.uniform(-0.5, 0.5), rng.uniform(-0.5, 0.5), rng.uniform(-3, 3)), rng.choice((WALL, DRESSED)), 0.02)
            continue
        f.prism(cut, shifted(arch, u), -0.62, 0.2, WALL, bevel=0)
        moulding(f, b, u, w, spring, w, -0.02, 0.1, -0.64, -0.05)
    for k in range(1, n):
        p = f.at(u0 + step * k, 0, -0.15)
        if rng.random() > 0.2:
            base_and_cap(b, p.x, p.y, 0.075, 0.49, spring + 0.04, n=8)
        else:
            tube(b, p.x, p.y, 0.075, 0.07, 0.49, rng.uniform(0.8, 1.9), n=8)
    f.profile(b, [(PLANE - 0.1, 5.22), (-0.12, 5.22), (-0.02, 5.36), (-0.02, 5.44), (PLANE - 0.1, 5.6)], u0 - 0.08, u0 + wide + 0.08, DRESSED, bevel=0.012)
    kind = rng.choice(("foils", "foils", "lancets", "plain"))
    mid = u0 + wide / 2
    if kind == "foils":
        for u in (mid - 1.55, mid, mid + 1.55):
            f.prism(cut, disc(u, 7.0, 0.72), -0.5, 0.2, WALL, bevel=0)
            trefoil(f, b, u, 7.0, 0.74, -0.46, -0.1)
    elif kind == "lancets":
        for k in range(5):
            u = mid + (k - 2) * 0.96
            f.prism(cut, shifted(arch_outline(0.6, 5.9, 7.2, 0.6, 0.0, steps=5), u), -0.5, 0.2, WALL, bevel=0)
            moulding(f, b, u, 0.6, 7.2, 0.6, -0.02, 0.09, -0.52, -0.12)
    # The coping, gone in places.
    if rng.random() > 0.3:
        a, c = (0, wide) if rng.random() > 0.4 else (0, wide * rng.uniform(0.35, 0.7))
        f.profile(b, [(PLANE - 0.1, 8.32), (-0.15, 8.32), (-0.02, 8.5), (-0.02, 8.66), (PLANE - 0.1, 8.8)], u0 + a - 0.06, u0 + c + 0.06, DRESSED, bevel=0.012)


def segment(half, rise):
    """The radius and the middle's depth of a flat arch over 2 `half`."""
    r = (half * half + rise * rise) / (2 * rise)
    return r, r - rise


def flat_arch(half, z, rise, d=0.0, n=12):
    r, low = segment(half, rise)
    reach = math.asin(half / r)
    return [((r + d) * math.sin(reach * (2 * k / n - 1)), z - low + (r + d) * math.cos(reach * (2 * k / n - 1))) for k in range(n + 1)]


def chapel(b, solids, f, u, block):
    """A start room behind its gate: straight walls on the rules' lines, a
    low vault over the 7 m the camera has, a blind window, candles."""
    top, deep = 7.02, -11.0
    # The gate's arch through the wall: stones round it, iron over 7 m.
    head = flat_arch(5.0, top, 1.15)
    outer = flat_arch(5.0, top, 1.15, 0.62)
    for k in range(12):
        f.prism(b, [(u + p, z) for p, z in (head[k], head[k + 1], outer[k + 1], outer[k])], BACK - 0.02, -0.03, DRESSED, bevel=0.03)
    for s in (-1, 1):
        # Jambs in courses, their inner faces on the room's line.
        for k in range(12):
            z0, z1 = FOOT if k == 0 else 0.59 * k, 0.59 * (k + 1) if k < 11 else top + 0.12
            far = 0.62 + (0.22 if k % 2 else 0.0)
            lo, hi = sorted((u + s * (5.0 + 0.004 * (k % 2)), u + s * (5.0 + far)))
            f.prism(b, rect(lo, z0, hi, z1), BACK - 0.02, -0.02 - 0.006 * (k % 2), DRESSED, bevel=0.025)
    f.profile(b, [(-1.0, 7.03), (-0.6, 7.03), (-0.6, 7.2), (-1.0, 7.2)], u - 4.96, u + 4.96, IRON, bevel=0.01)
    for k in range(25):
        p = -4.8 + 0.4 * k
        rise = lerp(head)(p)
        if rise > 7.3:
            f.prism(b, rect(u + p - 0.028, 7.15, u + p + 0.028, rise + 0.03), -0.83, -0.77, IRON, bevel=0)
    # Walls: 12 cm behind the line, what is on them up to it.
    in_ = 0.12
    for s in (-1, 1):
        side = Builder(block + (0 if s < 0 else 10000))
        lo, hi = sorted((u + s * (5.0 + in_), u + s * 6.0))
        f.prism(side, rect(lo, FOOT, hi, 8.9), deep - 1.0, BACK + 0.1, WALL, bevel=0)
        cut = Builder(block + 1000 + (0 if s < 0 else 10000))
        # Seen from the room.
        g = Facade(f.at(u + s * 5.0, 0, 0), f.normal * -s, f.right * -s)
        along = lambda t: s * -t
        for k in range(3):
            t = -4.2 - 2.75 * k
            g.prism(cut, shifted(arch_outline(1.9, 0.6, 3.4, 1.9, 0.0, steps=7), along(t)), -0.4, 0.3, WALL, bevel=0)
            moulding(g, b, along(t), 1.9, 3.4, 1.9, -0.03, 0.13, -0.42, -0.03, steps=8)
            for e in (-1, 1):
                # Its feet: a dressed jamb and a shaft on the bench.
                a, c = sorted((along(t) + e * 0.92, along(t) + e * 1.06))
                g.prism(b, rect(a, 0.45, c, 3.42), -0.415, -0.1, DRESSED, bevel=0.012)
                q = g.at(along(t) + e * 1.02, 0, -0.135)
                base_and_cap(b, q.x, q.y, 0.08, 0.46, 3.44, n=8)
        g.profile(b, [(-0.2, FOOT), (-0.012, FOOT), (-0.012, 0.42), (-0.05, 0.5), (-0.2, 0.5)], *sorted((along(BACK - 0.05), along(deep))), DRESSED, bevel=0.015)
        g.profile(b, [(-0.2, 5.55), (-0.02, 5.68), (-0.02, 5.78), (-0.2, 5.9)], *sorted((along(BACK - 0.05), along(deep))), DRESSED, bevel=0.012)
        solids.append((side, cut))
    back = Facade(f.at(u, 0, deep), f.right, f.normal)
    end, cut = Builder(block + 20000), Builder(block + 21000)
    back.prism(end, rect(-6.02, FOOT, 6.02, 8.92), -1.02, -in_, WALL, bevel=0)
    face = Facade(back.at(0, 0, -in_), f.right, f.normal)
    light(face, b, cut, 0, 2.6, 1.7, 4.2, 2.6, 1.0, glazed=False, blind=True)
    # Two lights under a ring of three: nothing in it to make a cross.
    for s in (-1, 1):
        band(face, b, s * 0.675, 1.25, 3.8, 1.25, -0.02, 0.07, -0.5, -0.2)
    face.prism(b, rect(-0.05, 1.67, 0.05, 4.05), -0.496, -0.18, DRESSED, bevel=0.01)
    trefoil(face, b, 0, 5.58, 0.56, -0.49, -0.19)
    back.profile(b, [(-0.2, FOOT), (-0.02, FOOT), (-0.02, 0.42), (-0.06, 0.49), (-0.2, 0.49)], -4.95, 4.95, DRESSED, bevel=0.015)
    solids.append((end, cut))
    # The vault: cells between flat ribs; nothing of it under 7 m. No ridge
    # rib: it would cross the others.
    shell = lambda d0, d1: [(u + p, z) for p, z in flat_arch(5.14, top, 1.3, d0)] + [(u + p, z) for p, z in flat_arch(5.14, top, 1.3, d1)[::-1]]
    f.prism(b, shell(0.2, 0.55), deep - 0.1, BACK + 0.05, WALL, bevel=0)
    for k in range(5):
        t = BACK - 0.2 - 2.02 * k
        f.prism(b, shell(0.02, 0.24), t - 0.17, t + 0.17, DRESSED, bevel=0.03)
    # Candles on an iron rack, against the back wall on either side.
    for s in (-1, 1):
        for tier, (z, t) in enumerate(((0.95, 0.3), (1.35, 0.12))):
            back.profile(b, [(t - 0.09, z), (t + 0.09, z), (t + 0.09, z + 0.035), (t - 0.09, z + 0.035)], s * 3.3 - 0.8, s * 3.3 + 0.8, IRON, bevel=0)
            for k in range(6):
                p = back.at(s * 3.3 - 0.66 + 0.264 * k, 0, t)
                h = 0.09 + 0.2 * random.Random(block + 100 * s + 10 * tier + k).random()
                tube(b, p.x, p.y, 0.034, 0.03, z + 0.03, z + 0.035 + h, PLASTER, n=7)
                if tier == 1 and k in (1, 4):
                    effect("candle", (p.x, p.y, z + 0.035 + h), 0.08)
        for e in (-0.78, 0.78):
            p, q, r = (back.at(s * 3.3 + e, *at) for at in ((0.0, 0.37), (0.97, 0.3), (1.37, 0.1)))
            rod(b, p, q, 0.018, IRON)
            rod(b, q, r, 0.018, IRON)
            rod(b, back.at(s * 3.3 + e, 0.0, 0.05), r, 0.018, IRON)
    p = f.at(u, 0, -6.2)
    effect("lamp", (p.x, p.y, 5.2), 0.6)


def aisles():
    """The long walls, 9 m, and the chapels behind their gates; behind them
    what is left of the storey above."""
    ROUND.clear()
    b, solids = Builder(), []
    for side, f in enumerate((Facade((0, -32, 0), -X, Y), Facade((0, 32, 0), X, -Y))):
        block = 1_000_000 * (side + 1)
        west = 1 if side == 0 else -1  # which way along u the flood lies
        rng = random.Random(30 + side)
        for part, (u0, u1) in enumerate(((-44.0, GATE[0]), (GATE[1], 44.0))):
            lo, hi = u0 - 0.6 * (part == 0), u1 + 0.6 * (part == 1)
            if part == 0 and west < 0:
                lo = -47.0
            if part == 1 and west > 0:
                hi = 47.0
            if part == 0:
                hi -= 0.3
            else:
                lo += 0.3
            level = lambda u: WALL_TOP - 0.15 if abs(u) < 44 else 6.0
            solid, cut = wall(f, block + part * 100000, lo, hi, level, BACK, PLANE, 60 + side * 7 + part, 0.3, b=b, least=8.5 if abs(lo) < 45 and abs(hi) < 45 else 0.0), Builder(block + part * 100000 + 50000)
            for u in [x for x in BAYS_AT if u0 <= x < u1]:
                bay(b, cut, f, u, int(rng.random() * 1e6))
            for u in {x + d for x in BAYS_AT for d in (0, 6) if u0 <= x < u1 and u0 < x + d < u1}:
                pier(b, f, u)
            solids.append((solid, cut))
        over = Builder(block + 300000)
        f.prism(over, [(GATE[0] - 0.31, 7.5), (GATE[0] - 0.31, 9.0), (GATE[1] + 0.31, 9.0), (GATE[1] + 0.31, 7.5)] , BACK + 0.01, PLANE + 0.004, WALL, bevel=0)
        hole = Builder(block + 310000)
        arch = flat_arch(5.0, 7.02, 1.15, 0.6)
        f.prism(hole, [(21 + arch[0][0], 6.0)] + [(21 + p, z) for p, z in arch] + [(21 + arch[-1][0], 6.0)], BACK - 0.5, 0.5, WALL, bevel=0)
        solids.append((over, hole))
        chapel(b, solids, f, 21.0, block + 400000)
        # The storey above: stumps set back on the wall, each its own height.
        for k, (a, c, peak) in enumerate(((-43.5, -34.0, 15.5), (-31.0, -26.5, 11.5), (-21.0, -10.0, 13.5), (-5.0, 1.5, 17.5), (5.0, 9.5, 11.0), (13.5, 29.5, 13.0), (33.5, 43.5, 16.5 if side else 12.5))):
            if side:
                a, c = a + 1.5 * (k % 3 - 1) * (0 < k < 6), c + 1.2 * ((k + 1) % 3 - 1) * (0 < k < 6)
            slope = lerp([(a, 9.8), (a + (c - a) * rng.uniform(0.25, 0.7), peak), (c, 10.2)])
            solids.append((wall(f, block + 500000 + 1000 * k, a, c, slope, -2.3, -1.75, 400 + k + 50 * side, 0.7, foot=7.9, b=b, coarse=1.4), None))
            # Its face has come off lower down.
            lower = lambda u: 8.6 + (slope(u) - 8.6) * 0.62
            solids.append((wall(f, block + 600000 + 1000 * k, a + 0.3, c - 0.4, lower, -1.75, -1.38 - 0.01 * k, 500 + k + 50 * side, 0.6, foot=7.9, b=b, coarse=1.4), None))
    return b, solids, 0.0


def aisles_shadow():
    """The aisles for the shadow map: walls, stumps and chapels as slabs."""
    b = Builder()
    for side, f in enumerate((Facade((0, -32, 0), -X, Y), Facade((0, 32, 0), X, -Y))):
        for lo, hi in ((-46, 15.7), (26.3, 46)):
            f.prism(b, rect(lo, FOOT, hi, 8.6), BACK, PLANE - 0.1, DRESSED, bevel=0)
        f.prism(b, [(15.7, 7.7), (18, 8.3), (21, 8.6), (24, 8.3), (26.3, 7.7), (26.3, 8.8), (15.7, 8.8)], BACK, PLANE - 0.1, DRESSED, bevel=0)
        for u in (15.4, 26.6):
            f.prism(b, rect(u - 0.35, FOOT, u + 0.35, 8.8), -12.0, BACK, DRESSED, bevel=0)
        f.prism(b, rect(15, FOOT, 27, 8.8), -12.0, -11.3, DRESSED, bevel=0)
        f.prism(b, rect(15, 8.6, 27, 8.9), -12.0, BACK, DRESSED, bevel=0)
        for a, m, c, peak in ((-43, -38, -34, 14.5), (-21, -15, -10, 12.5), (-5, -2, 1.5, 16.5), (14, 21, 29, 12.0), (34, 38, 43, 14.0 if side else 11.5)):
            f.prism(b, [(a, 8.5), (c, 8.5), (m, peak)], -2.2, -1.6, DRESSED, bevel=0)
    return b, [], 0.0


def lay_aisles(obj, rows):
    lay_stone(obj, rows)

    def hidden(at, normal):
        side = 1 if at.y > 0 else -1
        u, out = abs(at.x * side - 21), abs(at.y)
        return out > 34.2 and normal.y * side > 0.9 and (u > 5.3 or out > 43.5)
    unseen(obj, hidden)


# -------------------------------------------------------------- window wall

SILL, GLASS_HIGH = 5.5, 24.0
PICTURE = "drowned-window"


def glass_shape():
    """The glass's outline in the wall (u, z), up its left side, over and
    down, and its box in the picture (u0, v0, u1, v1)."""
    known = hub.LIBRARY_SETS[PICTURE]["glass"]
    points = known["outline"]
    u0, v0, u1, v1 = (pick(p[k] for p in points) for pick in (min, max) for k in (0, 1))
    wide = GLASS_HIGH * known["aspect"]
    shape = [((u - (u0 + u1) / 2) / (u1 - u0) * wide, SILL + (v - v0) / (v1 - v0) * GLASS_HIGH) for u, v in points]
    if sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(shape, shape[1:] + shape[:1])) > 0:
        shape.reverse()
    # Begin at the lower left corner.
    first = min(range(len(shape)), key=lambda k: shape[k][0] + shape[k][1])
    return shape[first:] + shape[:first], (u0, v0, u1, v1)


def lay_picture(obj, rows):
    """The glass wears its one picture once."""
    lay_round(obj, rows)
    shape, (u0, v0, u1, v1) = glass_shape()
    left, right = min(p[0] for p in shape), max(p[0] for p in shape)
    mesh = obj.data
    uv = mesh.uv_layers["UVMap"]
    for poly in mesh.polygons:
        if poly.material_index == GLASS:
            for li in poly.loop_indices:
                co = mesh.vertices[mesh.loops[li].vertex_index].co
                # The wall looks west, so the picture's left is north.
                uv.data[li].uv = (u0 + (u1 - u0) * (-co.y - left) / (right - left), v0 + (v1 - v0) * (co.z - SILL) / GLASS_HIGH)


def along(path, step):
    """A path's points about `step` apart, with the way out of it (left of
    its direction)."""
    points = [Vector(p) for p in path]
    lengths = [0.0]
    for p, q in zip(points, points[1:]):
        lengths.append(lengths[-1] + (q - p).length)
    n = max(2, round(lengths[-1] / step))
    out = []
    for k in range(n + 1):
        s = lengths[-1] * k / n
        i = min(max(1, next((i for i, l in enumerate(lengths) if l >= s - 1e-9), len(lengths) - 1)), len(points) - 1)
        p, q = points[i - 1], points[i]
        d = (q - p).normalized()
        out.append((p + (q - p) * ((s - lengths[i - 1]) / (lengths[i] - lengths[i - 1])), Vector((-d.y, d.x))))
    return out


def surround(f, b, shape, d0, d1, t0, t1, step):
    """Stones round an opening of any outline, up one side, over and down."""
    top = max(range(len(shape)), key=lambda k: shape[k][1])
    left, right = shape[:top + 1], shape[top:]
    for half in (left, [(-u, z) for u, z in right[::-1]]):
        turned = half is not left
        points = along(half, step)
        for (p, n), (q, m) in zip(points, points[1:]):
            last = q is points[-1][0]
            inner, outer = [p + n * d0, q + m * d0], [p + n * d1, q + m * d1]
            if last:
                # The two halves meet over the middle.
                for d, end in ((d0, inner), (d1, outer)):
                    a, c = end
                    way = (c - a).normalized()
                    end[1] = a + way * (-a.x / way.x) if way.x > 1e-6 else c
            quad = [(v.x, v.y) for v in inner + outer[::-1]]
            f.prism(b, [(-u, z) for u, z in quad] if turned else quad, t0, t1, DRESSED, bevel=0.03)


def tracery_bars(f, b):
    """The window's stone, drawn to its picture. The painted glass has three
    level leads; no stone bar passes over one, so no two make a cross: an eye
    round the moon stands on the horizon and branches up to the arch, low
    lights part the foot of the glass, and thorns grow in from the jambs."""
    back, front = -0.29, 0.02
    left_half = GLASS_HIGH * hub.LIBRARY_SETS[PICTURE]["glass"]["aspect"] / 2
    zc, r, horizon_at = MOON_AT
    low = math.asin((horizon_at - zc) / (r + 0.14))
    ring_stone(f, b, 0, zc, r, r + 0.26, back, front, n=26, a0=low, a1=math.pi - low, bevel=0.02)
    ring_stone(f, b, 0, zc, r + 0.24, r + 0.4, back, front - 0.09, n=26, a0=low, a1=math.pi - low)
    head = SILL + GLASS_HIGH
    on = lambda degrees, d=0.2: ((r + d) * math.cos(math.radians(degrees)), zc + (r + d) * math.sin(math.radians(degrees)))
    for s in (-1, 1):
        k = [0]

        def go(path, half):
            k[0] += 1
            strip(f, b, [(s * u, z) for u, z in path], half, back + 0.004 * k[0], front - 0.03 - 0.012 * k[0] - (0.006 if s > 0 else 0))
        # From the eye: to the head, to the arch's shoulder, to its foot.
        go(curve(on(72), (1.1, 25.9), (0.75, 27.4), (0.02, head - 0.2), 9), (0.15, 0.1))
        go(curve(on(38), (2.3, 24.6), (2.6, 25.4), (2.95, 26.9), 8), (0.14, 0.09))
        go(curve(on(6), (2.7, 23.0), (3.6, 23.4), (4.2, 24.6), 8), (0.13, 0.09))
        go(curve((0.78, 26.7), (1.1, 27.1), (1.5, 27.3), (2.0, 28.0), 6), (0.09, 0.06))
        # The low lights: two stems a side, their heads below the first lead.
        for stem, half in ((1.65, 0.12), (3.05, 0.09)):
            go([(stem, SILL - 0.05), (stem, 8.3)], (half, half))
        go(curve((1.65, 8.2), (1.62, 9.2), (0.9, 9.9), (0.0, 10.45), 8), (0.11, 0.07))
        go(curve((1.65, 8.2), (1.68, 8.9), (1.9, 9.4), (2.35, 9.9), 6), (0.1, 0.06))
        go(curve((3.05, 8.2), (3.02, 8.9), (2.8, 9.4), (2.35, 9.9), 6), (0.085, 0.06))
        go(curve((3.05, 8.2), (3.08, 8.9), (3.35, 9.5), (3.8, 9.9), 6), (0.085, 0.06))
        go(curve((left_half, 8.4), (left_half - 0.03, 9.0), (4.2, 9.5), (3.8, 9.9), 6), (0.085, 0.06))
        # Thorns from the jambs, between the leads.
        for z0, z1 in ((11.2, 16.7), (17.7, 20.6)):
            z = (z0 + z1) / 2
            reach = 0.17 * (z1 - z0) + 0.15
            tip = (left_half - reach, z)
            go(curve((left_half + 0.05, z0), (left_half - 0.05, z0 + (z - z0) * 0.6), (tip[0] + 0.25, z - 0.1), tip, 7), (0.12, 0.05))
            go(curve((left_half + 0.05, z1), (left_half - 0.05, z1 - (z1 - z) * 0.6), (tip[0] + 0.25, z + 0.1), tip, 7), (0.12, 0.05))


# The painted moon in the wall: its height, the eye's inner radius and the
# height of the horizon's lead.
MOON_AT = (22.64, 1.92, 21.05)


def window_wall():
    """The east wall and its one window."""
    ROUND.clear()
    b, solids = Builder(), []
    f = Facade((44, 0, 0), -Y, -X)
    shape, _ = glass_shape()
    line = [(-35, 12), (-31, 13), (-24, 12.5), (-18.4, 16), (-17.4, 28), (-13, 32.0), (-6, 36.0), (-2, 37.2), (3, 37.0),
            (7, 34.6), (12, 33.2), (17.2, 29.5), (18.2, 17.5), (24, 14.5), (30, 12), (35, 12.5)]
    height = lerp(line)
    rng = random.Random(12)
    middle = -1.3
    face, cut = Builder(1_000_000), Builder(1_500_000)
    core, through = Builder(2_000_000), Builder(2_500_000)
    for solid, t0, t1, drop in ((face, middle, PLANE, 1.1), (core, -2.4, middle, 0.0)):
        top = [(u, min(z, 38.0)) for u, z in broken(-34.6, 34.6, lambda u: height(u) - drop, rng, 0.75)]
        f.prism(solid, [(-34.6, FOOT), (34.6, FOOT)] + top[::-1], t0, t1, WALL, bevel=0)
        crest(b, f, top, t0, t1, rng, 0.5, gaps=((-25.5, -21.5), (21.5, 25.5)))
    solids += [(face, cut), (core, through)]
    grow = lambda d: [(p.x + n.x * d, p.y + n.y * d) for p, n in along(shape, 0.8)]
    left, right = min(p[0] for p in shape), max(p[0] for p in shape)
    for hole in (cut, through):
        f.prism(hole, [(left - 0.5, SILL - 0.6)] + grow(0.5) + [(right + 0.5, SILL - 0.6)], -3.0, 0.5, WALL, bevel=0)
    # Three orders stepping out of the wall, and a hood.
    for d0, d1, front, step in ((-0.06, 0.42, 0.12, 1.1), (0.38, 0.86, 0.28, 1.0), (0.82, 1.34, 0.42, 1.25), (1.42, 1.66, 0.56, 1.7)):
        surround(f, b, shape, d0, d1, -0.34 if d0 < 1.4 else PLANE - 0.05, front, step)
    f.prism(b, shape, -0.36, -0.3, GLASS, bevel=0)
    f.profile(b, [(-0.5, SILL - 0.75), (0.1, SILL - 0.75), (0.62, SILL - 0.3), (0.62, SILL - 0.16), (-0.1, SILL + 0.02), (-0.5, SILL + 0.02)],
              left - 1.75, right + 1.75, DRESSED, bevel=0.03)
    tracery_bars(f, b)
    # Under it and to the sides, as the aisles are.
    for k in range(11):
        bay_low(b, cut, f, -33 + 6 * k, 900 + k)
    for u in range(-27, 30, 6):
        q = f.at(u, 0, -0.15)
        f.prism(b, rect(u - 0.42, FOOT, u + 0.42, 4.6), PLANE - 0.1, -0.13, WALL, bevel=0.02)
        base_and_cap(b, q.x, q.y, 0.085, 0.4, 4.58, n=8)
    course = lambda u0, u1, z: f.profile(b, [(PLANE - 0.1, z - 0.16), (-0.12, z - 0.16), (0.03, z), (0.03, z + 0.1), (PLANE - 0.1, z + 0.26)], u0, u1, DRESSED, bevel=0.02)

    def lancet(u, w, z, spring, R, deep):
        f.prism(cut, shifted(arch_outline(w, z, spring, R, 0.0, steps=8), u), -deep, 0.5, WALL, bevel=0)
        moulding(f, b, u, w, spring, R, -0.02, 0.11 * w, -deep - 0.02, -0.03, steps=7)

    def shafted(u, r, z0, z1, **foot):
        q = f.at(u, 0, -0.14)
        base_and_cap(b, q.x, q.y, r, z0, z1, n=8, **foot)

    for s in (-1, 1):
        # Two storeys of tall blind lights, each of two under one arch.
        for u in (8.4, 12.2):
            for z, spring in ((6.4, 12.0), (16.0, 21.4)):
                lancet(s * u, 2.3, z, spring, 2.6, 0.5)
                for e in (-1, 1):
                    moulding(f, b, s * u + e * 0.58, 1.12, spring - 0.6, 1.12, -0.03, 0.07, -0.55, -0.3, steps=6)
                    shafted(s * u + e * 1.28, 0.11, z, spring + 0.03, sink=0.15)
                f.prism(b, rect(s * u - 0.05, z, s * u + 0.05, spring - 0.45), -0.55, -0.31, DRESSED, bevel=0)
                trefoil(f, b, s * u, spring + 0.95, 0.5, -0.55, -0.32)
                f.profile(b, [(-0.6, z - 0.3), (0.0, z - 0.3), (0.0, z - 0.12), (-0.2, z + 0.03), (-0.6, z + 0.03)], s * u - 1.5, s * u + 1.5, DRESSED, bevel=0.02)
        inner, outer = sorted((s * 6.75, s * 13.98))
        for z in (5.05, 14.75):
            course(inner, outer, z)
        # The gallery over them: a row of small arches on shafts.
        inner, outer = sorted((s * 6.45, s * 13.98))
        course(inner, outer, 24.6)
        for k in range(6):
            u = s * (7.15 + 1.2 * k)
            lancet(u, 0.88, 24.9, 27.1, 0.95, 0.65)
            if k:
                shafted(u - s * 0.6, 0.085, 24.86, 27.14, sink=0.15)
        # The strip the row's arches met, and the aisle's broken window
        # between two blind ones.
        f.prism(b, rect(s * 15 - 0.95, 5.0, s * 15 + 0.95, 26.0), PLANE - 0.1, 0.12, WALL, bevel=0.03)
        inner, outer = sorted((s * 16.05, s * 31.9))
        course(inner, outer, 5.05)
        for hole in (cut, through):
            f.prism(hole, shifted(arch_outline(3.0, 6.0, 9.2, 3.0, 0.3, steps=8), s * 23.5), -3.0, 0.5, WALL, bevel=0)
        lining(f, b, s * 23.5, 3.0, 5.97, 9.2, 3.0, 0.0, 0.32, -1.4, -0.05, course=0.6)
        for u in (18.7, 28.3):
            lancet(s * u, 1.6, 6.0, 8.2, 1.7, 0.5)
            for e in (-1, 1):
                shafted(s * u + e * 0.9, 0.09, 5.98, 8.23, under=True)
    f.prism(cut, disc(0, 33.2, 1.0), -0.8, 0.5, WALL, bevel=0)
    trefoil(f, b, 0, 33.2, 1.06, -0.7, 0.02)
    return b, solids, 0.0


def lay_window_wall(obj, rows):
    lay_picture(obj, rows)
    shade_feet(obj)
    # Lit from behind only: no lamp shines back from it.
    bsdf = next(n for n in obj.data.materials[GLASS].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Roughness"].default_value = 1.0
    bsdf.inputs["Specular IOR Level"].default_value = 0.0
    unseen(obj)


def bay_low(b, cut, f, u0, seed):
    """Six metres of the east wall's foot: blind arches under a string."""
    rng = random.Random(seed)
    f.profile(b, [(PLANE - 0.1, FOOT), (-0.02, FOOT), (-0.02, 0.34), (-0.06, 0.4), (PLANE - 0.1, 0.4)], u0 + 0.4, u0 + 5.6, DRESSED, bevel=0.02)
    for k in range(4):
        u = u0 + 1.05 + 1.3 * k
        f.prism(cut, shifted(arch_outline(1.02, 0.42, 3.1, 1.02, 0.0, steps=6), u), -0.6, 0.2, WALL, bevel=0)
        moulding(f, b, u, 1.02, 3.1, 1.02, -0.02, 0.1, -0.62, -0.05)
        if k:
            q = f.at(u - 0.65, 0, -0.15)
            if rng.random() > 0.25:
                base_and_cap(b, q.x, q.y, 0.075, 0.39, 3.14, n=8)


# -------------------------------------------------------------------- west

def west():
    """The fallen west end: one heap from wall to wall, its foot outside the
    floor. A core of rubble under drums, arch stones and blocks."""
    ROUND.clear()
    b = Builder()
    rng = random.Random(8)
    section = [(0.35, -0.3), (0.5, 0.7), (0.75, 1.5), (1.4, 2.5), (2.0, 2.8), (2.8, 3.1), (4.6, 2.9), (7.0, 1.8), (10.5, 0.2), (13.0, -0.4)]
    swell = lambda y: 0.95 + 0.22 * mnoise.noise(Vector((y * 0.13, 3.1, 0))) + 0.25 * (abs(y) / 32) ** 3
    bm = b.bm
    b.count += 1
    grid = []
    for i in range(89):
        y = -33.0 + 0.75 * i
        grid.append([bm.verts.new((-44 - d - 0.35 * abs(mnoise.noise(Vector((y * 0.6, d, 1)))), y + 0.4 * mnoise.noise(Vector((y, d, 5))),
                                   z * swell(y) + (0.35 * mnoise.noise(Vector((y * 0.8, d * 0.8, 9))) + 0.3 * mnoise.noise(Vector((y * 2.3, d * 2.3, 4))) if z > 0 else 0))) for d, z in section])
    faces = [bm.faces.new((p[j], p[j + 1], q[j + 1], q[j])) for p, q in zip(grid, grid[1:]) for j in range(len(section) - 1)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
    b.tag(faces, SLATE)
    ground = lerp(section)

    def settle(make):
        """Makes a piece, then moves it west until it is off the floor."""
        before = len(bm.verts)
        make()
        bm.verts.ensure_lookup_table()
        new = bm.verts[before:]
        over = max(v.co.x for v in new) + 44.06
        if over > 0:
            for v in new:
                v.co.x -= over

    tilt = lambda much: tuple(rng.uniform(-much, much) for _ in range(2)) + (rng.uniform(-3.1, 3.1),)
    # The face: great blocks shoulder to shoulder, then what lies on them.
    y = -32.6
    while y < 32.6:
        size = (rng.uniform(0.8, 1.3), rng.uniform(1.0, 2.1), rng.uniform(0.6, 1.1))
        y += size[1] / 2
        settle(lambda: stone(b, (-44.7, y, size[2] * 0.36), size, (rng.uniform(-0.2, 0.2), rng.uniform(-0.25, 0.1), rng.uniform(-0.3, 0.3)), rng.choice((WALL, DRESSED, DRESSED))))
        y += size[1] / 2 - 0.12
    for _ in range(158):
        d = 0.5 + 6.5 * rng.random() ** 1.5
        y = rng.uniform(-32.5, 32.5)
        s = rng.uniform(0.35, 1.0) if rng.random() < 0.75 else rng.uniform(1.0, 1.5)
        size = (s * rng.uniform(0.9, 2.0), s * rng.uniform(0.8, 1.3), s * rng.uniform(0.6, 1.0))
        settle(lambda: stone(b, (-44 - d, y, ground(d) * swell(y) + size[2] * 0.2), size, tilt(0.55), rng.choice((WALL, DRESSED, DRESSED)), 0.03))
    # Small stuff in the gaps.
    for _ in range(130):
        d, y = 0.5 + 6.0 * rng.random() ** 1.3, rng.uniform(-32.6, 32.6)
        s = rng.uniform(0.14, 0.42)
        settle(lambda: stone(b, (-44 - d, y, ground(d) * swell(y) + s * 0.12), (s * rng.uniform(1, 1.9), s, s * rng.uniform(0.6, 1)), tilt(0.7), rng.choice((WALL, DRESSED)), 0))
    # Drums and lengths of the shafts.
    for k in range(16):
        d, y = rng.uniform(1.0, 5.0), -30 + 4.0 * k + rng.uniform(-1.2, 1.2)
        r, long = rng.choice(((0.42, 2.6), (0.42, 1.7), (0.95, 1.1), (1.25, 0.9)))
        spin = Matrix.Rotation(rng.uniform(-3.1, 3.1), 3, "Z") @ Matrix.Rotation(rng.uniform(1.0, 1.6), 3, "Y")
        at = Vector((-44 - d, y, ground(d) * swell(y) + r * 0.45))
        settle(lambda: b.solid([at + spin @ Vector((r * math.cos(a), r * math.sin(a), -long / 2)) for a in linspace(0, 2 * math.pi, 13)[:-1]], spin @ Vector((0, 0, long)), DRESSED, 0.03))
    # Lengths of arch, as they broke.
    for k in range(7):
        y, d = -27 + 9 * k + rng.uniform(-2, 2), rng.uniform(1.5, 3.5)
        spin = Matrix.Rotation(rng.uniform(-3.1, 3.1), 3, "Z") @ Matrix.Rotation(rng.uniform(-0.6, 0.6), 3, "X")
        at = Vector((-44 - d, y, ground(d) * swell(y) - 0.5))
        for order, (r0, r1, half) in enumerate(((3.0, 3.55, 0.42), (3.5, 4.05, 0.72))):
            for j in range(3 - order):
                a0, a1 = 0.55 + 0.28 * j, 0.55 + 0.28 * (j + 1)
                points = [at + spin @ Vector((r * math.cos(a) - 2.4, -half, r * math.sin(a) - 1.5)) for r, a in ((r0, a0), (r1, a0), (r1, a1), (r0, a1))]
                settle(lambda: b.solid(points, spin @ Vector((0, 2 * half, 0)), DRESSED, 0.03))
    return b, [], 0.0


def lay_west(obj, rows):
    """The rubble between the blocks is wet and dark; nearly every block is
    a little its own shade."""
    lay_round(obj, rows)
    unseen(obj)
    mesh, blocks = obj.data, obj.data.attributes["block"].data
    for poly in mesh.polygons:
        shade = 0.3 if poly.material_index == SLATE else 0.7 + 0.3 * random.Random(blocks[poly.index].value).random()
        toned(mesh, poly.loop_indices, lambda _: shade)


# ------------------------------------------------------------------- ruins

# The towers that stand in the flood: centre and half their width.
TOWERS = ((-84.0, 25.0, 6.0), (-150.0, -46.0, 5.0), (-30.0, 128.0, 5.5))


def mound(b, x, y, half, rng):
    """What fell off a tower, heaped round its foot and out into the water."""
    slope = [(0.3, 1.5), (2.0, 0.6), (3.6, -0.6)]
    b.ring([(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)],
           [(-0.05, -0.6), *reversed(slope), (-0.05, 1.7)], WALL)
    ground = lerp(slope)
    for k in range(64):
        side, along = k % 4, rng.uniform(-half - 2.0, half + 2.0)
        d = 0.4 + 4.4 * rng.random() ** 1.3
        size = (rng.uniform(1.3, 3.0), rng.uniform(1.0, 2.0), rng.uniform(0.8, 1.5))
        out = half + d
        px, py = ((out, along), (along, out), (-out, along), (along, -out))[side]
        stone(b, (x + px, y + py, max(ground(d), -0.3) + 0.25 * size[2]), size,
              (rng.uniform(-0.5, 0.5), rng.uniform(-0.5, 0.5), rng.uniform(-3, 3)), rng.choice((WALL, WALL, DRESSED)), 0)


def lay_ruins(obj, rows):
    lay_round(obj, rows)
    # Wet and black where the flood reaches, with a hard tide line.
    shade_feet(obj, (2.4, 3.3), ((-1, 0.22), (0, 0.24), (2.4, 0.4), (3.3, 1.0)))
    unseen(obj)


def ruins():
    """What stands outside: the west front's stumps, a broken tower, the
    transepts' walls and drowned roofs far out."""
    ROUND.clear()
    b, solids = Builder(), []
    stump = lambda k, f, u0, u1, line, thick, lights=(): solids.append(ruined(k, f, u0, u1, line, thick, lights))

    def ruined(k, f, u0, u1, line, thick, lights):
        solid = wall(f, 1_000_000 + 10000 * k, u0, u1, lerp(line), -thick, 0, 70 + k, 1.0, b=b, share=0.2, coarse=1.7)
        if not lights:
            return solid, None
        cut = Builder(2_000_000 + 10000 * k)
        for u, w, z, spring in lights:
            f.prism(cut, shifted(arch_outline(w, z, spring, w, 0.3, steps=7), u), -thick - 0.5, 0.5, WALL, bevel=0)
            lining(f, b, u, w, z - 0.02, spring, w, 0.0, 0.32, -thick + 0.1, 0.08, course=1.0)
        return solid, cut

    front = Facade((-60, 0, 0), Y, X)
    stump(0, front, -33, -8, [(-33, 9), (-24, 17), (-15, 12), (-8, 4)], 2.4, [(-22, 2.6, 5, 9.5)])
    stump(1, front, 9, 34, [(9, 7), (14, 19), (20, 23), (27, 13), (34, 8)], 2.4, [(19, 3.2, 6, 13.5)])
    north, south = Facade((0, 56, 0), X, -Y), Facade((0, -56, 0), -X, Y)
    stump(2, north, -34, -9, [(-34, 11), (-27, 21), (-18, 16), (-9, 8)], 1.8, [(-26, 2.6, 7, 13)])
    stump(3, north, 33, 60, [(33, 7), (42, 18), (50, 25), (60, 12)], 1.8, [(47, 3.0, 8, 16)])
    stump(4, south, -58, -30, [(-58, 9), (-46, 15), (-37, 22), (-30, 10)], 1.8, [(-39, 2.8, 8, 14.5)])
    stump(5, south, -6, 14, [(-6, 7), (2, 17), (8, 13), (14, 6)], 1.8, [(3, 2.4, 6, 11)])
    # The tower the bell hung in: two walls high, two fallen in.
    cx, cy, h = TOWERS[0]
    faces = (Facade((cx, cy - h, 0), X, -Y), Facade((cx + h, cy, 0), Y, X), Facade((cx, cy + h, 0), -X, Y), Facade((cx - h, cy, 0), -Y, -X))
    lines = ([(-6, 47), (-1, 45), (6, 31)], [(-6, 31), (0, 24), (6, 36)], [(-6, 36), (6, 49)], [(-6, 49), (6, 47)])
    for k, (f, line) in enumerate(zip(faces, lines)):
        reach = h if k % 2 == 0 else h - 1.38
        stump(6 + k, f, -reach, reach, line, 1.4, [(-2.2, 1.6, 26 if k % 2 == 0 else 14, 33 if k % 2 == 0 else 18)])
    for z in (12.0, 23.0):
        b.ring([(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)],
               [(-0.05, z - 0.2), (0.1, z - 0.2), (0.3, z), (0.3, z + 0.15), (0.0, z + 0.4), (-0.05, z + 0.4)], DRESSED)
    # Two more towers far out, for the fog to take.
    for k, (x, y, half, peaks) in enumerate(((*TOWERS[1], (33, 24, 30, 37)), (*TOWERS[2], (27, 38, 34, 22)))):
        faces = (Facade((x, y - half, 0), X, -Y), Facade((x + half, y, 0), Y, X), Facade((x, y + half, 0), -X, Y), Facade((x - half, y, 0), -Y, -X))
        for n, f in enumerate(faces):
            reach = half if n % 2 == 0 else half - 1.62
            stump(20 + 4 * k + n, f, -reach, reach, [(-reach, peaks[n]), (reach, peaks[(n + 1) % 4])], 1.6)
    for k, tower in enumerate(TOWERS):
        mound(b, *tower, random.Random(90 + k))
    return b, solids, 0.0


HOLE = (-47.0, -44.5, 47.0, 44.5)


# Rings of the flood. Up to OPAQUE it is solid; then it thins out to nothing,
# before its edge, and the sky's pale foot shows in its place.
RINGS = (68, 80, 92, 104, 116, 124, 132, 142, 152, 166, 185, 210, 245, 290, 340)
OPAQUE = 132
SECTORS = 8


def flood_angles():
    """Even steps, the hole's corners and more at each tower, whose
    reflection the corners carry."""
    x0, y0, x1, y1 = HOLE
    out = {round(2 * math.pi * k / 32, 5) for k in range(32)}
    keep = [math.atan2(y, x) for x in (x0, x1) for y in (y0, y1)]
    for x, y, half in TOWERS:
        a, wide = math.atan2(y, x), half / math.hypot(x, y)
        keep += [a + wide * k for k in (-2.4, -1.2, -0.6, 0, 0.6, 1.2, 2.4)]
    return sorted(out | {round(a % (2 * math.pi), 5) for a in keep})


def on_hole(a):
    x0, y0, x1, y1 = HOLE
    c, s = math.cos(a), math.sin(a)
    return min(((x1 if c > 0 else x0) / c) if abs(c) > 1e-9 else 1e9, ((y1 if s > 0 else y0) / s) if abs(s) > 1e-9 else 1e9)


def flood_ring(bm, radii, angles, close, lift=0.02):
    """Quads between circles; a radius of None is the hole's edge."""
    at = lambda a, r: bm.verts.new((*(Vector((math.cos(a), math.sin(a))) * (r or on_hole(a))), lift))
    grid = [[at(a, r) for a in angles] for r in radii]
    n = len(angles)
    return [bm.faces.new((low[k], high[k], high[(k + 1) % n], low[(k + 1) % n]))
            for low, high in zip(grid, grid[1:]) for k in range(n if close else n - 1)]


def horizon():
    """The flood beyond the walls, out into the fog: a sheet with a hole
    where the church stands. A model of its own, so that its size does not
    take the ruins' share of their baked shading. `lay_flood` adds the far
    part that fades."""
    b = Builder()
    b.count += 1
    b.tag(flood_ring(b.bm, (None, *(r for r in RINGS if r <= OPAQUE)), flood_angles(), True), GLASS)
    return b, [], 0.0


def flood_tone(co):
    """Broad patches, and the towers standing on their heads in the water,
    drawn out toward the church."""
    tone = 0.86 + 0.16 * mnoise.noise(Vector((co.x * 0.016, co.y * 0.016, 4.0)))
    away = math.hypot(co.x, co.y)
    for x, y, half in TOWERS:
        far = math.hypot(x, y)
        off = (math.atan2(co.y, co.x) - math.atan2(y, x) + math.pi) % (2 * math.pi) - math.pi
        across = lerp([(0, 1.0), (1.2, 0.9), (2.4, 0.0)])(min(2.4, abs(off) * far / half))
        along = lerp([(-60, 0.0), (-14, 0.85), (0, 1.0), (10, 0.8), (22, 0.0)])(min(22, max(-60, away - far)))
        tone *= 1 - 0.75 * across * along
    return tone


def lay_flood(obj, rows):
    """Its tones, and the far part: opaque at OPAQUE, gone at the last ring.
    That is cut into sectors, so that each is sorted by its own distance and
    a spell in the church is drawn over it."""
    material = obj.data.materials[GLASS]
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Roughness"].default_value = 0.9
    bsdf.inputs["Specular IOR Level"].default_value = 0.15
    fading = material.copy()
    fading.name = f"{material.name}-far"
    tree = fading.node_tree
    tone = tree.nodes.new("ShaderNodeVertexColor")
    tone.layer_name = "Col"
    # The exporter drops a tone's alpha unless its colour is used as well.
    shader = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    mix = tree.nodes.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs[0].default_value = 1.0
    tree.links.new(shader.inputs["Base Color"].links[0].from_socket, mix.inputs[6])
    tree.links.new(tone.outputs["Color"], mix.inputs[7])
    tree.links.new(mix.outputs[2], shader.inputs["Base Color"])
    tree.links.new(tone.outputs["Alpha"], shader.inputs["Alpha"])
    fading.surface_render_method = "BLENDED"
    sheets = [obj.data]
    angles = flood_angles()
    for k in range(SECTORS):
        a0, a1 = (2 * math.pi * j / SECTORS for j in (k, k + 1))
        bm = bmesh.new()
        flood_ring(bm, [r for r in RINGS if r >= OPAQUE], [a0, *(a for a in angles if a0 + 1e-3 < a < a1 - 1e-3), a1], False)
        mesh = bpy.data.meshes.new(f"horizon-far-{k}")
        bm.to_mesh(mesh)
        bm.free()
        mesh.uv_layers.new(name="UVMap")
        mesh.color_attributes.new("Col", "BYTE_COLOR", "CORNER")
        # The exporter writes only the active one.
        mesh.color_attributes.active_color_index = mesh.color_attributes.render_color_index = 0
        mesh.materials.append(fading)
        bpy.context.scene.collection.objects.link(bpy.data.objects.new(mesh.name, mesh))
        sheets.append(mesh)
    for mesh in sheets:
        uv, colours = mesh.uv_layers["UVMap"].data, mesh.color_attributes["Col"].data
        for loop in mesh.loops:
            co = mesh.vertices[loop.vertex_index].co
            uv[loop.index].uv = (co.x / 170, co.y / 170)
            share = min(1.0, max(0.0, (RINGS[-1] - math.hypot(co.x, co.y)) / (RINGS[-1] - OPAQUE)))
            tone = flood_tone(co)
            colours[loop.index].color = (tone, tone, tone, share * share * (3 - 2 * share) if mesh is not obj.data else 1.0)


def grey_flood(target=None, size=256, seed=6):
    """Still dark water, tiling: broad soft patches and no ripples, which
    would flicker from afar."""
    rng = np.random.default_rng(seed)
    v, u = (np.mgrid[0:size, 0:size] + 0.5) / size * 2 * np.pi
    height = sum(rng.uniform(0.4, 1.0) / np.hypot(a, c) * np.sin(a * u + c * v + rng.uniform(0, 6.3))
                 for a, c in rng.integers(-4, 5, (24, 2)) if (a, c) != (0, 0))
    height /= height.std()
    pixels, normals = np.ones((size, size, 4)), np.ones((size, size, 4))
    pixels[..., :3] = hub.linear_to_srgb(np.array([0.019, 0.023, 0.028]) * (1 + 0.1 * np.clip(height, -2, 2))[..., None])
    normals[..., :3] = (0.5, 0.5, 1.0)
    return pixels, normals


hub.GENERATED["grey-flood"] = grey_flood


# ------------------------------------------------------------- waterlines

STAINS = "waterline"
KINDS = ("tide", "algae", "crust", "drips", "damp", "mud")
# A plinth is lower than a stain: it wears the part between these shares of
# the picture's height, from its top.
LOW = (0.31, 0.7)
if STAINS in hub.LIBRARY_SETS:
    _pieces = hub.LIBRARY_SETS[STAINS]["pieces"]
    for _kind in KINDS:
        _x0, _y0, _x1, _y1 = _pieces[_kind]["rect"]
        _pieces[f"{_kind}-low"] = {**_pieces[_kind], "rect": [_x0, _y0 + (_y1 - _y0) * LOW[0], _x1, _y0 + (_y1 - _y0) * LOW[1]]}


def stains(f, u0, u1, top, t, rng, wide=2.3):
    """A run of low stains along a plinth, `top` its height; neighbours
    overlap by a fifth and lie 4 mm apart."""
    x0, y0, x1, y1 = hub.LIBRARY_SETS[STAINS]["pieces"]["tide-low"]["rect"]
    count = max(1, round((u1 - u0 - 0.2 * wide) / (0.8 * wide)))
    wide = (u1 - u0) / (0.8 * count + 0.2)
    high, out, last = wide * (y1 - y0) / (x1 - x0), [], None
    for k in range(count):
        last = rng.choice([kind for kind in KINDS if kind != last])
        side = rng.choice((-1, 1))  # half of them turned over
        out.append((f"{last}-low", f.at(u0 + wide * (0.5 + 0.8 * k), top - high / 2, t + 0.004 * (k % 2)), f.normal, f.right * side, Z, wide, high))
    return out


def column_stains():
    rng, out = random.Random(2), []
    for k in range(6):
        a = math.pi / 3 * (k + 0.5)
        normal = Vector((math.cos(a), math.sin(a), 0))
        right = Vector((-math.sin(a), math.cos(a), 0))
        wide = 2.5
        high = wide * 335 / 506
        out.append((KINDS[(k * 5 + 1) % 6], normal * (HEX * math.sqrt(3) / 2 + 0.008) + Z * 0.24, normal, right * rng.choice((-1, 1)), Z, wide, high))
    return [(STAINS, out)]


def aisle_stains():
    rng, out = random.Random(3), []
    for f in (Facade((0, -32, 0), -X, Y), Facade((0, 32, 0), X, -Y)):
        for u0, u1 in ((-44, GATE[0] - 0.9), (GATE[1] + 0.9, 44)):
            out += stains(f, u0, u1, 0.45, -0.0085, rng)
    return [(STAINS, out)]


def window_stains():
    f = Facade((44, 0, 0), -Y, -X)
    return [(STAINS, stains(f, -31.9, 31.9, 0.35, -0.012, random.Random(5), 2.0))]


def part(design, size, sets=(), **more):
    return {"design": design, "palette": "minster", "sets": {**SETS, **dict(sets)}, "occlusion_size": size, "after": lay_stone, "drape": None, **more}


PARTS = {
    "column": part(column, 1024, scatter=column_stains),
    "basket": part(basket, 256, glow={"fire": 7.0}, after=lay_round),
    "arches": part(arches, 1024),
    "arches-shadow": part(arches_shadow, 64, after=lay_round),
    "aisles": part(aisles, 2048, after=lay_aisles, scatter=aisle_stains),
    "aisles-shadow": part(aisles_shadow, 64, after=lay_round),
    "window-wall": part(window_wall, 1024, {"glass": PICTURE}, glow={"glass": 2.0}, after=lay_window_wall, scatter=window_stains),
    "west": part(west, 1024, after=lay_west),
    "ruins": part(ruins, 512, after=lay_ruins),
    "horizon": part(horizon, 64, {"glass": "grey-flood"}, after=lay_flood),
}
