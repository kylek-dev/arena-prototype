"""The Tourney Field, the hub's second zone (ADR 0083), run into the build
script's namespace after the town's district files and using their parts.
It lies outside the town wall, south through the opened South Gate: a sand
field with the lists, a grandstand, striped pavilions round its edges and an
enterable champion's pavilion.

Canvas: the `plaster` role wears the library's canvas (`sets`), so striped
canvas alternates CLOTH (the palette's colour) and PLASTER (cream)."""

STRIPES = (CLOTH, PLASTER)
# The embroidered trim's two strips (`fit`): its wide scroll band on WALL
# faces, its narrow chain border on COPPER faces.
EMBROIDERY, HEM = WALL, COPPER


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


def tassel(b, x, y, z):
    """A gilt tassel hanging from (x, y, z): a cord and a flared bell."""
    frustum(b, (x, y), 0.012, 0.012, z - 0.08, z + 0.005, GILT, n=6)
    frustum(b, (x, y), 0.05, 0.018, z - 0.2, z - 0.08, GILT, n=8)


def valance(b, centre, r, z, n=16, band=0.45, drop=0.4, colours=STRIPES, start=1):
    """A two-tier valance round an eave ring: an embroidered band, then
    pointed dags in turn under it, a gilt tassel at each point."""
    canvas_ring(b, centre, r + 0.012, z - band, r + 0.012, z, n, (EMBROIDERY, EMBROIDERY), thick=0.02)
    ring = ngon(centre, r + 0.018, z - band, n)
    for k in range(n):
        # Neighbouring dags overlap at the corners: alternate tops 4 mm apart.
        a, c = ring[k] - Z * 0.004 * (k % 2), ring[(k + 1) % n] - Z * 0.004 * (k % 2)
        mid = (a + c) / 2
        out = Vector((mid.x - centre[0], mid.y - centre[1], 0)).normalized()
        pts = [a, c, c - Z * drop * 0.5, mid - Z * drop, a - Z * drop * 0.5]
        b.solid(pts, -out * 0.032, colours[(k + start) % 2], bevel=0)
        tip = mid - Z * drop + out * 0.01
        tassel(b, tip.x, tip.y, tip.z)


def straight_valance(b, x0, x1, y, z, band=0.4, drop=0.35, width=1.0, colours=STRIPES, start=1, facing=-1):
    """A two-tier valance along x at `y` hanging from `z`: an embroidered
    band, pointed dags under it with gilt tassels; `facing` is the side
    (-1 front, +1 back) it is seen from."""
    out = Y * facing
    b.solid([Vector((x0, y, z - band)), Vector((x1, y, z - band)), Vector((x1, y, z)), Vector((x0, y, z))],
            -out * 0.02, EMBROIDERY, bevel=0)
    count = max(1, round((x1 - x0) / width))
    step = (x1 - x0) / count
    y_dag = y + facing * 0.006
    for k in range(count):
        a, c = x0 + k * step + 0.003, x0 + (k + 1) * step - 0.003
        top = z - band
        pts = [(a, top), (c, top), (c, top - drop * 0.5), ((a + c) / 2, top - drop), (a, top - drop * 0.5)]
        b.solid([Vector((u, y_dag, w)) for u, w in pts], -out * 0.025, colours[(k + start) % 2], bevel=0)
        tassel(b, (a + c) / 2, y_dag + facing * 0.01, top - drop)


def hem(b, p0, p1, z0, z1, out, material=HEM):
    """A flat embroidered strip from p0 to p1 (ground points) between two
    heights, its face toward `out`."""
    p0, p1, out = Vector(p0), Vector(p1), Vector(out)
    b.solid([p0 + Z * z0, p1 + Z * z0, p1 + Z * z1, p0 + Z * z1], -out * 0.012, material, bevel=0)


def finial(b, x, y, z, s=1.0):
    """A turned gilt finial standing at (x, y, z): collar, ball, neck and
    spike."""
    frustum(b, (x, y), 0.07 * s, 0.09 * s, z, z + 0.05 * s, GILT, n=12)
    frustum(b, (x, y), 0.09 * s, 0.15 * s, z + 0.05 * s, z + 0.13 * s, GILT, n=12)
    frustum(b, (x, y), 0.15 * s, 0.07 * s, z + 0.13 * s, z + 0.24 * s, GILT, n=12)
    frustum(b, (x, y), 0.05 * s, 0.0, z + 0.24 * s, z + 0.52 * s, GILT, n=12)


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


