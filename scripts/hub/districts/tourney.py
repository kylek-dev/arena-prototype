"""The Tourney Field, the hub's second zone (ADR 0083), run into the build
script's namespace after the town's district files and using their parts.
It lies outside the town wall, south through the opened South Gate: a sand
field with the lists, a grandstand, striped pavilions round its edges and an
enterable champion's pavilion.

Canvas: the `plaster` role wears the library's canvas (`sets`), so striped
canvas alternates CLOTH (the palette's colour) and PLASTER (cream)."""

STRIPES = (CLOTH, PLASTER)


def canvas_ring(b, centre, r0, z0, r1, z1, n=16, colours=STRIPES, thick=0.04, start=0):
    """Thin canvas gores round an axis: a drum (r1 == r0), a frustum, or a
    cone to an apex (r1 = 0), each gore a colour in turn. Neighbouring gores
    meet at an angle, so no two share a plane."""
    low = ngon(centre, r0, z0, n)
    high = ngon(centre, r1, z1, n) if r1 > 0 else None
    apex = Vector((centre[0], centre[1], z1))
    for k in range(n):
        # Alternate gores' ends stand 4 mm apart, so neighbours' end faces
        # (which overlap where their thickness meets) never share a plane.
        lift = Z * 0.004 * (k % 2)
        a, c = low[k] - lift, low[(k + 1) % n] - lift
        pts = [a, c] + ([high[(k + 1) % n] + lift, high[k] + lift] if high else [apex])
        normal = (c - a).cross(pts[2] - a).normalized()
        mid = sum(pts, Vector()) / len(pts)
        if normal.dot(Vector((mid.x - centre[0], mid.y - centre[1], 0))) < 0:
            normal = -normal
        b.solid(pts, -normal * thick, colours[(k + start) % 2], bevel=0)


def valance(b, centre, r, z, n=16, drop=0.45, colours=STRIPES, start=1):
    """A scalloped valance hung round an eave ring: one pointed flap a face,
    each the other colour from the gore above it."""
    ring = ngon(centre, r, z, n)
    for k in range(n):
        a, c = ring[k], ring[(k + 1) % n]
        mid = (a + c) / 2
        out = Vector((mid.x - centre[0], mid.y - centre[1], 0)).normalized()
        a, c, mid = a + out * 0.012, c + out * 0.012, mid + out * 0.012
        pts = [a, c, c - Z * drop * 0.55, mid - Z * drop, a - Z * drop * 0.55]
        b.solid(pts, -out * 0.025, colours[(k + start) % 2], bevel=0)


def straight_valance(b, x0, x1, y, z, drop=0.45, width=1.0, colours=STRIPES, start=1, facing=-1):
    """A scalloped valance along x at `y`, hanging from `z`; `facing` is the
    side (-1 front, +1 back) it is seen from."""
    count = max(1, round((x1 - x0) / width))
    step = (x1 - x0) / count
    for k in range(count):
        a, c = x0 + k * step, x0 + (k + 1) * step
        pts = [(a, z), (c, z), (c, z - drop * 0.55), ((a + c) / 2, z - drop), (a, z - drop * 0.55)]
        b.solid([Vector((u, y, w)) for u, w in pts], Y * (-0.025 * facing), colours[(k + start) % 2], bevel=0)


def pennant(b, x, y, z, length=1.2, material=CLOTH):
    """A forked pennant flying along +x from a pole at (x, y) below `z`."""
    pts = [(x, z), (x + length, z - 0.12), (x + length * 0.8, z - 0.24), (x + length, z - 0.36), (x, z - 0.42)]
    b.solid([Vector((u, y - 0.012, w)) for u, w in pts], Y * 0.024, material, bevel=0)


