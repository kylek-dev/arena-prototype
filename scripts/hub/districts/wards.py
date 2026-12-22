"""The town's back wards (ADR 0084), run into the build script's namespace
after the other town files, using their parts: the landmarks that fill the
quarters between the districts. A chapel with a bell tower, the town hall
under a clock turret, the Drover's Rest inn and its stables by the gate, a
bakery with a domed bread oven, a merchants' warehouse with a hoist, and
the watch barracks. All sealed: they frame the back streets, nobody goes
in."""


def gabled_porch(f, b, u, w, h, depth=1.8, pitch=0.85):
    """A stone porch round a door at u: two dressed piers, a lintel, a
    walled gable under two slate slabs, a gilt cross on its apex."""
    for s in (-1, 1):
        u0, u1 = sorted((u + s * (w / 2 + 0.05), u + s * (w / 2 + 0.42)))
        f.prism(b, rect(u0, SKIRT, u1, h), -0.05, depth, DRESSED, bevel=0.012)
    f.prism(b, rect(u - w / 2 - 0.42, h, u + w / 2 + 0.42, h + 0.32), -0.05, depth + 0.004, DRESSED, bevel=0.012)
    half = w / 2 + 0.42
    apex = h + 0.32 + half * pitch
    b.solid([f.at(u - half, h + 0.32, depth - 0.02), f.at(u + half, h + 0.32, depth - 0.02), f.at(u, apex, depth - 0.02)],
            -f.normal * (depth + 0.03), WALL, bevel=0)
    for s in (-1, 1):
        lo = f.at(u + s * (half + 0.25), h + 0.32 - 0.25 * pitch, 0.0)
        hi = f.at(u, apex + 0.04, 0.0)
        out = f.normal * (depth + 0.25 + 0.006 * (s > 0))
        b.solid([lo - f.normal * 0.05, hi - f.normal * (0.05 + 0.006 * (s > 0)), hi + out, lo + out], Z * 0.16, SLATE,
                bevel=0)
    top = f.at(u, apex + 0.2, depth + 0.1)
    b.box(top - Vector((0.05, 0.05, 0.0)) + Z * 0.0, top + Vector((0.05, 0.05, 0.9)), GILT, bevel=0)
    bar = top + Z * 0.55
    b.box(bar - f.right * 0.28 - Vector((0, 0, 0.05)) - f.normal * 0.04,
          bar + f.right * 0.28 + Vector((0, 0, 0.05)) + f.normal * 0.04, GILT, bevel=0)


def stepped_buttress(f, b, u, z_top, out=0.75, width=0.62):
    """A stepped buttress against a wall: a broad foot and a narrower,
    shallower upper stage, both dressed stone."""
    f.prism(b, rect(u - width / 2, SKIRT, u + width / 2, z_top * 0.6), -0.05, out, DRESSED, bevel=0.012)
    f.prism(b, rect(u - width / 2 + 0.05, z_top * 0.6 - 0.02, u + width / 2 - 0.05, z_top), -0.05, out * 0.6, DRESSED,
            bevel=0.012)


# ------------------------------------------------------------------ chapel

