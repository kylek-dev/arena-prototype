"""The Drowned Cathedral's bell: fallen from the tower, mouth down through
the floor it broke, with the floor's slabs heaved up round it.

A part of `build_arena.py`. Blender axes: x east, y north, z up, metres; the
origin is the middle of the arena. The rules' shape is a hexagon 7.6 m across
its corners (on the x axis) and 6.6 across its flats, and stops sight at any
height: so pieces of the floor stand heaved in it like ice, leaning out and
in, to over a fighter's eyes all the way round, with a column's drums and an
arch's stones among them. The bell leans inside them.

The bell is turned from `OUTER`, (up its axis, out from it) from the lip:
bow, waist with its fillets, the band of cast waves, shoulder and crown.
"""

from build_procedural_building import *  # noqa: F401,F403
import build_procedural_building as hub
from cathedral_floor import PAINTED, PICTURE
from mathutils import noise as mnoise

BRONZE, BAND, RUBBLE, STONE = hub.COPPER, hub.PLASTER, hub.CLOTH, hub.FLOOR
hub.PALETTES["fallen-bell"] = {**{k: v for k, v in hub.PALETTES["minster"].items() if k != "plaster"},
                               # The floor's silt, so that both load the same picture.
                               "cloth": (50, 48, 45)}
# How much darker than the floor the wet slabs are.
WET = 0.7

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
# The outer slabs, in order, for `overlay`; the blocks that are worn flags.
OUTERS, FLAGS = [], set()
# The insides of the largest painted slabs.
INSIDE = [(l + 28, t + 28, r - 28, d - 28) for l, t, r, d in PAINTED if (r - l) * (d - t) > 300_000]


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

def clip(outline, a, b, c):
    """The part of an outline where a * u + b * v <= c."""
    kept = []
    for p, q in zip(outline, outline[1:] + outline[:1]):
        dp, dq = a * p[0] + b * p[1] - c, a * q[0] + b * q[1] - c
        if dp <= 0:
            kept.append(p)
        if dp * dq < 0:
            t = dp / (dp - dq)
            kept.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    # No edges too short to bevel.
    return [p for k, p in enumerate(kept) if math.dist(p, kept[k - 1]) > 0.03]


def broken(w, h, rng):
    """A piece of floor `w` wide, standing `h` over its frame's middle and
    sunk under the water: rough sides, and a top broken off nearly flat."""
    n = max(2, round(w / 0.6))
    top, z = [], h + rng.uniform(-0.05, 0.05)
    for k in range(n + 1):
        u = -w / 2 + w * (k + (rng.uniform(-0.25, 0.25) if 0 < k < n else 0)) / n
        top.append((u, z + rng.uniform(-0.03, 0.03)))
        if 0 < k < n and rng.random() < 0.45:
            # A step, where a corner of the stone came away.
            z = h + rng.uniform(-0.12, 0.08)
            top.append((u + 0.05, z))
    sides = [(e * w / 2 + rng.uniform(-0.09, 0.05) * e, h * rng.uniform(0.35, 0.65)) for e in (1, -1)]
    return [(-w / 2, -0.75), (w / 2, -0.75), sides[0], *top[::-1], sides[1]]


