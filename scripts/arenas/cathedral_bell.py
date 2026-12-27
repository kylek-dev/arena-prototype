"""The Drowned Cathedral's bell: fallen from the tower, mouth down through
the floor it broke, with the floor's slabs heaved up round it.

A part of `build_arena.py`. Blender axes: x east, y north, z up, metres; the
origin is the middle of the arena. The rules' shape is a hexagon 7.6 m across
its corners (on the x axis) and 6.6 across its flats: the outer slabs stand
in it, their faces within 10 cm of it, to 1.25 m and more all the way round
and to over 2 m at its corners. The bell leans inside them.

The bell is turned from `OUTER`, (up its axis, out from it) from the lip:
bow, waist with its fillets, the band of cast waves, shoulder and crown.
"""

from build_procedural_building import *  # noqa: F401,F403
import build_procedural_building as hub
from mathutils import noise as mnoise

BRONZE, BAND, RUBBLE = hub.COPPER, hub.PLASTER, hub.CLOTH
hub.PALETTES["fallen-bell"] = {**{k: v for k, v in hub.PALETTES["minster"].items() if k != "plaster"},
                               "dressed": (62, 62, 65), "cloth": (50, 48, 45)}

CORNER, FLAT = 3.8, 3.3
LEAN, TOWARD, SUNK = math.radians(14), math.radians(205), 0.8
AWAY = Vector((math.cos(TOWARD), math.sin(TOWARD), 0))
# The bell's own axes in the world: lip at its origin, axis along z.
SEAT = (Matrix.Translation(AWAY * -0.06 + Vector((0, 0, -SUNK))) @ Matrix.Rotation(LEAN, 4, Z.cross(AWAY)))

BAND_LOW, BAND_HIGH, REPEATS = 3.47, 4.23, 6
OUTER = [(0.0, 3.12), (0.07, 3.2), (0.3, 3.19), (0.4, 3.11), (0.44, 3.15), (0.52, 3.14), (0.56, 3.04), (0.85, 2.87), (1.25, 2.68), (1.65, 2.52),
         (1.97, 2.42), (2.0, 2.48), (2.08, 2.51), (2.16, 2.48), (2.19, 2.36), (2.27, 2.33), (2.3, 2.39), (2.37, 2.38), (2.4, 2.29),
         (2.8, 2.17), (3.26, 2.07), (3.29, 2.15), (3.36, 2.18), (3.43, 2.15), (BAND_LOW, 2.045), (BAND_HIGH, 1.93), (4.27, 2.02), (4.34, 2.05), (4.41, 2.01), (4.44, 1.9),
         (4.8, 1.83), (5.1, 1.78), (5.13, 1.86), (5.22, 1.85), (5.25, 1.75), (5.46, 1.67), (5.64, 1.52), (5.76, 1.32), (5.79, 1.35), (5.86, 1.26), (5.89, 1.14), (5.94, 0.6)]
INNER = [(0.02, 2.98), (1.0, 2.5), (2.6, 1.96), (5.0, 1.52), (5.5, 1.0)]
SIDES = 64
ARC = [0.0]
for (s0, r0), (s1, r1) in zip(OUTER, OUTER[1:]):
    ARC.append(ARC[-1] + math.hypot(s1 - s0, r1 - r0))

# Block -> what it is, for `dress`, which lays the pictures.
BELL, STONES = 1, {}


def out_at(s):
    """The bell's radius `s` up its axis."""
    for (s0, r0), (s1, r1) in zip(OUTER, OUTER[1:]):
        if s <= s1:
            return r0 + (r1 - r0) * max(0.0, (s - s0) / (s1 - s0))
    return 0.0


UNSEAT = SEAT.inverted()


def in_bell(p, by=0.0):
    q = UNSEAT @ Vector(p)
    return q.z > -0.1 and math.hypot(q.x, q.y) < out_at(q.z) + by


def bell_reach(angle, z):
    """How far out the bell is at a height, in a direction."""
    r = 4.0
    while r > 0.2 and not in_bell((r * math.cos(angle), r * math.sin(angle), z)):
        r -= 0.02
    return r


def hexagon(p):
    """A point's distance across the flats of the rules' hexagon (`FLAT` on it)."""
    s = math.sqrt(3) / 2
    return max(abs(p[1]), abs(s * p[0] + p[1] / 2), abs(s * p[0] - p[1] / 2))


# ---------------------------------------------------------------- the bell