def brazier(b, x, y, scale=1.0):
    """An iron fire bowl on three legs, coals and flames glowing in it."""
    s = scale
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.3
        rod(b, Vector((x + 0.42 * s * math.cos(a), y + 0.42 * s * math.sin(a), -0.02)),
            Vector((x + 0.28 * s * math.cos(a), y + 0.28 * s * math.sin(a), 0.82 * s)), 0.03 * s, IRON)
    frustum(b, (x, y), 0.22 * s, 0.45 * s, 0.72 * s, 0.98 * s, IRON, n=12)
    frustum(b, (x, y), 0.41 * s, 0.3 * s, 0.97 * s, 1.05 * s, FIRE, n=12)
    for k, (dx, dy, h) in enumerate(((0.0, 0.0, 0.55), (0.14, 0.08, 0.38), (-0.12, 0.1, 0.42), (0.02, -0.15, 0.34))):
        pyramid(b, Vector((x + dx * s, y + dy * s, 1.04 * s + 0.003 * k)), 0.09 * s, 0.09 * s, h * s, FIRE)


def kite_shield(b, at, along, out, z, size=0.5, field=CLOTH, boss=GILT):
    """A kite shield hung flat on a wall: `along` across it, `out` away
    from the wall, `z` its top."""
    along, out = Vector(along), Vector(out)
    shape = [(-0.5, 0.0), (0.5, 0.0), (0.5, -0.55), (0.0, -1.3), (-0.5, -0.55)]
    b.solid([Vector(at) + along * u * size + Z * (z + w * size) for u, w in shape], out * 0.04, field, bevel=0)
    cross = [(-0.09, -0.1), (0.09, -0.1), (0.09, -1.05), (-0.09, -1.05)]
    b.solid([Vector(at) + out * 0.04 + along * u * size + Z * (z + w * size) for u, w in cross], out * 0.012, boss, bevel=0)


# ------------------------------------------------------------ pavilion tents

def pavilion_tent():
    """A round pavilion of striped canvas: a drum wall pegged into the
    ground, a cone roof to a gilt finial and forked pennant, a scalloped
    valance, guy ropes to stakes, the door flap laced shut."""
    b = Builder()
    n, R, top = 16, 3.0, 3.3
    RE, ZE, PEAK = 3.4, 2.95, 6.6
    canvas_ring(b, (0, 0), R, SKIRT, R, top, n)
    canvas_ring(b, (0, 0), RE, ZE, 0.0, PEAK, n, start=1)
    valance(b, (0, 0), RE, ZE, n, start=0)
    octagon(b, (0, 0), 0.06, PEAK - 0.4, PEAK + 1.0, BEAM)
    octagon(b, (0, 0), 0.12, PEAK + 1.0, PEAK + 1.22, GILT, bevel=0.02)
    pennant(b, 0.06, 0.0, PEAK + 0.95, 1.3)
    f = round_face(R, 11, n)
    flap = [(-0.75, 0.0), (0.75, 0.0), (0.75, 2.2), (0.0, 2.6), (-0.75, 2.2)]
    f.prism(b, flap, 0.004, 0.03, CLOTH, bevel=0)
    for z in (0.7, 1.3, 1.9):
        f.prism(b, rect(-0.05, z, 0.05, z + 0.08), 0.03, 0.045, GILT, bevel=0)
    eaves = ngon((0, 0), RE, ZE, n)
    for k in range(0, n, 2):
        e = eaves[k]
        out = Vector((e.x, e.y, 0)).normalized()
        stake = out * (RE + 1.0) + Z * 0.22
        rod(b, e - out * 0.04 - Z * 0.02, stake, 0.012, PLASTER)
        b.box(stake - Vector((0.04, 0.04, 0.52)), stake + Vector((0.04, 0.04, 0.06)), BEAM, bevel=0)
    plan = {"interior": [], "doors": [], "blocks": [], "anchors": [],
            "solids": [(-RE, -RE, 0, RE, RE, PEAK)]}
    return b, [], RE + 1.05, plan


# ---------------------------------------------------- the champion's pavilion

CP_W, CP_D, CP_T = 6.0, 4.5, 0.12
CP_WALL, CP_RIDGE, CP_DOOR = 4.4, 7.6, (0.0, 3.6, 3.9)