def chapel():
    """A grey stone chapel of the old faith: tall lancet windows between
    stepped buttresses, a gabled porch with a gilt cross over the door, a
    steep slate roof, and at its west end a square bell tower open at the
    top on all four sides, its bell hung inside, under a slate spire and a
    gilt finial. About 20 m to the finial."""
    W, D, G = 7.0, 4.0, 7.0
    TX, TH, TS = -W - 1.6, 13.0, 1.85

    def extras(b, faces, up_faces, top):
        for name in ("front", "back"):
            f = faces[name]
            for u in (-4.3, 4.3):
                stepped_buttress(f, b, u, 5.8)
        gabled_porch(faces["front"], b, 0.0, 1.7, 3.2)
        for u in (-2.2, 2.2):
            glow_lantern(faces["front"], b, u, 2.6)

    b, solids, front, plan = town_house(
        W, D, G, E=G, pitch=56.0, thick=0.3, course=0.25, framed=False, gable_material=WALL,
        door=("closed", 0.0, 1.5, 2.9),
        windows={"front": [(u, 0.8, 2.8, 2.4, False) for u in (-5.6, -2.9, 2.9, 5.6)],
                 "back": [(u, 0.8, 2.8, 2.4, False) for u in (-5.6, -2.9, 0.0, 2.9, 5.6)],
                 "right": [(0.0, 1.1, 3.2, 2.6, False)]},
        extras=extras)
    # The bell tower: a solid stone shaft with dressed string courses, its
    # belfry cut through both ways, a slate spire.
    tower, tcut = Builder(1200000), Builder(1300000)
    tower.box((TX - TS, -TS, SKIRT), (TX + TS, TS, TH), WALL, bevel=0)
    for z in (G + 0.05, TH - 3.3):
        b.box((TX - TS - 0.12, -TS - 0.12, z), (TX + TS + 0.12, TS + 0.12, z + 0.24), DRESSED, bevel=0.012)
    b.box((TX - TS - 0.2, -TS - 0.2, TH - 0.02), (TX + TS + 0.2, TS + 0.2, TH + 0.3), DRESSED, bevel=0.012)
    b.box((TX - TS - 0.15, -TS - 0.15, SKIRT + 0.1), (TX + TS + 0.15, TS + 0.15, 0.7), DRESSED, bevel=0.015)
    w, spring = 1.5, TH - 2.0
    for along in (X, Y):
        side = Y if along is X else X
        arch = [(-w / 2, TH - 3.0)] + [(-w / 2 * math.cos(math.pi * k / 8), spring + w / 2 * math.sin(math.pi * k / 8))
                                       for k in range(9)] + [(w / 2, TH - 3.0)]
        base = Vector((TX, 0, 0)) - side * (TS + 0.1)
        tcut.solid([base + along * u + Z * z for u, z in arch], side * (2 * TS + 0.2), WALL, bevel=0)
    frustum(b, (TX, 0), 0.5, 0.36, TH - 2.4, TH - 1.6, COPPER, n=12)
    frustum(b, (TX, 0), 0.62, 0.5, TH - 2.62, TH - 2.4, COPPER, n=12)
    b.box((TX - TS + 0.1, -0.06, TH - 1.62), (TX + TS - 0.1, 0.06, TH - 1.48), BEAM, bevel=0)
    for k in range(4):
        tower_window = Facade(Vector((TX, 0, 0)) + Vector(((-TS, 0, 0), (0, -TS, 0), (TS, 0, 0), (0, TS, 0))[k]),
                              (-Y, X, Y, -X)[k], (-X, -Y, X, Y)[k])
        if k != 2:
            town_window(tower_window, b, tcut, 0.0, 0.5, 1.4, 4.0, 0.6, shutters=False, through=False)
    frustum(b, (TX, 0), (TS + 0.32) * math.sqrt(2), 0.0, TH + 0.28, TH + 6.4, SLATE, n=4)
    finial(b, TX, 0.0, TH + 6.2, 1.3)
    solids.append((tower, tcut))
    plan["solids"].append((TX - TS - 0.2, -TS - 0.2, 0, TX + TS + 0.2, TS + 0.2, TH + 0.3))
    return b, solids, front, plan


# ---------------------------------------------------------------- town hall

def clock_face(f, b, u, z, r=0.75, t=0.0):
    """A clock dial on a face: a gilt ring round a cream face, twelve gilt
    hour marks, iron hands at ten past ten."""
    n = 24
    ring = lambda rr, tt: [f.at(u + rr * math.cos(2 * math.pi * k / n), z + rr * math.sin(2 * math.pi * k / n), tt)
                           for k in range(n)]
    b.solid(ring(r, t), f.normal * 0.06, GILT, bevel=0)
    b.solid(ring(r * 0.86, t + 0.06), f.normal * 0.012, PLASTER, bevel=0)
    for k in range(12):
        a = 2 * math.pi * k / 12
        c = Vector((math.cos(a), math.sin(a)))
        p = [(c * r * 0.68 + Vector((-c.y, c.x)) * s * 0.03) for s in (-1, 1)]
        q = [(c * r * 0.8 + Vector((-c.y, c.x)) * s * 0.03) for s in (-1, 1)]
        b.solid([f.at(u + v.x, z + v.y, t + 0.072) for v in (p[0], p[1], q[1], q[0])], f.normal * 0.008, GILT, bevel=0)
    for a, length, width, lift in ((math.radians(60), 0.42, 0.04, 0.08), (math.radians(150), 0.6, 0.03, 0.088)):
        c = Vector((math.cos(a), math.sin(a)))
        side = Vector((-c.y, c.x)) * width
        pts = [-side, side, c * length + side * 0.3, c * length - side * 0.3]
        b.solid([f.at(u + v.x, z + v.y, t + lift) for v in pts], f.normal * 0.008, IRON, bevel=0)