def kite_shield(b, at, along, out, z, size=0.5, field=CLOTH, charge=GILT):
    """A kite shield hung flat on a wall: a gilt rim round a painted field
    and a gilt cross; `along` across it, `out` away from the wall, `z` its
    top."""
    along, out, at = Vector(along), Vector(out), Vector(at)
    shape = [(-0.5, 0.0), (0.5, 0.0), (0.5, -0.55), (0.0, -1.3), (-0.5, -0.55)]
    put = lambda pts, t: [at + out * t + along * u * size + Z * (z + w * size) for u, w in pts]
    b.solid(put(shape, 0.0), out * 0.035, GILT, bevel=0)
    inner = [(u * 0.82, -0.08 + (w + 0.08) * 0.84) for u, w in shape]
    b.solid(put(inner, 0.035), out * 0.012, field, bevel=0)
    for pts in ([(-0.07, -0.14), (0.07, -0.14), (0.07, -1.0), (-0.07, -1.0)],
                [(-0.34, -0.42), (0.34, -0.42), (0.34, -0.54), (-0.34, -0.54)]):
        b.solid(put(pts, 0.047 if pts[0][0] > -0.1 else 0.051), out * 0.01, charge, bevel=0)


# ------------------------------------------------------------ pavilion tents

def pavilion_tent():
    """A round pavilion of heavy striped canvas: a drum wall pegged into
    the ground with an embroidered hem and seam bands, painted shields, a
    cone roof under a two-tier valance with gilt tassels, an embroidered
    crown and a turned gilt finial with a forked pennant, guy ropes to
    stakes, and a canopy on two poles over the laced door."""
    b = Builder()
    n, R, top = 16, 3.0, 3.3
    RE, ZE, PEAK = 3.4, 2.95, 6.6
    canvas_ring(b, (0, 0), R, SKIRT, R, top, n)
    canvas_ring(b, (0, 0), R + 0.015, 0.02, R + 0.015, 0.42, n, (HEM, HEM), thick=0.02)
    # Seam bands down the drum's joints, flat across each joint.
    for k, v in enumerate(ngon((0, 0), R + 0.02, 0.0, n)):
        if k in (11, 12):
            continue
        radial = Vector((v.x, v.y, 0)).normalized()
        tangent = Z.cross(radial)
        hem(b, v - tangent * 0.05, v + tangent * 0.05, 0.42, 2.2 + 0.004 * (k % 2), radial)
    canvas_ring(b, (0, 0), RE, ZE, 0.0, PEAK, n, start=1)
    valance(b, (0, 0), RE, ZE, n, start=0)
    # The crown: an embroidered collar where the cone narrows, a cap, the finial.
    rc = 0.62
    zc = PEAK - rc * (PEAK - ZE) / RE
    canvas_ring(b, (0, 0), rc, zc - 0.02, rc, zc + 0.42, n, (EMBROIDERY, EMBROIDERY), thick=0.02)
    frustum(b, (0, 0), rc + 0.03, 0.1, zc + 0.42, zc + 0.7, CLOTH, n=n)
    octagon(b, (0, 0), 0.06, zc + 0.6, PEAK + 0.9, BEAM)
    finial(b, 0.0, 0.0, PEAK + 0.9, 1.2)
    pennant(b, 0.06, 0.0, PEAK + 0.85, 1.4)
    # Painted shields round the drum.
    for k in (3, 7, 15):
        f = round_face(R, k, n)
        kite_shield(b, f.at(0.0, 0.0, 0.025), f.right, f.normal, 2.05, size=0.55, field=PLASTER if k % 2 else CLOTH)
    # The door: a laced flap edged with embroidery under a canopy on poles.
    f = round_face(R, 11, n)
    flap = [(-0.75, 0.0), (0.75, 0.0), (0.75, 2.2), (0.0, 2.6), (-0.75, 2.2)]
    f.prism(b, flap, 0.004, 0.03, CLOTH, bevel=0)
    for u0, u1, z0, z1 in ((-0.75, -0.65, 0.0, 2.2), (0.65, 0.75, 0.0, 2.2)):
        f.prism(b, rect(u0, z0, u1, z1), 0.03, 0.04, HEM, bevel=0)
    for z in (0.7, 1.3, 1.9):
        f.prism(b, rect(-0.05, z, 0.05, z + 0.08), 0.03, 0.045, GILT, bevel=0)
    face_y = -R * math.cos(math.pi / n)
    y_out = -(R + 1.35)
    for x in (-1.15, 1.15):
        b.box((x - 0.05, y_out - 0.05, SKIRT), (x + 0.05, y_out + 0.05, 2.62), BEAM, bevel=0.008)
        finial(b, x, y_out, 2.62, 0.45)
    b.solid([Vector((-1.25, face_y + 0.05, 2.98)), Vector((1.25, face_y + 0.05, 2.98)),
             Vector((1.25, y_out - 0.08, 2.62)), Vector((-1.25, y_out - 0.08, 2.62))], -Z * 0.04, CLOTH, bevel=0)
    straight_valance(b, -1.25, 1.25, y_out - 0.09, 2.6, band=0.22, drop=0.22, width=0.62, facing=-1)
    eaves = ngon((0, 0), RE, ZE, n)
    for k in range(0, n, 2):
        e = eaves[k]
        out = Vector((e.x, e.y, 0)).normalized()
        stake = out * (RE + 1.0) + Z * 0.22
        rod(b, e - out * 0.04 - Z * 0.02, stake, 0.012, PLASTER)
        b.box(stake - Vector((0.04, 0.04, 0.52)), stake + Vector((0.04, 0.04, 0.06)), BEAM, bevel=0)
    plan = {"interior": [], "doors": [], "blocks": [], "anchors": [],
            "solids": [(-RE, -RE, 0, RE, RE, PEAK), (-1.3, y_out - 0.1, 0, 1.3, -RE, 2.9)]}
    return b, [], RE + 1.05, plan