def beaten(a, s):
    """Dents and the unevenness of an old casting, in metres."""
    at = Vector((2.2 * math.cos(a), 2.2 * math.sin(a), s))
    d = 0.022 * mnoise.noise(at * 0.7) + 0.008 * mnoise.noise(at * 2.1 + Vector((9, 4, 2)))
    for da, ds, wide, deep in ((2.4, 2.9, 0.5, 0.11), (-0.4, 5.0, 0.45, 0.12), (4.0, 1.5, 0.6, 0.09), (5.5, 3.1, 0.3, 0.05)):
        turn = math.atan2(math.sin(a - da), math.cos(a - da)) * 2.2
        d -= deep * math.exp(-(turn ** 2 + (s - ds) ** 2) / wide ** 2)
    return d


def bell_solid():
    """The shell, closed, so that cracks can be cut clean through it."""
    b = Builder(BELL - 1)
    b.count += 1
    bm = b.bm
    ring = lambda s, r, beat: [bm.verts.new(SEAT @ Vector(((r + (beaten(a, s) if beat else 0)) * math.cos(a), (r + (beaten(a, s) if beat else 0)) * math.sin(a), s)))
                               for a in (2 * math.pi * k / SIDES for k in range(SIDES))]
    loops = [ring(s, r, False) for s, r in INNER[::-1]] + [ring(s, r, True) for s, r in OUTER]
    faces, band = [], []
    for k, (p, q) in enumerate(zip(loops, loops[1:])):
        made = [bm.faces.new((p[i], p[(i + 1) % SIDES], q[(i + 1) % SIDES], q[i])) for i in range(SIDES)]
        faces += made
        if k - len(INNER) >= 0 and OUTER[k - len(INNER)][0] == BAND_LOW:
            band = made
    for loop, s in ((loops[0], 5.6), (loops[-1], 5.96)):
        pole = bm.verts.new(SEAT @ Vector((0, 0, s)))
        faces += [bm.faces.new((loop[i], loop[(i + 1) % SIDES], pole)) for i in range(SIDES)]
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    for face in faces:
        face.smooth = True
    b.tag(faces, BRONZE)
    for face in band:
        face.material_index = BAND
    return b


# (direction, [(across, up the axis, half width)]): the long crack to the
# south, forking under the band, and a shorter one to the north.
CRACKS = [
    (math.radians(-72), [(0.10, -0.3, 0.12), (0.02, 0.7, 0.11), (0.14, 1.2, 0.095), (0.03, 1.62, 0.09), (0.12, 1.95, 0.08), (-0.02, 2.4, 0.075),
                         (-0.06, 2.85, 0.065), (0.09, 3.22, 0.06), (0.05, 3.62, 0.05), (0.17, 3.95, 0.04), (0.13, 4.4, 0.032), (0.24, 4.75, 0.02), (0.22, 5.02, 0.004)]),
    (math.radians(118), [(0.0, -0.3, 0.1), (0.07, 0.9, 0.085), (-0.06, 1.5, 0.07), (0.03, 1.85, 0.06), (-0.04, 2.3, 0.045), (0.05, 2.7, 0.03), (0.02, 3.05, 0.004)]),
]


def crack_cutter():
    b = Builder(900)
    rng = random.Random(6)
    for angle, path in CRACKS:
        out = Vector((math.cos(angle), math.sin(angle), 0))
        side = Z.cross(out)
        left, right = [], []
        for u, s, half in path:
            half *= 1.35
            left.append((u - half * rng.uniform(0.75, 1.2), s + rng.uniform(-0.04, 0.04)))
            right.append((u + half * rng.uniform(0.75, 1.2), s + rng.uniform(-0.04, 0.04)))
        outline = [SEAT @ (out * 1.1 + side * u + Z * s) for u, s in right + left[::-1]]
        b.solid(outline, SEAT.to_3x3() @ (out * 2.7), BRONZE, bevel=0)
    return b


def sweep(b, path, half, material, n=8, flat=0.75):
    """A bar bent along a path in the bell's axes, round, shaded smooth."""
    bm = b.bm
    b.count += 1
    rings, faces = [], []
    middle = Vector((0, 0, 0))
    for k, p in enumerate(path):
        d = (path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)]).normalized()
        across = d.cross(Vector((-path[0].y, path[0].x, 0)).normalized()).normalized()
        side = d.cross(across)
        r = half[k] if isinstance(half, (list, tuple)) else half
        rings.append([bm.verts.new(SEAT @ (p + (across * math.cos(a) + side * math.sin(a) * flat) * r)) for a in (2 * math.pi * j / n for j in range(n))])
    for p, q in zip(rings, rings[1:]):
        faces += [bm.faces.new((p[i], p[(i + 1) % n], q[(i + 1) % n], q[i])) for i in range(n)]
    for face in faces:
        face.smooth = True
    faces += [bm.faces.new(rings[0]), bm.faces.new(rings[-1])]
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    b.tag(faces, material)