def armour_stand(b, plan, x, y):
    """A suit of plate on a cross-armed stand, a crested helm on top."""
    b.box((x - 0.3, y - 0.3, -0.02), (x + 0.3, y + 0.3, 0.08), DOOR, bevel=0.01)
    b.box((x - 0.04, y - 0.04, 0.08), (x + 0.04, y + 0.04, 1.62), BEAM, bevel=0)
    b.box((x - 0.36, y - 0.035, 1.38), (x + 0.36, y + 0.035, 1.45), BEAM, bevel=0)
    b.box((x - 0.24, y - 0.15, 0.95), (x + 0.24, y + 0.13, 1.5), IRON, bevel=0.07)
    b.box((x - 0.27, y - 0.16, 0.86), (x + 0.27, y + 0.14, 0.97), IRON, bevel=0.03)
    for s in (-1, 1):
        b.box((x + s * 0.36 - 0.1, y - 0.1, 1.28), (x + s * 0.36 + 0.1, y + 0.1, 1.5), IRON, bevel=0.05)
    octagon(b, (x, y), 0.15, 1.56, 1.88, IRON, bevel=0.02)
    b.box((x - 0.03, y - 0.17, 1.86), (x + 0.03, y + 0.14, 2.02), GILT, bevel=0.01)
    b.box((x - 0.16, y - 0.155, 1.68), (x + 0.16, y - 0.145, 1.71), GLASS, bevel=0)
    plan["blocks"].append((x - 0.4, y - 0.35, x + 0.4, y + 0.35))


def sword_rack(fr, b, plan, a0, a1, d=0.06):
    """A rack of swords and a mace against a wall."""
    for a in (a0, a1):
        fr.box(b, a - 0.05, a + 0.05, -0.02, 1.4, d, d + 0.1, BEAM, bevel=0.008)
    fr.box(b, a0, a1, 1.15, 1.23, d - 0.01, d + 0.11, BEAM, bevel=0.006)
    fr.box(b, a0, a1, 0.12, 0.2, d + 0.12, d + 0.32, BEAM, bevel=0.006)
    for k, a in enumerate(linspace(a0 + 0.3, a1 - 0.3, 5)):
        fr.box(b, a - 0.025, a + 0.025, 0.2, 1.42 + 0.03 * (k % 2), d + 0.2, d + 0.22, IRON, bevel=0)
        fr.box(b, a - 0.12, a + 0.12, 1.3 + 0.03 * (k % 2), 1.34 + 0.03 * (k % 2), d + 0.17, d + 0.25, GILT, bevel=0)
        fr.box(b, a - 0.02, a + 0.02, 1.34 + 0.03 * (k % 2), 1.55 + 0.03 * (k % 2), d + 0.19, d + 0.23, DOOR, bevel=0)
    plan["blocks"].append(fr.rect(a0 - 0.1, a1 + 0.1, 0.0, d + 0.45))