# ---------------------------------------------------- the champion's pavilion

CP_W, CP_D, CP_T = 6.0, 4.5, 0.12
CP_WALL, CP_RIDGE, CP_DOOR = 4.4, 7.6, (0.0, 3.6, 3.9)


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
    hem(b, (u_door - w_door / 2 - 0.1, -D - 0.123, 0), (u_door + w_door / 2 + 0.1, -D - 0.123, 0), h_door + 0.04, h_door + 0.16, -Y)
    # An embroidered hem round the foot of the walls.
    for x0, x1 in ((-W + 0.1, u_door - w_door / 2 - 0.1), (u_door + w_door / 2 + 0.1, W - 0.1)):
        hem(b, (x0, -D - 0.013, 0), (x1, -D - 0.013, 0), 0.08, 0.4, -Y)
    hem(b, (W - 0.1, D + 0.013, 0), (-W + 0.1, D + 0.013, 0), 0.08, 0.4, Y)
    for sx in (-1, 1):
        hem(b, (sx * (W + 0.013), -D + 0.1, 0), (sx * (W + 0.013), D - 0.1, 0), 0.08, 0.4, X * sx)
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
        finial(b, x, 0.0, CP_RIDGE + 1.3, 1.1)
        pennant(b, x + 0.1, 0.0, CP_RIDGE + 1.2, 1.6)
    # Crests: on the valance over the door and on each gable.
    kite_shield(b, (0.0, -D - over_y - 0.06, 0.0), X, -Y, z_eave + 0.02, size=0.45, field=PLASTER)
    for sx in (-1, 1):
        kite_shield(b, (sx * (W + 0.002), 0.0, 0.0), Y * -sx, X * sx, 6.5, size=0.62, field=CLOTH)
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
    # The user's training dummy, as practice targets: one lacquered red, one
    # as made (ADR 0083).
    plan["inserts"] = [("training-dummy", (-2.6, 3.65, FLOOR_Z), 0.0, (235, 165, 140)),
                       ("training-dummy", (-0.9, 3.65, FLOOR_Z), 0.0, None)]
    for x in (-2.6, -0.9):
        plan["blocks"].append((x - 0.45, 3.25, x + 0.45, 4.05))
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
    xs = linspace(-L, L, 9)
    for x in xs:
        b.box((x - 0.1, -D - 0.09, SKIRT), (x + 0.1, -D + 0.05, rise - 0.02), BEAM, bevel=0.01)
    for x0, x1 in zip(xs, xs[1:]):
        hem(b, (x0 + 0.11, -D - 0.013, 0), (x1 - 0.11, -D - 0.013, 0), 0.06, 0.48, -Y, EMBROIDERY)
    # Canopy posts at the front and back, a sloping striped canopy.
    z_back, z_front = 6.5, 5.6
    y_back, y_front = D + 0.15, -D - 0.5
    posts = linspace(-L, L, 5)
    for x in posts:
        b.box((x - 0.11, -D - 0.36, -0.02), (x + 0.11, -D - 0.14, z_front + 0.02), BEAM, bevel=0.012)
        b.box((x - 0.11, D + 0.02, top), (x + 0.11, D + 0.24, z_back + 0.02), BEAM, bevel=0.012)
        octagon(b, (x, -D - 0.25), 0.09, z_front + 0.04, z_front + 1.2, BEAM)
        finial(b, x, -D - 0.25, z_front + 1.2, 0.6)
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
    # Its gable: cloth over an embroidered band, gilt-roped edges, a crest.
    gable = [Vector((-rx + 0.1, y_front - 0.22, z_front + 0.5)), Vector((rx - 0.1, y_front - 0.22, z_front + 0.5)),
             Vector((0.0, y_front - 0.22, peak - 0.12))]
    b.solid(gable, Y * 0.04, CLOTH, bevel=0)
    hem(b, (-rx + 0.45, y_front - 0.235, 0), (rx - 0.45, y_front - 0.235, 0), z_front + 0.52, z_front + 0.9, -Y, EMBROIDERY)
    for sx in (-1, 1):
        y = y_front - 0.25 - 0.012 * (sx > 0)
        rod(b, Vector((sx * (rx - 0.1), y, z_front + 0.5)), Vector((0.0, y, peak - 0.12)), 0.045, GILT)
    kite_shield(b, (0.0, y_front - 0.24, 0.0), X, -Y, peak - 0.75, size=0.72, field=PLASTER)
    for x in (-rx, rx):
        b.box((x - 0.13, y_front - 0.3, -0.02), (x + 0.13, y_front - 0.04, z_front + 0.55), BEAM, bevel=0.012)
    octagon(b, (0, y_front - 0.15), 0.05, peak - 0.3, peak + 0.9, BEAM)
    finial(b, 0.0, y_front - 0.15, peak + 0.9, 0.8)
    pennant(b, 0.08, y_front - 0.15, peak + 0.85, 1.5)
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
        for sy in (-1, 1):
            hem(b, (x0 + 0.03, sy * 0.103, 0), (x1 - 0.03, sy * 0.103, 0), 0.97, 1.1, Y * sy)
    for s in (-1, 1):
        x = s * (L + 0.25)
        b.box((x - 0.14, -0.14, SKIRT), (x + 0.14, 0.14, 2.4), BEAM, bevel=0.015)
        finial(b, x, 0.0, 2.4, 0.9)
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


