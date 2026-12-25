"""The hub's buildings and props (ADR 0195), part of
`build_procedural_building.py`: that script runs this file into its own
namespace, so everything here uses its `Builder`, `Facade`, materials and
parts, and registers designs in `MINSTER_BUILDINGS`.

The Black Minster on its crag: a twin-spired church with an open, lit nave,
the forge hall and the mirror shrine either side of it, the gatehouse at the
causeway's end, the precinct (parapets, walls and a ruined arcade) and the
close's furniture.

Blender axes: z up, the front faces -y, the ground at 0. A design returns
`(trims, [(wall_solid, cutter), ...], front, plan)`; `plan` is the collision
plan (Blender x, y): `interior` and `doors` (walkable rectangles), `blocks`
(furniture), `solids` (camera boxes, with heights) and `inserts`.
"""

SKIRT = -0.6


def mirrored(x0, y0, z0, x1, y1, z1):
    """A plan's solid to the right of the middle, and its like to the left."""
    return [(x0, y0, z0, x1, y1, z1), (-x1, y0, z0, -x0, y1, z1)]


def mirrored2(x0, y0, x1, y1):
    return [(x0, y0, x1, y1), (-x1, y0, -x0, y1)]


# ------------------------------------------------------------------- parts

def ngon(centre, r, z, n=16, phase=0.5):
    return [Vector((centre[0] + r * math.cos(2 * math.pi * (k + phase) / n),
                    centre[1] + r * math.sin(2 * math.pi * (k + phase) / n), z)) for k in range(n)]


def frustum(b, centre, r0, r1, z0, z1, material, n=16, phase=0.5):
    """A tapering n-sided solid (r1 = 0: a cone)."""
    bm = b.bm
    b.count += 1
    low = [bm.verts.new(p) for p in ngon(centre, r0, z0, n, phase)]
    if r1 <= 0:
        tip = bm.verts.new(Vector((centre[0], centre[1], z1)))
        faces = [bm.faces.new(low[::-1])] + [bm.faces.new((low[i], low[(i + 1) % n], tip)) for i in range(n)]
    else:
        high = [bm.verts.new(p) for p in ngon(centre, r1, z1, n, phase)]
        faces = [bm.faces.new(low[::-1]), bm.faces.new(high)]
        faces += [bm.faces.new((low[i], low[(i + 1) % n], high[(i + 1) % n], high[i])) for i in range(n)]
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    b.tag(faces, material)


def round_face(r, k, n=16, centre=(0.0, 0.0)):
    """The facade of the k-th face of an n-sided round solid about `centre`
    (vertices at half steps): u along it, seen from outside, t out."""
    theta = 2 * math.pi * (k + 1) / n
    normal = Vector((math.cos(theta), math.sin(theta), 0))
    return Facade(Vector((centre[0], centre[1], 0)) + normal * r * math.cos(math.pi / n),
                  Vector((-math.sin(theta), math.cos(theta), 0)), normal)


def finial(b, x, y, z, s=1.0, material=GILT):
    """A collar, a ball and a spike."""
    octagon(b, (x, y), 0.10 * s, z - 0.12 * s, z + 0.05 * s, material)
    frustum(b, (x, y), 0.06 * s, 0.17 * s, z + 0.05 * s, z + 0.19 * s, material, 8)
    frustum(b, (x, y), 0.17 * s, 0.05 * s, z + 0.19 * s, z + 0.33 * s, material, 8)
    frustum(b, (x, y), 0.055 * s, 0.0, z + 0.32 * s, z + 1.0 * s, material, 6)


def crocket(b, at, out, s=0.2, material=DRESSED):
    """A leaf bud growing out of an edge: a stem and a curled tip."""
    out = Vector(out).normalized()
    side = out.cross(Z).normalized() if abs(out.z) < 0.95 else X
    up = side.cross(out).normalized()
    at = Vector(at)
    section = [(-0.25, -0.3), (0.55, -0.12), (1.0, 0.25), (0.75, 0.72), (0.35, 0.42), (-0.25, 0.4)]
    b.solid([at + out * u * s + up * v * s - side * 0.32 * s for u, v in section], side * 0.64 * s, material, bevel=0)


def ring_stone(f, b, u0, zc, r0, r1, t0, t1, material=DRESSED, n=24, a0=0.0, a1=2 * math.pi, bevel=0.0):
    """A ring (or an arc of one) lying in a wall's plane, in n blocks."""
    for j in range(n):
        p, q = a0 + (a1 - a0) * j / n, a0 + (a1 - a0) * (j + 1) / n
        outline = [(u0 + r * math.cos(a), zc + r * math.sin(a)) for r, a in ((r0, p), (r1, p), (r1, q), (r0, q))]
        f.prism(b, outline, t0, t1, material, bevel=bevel)


def bar(f, b, p, q, half, t0, t1, material=DRESSED, bevel=0.0):
    """A straight bar in a wall's plane from p to q (u, z)."""
    d = Vector((q[0] - p[0], q[1] - p[1])).normalized()
    s = (-d.y * half, d.x * half)
    f.prism(b, [(p[0] - s[0], p[1] - s[1]), (q[0] - s[0], q[1] - s[1]), (q[0] + s[0], q[1] + s[1]), (p[0] + s[0], p[1] + s[1])],
            t0, t1, material, bevel=bevel)


def rose(f, b, cut, u0, zc, r, T, petals=12):
    """A great wheel window: moulded rings round the set's rose, `petals`
    spokes of stone over it (0: none)."""
    circle = lambda radius, n=48: [(u0 + radius * math.cos(2 * math.pi * i / n), zc + radius * math.sin(2 * math.pi * i / n)) for i in range(n)]
    f.prism(cut, circle(r + 0.36), -T - 0.2, 0.5, WALL, bevel=0)
    ring_stone(f, b, u0, zc, r, r + 0.2, -T - 0.04, -0.12, n=36, bevel=0.012)
    ring_stone(f, b, u0, zc, r + 0.2, r + 0.38, -T - 0.05, 0.05, n=36, bevel=0.012)
    ring_stone(f, b, u0, zc, r + 0.38, r + 0.5, -0.1, 0.2, n=36, bevel=0.015)
    ring_stone(f, b, u0, zc, r + 0.02, r + 0.09, -0.2, 0.0, GILT, n=48)
    f.prism(b, circle(r + 0.02), -0.56, -0.5, GLASS, bevel=0)
    if petals:
        # The glass is a painted wheel, tracery and all; stone bars over its
        # own give it depth.
        a, z = -0.52, -0.36
        step = 2 * math.pi / petals
        ring_stone(f, b, u0, zc, 0.245 * r, 0.285 * r, a, z + 0.03, n=30)
        for k in range(petals):
            t = (k + 0.5) * step
            c, w = math.cos(t), math.sin(t)
            bar(f, b, (u0 + 0.28 * r * c, zc + 0.28 * r * w), (u0 + 0.7 * r * c, zc + 0.7 * r * w), 0.02 * r, a + 0.004, z)


def light(f, b, cut, u0, w, z, spring, R, T, lights=1, d=0.24, hooded=True, glazed=True, blind=False):
    """A traceried window through a wall T thick: a splayed reveal, jamb
    stones and voussoirs, a sill, a hood, `lights` lancets under a foiled
    ring, and glass. `blind` leaves the wall behind it solid."""
    back = -0.5 if blind else -T - 0.2
    f.prism(cut, shifted(arch_outline(w, z - 0.2, spring, R, d), u0), back, 0.5, WALL, bevel=0)
    lining(f, b, u0, w, z - 0.03, spring, R, 0.0, d + 0.02, -0.5 if blind else -T - 0.04, 0.05, long=0.12)
    f.profile(b, [(-0.5 if blind else -T - 0.06, z - 0.22), (0.13, z - 0.22), (0.13, z - 0.07), (0.0, z), (-0.5 if blind else -T - 0.06, z)],
              u0 - w / 2 - d - 0.1, u0 + w / 2 + d + 0.1, DRESSED)
    if hooded:
        hood(f, b, u0, w, spring, R, d + 0.03, d + 0.15)
    if glazed:
        if lights == 1:
            f.prism(b, shifted(arch_outline(w, z - 0.03, spring, R, 0.02), u0), -0.42, -0.37, GLASS, bevel=0)
        else:
            # A pane a light, so each wears a whole design; what stands past
            # the arch is inside the wall.
            for k in range(lights):
                u = u0 - w / 2 + w * k / lights
                f.prism(b, rect(u, z - 0.03, u + w / lights, apex(w, spring, R) + 0.02), -0.42, -0.37, GLASS, bevel=0)
    a, t = -0.5, -0.2
    if lights == 1:
        return
    m = 0.1
    lw = (w - m * (lights - 1)) / lights
    low = spring - 0.15 * w
    for k in range(lights):
        u = u0 - w / 2 + lw / 2 + k * (lw + m)
        band(f, b, u, lw, low, lw, -0.02, 0.07, a, t)
        if k:
            f.prism(b, rect(u - lw / 2 - m, z - 0.03, u - lw / 2, low + 0.25), a + 0.004, t + 0.02, DRESSED, bevel=0.01)
            top = low + lw
            f.prism(b, rect(u - lw / 2 - m * 0.7, low + 0.2, u - lw / 2 - m * 0.3, top), a + 0.02, t - 0.01, DRESSED, bevel=0)
    crown = apex(lw, low, lw) + 0.07
    head = apex(w, spring, R)
    zc = crown + (head - crown) * 0.42
    radius = max(0.1, min(zc - crown, half_width(w, spring, R, zc) - 0.05, (head - zc) * 0.72))
    ring_stone(f, b, u0, zc, radius - 0.09, radius, a + 0.008, t + 0.01, n=18)
    foils = 6 if lights > 2 else 4
    for q in range(foils):
        w0 = q * 2 * math.pi / foils + math.pi / foils
        rr = radius * (0.5 if foils == 6 else 0.46)
        ring_stone(f, b, u0 + rr * math.cos(w0), zc + rr * math.sin(w0), radius * 0.2, radius * 0.3, a + 0.03, t - 0.02, n=8)


def great_light(f, b, cut, w, z, T):
    """The window behind the altar: one picture over the whole of it (the
    glass set's `great`), its stone drawn round the picture's own medallion."""
    # The picture's arch and medallion, in shares of its width.
    spring, R, zc, radius = z + 1.19 * w, 0.673 * w, z + 1.143 * w, 0.368 * w
    light(f, b, cut, 0, w, z, spring, R, T, d=0.3, glazed=False)
    f.prism(b, arch_outline(w, z, spring, R, 0.0, steps=16), -0.42, -0.37, GLASS, bevel=0)
    a, t = -0.5, -0.2
    ring_stone(f, b, 0, zc, radius - 0.02, radius + 0.1, a, t, n=40)
    ring_stone(f, b, 0, zc, radius - 0.05, radius - 0.01, a + 0.03, t - 0.05, GILT, n=40)
    foot = lambda u: zc - math.sqrt((radius + 0.05) ** 2 - u * u)
    for s in (-1, 1):
        u = s * w / 6
        f.prism(b, rect(u - 0.055, z - 0.03, u + 0.055, foot(u)), a + 0.004, t - 0.01, DRESSED, bevel=0.01)
        f.prism(b, rect(min(s * (radius + 0.06), s * w / 2), zc - 0.05, max(s * (radius + 0.06), s * w / 2), zc + 0.05), a + 0.006, t - 0.02, DRESSED, bevel=0)
    f.prism(b, rect(-0.05, zc + radius + 0.06, 0.05, apex(w, spring, R)), a + 0.004, t - 0.01, DRESSED, bevel=0)
    # Saddle bars.
    for k in range(1, 4):
        at = z + (foot(0) - z) * k / 3.6
        f.prism(b, rect(-w / 2, at - 0.016, w / 2, at + 0.016), -0.366, -0.33, IRON, bevel=0)


def louvres(f, b, cut, u0, w, z, spring, R, d=0.2):
    """A tall louvred bell opening."""
    f.prism(cut, shifted(arch_outline(w, z - 0.2, spring, R, d), u0), -0.75, 0.5, WALL, bevel=0)
    lining(f, b, u0, w, z - 0.03, spring, R, 0.0, d + 0.02, -0.65, 0.05, long=0.0)
    top = z + 0.12
    while True:
        half = half_width(w, spring, R, top) + 0.02
        if half < 0.12:
            break
        f.profile(b, [(-0.52, top), (-0.2, top - 0.22), (-0.2, top - 0.27), (-0.52, top - 0.05)], u0 - half, u0 + half, SLATE, bevel=0)
        top += 0.27


def shaft(b, x, y, r, z0, z1, gilt=True):
    """An engaged column: moulded base, shaft and bell capital."""
    octagon(b, (x, y), r * 1.7, z0, z0 + 0.16, DRESSED, bevel=0.012)
    frustum(b, (x, y), r * 1.55, r * 1.08, z0 + 0.16, z0 + 0.34, DRESSED, 8)
    octagon(b, (x, y), r, z0 + 0.33, z1 - 0.32, DRESSED)
    frustum(b, (x, y), r * 1.02, r * 1.75, z1 - 0.34, z1 - 0.1, GILT if gilt else DRESSED, 8)
    octagon(b, (x, y), r * 1.95, z1 - 0.1, z1, DRESSED, bevel=0.012)