def floe(b, middle, flat, piece, rng, own=None):
    """A piece of the floor as it was laid, heaved up on edge: flags with
    open joints on a bed of mortar on a rougher course. `piece` is (width,
    height, lean, roll, yaw, thickness), in degrees: it leans in toward the
    bell, out if less than nothing. With `own` it stands in that side of the
    hexagon, moved so that its face just touches it below two metres."""
    w, h, lean, roll, yaw, thick = piece
    turn = lambda degrees, axis: Matrix.Rotation(math.radians(degrees), 3, axis)
    level = turn(yaw, "Z") @ Z.cross(flat)
    # It leans no further than the bronze lets it.
    while own is not None and lean > 3:
        up = turn(-lean, level) @ Z
        if not any(in_bell(middle + level * u * w + up * v * h - level.cross(up) * thick * 0.6) for u in (-0.4, -0.2, 0, 0.2, 0.4) for v in (0.4, 0.6, 0.8, 1)):
            break
        lean -= 1
    up = turn(-lean, level) @ Z
    face = level.cross(up)
    right, up = turn(roll, face) @ level, turn(roll, face) @ up
    outline = broken(w, h, rng)
    if own is not None:
        # In front of this it would stand in a fighter's way.
        for k in range(6):
            if k != own:
                a = math.pi / 3 * k + math.pi / 6
                n = Vector((math.cos(a), math.sin(a), 0))
                outline = clip(outline, n.dot(right), n.dot(up), FLAT + 0.05 - n.dot(middle))
        body = clip(clip(outline, -right.z, -up.z, middle.z), right.z, up.z, 2.0 - middle.z)
        middle = middle + flat * (FLAT + 0.07 - max((middle + right * u + up * v).dot(flat) for u, v in body))
    lay = lambda shape, deep, t, material, bevel: b.solid([middle - face * deep + right * u + up * v for u, v in shape], face * -t, material, bevel=bevel)
    course = 0.42 * thick
    # The joints of its flags, nowhere near its ends.
    lines = [rng.uniform(-0.2, 0.2) * w] if w > 1.3 else []
    across = [rng.uniform(0.85, 1.35)] if h > 1.5 else []
    flags = [outline]
    for u in lines:
        flags = [clip(f, e, 0, e * u - 0.011) for f in flags for e in (1, -1)]
    for k, v in enumerate(across):
        # Broken bond: the joint steps from one flag to the next.
        flags = [clip(f, 0, e, e * (v + 0.3 * (m % 2)) - 0.011) for m, f in enumerate(flags) for e in (1, -1)]
    for f in flags:
        if len(f) > 2:
            lay(f, rng.uniform(0.0, 0.009), course, STONE, 0.018)
            FLAGS.add(b.count)
            STONES[b.count] = (middle.copy(), right.copy(), up.copy(), rng.randrange(1 << 20))
    inset = lambda by: [(u * (1 - 2 * by / w), v - by * (v > 0)) for u, v in outline]
    lay(inset(0.035), course - 0.02, 0.09, RUBBLE, 0)
    lay(inset(rng.uniform(0.0, 0.022)), course + 0.045, thick - course - 0.045, STONE, 0)
    STONES[b.count] = (middle.copy(), right.copy(), up.copy(), rng.randrange(1 << 20))
    return middle, level, turn(-lean, level) @ Z, w


# The heaved floor, a side of the hexagon a row: (along the side from its
# middle, (width, height, lean, roll, yaw, thickness)). Few and large, no two
# alike in width or lean. All stop sight to over a fighter's eyes.
FLOES = [
    [(-0.75, (2.6, 2.5, 13, 9, 3, 0.38)), (1.1, (1.5, 2.6, -7, -13, -5, 0.32)), (1.65, (0.9, 2.15, -3, 4, 3, 0.4))],
    [(0.45, (2.8, 2.45, -8, -8, 2, 0.4)), (-1.3, (1.4, 2.75, 15, 14, -4, 0.3)), (-1.65, (0.8, 2.2, -4, -5, 0, 0.36))],
    [(-1.05, (1.8, 2.4, 9, -12, 4, 0.33)), (1.2, (1.8, 2.5, -13, 11, -3, 0.38))],
    [(0.1, (2.6, 2.4, 17, -10, -3, 0.4)), (1.6, (1.0, 2.2, -6, 5, 4, 0.36)), (-1.6, (1.0, 2.45, -5, -8, -4, 0.3))],
    [(-0.85, (2.2, 2.55, -12, 11, 3, 0.36)), (0.85, (2.0, 2.4, 13, -14, -3, 0.34)), (1.6, (0.9, 2.2, -4, 5, 0, 0.4))],
    [(-1.3, (1.4, 2.7, 13, -11, 4, 0.32)), (1.0, (2.4, 2.4, -7, 9, -2, 0.4))],
]
# Lower pieces, fallen against those: the same, but nothing hides behind them.
FALLEN = [(0, 0.35, (1.5, 1.15, 24, -19, 5, 0.3)), (1, -0.55, (1.2, 0.95, 27, 16, -6, 0.27)), (3, -0.75, (1.7, 1.3, 25, 15, 6, 0.32)), (4, 0.5, (1.4, 1.0, 28, -12, -4, 0.28))]
# (side, along it, what stands there).
OTHERS = [(2, 0.05, "drums"), (5, -0.4, "stones")]


def drums(b, foot, right, flat, rng):
    """Two drums of a broken column on end, the upper one slipped."""
    for low, high, lean in ((-0.5, 1.08, 2.0), (0.98, 2.3, 6.0)):
        up = Matrix.Rotation(math.radians(lean), 3, right) @ Matrix.Rotation(math.radians(rng.uniform(-lean, lean)), 3, flat) @ Z
        across = up.cross(-flat).normalized()
        out = across.cross(up)
        middle = foot - flat * 0.52 + Z * low
        turn = math.radians(9)
        b.solid([middle + (across * math.cos(a) + out * math.sin(a)) * 0.5 for a in (turn + 2 * math.pi * k / 16 for k in range(16))], up * (high - low), STONE, bevel=0.035)


