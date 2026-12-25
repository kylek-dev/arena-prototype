"""The close round the Black Minster (ADR 0195), part of
`build_procedural_building.py` as `minster_designs.py` is, and run after it:
the ground (every flagstone its own stone, the rose inlay in a paler stone), the crag
the close stands on with the channel that feeds its waterfall, the fountain,
and the dressing (lamps, tombs, the smith's bench, a cart, crates, barrels).

`planning/HUB-PLAN.md` holds the plan. Game metres (x east, z south) turn to
Blender's by y = -z.
"""

# The rose inlay and the fountain in its middle.
ROSE = (0.0, -2.0)
ROSE_R = 6.0
# The fountain's stone, as `arena_sim::hub` knows it (its rim is a ring a
# body can stand on): checked by tests/unit/test_hub_fountain.py.
BASIN_OUT, BASIN_IN, BASIN_TOP, BASIN_FLOOR = 3.0, 2.5, 0.55, 0.08
HEART_R, HEART_TOP = 0.75, 1.3


def upward(b, points, material):
    """One face looking up through `points` (Vectors, either way round)."""
    b.count += 1
    face = b.bm.faces.new([b.bm.verts.new(p) for p in points])
    face.normal_update()
    if face.normal.z < 0:
        face.normal_flip()
    b.tag([face], material)
    return face


def slab(b, corners, top, material, edge=0.02):
    """A flagstone: its worn top and the chamfer round it. `corners` go
    round it (x, y), the top drawn in from them by the chamfer."""
    n = len(corners)
    c = Vector((sum(p[0] for p in corners) / n, sum(p[1] for p in corners) / n))
    outer = [Vector(p) for p in corners]
    inner = []
    for i, p in enumerate(outer):
        a, d = outer[i - 1], outer[(i + 1) % n]
        e, f = (p - a).normalized(), (d - p).normalized()
        inner.append(p + (f - e) * (edge / max(0.35, abs(e.x * f.y - e.y * f.x))))
    if (inner[0] - c).length > (outer[0] - c).length:
        inner = [p + (p - q) for p, q in zip(outer, inner)]
    b.count += 1
    low = [b.bm.verts.new((p.x, p.y, top - 0.05)) for p in outer]
    high = [b.bm.verts.new((p.x, p.y, top)) for p in inner]
    faces = [b.bm.faces.new(high)] + [b.bm.faces.new((low[i], low[(i + 1) % n], high[(i + 1) % n], high[i])) for i in range(n)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
    b.tag(faces, material)


def paving(b, rng, x0, z0, x1, z1, course, lengths, mats, skip=None, along="x"):
    """Flagstones in courses over a rectangle (game x, z), broken joints,
    each a hair higher or lower than its neighbours."""
    v0, v1, u0, u1 = (z0, z1, x0, x1) if along == "x" else (x0, x1, z0, z1)
    n = max(1, round((v1 - v0) / course))
    gap = 0.009
    for k in range(n):
        a, c = v0 + (v1 - v0) * k / n, v0 + (v1 - v0) * (k + 1) / n
        u = u0
        first = True
        while u < u1 - 0.01:
            length = rng.uniform(*lengths) * (rng.uniform(0.4, 1.0) if first else 1.0)
            first = False
            end = u + length
            if u1 - end < lengths[0] * 0.6:
                end = u1
            rect = (u, a, end, c) if along == "x" else (a, u, c, end)
            top, mat = -rng.uniform(0.0, 0.009), mats[min(len(mats) - 1, int(rng.random() ** 1.6 * len(mats)))]
            if skip is None or not skip(*rect):
                flag(b, rng, *rect, top, mat, gap)
            u = end


def flag(b, rng, x0, z0, x1, z1, top, material, gap=0.009):
    """One flagstone: whole, cracked across into two, or with a corner gone,
    the earth showing where it was."""
    p, q, r, s = x0 + gap, -z0 - gap, x1 - gap, -z1 + gap
    fate = rng.random()
    if fate < 0.13:
        # A crack with a kink in it, one half settled lower.
        long = r - p > q - s
        a, c = rng.uniform(0.3, 0.7), rng.uniform(0.3, 0.7)
        kink, g = rng.uniform(-0.07, 0.07), 0.004
        if long:
            u, w, m = p + (r - p) * a, p + (r - p) * c, ((p + (r - p) * (a + c) / 2) + kink, (q + s) / 2)
            left = [(p, q), (u - g, q), (m[0] - g, m[1]), (w - g, s), (p, s)]
            right = [(u + g, q), (r, q), (r, s), (w + g, s), (m[0] + g, m[1])]
        else:
            u, w, m = q + (s - q) * a, q + (s - q) * c, ((p + r) / 2, q + (s - q) * (a + c) / 2 + kink)
            left = [(p, q), (r, q), (r, w + g), (m[0], m[1] + g), (p, u + g)]
            right = [(p, u - g), (m[0], m[1] - g), (r, w - g), (r, s), (p, s)]
        slab(b, left, top, material, edge=0.012)
        slab(b, right, top - rng.uniform(0.002, 0.006), material, edge=0.012)
    elif fate < 0.21:
        c, d = rng.uniform(0.12, 0.3), rng.uniform(0.12, 0.3)
        corners = [[(p, q - d), (p + c, q), (r, q), (r, s), (p, s)], [(p, q), (r - c, q), (r, q - d), (r, s), (p, s)],
                   [(p, q), (r, q), (r, s + d), (r - c, s), (p, s)], [(p, q), (r, q), (r, s), (p + c, s), (p, s + d)]]
        slab(b, corners[rng.randrange(4)], top, material)
    else:
        slab(b, [(p, q), (r, q), (r, s), (p, s)], top, material)


# What lies on the close's floor, from below (metres; bodies stand at 0). The
# markers the game draws on the ground start at 0.008 (`ground_areas.rs`), so
# all of it stays under 0.005; and two things that lie on one another are 2 mm
# apart or more, or they flicker from afar. tests/unit/test_hub_floor.py.
EARTH_AT = -0.06
FLOOR_AT = -0.013
KERB_AT = -0.01
ROSE_AT, INLAY = -0.0105, 0.0025
FIRE_AT = -0.005
PUDDLE_LIFT, GRIME_LIFT, LITTER_LIFT = 0.0025, 0.005, 0.0075
CAMPFIRE = (26.5, 6.0)


def worn(x, y):
    """How light the close's floor is at a place (Blender x, y): polished
    along the way feet take, dark where rain and soot lie."""
    from mathutils import noise as mnoise
    z = -y
    broad = mnoise.noise(Vector((x * 0.11, z * 0.11, 7.7))) + 0.5 * mnoise.noise(Vector((x * 0.31, z * 0.31, 2.3)))
    tone = 0.94 + 0.2 * broad
    for at, half, light in ((x, 1.1, 0.2), (z + 2.0 - abs(x) * 0.42, 1.2, 0.12)):
        tone += light * math.exp(-(at / half) ** 2)
    # The court's edges are never swept.
    edge = max(abs(x) - 17.5, 0) + max(z - 19.5, 0) * (abs(x) > 8) + max(-19.5 - z, 0)
    return max(0.72, min(1.15, tone - 0.04 * min(edge, 3.0)))


def sunk(x, z, pools):
    """The height of the flagged floor: worn a few millimetres up and down,
    and sunk where the rain stands."""
    from mathutils import noise as mnoise
    height = FLOOR_AT + 0.006 * mnoise.noise(Vector((x * 0.55, z * 0.55, 4.4)))
    # Under the edges of the rose and of the fire's pavement, which lie on it.
    for (cx, cz), reach in ((ROSE, ROSE_R + 0.95), (CAMPFIRE, 3.3)):
        height -= 0.009 * min(1.0, max(0.0, (reach + 0.6 - math.hypot(x - cx, z - cz)) / 0.6))
    for px, pz, reach, stretch, turn in pools:
        dx, dy = x - px, -(z - pz)
        u, v = dx * math.cos(turn) + dy * math.sin(turn), -dx * math.sin(turn) + dy * math.cos(turn)
        d = math.hypot(u / stretch, v) / reach
        if d < 2.2:
            height -= 0.03 * math.exp(-d * d * 1.6) * (0.8 + 0.7 * mnoise.noise(Vector((x * 1.7, z * 1.7, 9.1))))
    return height


def flagged(b, x0, z0, x1, z1, pools, skip=None, material=FLOOR):
    """A floor of worn slabs, drawn in its texture on a fine net."""
    nx, nz = max(2, round((x1 - x0) / 0.55)), max(2, round((z1 - z0) / 0.55))
    b.count += 1
    points, faces = {}, []

    def corner(i, j):
        if (i, j) not in points:
            x, z = x0 + (x1 - x0) * i / nx, z0 + (z1 - z0) * j / nz
            points[i, j] = b.bm.verts.new((x, -z, sunk(x, z, pools)))
        return points[i, j]

    for i in range(nx):
        for j in range(nz):
            cell = (x0 + (x1 - x0) * i / nx, z0 + (z1 - z0) * j / nz, x0 + (x1 - x0) * (i + 1) / nx, z0 + (z1 - z0) * (j + 1) / nz)
            if skip is None or not skip(*cell):
                faces.append(b.bm.faces.new((corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j))))
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
        face.smooth = True
    b.tag(faces, material)