def gablet(f, b, u0, half, z0, z1, t0, t1, wide=0.18, crockets=5, tip=0.8):
    """A steep open gable standing on a wall: two raking mouldings under a
    gilt fillet, crockets up them and a finial."""
    slope = Vector((half, z1 - z0)).normalized()
    out = Vector((-slope.y, slope.x))
    for s in (-1, 1):
        p, q = Vector((u0 + s * half, z0)), Vector((u0, z1))
        n = Vector((s * abs(out.x), abs(out.y))) * wide
        f.prism(b, [tuple(p), tuple(p + n), (u0, z1 + wide / abs(out.y)), tuple(q)], t0, t1 - (0.004 if s > 0 else 0), DRESSED, bevel=0.015)
        g = Vector((s * abs(out.x), abs(out.y))) * (wide * 0.42)
        h = Vector((s * abs(out.x), abs(out.y))) * (wide * 0.62)
        f.prism(b, [tuple(p + g), tuple(p + h), (u0, z1 + wide * 0.62 / abs(out.y)), (u0, z1 + wide * 0.42 / abs(out.y))], t1 - 0.03, t1 + 0.014, GILT, bevel=0)
        for k in range(crockets):
            c = p + (q - p) * ((k + 0.6) / crockets) + n * 0.95
            direction = f.right * (s * abs(out.x)) + Z * abs(out.y)
            crocket(b, f.at(c.x, c.y, (t0 + t1) / 2), direction, 0.17)
    p = f.at(u0, z1 + wide / abs(out.y) + 0.04, (t0 + t1) / 2)
    finial(b, p.x, p.y, p.z, tip)


def spire(b, x, y, r, z0, z1, ribs=True, material=WALL):
    """An octagonal stone spire: ribs up its edges with crockets, bands and
    a gilt finial."""
    n = 8
    frustum(b, (x, y), r, 0.09, z0, z1, material, n)
    height = z1 - z0
    for k in range(n):
        a = 2 * math.pi * (k + 0.5) / n
        d = Vector((math.cos(a), math.sin(a), 0))
        p0, p1 = Vector((x, y, z0)) + d * r, Vector((x, y, z1)) + d * 0.09
        if ribs:
            rod(b, p0, p1, 0.055, DRESSED)
            for j in range(1, 9):
                at = p0 + (p1 - p0) * (j / 9.5)
                crocket(b, at + d * 0.03, d + Z * 0.35, 0.2 - 0.008 * j)
    for share in (0.3, 0.58, 0.8):
        rr = r + (0.09 - r) * share
        frustum(b, (x, y), rr + 0.07, rr + 0.05, z0 + height * share, z0 + height * share + 0.16, DRESSED, n)
    finial(b, x, y, z1, 1.35)


def crown(b, x, y, half, z, spike=1.7, base=0.24):
    """A pinnacle at each corner of a square."""
    for k, (sx, sy) in enumerate(((-1, -1), (1, -1), (1, 1), (-1, 1))):
        pinnacle(b, Vector((x + sx * half, y + sy * half, z - 0.004 * k)), base, 0.75, spike)


def drop(f, b, u0, width, top, t=0.0, banner=1):
    """A hanging banner on an iron rod: the close's flame in its ring of
    thorns, as long as the cloth is drawn."""
    h = width / 2
    rod(b, f.at(u0 - h - 0.14, top, t + 0.16), f.at(u0 + h + 0.14, top, t + 0.16), 0.03, IRON)
    for s in (-1, 1):
        rod(b, f.at(u0 + s * (h + 0.06), top, t - 0.05), f.at(u0 + s * (h + 0.06), top, t + 0.16), 0.022, IRON)
    # Rings carry the cloth on the rod.
    for k in range(6):
        u = u0 - h + 0.06 + (width - 0.12) * k / 5
        f.prism(b, rect(u - 0.022, top - 0.05, u + 0.022, top + 0.045), t + 0.115, t + 0.205, IRON, bevel=0)
    HANGINGS.append((f"banner-{banner}", f.at(u0 - h, top - 0.02, t + 0.165), f.right, f.normal, width))


def ember_bed(b, x, y, z, r, rise, lumps, seed=5):
    """A low heap of burning coals, with a few lumps standing out of it."""
    from mathutils import noise as mnoise
    rng = random.Random(seed)
    rings, sides = 5, 20
    b.count += 1

    def at(i, k):
        d = r * i / rings
        a = 2 * math.pi * k / sides
        px, py = x + d * math.cos(a), y + d * math.sin(a)
        bump = mnoise.noise(Vector((px * 7, py * 7, seed))) * 0.03 * (i < rings)
        return b.bm.verts.new((px, py, z + rise * (1 - (i / rings) ** 2) + bump))

    top = at(0, 0)
    loops = [[at(i, k) for k in range(sides)] for i in range(1, rings + 1)]
    faces = [b.bm.faces.new((top, loops[0][k], loops[0][(k + 1) % sides])) for k in range(sides)]
    for lo, hi in zip(loops, loops[1:]):
        faces += [b.bm.faces.new((lo[k], hi[k], hi[(k + 1) % sides], lo[(k + 1) % sides])) for k in range(sides)]
    for face in faces:
        face.normal_update()
        if face.normal.z < 0:
            face.normal_flip()
        face.smooth = True
    b.tag(faces, FIRE)
    for k in range(lumps):
        a, d = k * 2.4, r * 0.8 * math.sqrt((k + 0.5) / lumps)
        coal(b, rng, (x + d * math.cos(a), y + d * math.sin(a), z + rise * (1 - (d / r) ** 2) + 0.01), rng.uniform(0.05, 0.085))


def coal(b, rng, at, r):
    """A lump of burning coal: a broken, flattened stone."""
    b.count += 1
    made = bmesh.ops.create_icosphere(b.bm, subdivisions=1, radius=r)["verts"]
    turn = Matrix.Rotation(rng.uniform(0, 6.28), 3, "Z") @ Matrix.Rotation(rng.uniform(-0.5, 0.5), 3, "X")
    for v in made:
        v.co *= rng.uniform(0.72, 1.22)
        v.co.z *= 0.72
        v.co = turn @ v.co + Vector(at)
    faces = list(dict.fromkeys(face for v in made for face in v.link_faces))
    bmesh.ops.recalc_face_normals(b.bm, faces=faces)
    b.tag(faces, FIRE)


def quatrefoil(f, b, u0, zc, r, t0, t1):
    """A pierced quatrefoil in a round frame."""
    ring_stone(f, b, u0, zc, r * 0.86, r, t0, t1, n=16)
    for q in range(4):
        w = q * math.pi / 2 + math.pi / 4
        ring_stone(f, b, u0 + 0.45 * r * math.cos(w), zc + 0.45 * r * math.sin(w), r * 0.3, r * 0.42, t0 + 0.02, t1 - 0.02 - 0.003 * q, n=10)


def candles(b, x, y, z, seed=1, count=5, spread=0.26):
    """A cluster of half-burnt candles; three of them burn."""
    rng = random.Random(seed)
    for k in range(count):
        a, d = k * 2.4 + rng.random(), spread * (0.25 + 0.75 * rng.random()) * (0 if k == 0 else 1)
        h, r = rng.uniform(0.1, 0.32), rng.uniform(0.025, 0.042)
        cx, cy = x + d * math.cos(a), y + d * math.sin(a)
        frustum(b, (cx, cy), r, r * 0.9, z - 0.01, z + h, PLASTER, 7)
        if k < 3:
            effect("candle", (cx, cy, z + h), 0.085)


def candelabrum(b, x, y, h=1.7):
    """A standing iron candle-tree: a foot, a twisted stem, five arms."""
    for k in range(3):
        a = 2 * math.pi * k / 3
        rod(b, Vector((x, y, 0.22)), Vector((x + 0.3 * math.cos(a), y + 0.3 * math.sin(a), 0.02)), 0.022, IRON)
    rod(b, Vector((x, y, 0.15)), Vector((x, y, h)), 0.028, IRON)
    octagon(b, (x, y), 0.065, h * 0.55, h * 0.55 + 0.09, GILT)
    for k in range(5):
        if k == 4:
            px, py, pz = x, y, h
        else:
            a = math.pi / 2 * k + 0.4
            px, py, pz = x + 0.3 * math.cos(a), y + 0.3 * math.sin(a), h - 0.12
            rod(b, Vector((x, y, h - 0.34)), Vector((px, py, pz)), 0.016, IRON)
        octagon(b, (px, py), 0.055, pz, pz + 0.03, IRON)
        frustum(b, (px, py), 0.028, 0.025, pz + 0.03, pz + 0.2, PLASTER, 7)
        effect("candle", (px, py, pz + 0.2), 0.08)


def fire_bowl(b, x, y, z, r, coals=True):
    """An iron fire bowl with spikes and a heaped bed of coals."""
    frustum(b, (x, y), r * 0.45, r, z, z + r * 0.55, IRON, 12)
    frustum(b, (x, y), r * 1.06, r * 1.06, z + r * 0.5, z + r * 0.64, IRON, 12)
    for k in range(6):
        a = math.pi / 3 * k
        c, s = math.cos(a), math.sin(a)
        rod(b, Vector((x + r * 1.02 * c, y + r * 1.02 * s, z + r * 0.3)), Vector((x + r * 1.16 * c, y + r * 1.16 * s, z + r * 0.98)), 0.024, IRON)
    if coals:
        ember_bed(b, x, y, z + r * 0.56, r * 0.97, r * 0.26, 9)
        effect("fire", (x, y, z + r * 0.72), r * 1.45)


# ------------------------------------------------------------- the minster

# Front face of the towers at y = 0. Heights are set by the arrival view: at
# the game's own field of view the spires' tips stand inside the picture.
TOWER_X, TOWER_R = 7.9, 2.65
TOWER_Y = 2.65
TOWER_EAVE = 14.4
SPIRE_TIP = 23.7
NAVE_W, NAVE_T = 5.3, 0.9
FACE_Y, FRONT_T = 0.75, 1.6
NAVE_BACK = 23.4
NAVE_EAVE = 12.9
NAVE_PITCH = 55.0
AISLE_W, AISLE_EAVE = 9.0, 5.4
BAYS = [8.4, 12.2, 16.0, 19.8]


def nave_roof(x):
    return NAVE_EAVE + 0.25 + (NAVE_W + 0.35 - abs(x)) * math.tan(math.radians(NAVE_PITCH))


def slope_courses(b, a, c, along, length, course, material=SLATE):
    """Slate courses on one slope from eave point `a` up to `c`, running
    `length` along `along`: a wedge a course, its lower edge lifted."""
    up = (c - a)
    n = max(1, round(up.length / course))
    out = along.cross(up).normalized()
    if out.z < 0:
        out = -out
    for k in range(n):
        p, q = a + up * (k / n), a + up * ((k + 1) / n)
        b.solid([p - out * 0.02, q - out * 0.02, q + out * 0.012, p + out * 0.05], along * length, material, bevel=0)