def arch_stones(b, foot, right, flat, rng):
    """Two wedges of a fallen arch on end, a moulding on their faces."""
    for low, high, roll in ((-0.5, 1.12, 3.0), (1.02, 2.3, -9.0)):
        spin = Matrix.Rotation(math.radians(roll), 3, flat)
        for inset, proud, deep in ((0.0, 0.0, 0.5), (0.13, 0.04, 0.2)):
            shape = [(-0.36 + inset, low + inset), (0.36 - inset, low + inset), (0.47 - inset, high - inset), (-0.47 + inset, high - inset)]
            b.solid([foot + flat * proud + Z * low + spin @ (right * u + Z * (v - low)) for u, v in shape], flat * -deep, STONE, bevel=0.03)


def block(b, at, size, rng):
    """A lump of broken stone, kept inside the hexagon."""
    turn = lambda most, axis: Matrix.Rotation(rng.uniform(-most, most), 3, axis)
    spin = turn(3.1, "Z") @ turn(0.5, "X") @ turn(0.5, "Y")
    x, y, z = size / 2, size * rng.uniform(0.32, 0.46), size * rng.uniform(0.24, 0.4)
    # Five sides, none square to another.
    ring = [spin @ Vector((x * math.cos(t) * rng.uniform(0.75, 1.1), y * 1.3 * math.sin(t) * rng.uniform(0.75, 1.1), -z)) for t in (2 * math.pi * j / 5 for j in range(5))]
    tall = spin @ Vector((rng.uniform(-0.04, 0.04), rng.uniform(-0.04, 0.04), 2 * z))
    ends = [at + p + up for p in ring for up in (Vector((0, 0, 0)), tall)]
    over = max(hexagon(p) for p in ends) - (FLAT + 0.06)
    if over > 0:
        at = at - Vector((at.x, at.y, 0)).normalized() * over * 1.16
    b.solid([at + p for p in ring], tall, STONE, bevel=0.03 * min(1, size / 0.35))


def heaved(b):
    rng = random.Random(1907)
    corner = lambda k: Vector((CORNER * math.cos(math.pi / 3 * k), CORNER * math.sin(math.pi / 3 * k), 0))
    for side, row in enumerate(FLOES):
        p, q = corner(side), corner(side + 1)
        right = (q - p).normalized()
        # Counter-clockwise, seen from outside: `right` runs to the right.
        flat = right.cross(Z)
        for u, piece in row:
            OUTERS.append(floe(b, (p + q) / 2 + right * u, flat, piece, rng, own=side))
        for at, u, piece in FALLEN:
            if at == side:
                floe(b, (p + q) / 2 + right * u, flat, piece, rng, own=side)
        for at, u, what in OTHERS:
            if at == side:
                {"drums": drums, "stones": arch_stones}[what](b, (p + q) / 2 + right * u, right, flat, rng)
    # Behind them others lean on the bell.
    count = 8
    for k in range(count):
        a = 2 * math.pi * (k + rng.uniform(-0.2, 0.2)) / count + 0.5
        out = Vector((math.cos(a), math.sin(a), 0))
        w, tall, thick = rng.uniform(1.1, 1.9), rng.uniform(1.8, 2.25), rng.uniform(0.26, 0.36)
        foot, lean = out * 2.68 + Z * 0.35, 0.0
        while lean < 50:
            up = Matrix.Rotation(-math.radians(lean), 3, Z.cross(out)) @ Z
            back = foot - Z.cross(out).cross(up) * thick
            if in_bell(back + up * tall, 0.03) or in_bell(back + up * tall * 0.6, 0.03):
                break
            lean += 1
        floe(b, foot, out, (w, tall, lean, rng.choice((-1, 1)) * rng.uniform(8, 24), rng.uniform(-10, 10), thick), rng)
    # Lumps at their feet, and jammed between them.
    for k in range(18):
        a = 2 * math.pi * (k + rng.uniform(-0.35, 0.35)) / 18
        size = rng.choice((0.45, 0.6, 0.75, 0.95)) * rng.uniform(0.9, 1.1)
        r = (FLAT - 0.12) / hexagon((math.cos(a), math.sin(a)))
        block(b, Vector((r * math.cos(a), r * math.sin(a), rng.uniform(-0.05, 0.22))), size, rng)