def crown(b):
    """The loops it hung by, round a post; one is broken off."""
    lathe = [(5.86, 0.4), (6.04, 0.36), (6.1, 0.28), (6.5, 0.24), (6.56, 0.34), (6.7, 0.34), (6.77, 0.22)]
    path = [Vector((0.0001, 0, s)) for s, _ in lathe]
    sweep(b, path, [r for _, r in lathe], BRONZE, n=14, flat=1.0)
    for k in range(6):
        a = math.pi / 3 * k + 0.3
        out = Vector((math.cos(a), math.sin(a), 0))
        # Up from the crown, over and down into the post.
        bend = lambda t: (1 - t) ** 3 * Vector((1.0, 5.84)) + 3 * t * (1 - t) ** 2 * Vector((1.32, 7.0)) + 3 * t * t * (1 - t) * Vector((0.62, 7.28)) + t ** 3 * Vector((0.16, 6.42))
        thick = lambda t: 0.112 + 0.07 * max(0.0, 1 - t / 0.16) + 0.02 * max(0.0, (t - 0.85) / 0.15)
        for t0, t1, n in (((0.0, 0.34, 5), (0.86, 1.0, 3)) if k == 4 else ((0.0, 1.0, 13),)):
            ts = linspace(t0, t1, n)
            sweep(b, [out * bend(t).x + Z * bend(t).y for t in ts], [thick(t) for t in ts], BRONZE)


# --------------------------------------------------------------- the slabs

# Whole slabs in the floor's picture, in shares of it (left, top, right, foot).
PICTURES = [tuple(v / 1400 for v in r) for r in ((148, 602, 508, 1200), (720, 22, 1110, 440), (545, 715, 1035, 1035), (550, 1080, 1030, 1385),
                                                 (368, 20, 685, 268), (364, 298, 686, 560), (10, 208, 328, 568), (1066, 1042, 1262, 1388))]


def slab(b, origin, right, up, thick, outline, rng):
    """A floor slab on edge: an outline (across, up) on its worn face, which
    looks along right x up. Its broken edges are plain stone."""
    face = right.cross(up)
    b.solid([origin + right * u + up * v for u, v in outline], face * -thick, FLOOR, bevel=0.028)
    STONES[b.count] = (origin.copy(), right.copy(), up.copy(), outline, rng.randrange(1 << 20))
    for f in b.bm.faces:
        if f[b.block] == b.count:
            f.normal_update()
            if abs(f.normal.dot(face)) < 0.95:
                f.material_index = DRESSED


def broken_top(foot, left, right, low, high, rng):
    """A slab's outline: its feet `left` and `right` at `foot`, each edge
    running to where it stands a metre up (left, right are (at the foot, out
    a metre)), and a broken upper edge from `low` on its left to `high`."""
    side = lambda e, z: e[0] + e[1] * z
    n = rng.choice((2, 3, 3, 4))
    cuts = sorted(rng.uniform(0.15, 0.85) for _ in range(n - 1))
    at = lambda c, z: (side(left, z) + (side(right, z) - side(left, z)) * c, z)
    top, before = [at(0, low)], 0.0
    for c in cuts:
        if c < before + 0.1:
            continue
        z = low + (high - low) * c + rng.uniform(-0.2, 0.06)
        top.append(at(c, z))
        if rng.random() < 0.45:
            # A step where a piece came away.
            c = min(c + 0.05, 0.93)
            top.append(at(c, z - math.copysign(rng.uniform(0.06, 0.2), low - high)))
        before = c
    top.append(at(1, high))
    return [(side(left, foot), foot), (side(right, foot), foot)] + top[::-1]