def town_hall():
    """The town hall: an ashlar ground floor with a broad double door up two
    steps, banners and lanterns, a jettied plastered and close-studded
    council storey with the town's arms, a steep slate roof, and astride
    its ridge a square clock turret with a dial on each long face under an
    open octagonal lantern, a slate cap and a gilt finial."""
    W, D, G, E, J = 8.5, 5.0, 4.4, 8.4, 0.4
    PITCH = 52.0

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        for k, (w, t) in enumerate(((3.6, 0.95), (3.0, 0.5))):
            f.prism(b, rect(-w / 2, SKIRT, w / 2, 0.18 * (k + 1)), -0.05, t, DRESSED, bevel=0.012)
        for u in (-2.1, 2.1):
            outside_banner(f, b, u, 4.1, width=0.8, length=2.3)
        for u in (-4.85, 4.85):
            glow_lantern(f, b, u, 2.6)
        uf = up_faces["front"]
        kite_shield(b, uf.at(0.0, 0.0, 0.09), uf.right, uf.normal, E - 0.45, size=1.0, field=CLOTH)
        # The clock turret on the ridge.
        ridge = top(0)
        z0, z1 = ridge - 1.8, ridge + 2.4
        b.box((-1.3, -1.3, z0), (1.3, 1.3, z1), PLASTER, bevel=0)
        for sx in (-1, 1):
            for sy in (-1, 1):
                b.box((sx * 1.3 - 0.13, sy * 1.3 - 0.13, z0 - 0.03), (sx * 1.3 + 0.13, sy * 1.3 + 0.13, z1 + 0.02), BEAM,
                      bevel=0.012)
        b.box((-1.45, -1.45, z1), (1.45, 1.45, z1 + 0.22), BEAM, bevel=0.015)
        for name, face in (("front", Facade((0, -1.3, 0), X, -Y)), ("back", Facade((0, 1.3, 0), -X, Y))):
            clock_face(face, b, 0.0, ridge + 0.95, r=0.8, t=0.0)
        # The open lantern above: eight posts, a rail, a slate cap.
        for k in range(8):
            a = 2 * math.pi * (k + 0.5) / 8
            x, y = 0.95 * math.cos(a), 0.95 * math.sin(a)
            octagon(b, (x, y), 0.07, z1 + 0.22, z1 + 1.9, BEAM, bevel=0)
        frustum(b, (0, 0), 0.25, 0.25, z1 + 0.22, z1 + 1.4, COPPER, n=12)
        frustum(b, (0, 0), 1.35, 0.0, z1 + 1.88, z1 + 4.0, SLATE, n=8, phase=0.0)
        finial(b, 0.0, 0.0, z1 + 3.9, 1.1)

    return town_house(
        W, D, G, E=E, J=J, pitch=PITCH, thick=0.3, course=0.25, stud=0.8,
        door=("closed", 0.0, 2.2, 3.0),
        windows={"front": [(u, 1.3, 1.7, 1.0, False) for u in (-6.3, -3.5, 3.5, 6.3)],
                 "back": [(u, 1.3, 1.7, 1.0, False) for u in (-5.0, -1.7, 1.7, 5.0)],
                 "left": [(0.0, 1.2, 1.6, 1.0, True)], "right": [(0.0, 1.2, 1.6, 1.0, True)]},
        upper_windows={"front": [(-6.2, 1.1), (-3.4, 1.1), (3.4, 1.1), (6.2, 1.1)],
                       "back": [(-5.0, 1.1), (-1.7, 1.1), (1.7, 1.1), (5.0, 1.1)],
                       "left": [(0.0, 1.0)], "right": [(0.0, 1.0)]},
        chimneys=((-6.6, 1.6, 1.1), (6.6, 1.6, 1.1)), extras=extras)


# ----------------------------------------------------- the inn and stables