def palisade():
    """Six metres of palisade round the camp: sharpened logs of uneven
    height on a sunken foot, two rails and raking braces behind (+y)."""
    b = Builder()
    rng = random.Random(83)
    xs = linspace(-2.85, 2.85, 20)
    for k, x in enumerate(xs):
        top = rng.uniform(2.45, 2.85)
        r = 0.15 + 0.004 * (k % 2)
        octagon(b, (x, 0.0), r, SKIRT, top, DOOR)
        frustum(b, (x, 0.0), r, 0.0, top, top + rng.uniform(0.3, 0.42), DOOR, n=8, phase=0.0)
    for z in (0.85, 1.95):
        b.box((-3.0, 0.16, z), (3.0, 0.28, z + 0.14), BEAM, bevel=0.01)
    for x in (-1.5, 1.5):
        rod(b, Vector((x, 0.22, 2.1)), Vector((x + 0.05, 1.3, -0.05)), 0.07, BEAM)
    # Its braces stop bodies inside; the logs stand on the camp's edge and
    # keep the camera out.
    b_, cutters, front, plan = prop(b, [(-3.0, 0.25, 3.0, 1.4)], 0.2)
    plan["solids"] = [(-3.0, -0.2, 0.0, 3.0, 0.2, 2.6)]
    return b_, cutters, front, plan