def black_minster():
    b = Builder()
    cut_front, cut_sides, cut_back = Builder(600000), Builder(610000), Builder(620000)
    front = Facade((0, FACE_Y, 0), X, -Y)

    # --- the towers
    solids = []
    for side, sx in ((0, -1), (1, 1)):
        cx = sx * TOWER_X
        tower, cut = Builder(200000 + 10000 * side), Builder(630000 + 10000 * side)
        tower.box((cx - TOWER_R, 0, SKIRT), (cx + TOWER_R, 2 * TOWER_R, TOWER_EAVE), WALL, bevel=0)
        solids.append((tower, cut))
        faces = {
            "front": Facade((cx, 0, 0), X, -Y),
            "outer": Facade((cx + sx * TOWER_R, TOWER_Y, 0), Y * sx, X * sx),
            "inner": Facade((cx - sx * TOWER_R, TOWER_Y, 0), Y * -sx, X * -sx),
            "back": Facade((cx, 2 * TOWER_R, 0), -X, Y),
        }
        path = [(cx - TOWER_R, 0), (cx + TOWER_R, 0), (cx + TOWER_R, 2 * TOWER_R), (cx - TOWER_R, 2 * TOWER_R)]
        b.ring(path, [(-0.05, SKIRT), (0.2, SKIRT), (0.2, 0.5), (0.08, 0.72), (0.08, 0.95), (0.0, 1.05), (-0.05, 1.05)], DRESSED)
        b.ring(path, [(-0.05, 4.82), (0.13, 4.82), (0.13, 5.24), (0.0, 5.38), (-0.05, 5.38)], DRESSED)
        for z in (9.7,):
            b.ring(path, [(-0.05, z - 0.14), (0.05, z - 0.14), (0.17, z - 0.04), (0.17, z + 0.06), (0.0, z + 0.2), (-0.05, z + 0.2)], DRESSED)
        b.ring(path, [(-0.05, 13.6), (0.06, 13.6), (0.12, 13.9), (0.3, 14.1), (0.3, 14.4), (-0.05, 14.4)], DRESSED)
        for name, f in faces.items():
            outside = name in ("front", "outer")
            # Clasping buttresses at the corners, stepping back twice.
            if name in ("front", "outer"):
                for u in (-TOWER_R + 0.42, TOWER_R - 0.42):
                    f.profile(b, [(-0.05, SKIRT), (0.62, SKIRT), (0.62, 4.6), (0.42, 5.1), (0.42, 9.3), (0.24, 9.8), (0.24, 12.9), (-0.05, 13.45)],
                              u - 0.36, u + 0.36, WALL, bevel=0.018)
                    for z, d0, d1 in ((4.6, 0.62, 0.42), (9.3, 0.42, 0.24)):
                        f.profile(b, [(d1 - 0.02, z + 0.53), (d0 + 0.05, z - 0.02), (d0 + 0.05, z - 0.12), (d1 - 0.02, z + 0.38)], u - 0.4, u + 0.4, DRESSED, bevel=0.012)
                    gab = f.at(u, 0, 0.44)
            if name == "front":
                light(f, b, cut, 0, 1.5, 6.1, 7.85, 1.5, 0.6, lights=2, blind=True)
            if name == "outer":
                light(f, b, cut, 0, 1.0, 1.9, 3.3, 1.0, 0.6, blind=True)
                light(f, b, cut, 0, 1.5, 6.1, 7.85, 1.5, 0.6, lights=2, blind=True)
            for u in (-0.72, 0.72):
                louvres(f, b, cut, u, 0.82, 10.6, 12.15, 0.9)
            corbels(f, b, -TOWER_R + 0.05, TOWER_R - 0.05, 13.62, 0.44, out=0.12, height=0.26, width=0.2)
        # The level behind the banner: a blind arcade.
        drop(faces["front"], b, 0, 1.42, 4.74, t=0.02)
        # Parapet: pierced quatrefoils between corner pinnacles.
        for name, f in faces.items():
            reach = TOWER_R + 0.12
            wide = name in ("front", "back")
            end = reach if wide else reach - 0.3
            f.profile(b, [(-0.18, 14.38), (0.12, 14.38), (0.12, 14.56), (-0.18, 14.56)], -end, end, DRESSED, bevel=0.01)
            f.profile(b, [(-0.2, 15.12), (0.14, 15.12), (0.14, 15.24), (-0.03, 15.32), (-0.2, 15.24)], -end + 0.004, end - 0.004, DRESSED, bevel=0.01)
            for k in range(6):
                quatrefoil(f, b, -1.98 + 0.79 * k, 14.84, 0.31, -0.13, 0.07)
                if k:
                    f.prism(b, rect(-1.98 + 0.79 * k - 0.45, 14.54, -1.98 + 0.79 * k - 0.34, 15.14), -0.12, 0.06, DRESSED, bevel=0)
        crown(b, cx, TOWER_Y, TOWER_R - 0.1, 14.4, spike=1.75, base=0.27)
        octagon(b, (cx, TOWER_Y), 2.36, 14.3, 15.0, DRESSED)
        spire(b, cx, TOWER_Y, 2.2, 15.0, SPIRE_TIP)
        # Lucarnes: small gabled lights at the spire's foot.
        for k in range(1, 8, 2):
            f = round_face(2.2, k, 8, (cx, TOWER_Y))
            f = Facade(f.origin - f.normal * 0.12, f.right, f.normal)
            f.prism(b, [(-0.36, 15.0), (0.36, 15.0), (0.36, 16.35), (0, 17.15), (-0.36, 16.35)], -0.9, 0.0, WALL, bevel=0.01)
            band(f, b, 0, 0.36, 16.1, 0.4, 0.0, 0.09, -0.02, 0.05)
            f.prism(b, arch_outline(0.36, 15.35, 16.1, 0.4), -0.03, 0.02, GLASS, bevel=0)
            gablet(f, b, 0, 0.44, 16.3, 17.2, -0.1, 0.1, wide=0.1, crockets=2, tip=0.4)

    # The nave's light: out through the door onto the steps, and down its length.
    effect("lamp", (0, -0.7, 3.1), 1.3)
    for y in (6.5, 13.0):
        effect("lamp", (0, y, 5.2), 0.4)

    # --- the west front
    face = Builder(300000)
    face.box((-NAVE_W, FACE_Y, SKIRT), (NAVE_W, FACE_Y + FRONT_T, NAVE_EAVE), WALL, bevel=0)
    solids.append((face, cut_front))
    pw, pz, pR = 3.8, 2.7, 2.9
    # The great door: five receding orders, each a ring of voussoirs with a
    # gilt fillet, standing on shafts.
    for k in range(4):
        depth = -FRONT_T - 0.2 if k == 0 else -FRONT_T + 0.36 * k
        front.prism(cut_front, arch_outline(pw, SKIRT - 0.1, pz, pR, 0.02 + 0.3 * (k + 1), steps=12), depth, 0.5, WALL, bevel=0)
    for k in range(4):
        d0, d1 = 0.3 * k, 0.3 * (k + 1) + 0.02
        t1 = -FRONT_T + 0.36 * (k + 1) + (0.12 if k == 3 else 0)
        lining(front, b, 0, pw, -0.05, pz, pR, d0, d1, -FRONT_T - 0.05 + 0.36 * k - (0.03 if k else 0), t1, long=0.0)
        band(front, b, 0, pw, pz, pR, d0 + 0.02, d0 + 0.09, t1 - 0.03, t1 + 0.03, GILT if k % 2 == 0 else DRESSED)
        if k:
            for s in (-1, 1):
                p = front.at(s * (pw / 2 + d0 - 0.04), 0, t1 - 0.36 + 0.02)
                shaft(b, p.x, p.y, 0.085, -0.02, pz + 0.02, gilt=True)
    hood(front, b, 0, pw, pz, pR, 1.24, 1.42, drop=0.2, t1=0.24)
    gablet(front, b, 0, 3.15, 3.4, 8.0, 0.0, 0.34, wide=0.3, crockets=9, tip=0.9)
    quatrefoil(front, b, 0, 6.72, 0.3, -0.05, 0.1)
    for s in (-1, 1):
        # Pinnacled piers carrying the gable's feet.
        p = front.at(s * 3.3, 0, 0.2)
        b.box((p.x - 0.32, p.y - 0.3, SKIRT), (p.x + 0.32, p.y + 0.3, 3.5), DRESSED, bevel=0.02)
        pinnacle(b, Vector((p.x, p.y, 3.5)), 0.24, 0.9, 1.4)
        niche = front.at(s * 4.4, 0, 0)
        light(front, b, cut_front, s * 4.42, 0.7, 1.5, 3.6, 0.75, 0.9, blind=True, glazed=True)
    rose(front, b, cut_front, 0, 10.05, 2.05, FRONT_T)
    # A band of small arches under the rose's shoulders, a string over it.
    front.profile(b, [(-0.05, 12.6), (0.14, 12.6), (0.14, 13.06), (0.0, 13.18), (-0.05, 13.18)], -NAVE_W, NAVE_W, DRESSED)
    # The gable: coped, crocketed, with a small wheel in it.
    peak = nave_roof(0) + 0.35
    gable, cut_gable = Builder(310000), Builder(650000)
    foot = nave_roof(NAVE_W) + 0.35
    gable.solid([Vector((x, FACE_Y + 0.02, z)) for x, z in ((-NAVE_W, NAVE_EAVE), (NAVE_W, NAVE_EAVE), (NAVE_W, foot), (0, peak), (-NAVE_W, foot))], Y * 0.85, WALL, bevel=0)
    solids.append((gable, cut_gable))
    gf = Facade((0, FACE_Y + 0.02, 0), X, -Y)
    rose(gf, b, cut_gable, 0, 15.45, 0.95, 0.85, petals=0)
    gablet(gf, b, 0, NAVE_W + 0.12, foot - 0.12, peak - 0.05, -0.92, 0.16, wide=0.24, crockets=11, tip=1.2)
    for s in (-1, 1):
        for k in range(3):
            u = s * (2.1 + 0.75 * k)
            top = nave_roof(u) - 0.75
            band(gf, b, u, 0.5, top - 0.5, 0.5, 0.0, 0.1, -0.05, 0.08)
            bar(gf, b, (u - 0.3, 13.2), (u - 0.3, top - 0.5), 0.05, -0.05, 0.08)
            bar(gf, b, (u + 0.3, 13.2), (u + 0.3, top - 0.5), 0.05, -0.05, 0.076)

    # Door leaves folded back against the front wall, inside.
    inside = Facade((0, FACE_Y + FRONT_T, 0), -X, Y)
    for s in (-1, 1):
        c = s * (pw / 2 + 0.12 + pw / 4)
        half = [(u, z) for u, z in arch_outline(pw, 0.02, pz, pR, 0.0, steps=12) if u <= 0.001]
        leaf = [(c - s * (u + pw / 4), z) for u, z in half] + [(c - s * pw / 4, 0.02)]
        inside.prism(b, leaf, 0.06, 0.16, DOOR, bevel=0.01)
        for z in (0.5, 1.7, 2.9):
            inside.prism(b, rect(c - pw / 4 + 0.04, z, c + pw / 4 - 0.04, z + 0.1), 0.15, 0.19, IRON, bevel=0.006)

    # --- the nave's shell
    left = Facade((-NAVE_W, 0, 0), -Y, -X)
    right = Facade((NAVE_W, 0, 0), Y, X)
    back = Facade((0, NAVE_BACK, 0), -X, Y)
    y0 = FACE_Y + FRONT_T
    for k, (x0, x1) in enumerate(((-NAVE_W, -NAVE_W + NAVE_T), (NAVE_W - NAVE_T, NAVE_W))):
        wall = Builder(320000 + 10000 * k)
        wall.box((x0, y0, SKIRT), (x1, NAVE_BACK, NAVE_EAVE), WALL, bevel=0)
        solids.append((wall, cut_sides if k == 0 else None))
    cut_right = Builder(660000)
    solids[-1] = (solids[-1][0], cut_right)
    end = Builder(340000)
    end.box((-NAVE_W + NAVE_T, NAVE_BACK - NAVE_T, SKIRT), (NAVE_W - NAVE_T, NAVE_BACK, NAVE_EAVE), WALL, bevel=0)
    solids.append((end, cut_back))
    egable = Builder(350000)
    egable.solid([Vector((x, NAVE_BACK - 0.02, z)) for x, z in ((-NAVE_W, NAVE_EAVE), (NAVE_W, NAVE_EAVE), (NAVE_W, foot), (0, peak), (-NAVE_W, foot))], Y * -0.8, WALL, bevel=0)
    solids.append((egable, None))
    gablet(Facade((0, NAVE_BACK - 0.02, 0), -X, Y), b, 0, NAVE_W + 0.12, foot - 0.12, peak - 0.05, -0.86, 0.14, wide=0.24, crockets=8, tip=1.1)
    # The great window behind the altar.
    great_light(back, b, cut_back, 4.4, 4.0, NAVE_T)
    # Clerestory, aisles, buttresses and flyers.
    for f, cut, s in ((left, cut_sides, -1), (right, cut_right, 1)):
        for y in (6.6, 10.3, 14.1, 17.9, 21.3):
            light(f, b, cut, s * y, 1.5, 8.1, 10.4, 1.6, NAVE_T, lights=2)
        f.profile(b, [(-0.05, 12.5), (0.06, 12.5), (0.24, 12.68), (0.24, 12.88), (-0.05, 12.88)], *sorted((s * 5.32, s * (NAVE_BACK + 0.2))), DRESSED)
        aisle = Builder(360000 + (0 if s < 0 else 10000))
        cut_aisle = Builder(670000 + (0 if s < 0 else 10000))
        ax = s * AISLE_W
        aisle.box((min(s * (NAVE_W - 0.02), ax), 5.32, SKIRT), (max(s * (NAVE_W - 0.02), ax), 22.2, AISLE_EAVE), WALL, bevel=0)
        solids.append((aisle, cut_aisle))
        af = Facade((ax, 0, 0), Y * s, X * s)
        for y in (6.6, 10.3, 14.1, 17.9):
            light(af, b, cut_aisle, s * y, 1.4, 1.7, 3.3, 1.5, 0.6, lights=2, blind=True)
        af.profile(b, [(-0.05, SKIRT), (0.14, SKIRT), (0.14, 0.7), (0.0, 0.9), (-0.05, 0.9)], *sorted((s * 5.3, s * 22.3)), DRESSED)
        # Lean-to roof up to the clerestory's sill.
        eave = Vector((s * (AISLE_W + 0.3), 5.33, AISLE_EAVE + 0.02))
        high = Vector((s * (NAVE_W - 0.03), 5.33, 7.65))
        b.solid([eave, eave + Z * 0.14, high, Vector((high.x, 5.33, AISLE_EAVE - 0.05))], Y * 16.9, WALL, bevel=0)
        slope_courses(b, eave + Z * 0.15, high + Z * 0.02, Y, 16.95, 0.34)
        for y in BAYS + [22.2]:
            bf = Facade((ax, y, 0), Y * s, X * s)
            bf.profile(b, [(-0.05, SKIRT), (1.25, SKIRT), (1.25, 3.2), (0.95, 3.8), (0.95, 7.6), (-0.05, 7.6)], -0.4, 0.4, WALL, bevel=0.02)
            bf.profile(b, [(0.93, 3.84), (1.3, 3.18), (1.3, 3.06), (0.93, 3.68)], -0.44, 0.44, DRESSED, bevel=0.012)
            bf.profile(b, [(-0.1, 7.58), (1.0, 7.58), (1.0, 7.72), (-0.1, 7.72)], -0.45, 0.45, DRESSED, bevel=0.012)
            p = bf.at(0, 7.72, 0.45)
            pinnacle(b, p, 0.3, 1.0, 1.9)
            # The flyer: a rising quarter arch from the buttress to the wall.
            x0, x1 = s * (AISLE_W + 0.05), s * (NAVE_W - 0.02)
            under = [(x0 + (x1 - x0) * t, 6.9 + 3.9 * math.sin(t * math.pi / 2) ** 0.9) for t in linspace(0, 1, 9)]
            over = [(x1, 11.75), (x0, 7.75)]
            b.solid([Vector((x, y - 0.21, z)) for x, z in under + over], Y * 0.42, WALL, bevel=0.012)
            b.solid([Vector((x, y - 0.27, z)) for x, z in ((x0, 7.72), (x1, 11.72), (x1, 11.9), (x0, 7.9))], Y * 0.54, DRESSED, bevel=0.012)

    # Roof: slabs through the wall heads and slate courses.
    ry0, ry1 = FACE_Y + 0.85, NAVE_BACK - 0.8
    for s in (-1, 1):
        a, c = Vector((s * (NAVE_W + 0.35), ry0, nave_roof(NAVE_W + 0.35))), Vector((0, ry0, nave_roof(0)))
        b.solid([a, c, c - Z * 0.35, a - Z * 0.3], Y * (ry1 - ry0), SLATE, bevel=0)
        slope_courses(b, a, c, Y, ry1 - ry0, 0.36)
    for k in range(26):
        y = ry0 + (ry1 - ry0) * k / 26
        z = nave_roof(0)
        b.solid([Vector((x, y, zz)) for x, zz in ((-0.2, z - 0.2), (0.2, z - 0.2), (0.0, z + 0.2))], Y * ((ry1 - ry0) / 26), DRESSED, bevel=0.012)
        if k % 2:
            crocket(b, (0, y, z + 0.14), Z, 0.3, GILT if k % 4 == 1 else DRESSED)

    # --- inside
    T = NAVE_T
    iw = NAVE_W - T
    iy1 = NAVE_BACK - T
    # A floor of dark slabs, each its own shade, between two fillets of plain stone.
    rng = random.Random(2)
    cols, rows_ = 7, 17
    for i in range(cols):
        for j in range(rows_):
            x0, y00 = -iw + 2 * iw * i / cols, y0 + (iy1 - y0) * j / rows_
            # Under the lowest of the game's ground markers (`close_designs.py`).
            top = 0.0 + (0.003 if (i + j) % 2 else 0.0)
            b.box((x0 + 0.006, y00 + 0.006, -0.3), (x0 + 2 * iw / cols - 0.006, y00 + (iy1 - y0) / rows_ - 0.006, top), FLOOR if (i + j) % 2 else DRESSED, bevel=0)
    # The mortar in their joints, or they show black hairs.
    b.box((-iw, y0, -0.3), (iw, iy1, -0.004), DRESSED, bevel=0)
    b.box((-pw / 2 - 0.3, FACE_Y - 0.12, -0.3), (pw / 2 + 0.3, y0 + 0.004, -0.003), DRESSED, bevel=0)
    for s in (-1, 1):
        b.box((s * 1.32 - 0.03, y0 + 0.1, 0.0), (s * 1.32 + 0.03, iy1 - 4.1, 0.005), DRESSED, bevel=0)
    # The vault: pointed, in eight strips a side, with ribs.
    zs, vR = 10.95, 6.6
    vw = 2 * iw + 0.04
    outline = arch_outline(vw, zs, zs, vR, 0.0, steps=7)[1:-1]
    for p, q in zip(outline, outline[1:]):
        n = Vector((-(q[1] - p[1]), q[0] - p[0])).normalized()
        if n.y < 0:
            n = -n
        b.solid([Vector((p[0], y0, p[1])), Vector((q[0], y0, q[1])), Vector((q[0] + n.x * 0.12, y0, q[1] + n.y * 0.12)), Vector((p[0] + n.x * 0.12, y0, p[1] + n.y * 0.12))],
                Y * (iy1 - y0), WALL, bevel=0)
    piers = [y0 + 0.2] + BAYS + [iy1 - 0.2]
    piers.insert(1, 4.65)
    for y in piers:
        rib = Facade((0, y + 0.13, 0), -X, Y)
        band(rib, b, 0, vw, zs, vR, -0.22, 0.03, -0.26, 0.0)
        band(rib, b, 0, vw, zs, vR, -0.27, -0.2, -0.17, -0.09, GILT)
        for s in (-1, 1):
            shaft(b, s * (iw - 0.1), y, 0.15, 0.0, zs + 0.05)
            for d in (-0.24, 0.24):
                shaft(b, s * (iw - 0.03), y + d, 0.075, 0.0, zs - 0.6, gilt=False)
    curve = lambda x: zs + math.sqrt(max(0.0, vR ** 2 - (abs(x) + vR - vw / 2) ** 2)) - 0.03
    for ya, yb in zip(piers, piers[1:]):
        for s in (-1, 1):
            pts = [Vector((s * (-iw + 2 * iw * t), ya + (yb - ya) * t, curve(-iw + 2 * iw * t))) for t in linspace(0.02, 0.98, 15)]
            for p, q in zip(pts, pts[1:]):
                rod(b, p, q + (q - p) * 0.04, 0.055, DRESSED)
        octagon(b, (0, (ya + yb) / 2), 0.2, curve(0) - 0.12, curve(0) + 0.05, GILT)
    # Side walls: a blind arcade below, a gilt string over it.
    for s in (-1, 1):
        wf = Facade((s * iw, 0, 0), Y * -s, X * -s)
        for ya, yb in zip(piers[1:], piers[2:]):
            mid, w = (ya + yb) / 2, (yb - ya - 1.0) / 2
            for q in (-1, 1):
                u = -s * (mid + q * (w / 2 + 0.05))
                band(wf, b, u, w, 3.0, w * 0.95, 0.0, 0.1, -0.05, 0.14)
                quatrefoil(wf, b, u, 5.1, 0.3, -0.05, 0.08)
            for q in (-1, 0, 1):
                x = s * (iw - 0.07)
                shaft(b, x, mid + q * (w + 0.1), 0.07, 0.5, 3.0, gilt=(q == 0))
            wf.profile(b, [(-0.05, 0.0), (0.36, 0.0), (0.36, 0.46), (0.3, 0.52), (-0.05, 0.52)], *sorted((-s * (ya + 0.42), -s * (yb - 0.42))), DRESSED, bevel=0.015)
        wf.profile(b, [(-0.05, 5.9), (0.05, 5.9), (0.16, 6.02), (0.16, 6.12), (-0.05, 6.22)], *sorted((-s * (y0 + 0.02), -s * (iy1 - 0.02))), DRESSED)
        for y in BAYS[:3]:
            drop(wf, b, -s * y, 0.95, 5.6, t=0.3, banner=2)
            candelabrum(b, s * (iw - 0.95), y + 1.9)
    # The altar on its step, candles along it; behind it a carved and
    # gilded altarpiece stands against the great window.
    ay = iy1 - 2.7
    b.box((-2.7, ay - 1.0, -0.2), (2.7, iy1 - 0.02, 0.16), DRESSED, bevel=0.02)
    b.box((-2.3, ay - 0.65, 0.1), (2.3, iy1 - 0.03, 0.32), DRESSED, bevel=0.02)
    b.box((-1.35, ay - 0.35, 0.3), (1.35, ay + 0.35, 1.18), WALL, bevel=0.02)
    b.box((-1.5, ay - 0.45, 1.16), (1.5, ay + 0.45, 1.32), DRESSED, bevel=0.02)
    af = Facade((0, ay - 0.35, 0), X, -Y)
    for u in (-0.85, 0.0, 0.85):
        quatrefoil(af, b, u, 0.74, 0.32, -0.03, 0.05)
    ring_stone(af, b, 0, 0.74, 0.1, 0.16, -0.02, 0.07, GILT, n=16)
    b.box((-0.55, ay - 0.462, 0.95), (0.55, ay + 0.3, 1.335), CLOTH, bevel=0)
    for u in (-1.15, -0.8, 0.8, 1.15):
        candles(b, u, ay, 1.32, seed=int(u * 100) + 200, count=4, spread=0.15)
    for s in (-1, 1):
        octagon(b, (s * 2.75, ay - 1.75), 0.34, -0.05, 0.75, DRESSED, bevel=0.02)
        fire_bowl(b, s * 2.75, ay - 1.75, 0.74, 0.42)
    b.box((-2.05, ay + 1.0, 0.3), (2.05, iy1 - 0.25, 1.35), DRESSED, bevel=0.03)
    rf = Facade((0, iy1 - 0.75, 0), X, -Y)
    for k, (u, half, top) in enumerate(((-1.3, 0.55, 3.0), (0.0, 0.72, 3.9), (1.3, 0.55, 3.0))):
        # Three gabled leaves: a blind pointed field, a gilt edge, pinnacles.
        r0 = 2 * half - 0.24
        rf.prism(b, [(u + x, z) for x, z in arch_outline(2 * half - 0.02, 1.33, top - half, 2 * half, 0.06)], -0.34 + 0.012 * k, 0.0, WALL, bevel=0)
        band(rf, b, u, r0, top - half - 0.02, r0, 0.0, 0.14, -0.05, 0.13)
        band(rf, b, u, r0, top - half - 0.02, r0, -0.05, 0.01, -0.04, 0.09, GILT)
        for s in (-1, 1):
            rf.prism(b, rect(u + s * (r0 / 2 + 0.07) - 0.07, 1.33, u + s * (r0 / 2 + 0.07) + 0.07, top - half), -0.04, 0.12 - 0.006 * (s > 0), DRESSED, bevel=0)
        gablet(rf, b, u, half, top - half + 0.25, top + 0.95, -0.2, 0.1, wide=0.1, crockets=4, tip=0.45)
    for u in (-1.95, -0.68, 0.68, 1.95):
        pinnacle(b, rf.at(u, 1.34, -0.02), 0.1, 1.9 if abs(u) > 1 else 2.6, 0.8)
    # The rose the close is laid out around, in gold, over the altar.
    ring_stone(rf, b, 0, 2.75, 0.36, 0.42, 0.0, 0.12, GILT, n=28)
    ring_stone(rf, b, 0, 2.75, 0.1, 0.17, 0.0, 0.13, GILT, n=16)
    for k in range(12):
        a = 2 * math.pi * k / 12
        bar(rf, b, (0.16 * math.cos(a), 2.75 + 0.16 * math.sin(a)), (0.37 * math.cos(a), 2.75 + 0.37 * math.sin(a)), 0.014, 0.02, 0.09, GILT)
    for s in (-1, 1):
        quatrefoil(rf, b, s * 1.3, 2.1, 0.27, -0.02, 0.09)

    solid = [
        # The front as its stone stands, for bodies stop at it: the towers
        # and their buttresses, the wall between them, the door's splay.
        *mirrored(5.04, -0.24, 0, TOWER_X + TOWER_R + 0.2, 2 * TOWER_R, 26.0),
        *mirrored(5.28, -0.6, 0, 6.04, 0.0, 9.0), *mirrored(9.76, -0.6, 0, 10.52, 0.0, 9.0),
        *mirrored(3.64, 0.6, 0, NAVE_W, y0, NAVE_EAVE), *mirrored(2.98, 0.24, 0, 3.64, y0, NAVE_EAVE),
        *[box for x, y in ((2.8, 0.78), (2.66, 1.04), (2.5, 1.24), (2.22, 1.6), (2.06, 1.92), (pw / 2, 2.0)) for box in mirrored(x, y, 0, 3.0, y0, NAVE_EAVE)],
        (-pw / 2, FACE_Y, 5.3, pw / 2, y0, NAVE_EAVE),
        (-AISLE_W, 2 * TOWER_R, 0, -iw, NAVE_BACK, NAVE_EAVE),
        (iw, 2 * TOWER_R, 0, AISLE_W, NAVE_BACK, NAVE_EAVE),
        (-NAVE_W, y0, 0, -iw, 2 * TOWER_R, NAVE_EAVE),
        (iw, y0, 0, NAVE_W, 2 * TOWER_R, NAVE_EAVE),
        (-iw, iy1, 0, iw, NAVE_BACK, NAVE_EAVE),
        (-NAVE_W, y0, 14.5, NAVE_W, NAVE_BACK, 20.0),
        # The altarpiece, taller than a head and against the end wall: the
        # camera takes it for the wall, or the eye would end up behind it.
        (-2.05, iy1 - 1.2, 0, 2.05, iy1, 4.9),
    ]
    plan = {
        "interior": [(-iw + 0.02, y0 + 0.02, iw - 0.02, iy1 - 0.02)],
        "doors": [(-pw / 2, -2.4, pw / 2, y0 + 1.4)],
        # The altar's two steps, the altar and what stands behind it.
        "blocks": [(-2.7, ay - 1.0, 2.7, ay - 0.66), *mirrored2(2.31, ay - 0.66, 2.7, iy1 - 0.02), (-2.3, ay - 0.65, 2.3, ay - 0.46),
                   *mirrored2(1.51, ay - 0.46, 2.3, ay + 1.0), (-1.5, ay - 0.46, 1.5, ay + 0.46), (-2.3, ay + 1.0, 2.3, iy1 - 0.02)] + [(s * 2.75 - a, ay - 1.75 - c, s * 2.75 + a, ay - 1.75 + c) for s in (-1, 1) for a, c in ((0.4, 0.18), (0.18, 0.4), (0.3, 0.3))]
        + [(s * (iw - 0.95) - 0.15, y + 1.75, s * (iw - 0.95) + 0.15, y + 2.05) for s in (-1, 1) for y in BAYS[:3]]
        + [r for s in (-1, 1) for r in [(min(s * (iw - 0.02), s * (iw - 0.36)), 5.1, max(s * (iw - 0.02), s * (iw - 0.36)), 21.9)]],
        "solids": solid,
        "anchors": [{"kind": "altar", "at": (0, ay - 1.8), "dir": (0, -1)}],
    }
    return b, solids, 0.0, plan