def drovers_rest():
    """The Drover's Rest, the inn by the south gate: brick below, an ochre
    jettied and close-studded upper storey, clay tiles, two dormers and two
    chimneys, a gilt-tankard sign on an iron bracket, lanterns, an awning
    over the taproom windows and barrels by the door."""
    W, D, G = 7.2, 4.6, 4.0

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        hanging_sign(f, b, -3.3, 3.55, out=1.6, emblem=GILT)
        awning(f, b, 0.2, 6.6, 3.4, out=1.4, drop=0.5)
        for u in (-4.3, -0.1):
            glow_lantern(f, b, u, 2.5)
        for k, u in enumerate((-6.5, -5.85)):
            barrel(b, u, -D - 0.4, 0.0, r=0.3, h=0.8)
        barrel(b, -6.2, -D - 0.38, 0.8, r=0.27, h=0.7)

    return town_house(
        W, D, G, E=7.3, J=0.35, pitch=50.0, thick=0.28, course=0.25, stud=0.7,
        door=("closed", -2.3, 1.5, 2.5),
        windows={"front": [(-5.4, 1.2, 1.3, 1.0, True), (1.6, 1.5, 1.4, 0.95, False), (4.9, 1.5, 1.4, 0.95, False)],
                 "back": [(-3.0, 1.2, 1.2, 1.0, True), (3.0, 1.2, 1.2, 1.0, True)],
                 "left": [(1.2, 1.1, 1.2, 1.0, True)], "right": [(-1.2, 1.1, 1.2, 1.0, True)]},
        upper_windows={"front": [(-5.4, 1.0), (-2.6, 1.0), (0.4, 1.0), (3.3, 1.0), (5.9, 1.0)],
                       "back": [(-4.0, 1.0), (0.0, 1.0), (4.0, 1.0)], "left": [(0.0, 0.9)], "right": [(0.0, 0.9)]},
        chimneys=((-6.0, 1.3, 1.1), (6.0, 1.3, 1.1)), dormers=(-2.8, 2.8), extras=extras)


def stables():
    """The inn's stables: a long low range of plank-sided stalls under a
    shingle roof, each stall a split door whose top leaf stands open on
    the dark inside, iron strap hinges, a hayloft door in each gable, and
    a hitching rail and a water trough out front."""
    W, D, G = 7.5, 3.2, 3.3
    stalls = (-5.4, -1.8, 1.8, 5.4)

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        for u in stalls:
            f.prism(b, rect(u - 0.72, 0.27, u + 0.72, 1.28), -0.12, 0.05, DOOR, bevel=0.01)
            for z in (0.45, 1.0):
                f.prism(b, rect(u - 0.68, z, u - 0.1, z + 0.08), 0.05, 0.075, IRON, bevel=0)
            f.prism(b, rect(u + 0.42, 0.62, u + 0.56, 0.7), 0.05, 0.12, IRON, bevel=0)
        for name in ("left", "right"):
            g = faces[name]
            g.prism(b, rect(-0.6, G + 0.3, 0.6, G + 1.4), -0.08, 0.05, DOOR, bevel=0.01)
            g.prism(b, rect(-0.75, G + 1.4, 0.75, G + 1.55), -0.08, 0.1, BEAM, bevel=0.01)
        # A hitching rail and a trough, inside the lot's recess.
        for u in (-6.6, -3.6):
            p = f.at(u, 0.0, 0.55)
            b.box((p.x - 0.07, p.y - 0.07, -0.3), (p.x + 0.07, p.y + 0.07, 1.1), BEAM, bevel=0.01)
        a, c = f.at(-6.75, 0.95, 0.55), f.at(-3.45, 0.95, 0.55)
        b.box((min(a.x, c.x), a.y - 0.05, 0.95), (max(a.x, c.x), a.y + 0.05, 1.05), BEAM, bevel=0.008)
        p = f.at(3.6, 0.0, 0.5)
        b.box((p.x - 1.0, p.y - 0.3, -0.05), (p.x + 1.0, p.y + 0.3, 0.6), DOOR, bevel=0.015)
        b.box((p.x - 0.9, p.y - 0.2, 0.5), (p.x + 0.9, p.y + 0.2, 0.55), GLASS, bevel=0)

    return town_house(
        W, D, G, E=G, pitch=38.0, thick=0.26, course=0.25, framed=False, quoined=False, gable_material=WALL,
        plinth_top=0.25,
        windows={"front": [(u, 1.44, 1.0, 1.32, False) for u in stalls], "back": [(-3.0, 0.8, 0.6, 2.0, True),
                                                                               (3.0, 0.8, 0.6, 2.0, True)]},
        extras=extras)


# ------------------------------------------------------------------ bakery