# A side of the hexagon a row, going round: each slab's width and the height
# of its top at either end. A corner has a tall one on one hand of it.
RING = [
    [(1.3, 2.3, 1.75), (1.55, 1.38, 1.7), (0.95, 1.5, 1.28)],
    [(1.05, 1.9, 2.28), (1.9, 1.95, 1.27), (0.85, 1.42, 2.1)],
    [(1.75, 1.3, 1.62), (0.9, 1.95, 1.45), (1.15, 1.7, 2.45)],
    [(1.45, 1.75, 1.28), (0.8, 1.45, 1.95), (1.55, 1.62, 1.3)],
    [(1.0, 2.4, 1.95), (1.35, 1.7, 1.27), (1.45, 1.36, 1.85)],
    [(0.9, 2.12, 1.5), (1.8, 1.28, 1.72), (1.1, 1.55, 2.2)],
]


def heaved(b):
    rng = random.Random(1907)
    corner = lambda k: Vector((CORNER * math.cos(math.pi / 3 * k), CORNER * math.sin(math.pi / 3 * k), 0))
    for side, row in enumerate(RING):
        p, q = corner(side), corner(side + 1)
        right = (q - p).normalized()
        # Counter-clockwise, seen from outside: `right` runs to the right.
        flat = right.cross(Z)
        scale, u = (q - p).length / sum(w for w, *_ in row), 0.0
        # The seams between them lean; those at the corners stand upright.
        slants = [0.0, *(rng.choice((-1, 1)) * rng.uniform(0.07, 0.19) for _ in row[1:]), 0.0]
        for (w, low, high), a, c in zip(row, slants, slants[1:]):
            w *= scale
            yaw, lean = math.radians(rng.uniform(-1.4, 1.4)), math.radians(rng.uniform(-2.0, 2.2))
            across = Matrix.Rotation(yaw, 3, "Z") @ right
            up = Matrix.Rotation(lean, 3, across) @ Z
            # It pivots about a point 0.9 m up, so neither end strays far.
            pivot = p + right * (u + w / 2) + flat * rng.uniform(-0.025, 0.006) + Z * 0.9
            ring = broken_top(-0.5, (-w / 2 - 0.003 - 0.6 * a, a), (w / 2 + 0.003 - 0.6 * c, c), low, high, rng)
            slab(b, pivot - up * 0.9, across, up, rng.choice((0.2, 0.28, 0.36, 0.46)), ring, rng)
            u += w
    # Behind them others lean on the bell.
    count = 11
    for k in range(count):
        a = 2 * math.pi * (k + rng.uniform(-0.2, 0.2)) / count + 0.2
        out = Vector((math.cos(a), math.sin(a), 0))
        w, tall, thick = rng.uniform(0.95, 1.45), rng.uniform(1.7, 2.35), rng.uniform(0.2, 0.32)
        yaw, roll = math.radians(rng.uniform(-12, 12)), math.radians(rng.choice((-1, 1)) * rng.uniform(6, 27))
        level = Matrix.Rotation(yaw, 3, "Z") @ Z.cross(out)
        foot = out * 2.72 + Z * 0.35
        lean = 0.0
        while lean < 0.95:
            up = Matrix.Rotation(-lean, 3, level) @ Z
            if in_bell(foot + up * tall - level.cross(up) * thick, 0.03) or in_bell(foot + up * tall * 0.6 - level.cross(up) * thick, 0.03):
                break
            lean += 0.02
        face = level.cross(up)
        spin = Matrix.Rotation(roll, 3, face)
        low = tall + rng.uniform(-0.3, 0.1)
        slab(b, foot, spin @ level, spin @ up, thick, broken_top(-0.3, (-w / 2, rng.uniform(-0.1, 0.1)), (w / 2, rng.uniform(-0.1, 0.1)), low, low + rng.uniform(-0.5, 0.5), rng), rng)


def mound(a, r):
    """The rubble's height between the slabs and the bell."""
    x, y = r * math.cos(a), r * math.sin(a)
    return 1.32 - 0.2 * max(0.0, r - 1.6) + 0.12 * mnoise.noise(Vector((x * 1.3, y * 1.3, 3))) + 0.05 * mnoise.noise(Vector((x * 3.7, y * 3.7, 8)))