def champions_pavilion():
    """The champion's marquee at the head of the field, open to visitors: a
    long tent of striped canvas on a plank deck, a ridge on two masts
    carrying gilt finials and pennants, scalloped valances, its door flaps
    tied back. Inside: plate on two stands, a rack of swords, a cot and a
    chest, a table, a brazier burning between the masts, banners and
    shields, lamps hung from the ridge."""
    W, D, T = CP_W, CP_D, CP_T
    b = Builder()
    u_door, w_door, h_door = CP_DOOR
    # The deck, its skirting boards into the ground.
    b.box((-W, -D, SKIRT), (W, D, FLOOR_Z), FLOOR, bevel=0)
    for (x0, y0, x1, y1) in ((-W - 0.05, -D - 0.05, W + 0.05, -D + 0.02), (-W - 0.05, D - 0.02, W + 0.05, D + 0.05),
                             (-W - 0.05, -D + 0.02, -W + 0.02, D - 0.02), (W - 0.02, -D + 0.02, W + 0.05, D - 0.02)):
        b.box((x0, y0, SKIRT - 0.02), (x1, y1, 0.06), DOOR, bevel=0)
    # Striped canvas walls: sides and back whole, the front round the door.
    stripe = 1.0
    def wall_x(x0, x1, y0, y1, z0, z1, k0=0):
        count = max(1, round((x1 - x0) / stripe))
        for k in range(count):
            a, c = x0 + (x1 - x0) * k / count, x0 + (x1 - x0) * (k + 1) / count
            b.box((a, y0, z0), (c, y1, z1), STRIPES[(k + k0) % 2], bevel=0)
    def wall_y(x0, x1, y0, y1, z0, z1, k0=0):
        count = max(1, round((y1 - y0) / stripe))
        for k in range(count):
            a, c = y0 + (y1 - y0) * k / count, y0 + (y1 - y0) * (k + 1) / count
            b.box((x0, a, z0), (x1, c, z1), STRIPES[(k + k0) % 2], bevel=0)
    wall_y(-W, -W + T, -D, D, 0.06, CP_WALL)
    wall_y(W - T, W, -D, D, 0.06, CP_WALL, 1)
    wall_x(-W + T, W - T, D - T, D, 0.06, CP_WALL)
    wall_x(-W + T, u_door - w_door / 2, -D, -D + T, 0.06, CP_WALL)
    wall_x(u_door + w_door / 2, W - T, -D, -D + T, 0.06, CP_WALL, 1)
    wall_x(u_door - w_door / 2, u_door + w_door / 2, -D, -D + T, h_door, CP_WALL, 1)
    for x in (-W, W):
        for y in (-D, D):
            b.box((x - 0.1, y - 0.1, SKIRT), (x + 0.1, y + 0.1, CP_WALL + 0.1), BEAM, bevel=0.012)
    for s in (-1, 1):
        x = u_door + s * w_door / 2
        b.box((x - 0.09, -D - 0.09, 0.0), (x + 0.09, -D + T + 0.02, h_door + 0.05), BEAM, bevel=0.01)
        # The door flap, drawn aside and tied.
        edge = x + s * 0.09
        tied = [(edge, h_door), (edge + s * 1.05, h_door), (edge + s * 0.55, 1.7), (edge + s * 0.62, 0.05), (edge + s * 0.12, 0.05)]
        b.solid([Vector((u, -D - 0.035, w)) for u, w in tied], Y * -0.03, CLOTH, bevel=0)
        b.box((edge + s * 0.38, -D - 0.09, 1.62), (edge + s * 0.66, -D - 0.06, 1.74), GILT, bevel=0)
    b.box((u_door - w_door / 2 - 0.12, -D - 0.11, h_door + 0.02), (u_door + w_door / 2 + 0.12, -D + T + 0.04, h_door + 0.18), BEAM, bevel=0.01)
    # Gable ends and the roof: stripes running down each slope.
    for s in (-1, 1):
        tri = [Vector((s * W, -D, CP_WALL)), Vector((s * W, D, CP_WALL)), Vector((s * W, 0, CP_RIDGE - 0.05))]
        b.solid(tri, X * (-s * T), PLASTER, bevel=0)
    over_x, over_y = 0.35, 0.4
    z_eave = CP_WALL - 0.15
    count = 12
    for k in range(count):
        x0 = -W - over_x + (2 * W + 2 * over_x) * k / count
        x1 = -W - over_x + (2 * W + 2 * over_x) * (k + 1) / count
        for s in (-1, 1):
            y_e = s * (D + over_y)
            pts = [Vector((x0, y_e, z_eave)), Vector((x1, y_e, z_eave)), Vector((x1, 0.0, CP_RIDGE)), Vector((x0, 0.0, CP_RIDGE))]
            b.solid(pts, -Z * 0.05, STRIPES[(k + (s > 0)) % 2], bevel=0)
    b.box((-W - over_x - 0.05, -0.1, CP_RIDGE - 0.06), (W + over_x + 0.05, 0.1, CP_RIDGE + 0.1), BEAM, bevel=0.012)
    straight_valance(b, -W - over_x + 0.02, W + over_x - 0.02, -D - over_y - 0.01, z_eave, facing=-1)
    straight_valance(b, -W - over_x + 0.02, W + over_x - 0.02, D + over_y + 0.01, z_eave, facing=1)
    # Masts through the ridge to gilt finials and pennants.
    for x in (-2.6, 2.6):
        octagon(b, (x, 0), 0.1, 0.0, CP_RIDGE + 1.3, BEAM)
        octagon(b, (x, 0), 0.16, CP_RIDGE + 1.3, CP_RIDGE + 1.55, GILT, bevel=0.03)
        pennant(b, x + 0.1, 0.0, CP_RIDGE + 1.2, 1.6)
    # A crest over the door.
    kite_shield(b, (0.0, -D - over_y - 0.05, 0.0), X, -Y, z_eave - 0.55, size=0.62, field=CLOTH)
    plan = {"interior": [(-W + T, -D + T, W - T, D - T)], "doors": [front_door_area(u_door, w_door, D, T)],
            "blocks": [], "anchors": [],
            "solids": plan_walls(W, D, T, CP_WALL, doors=((u_door, w_door, h_door),))
            + [(-W - over_x, -D - over_y, z_eave, W + over_x, D + over_y, CP_RIDGE + 0.1)]}
    # Inside.
    back = Frame((0, D - T, 0), (-1, 0, 0), (0, -1, 0))
    left = Frame((-W + T, 0, 0), (0, -1, 0), (1, 0, 0))
    right = Frame((W - T, 0, 0), (0, 1, 0), (-1, 0, 0))
    for x in (-2.6, 2.6):
        plan["blocks"].append((x - 0.2, -0.2, x + 0.2, 0.2))
    brazier(b, 0.0, 1.2)
    plan["blocks"].append((-0.55, 0.65, 0.55, 1.75))
    rug(b, 0.0, -1.7, 3.2, 2.2)
    bed(b, plan, -5.8, 1.2, -4.0, 4.3, blanket=CLOTH)
    chest(b, -4.9, 0.55)
    plan["blocks"].append((-5.45, 0.22, -4.35, 0.88))
    armour_stand(b, plan, -2.6, 3.7)
    armour_stand(b, plan, -0.9, 3.7)
    sword_rack(back, b, plan, -3.6, -1.2)
    dining_set(b, plan, 4.3, -1.2, 0.9, 2.4, seed=61)
    wall_banner(back, b, 0.6, 3.9, width=1.0, length=2.2)
    wall_banner(back, b, 4.6, 3.9, width=1.0, length=2.2)
    for fr, a in ((left, -1.2), (left, -3.0), (right, 1.6), (right, 3.4)):
        kite_shield(b, fr.at(a, 0, 0.01), fr.along, fr.inward, 3.0, size=0.5, field=CLOTH if a < 0 else PLASTER)
    for x in (-4.2, 0.0, 4.2):
        lamp = Vector((x, 0.0, 3.6))
        b.box((x - 0.02, -0.02, 3.75), (x + 0.02, 0.02, CP_RIDGE - 0.1), IRON, bevel=0)
        b.box(lamp - Vector((0.15, 0.15, 0.16)), lamp + Vector((0.15, 0.15, 0.16)), GLASS, bevel=0)
        b.box(lamp - Vector((0.06, 0.06, 0.1)), lamp + Vector((0.06, 0.06, 0.07)), FIRE, bevel=0)
        b.box(lamp + Vector((-0.18, -0.18, 0.16)), lamp + Vector((0.18, 0.18, 0.21)), IRON, bevel=0.005)
    plan["anchors"].extend([
        {"kind": "vendor", "at": (-1.75, 2.75), "dir": (0, -1), "note": "the armourer by the plate"},
        {"kind": "gather", "at": (-1.75, 1.6), "dir": (0, 1), "note": "a customer at the plate"},
        {"kind": "gather", "at": (2.9, -1.2), "dir": (1, 0), "note": "at the champion's table"},
        {"kind": "hearth", "at": (0.0, 0.2), "dir": (0, 1), "note": "round the brazier"},
    ])
    return b, [], D, plan