# --------------------------------------------------------- the forge hall

def chain(b, x, y, top, links, hook=True):
    """A hanging chain, its links turned alternately, a hook at its end."""
    for k in range(links):
        z = top - 0.17 * k
        side = Vector((0.035, 0, 0)) if k % 2 else Vector((0, 0.035, 0))
        for sign in (-1, 1):
            rod(b, Vector((x, y, z)) + side * sign, Vector((x, y, z - 0.2)) + side * sign, 0.014, IRON)
    if hook:
        z = top - 0.17 * links - 0.02
        points = [(0.0, 0.0), (0.0, -0.16), (0.07, -0.25), (0.17, -0.22), (0.2, -0.12)]
        for (u0, v0), (u1, v1) in zip(points, points[1:]):
            rod(b, Vector((x + u0, y, z + v0)), Vector((x + u1, y, z + v1)), 0.02, IRON)


def sooty(p):
    """The bay's smoke: blacker the deeper in, and up the wall over it."""
    if abs(p.x) < 3.75 and p.y > -0.95 and p.z < 5.05:
        return 0.85 - 0.45 * min(1.0, max(0.0, (p.y + 0.1) / 2.4))
    return 1.0


def charred(p):
    """A stone fire bowl's or pit's own smoke: its upper stones are black,
    the more so toward the fire."""
    return 1.0 - 0.72 * min(1.0, max(0.0, (p.z - 0.15) / 0.3)) * min(1.0, max(0.0, (1.7 - math.hypot(p.x, p.y)) / 0.5))