def palisade_gate():
    """The camp's south gate: two great posts under a lintel with a gilt
    finial, shut plank doors bound in iron, a palisade's width."""
    b = Builder()
    for x in (-2.75, 2.75):
        octagon(b, (x, 0.0), 0.24, SKIRT, 3.9, DOOR)
        frustum(b, (x, 0.0), 0.24, 0.0, 3.9, 4.35, DOOR, n=8, phase=0.0)
    b.box((-3.0, -0.18, 3.4), (3.0, 0.18, 3.72), BEAM, bevel=0.015)
    finial(b, 0.0, 0.0, 3.72, 1.0)
    for s in (-1, 1):
        x0, x1 = sorted((s * 0.01, s * 2.5))
        b.box((x0, -0.08, 0.0), (x1, 0.08, 3.3), DOOR, bevel=0)
        for z in (0.5, 1.6, 2.7):
            b.box((x0 + 0.08, -0.11, z), (x1 - 0.08, -0.08, z + 0.12), IRON, bevel=0)
        b.box((s * 0.25 - 0.06, -0.13, 1.4), (s * 0.25 + 0.06, -0.11, 1.75), IRON, bevel=0)
    b_, cutters, front, plan = prop(b, [], 0.3)
    plan["solids"] = [(-3.0, -0.3, 0.0, 3.0, 0.3, 3.7)]
    return b_, cutters, front, plan


PALETTES["tent-red"] = {**PALETTES["tavern"], "cloth": (150, 40, 36), "plaster": (232, 220, 192)}
PALETTES["tent-blue"] = {**PALETTES["tavern"], "cloth": (40, 66, 132), "plaster": (232, 220, 192)}
PALETTES["tent-gold"] = {**PALETTES["tavern"], "cloth": (196, 150, 52), "plaster": (236, 226, 200)}
# The embroidered trim's ground per palette (None: its own red).
GROUNDS = {"tent-red": None, "tent-blue": (30, 46, 104), "tent-gold": None, "tavern": None}
# Its two strips, as v spans of the set bottom to top: the wide scroll band
# and the narrow chain border.
TENT_FIT = {"wall": (0.27, 0.73), "copper": (0.025, 0.13)}


def tent_sets(palette):
    trim = {"set": "embroidered-trim", **({"ground": GROUNDS[palette]} if GROUNDS[palette] else {})}
    return {"cloth": "heavy-canvas", "plaster": "heavy-canvas", "wall": trim, "copper": trim, "door": "oak-planks",
            "iron": "wrought-iron", "glass": "glass-clear", "dressed": "dressed-stone", "slate": "thatch"}


for name, design, palette, size in (
    ("pavilion-tent-red", pavilion_tent, "tent-red", 1024), ("pavilion-tent-blue", pavilion_tent, "tent-blue", 1024),
    ("pavilion-tent-gold", pavilion_tent, "tent-gold", 1024), ("champions-pavilion", champions_pavilion, "tent-red", None),
    ("tourney-grandstand", tourney_grandstand, "tent-blue", None), ("tilt-barrier", tilt_barrier, "tent-red", 1024),
    ("lance-rack", lance_rack, "tent-gold", 1024), ("archery-butt", archery_butt, "tent-red", 1024),
    ("camp-brazier", camp_brazier, "tavern", 1024), ("palisade", palisade, "tavern", 512),
    ("palisade-gate", palisade_gate, "tavern", 512),
):
    TOWN_BUILDINGS[name] = {"design": design, "palette": palette, "sets": tent_sets(palette), "fit": TENT_FIT,
                            **({"occlusion_size": size} if size else {})}