# ------------------------------------------------------------- the grandstand

GS_L, GS_D = 12.0, 3.0


def tourney_grandstand():
    """A timber grandstand facing the lists: four tiers of plank benches on
    a boarded frame, a backrest, a striped canopy on posts with a scalloped
    valance and pennants, a raised royal box in the middle hung with the
    town's banners."""
    L, D = GS_L, GS_D
    b = Builder()
    tiers, depth, rise = 4, 1.3, 0.55
    for k in range(tiers):
        y0 = -D + depth * k
        y1 = D if k == tiers - 1 else y0 + depth
        top = rise * (k + 1)
        b.box((-L, y0, SKIRT), (L, y1, top), DOOR, bevel=0)
        b.box((-L + 0.1, y0 - 0.1, top), (L - 0.1, y0 + 0.5, top + 0.07), FLOOR, bevel=0.01)
    top = rise * tiers
    b.box((-L, D - 0.16, top), (L, D, top + 1.1), DOOR, bevel=0)
    b.box((-L - 0.04, D - 0.2, top + 1.1), (L + 0.04, D + 0.04, top + 1.2), BEAM, bevel=0.01)
    for x in linspace(-L, L, 9):
        b.box((x - 0.1, -D - 0.09, SKIRT), (x + 0.1, -D + 0.05, rise - 0.02), BEAM, bevel=0.01)
    # Canopy posts at the front and back, a sloping striped canopy.
    z_back, z_front = 6.5, 5.6
    y_back, y_front = D + 0.15, -D - 0.5
    posts = linspace(-L, L, 5)
    for x in posts:
        b.box((x - 0.11, -D - 0.36, -0.02), (x + 0.11, -D - 0.14, z_front + 0.02), BEAM, bevel=0.012)
        b.box((x - 0.11, D + 0.02, top), (x + 0.11, D + 0.24, z_back + 0.02), BEAM, bevel=0.012)
        octagon(b, (x, -D - 0.25), 0.09, z_front + 0.04, z_front + 1.2, BEAM)
        octagon(b, (x, -D - 0.25), 0.14, z_front + 1.2, z_front + 1.4, GILT, bevel=0.02)
        pennant(b, x + 0.09, -D - 0.25, z_front + 1.15, 1.1)
    count = 16
    for k in range(count):
        x0, x1 = -L - 0.3 + (2 * L + 0.6) * k / count, -L - 0.3 + (2 * L + 0.6) * (k + 1) / count
        if -2.6 < (x0 + x1) / 2 < 2.6:
            continue
        pts = [Vector((x0, y_front, z_front + 0.06)), Vector((x1, y_front, z_front + 0.06)),
               Vector((x1, y_back, z_back + 0.06)), Vector((x0, y_back, z_back + 0.06))]
        b.solid(pts, -Z * 0.05, STRIPES[k % 2], bevel=0)
    straight_valance(b, -L - 0.28, -2.6, y_front - 0.01, z_front + 0.04, width=1.0, facing=-1)
    straight_valance(b, 2.6, L + 0.28, y_front - 0.01, z_front + 0.04, width=1.0, facing=-1)
    # The royal box: a gabled canopy higher than the rest, gilt-edged.
    rx, peak = 2.6, 8.2
    for s in (-1, 1):
        pts = [Vector((s * 0.0, y_front - 0.2, peak)), Vector((s * rx, y_front - 0.2, z_front + 0.5)),
               Vector((s * rx, y_back, z_front + 0.5)), Vector((0.0, y_back, peak))]
        b.solid(pts, -Z * 0.06, CLOTH, bevel=0)
    gable = [Vector((-rx + 0.1, y_front - 0.22, z_front + 0.5)), Vector((rx - 0.1, y_front - 0.22, z_front + 0.5)),
             Vector((0.0, y_front - 0.22, peak - 0.12))]
    b.solid(gable, Y * 0.04, GILT, bevel=0)
    inner = [Vector((-rx + 0.35, y_front - 0.24, z_front + 0.65)), Vector((rx - 0.35, y_front - 0.24, z_front + 0.65)),
             Vector((0.0, y_front - 0.24, peak - 0.4))]
    b.solid(inner, Y * 0.02, CLOTH, bevel=0)
    for x in (-rx, rx):
        b.box((x - 0.13, y_front - 0.3, -0.02), (x + 0.13, y_front - 0.04, z_front + 0.55), BEAM, bevel=0.012)
    octagon(b, (0, y_front - 0.15), 0.14, peak, peak + 0.4, GILT, bevel=0.02)
    pennant(b, 0.1, y_front - 0.15, peak + 0.9, 1.5)
    octagon(b, (0, y_front - 0.15), 0.05, peak + 0.4, peak + 1.0, BEAM)
    # Banners hung from the canopy's front edge and the royal box.
    f = Facade((0, y_front - 0.3, 0), X, -Y)
    for u in (-7.5, 7.5):
        outside_banner(f, b, u, z_front - 0.5, width=1.0, length=2.0)
    outside_banner(f, b, 0.0, z_front + 0.3, width=1.4, length=2.6)
    plan = {"interior": [], "doors": [], "blocks": [],
            "solids": [(-L - 0.3, -D - 0.4, 0, L + 0.3, D + 0.25, z_back + 0.1),
                       (-rx - 0.15, y_front - 0.35, z_front, rx + 0.15, y_back, peak + 0.4)],
            "anchors": [{"kind": "gather", "at": (0.0, -D - 2.2), "dir": (0, -1), "note": "the herald before the royal box"}]}
    return b, [], D + 0.4, plan