def bowl_charred(p):
    return 1.0 - 0.72 * min(1.0, max(0.0, (p.z - 0.85) / 0.3))


def forge_hall():
    """The workshop behind the forge's place, and its chimney: a wide,
    square, sooty bay under a great hood that hangs out toward the forge. It
    has no fire of its own: the forge standing before it is the only one."""
    b, cut = Builder(), Builder(600000)
    W, D, E = 5.4, 3.4, 6.6
    f = Facade((0, 0, 0), X, -Y)
    walls = Builder(200000)
    walls.box((-W, 0, SKIRT), (W, 2 * D, E), WALL, bevel=0)
    w, head, deep = 6.6, 4.5, 2.7
    h = w / 2
    f.prism(cut, [(-h - 0.4, SKIRT - 0.1), (h + 0.4, SKIRT - 0.1), (h + 0.4, head + 0.5), (-h - 0.4, head + 0.5)], -deep, 0.5, WALL, bevel=0)
    # Jambs of great blocks, a flat arch of seven stones on shouldered
    # corbels, the bay's sides and ceiling behind them.
    for s in (-1, 1):
        for k in range(6):
            z0, z1 = -0.05 + 0.76 * k, -0.05 + 0.76 * (k + 1) - 0.012
            f.prism(b, [(s * h, z0), (s * (h + 0.42 + 0.14 * (k % 2)), z0),
                    (s * (h + 0.42 + 0.14 * (k % 2)), z1), (s * h, z1)], -0.9, 0.1, DRESSED, bevel=0.02)
        f.prism(b, [(s * h, -0.05), (s * (h + 0.42), -0.05), (s * (h + 0.42), head + 0.52), (s * h, head + 0.52)], -deep - 0.05, -0.88, WALL, bevel=0)
        f.prism(b, [(s * (h + 0.02), head - 0.62), (s * (h - 0.16), head - 0.56), (s * (h - 0.42), head - 0.2), (s * (h - 0.5), head + 0.02), (s * (h + 0.02), head + 0.02)],
                -0.8, 0.06, DRESSED, bevel=0.02)
    n, lean = 7, 0.09
    for k in range(n):
        u0, u1 = -h - 0.44 + (w + 0.88) * k / n, -h - 0.44 + (w + 0.88) * (k + 1) / n
        low = [u0 * 0.97 if k else u0, u1 * 0.97 if k < n - 1 else u1]
        rise = 0.1 if k == n // 2 else 0.0
        f.prism(b, [(low[0] + 0.006, head), (low[1] - 0.006, head), (u1 * (1 + lean / 4) - 0.006, head + 0.62 + rise), (u0 * (1 + lean / 4) + 0.006, head + 0.62 + rise)],
                -0.9, 0.1 + rise * 0.6, DRESSED, bevel=0.02)
    f.prism(b, rect(-h - 0.4, head + 0.01, h + 0.4, head + 0.5), -deep - 0.05, -0.88, WALL, bevel=0)
    # The hood: iron plates on a stone lip, carried on two great brackets,
    # running back and up into the chimney.
    lip, out = 5.35, 2.7
    for s in (-1, 1):
        f.profile(b, [(-0.05, lip - 1.5), (0.35, lip - 1.3), (0.5, lip - 0.8), (1.3, lip - 0.45), (1.45, lip - 0.12), (2.35, lip + 0.02), (-0.05, lip + 0.02)],
                  s * 2.2 - 0.24, s * 2.2 + 0.24, DRESSED, bevel=0.025)
    b.box((-2.8, -out - 0.05, lip), (2.8, 0.3, lip + 0.46), DRESSED, bevel=0.03)
    foot, top = lip + 0.44, 9.4
    at = lambda q: (2.67 - 1.5 * q, -out + 0.07 + (0.5 + out) * q, foot - 0.02 + (top - foot) * q)
    # Its slates are the texture's alone: laps of real ones, lit from below by
    # the forge, were bright hairs that came and went as the camera moved.
    (hx, y, z), (tx, ty, tz) = at(0), at(1)
    b.count += 1
    low = [b.bm.verts.new(p) for p in ((-hx, y, z), (hx, y, z), (hx, 1.95, z), (-hx, 1.95, z))]
    high = [b.bm.verts.new(p) for p in ((-tx, ty, tz), (tx, ty, tz), (tx, 1.95, tz), (-tx, 1.95, tz))]
    faces = [b.bm.faces.new(low[::-1]), b.bm.faces.new(high)] + [b.bm.faces.new((low[i], low[(i + 1) % 4], high[(i + 1) % 4], high[i])) for i in range(4)]
    bmesh.ops.recalc_face_normals(b.bm, faces=faces)
    b.tag(faces, SLATE)
    # Lead rolls down the hips.
    for s in (-1, 1):
        p, q = at(0), at(1)
        rod(b, Vector((s * (p[0] + 0.03), p[1] - 0.03, p[2])), Vector((s * (q[0] + 0.03), q[1] - 0.03, q[2])), 0.07, IRON)
    for k in range(9):
        frustum(b, (-2.4 + 0.6 * k, -out - 0.05), 0.05, 0.03, lip + 0.36, lip + 0.42, IRON, 6)
    # Chains from the bay's ceiling.
    for x, y, links in ((-2.2, 0.9, 9), (-1.5, 1.7, 5), (1.2, 1.5, 7), (2.3, 0.8, 11), (0.2, 2.1, 6)):
        chain(b, x, y, head + 0.02, links)
    # Tool racks across the back wall: tongs, hammers and rasps on two rails.
    rng = random.Random(12)
    for x0, x1 in ((-2.9, -0.35), (0.35, 2.9)):
        for z in (2.55, 1.35):
            b.box((x0, deep - 0.13, z - 0.06), (x1, deep + 0.03, z + 0.06), BEAM, bevel=0.012)
        count = 7
        for k in range(count):
            x = x0 + 0.2 + (x1 - x0 - 0.4) * k / (count - 1)
            length = rng.uniform(0.62, 1.0)
            y = deep - 0.19
            if k % 3 == 0:
                for sign in (-1, 1):
                    rod(b, Vector((x + 0.05 * sign, y, 2.62)), Vector((x - 0.015 * sign, y, 2.62 - length * 0.72)), 0.016, IRON)
                    rod(b, Vector((x - 0.015 * sign, y, 2.62 - length * 0.72)), Vector((x + 0.05 * sign, y, 2.62 - length)), 0.02, IRON)
            else:
                rod(b, Vector((x, y, 2.66)), Vector((x, y, 2.66 - length)), 0.02, BEAM if k % 3 == 1 else IRON)
                b.box((x - 0.1, y - 0.055, 2.6 - length), (x + 0.1, y + 0.055, 2.74 - length), IRON, bevel=0.012)
    # A trough of black water against one side, ingots stacked by the other.
    b.box((-3.15, 0.55, -0.05), (-2.25, 2.35, 0.12), DRESSED, bevel=0.02)
    for lo, hi in (((-3.1, 0.6), (-2.96, 2.3)), ((-2.44, 0.6), (-2.3, 2.3)), ((-2.98, 0.6), (-2.42, 0.74)), ((-2.98, 2.16), (-2.42, 2.3))):
        b.box((*lo, 0.1), (*hi, 0.78 if lo[1] == 0.6 and hi[1] == 2.3 else 0.775), WALL, bevel=0.015)
    b.box((-2.98, 0.72, 0.1), (-2.42, 2.18, 0.66), SLATE, bevel=0)
    for level, across in enumerate((4, 3, 2)):
        for k in range(across):
            for row in range(2):
                x = 2.62 + (k - (across - 1) / 2) * 0.24
                y0 = 1.2 + 0.56 * row + 0.02 * level
                z = 0.02 + 0.125 * level
                b.solid([Vector((x + u, y0, z + v)) for u, v in ((-0.105, 0.0), (0.105, 0.0), (0.075, 0.12), (-0.075, 0.12))], Y * 0.52, GILT if (level, k, row) == (2, 0, 0) else IRON, bevel=0.008)
    b.box((1.35, 1.75, -0.05), (2.0, 2.5, 0.62), BEAM, bevel=0.02)
    # One lamp, low on the wall beside the bay.
    lantern(f, b, 3.98, 2.9)
    # Lamplight under the hood, out over the floor the forge stands on.
    effect("lamp", (0, -2.8, 3.9), 2.6)
    # Buttresses, plinth and cornice.
    path = [(-W, 0), (W, 0), (W, 2 * D), (-W, 2 * D)]
    b.ring(path, [(-0.05, E - 0.5), (0.06, E - 0.5), (0.12, E - 0.28), (0.28, E - 0.12), (0.28, E + 0.12), (-0.05, E + 0.12)], DRESSED)
    faces = {"front": f, "left": Facade((-W, D, 0), -Y, -X), "right": Facade((W, D, 0), Y, X)}
    for name, face in faces.items():
        us = (-W + 0.55, W - 0.55) if name == "front" else (-D + 0.5, D - 0.5)
        for u in us:
            face.profile(b, [(-0.05, SKIRT), (0.95, SKIRT), (0.95, 2.6), (0.6, 3.3), (0.6, 4.9), (-0.05, 5.9)], u - 0.45, u + 0.45, WALL, bevel=0.02)
            face.profile(b, [(0.58, 3.36), (1.0, 2.58), (1.0, 2.44), (0.58, 3.18)], u - 0.49, u + 0.49, DRESSED, bevel=0.012)
            face.profile(b, [(-0.05, 5.98), (0.65, 4.88), (0.65, 4.74), (-0.05, 5.8)], u - 0.488, u + 0.488, DRESSED, bevel=0.012)
        n = 9 if name == "front" else 6
        reach = (W if name == "front" else D) - 0.1
        corbels(face, b, -reach, reach, E - 0.48, 2 * reach / n, out=0.13, height=0.3, width=0.24)
    for face, s in ((faces["left"], -1), (faces["right"], 1)):
        light(face, b, cut, 0, 1.2, 2.2, 3.7, 1.2, 0.6, lights=2, blind=True, glazed=False)
    # Crenellated parapet.
    for name, face in faces.items():
        reach = (W if name == "front" else D) + 0.2
        n = 7 if name == "front" else 4
        for k in range(n):
            u = -reach + 0.5 + (2 * reach - 1.0) * k / (n - 1)
            if name != "front" and (k == 0 or k == n - 1):
                continue
            face.profile(b, [(-0.25, E), (0.2, E), (0.2, E + 1.0), (-0.25, E + 1.0)], u - 0.45, u + 0.45, WALL, bevel=0.015)
            face.profile(b, [(-0.3, E + 0.98), (0.25, E + 0.98), (0.25, E + 1.06), (-0.02, E + 1.22), (-0.3, E + 1.06)], u - 0.49, u + 0.49, DRESSED, bevel=0.012)
    # The roof lies a hand below its curb: a step of 2 cm there drew a line
    # that came and went.
    b.box((-W + 0.02, 0.02, E - 0.1), (W - 0.02, 2 * D - 0.02, E + 0.02), DRESSED, bevel=0)
    # The chimney: a tapering octagon keep with dark smoke slits, spiked.
    c = (0, 2.6)
    frustum(b, c, 2.55, 1.75, E - 0.05, 9.2, WALL, 8)
    frustum(b, c, 1.9, 1.9, 9.15, 9.45, DRESSED, 8)
    frustum(b, c, 1.62, 1.35, 9.4, 13.2, WALL, 8)
    frustum(b, c, 1.4, 1.75, 13.1, 13.6, DRESSED, 8)
    effect("smoke", (*c, 13.7), 1.6)
    for k in range(8):
        face = round_face(1.75, k, 8, c)
        face.profile(b, [(-0.4, 13.58), (0.02, 13.58), (0.02, 14.3), (-0.4, 14.3)], -0.4, 0.4, WALL, bevel=0.012)
        a = 2 * math.pi * (k + 0.5) / 8
        frustum(b, (c[0] + 1.62 * math.cos(a), c[1] + 1.62 * math.sin(a)), 0.17, 0.0, 13.6, 15.3, DRESSED, 6)
        slit = round_face(1.5, k, 8, c)
        slit.prism(b, arch_outline(0.3, 10.4, 11.9, 0.35), -0.3, 0.02, IRON, bevel=0)
        band(slit, b, 0, 0.3, 11.9, 0.35, 0.0, 0.12, -0.15, 0.09)
        for s in (-1, 1):
            slit.prism(b, rect(s * 0.21 - 0.06, 10.3, s * 0.21 + 0.06, 11.9), -0.2, 0.09 - 0.004 * (s > 0), DRESSED, bevel=0)
    for s in (-1, 1):
        drop(f, b, s * 4.9, 0.6, 2.45, t=0.95, banner=2)
    # The jambs, the buttresses by them, the open bay's back and its head;
    # what stands in the bay is measured.
    plan = {"blocks": [(1.3, 1.72, 2.02, deep - 0.06), (2.26, 1.2, 3.0, deep - 0.06), (-3.14, 0.55, -2.25, deep - 0.06)],
            "solids": [*mirrored(h - 0.03, -0.1, 0, W + 0.05, 2 * D, E + 1), *mirrored(4.52, -1.15, 0, 5.32, 0.0, E + 1),
                       (-h, deep - 0.12, 0, h, 2 * D, E + 1), (-h, 0.0, head, h, deep, E + 1), (-2.85, -2.8, 5.3, 2.85, 0.1, 7.5), (-2.2, 0.4, E, 2.2, 4.8, 15.0)]}
    return b, [(walls, cut)], 0.0, plan