def flat_arc(b, cx, cy, r0, r1, a0, a1, z, material, n=8):
    """A flat strip of a ring, looking up."""
    for j in range(n):
        p, q = a0 + (a1 - a0) * j / n, a0 + (a1 - a0) * (j + 1) / n
        b.count -= 1 if j else 0
        upward(b, [Vector((cx + r * math.cos(t), cy + r * math.sin(t), z)) for r, t in ((r0, p), (r1, p), (r1, q), (r0, q))], material)


def flat_bar(b, p, q, half, z, material):
    p, q = Vector((*p, 0)), Vector((*q, 0))
    s = (q - p).normalized().cross(Z) * half
    upward(b, [Vector((v.x, v.y, z)) for v in (p - s, q - s, q + s, p + s)], material)


# Rain stands in these low places: (x, z, reach, stretch, turn).
POOLS = ((-6.4, 16.8, 0.75, 1.9, 0.3), (8.1, 12.2, 0.9, 1.6, -0.5), (-12.2, 8.2, 0.65, 1.7, 0.9), (13.4, 5.2, 0.7, 1.5, 0.6),
         (-6.0, -11.6, 0.65, 1.8, -0.3), (5.4, 31.4, 0.65, 1.4, 0.8), (14.2, -3.6, 0.75, 1.7, -0.8))
# The emblem in the way: (x, z, half its picture).
MEDALLION = (0.0, 8.5, 2.5)
MAPLES = ((-16.5, 14.5), (16.5, 14.5), (30.2, 11.0))


def lie(x, y):
    """How high something thin lies on the close's floor (Blender x, y)."""
    z = -y
    height = max(sunk(x, z, POOLS), FLOOR_AT + 0.002)
    # Over the edges of what lies there, and gently down from them.
    for beyond, top in ((math.hypot(x - ROSE[0], z - ROSE[1]) - ROSE_R - 0.5, ROSE_AT),
                        (math.hypot(x - CAMPFIRE[0], z - CAMPFIRE[1]) - 2.9, FIRE_AT), (abs(abs(x) - 2.66) - 0.3, KERB_AT)):
        height = max(height, top - 0.012 * max(0.0, beyond))
    return height


def litter():
    """What lies on the close's floor, for `decal_layer`: soot and damp,
    cracks, and the maples' leaves, thick under them and along the kerbs,
    few where feet pass."""
    rng = random.Random(41)

    def put(piece, x, z, sheet, lift, scale=1.0, turn=None):
        turn = rng.uniform(0, 2 * math.pi) if turn is None else turn
        right = Vector((math.cos(turn), math.sin(turn), 0))
        width = LIBRARY_SETS[sheet]["pieces"][piece]["width"] * scale
        return (piece, Vector((x, -z, lift)), Z, right, Z.cross(right), width, width)

    stains = []
    for piece, x, z, scale in (("burn", -4.6, -17.6, 0.8), ("soot", 4.7, -17.5, 0.9), ("soot", 26.5, 8.6, 0.9), ("burn", 28.6, 4.9, 0.8), ("damp", -8.6, 18.4, 1.5),
                               ("damp", 9.8, 10.6, 1.6), ("trail", -4.4, 12.2, 1.2), ("damp", -12.8, -8.6, 1.4), ("trail", 12.2, -8.8, 1.3), ("damp", 17.6, 3.4, 1.4),
                               ("trail", 6.2, 27.6, 1.2), ("damp", -6.1, 31.6, 1.3), ("soot", -17.2, -8.6, 1.2), ("trail", -17.6, 4.6, 1.3), ("damp", 5.0, -9.8, 1.2),
                               ("trail", 24.2, 11.6, 1.0)):
        stains.append(put(piece, x, z, "close-grime", GRIME_LIFT, scale))
    pools = [put(f"puddle-{k % 4 + 1}", x, z, "close-puddles", PUDDLE_LIFT, reach * stretch / 1.05, turn) for k, (x, z, reach, stretch, turn) in enumerate(POOLS)]
    pieces = []
    for k, (x, z) in enumerate(((-5.2, 14.4), (5.8, 16.2), (-9.4, 5.2), (10.2, 1.8), (-7.2, -13.4), (6.8, -12.2), (13.6, 17.8), (-14.4, 9.8), (-4.8, 24.8), (5.1, 30.4),
                                (15.6, -7.4), (-13.8, -4.4), (23.0, 1.0), (29.8, 1.6), (-11.4, 20.4), (3.9, 21.4))):
        pieces.append(put(f"crack-{1 + k % 5}", x, z, "close-decals", LITTER_LIFT, rng.uniform(0.85, 1.3)))

    def leaf(x, z, cluster=False):
        piece = f"cluster-{rng.randrange(3) + 1}" if cluster else f"leaf-{rng.randrange(32) + 1}"
        # Not in the fountain, the yard's earth or a tree's own bed.
        if math.hypot(x - ROSE[0], z - ROSE[1]) < 3.2 or not (-20.4 < x < 33.4 and -23.2 < z < 37.4) or (abs(x) > 7.9 and z > 22.4) or (x > 20.4 and not -2.4 < z < 14.4):
            return
        if any(math.hypot(x - u, z - v) < 1.6 for u, v in MAPLES) or (abs(x) < 2.6 and rng.random() < 0.8):
            return
        fallen = put(piece, x, z, "close-decals", LITTER_LIFT, rng.uniform(0.85, 1.15))
        # No two pieces on one another, nor on the inlay's gilt.
        reach = fallen[5] * 0.71
        if math.hypot(x - ROSE[0], z - ROSE[1]) < ROSE_R + 0.35 + reach:
            return
        if any((p[1] - fallen[1]).length < reach + p[5] * 0.71 for p in pieces):
            return
        pieces.append(fallen)

    for (x, z), wind in zip(MAPLES, ((7.5, -6.5), (-5.5, -7.5), (-3.5, -7.0))):
        for _ in range(230):
            a, d, push = rng.uniform(0, 2 * math.pi), 1.6 + 3.4 * rng.random() ** 1.4, rng.random() ** 2.5
            leaf(x + d * math.cos(a) + wind[0] * push, z + d * math.sin(a) + wind[1] * push)
        for _ in range(9):
            a, d = rng.uniform(0, 2 * math.pi), rng.uniform(1.7, 3.2)
            leaf(x + d * math.cos(a), z + d * math.sin(a), True)
    # Drifts against the kerbs and walls.
    for (x0, z0, x1, z1), count in (((-20.2, 14.8, -20.2, 22.2), 34), ((20.2, 14.6, 20.2, 22.2), 34), ((-20.0, 22.2, -8.4, 22.2), 40), ((8.4, 22.2, 20.0, 22.2), 40),
                                    ((-7.7, 23.0, -7.7, 36.8), 34), ((7.7, 23.0, 7.7, 36.8), 34), ((-19.8, -22.9, -11.6, -22.9), 30), ((11.6, -22.9, 19.8, -22.9), 30),
                                    ((33.0, -2.0, 33.0, 14.0), 36), ((21.0, 14.1, 33.0, 14.1), 34)):
        for _ in range(count):
            t, off = rng.random(), abs(rng.gauss(0, 0.45))
            x, z = x0 + (x1 - x0) * t, z0 + (z1 - z0) * t
            leaf(x - math.copysign(off, x) * (x0 == x1), z - math.copysign(off, z) * (z0 == z1))
    return [("close-puddles", pools), ("close-grime", stains), ("close-decals", pieces)]