# --------------------------------------------------------------------- props

def tilt_barrier():
    """The tilt: a long planked barrier down the middle of the lists, a
    striped cloth over its rail, tall gilt-capped end posts with shields."""
    b = Builder()
    L = 18.0
    xs = linspace(-L, L, 19)
    for x in xs:
        b.box((x - 0.07, -0.07, SKIRT), (x + 0.07, 0.07, 1.55), BEAM, bevel=0.01)
    b.box((-L, -0.06, 1.35), (L, 0.06, 1.5), BEAM, bevel=0.01)
    b.box((-L, -0.04, 0.25), (L, 0.04, 1.05), DOOR, bevel=0)
    for k in range(len(xs) - 1):
        x0, x1 = xs[k] + 0.08, xs[k + 1] - 0.08
        b.box((x0, -0.09, 0.95), (x1, 0.09, 1.52), STRIPES[k % 2], bevel=0.02)
    for s in (-1, 1):
        x = s * (L + 0.25)
        b.box((x - 0.14, -0.14, SKIRT), (x + 0.14, 0.14, 2.4), BEAM, bevel=0.015)
        octagon(b, (x, 0), 0.17, 2.4, 2.65, GILT, bevel=0.03)
        kite_shield(b, (x + s * 0.14, 0.0, 0.0), (0, -s, 0), (s, 0, 0), 2.1, size=0.6, field=CLOTH)
        b.box((min(x, s * L), -0.06, 1.35), (max(x, s * L), 0.06, 1.5), BEAM, bevel=0.01)
    return prop(b, [(-L - 0.45, -0.3, L + 0.45, 0.3)], 0.3,
                [{"kind": "gather", "at": (-L - 1.4, -1.2), "dir": (1, 0), "note": "the lists marshal"}])