# ------------------------------------------------------- the mirror shrine

def mirror_shrine():
    """The mirror's light: a tall screen of black stone holding one great
    window of frosted, cold-lit glass, for the mirror to stand dark against;
    narrow windows either side, and an open octagonal lantern spire over it."""
    b, cut = Builder(), Builder(600000)
    W, D, E = 5.1, 2.4, 8.9
    f = Facade((0, 0, 0), X, -Y)
    walls = Builder(200000)
    walls.box((-W, 0, SKIRT), (W, 2 * D, E), WALL, bevel=0)
    w, spring, R = 5.0, 4.4, 3.5
    deep = 1.3
    f.prism(cut, arch_outline(w, SKIRT - 0.1, spring, R, 0.4, steps=16), -deep, 0.5, WALL, bevel=0)
    for d0, d1, t0, t1 in ((0.0, 0.22, -deep - 0.05, -0.55), (0.2, 0.42, -0.8, 0.06)):
        lining(f, b, 0, w, -0.05, spring, R, d0, d1, t0, t1, long=0.0)
        band(f, b, 0, w, spring, R, d0 + 0.03, d0 + 0.1, t1 - 0.03, t1 + 0.035, GILT)
    for s in (-1, 1):
        p = f.at(s * (w / 2 + 0.14), 0, -0.42)
        shaft(b, p.x, p.y, 0.1, -0.02, spring + 0.02)
    hood(f, b, 0, w, spring, R, 0.44, 0.58, drop=0.2, t1=0.22)
    # Two tall lights under a trefoil.
    inner = Facade((0, deep, 0), X, -Y)
    inner.prism(b, arch_outline(w - 0.1, 0.35, spring, R - 0.05, steps=16), -0.05, 0.05, GLASS, bevel=0)
    half, low, zc = w / 4, 3.95, 6.72
    for s in (-1, 1):
        band(inner, b, s * half, 2 * half - 0.12, low, 2 * half, 0.0, 0.12, 0.0, 0.15 - 0.006 * (s > 0))
        band(inner, b, s * half, 2 * half - 0.12, low, 2 * half, -0.03, 0.01, 0.02, 0.1, GILT)
        inner.prism(b, rect(s * (w / 2 - 0.06) - 0.06, 0.35, s * (w / 2 - 0.06) + 0.06, low + 0.1), 0.0, 0.14, DRESSED, bevel=0)
        # A saddle bar and a slim shaft divide each light again.
        inner.prism(b, rect(s * half - 0.03, 0.35, s * half + 0.03, low + 1.6), 0.0, 0.09, DRESSED, bevel=0)
        for z in (1.6, 2.8, 4.0):
            inner.prism(b, rect(min(0, s * 2 * half), z - 0.022, max(0, s * 2 * half), z + 0.022), 0.0, 0.075 - 0.004 * (s > 0), IRON, bevel=0)
    inner.prism(b, rect(-0.08, 0.35, 0.08, low + 0.15), 0.0, 0.17, DRESSED, bevel=0)
    ring_stone(inner, b, 0, zc, 0.56, 0.69, 0.0, 0.16, n=28)
    ring_stone(inner, b, 0, zc, 0.52, 0.565, 0.02, 0.11, GILT, n=28)
    for k in range(3):
        a = math.pi / 2 + 2 * math.pi * k / 3
        ring_stone(inner, b, 0.26 * math.cos(a), zc + 0.26 * math.sin(a), 0.2, 0.27, 0.0, 0.12 - 0.006 * k, n=14)
    b.box((-w / 2, 0.45, -0.1), (w / 2, deep, 0.35), DRESSED, bevel=0.03)
    for s in (-1, 1):
        candles(b, s * 2.05, 0.85, 0.35, seed=30 + s, count=5, spread=0.24)
    # Its light, near the glass and out over the floor.
    effect("cold", (0, -0.9, 4.6), 1.3)
    effect("cold", (0, -3.6, 5.4), 1.6)
    for s in (-1, 1):
        light(f, b, cut, s * 4.02, 0.66, 1.6, 5.0, 0.7, 0.6, lights=1, blind=True, hooded=False)
        for u in (3.24, 4.84):
            f.profile(b, [(-0.05, SKIRT), (0.55, SKIRT), (0.55, 2.4), (0.34, 2.9), (0.34, E - 0.3), (-0.05, E - 0.3)], s * u - 0.2, s * u + 0.2, DRESSED, bevel=0.018)
            pinnacle(b, f.at(s * u, E - 0.32, 0.05), 0.2, 1.0 + (0.4 if u < 4 else 0), 1.7)
    path = [(-W, 0), (W, 0), (W, 2 * D), (-W, 2 * D)]
    # The plinth stops at the window.
    for x0, x1 in ((-W, -w / 2 - 0.44), (w / 2 + 0.44, W)):
        f.profile(b, [(-0.05, SKIRT), (0.16, SKIRT), (0.16, 0.5), (0.0, 0.7), (-0.05, 0.7)], x0, x1, DRESSED)
    b.ring(path, [(-0.05, E - 0.34), (0.05, E - 0.34), (0.2, E - 0.16), (0.2, E + 0.14), (-0.05, E + 0.14)], DRESSED)
    gablet(f, b, 0, 2.95, 6.6, 11.1, -0.05, 0.26, wide=0.28, crockets=9, tip=0.9)
    f.prism(b, [(-1.4, E), (1.4, E), (0.0, 11.0)], -0.5, 0.02, WALL, bevel=0)
    quatrefoil(f, b, 0, 9.45, 0.42, -0.04, 0.1)
    for face in (Facade((-W, D, 0), -Y, -X), Facade((W, D, 0), Y, X)):
        light(face, b, cut, 0, 1.0, 1.8, 4.2, 1.0, 0.6, lights=1, blind=True)
    b.box((-W + 0.02, 0.02, E - 0.05), (W - 0.02, 2 * D - 0.02, E + 0.03), DRESSED, bevel=0)
    # The lantern: an open octagon of shafts, a cold light in it.
    up = 0.9
    c = (0, 2.6)
    frustum(b, c, 1.95, 1.8, E - 0.05, up + 9.4, WALL, 8)
    frustum(b, c, 1.95, 1.85, up + 9.35, up + 9.6, DRESSED, 8)
    for k in range(8):
        a = 2 * math.pi * (k + 0.5) / 8
        x, y = c[0] + 1.6 * math.cos(a), c[1] + 1.6 * math.sin(a)
        shaft(b, x, y, 0.13, up + 9.58, up + 11.8)
        face = round_face(1.68, k, 8, c)
        band(face, b, 0, 0.98, up + 11.35, 0.9, 0.0, 0.14, -0.2, 0.0)
        gablet(face, b, 0, 0.62, up + 11.9, up + 13.1, -0.16, 0.04, wide=0.1, crockets=3, tip=0.4)
        frustum(b, (c[0] + 1.75 * math.cos(a), c[1] + 1.75 * math.sin(a)), 0.13, 0.0, up + 12.1, up + 13.8, DRESSED, 6)
    frustum(b, c, 0.5, 0.42, up + 9.58, up + 10, DRESSED, 8)
    frustum(b, c, 0.3, 0.44, up + 10, up + 10.7, GLASS, 8)
    frustum(b, c, 0.44, 0.0, up + 10.7, up + 11.55, GLASS, 8)
    frustum(b, c, 1.86, 1.86, up + 11.78, up + 12.12, DRESSED, 8)
    spire(b, *c, 1.7, up + 12.1, up + 18.2, material=COPPER)
    plan = {"solids": [*mirrored(2.92, -0.14, 0, W + 0.1, 2 * D, E), *mirrored(2.75, -0.06, 0, 2.94, 2 * D, E), *mirrored(2.56, 0.3, 0, 2.77, 2 * D, E), *mirrored(3.0, -0.55, 0, 3.5, 0.0, E),
                       *mirrored(4.6, -0.55, 0, 4.8, 0.0, E),
                       (-w / 2, 0.45, 0, w / 2, 2 * D, E), (-1.9, 0.7, E, 1.9, 4.5, 19.0)]}
    return b, [(walls, cut)], 0.0, plan


# ----------------------------------------------------------- the gatehouse