def bakery():
    """The bakery: brick below with a broad shop window over a planked sill
    of loaves, a cream jettied upper storey, clay tiles, and on its side a
    domed brick bread oven with its own flue, an awning, a hanging sign
    with a copper sheaf and a stack of oven wood."""
    W, D, G = 4.6, 4.0, 3.8

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        f.prism(b, rect(-3.2, 0.82, -0.8, 0.92), -0.05, 0.55, BEAM, bevel=0.01)
        for k, u in enumerate(linspace(-3.0, -1.0, 6)):
            p = f.at(u, 0.0, 0.3)
            b.box((p.x - 0.15, p.y - 0.11, 0.92), (p.x + 0.15, p.y + 0.11, 1.06 + 0.02 * (k % 2)), CLOTH, bevel=0.04)
        awning(f, b, -3.5, -0.5, 2.7, out=1.2, drop=0.4)
        hanging_sign(f, b, 3.2, 3.3, out=1.4, emblem=COPPER)
        glow_lantern(f, b, 0.4, 2.4)
        # The oven against the right gable.
        ox, oy = W + 1.05, 0.6
        octagon(b, (ox, oy), 1.35, SKIRT, 0.9, WALL, bevel=0.01)
        for k, (r0, r1, z0, z1) in enumerate(((1.3, 1.22, 0.9, 1.35), (1.22, 1.0, 1.35, 1.8), (1.0, 0.62, 1.8, 2.2),
                                              (0.62, 0.0, 2.2, 2.42))):
            frustum(b, (ox, oy), r0, r1, z0, z1, WALL, n=12)
        mouth = Facade((ox + 1.33, oy, 0), Y, X)
        mouth.prism(b, rect(-0.42, 0.7, 0.42, 1.25), -0.2, 0.02, IRON, bevel=0)
        mouth.prism(b, rect(-0.55, 0.62, 0.55, 0.72), -0.25, 0.08, DRESSED, bevel=0.008)
        b.box((ox - 0.3, oy - 0.3, 1.9), (ox + 0.3, oy + 0.3, top(0) - 0.6), WALL, bevel=0.012)
        b.box((ox - 0.4, oy - 0.4, top(0) - 0.6), (ox + 0.4, oy + 0.4, top(0) - 0.46), DRESSED, bevel=0.01)
        # Oven wood, stacked against the gable.
        for k in range(9):
            row, col = divmod(k, 3)
            y, z = -1.9 + col * 0.22 + 0.11 * (row % 2), 0.1 + row * 0.19
            rod(b, Vector((W + 0.25 + 0.02 * col, y, z)), Vector((W + 1.35 - 0.02 * col, y, z)), 0.09 + 0.01 * (k % 2), DOOR)

    return town_house(
        W, D, G, E=6.4, J=0.3, pitch=50.0, thick=0.28, course=0.25, stud=0.75,
        door=("closed", 1.4),
        windows={"front": [(-2.0, 2.2, 1.4, 1.0, False)], "back": [(0.0, 1.1, 1.1, 1.0, True)],
                 "left": [(0.0, 1.0, 1.1, 1.0, True)]},
        upper_windows={"front": [(-2.4, 1.0), (2.4, 1.0)], "back": [(-1.8, 0.9), (1.8, 0.9)], "left": [(0.0, 0.9)]},
        chimneys=((-3.2, 1.2, 0.9),), dormers=(0.0,), extras=extras)


# --------------------------------------------------------------- warehouse

def warehouse():
    """A merchants' warehouse: two tall storeys of brick under a slate
    roof, a broad ironbound cart door, small barred windows, a loft door
    high in the front under a timber hoist beam whose rope holds a crate,
    and crates and barrels stacked by the door."""
    W, D, G = 8.0, 5.0, 6.4

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        f.prism(b, rect(1.1, 3.9, 2.9, 5.7), -0.1, 0.05, DOOR, bevel=0.01)
        f.prism(b, rect(0.9, 3.75, 3.1, 3.9), -0.1, 0.25, DRESSED, bevel=0.01)
        f.prism(b, rect(1.86, 6.1, 2.14, 6.42), -0.4, 1.7, BEAM, bevel=0.01)
        p = f.at(2.0, 6.0, 1.5)
        b.box((p.x - 0.12, p.y - 0.12, 5.85), (p.x + 0.12, p.y + 0.12, 6.1), IRON, bevel=0)
        b.box((p.x - 0.015, p.y - 0.015, 3.6), (p.x + 0.015, p.y + 0.015, 5.86), IRON, bevel=0)
        crate(b, p.x, p.y, 0.6, z0=3.0, turn=0.2)
        for k, (u, t, s, z) in enumerate(((3.6, 0.45, 0.7, 0.0), (4.4, 0.45, 0.7, 0.0), (4.0, 0.45, 0.6, 0.7))):
            q = f.at(u, 0.0, t)
            crate(b, q.x, q.y, s, z0=z, turn=0.08 * k)
        for u in (5.6, 6.3):
            q = f.at(u, 0.0, 0.4)
            barrel(b, q.x, q.y, 0.0, r=0.3, h=0.82)
        for u in (-6.0, 6.8):
            glow_lantern(f, b, u, 2.8)

    return town_house(
        W, D, G, E=G, pitch=45.0, thick=0.3, course=0.25, framed=False, gable_material=WALL,
        door=("closed", -3.0, 2.7, 3.3),
        windows={"front": [(u, 0.7, 0.8, 1.6, True) for u in (-6.6, 5.0)] + [(u, 0.7, 0.8, 4.4, True) for u in
                                                                              (-6.0, -3.0, 5.6)],
                 "back": [(u, 0.7, 0.8, z, True) for u in (-5.0, 0.0, 5.0) for z in (1.6, 4.4)],
                 "left": [(0.0, 0.7, 0.8, 4.4, True)], "right": [(0.0, 0.7, 0.8, 4.4, True)]},
        chimneys=(), extras=extras)