def close_ground():
    """The close's floor. Bodies stand at 0; the stones' tops lie within a
    two centimetres below it."""
    b = Builder()
    rng = random.Random(23)
    cx, cy = ROSE[0], -ROSE[1]
    path = 2.5

    def in_rose(x0, z0, x1, z1):
        far = max(math.hypot(x - ROSE[0], z - ROSE[1]) for x in (x0, x1) for z in (z0, z1))
        return far < ROSE_R + 0.2

    # The earth the way's stones lie in shows in their joints.
    for x0, z0, x1, z1 in ((-2.9, -23.5, 2.9, -8.6), (-6.6, -8.6, 6.6, 4.6), (-2.9, 4.6, 2.9, 38.0), (23.4, 2.9, 29.6, 9.1)):
        upward(b, [Vector((x, -z, EARTH_AT)) for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))], CLOTH)
    # The court, either side of the processional way.
    for s in (-1, 1):
        lo, hi = sorted((s * (path + 0.32), s * 20.6))
        flagged(b, lo, -23.4, hi, 22.6, POOLS, in_rose)
    # The way: smaller, older flags, a kerb of dark stone down either side.
    # Before the arrivals those flags bear the close's emblem.
    near, far = MEDALLION[1] - MEDALLION[2], MEDALLION[1] + MEDALLION[2]
    for z0, z1, material in ((-23.4, ROSE[1] - ROSE_R + 0.6, COPPER), (ROSE[1] + ROSE_R - 0.6, near, COPPER), (near, far, BEAM), (far, 37.8, COPPER)):
        flagged(b, -path, z0, path, z1, POOLS, in_rose, material)
    for z0, z1 in ((-23.4, ROSE[1] - ROSE_R + 0.6), (ROSE[1] + ROSE_R - 0.6, 37.8)):
        for s in (-1, 1):
            # Mortar under the kerb: the earth far below its joints would
            # show as black dashes that come and go.
            lo, hi = sorted((s * (path + 0.012), s * (path + 0.308)))
            upward(b, [Vector((x, -z, KERB_AT - 0.0085)) for x, z in ((lo, z0), (hi, z0), (hi, z1), (lo, z1))], PLASTER)
            n = max(1, round((z1 - z0) / 1.6))
            for k in range(n):
                a, c = z0 + (z1 - z0) * k / n, z0 + (z1 - z0) * (k + 1) / n
                if in_rose(s * path, a, s * (path + 0.32), c):
                    continue
                slab(b, [(s * path + s * 0.008, -a - 0.006), (s * (path + 0.312), -a - 0.006),
                         (s * (path + 0.312), -c + 0.006), (s * path + s * 0.008, -c + 0.006)],
                     KERB_AT - 0.006 * (math.hypot(path, min(abs(a - ROSE[1]), abs(c - ROSE[1]))) < ROSE_R + 0.5), PLASTER, edge=0.012)
    # The causeway's shoulders and the overlook, laid across the court's run.
    for s in (-1, 1):
        lo, hi = sorted((s * (path + 0.32), s * 8.1))
        flagged(b, lo, 22.6, hi, 37.8, POOLS)
    flagged(b, 20.6, -2.6, 33.6, 14.6, POOLS,
            lambda x0, z0, x1, z1: max(math.hypot(x - 26.5, z - 6.0) for x in (x0, x1) for z in (z0, z1)) < 2.4, COPPER)
    # A turned pavement about the overlook's fire.
    for ring, (r0, r1, m) in enumerate(((1.3, 1.95, 14), (1.95, 2.75, 18))):
        for k in range(m):
            a0, a1 = 2 * math.pi * (k + 0.5 * ring) / m + 0.008, 2 * math.pi * (k + 1 + 0.5 * ring) / m - 0.008
            slab(b, [(26.5 + r * math.cos(t), -6.0 + r * math.sin(t)) for r, t in
                     ((r0, a0), (r1 - 0.01, a0), (r1 - 0.01, (a0 + a1) / 2), (r1 - 0.01, a1), (r0, a1), (r0, (a0 + a1) / 2))],
                 FIRE_AT, PLASTER if (k + ring) % 3 == 0 else DRESSED)
    # The floors before the forge's hearth and in the shrine's niche.
    flagged(b, -28.5, -17.3, -20.6, -6.7, POOLS, None, COPPER)
    flagged(b, 20.6, -17.3, 27.5, -6.7, POOLS, None, COPPER)

    # The rose: rings of cut stones, twelve petals drawn in a paler one.
    petals = 12
    step = 2 * math.pi / petals
    for r0, r1, m, turn, mat in ((2.85, 3.45, 24, 0.0, PLASTER), (3.45, 4.55, 24, 0.5, DRESSED), (4.55, 5.5, 36, 0.0, PLASTER),
                                 (5.5, 6.35, 48, 0.5, DRESSED)):
        for k in range(m):
            a0, a1 = 2 * math.pi * (k + turn) / m + 0.0035, 2 * math.pi * (k + 1 + turn) / m - 0.0035
            slab(b, [(cx + r * math.cos(t), cy + r * math.sin(t)) for r, t in
                     ((r0 + 0.006, a0), (r1 - 0.006, a0), (r1 - 0.006, a1), (r0 + 0.006, a1))],
                 ROSE_AT, mat if k % 3 else (DRESSED if mat == PLASTER else PLASTER), edge=0.014)
    tau = 2 * math.pi
    for r0, r1 in ((3.4, 3.5), (5.44, 5.54), (6.22, 6.3)):
        flat_arc(b, cx, cy, r0, r1, 0, tau, ROSE_AT + INLAY, GILT, 72)
    for k in range(petals):
        t = k * step
        flat_bar(b, (cx + 3.5 * math.cos(t), cy + 3.5 * math.sin(t)), (cx + 4.62 * math.cos(t), cy + 4.62 * math.sin(t)), 0.035, ROSE_AT + 2 * INLAY, GILT)
        # Each petal closes in a pointed arch: two arcs leaning together.
        m = t + step / 2
        base = 4.6
        tip = Vector((cx + 5.44 * math.cos(m), cy + 5.44 * math.sin(m)))
        for s in (-1, 1):
            foot = Vector((cx + base * math.cos(m + s * step / 2), cy + base * math.sin(m + s * step / 2)))
            way = Vector((math.cos(m + s * step * 0.42), math.sin(m + s * step * 0.42)))
            knee = foot + way * 0.52
            points = [foot * (1 - q) ** 2 + knee * 2 * q * (1 - q) + tip * q * q for q in linspace(0, 1, 7)]
            for i, (p, q) in enumerate(zip(points, points[1:])):
                flat_bar(b, tuple(p), tuple(q + (q - p).normalized() * 0.01), 0.032, ROSE_AT + INLAY * (3 + (s > 0)), GILT)
        # A small trefoil in every petal, a stud between them outside.
        eye = (cx + 4.42 * math.cos(m), cy + 4.42 * math.sin(m))
        for q in range(3):
            w = m + q * tau / 3
            flat_arc(b, eye[0] + 0.15 * math.cos(w), eye[1] + 0.15 * math.sin(w), 0.1, 0.145, 0, tau, ROSE_AT + INLAY * (1 + q), GILT, 14)
        flat_arc(b, cx + 5.88 * math.cos(t), cy + 5.88 * math.sin(t), 0.0001, 0.13, 0, tau, ROSE_AT + INLAY, GILT, 10)

    # The yard: raked ash inside a kerb, drawn on a fine net so it can roll.
    nx, nz = 38, 36
    heights = {}
    from mathutils import noise as mnoise
    for i in range(nx + 1):
        for j in range(nz + 1):
            x, z = -38.7 + 18.0 * i / nx, -4.7 + 19.4 * j / nz
            heights[i, j] = b.bm.verts.new((x, -z, -0.018 + 0.016 * mnoise.noise(Vector((x * 0.7, z * 0.7, 3.1)))))
    b.count += 1
    faces = [b.bm.faces.new((heights[i, j], heights[i, j + 1], heights[i + 1, j + 1], heights[i + 1, j])) for i in range(nx) for j in range(nz)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
        face.smooth = True
    b.tag(faces, CLOTH)
    n = 17
    for k in range(n):
        z0, z1 = -4.6 + 19.2 * k / n, -4.6 + 19.2 * (k + 1) / n
        slab(b, [(-20.62, -z0 - 0.006), (-20.98, -z0 - 0.006), (-20.98, -z1 + 0.006), (-20.62, -z1 + 0.006)], 0.0, PLASTER)
    return b, [], 0.0, {}


# ---------------------------------------------------------------- the crag

# The crag's bed reaches in to this far from the court's middle, under its floor.
BED = 16.0


def cliff(b, seed, centre, rects, top, bottom, margin, rays=300, levels=22, cap=None):
    """A rock mass under some rectangles (game x0, z0, x1, z1): rays from
    `centre` find their outline, and rings down it swell, crack and jut.
    Without a `cap` its top is a rough bed just under the floors, closed as
    far in as `BED`: where the outline steps back between two buildings the
    rock still meets their walls."""
    from mathutils import noise as mnoise
    ox, oz = centre

    def reach(t):
        dx, dz = math.cos(t), math.sin(t)
        far = 0.0
        for x0, z0, x1, z1 in rects:
            lo, hi = -1e9, 1e9
            for o, d, p, q in ((ox, dx, x0, x1), (oz, dz, z0, z1)):
                if abs(d) < 1e-9:
                    if not p <= o <= q:
                        lo, hi = 1, 0
                    continue
                u, v = sorted(((p - o) / d, (q - o) / d))
                lo, hi = max(lo, u), min(hi, v)
            if hi > max(lo, 0):
                far = max(far, hi)
        return far

    outline = [reach(2 * math.pi * k / rays) for k in range(rays)]
    # Never inside the outline, soft beyond it: the widest near each ray.
    # A narrow gap between two rectangles is filled, not cut into the rock.
    span = round(6 * rays / 360)
    grown = [max(outline[(k + j) % rays] for j in range(-span, span + 1)) for k in range(rays)]
    outline = [min(grown[(k + j) % rays] for j in range(-span, span + 1)) for k in range(rays)]
    near = [max(outline[(k + j) % rays] * math.cos(j * 2 * math.pi / rays) for j in range(-3, 4)) for k in range(rays)]
    wide = [sum(near[(k + j) % rays] for j in range(-14, 15)) / 29 for k in range(rays)]
    rings = []
    for level in range(levels + 1):
        share = level / levels
        ring = []
        for k in range(rays):
            t = 2 * math.pi * k / rays
            # It meets the footings now high, now low.
            dip = 0.0 if cap is not None else 0.4 + 5.5 * max(0.0, 0.42 + mnoise.fractal(Vector((math.cos(t) * 3.1, math.sin(t) * 3.1, seed)), 1.0, 2.0, 3))
            y = top + (bottom - top) * share ** 1.35 - min(dip, 5.0) * (1 - share) ** 2
            soft = min(1.0, share * 2.4)
            r = max(near[k], near[k] * (1 - soft) + wide[k] * soft) if share < 0.12 else near[k] * (1 - soft) + wide[k] * soft
            p = Vector((math.cos(t) * r * 0.16, math.sin(t) * r * 0.16, y * 0.10 + seed))
            crag = mnoise.fractal(p, 1.0, 2.1, 5)
            ledge = abs(mnoise.noise(Vector((p.x * 0.9, p.y * 0.9, y * 0.55 + seed * 2))))
            out = margin * (0.7 + 0.5 * crag) + share * (3.0 + 4.5 * crag + 2.6 * ledge) - share ** 2 * 5.0
            if cap is None:
                # Never inside the walls' line, and out past the footings
                # by the depth they end at.
                hold = min(1.0, max(0.0, (24.0 + y) / 9.0))
                r = max(r, near[k] * hold)
                least = 0.55 + 2.4 * min(1.0, max(0.0, -y / 9.0)) + 1.6 * ledge * min(1.0, share * 8)
                out = max(out, least) * hold + out * (1 - hold)
            elif share < 0.05:
                out = max(out, 0.55)
            r += out
            lift = 0.55 * crag if 0 < level < levels else -0.12 * abs(crag)
            ring.append(b.bm.verts.new((ox + r * math.cos(t), -(oz + r * math.sin(t)), y + lift)))
        rings.append(ring)
    if cap is not None:
        # A shelf one can see: rings drawn in to the middle, rough on top.
        for share in (0.72, 0.4, 0.12):
            ring = []
            for k in range(rays):
                v = rings[0][k].co if share == 0.72 else rings[0][k].co
                x, y2 = ox + (v.x - ox) * share, -oz + (v.y + oz) * share
                ring.append(b.bm.verts.new((x, y2, cap + 0.5 * mnoise.fractal(Vector((x * 0.25, y2 * 0.25, seed)), 1.0, 2.0, 4))))
            rings.insert(0, ring)
    else:
        rim = [v.co.copy() for v in rings[0]]
        for share in (0.08, 0.2, 0.36, 0.55, 0.77, 1.0):
            ring = []
            for v in rim:
                away = Vector((v.x - ox, v.y + oz))
                x, y2 = Vector((ox, -oz)) + away.normalized() * (away.length + (BED - away.length) * share)
                rough = mnoise.fractal(Vector((x * 0.6, y2 * 0.6, seed)), 1.0, 2.0, 4)
                ring.append(b.bm.verts.new((x, y2, top - 0.5 + max(-0.3, min(0.3, 0.5 * rough)))))
            rings.insert(0, ring)
    top_rings = 3 if cap is not None else 6
    for level, (lo, hi) in enumerate(zip(rings[1:], rings)):
        for k in range(rays):
            b.count += 1
            j = (k + 1) % rays
            quads = [b.bm.faces.new((hi[k], hi[j], lo[j])), b.bm.faces.new((hi[k], lo[j], lo[k]))]
            for face in quads:
                face.normal_update()
                c = face.calc_center_median()
                out = Z if level < top_rings else Vector((c.x - ox, c.y + oz, 0)).normalized() + Z * 0.8
                if face.normal.dot(out) < 0:
                    face.normal_flip()
            b.tag(quads, PLASTER)


# What stands on the crag, as rectangles of its outer walls (game x0, z0, x1,
# z1; `minster_designs.py`): the court, the yard, the overlook, the causeway
# and its gate, the forge, the shrine and the minster with its two towers.
FOOTPRINT = [(-20.7, -21.9, 20.7, 22.7), (-38.75, -4.75, -20, 14.75), (20, -2.75, 33.75, 14.75), (-8.25, 22, 8.25, 34), (-8.6, 33.2, 8.6, 38.8),
             (-28.05, -17.4, -20, -6.6), (20, -17.15, 26.05, -6.85), (-10.8, -28.0, 10.8, -21), (-9.15, -44.5, 9.15, -27), (-5.35, -45.25, 5.35, -44)]
FOOTING_FOOT = -13.0


def outline_of(rects):
    """The outer edge of the union of some rectangles: the closed loop of
    its corners, the inside on the left hand (Blender x, y)."""
    xs, ys = sorted({v for r in rects for v in (r[0], r[2])}), sorted({-v for r in rects for v in (r[1], r[3])})
    full = lambda i, j: 0 <= i < len(xs) - 1 and 0 <= j < len(ys) - 1 and any(
        x0 < (xs[i] + xs[i + 1]) / 2 < x1 and z0 < -(ys[j] + ys[j + 1]) / 2 < z1 for x0, z0, x1, z1 in rects)
    after = {}
    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            if full(i, j):
                for (u, v), p, q in (((i, j - 1), (i, j), (i + 1, j)), ((i + 1, j), (i + 1, j), (i + 1, j + 1)),
                                     ((i, j + 1), (i + 1, j + 1), (i, j + 1)), ((i - 1, j), (i, j + 1), (i, j))):
                    if not full(u, v):
                        after[p] = q
    at = start = next(iter(after))
    loop = []
    while True:
        loop.append(Vector((xs[at[0]], ys[at[1]])))
        at = after[at]
        if at == start:
            break
    assert len(loop) == len(after), "the footprint is more than one piece, or touches itself at a corner"
    return [p for k, p in enumerate(loop) if abs((p - loop[k - 1]).cross(loop[(k + 1) % len(loop)] - p)) > 1e-6]


def footings(b):
    """The masonry the walls stand on, battered and stepped, with buttresses,
    down into the rock all round the footprint: no floor or wall is seen from
    beneath, however low the rock lies."""
    loop = outline_of(FOOTPRINT)
    n = len(loop)
    ways = [(loop[(k + 1) % n] - loop[k]).normalized() for k in range(n)]
    outs = [Vector((w.y, -w.x)) for w in ways]
    profile = [(-0.35, -0.3), (0.16, -0.3), (0.24, -0.4), (0.24, -0.95), (0.4, -1.15), (0.62, -4.4), (0.86, -4.7), (1.3, FOOTING_FOOT)]
    loops = [[b.bm.verts.new((*(p + (outs[k - 1] + outs[k]) * out), z)) for k, p in enumerate(loop)] for out, z in profile]
    for i, (hi, lo) in enumerate(zip(loops, loops[1:])):
        for k in range(n):
            b.count += 1
            face = b.bm.faces.new((hi[k], lo[k], lo[(k + 1) % n], hi[(k + 1) % n]))
            face.normal_update()
            if face.normal.dot(Vector((*outs[k], 1.0))) < 0:
                face.normal_flip()
            b.tag([face], DRESSED if 0 < i < 4 or i == 5 else WALL)
    for k, p in enumerate(loop):
        length = (loop[(k + 1) % n] - p).length
        f = Facade((*p, 0), ways[k].to_3d(), outs[k].to_3d())
        many = round((length - 1.0) / 4.6)
        for j in range(many):
            u = length * (j + 0.5) / many
            f.profile(b, [(-0.1, -1.3), (0.5, -1.3), (1.05, -2.0), (1.2, -5.2), (1.75, -6.0), (2.1, FOOTING_FOOT), (-0.1, FOOTING_FOOT)], u - 0.55, u + 0.55, WALL, bevel=0.02)
            f.profile(b, [(0.2, -1.12), (0.5, -1.12), (1.2, -2.0), (1.2, -2.16), (0.2, -2.16)], u - 0.63, u + 0.63, DRESSED, bevel=0.02)


SPUR = (30.0, -29.5)
FALL = (30.0, -24.2)


def crag():
    """The rock the close stands on, dropping into the mist, and a lower
    shelf to the north-east where the minster's spring runs off the edge."""
    b = Builder()
    close = [(-21, -22, 21, 23), (-39, -5, -20, 15), (20, -3, 34, 15), (-8.6, 20, 8.6, 37), (-28.4, -17.6, -20, -6.4), (20, -17.6, 27.4, -6.4),
             (-10.6, -46, 10.6, -20),
             # The corners between the shrine and the overlook, the forge and the yard.
             (20, -14, 28.5, -2), (-32, -17.6, -20, -4),
             # Behind the spring's culvert, on to the shelf.
             (10, -31, 16.5, -20)]
    cliff(b, 1.7, (0.0, 0.0), close, -0.16, -70.0, 0.8, rays=360, levels=24)
    cliff(b, 9.2, SPUR, [(16, -36, 37, -25)], -4.2, -70.0, 0.9, rays=150, levels=19, cap=-4.0)
    from mathutils.bvhtree import BVHTree
    rock = BVHTree.FromBMesh(b.bm)
    footings(b)
    # The spring's mouth: a pointed culvert under the minster's flank, and
    # its channel of dressed stone across the shelf to the lip.
    f = Facade((20.6, 29.2, -4.1), Y, X)
    b.box((13.0, 27.0, -7.0), (20.4, 31.4, 0.4), WALL, bevel=0.04)
    b.box((12.9, 26.8, 0.38), (20.6, 31.6, 0.62), DRESSED, bevel=0.03)
    face = Facade((20.4, 29.2, -3.9), Y, X)
    lining(face, b, 0, 1.9, 0.0, 1.2, 1.7, 0.0, 0.36, -0.3, 0.16, long=0.0)
    hood(face, b, 0, 1.9, 1.2, 1.7, 0.38, 0.52, drop=0.2, t1=0.26)
    face.prism(b, arch_outline(1.9, 0.0, 1.2, 1.7), -0.05, 0.03, IRON, bevel=0)
    for u in (-0.62, -0.31, 0.0, 0.31, 0.62):
        face.prism(b, rect(u - 0.04, 0.0, u + 0.04, 2.2), 0.05, 0.13, IRON, bevel=0)
    for s in (-1, 1):
        b.box((20.3, 29.2 + s * 1.25 - 0.25, -5.0), (28.4, 29.2 + s * 1.25 + 0.25, -3.35), DRESSED, bevel=0.04)
    b.box((28.1, 30.2, -5.2), (32.2, 30.75, -3.3), DRESSED, bevel=0.04)
    b.box((31.7, 23.9, -5.2), (32.2, 30.3, -3.35), DRESSED, bevel=0.04)
    b.box((27.85, 23.9, -5.2), (28.35, 28.2, -3.35), DRESSED, bevel=0.04)
    b.box((20.3, 28.0, -5.0), (31.8, 30.3, -3.98), WALL, bevel=0)
    b.box((28.3, 23.7, -5.4), (31.8, 28.1, -3.985), WALL, bevel=0)
    # Boulders and broken blocks along the edges, each half sunk in the rock.
    rng = random.Random(77)
    from mathutils import noise as mnoise
    spots = [(-23.5, -20.5), (-24.8, -6.2), (-40, 3), (-39.8, 9.5), (-26, 16.6), (23.5, 17.4), (34.7, 12), (34.8, 1.2), (28.8, -5.4), (-10.3, 25.5),
             (9.4, 26.8), (-12, 24.8), (14, 24.9), (12.8, -24), (-12.9, -24.6), (24, -33.5), (34.6, -31.5), (26.3, -25.7), (34.4, -27)]
    for x, z in spots:
        hit = rock.ray_cast(Vector((x, -z, -0.1)), -Z)[0]
        s = rng.uniform(0.5, 1.25)
        b.count += 1
        ball = bmesh.ops.create_icosphere(b.bm, subdivisions=2, radius=s)
        for v in ball["verts"]:
            v.co *= 1 + 0.55 * mnoise.noise(v.co * 1.3 / s + Vector((x, z, 0)))
            v.co = Vector((v.co.x * 1.2 + x, v.co.y - z, v.co.z * 0.75 + hit.z))
        faces = list(dict.fromkeys(face for v in ball["verts"] for face in v.link_faces))
        b.tag(faces, PLASTER)
    return b, [], 0.0, {}


# ------------------------------------------------------------ the fountain

def rose_fountain():
    """A wide, low basin of black stone in the middle of the rose: dark
    water, one small bowl on a gothic stem spilling into it, a gilt bud on
    top. Nothing stands higher than a player's chest, so the minster's door
    and window show over it."""
    b = Builder()
    n = 48

    def turned(profile, material, sides=n):
        """(radius, height) pairs from the outside bottom, over the top."""
        b.count += 1
        loops = [[b.bm.verts.new((r * math.cos(2 * math.pi * k / sides), r * math.sin(2 * math.pi * k / sides), z)) for k in range(sides)]
                 for r, z in profile]
        for (r0, z0), (r1, z1), lo, hi in zip(profile, profile[1:], loops, loops[1:]):
            out, up = (z1 - z0), -(r1 - r0)
            faces = []
            for k in range(sides):
                face = b.bm.faces.new((lo[k], lo[(k + 1) % sides], hi[(k + 1) % sides], hi[k]))
                face.normal_update()
                c = face.calc_center_median()
                radial = Vector((c.x, c.y, 0)).normalized()
                if face.normal.dot(radial * out + Z * up) < 0:
                    face.normal_flip()
                faces.append(face)
            b.tag(faces, material)

    turned([(3.06, -0.2), (3.06, 0.1), (2.98, 0.17), (2.9, 0.18), (2.9, 0.42), (3.0, 0.46), (3.0, 0.52), (2.97, 0.55), (2.56, 0.55),
            (2.5, 0.52), (2.5, BASIN_FLOOR)], DRESSED)
    turned([(2.52, BASIN_FLOOR), (0.0001, BASIN_FLOOR)], WALL)
    # The rim's stones: joints cut as dark lines, a gold fillet let in.
    for k in range(24):
        a = 2 * math.pi * k / 24
        c, s = math.cos(a), math.sin(a)
        flat_bar(b, (2.57 * c, 2.57 * s), (2.96 * c, 2.96 * s), 0.008, 0.5535, IRON)
    flat_arc(b, 0, 0, 2.74, 2.79, 0, 2 * math.pi, 0.5575, GILT, 96)
    # The stem, its bowl and the bud.
    turned([(0.62, 0.0), (0.62, 0.2), (0.5, 0.3), (0.3, 0.4), (0.24, 0.62), (0.3, 0.72), (0.52, 0.82), (0.72, 0.96), (0.75, 1.02),
            (0.72, 1.05), (0.64, 1.05), (0.6, 0.98), (0.45, 0.9), (0.0001, 0.88)], DRESSED, 32)
    turned([(0.735, 0.985), (0.768, 1.0), (0.768, 1.02), (0.735, 1.03)], GILT, 32)
    for k in range(8):
        a = 2 * math.pi * (k + 0.5) / 8
        d = Vector((math.cos(a), math.sin(a), 0))
        rod(b, d * 0.58 + Z * 0.16, d * 0.33 + Z * 0.66, 0.045, DRESSED)
        crocket(b, d * 0.36 + Z * 0.6, d + Z * 0.3, 0.1, GILT)
    turned([(0.16, 0.85), (0.15, 1.02), (0.09, 1.06), (0.1, 1.1), (0.17, 1.17), (0.14, 1.24), (0.0001, 1.34)], GILT, 16)
    return b, [], BASIN_OUT, {}


# ------------------------------------------------------------ the dressing

def cask(b, x, y, z=0.0, r=0.31, h=0.92, turn=0.0):
    """A barrel: bellied oak staves, hoops, a sunk head."""
    rings = [(0.82, 0.0), (0.95, 0.22), (1.0, 0.5), (0.95, 0.78), (0.82, 1.0)]
    for (r0, h0), (r1, h1) in zip(rings, rings[1:]):
        frustum(b, (x, y), r * r0, r * r1, z + h * h0, z + h * h1, DOOR, 14, phase=turn)
    for t, rr in ((0.06, 0.86), (0.25, 0.965), (0.75, 0.965), (0.94, 0.86)):
        frustum(b, (x, y), r * rr + 0.012, r * rr + 0.012, z + h * t - 0.025, z + h * t + 0.025, IRON, 14, phase=turn)
    frustum(b, (x, y), r * 0.72, r * 0.72, z + h - 0.01, z + h + 0.008, BEAM, 14, phase=turn)


def chest_crate(b, x, y, z, w, d, h, turn=0.0):
    """A plank crate, battened and iron-cornered, turned about its middle."""
    c, s = math.cos(turn), math.sin(turn)

    def part(x0, y0, z0, x1, y1, z1, material):
        pts = [Vector((x + px * c - py * s, y + px * s + py * c, z + z0)) for px, py in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]
        b.solid(pts, Z * (z1 - z0), material, bevel=0.01)

    w, d = w / 2, d / 2
    part(-w + 0.03, -d + 0.03, 0, w - 0.03, d - 0.03, h - 0.03, DOOR)
    t = 0.09
    for sx in (-1, 1):
        for sy in (-1, 1):
            a0, a1 = sorted((sx * w, sx * (w - t)))
            e0, e1 = sorted((sy * d, sy * (d - t)))
            part(a0, e0, 0, a1, e1, h, BEAM)
    for zz in (0.0, h - t):
        for sy in (-1, 1):
            e0, e1 = sorted((sy * (d - 0.006), sy * (d - 0.05)))
            part(-w + t, e0, zz + 0.004, w - t, e1, zz + t - 0.004, BEAM)
        for sx in (-1, 1):
            e0, e1 = sorted((sx * (w - 0.006), sx * (w - 0.05)))
            part(e0, -d + t, zz + 0.004, e1, d - t, zz + t - 0.004, BEAM)
    for sx in (-1, 1):
        part(sx * w * 0.42 - 0.03, -d - 0.004, 0.02, sx * w * 0.42 + 0.03, d + 0.004, h + 0.004, IRON)


def goods_pile():
    """Crates and casks stacked against a wall."""
    b = Builder()
    chest_crate(b, -0.62, 0.05, 0, 1.0, 0.8, 0.72, 0.08)
    chest_crate(b, -0.55, 0.1, 0.725, 0.72, 0.6, 0.5, -0.2)
    chest_crate(b, 0.42, 0.16, 0, 0.8, 0.7, 0.58, -0.12)
    cask(b, 1.2, 0.1)
    cask(b, 0.98, -0.5, r=0.27, h=0.8, turn=0.3)
    cask(b, 0.42, 0.18, z=0.583, r=0.2, h=0.52, turn=0.6)
    return b, [], 0.6, {"blocks": [(-1.15, -0.4, -0.08, 0.52), (-0.05, -0.25, 0.88, 0.55), (0.68, -0.78, 1.53, 0.43)]}


def cask_row():
    """Three casks and a tapped tun on its cradle."""
    b = Builder()
    cask(b, -0.85, 0.12)
    cask(b, -0.3, -0.18, r=0.29, h=0.86, turn=0.4)
    cask(b, -0.52, 0.1, z=0.925, r=0.24, h=0.66, turn=0.2)
    f = Facade((0.72, -0.5, 0), X, -Y)
    circle = lambda r, m=16: [(r * math.cos(2 * math.pi * k / m), 0.62 + r * math.sin(2 * math.pi * k / m)) for k in range(m)]
    f.prism(b, circle(0.44), -1.05, 0.0, DOOR, bevel=0.01)
    for t in (-0.98, -0.72, -0.33, -0.07):
        f.prism(b, circle(0.455), t - 0.03, t + 0.03, IRON, bevel=0)
    f.prism(b, circle(0.36), -0.02, 0.012, BEAM, bevel=0)
    bar(f, b, (0, 0.34), (0, 0.42), 0.03, 0.0, 0.16, IRON)
    for t in (-0.85, -0.2):
        f.prism(b, [(-0.5, 0.0), (0.5, 0.0), (0.5, 0.36), (0.3, 0.2), (-0.3, 0.2), (-0.5, 0.36)], t - 0.07, t + 0.07, BEAM, bevel=0.012)
    return b, [], 0.55, {"blocks": [(-1.17, -0.48, 0.0, 0.44), (0.2, -0.56, 1.24, 0.56)]}


def hand_cart():
    """A two-wheeled cart standing on its prop, sacks' work done."""
    b = Builder()
    tilt = lambda y: 0.74 + 0.05 * y
    for k in range(6):
        x = -0.62 + 0.248 * k
        b.solid([Vector((x - 0.118, y, tilt(y) + dz)) for y, dz in ((-1.1, 0.0), (1.1, 0.0), (1.1, 0.05), (-1.1, 0.05))], X * 0.236, DOOR, bevel=0.008)
    for s in (-1, 1):
        b.solid([Vector((s * 0.6 - 0.05, y, z)) for y, z in ((-2.3, 0.44), (1.2, 0.68), (1.2, 0.8), (-2.3, 0.54))], X * 0.1, BEAM, bevel=0.012)
        for z in (0.95, 1.2):
            b.solid([Vector((s * 0.78 - 0.025, y, z + 0.05 * y + dz)) for y, dz in ((-1.05, 0), (1.05, 0), (1.05, 0.15), (-1.05, 0.15))], X * 0.05, DOOR, bevel=0.008)
        for y in (-0.95, 0.0, 0.95):
            b.box((s * 0.735 - 0.035, y - 0.04, tilt(y) - 0.12), (s * 0.735 + 0.035, y + 0.04, 1.4 + 0.05 * y), BEAM, bevel=0.01)
        f = Facade((s * 0.98, 0.15, 0), Y * s, X * s)
        ring_stone(f, b, 0, 0.62, 0.5, 0.6, -0.05, 0.05, BEAM, n=20)
        ring_stone(f, b, 0, 0.62, 0.598, 0.62, -0.056, 0.056, IRON, n=20)
        for k in range(10):
            a = 2 * math.pi * k / 10
            bar(f, b, (0.09 * math.cos(a), 0.62 + 0.09 * math.sin(a)), (0.52 * math.cos(a), 0.62 + 0.52 * math.sin(a)), 0.028, -0.03, 0.03, BEAM)
        ring_stone(f, b, 0, 0.62, 0.0005, 0.12, -0.11, 0.11, IRON, n=10)
    b.box((-1.02, 0.1, 0.575), (1.02, 0.2, 0.665), BEAM, bevel=0.012)
    b.box((-0.7, 1.06, 0.8), (0.7, 1.11, 1.3), DOOR, bevel=0.01)
    b.box((-0.05, -1.35, 0.0), (0.05, -1.25, 0.6), BEAM, bevel=0.01)
    b.box((-0.66, -2.2, 0.44), (0.66, -2.12, 0.52), BEAM, bevel=0.012)
    chest_crate(b, 0.18, 0.55, 0.82, 0.7, 0.6, 0.45, 0.25)
    return b, [], 1.1, {"blocks": [(-1.1, -1.15, 1.1, 1.15), (-0.68, -2.32, 0.68, -1.15)]}


def smith_bench():
    """The smith's corner: an anvil on its stump, a quenching tub and a
    bench with work on it."""
    b = Builder()
    # The bench.
    b.box((-1.5, 0.1, 0.8), (0.5, 0.85, 0.93), BEAM, bevel=0.015)
    for x in (-1.38, 0.38):
        for y in (0.2, 0.75):
            b.box((x - 0.07, y - 0.07, 0), (x + 0.07, y + 0.07, 0.81), BEAM, bevel=0.012)
    b.box((-1.36, 0.2, 0.24), (0.36, 0.76, 0.3), DOOR, bevel=0.01)
    b.box((-0.2, 0.12, 0.925), (0.02, 0.4, 1.12), IRON, bevel=0.015)
    b.box((-0.16, -0.02, 0.98), (-0.02, 0.13, 1.08), IRON, bevel=0.01)
    f = Facade((0, 0, 0), X, -Y)
    for k, (x, y) in enumerate(((-1.2, 0.3), (-0.95, 0.5), (-0.6, 0.62))):
        b.solid([Vector((x, y - 0.03, 0.932)), Vector((x + 0.85 - 0.2 * k, y + 0.05, 0.932)), Vector((x + 0.85 - 0.2 * k, y + 0.1, 0.932)), Vector((x, y + 0.03, 0.932))],
                Z * (0.02 + 0.004 * k), IRON, bevel=0.004)
    rod(b, Vector((-1.05, 0.72, 0.95)), Vector((-0.7, 0.78, 0.95)), 0.018, BEAM)
    b.box((-1.14, 0.64, 0.932), (-1.02, 0.8, 1.02), IRON, bevel=0.01)
    b.box((-1.2, 0.3, 0.3), (-0.75, 0.62, 0.56), DOOR, bevel=0.02)
    # The anvil.
    frustum(b, (1.15, -0.25), 0.36, 0.32, -0.02, 0.5, BEAM, 11)
    frustum(b, (1.15, -0.25), 0.34, 0.335, 0.36, 0.42, IRON, 11)
    ay = -0.25
    b.box((0.95, ay - 0.13, 0.5), (1.35, ay + 0.13, 0.58), IRON, bevel=0.015)
    b.box((1.05, ay - 0.075, 0.57), (1.25, ay + 0.075, 0.7), IRON, bevel=0.015)
    b.box((0.88, ay - 0.1, 0.69), (1.38, ay + 0.1, 0.86), IRON, bevel=0.012)
    b.solid([Vector((0.89, ay - 0.09, 0.85)), Vector((0.89, ay + 0.09, 0.85)), Vector((0.56, ay + 0.015, 0.83)), Vector((0.56, ay - 0.015, 0.83))], Z * -0.1, IRON, bevel=0.01)
    b.box((1.0, ay - 0.05, 0.862), (1.36, ay - 0.01, 0.885), FIRE, bevel=0.004)
    # The tub: staves, hoops, black water.
    c = (1.2, 0.62)
    frustum(b, c, 0.36, 0.42, 0, 0.56, DOOR, 14)
    for z, r in ((0.08, 0.38), (0.42, 0.416)):
        frustum(b, c, r + 0.01, r + 0.016, z, z + 0.05, IRON, 14)
    frustum(b, c, 0.37, 0.37, 0.55, 0.566, IRON, 14)
    return b, [], 0.5, {"blocks": [(-1.52, 0.08, 0.52, 0.87), (0.55, -0.62, 1.52, 0.1), (0.78, 0.2, 1.62, 1.04)]}


def close_lamp():
    """A wrought-iron lamp: a clustered post on black stone, a scrolled
    arm, a gothic lantern with a flame in it."""
    b = Builder()
    octagon(b, (0, 0), 0.3, -0.1, 0.22, DRESSED, bevel=0.02)
    frustum(b, (0, 0), 0.25, 0.14, 0.21, 0.5, DRESSED, 8)
    octagon(b, (0, 0), 0.055, 0.48, 3.2, IRON)
    for z in (0.55, 1.5, 2.55):
        octagon(b, (0, 0), 0.085, z, z + 0.08, IRON)
    for k in range(4):
        a = math.pi / 2 * k + math.pi / 4
        d = Vector((math.cos(a), math.sin(a), 0))
        rod(b, d * 0.05 + Z * 2.7, d * 0.24 + Z * 3.12, 0.014, IRON)
    z = 3.15
    octagon(b, (0, 0), 0.26, z, z + 0.055, IRON)
    frustum(b, (0, 0), 0.17, 0.21, z + 0.05, z + 0.5, FIRE, 8)
    for k in range(8):
        a = 2 * math.pi * (k + 0.5) / 8
        d = Vector((math.cos(a), math.sin(a), 0))
        rod(b, d * 0.185 + Z * (z + 0.04), d * 0.228 + Z * (z + 0.52), 0.014, IRON)
    octagon(b, (0, 0), 0.27, z + 0.5, z + 0.55, IRON)
    frustum(b, (0, 0), 0.25, 0.05, z + 0.55, z + 0.95, IRON, 8)
    finial(b, 0, 0, z + 0.95, 0.4)
    effect("lamp", (0, 0, z + 0.2), 0.7)
    return b, [], 0.3, {"blocks": [(-0.27, -0.27, 0.27, 0.27)]}


def stele(b, x, y, w, h, t, lean=0.0, kind=0, turn=0.0):
    """A headstone, leaning, on its foot: pointed, shouldered or a
    tapering obelisk with its tip broken off."""
    c, s = math.cos(turn), math.sin(turn)
    f = Facade((x, y, 0), Vector((c, s, 0)), Vector((s, -c, 0)))
    f.prism(b, rect(-w / 2 - 0.1, -0.2, w / 2 + 0.1, 0.16), -t / 2 - 0.1, t / 2 + 0.1, DRESSED, bevel=0.025)
    start = len(b.bm.verts)
    b.bm.verts.index_update()
    if kind == 2:
        f.prism(b, rect(-w * 0.4, 0.14, w * 0.4, 0.42), -t / 2 - 0.05, t / 2 + 0.05, DRESSED, bevel=0.02)
        f.prism(b, [(-w * 0.31, 0.4), (w * 0.31, 0.4), (w * 0.2, h * 0.86), (w * 0.05, h * 0.92), (-w * 0.04, h), (-w * 0.21, h * 0.9)], -t / 2, t / 2,
                WALL, bevel=0.018)
        ring_stone(f, b, 0, h * 0.62, w * 0.1, w * 0.15, t / 2 - 0.02, t / 2 + 0.018, n=16)
    else:
        spring = h - w * (0.8 if kind == 0 else 0.45)
        outline = arch_outline(w, 0.14, spring, w if kind == 0 else w * 0.52)
        f.prism(b, outline, -t / 2, t / 2, WALL if kind else DRESSED, bevel=0.018)
        band(f, b, 0, w - 0.18, spring, (w if kind == 0 else w * 0.52) - 0.06, 0.0, 0.05, t / 2 - 0.02, t / 2 + 0.02)
        quatrefoil(f, b, 0, spring - 0.04, w * 0.2, t / 2 - 0.02, t / 2 + 0.018)
        for k in range(3):
            f.prism(b, rect(-w * 0.28, spring - w * 0.42 - 0.1 * k, w * 0.28, spring - w * 0.42 - 0.1 * k + 0.028), t / 2 - 0.02, t / 2 + 0.008, IRON, bevel=0)
    out = Vector((s, -c, 0))
    for v in list(b.bm.verts)[start:]:
        v.co += out * (v.co.z * lean) + Vector((c, s, 0)) * (v.co.z * lean * 0.4)


def memorials():
    """Old graves by the minster's wall: three stones, candles at one."""
    b = Builder()
    stele(b, -1.05, 0.1, 0.68, 1.25, 0.18, 0.05, 0, 0.1)
    stele(b, 0.05, 0.2, 0.7, 1.6, 0.2, -0.03, 2, -0.05)
    stele(b, 1.05, 0.0, 0.62, 1.0, 0.16, 0.09, 1, -0.16)
    candles(b, -1.0, -0.42, 0.0, seed=51, count=5, spread=0.24)
    candles(b, 0.4, -0.3, 0.0, seed=52, count=3, spread=0.16)
    return b, [], 0.6, {"blocks": [(-1.52, -0.2, -0.58, 0.4), (-0.42, -0.05, 0.52, 0.45), (0.62, -0.26, 1.48, 0.28)]}


def chest_tomb():
    """A knight's tomb chest: arcaded sides, a moulded lid and on it a coped
    stone with a gilt ridge."""
    b = Builder()
    b.box((-1.25, -0.65, -0.1), (1.25, 0.65, 0.16), DRESSED, bevel=0.03)
    b.box((-1.05, -0.45, 0.15), (1.05, 0.45, 0.82), WALL, bevel=0.015)
    for f, reach, n in ((Facade((0, -0.45, 0), X, -Y), 1.05, 5), (Facade((0, 0.45, 0), -X, Y), 1.05, 5), (Facade((-1.05, 0, 0), -Y, -X), 0.45, 2),
                        (Facade((1.05, 0, 0), Y, X), 0.45, 2)):
        w = 2 * reach / n
        for k in range(n):
            u = -reach + w * (k + 0.5)
            band(f, b, u, w - 0.14, 0.56, (w - 0.14) * 0.95, 0.0, 0.05, -0.02, 0.045)
            for s in (-1, 1):
                f.prism(b, rect(u + s * (w / 2 - 0.045) - 0.025, 0.16, u + s * (w / 2 - 0.045) + 0.025, 0.56), -0.02, 0.05 + 0.002 * s, DRESSED, bevel=0)
    b.box((-1.2, -0.6, 0.8), (1.2, 0.6, 0.9), DRESSED, bevel=0.025)
    b.box((-1.1, -0.5, 0.89), (1.1, 0.5, 1.0), DRESSED, bevel=0.035)
    b.solid([Vector((-0.78, y, z)) for y, z in ((-0.36, 0.99), (0.36, 0.99), (0.3, 1.08), (0.05, 1.22), (-0.05, 1.22), (-0.3, 1.08))], X * 1.76, WALL, bevel=0.015)
    b.box((-0.7, -0.03, 1.2), (0.9, 0.03, 1.24), GILT, bevel=0.008)
    candles(b, -1.0, 0.0, 1.0, seed=61, count=4, spread=0.13)
    return b, [], 0.65, {"blocks": [(-1.2, -0.6, 1.2, 0.6)]}


def chain_posts():
    """Two iron-capped stone posts with a slack chain between them."""
    b = Builder()
    for s in (-1, 1):
        x = s * 1.3
        octagon(b, (x, 0), 0.2, -0.1, 0.14, DRESSED, bevel=0.015)
        octagon(b, (x, 0), 0.13, 0.13, 0.86, DRESSED, bevel=0.012)
        octagon(b, (x, 0), 0.17, 0.85, 0.94, IRON)
        frustum(b, (x, 0), 0.15, 0.0, 0.94, 1.2, IRON, 8)
    n = 22
    pts = [Vector((-1.2 + 2.4 * k / n, 0, 0.74 - 0.36 * (1 - (2 * k / n - 1) ** 2))) for k in range(n + 1)]
    for k, (p, q) in enumerate(zip(pts, pts[1:])):
        d = (q - p) * 0.62
        m = (p + q) / 2
        side = Y if k % 2 else (q - p).normalized().cross(Y).normalized()
        for s in (-1, 1):
            rod(b, m - d + side * 0.028 * s, m + d + side * 0.028 * s, 0.011, IRON)
        for e in (-1, 1):
            rod(b, m + d * e - side * 0.036, m + d * e + side * 0.036, 0.011, IRON)
    return b, [], 0.2, {"blocks": [(-1.47, -0.17, -1.13, 0.17), (1.13, -0.17, 1.47, 0.17)]}


GROUND = {**STONE, "plaster": "plain-stone", "cloth": {"set": "yard-ground", "saturation": 0.8}, "floor": "floor-slabs",
          "copper": "floor-flags", "beam": "floor-emblem", "gilt": "plain-stone"}
# Old wood, greyed so that firelight does not turn it orange.
WOOD = {**STONE, "beam": {"set": "beam", "saturation": 0.5}}
LAMP = {role: name for role, name in STONE.items() if role != "fire"}
MINSTER_BUILDINGS.update({
    "close-ground": {"design": close_ground, "palette": "close-ground", "sets": GROUND, "wear": worn, "medallion": (BEAM, MEDALLION[0], -MEDALLION[1], MEDALLION[2]),
                     "scatter": litter, "drape": lie, "occlusion_size": 2048},
    "crag": {"design": crag, "palette": "crag", "sets": {**STONE, "plaster": "crag-rock"}, "occlusion_size": 2048},
    "rose-fountain": {"design": rose_fountain, "palette": "minster", "sets": STONE, "occlusion_size": 1024, "trims": [{"strip": "thorns", "z": (0.18, 0.42), "drum": 2.9}]},
    "close-lamp": {"design": close_lamp, "palette": "minster", "sets": LAMP, "glow": {"fire": 2.2}, "occlusion_size": 512},
    **{name: {"design": design, "palette": "minster", "sets": WOOD, "occlusion_size": 512} for name, design in (
        ("goods-pile", goods_pile), ("cask-row", cask_row), ("hand-cart", hand_cart), ("smith-bench", smith_bench), 
        ("memorials", memorials), ("chest-tomb", chest_tomb), ("chain-posts", chain_posts))},
})