def rubble(b):
    n, bm = 48, b.bm
    b.count += 1
    rows = []
    for t in linspace(0, 1, 6):
        row = []
        for k in range(n):
            a = 2 * math.pi * k / n
            most = 3.1 / hexagon((math.cos(a), math.sin(a)))
            r = 1.5 + (most - 1.5) * t
            row.append(bm.verts.new((r * math.cos(a), r * math.sin(a), mound(a, r))))
        rows.append(row)
    faces = [bm.faces.new((p[k], q[k], q[(k + 1) % n], p[(k + 1) % n])) for p, q in zip(rows, rows[1:]) for k in range(n)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
        face.smooth = True
    b.tag(faces, RUBBLE)
    rng = random.Random(44)
    for k in range(26):
        a = 2 * math.pi * (k + rng.uniform(-0.4, 0.4)) / 26
        size = rng.choice((0.2, 0.28, 0.36, 0.5)) * rng.uniform(0.85, 1.2)
        inner, outer = bell_reach(a, 1.4), 3.05 / hexagon((math.cos(a), math.sin(a)))
        r = inner + (outer - inner) * rng.uniform(0.25, 0.8)
        spin = Matrix.Rotation(rng.uniform(0, 6.3), 3, "Z") @ Matrix.Rotation(rng.uniform(-0.5, 0.5), 3, "X") @ Matrix.Rotation(rng.uniform(-0.5, 0.5), 3, "Y")
        at = Vector((r * math.cos(a), r * math.sin(a), mound(a, r) + size * 0.12))
        x, y, z = size / 2, size * rng.uniform(0.3, 0.5), size * rng.uniform(0.2, 0.36)
        # A broken lump: five sides, none square to another.
        ring = [Vector((x * math.cos(t) * rng.uniform(0.75, 1.1), y * 1.4 * math.sin(t) * rng.uniform(0.75, 1.1), -z)) for t in (2 * math.pi * j / 5 for j in range(5))]
        b.solid([at + spin @ p for p in ring], spin @ Vector((rng.uniform(-0.04, 0.04), rng.uniform(-0.04, 0.04), 2 * z)), DRESSED, bevel=0.03 * min(1, size / 0.35))


def bell():
    STONES.clear()
    b = Builder(1000)
    heaved(b)
    # Corners at the heights where the wet stone dries, for `damp`.
    outer = 1000 + sum(len(r) for r in RING)
    for z in (0.08, 0.55):
        faces = [f for f in b.bm.faces if f[b.block] <= outer]
        geometry = list(dict.fromkeys([*faces, *(e for f in faces for e in f.edges), *(v for f in faces for v in f.verts)]))
        bmesh.ops.bisect_plane(b.bm, geom=geometry, plane_co=(0, 0, z), plane_no=(0, 0, 1), dist=1e-4)
    rubble(b)
    # Inside, so that no daylight shows through both cracks at once.
    b.solid([SEAT @ Vector((0.85 * math.cos(a), 0.85 * math.sin(a), 0.4)) for a in (math.pi / 4 * k for k in range(8))],
            SEAT.to_3x3() @ Vector((0, 0, 4.6)), BRONZE, bevel=0)
    crown(b)
    return b, [(bell_solid(), crack_cutter())], 0.0


# -------------------------------------------------------- pictures and tone

def damp(p):
    """Black and wet at the water, dry from half a metre up; and darker in
    the hollow between the slabs and the bell. What stands inside the bell
    is black, so the cracks look into the dark."""
    own = SEAT.inverted() @ Vector(p)
    if math.hypot(own.x, own.y) < 0.9 and own.z < 5.1:
        return 0.01
    ragged = 0.12 * mnoise.noise(Vector((p[0] * 1.7, p[1] * 1.7, 5)))
    t = max(0.0, min(1.0, (p[2] + ragged - 0.02) / 0.5))
    light = 0.4 + 0.6 * t * t * (3 - 2 * t)
    if hexagon(p) < 3.0 and p[2] < 2.2:
        light *= 0.68 + 0.32 * max(0.0, min(1.0, (p[2] - 1.0) / 1.2))
    return light


def turns(s):
    """Whole repeats of the bronze round the bell, changing at mouldings."""
    return 6 if s < 0.42 else 5 if s < 2.08 else 4 if s < 5.2 else 3


def dress(obj, rows):
    """The bronze unrolled round the bell, the band a whole number of times,
    and one whole slab of the floor's picture on every heaved slab."""
    mesh, blocks = obj.data, obj.data.attributes["block"].data
    uv, colours = mesh.uv_layers["UVMap"], mesh.color_attributes["Col"]
    fits = {}
    for block, (_, _, _, outline, seed) in STONES.items():
        rng = random.Random(seed)
        us, vs = [u for u, _ in outline], [max(v, -0.12) for _, v in outline]
        w, h = max(us) - min(us), max(vs) - min(vs)
        best = []
        for x0, y0, x1, y1 in PICTURES:
            for turned in (False, True):
                a, c = (y1 - y0, x1 - x0) if turned else (x1 - x0, y1 - y0)
                # Metres the whole picture spans: 5 as laid.
                best.append((max(w / a, h / c, 3.6), rng.random(), (x0, y0, x1, y1), turned))
        best.sort()
        metres, _, rect, turned = rng.choice(best[:5])
        fits[block] = (min(us), min(vs), metres, rect, turned, rng.random() < 0.5, rng.uniform(0.82, 1.08))
    for poly in mesh.polygons:
        block, m = blocks[poly.index].value, poly.material_index
        if block in STONES and m == FLOOR:
            origin, right, up, *_ = STONES[block]
            u0, v0, metres, (x0, y0, x1, y1), turned, flipped, shade = fits[block]
            for li in poly.loop_indices:
                d = mesh.vertices[mesh.loops[li].vertex_index].co - origin
                u, v = (d.dot(right) - u0) / metres, (d.dot(up) - v0) / metres
                if turned:
                    u, v = v, u
                uv.data[li].uv = (x1 - u if flipped else x0 + u, 1 - y1 + v)
                c = colours.data[li].color
                colours.data[li].color = (c[0] * shade, c[1] * shade, c[2] * shade, 1)
        elif block == BELL and m in (BRONZE, BAND):
            centre = UNSEAT @ poly.center
            times = REPEATS if m == BAND else turns(centre.z)
            middle = math.atan2(centre.y, centre.x)
            for li in poly.loop_indices:
                q = UNSEAT @ mesh.vertices[mesh.loops[li].vertex_index].co
                if math.hypot(q.x, q.y) < 0.05:
                    angle = middle
                else:
                    angle = math.atan2(q.y, q.x)
                    angle += 2 * math.pi * round((middle - angle) / (2 * math.pi))
                if m == BAND:
                    v = 0.004 + 0.992 * (q.z - BAND_LOW) / (BAND_HIGH - BAND_LOW)
                else:
                    # Up the profile, the flat of the crown too.
                    v = (min(q.z, 5.5) + max(0.0, 1.67 - math.hypot(q.x, q.y)) * (q.z > 5.45)) / rows[BRONZE][3][1]
                uv.data[li].uv = (angle / (2 * math.pi) * times, v)
    # Smooth over the turned curves, sharp at the mouldings' edges.
    mesh.set_sharp_from_angle(angle=math.radians(38))


def overlay():
    """Stains where the water stands against the slabs, weed caught there
    and on the rubble: (sheet, pieces) for the hub's `decal_layer`."""
    rng = random.Random(12)
    stains, weed = [], []
    names = list(hub.LIBRARY_SETS["weed"]["pieces"])
    for block in sorted(STONES)[:sum(len(r) for r in RING)]:
        origin, right, up, outline, _ = STONES[block]
        face = right.cross(up)
        w = outline[1][0] - outline[0][0]
        origin = origin + right * (outline[1][0] + outline[0][0]) / 2
        wide = w * 1.12
        high = wide * 335 / 506
        name = rng.choice(("tide", "algae", "algae", "crust", "drips", "damp", "mud"))
        stains.append((name, origin + up * (rng.uniform(0.1, 0.2) - 0.1 * high) + face * 0.012, face, right, up, wide, high))
        for layer in range(rng.choice((0, 1, 1, 2))):
            piece = rng.choice([n for n in names if not n.startswith("leaf")])
            x0, y0, x1, y1 = hub.LIBRARY_SETS["weed"]["pieces"][piece]["rect"]
            width = hub.LIBRARY_SETS["weed"]["pieces"][piece]["width"] * rng.uniform(1.0, 1.4)
            spin = Matrix.Rotation(rng.uniform(0, 6.3), 3, face)
            half = max(0.0, w / 2 - 0.25)
            weed.append((piece, origin + right * rng.uniform(-half, half) + up * rng.uniform(0.02, 0.16) + face * (0.02 + 0.008 * layer), face, spin @ right, spin @ up,
                         width, width * (y1 - y0) / (x1 - x0)))
    return [("waterline", stains), ("weed", weed)]


PARTS = {
    "bell": {
        "design": bell,
        "palette": "fallen-bell",
        "sets": {"dressed": "plain-stone", "copper": "bell-bronze", "plaster": "bell-band", "floor": "drowned-floor", "cloth": "yard-ground"},
        "soot": damp,
        "after": dress,
        "occlusion_size": 1024,
        "scatter": overlay,
        "drape": None,
    },
}