def crag_gatehouse():
    """The shut gate at the causeway's end: two octagonal towers under
    slate cones, a portcullis down before barred leaves."""
    b, cut = Builder(), Builder(600000)
    W, D, E = 4.2, 1.8, 8.4
    f = Facade((0, 0, 0), X, -Y)
    back = Facade((0, 2 * D, 0), -X, Y)
    walls = Builder(200000)
    walls.box((-W, 0, -3.0), (W, 2 * D, E), WALL, bevel=0)
    w, spring, R = 4.4, 2.6, 3.0
    for face in (f, back):
        face.prism(cut, arch_outline(w, -3.1, spring, R, 0.42, steps=12), -0.95, 0.5, WALL, bevel=0)
        lining(face, b, 0, w, -0.05, spring, R, 0.0, 0.24, -0.9, -0.3, long=0.0)
        lining(face, b, 0, w, -0.05, spring, R, 0.22, 0.44, -0.8, 0.07, long=0.14)
        hood(face, b, 0, w, spring, R, 0.47, 0.6, drop=0.3, t1=0.2)
        face.prism(b, arch_outline(w, -0.05, spring, R, 0.02, steps=12), -0.94, -0.84, DOOR, bevel=0)
        # The portcullis.
        for k in range(9):
            u = -w / 2 + w * (k + 0.5) / 9
            top = spring + math.sqrt(max(0, R * R - (abs(u) + R - w / 2) ** 2))
            face.prism(b, rect(u - 0.045, 0.16, u + 0.045, top), -0.62, -0.53, IRON, bevel=0)
            face.prism(b, [(u - 0.045, 0.17), (u + 0.045, 0.17), (u, -0.02)], -0.615, -0.535, IRON, bevel=0)
        for k in range(9):
            z = 0.5 + 0.5 * k
            half = half_width(w, spring, R, z + 0.05)
            if half > 0.2:
                face.prism(b, rect(-half, z - 0.04, half, z + 0.04), -0.6, -0.515, IRON, bevel=0)
        corbels(face, b, -2.0, 2.0, E - 0.5, 0.5, out=0.4, height=0.7, width=0.26)
        face.profile(b, [(-0.3, E - 0.52), (0.46, E - 0.52), (0.46, E - 0.28), (-0.3, E - 0.28)], -2.2, 2.2, DRESSED, bevel=0.012)
        face.profile(b, [(0.06, E - 0.3), (0.42, E - 0.3), (0.42, E + 0.7), (0.06, E + 0.7)], -2.2, 2.2, WALL, bevel=0.012)
        for k in range(4):
            u = -1.65 + 1.1 * k
            face.profile(b, [(0.05, E + 0.68), (0.41, E + 0.68), (0.41, E + 1.4), (0.05, E + 1.4)], u - 0.35, u + 0.35, WALL, bevel=0.012)
            face.profile(b, [(0.0, E + 1.38), (0.46, E + 1.38), (0.46, E + 1.46), (0.23, E + 1.6), (0.0, E + 1.46)], u - 0.39, u + 0.39, DRESSED, bevel=0.01)
        # A barred shield over the arch.
        shield = [(-0.62, 7.3), (0.62, 7.3), (0.62, 6.5), (0.36, 6.0), (0, 5.72), (-0.36, 6.0), (-0.62, 6.5)]
        face.prism(b, shield, -0.02, 0.14, GILT, bevel=0.02)
        face.prism(b, [(u * 0.86, 6.62 + (z - 6.62) * 0.86) for u, z in shield], 0.1, 0.17, CLOTH, bevel=0)
        bar(face, b, (0, 5.95), (0, 7.05), 0.05, 0.15, 0.19, GILT)
        bar(face, b, (-0.42, 6.95), (0.42, 6.35), 0.05, 0.15, 0.2, GILT)
    solids = [(walls, cut)]
    for k, s in enumerate((-1, 1)):
        c = (s * 5.6, D)
        tower, tcut = Builder(210000 + 10000 * k), Builder(610000 + 10000 * k)
        tower.solid(ngon(c, 3.0, -14.0, 8), Z * (14.0 + 11.2), WALL, bevel=0)
        for face_k in range(8):
            face = round_face(3.0, face_k, 8, c)
            away = (face.origin + face.normal).x * s > abs(c[0]) - 0.5
            if away or abs(face.normal.y) > 0.9:
                light(face, b, tcut, 0, 0.42, 6.9, 8.4, 0.5, 0.5, d=0.16, blind=True, hooded=False)
                light(face, b, tcut, 0, 0.36, 2.4, 3.7, 0.42, 0.5, d=0.16, blind=True, hooded=False)
            corbels(face, b, -1.05, 1.05, 11.0, 0.52, out=0.36, height=0.6, width=0.24)
            face.profile(b, [(-0.2, 10.98), (0.42, 10.98), (0.42, 11.22), (-0.2, 11.22)], -1.3, 1.3, DRESSED, bevel=0)
            face.profile(b, [(0.0, 11.2 - 0.003 * (face_k % 2)), (0.37, 11.2 - 0.003 * (face_k % 2)), (0.37, 12.5), (0.0, 12.5)], -1.24, 1.24, WALL, bevel=0)
            face.profile(b, [(-0.05, 12.48), (0.43, 12.48), (0.43, 12.62), (-0.05, 12.62)], -1.31, 1.31, DRESSED, bevel=0)
            band(face, b, 0, 0.5, 11.9, 0.4, 0.0, 0.1, 0.3, 0.42)
        for z, out in ((0.0, 0.16), (5.4, 0.12)):
            frustum(b, c, 3.0 + out + 0.05, 3.0 + out, z - (0.6 if z == 0 else 0.1), z + 0.5 * (z == 0) + 0.12, DRESSED, 8)
        solids.append((tower, tcut))
        # A slate cone in courses.
        n = 13
        for j in range(n):
            r0, r1 = 3.55 * (1 - j / n) + 0.06, 3.55 * (1 - (j + 1) / n) + 0.02
            z0, z1 = 12.55 + 6.6 * j / n, 12.55 + 6.6 * (j + 1) / n
            frustum(b, c, r0 + 0.05, r1, z0, z1, SLATE, 16)
        finial(b, c[0], c[1], 19.2, 1.6)
        lantern(f, b, s * 2.62, 3.4)
    # The gate's towers are eight-sided: their fronts step back to the gate.
    plan = {"solids": [box for x, y in ((4.34, -1.14), (4.18, -0.98), (4.02, -0.8), (3.86, -0.64), (3.7, -0.47), (3.52, -0.3), (3.36, -0.14), (2.42, -0.02), (2.18, 0.3))
                       for box in mirrored(x, y, 0, 8.7, 2 * D + 1.2, 19.0)] + [(-2.2, 0.48, 0, 2.2, 2 * D + 1.2, 19.0)]}
    return b, solids, 1.0, plan


# ------------------------------------------------------------ the precinct

# The close's outline (x, z south in the game's metres, turned to Blender's
# by y = -z): straight runs of low parapet between piers, and the higher
# walls either side of the church. `planning/HUB-PLAN.md` holds the plan.
COURT = (-20.0, -21.0, 20.0, 22.0)
YARD = (-38.0, -4.0, -20.0, 14.0)
OVERLOOK = (20.0, -2.0, 33.0, 14.0)
CAUSEWAY = (-7.5, 22.0, 7.5, 33.0)
PARAPETS = [
    # (x0, z0), (x1, z1): the inner face of each run.
    ((-20.0, -4.0), (-38.0, -4.0)), ((-38.0, 14.0), (-20.0, 14.0)),
    ((-20.0, 14.0), (-20.0, 22.0)), ((-20.0, 22.0), (-7.5, 22.0)), ((-7.5, 22.0), (-7.5, 32.9)),
    ((7.5, 32.9), (7.5, 22.0)), ((7.5, 22.0), (20.0, 22.0)), ((20.0, 22.0), (20.0, 14.0)),
    ((20.0, 14.0), (33.0, 14.0)), ((33.0, 14.0), (33.0, -2.0)), ((33.0, -2.0), (20.0, -2.0)),
]
# The high walls: either side of the minster, and between it, the forge
# hall, the mirror shrine and the low ground.
WALLS = [((-10.9, -21.0), (-20.0, -21.0)), ((-20.0, -21.0), (-20.0, -17.6)), ((-20.0, -6.4), (-20.0, -4.0)),
         ((20.0, -2.0), (20.0, -7.2)), ((20.0, -16.8), (20.0, -21.0)), ((20.0, -21.0), (10.9, -21.0))]


def run_face(p, q):
    """The facade of a run from p to q (game x, z) whose inner side, the
    close, lies to the right of its travel; u from 0 to its length."""
    a, c = Vector((p[0], -p[1], 0)), Vector((q[0], -q[1], 0))
    along = (c - a).normalized()
    inward = Vector((-along.y, along.x, 0))
    centre = Vector((0, 0, 0))
    return Facade(a, along, inward), (c - a).length


def precinct():
    b = Builder()
    solids, blocks = [], []
    rng = random.Random(12)

    def block(f, u0, u1, t0, t1, top):
        p, q = f.at(u0, 0, t0), f.at(u1, 0, t1)
        solids.append((min(p.x, q.x), min(p.y, q.y), 0, max(p.x, q.x), max(p.y, q.y), top))

    def inner_face(p, q):
        """Faces the close whichever way the run is written."""
        f, length = run_face(p, q)
        mid = f.at(length / 2, 0, 0.6)
        x, z = mid.x, -mid.y
        inside = any(x0 < x < x1 and z0 < z < z1 for x0, z0, x1, z1 in
                     (COURT, YARD, OVERLOOK, CAUSEWAY))
        if not inside:
            f = Facade(Vector((q[0], -q[1], 0)), -f.right, -f.normal)
        return f, length

    corners = {}
    for p, q in PARAPETS:
        f, length = inner_face(p, q)
        n = max(1, round(length / 3.0))
        step = length / n
        # Base, pierced panels and a coping, t from 0 (the inner face) back.
        f.profile(b, [(-0.62, SKIRT), (0.05, SKIRT), (0.05, 0.24), (-0.02, 0.32), (-0.55, 0.32), (-0.62, 0.24)], 0.0, length, DRESSED, bevel=0.015)
        f.profile(b, [(-0.66, 0.96), (0.09, 0.96), (0.09, 1.06), (-0.1, 1.2), (-0.47, 1.2), (-0.66, 1.06)], 0.0, length, DRESSED, bevel=0.015)
        for k in range(n):
            u0, u1 = k * step + 0.36, (k + 1) * step - 0.36
            f.profile(b, [(-0.5, 0.3), (-0.42, 0.3), (-0.42, 0.98), (-0.5, 0.98)], u0 - 0.05, u1 + 0.05, WALL, bevel=0)
            m = max(2, round((u1 - u0) / 0.66))
            w = (u1 - u0) / m
            for j in range(m):
                quatrefoil(f, b, u0 + w * (j + 0.5), 0.64, 0.31, -0.44, -0.14)
                if j:
                    f.prism(b, rect(u0 + w * j - 0.05, 0.3, u0 + w * j + 0.05, 0.98), -0.43, -0.16, DRESSED, bevel=0)
        for k in range(1, n):
            c = f.at(k * step, 0, -0.28)
            b.box((c.x - 0.36, c.y - 0.36, SKIRT), (c.x + 0.36, c.y + 0.36, 1.32), WALL, bevel=0.02)
            b.box((c.x - 0.43, c.y - 0.43, 1.3), (c.x + 0.43, c.y + 0.43, 1.42), DRESSED, bevel=0.018)
            pyramid(b, Vector((c.x, c.y, 1.42)), 0.36, 0.36, 0.34, DRESSED)
        for c in (p, q):
            corners[(c[0], c[1])] = True
        block(f, 0.0, length, -0.66, 0.0, 1.2)
    for (x, z) in sorted(corners):
        # Taller corner piers, moulded and pinnacled. Their caps lie clear of the
        # gatehouse plinth's, which are as high.
        sx = 0.28 * (1 if x > 0 else -1) if (x, z) != (0, 0) else 0
        cx, cy = x + sx, -z - (0.28 if z > 0 else -0.28)
        k = len(solids) % 7
        b.box((cx - 0.52, cy - 0.52, SKIRT), (cx + 0.52, cy + 0.52, 2.2), WALL, bevel=0.025)
        b.box((cx - 0.6, cy - 0.6, SKIRT), (cx + 0.6, cy + 0.6, 0.42), DRESSED, bevel=0.025)
        b.box((cx - 0.62, cy - 0.62, 2.172), (cx + 0.62, cy + 0.62, 2.392), DRESSED, bevel=0.025)
        solids.append((cx - 0.52, cy - 0.52, 0, cx + 0.52, cy + 0.52, 2.4))
        pinnacle(b, Vector((cx, cy, 2.392)), 0.3, 0.7, 1.2)
    wall_solids = []
    for index, (p, q) in enumerate(WALLS):
        f, length = inner_face(p, q)
        top = 5.2
        wall, cut = Builder(200000 + 10000 * index), Builder(600000 + 10000 * index)
        a, c = f.at(0, SKIRT, -0.9), f.at(length, top, 0.0)
        wall.box(tuple(map(min, a, c)), tuple(map(max, a, c)), WALL, bevel=0)
        n = max(1, int(length // 2.9))
        step = length / n
        for k in range(n if step >= 2.9 else 0):
            u = (k + 0.5) * step
            light(f, b, cut, u, 1.5, 1.2, 2.7, 1.5, 0.9, lights=2, blind=True, glazed=False)
        for k in range(n + 1):
            u = min(max(k * step, 0.36), length - 0.36)
            f.profile(b, [(-0.05, SKIRT), (0.5, SKIRT), (0.5, 2.6), (0.28, 3.1), (0.28, 4.6), (-0.05, 5.0)], u - 0.3, u + 0.3, WALL, bevel=0.015)
            f.profile(b, [(0.26, 3.14), (0.55, 2.58), (0.55, 2.46), (0.26, 2.98)], u - 0.34, u + 0.34, DRESSED, bevel=0.01)
            pinnacle(b, f.at(u, top + 0.2, -0.45), 0.24, 0.7, 1.2)
        f.profile(b, [(-1.02, top - 0.16), (0.12, top - 0.16), (0.12, top + 0.04), (-0.2, top + 0.22), (-0.7, top + 0.22), (-1.02, top + 0.04)], 0.0, length, DRESSED, bevel=0.015)
        f.profile(b, [(-0.05, SKIRT), (0.12, SKIRT), (0.12, 0.5), (0.0, 0.66), (-0.05, 0.66)], 0.0, length, DRESSED, bevel=0.015)
        block(f, 0.0, length, -1.0, 0.28, top)
        wall_solids.append((wall, cut))
    # The ruined arcade along the yard's west edge: four arches, the third
    # broken, the last only a stump, the mountains showing through.
    f = Facade((-38.0, 0, 0), Y, X)
    f, _ = inner_face((-38.0, -4.0), (-38.0, 14.0))
    z0 = 0.0
    bay, w = 4.5, 3.4
    heights = [6.4, 6.4, 5.6, 3.9, 2.3]
    for k in range(5):
        u = 0.0 + bay * k
        h = heights[k]
        c = f.at(u, 0, -0.45)
        base = 0.62
        b.box((c.x - base, c.y - base, SKIRT), (c.x + base, c.y + base, 0.5), DRESSED, bevel=0.03)
        for (sx, sy) in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            octagon(b, (c.x + sx * 0.3, c.y + sy * 0.3), 0.15, 0.45, min(h, 3.3), DRESSED)
        octagon(b, (c.x, c.y), 0.4, 0.45, min(h, 3.35), WALL)
        if h > 3.5:
            b.box((c.x - 0.56, c.y - 0.56, 3.3), (c.x + 0.56, c.y + 0.56, 3.62), DRESSED, bevel=0.03)
            if h > 5:
                b.box((c.x - 0.42, c.y - 0.5, 3.6), (c.x + 0.42, c.y + 0.5, h), WALL, bevel=0.03)
        solids.append((c.x - 0.62, c.y - 0.62, 0, c.x + 0.62, c.y + 0.62, 6.4 if h > 5 else h))
    af = Facade(f.at(0, 0, 0), f.right, f.normal)
    for k in range(3):
        mid = bay * (k + 0.5)
        width = bay - 0.8
        spring, R = 3.55, width * 0.95
        c0 = R - width / 2
        steps = 11
        end = apex_angle(width, R, R)
        for side in (-1, 1):
            keep = steps if k < 2 else (7 if side < 0 else 0)
            for j in range(keep):
                a0, a1 = math.pi + (end - math.pi) * j / steps, math.pi + (end - math.pi) * (j + 1) / steps
                o0, o1 = a0, a1
                jag = 0.0 if k < 2 else rng.uniform(-0.05, 0.12)
                for r0, r1, t0, t1 in ((R, R + 0.26, -0.8, -0.1), (R + 0.24, R + 0.5 + jag, -0.9, 0.0)):
                    pts = [(mid + side * (c0 + r * math.cos(a)), spring + r * math.sin(a)) for r, a in ((r0, a0), (r1, o0), (r1, o1), (r0, a1))]
                    af.prism(b, pts, t0, t1, DRESSED, bevel=0.02)
        if k < 2:
            # Wall over the arches, its top course broken.
            top_arch = apex(width, spring, R, 0.45)
            for j in range(9):
                u0 = bay * k + 0.4 + (bay - 0.8) * j / 9
                u1 = bay * k + 0.4 + (bay - 0.8) * (j + 1) / 9
                m = (u0 + u1) / 2
                h = abs(m - mid)
                under = spring + math.sqrt(max(0.05, (R + 0.42) ** 2 - (h + c0) ** 2))
                top = 7.9 + rng.choice((0.0, 0.42, 0.42, 0.84)) * (1 if k == 0 else 0.4) - (0.5 if k == 1 and j > 5 else 0)
                af.prism(b, rect(u0, under - 0.1, u1 + 0.005, top - 0.003 * j), -0.78, -0.12, WALL, bevel=0.02)
            quatrefoil(af, b, bay * k + 0.02 + bay, 6.6, 0.0001 + 0.45, -0.3, -0.05) if k == 0 else None
    for k in range(11):
        # Fallen stones under the broken arch, on the drop's edge.
        x, y = -38.0 - rng.uniform(0.2, 1.6), -(rng.uniform(5.5, 13.5))
        s = rng.uniform(0.18, 0.42)
        turn = rng.uniform(0, math.pi)
        d = Vector((math.cos(turn), math.sin(turn), 0))
        e = Vector((-d.y, d.x, 0))
        at = Vector((x, y, -0.15))
        b.solid([at + d * sx * s + e * sy * s * 0.7 for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))], Z * (s * 0.9 + 0.15) + d * 0.06, DRESSED, bevel=0.03)
    # Low broken wall closing the yard's edge between the piers.
    f.profile(b, [(-0.85, SKIRT), (-0.05, SKIRT), (-0.05, 0.62), (-0.12, 0.7), (-0.78, 0.7), (-0.85, 0.62)], 0.0, 18.0, WALL, bevel=0.03)
    block(f, 0.0, 18.0, -0.85, 0.0, 0.7)
    return b, wall_solids, 0.0, {"solids": solids, "blocks": blocks}