def lance_rack():
    """A rack of striped lances standing ready at the end of the lists."""
    b = Builder()
    for x in (-1.2, 1.2):
        b.box((x - 0.08, -0.3, -0.02), (x + 0.08, 0.3, 0.12), BEAM, bevel=0.01)
        b.box((x - 0.06, -0.06, 0.12), (x + 0.06, 0.06, 1.9), BEAM, bevel=0.01)
    b.box((-1.3, -0.05, 1.7), (1.3, 0.05, 1.8), BEAM, bevel=0.008)
    b.box((-1.3, 0.16, 0.12), (1.3, 0.3, 0.22), BEAM, bevel=0.008)
    for k, x in enumerate(linspace(-0.95, 0.95, 6)):
        foot, head = Vector((x, 0.23, 0.22)), Vector((x + 0.02 * (k % 2), -0.12, 4.3))
        rod(b, foot, head, 0.04, DOOR)
        along = (head - foot).normalized()
        rod(b, foot + along * 0.6, foot + along * 1.4, 0.065, STRIPES[k % 2])
        rod(b, foot + along * 2.2, foot + along * 3.0, 0.055, STRIPES[(k + 1) % 2])
        rod(b, head, head + along * 0.25, 0.03, GILT)
    return prop(b, [(-1.4, -0.4, 1.4, 0.4)], 0.4)