# ---------------------------------------------------------------- barracks

def watch_barracks():
    """The town watch's barracks: a long grey ashlar range under slate,
    narrow windows, a door under the watch's arms between two banners,
    painted shields along the front and lanterns at the corners."""
    W, D, G = 9.0, 4.4, 4.2

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        for u in (-1.5, 1.5):
            outside_banner(f, b, u, 3.9, width=0.8, length=2.1)
        kite_shield(b, f.at(0.0, 0.0, 0.03), f.right, f.normal, 4.0, size=0.62, field=CLOTH)
        for k, u in enumerate((-6.2, -3.7, 3.7, 6.2)):
            kite_shield(b, f.at(u, 0.0, 0.03), f.right, f.normal, 3.6, size=0.5, field=PLASTER if k % 2 else CLOTH)
        for u in (-7.98, 7.98):
            glow_lantern(f, b, u, 2.7)

    return town_house(
        W, D, G, E=G, pitch=40.0, thick=0.28, course=0.25, framed=False, gable_material=WALL,
        door=("closed", 0.0, 1.5, 2.6),
        windows={"front": [(u, 0.6, 1.3, 1.3, False) for u in (-7.4, -4.9, -2.5, 2.5, 4.9, 7.4)],
                 "back": [(u, 0.6, 1.3, 1.3, False) for u in (-6.0, -2.0, 2.0, 6.0)],
                 "left": [(0.0, 0.6, 1.2, 1.4, False)], "right": [(0.0, 0.6, 1.2, 1.4, False)]},
        chimneys=((-5.0, 1.6, 1.0), (5.0, 1.6, 1.0)), extras=extras)


PALETTES["bakery"] = {**PALETTES["tavern"], "plaster": (232, 222, 196), "cloth": (190, 132, 66)}
PALETTES["inn"] = {**PALETTES["store"], "plaster": (204, 168, 112), "cloth": (120, 44, 36)}
PALETTES["hall"] = {**PALETTES["tavern"], "plaster": (226, 218, 198), "cloth": (44, 66, 128)}
PALETTES["watch"] = {**PALETTES["tavern"], "cloth": (44, 66, 128), "plaster": (232, 220, 192)}
WARD_STONE = {"dressed": "dressed-stone", "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear"}
for name, design, palette, pitch, sets in (
    ("chapel", chapel, "tavern", 56.0, {"wall": "ashlar", "slate": "slate"}),
    ("town-hall", town_hall, "hall", 52.0, {"wall": "ashlar", "slate": "slate"}),
    ("drovers-rest", drovers_rest, "inn", 50.0, {"wall": "brick", "slate": "clay-tiles", "glass": "glass-square"}),
    ("stables", stables, "tavern", 38.0, {"wall": "plank-siding", "slate": "shingles"}),
    ("bakery", bakery, "bakery", 50.0, {"wall": "brick", "slate": "clay-tiles"}),
    ("warehouse", warehouse, "tavern", 45.0, {"wall": "brick", "slate": "slate"}),
    ("watch-barracks", watch_barracks, "watch", 40.0, {"wall": {"set": "fieldstone", "saturation": 0.4},
                                                       "slate": "slate"}),
):
    TOWN_BUILDINGS[name] = {"design": design, "palette": palette, "sets": {**WARD_STONE, **sets},
                            "roof": {"pitch": pitch, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