def mound(a, r):
    """The rubble's height between the slabs and the bell."""
    x, y = r * math.cos(a), r * math.sin(a)
    top = 1.35 + 0.12 * mnoise.noise(Vector((x * 1.3, y * 1.3, 3))) + 0.05 * mnoise.noise(Vector((x * 3.7, y * 3.7, 8)))
    # It falls away before the slabs, which lean in over it.
    return top - 2.2 * max(0.0, hexagon((x, y)) - 2.5)


def rubble(b):
    n, bm = 48, b.bm
    b.count += 1
    rows = []
    for t in linspace(0, 1, 6):
        row = []
        for k in range(n):
            a = 2 * math.pi * k / n
            most = 2.9 / hexagon((math.cos(a), math.sin(a)))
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
    for k in range(8):
        a = 2 * math.pi * (k + rng.uniform(-0.4, 0.4)) / 8
        size = rng.choice((0.3, 0.42, 0.6)) * rng.uniform(0.85, 1.2)
        inner, outer = bell_reach(a, 1.8), 2.6 / hexagon((math.cos(a), math.sin(a)))
        r = inner + (outer - inner) * rng.uniform(0.25, 0.8)
        block(b, Vector((r * math.cos(a), r * math.sin(a), mound(a, r) + size * 0.12)), size, rng)


def bell():
    STONES.clear()
    OUTERS.clear()
    FLAGS.clear()
    b = Builder(1000)
    heaved(b)
    # Nothing of them is seen under the floor. Corners at the heights where
    # the wet stone dries, for `damp`.
    faces = list(b.bm.faces)
    for z in (-0.25, 0.09, 0.93):
        if z > 0:
            faces = [f for f in b.bm.faces if f[b.block] in STONES and abs(f.normal.z) < 0.6]
        geometry = list(dict.fromkeys([*faces, *(e for f in faces for e in f.edges), *(v for f in faces for v in f.verts)]))
        bmesh.ops.bisect_plane(b.bm, geom=geometry, plane_co=(0, 0, z), plane_no=(0, 0, 1), dist=1e-4, clear_inner=z < 0)
    rubble(b)
    # Inside, so that no daylight shows through both cracks at once.
    b.solid([SEAT @ Vector((0.85 * math.cos(a), 0.85 * math.sin(a), 0.4)) for a in (math.pi / 4 * k for k in range(8))],
            SEAT.to_3x3() @ Vector((0, 0, 4.6)), BRONZE, bevel=0)
    crown(b)
    return b, [(bell_solid(), crack_cutter())], 0.0


# -------------------------------------------------------- pictures and tone

def damp(p):
    """Black and wet at the water, dry from a metre up; and darker in
    the hollow between the slabs and the bell. What stands inside the bell
    is black, so the cracks look into the dark."""
    own = SEAT.inverted() @ Vector(p)
    if math.hypot(own.x, own.y) < 0.9 and own.z < 5.1:
        return 0.01
    ragged = 0.12 * mnoise.noise(Vector((p[0] * 1.7, p[1] * 1.7, 5)))
    t = max(0.0, min(1.0, (p[2] + ragged - 0.05) / 0.95))
    light = 0.3 + 0.7 * t * t * (3 - 2 * t)
    if hexagon(p) < 3.0 and p[2] < 2.2:
        light *= 0.68 + 0.32 * max(0.0, min(1.0, (p[2] - 1.0) / 1.2))
    return light


def turns(s):
    """Whole repeats of the bronze round the bell, changing at mouldings."""
    return 6 if s < 0.42 else 5 if s < 2.08 else 4 if s < 5.2 else 3