def archery_butt():
    """A straw archery butt on an oak stand, its painted face ringed red,
    white and gold, three arrows in it."""
    b = Builder()
    tilt = math.radians(12)
    n = Vector((0.0, -math.cos(tilt), math.sin(tilt)))
    up = Vector((0.0, math.sin(tilt), math.cos(tilt)))
    centre = Vector((0.0, 0.05, 1.15))
    disc = lambda r, t: [centre + n * t + (X * math.cos(2 * math.pi * k / 20) + up * math.sin(2 * math.pi * k / 20)) * r
                         for k in range(20)]
    b.solid(disc(0.68, 0.0), -n * 0.32, SLATE, bevel=0)
    for k, (r, material) in enumerate(((0.6, PLASTER), (0.45, CLOTH), (0.3, PLASTER), (0.15, GILT))):
        b.solid(disc(r, 0.004 + 0.01 * k), n * 0.01, material, bevel=0)
    for s in (-1, 1):
        rod(b, Vector((s * 0.62, -0.3, -0.02)), Vector((s * 0.5, 0.2, 1.75)), 0.05, BEAM)
        rod(b, Vector((s * 0.62, 0.65, -0.02)), Vector((s * 0.5, 0.25, 1.7)), 0.05, BEAM)
    b.box((-0.62, 0.12, 0.42), (0.62, 0.22, 0.5), BEAM, bevel=0.008)
    for k, (u, v) in enumerate(((0.08, 0.1), (-0.22, -0.05), (0.31, -0.27))):
        tip = centre + X * u + up * v - n * 0.1
        tail = tip + n * 0.75 + X * 0.03 * (k - 1)
        rod(b, tip, tail, 0.008, DOOR)
        rod(b, tail - n * 0.16, tail - n * 0.02, 0.022, CLOTH)
    return prop(b, [(-0.8, -0.5, 0.8, 0.75)], 0.5, [{"kind": "gather", "at": (0.0, -9.0), "dir": (0, 1), "note": "an archer's mark"}])


def camp_brazier():
    """A fire bowl on a ring of stones, lighting the field at night."""
    b = Builder()
    octagon(b, (0, 0), 0.55, SKIRT, 0.12, DRESSED, bevel=0.03)
    brazier(b, 0.0, 0.0, scale=1.1)
    return prop(b, [(-0.6, -0.6, 0.6, 0.6)], 0.6)


PALETTES["tent-red"] = {**PALETTES["tavern"], "cloth": (150, 40, 36), "plaster": (228, 216, 188)}
PALETTES["tent-blue"] = {**PALETTES["tavern"], "cloth": (40, 66, 132), "plaster": (228, 216, 188)}
PALETTES["tent-gold"] = {**PALETTES["tavern"], "cloth": (196, 150, 52), "plaster": (232, 222, 196)}
PALETTES["tent-green"] = {**PALETTES["tavern"], "cloth": (52, 104, 64), "plaster": (228, 216, 188)}
TENT_SETS = {"plaster": "canvas", "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear",
             "dressed": "dressed-stone", "wall": {"set": "fieldstone", "saturation": 0.45}, "slate": "thatch"}
for name, design, palette, size in (
    ("pavilion-tent-red", pavilion_tent, "tent-red", 1024), ("pavilion-tent-blue", pavilion_tent, "tent-blue", 1024),
    ("pavilion-tent-gold", pavilion_tent, "tent-gold", 1024), ("champions-pavilion", champions_pavilion, "tent-red", None),
    ("tourney-grandstand", tourney_grandstand, "tent-blue", None), ("tilt-barrier", tilt_barrier, "tent-red", 1024),
    ("lance-rack", lance_rack, "tent-gold", 1024), ("archery-butt", archery_butt, "tent-red", 1024),
    ("camp-brazier", camp_brazier, "tavern", 1024),
):
    TOWN_BUILDINGS[name] = {"design": design, "palette": palette, "sets": TENT_SETS,
                            **({"occlusion_size": size} if size else {})}