# --------------------------------------------------------- the furniture

def close_brazier():
    """A fire bowl on an octagonal pedestal of black stone."""
    b = Builder()
    octagon(b, (0, 0), 0.62, -0.1, 0.2, DRESSED, bevel=0.025)
    frustum(b, (0, 0), 0.52, 0.42, 0.19, 0.34, DRESSED, 8)
    octagon(b, (0, 0), 0.4, 0.33, 1.02, WALL, bevel=0.015)
    for k in range(8):
        f = round_face(0.4, k, 8)
        band(f, b, 0, 0.2, 0.78, 0.2, 0.0, 0.035, -0.02, 0.03, GILT)
    frustum(b, (0, 0), 0.42, 0.56, 1.01, 1.14, DRESSED, 8)
    octagon(b, (0, 0), 0.58, 1.13, 1.24, DRESSED, bevel=0.015)
    fire_bowl(b, 0, 0, 1.23, 0.52)
    return b, [], 0.6, {"blocks": [(-0.5, -0.5, 0.5, 0.5)]}


def vigil_fire():
    """The overlook's fire: a kerbed pit in the floor with logs in it."""
    b = Builder()
    n = 12
    for k in range(n):
        a0, a1 = 2 * math.pi * k / n + 0.012, 2 * math.pi * (k + 1) / n - 0.012
        pts = [Vector((r * math.cos(a), r * math.sin(a), -0.1)) for r, a in ((1.0, a0), (1.46, a0), (1.46, a1), (1.0, a1))]
        b.solid(pts, Z * (0.55 - 0.004 * (k % 3)), WALL if k % 2 else DRESSED, bevel=0.03)
    octagon(b, (0, 0), 1.08, -0.1, 0.14, IRON)
    rng = random.Random(3)
    for k in range(6):
        a = math.pi / 3 * k + 0.2
        d = Vector((math.cos(a), math.sin(a), 0))
        rod(b, d * 0.92 + Z * 0.2, d * 0.1 + Z * 0.62, 0.085, BEAM)
    ember_bed(b, 0, 0, 0.13, 1.0, 0.16, 12, seed=8)
    effect("fire", (0, 0, 0.24), 1.5)
    return b, [], 1.5, {"blocks": [(-1.35, -1.35, 1.35, 1.35)]}


def close_bench():
    """A stone bench on carved ends."""
    b = Builder()
    f = Facade((0, -0.36, 0), X, -Y)
    b.box((-1.7, -0.38, 0.38), (1.7, 0.38, 0.52), DRESSED, bevel=0.025)
    for u in (-1.35, 0.0, 1.35):
        b.box((u - 0.16, -0.3, -0.1), (u + 0.16, 0.3, 0.39), WALL, bevel=0.02)
        b.box((u - 0.2, -0.34, -0.1), (u + 0.2, 0.34, 0.09), DRESSED, bevel=0.018)
    for s in (-1, 1):
        side = Facade((s * 1.7, 0, 0), Y * s, X * s)
        side.prism(b, [(-0.44, -0.1), (0.44, -0.1), (0.44, 0.62), (0.24, 0.78), (0, 0.98), (-0.24, 0.78), (-0.44, 0.62)], -0.02, 0.16, DRESSED, bevel=0.02)
        quatrefoil(side, b, 0, 0.52, 0.2, 0.14, 0.2)
    return b, [], 0.4, {"blocks": [(-1.86, -0.42, 1.86, 0.42)]}


def yard_rack():
    """A weapon rack: iron-shod oak posts, two rails, swords, axes and a
    spear leaning in it, a round shield on its end."""
    b = Builder()
    for s in (-1, 1):
        b.box((s * 1.3 - 0.08, -0.08, 0.0), (s * 1.3 + 0.08, 0.08, 1.7), BEAM, bevel=0.015)
        b.box((s * 1.3 - 0.11, -0.45, 0.0), (s * 1.3 + 0.11, 0.45, 0.14), BEAM, bevel=0.015)
        for z in (0.14, 1.55):
            b.box((s * 1.3 - 0.095, -0.095, z), (s * 1.3 + 0.095, 0.095, z + 0.12), IRON, bevel=0.01)
        pyramid(b, Vector((s * 1.3, 0, 1.7)), 0.09, 0.09, 0.16, IRON)
    for z, y in ((1.28, -0.06), (0.5, -0.1)):
        b.box((-1.3, y - 0.05, z), (1.3, y + 0.05, z + 0.11), BEAM, bevel=0.012)
    f = Facade((0, -0.2, 0), X, -Y)
    for k, u in enumerate((-1.0, -0.62, -0.24)):
        bar(f, b, (u, 0.12), (u + 0.02, 1.18), 0.035, 0.0, 0.022, IRON)
        f.prism(b, [(u - 0.036, 0.13), (u + 0.036, 0.13), (u, 0.0)], 0.0, 0.021, IRON, bevel=0)
        bar(f, b, (u - 0.15, 1.18), (u + 0.17, 1.18), 0.022, -0.015, 0.04, GILT if k == 1 else IRON)
        bar(f, b, (u + 0.01, 1.2), (u + 0.02, 1.44), 0.022, -0.01, 0.034, DOOR)
        frustum(b, (u + 0.02, -0.212), 0.035, 0.03, 1.43, 1.5, GILT if k == 1 else IRON, 8)
    for u in (0.18, 0.52):
        bar(f, b, (u, 0.02), (u, 1.62), 0.024, 0.0, 0.045, BEAM)
        f.prism(b, [(u, 1.32), (u + 0.2, 1.24), (u + 0.24, 1.42), (u + 0.2, 1.62), (u, 1.52)], 0.012, 0.034, IRON, bevel=0)
    bar(f, b, (0.86, 0.0), (0.88, 2.0), 0.02, 0.0, 0.04, BEAM)
    f.prism(b, [(0.82, 1.98), (0.94, 1.98), (0.93, 2.14), (0.88, 2.34), (0.83, 2.14)], 0.008, 0.032, IRON, bevel=0)
    return b, [], 0.35, {"blocks": [(-1.45, -0.42, 1.45, 0.42)]}


def door_pier():
    """A moulded pier, one either side of the minster's door, for a gargoyle
    to crouch on."""
    b = Builder()
    b.box((-0.85, -0.85, SKIRT), (0.85, 0.85, 0.3), DRESSED, bevel=0.03)
    b.box((-0.72, -0.72, 0.28), (0.72, 0.72, 1.72), WALL, bevel=0.03)
    b.box((-0.82, -0.82, 1.7), (0.82, 0.82, 1.84), DRESSED, bevel=0.03)
    b.box((-0.92, -0.92, 1.82), (0.92, 0.92, 2.0), DRESSED, bevel=0.03)
    for k, (o, r, n) in enumerate((((0, -0.72, 0), X, -Y), ((0, 0.72, 0), -X, Y), ((-0.72, 0, 0), -Y, -X), ((0.72, 0, 0), Y, X))):
        f = Facade(o, r, n)
        quatrefoil(f, b, 0, 1.0, 0.5, -0.03, 0.06)
        ring_stone(f, b, 0, 1.0, 0.1, 0.16, -0.02, 0.08, GILT, n=16)
    return b, [], 0.0, {"solids": [(-0.85, -0.85, 0, 0.85, 0.85, 3.9)]}


def tree_bed():
    """A raised kerb of worn stones round a tree's roots, full of dark
    earth (`arena_sim::hub::PLANTERS`: 1.5 m across its middle, 0.5 high)."""
    b = Builder()
    n = 14
    for k in range(n):
        a0, a1 = 2 * math.pi * k / n + 0.01, 2 * math.pi * (k + 1) / n - 0.01
        pts = [Vector((r * math.cos(a), r * math.sin(a), -0.1)) for r, a in ((1.14, a0), (1.5, a0), (1.5, a1), (1.14, a1))]
        b.solid(pts, Z * (0.6 - 0.006 * (k % 3)), DRESSED if k % 3 else WALL, bevel=0.03)
    octagon(b, (0, 0), 1.24, -0.1, 0.42, CLOTH)
    return b, [], 1.5, {}


STONE = {"wall": "church-wall-cut", "dressed": "plain-stone", "trim": "carved-trim", "gilt": "old-gilt", "fire": "coal-bed", "iron": "wrought-iron", "door": "oak-planks", "glass": "minster-glass", "slate": "slate",
         "cloth": "heavy-canvas", "floor": "dark-arcane"}
MINSTER_BUILDINGS = {
    "black-minster": {"design": black_minster, "palette": "minster", "sets": {**STONE, "wall": "church-wall", "floor": "floor-flags"}, "glow": {"glass": 2.8},
                      "roof": {"pitch": 45.0}, "occlusion_size": 4096,
                      "trims": [{"strip": "thorns", "z": (4.82, 5.24)}, {"strip": "thorns", "z": (12.6, 13.06)}]},
    "forge-hall": {"design": forge_hall, "soot": sooty, "palette": "minster", "sets": STONE, "glow": {"glass": 2.8}},
    "mirror-shrine": {"design": mirror_shrine, "palette": "minster-cold", "sets": {**STONE, "glass": "glass-frost"}, "glow": {"glass": 2.0}},
    "crag-gatehouse": {"design": crag_gatehouse, "palette": "minster", "sets": STONE, "glow": {"glass": 2.8}},
    "precinct": {"design": precinct, "palette": "minster", "sets": STONE, "occlusion_size": 4096},
    "close-brazier": {"design": close_brazier, "soot": bowl_charred, "palette": "minster", "sets": STONE, "glow": {"fire": 7.0}, "occlusion_size": 512},
    "vigil-fire": {"design": vigil_fire, "soot": charred, "palette": "minster", "sets": STONE, "glow": {"fire": 7.0}, "occlusion_size": 512},
    "close-bench": {"design": close_bench, "palette": "minster", "sets": STONE, "occlusion_size": 512},
    "yard-rack": {"design": yard_rack, "palette": "minster", "sets": STONE, "occlusion_size": 512},
    "door-pier": {"design": door_pier, "palette": "minster", "sets": STONE, "occlusion_size": 512},
    "tree-bed": {"design": tree_bed, "palette": "close-ground", "sets": {**STONE, "cloth": "yard-ground"}, "occlusion_size": 512},
}