def dress(obj, rows):
    """The bronze unrolled round the bell, the band a whole number of times;
    a whole painted slab of the floor's picture on each flag, and the inside
    of one, clear of its joints, on every other face of stone."""
    mesh, blocks = obj.data, obj.data.attributes["block"].data
    uv, colours = mesh.uv_layers["UVMap"], mesh.color_attributes["Col"]
    # The faces of a block that look one way lie together in the picture:
    # (block, the axis they look along) -> how far they reach.
    axes, lies, spans = {}, {}, {}
    for poly in mesh.polygons:
        block = blocks[poly.index].value
        if poly.material_index != STONE:
            continue
        if block not in axes:
            _, right, up, _ = STONES.get(block, (None, Vector((1, 0, 0)), Vector((0, 0, 1)), 0))
            axes[block] = (right, up, right.cross(up))
        look = [abs(poly.normal.dot(a)) for a in axes[block]]
        way = look.index(max(look))
        # A flag's worn face alone, not its chamfers nor its back.
        worn = block in FLAGS and poly.normal.dot(axes[block][2]) > 0.95
        key = lies[poly.index] = (block, "worn" if worn else way)
        across, along = [a for k, a in enumerate(axes[block]) if k != (2 if worn else way)]
        span = spans.setdefault(key, [across, along, 1e9, -1e9, 1e9, -1e9])
        for v in poly.vertices:
            a, c = mesh.vertices[v].co.dot(across), mesh.vertices[v].co.dot(along)
            span[2:] = min(span[2], a), max(span[3], a), min(span[4], c), max(span[5], c)
    metre, fits = PICTURE / rows[STONE][3][0], {}
    for (block, way), (_, _, a0, a1, c0, c1) in spans.items():
        rng = random.Random(block * 7919 + (5 if way == "worn" else way))
        w, h = max(a1 - a0, 0.01) * metre, max(c1 - c0, 0.01) * metre
        if way == "worn":
            # Those nearest its own shape and size.
            found = []
            for l, t, r, d in PAINTED:
                for turned in (False, True):
                    su, sv = (w / (d - t), h / (r - l)) if turned else (w / (r - l), h / (d - t))
                    found.append((abs(math.log(su / sv)) + 0.6 * abs(math.log(su * sv) / 2), (l + 5, t + 5, r - 5, d - 5), turned))
            found.sort(key=lambda f: f[0])
            _, rect, turned = rng.choice([f for f in found if f[0] < found[0][0] + 0.2][:4])
        else:
            l, t, r, d = rng.choice(INSIDE)
            turned = (w > h) != (r - l > d - t)
            pw, ph = (h, w) if turned else (w, h)
            less = min(1.0, (r - l) / pw, (d - t) / ph)
            pw, ph = pw * less, ph * less
            l, t = l + rng.random() * (r - l - pw), t + rng.random() * (d - t - ph)
            rect = (l, t, l + pw, t + ph)
        fits[block, way] = rect, turned, rng.random() < 0.5, rng.random() < 0.5
    for poly in mesh.polygons:
        block, m = blocks[poly.index].value, poly.material_index
        if m == STONE:
            across, along, a0, a1, c0, c1 = spans[lies[poly.index]]
            (l, t, r, d), turned, flip_u, flip_v = fits[lies[poly.index]]
            shade = WET * random.Random(block).uniform(0.82, 1.1)
            for li in poly.loop_indices:
                co = mesh.vertices[mesh.loops[li].vertex_index].co
                u, v = (co.dot(across) - a0) / max(a1 - a0, 0.01), (co.dot(along) - c0) / max(c1 - c0, 0.01)
                if turned:
                    u, v = v, u
                u, v = 1 - u if flip_u else u, 1 - v if flip_v else v
                uv.data[li].uv = ((l + (r - l) * u) / PICTURE, 1 - (d - (d - t) * v) / PICTURE)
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
    for origin, right, up, w in OUTERS:
        face = right.cross(up)
        wide = w * 0.86
        high = wide * 335 / 506
        name = rng.choice(("tide", "algae", "algae", "crust", "drips", "damp", "mud"))
        stains.append((name, origin + up * (rng.uniform(0.1, 0.2) - 0.1 * high) + face * 0.012, face, right, up, wide, high))
        for layer in range(rng.choice((0, 1, 1, 2))):
            piece = rng.choice([n for n in names if not n.startswith("leaf")])
            x0, y0, x1, y1 = hub.LIBRARY_SETS["weed"]["pieces"][piece]["rect"]
            width = hub.LIBRARY_SETS["weed"]["pieces"][piece]["width"] * rng.uniform(1.0, 1.4)
            spin = Matrix.Rotation(rng.uniform(0, 6.3), 3, face)
            half = max(0.0, w / 2 - 0.4)
            weed.append((piece, origin + right * rng.uniform(-half, half) + up * rng.uniform(0.02, 0.16) + face * (0.02 + 0.008 * layer), face, spin @ right, spin @ up,
                         width, width * (y1 - y0) / (x1 - x0)))
    return [("waterline", stains), ("weed", weed)]


PARTS = {
    "bell": {
        "design": bell,
        "palette": "fallen-bell",
        "sets": {"floor": "drowned-floor", "copper": "bell-bronze", "plaster": "bell-band", "cloth": "yard-ground"},
        "soot": damp,
        "after": dress,
        "occlusion_size": 1024,
        "scatter": overlay,
        "drape": None,
    },
}
