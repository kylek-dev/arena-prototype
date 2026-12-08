"""The craft quarter (ADR 0081, district 2), run into the build script's
namespace after `town_designs.py` and using its parts. Smithy Lane leads
west from the plaza into the Craft Yard: the Emberfall Forge (enterable),
the Oakhewn Joinery, two more row-house variants and the yard's props."""


# --------------------------------------------------------- Emberfall Forge

SM_W, SM_D, SM_T, SM_G = 8.2, 6.0, 0.7, 5.8
SM_PITCH = 42.0
SM_ARCHES = (-2.3, 2.3)
SM_ARCH_W, SM_SPRING = 3.2, 2.9


def anvil(b, x, y):
    """An anvil on an oak stump: body, waist, face and a horn to +x."""
    octagon(b, (x, y), 0.34, -0.02, 0.5, BEAM, bevel=0.01)
    b.box((x - 0.24, y - 0.11, 0.5), (x + 0.24, y + 0.11, 0.62), IRON, bevel=0.01)
    b.box((x - 0.16, y - 0.08, 0.62), (x + 0.16, y + 0.08, 0.72), IRON, bevel=0.008)
    b.box((x - 0.36, y - 0.14, 0.72), (x + 0.3, y + 0.14, 0.86), IRON, bevel=0.012)
    horn = [Vector((x + 0.3, y - 0.1, 0.74)), Vector((x + 0.72, y - 0.012, 0.83)), Vector((x + 0.3, y - 0.1, 0.855))]
    b.solid(horn, Y * 0.2, IRON, bevel=0)
    b.box((x - 0.5, y - 0.13, 0.735), (x - 0.36, y + 0.13, 0.84), IRON, bevel=0.006)
    # A hammer resting on the face.
    b.box((x - 0.05, y - 0.32, 0.861), (x + 0.03, y + 0.02, 0.89), BEAM, bevel=0.004)
    b.box((x - 0.08, y - 0.36, 0.863), (x + 0.07, y - 0.28, 0.93), IRON, bevel=0.004)


def forge_hearth(fr, b, a, G, width=3.2, depth=1.7):
    """A smith's forge against a wall: a stone bed, glowing coals and flame,
    a fireback, a hood stepping in to a flue up through the ceiling, and a
    leather bellows on a frame to one side."""
    hw = width / 2
    fr.box(b, a - hw, a + hw, -0.02, 0.85, -0.02, depth, WALL, bevel=0.02)
    fr.box(b, a - hw - 0.08, a + hw + 0.08, 0.85, 0.95, -0.02, depth + 0.08, DRESSED, bevel=0.012)
    fr.box(b, a - 1.0, a + 1.0, 0.94, 1.03, 0.35, depth - 0.35, FIRE, bevel=0.02)
    rng = random.Random(31)
    for k in range(9):
        da, dd = rng.uniform(-0.85, 0.85), rng.uniform(0.45, depth - 0.45)
        s = rng.uniform(0.06, 0.12)
        fr.box(b, a + da - s, a + da + s, 1.03 + 0.001 * k, 1.03 + s * 1.2, dd - s, dd + s, IRON if k % 3 else FIRE, bevel=0.01)
    for da, dd, h in ((-0.3, 0.9, 0.45), (0.25, 0.75, 0.6), (0.05, 1.1, 0.38)):
        pyramid(b, fr.at(a + da, 1.03, dd), 0.1, 0.1, h, FIRE)
    fr.box(b, a - hw, a + hw, 0.95, 2.2, -0.02, 0.4, WALL, bevel=0.015)
    for z0, z1, half, d in ((2.2, 2.62, hw + 0.15, depth + 0.1), (2.62, 3.04, hw - 0.3, depth - 0.35),
                            (3.04, 3.46, hw - 0.75, depth - 0.8), (3.46, G + 0.18, 0.62, 0.72)):
        fr.box(b, a - half, a + half, z0, z1, -0.02, d, WALL if z0 > 3.4 else DRESSED, bevel=0.015)
    # Stone piers at the bed's front corners carry the hood.
    for s in (-1, 1):
        a0 = a + s * (hw - 0.04)
        fr.box(b, min(a0, a0 - s * 0.36), max(a0, a0 - s * 0.36), 0.93, 2.22, depth - 0.42, depth - 0.06, DRESSED, bevel=0.015)
    # Bellows to the right: a frame, a leather bag, a lever.
    ba = a + hw + 0.75
    fr.box(b, ba - 0.5, ba + 0.5, -0.02, 0.6, 0.3, 1.3, BEAM, bevel=0.01)
    fr.box(b, ba - 0.42, ba + 0.42, 0.6, 0.95, 0.35, 1.25, CLOTH, bevel=0.06)
    fr.box(b, ba - 0.44, ba + 0.44, 0.95, 1.0, 0.33, 1.27, DOOR, bevel=0.008)
    p, q = fr.at(ba, 1.0, 0.8), fr.at(ba, 1.9, 0.8)
    rod(b, p, q, 0.035, BEAM)
    rod(b, q + fr.along * -0.6, q + fr.along * 0.5, 0.03, BEAM)


def quench_trough(fr, b, a0, a1, d0, d1):
    fr.box(b, a0, a1, -0.02, 0.7, d0, d1, WALL, bevel=0.02)
    fr.box(b, a0 + 0.12, a1 - 0.12, 0.6, 0.66, d0 + 0.12, d1 - 0.12, GLASS, bevel=0)


def weapon_rack(fr, b, a0, a1, seed=7):
    """Swords and spears upright in a wall rack."""
    fr.box(b, a0 + 0.02, a1 - 0.02, 0.25, 0.35, 0.05, 0.43, BEAM, bevel=0.008)
    fr.box(b, a0 + 0.02, a1 - 0.02, 1.45, 1.55, 0.03, 0.2, BEAM, bevel=0.008)
    for a in (a0 + 0.05, a1 - 0.05):
        fr.box(b, a - 0.05, a + 0.05, -0.02, 1.6, 0.02, 0.45, BEAM, bevel=0.006)
    rng = random.Random(seed)
    a = a0 + 0.25
    while a < a1 - 0.25:
        if rng.random() < 0.6:
            fr.box(b, a - 0.03, a + 0.03, 0.36, 1.45, 0.24, 0.255, IRON, bevel=0)
            fr.box(b, a - 0.11, a + 0.11, 1.45, 1.49, 0.2, 0.3, GILT, bevel=0.004)
            fr.box(b, a - 0.025, a + 0.025, 1.49, 1.72, 0.225, 0.275, BEAM, bevel=0)
        else:
            fr.box(b, a - 0.02, a + 0.02, 0.36, 2.3, 0.26, 0.3, BEAM, bevel=0)
            p = fr.at(a, 2.3, 0.28)
            pyramid(b, p, 0.05, 0.05, 0.25, IRON)
        a += rng.uniform(0.24, 0.34)


def round_shield(fr, b, a, z, r=0.42, d=0.06):
    pts = [fr.at(a + r * math.cos(2 * math.pi * k / 16), z + r * math.sin(2 * math.pi * k / 16), d) for k in range(16)]
    b.solid(pts, fr.inward * 0.05, DOOR, bevel=0)
    pts = [fr.at(a + 0.12 * math.cos(2 * math.pi * k / 10), z + 0.12 * math.sin(2 * math.pi * k / 10), d + 0.05) for k in range(10)]
    b.solid(pts, fr.inward * 0.05, IRON, bevel=0)


def workbench(fr, b, a0, a1, depth=0.85, h=0.92, seed=5):
    fr.box(b, a0, a1, h - 0.09, h, 0.0, depth, FLOOR, bevel=0.012)
    for a in (a0 + 0.1, a1 - 0.18):
        for d in (0.08, depth - 0.16):
            fr.box(b, a, a + 0.08, -0.02, h - 0.089, d, d + 0.08, BEAM, bevel=0.006)
    fr.box(b, a0 + 0.15, a1 - 0.15, 0.2, 0.26, 0.1, depth - 0.1, FLOOR, bevel=0.006)
    fr.box(b, a0, a1, h, h + 0.6, -0.02, 0.04, FLOOR, bevel=0)
    rng = random.Random(seed)
    for k in range(int((a1 - a0) / 0.35)):
        a = a0 + 0.2 + k * 0.35
        fr.box(b, a - 0.02, a + 0.02, h + 0.1, h + 0.5, 0.04, 0.06, IRON, bevel=0)
        if rng.random() < 0.5:
            fr.box(b, a - 0.06, a + 0.06, h + 0.001, h + 0.05, 0.3, 0.55, rng.choice((IRON, BEAM)), bevel=0.004)


def grindstone(b, x, y):
    """A grinding wheel on a trough frame, a crank to one side."""
    for s in (-1, 1):
        b.box((x - 0.5, y + s * 0.28 - 0.05, -0.02), (x + 0.5, y + s * 0.28 + 0.05, 0.5), BEAM, bevel=0.008)
    b.box((x - 0.4, y - 0.24, 0.12), (x + 0.4, y + 0.24, 0.32), BEAM, bevel=0.008)
    n = 18
    wheel = [Vector((x + 0.42 * math.cos(2 * math.pi * k / n), y - 0.08, 0.72 + 0.42 * math.sin(2 * math.pi * k / n))) for k in range(n)]
    b.solid(wheel, Y * 0.16, DRESSED, bevel=0)
    rod(b, Vector((x, y - 0.4, 0.72)), Vector((x, y + 0.4, 0.72)), 0.03, IRON)
    rod(b, Vector((x, y + 0.4, 0.72)), Vector((x + 0.25, y + 0.42, 0.55)), 0.025, IRON)


def armour_stand(b, x, y):
    """A cross-shaped stand wearing a breastplate and helm."""
    b.box((x - 0.3, y - 0.3, -0.02), (x + 0.3, y + 0.3, 0.06), BEAM, bevel=0.01)
    b.box((x - 0.04, y - 0.04, 0.06), (x + 0.04, y + 0.04, 1.75), BEAM, bevel=0)
    b.box((x - 0.4, y - 0.035, 1.42), (x + 0.4, y + 0.035, 1.5), BEAM, bevel=0)
    b.box((x - 0.24, y - 0.15, 0.95), (x + 0.24, y + 0.12, 1.48), IRON, bevel=0.06)
    b.box((x - 0.27, y - 0.13, 0.9), (x + 0.27, y + 0.1, 1.0), IRON, bevel=0.03)
    for s in (-1, 1):
        b.box((x + s * 0.4 - 0.12, y - 0.13, 1.32), (x + s * 0.4 + 0.12, y + 0.12, 1.52), IRON, bevel=0.05)
    octagon(b, (x, y), 0.15, 1.6, 1.88, IRON, bevel=0.03)
    octagon(b, (x, y), 0.17, 1.595, 1.64, GILT, bevel=0.005)


def emberfall_forge():
    """The craft yard's smithy: a tall single storey of grey stone with two
    open arches, a slate roof, a great stack rising behind the ridge and a
    lean-to on its east side. Inside: one 15 × 10.6 m room under a planked
    ceiling at 5.8 m: the forge glowing against the back wall under its
    stepped hood, the anvil before it, a quench trough and coal bin either
    side, a weapon rack, a workbench, a grindstone and an armour stand."""
    W, D, T, G = SM_W, SM_D, SM_T, SM_G
    b = Builder()
    walls, cut = Builder(200000), Builder(500000)
    ceil = Builder(300000)
    gab, cut_gab = Builder(100000), Builder(700000)
    faces, rooms = walls_of(W, D, T)
    plan = {"interior": [(-W + T, -D + T, W - T, D - T)], "doors": [], "blocks": [], "solids": [], "anchors": []}

    shell(walls, W, D, T, G)
    plinth(b, W, D, z1=0.45)
    for sx in (-1, 1):
        for sy in (-1, 1):
            quoins(b, (sx * W, sy * D), (0, sy), (sx, 0), SKIRT + 0.1, G - 0.02)
    apexes = []
    for u in SM_ARCHES:
        apexes.append((u, SM_ARCH_W, open_door(faces["front"], b, cut, u, SM_ARCH_W, SM_SPRING, T, leaves=False)))
        plan["doors"].append(front_door_area(u, SM_ARCH_W, D, T))
    # Clerestory windows high in the side and back walls, for the smoke and light.
    for face, us in (("left", (-3.0, 3.0)), ("right", (-3.0, 3.0)), ("back", (-5.2, 5.2))):
        for u in us:
            town_window(faces[face], b, cut, u, 1.1, 1.3, 3.4, T, shutters=False)
    for u in (-5.6, 5.6):
        glow_lantern(faces["front"], b, u, 3.0)
    hanging_sign(faces["front"], b, 0.0, 5.0, out=1.4, emblem=IRON)

    ceil.box((-W + T - 0.02, -D + T - 0.02, G), (W - T + 0.02, D - T + 0.02, G + 0.2), FLOOR, bevel=0)
    for x in linspace(-W + T + 1.3, W - T - 1.3, 6):
        b.box((x - 0.18, -D + T - 0.08, G - 0.4), (x + 0.18, D - T + 0.08, G + 0.02), BEAM, bevel=0.015)
    under, top = gable_roof(b, W, D, G, SM_PITCH, 0.3, 0.55, 0.4, 0.25, 0.04)
    gable_ends(gab, W, D, G, under, T=0.6, material=WALL)
    for sx in (-1, 1):
        g = faces["right" if sx > 0 else "left"]
        town_window(g, b, cut_gab, 0.0, 0.8, 1.0, G + 0.8, 0.6, shutters=False, through=False)
    # The forge's stack: a breast on the back wall rising past the ridge.
    stack_top = top(0) + 2.2
    b.box((-1.0, D - 0.3, SKIRT), (1.0, D + 0.8, stack_top), WALL, bevel=0.02)
    for z in (G + 0.4, stack_top - 0.05):
        b.box((-1.12, D - 0.32, z), (1.12, D + 0.92, z + 0.18), DRESSED, bevel=0.012)
    for dx in (-0.45, 0.45):
        octagon(b, (dx, D + 0.25), 0.17, stack_top + 0.13, stack_top + 0.75, DRESSED, bevel=0.01)
    # The lean-to on the east wall: oak posts and a slate slope over a
    # covered log store (outside the walkable yard: decoration).
    lx0, lx1 = W, W + 2.3
    for y in (-D + 0.6, 0.0, D - 0.6):
        b.box((lx1 - 0.2, y - 0.1, SKIRT), (lx1, y + 0.1, 2.75), BEAM, bevel=0.012)
    b.box((lx1 - 0.22, -D + 0.4, 2.62), (lx1 + 0.02, D - 0.4, 2.85), BEAM, bevel=0.012)
    slope = [Vector((lx0 - 0.02, -D + 0.3, 3.6)), Vector((lx1 + 0.35, -D + 0.3, 2.75)),
             Vector((lx1 + 0.35, -D + 0.3, 2.9)), Vector((lx0 - 0.02, -D + 0.3, 3.78))]
    b.solid(slope, Y * (2 * D - 0.6), SLATE, bevel=0)
    for k, y in enumerate(linspace(-D + 1.0, D - 1.0, 5)):
        for j in range(3):
            log = [Vector((lx0 + 0.3, y + 0.18 * math.cos(math.pi * m / 4), 0.2 + j * 0.34 + 0.16 * math.sin(math.pi * m / 4)))
                   for m in range(8)]
            b.solid(log, X * 1.6, BEAM, bevel=0)

    # Inside.
    floor = Builder(400000)
    floor.box((-W + T - 0.02, -D + T - 0.02, -0.12), (W - T + 0.02, D - T + 0.02, FLOOR_Z), DRESSED, bevel=0)
    back, west, east = rooms["back"], rooms["left"], rooms["right"]
    forge_hearth(back, b, 0.0, G)
    plan["blocks"].append(back.rect(-1.75, 1.75, 0.0, 1.85))
    plan["blocks"].append(back.rect(1.9, 3.1, 0.25, 1.35))
    anvil(b, 0.0, 0.9)
    plan["blocks"].append((-0.6, 0.5, 0.8, 1.3))
    quench_trough(back, b, -3.8, -2.3, 0.0, 0.85)
    plan["blocks"].append(back.rect(-3.8, -2.3, 0.0, 0.9))
    # The coal bin: plank sides holding a heap of coal.
    for (a0, a1, d0, d1, h) in ((3.3, 3.38, 0.0, 1.0, 0.6), (4.82, 4.9, 0.0, 1.0, 0.6), (3.37, 4.83, 0.91, 0.99, 0.57)):
        back.box(b, a0, a1, -0.02, h, d0, d1, DOOR, bevel=0.006)
    rng = random.Random(41)
    for k in range(14):
        a, d = rng.uniform(3.5, 4.7), rng.uniform(0.15, 0.8)
        s = rng.uniform(0.08, 0.16)
        back.box(b, a - s, a + s, -0.02 + 0.002 * k, 0.25 + rng.uniform(0, 0.3), d - s, d + s, IRON, bevel=0.03)
    plan["blocks"].append(back.rect(3.25, 4.95, 0.0, 1.05))
    weapon_rack(west, b, -3.0, 1.0)
    round_shield(west, b, 2.0, 1.6)
    round_shield(west, b, 3.2, 1.3)
    plan["blocks"].append(west.rect(-3.05, 1.05, 0.0, 0.5))
    workbench(east, b, -3.6, 0.4)
    plan["blocks"].append(east.rect(-3.65, 0.45, 0.0, 0.9))
    grindstone(b, -5.0, -2.6)
    plan["blocks"].append((-5.6, -3.0, -4.4, -2.2))
    armour_stand(b, 4.6, -2.6)
    plan["blocks"].append((4.25, -2.95, 5.05, -2.25))
    # Lamps hung from the beams.
    for x, y in ((-3.72, -2.2), (3.72, -2.2), (-3.72, 2.0), (3.72, 2.0)):
        b.box((x - 0.02, y - 0.02, G - 1.45), (x + 0.02, y + 0.02, G - 0.38), IRON, bevel=0)
        lamp = Vector((x, y, G - 1.63))
        b.box(lamp - Vector((0.14, 0.14, 0.15)), lamp + Vector((0.14, 0.14, 0.15)), GLASS, bevel=0)
        b.box(lamp - Vector((0.06, 0.06, 0.1)), lamp + Vector((0.06, 0.06, 0.06)), FIRE, bevel=0)
        b.box(lamp + Vector((-0.17, -0.17, 0.15)), lamp + Vector((0.17, 0.17, 0.2)), IRON, bevel=0.005)
    for x, y in ((-6.6, 4.0), (-6.6, 3.3)):
        barrel(b, x, y, 0.0, r=0.3, h=0.8)
    plan["blocks"].append((-7.0, 2.9, -6.2, 4.4))

    plan["solids"] = plan_walls(W, D, T, G, doors=apexes) + [
        (-W - 0.5, -D - 0.65, G, W + 0.5, D + 0.65, top(0) + 0.3),
        (-1.0, D - 0.3, 0, 1.0, D + 0.8, stack_top),
        (lx0, -D + 0.3, 0, lx1 + 0.35, D - 0.3, 3.8),
    ]
    plan["anchors"] = [
        {"kind": "forge", "at": (0.0, 2.6), "dir": (0, 1), "note": "the smith at the forge"},
        {"kind": "forge", "at": (0.0, 0.1), "dir": (0, 1), "note": "working at the anvil"},
        {"kind": "vendor", "at": (3.6, -1.6), "dir": (0, -1), "note": "the armourer beside the stand"},
        {"kind": "gather", "at": (-2.5, -3.2), "dir": (0, 1), "note": "watching the forge"},
    ]
    return b, [(walls, cut), (ceil, None), (gab, cut_gab), (floor, None)], D, plan


# ----------------------------------------------------- the yard's buildings

def oakhewn_joinery():
    """The carpenter's workshop: fieldstone below, plank-clad above (the
    plaster role wears plank siding), a shingle roof, a hoist beam with a
    pulley over the loft door, timber leaning on the front."""
    def extras(b, faces, up_faces, top):
        f = up_faces["front"]
        f.profile(b, [(-0.4, 6.2), (1.4, 6.2), (1.4, 6.45), (-0.4, 6.45)], -0.12, 0.12, BEAM, bevel=0.012)
        octagon(b, (0.0, -4.2 - 1.2), 0.1, 5.9, 6.2, IRON, bevel=0)
        b.box((-0.01, -4.2 - 1.21, 3.2), (0.01, -4.2 - 1.19, 5.9), CLOTH, bevel=0)
        f.prism(b, rect(-0.6, 4.7, 0.6, 5.9), -0.04, 0.04, DOOR, bevel=0.01)
        for k, u in enumerate((2.0, 2.35, 2.7, 3.05)):
            p0 = faces["front"].at(u, 0.0, 0.55 + 0.03 * k)
            p1 = faces["front"].at(u + 0.15, 2.6 - 0.1 * k, 0.04)
            rod(b, p0, p1, 0.06, BEAM)
    return town_house(4.6, 4.2, 3.6, E=6.8, J=0.0, pitch=46.0, thick=0.28, course=0.25,
                      door=("closed", -2.2),
                      windows={"front": [(-0.2, 1.0, 1.2, 1.0, True)],
                               "back": [(-2.0, 0.9, 1.2, 1.0, False), (2.0, 0.9, 1.2, 1.0, False)],
                               "left": [(0.0, 0.8, 1.1, 1.1, True)], "right": [(0.0, 0.8, 1.1, 1.1, True)]},
                      upper_windows={"front": [(-2.6, 0.9), (2.6, 0.9)], "left": [(0.0, 0.9)], "right": [(0.0, 0.9)]},
                      chimneys=((-3.2, 1.2, 0.9),), framed=False, extras=extras)


def row_house_d():
    """Fieldstone below, a plank-clad upper storey and gables, a thatched
    roof with rounded eaves: the yard's oldest stock."""
    def extras(b, faces, up_faces, top):
        glow_lantern(faces["front"], b, 1.2, 2.3)
    return town_house(4.4, 3.9, 3.4, E=5.8, J=0.25, pitch=50.0, thick=0.42, over=0.6, course=0.5, lip=0.07,
                      rounded=True, door=("closed", 0.2),
                      windows={"front": [(-2.6, 0.9, 1.1, 1.0, True), (2.8, 0.9, 1.1, 1.0, True)],
                               "back": [(0.0, 0.9, 1.1, 1.0, False)],
                               "left": [(0.0, 0.8, 1.0, 1.1, True)], "right": [(0.0, 0.8, 1.0, 1.1, True)]},
                      upper_windows={"front": [(-2.2, 0.9), (2.2, 0.9)], "back": [(0.0, 0.9)]},
                      chimneys=((-3.0, 0.9, 0.9),), framed=False, shuttered_upper=True, extras=extras)


def row_house_e():
    """Whitewashed plaster over a brick ground storey, close-studded framing,
    a steep slate roof, two dormers and a tall chimney."""
    def extras(b, faces, up_faces, top):
        hanging_sign(faces["front"], b, 2.4, 3.35, out=1.1, emblem=GILT)
    return town_house(4.8, 4.0, 3.6, E=6.5, J=0.4, pitch=54.0, thick=0.26, course=0.25,
                      door=("closed", -1.0),
                      windows={"front": [(-3.2, 1.0, 1.3, 1.0, True), (1.6, 1.0, 1.3, 1.0, False)],
                               "back": [(-2.4, 0.9, 1.2, 1.0, False), (2.4, 0.9, 1.2, 1.0, False)],
                               "left": [(0.0, 0.8, 1.1, 1.1, False)], "right": [(0.0, 0.8, 1.1, 1.1, False)]},
                      upper_windows={"front": [(-3.0, 0.9), (0.0, 0.9), (3.0, 0.9)], "back": [(0.0, 0.9)],
                                     "left": [(0.0, 0.8)], "right": [(0.0, 0.8)]},
                      chimneys=((3.4, 1.3, 1.0),), dormers=(-2.2, 2.2), stud=0.65)


# ------------------------------------------------------------ yard props

def log_pile():
    """Split logs stacked in a pyramid between two stakes."""
    b = Builder()
    rng = random.Random(8)
    for row, count in enumerate((5, 4, 3)):
        for k in range(count):
            y = (k - (count - 1) / 2) * 0.42
            z = 0.2 + row * 0.36
            r = rng.uniform(0.16, 0.2)
            x0 = -1.1 + rng.uniform(-0.08, 0.08)
            pts = [Vector((x0, y + r * math.cos(math.pi * m / 4), z + r * math.sin(math.pi * m / 4))) for m in range(8)]
            b.solid(pts, X * (2.2 + rng.uniform(-0.1, 0.1)), BEAM, bevel=0)
    for s in (-1, 1):
        b.box((-0.06, s * 1.15 - 0.06, SKIRT), (0.06, s * 1.15 + 0.06, 1.4), BEAM, bevel=0.01)
    return prop(b, [(-1.25, -1.3, 1.25, 1.3)], 1.3)


def timber_stack():
    """Sawn planks stacked on bearers under a little plank roof."""
    b = Builder()
    for x in (-1.3, 0.0, 1.3):
        b.box((x - 0.08, -0.6, 0.0), (x + 0.08, 0.6, 0.16), BEAM, bevel=0.008)
    rng = random.Random(9)
    for layer in range(7):
        z = 0.16 + layer * 0.09
        for k in range(4):
            y = -0.52 + k * 0.27 + rng.uniform(-0.02, 0.02)
            x0 = -1.6 + rng.uniform(-0.1, 0.1)
            b.box((x0, y, z + 0.001 * k), (x0 + 3.2, y + 0.24, z + 0.08), FLOOR, bevel=0.006)
    for x in (-1.7, 1.7):
        for y in (-0.75, 0.75):
            b.box((x - 0.07, y - 0.07, SKIRT), (x + 0.07, y + 0.07, 1.9 if y > 0 else 1.7), BEAM, bevel=0.01)
    pts = [Vector((-1.95, -0.95, 1.65)), Vector((-1.95, 0.95, 1.95)), Vector((-1.95, 0.95, 2.0)), Vector((-1.95, -0.95, 1.7))]
    b.solid(pts, X * 3.9, DOOR, bevel=0)
    return prop(b, [(-1.85, -0.85, 1.85, 0.85)], 0.85)


def yard_workbench():
    """An open-air carpenter's bench, a saw horse beside it."""
    b = Builder()
    fr = Frame((0, 0.45, 0), -X, -Y)
    workbench(fr, b, -1.2, 1.2, depth=0.9, seed=12)
    for x in (1.6, 2.4):
        for s in (-1, 1):
            rod(b, Vector((x + s * 0.012, s * 0.25, 0.0)), Vector((x + s * 0.012, 0.0, 0.7)), 0.035, BEAM)
    b.box((1.45, -0.05, 0.66), (2.55, 0.05, 0.74), BEAM, bevel=0.006)
    return prop(b, [(-1.25, -0.5, 2.6, 0.5)], 0.5)


def yard_weapon_rack():
    """A free-standing rack of practice weapons under a little roof."""
    b = Builder()
    fr = Frame((0, 0.25, 0), -X, -Y)
    weapon_rack(fr, b, -1.2, 1.2, seed=3)
    for x in (-1.3, 1.3):
        b.box((x - 0.07, -0.05, SKIRT), (x + 0.07, 0.35, 2.6), BEAM, bevel=0.01)
    pts = [Vector((-1.5, -0.45, 2.5)), Vector((-1.5, 0.55, 2.7)), Vector((-1.5, 0.55, 2.76)), Vector((-1.5, -0.45, 2.56))]
    b.solid(pts, X * 3.0, SLATE, bevel=0)
    return prop(b, [(-1.4, -0.3, 1.4, 0.45)], 0.3)


PALETTES["forge"] = {"wall": ((96, 96, 100), (150, 140, 120)), "dressed_lift": 1.35, "slate": None, **METALS,
                     "plaster": (200, 196, 186), "cloth": (92, 60, 40)}
PALETTES["joinery"] = {**PALETTES["tavern"], "plaster": None}
PALETTES["house-d"] = {**PALETTES["tavern"], "plaster": None}
PALETTES["house-e"] = {**PALETTES["tavern"], "plaster": (236, 232, 222)}
TOWN_BUILDINGS["emberfall-forge"] = {
    "design": emberfall_forge, "palette": "forge",
    "sets": {"dressed": "dressed-stone", "slate": "slate", "door": "oak-planks", "iron": "wrought-iron",
             "glass": "glass-clear"},
    "roof": {"pitch": SM_PITCH, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["oakhewn-joinery"] = {
    "design": oakhewn_joinery, "palette": "joinery",
    "sets": {"wall": {"set": "fieldstone", "saturation": 0.45}, "dressed": "dressed-stone", "slate": "shingles",
             "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear", "plaster": "plank-siding"},
    "roof": {"pitch": 46.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["row-house-d"] = {
    "design": row_house_d, "palette": "house-d",
    "sets": {"wall": {"set": "fieldstone", "saturation": 0.45}, "dressed": "dressed-stone", "slate": "thatch",
             "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear", "plaster": "plank-siding"},
    "roof": {"pitch": 50.0, "snap": 0.3, "shuffle": True, "wrap": True}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["row-house-e"] = {
    "design": row_house_e, "palette": "house-e",
    "sets": {"wall": "brick", "dressed": "dressed-stone", "slate": "slate", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "glass-square"},
    "roof": {"pitch": 54.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
for name, design, palette in (("log-pile", log_pile, "tavern"), ("timber-stack", timber_stack, "tavern"),
                              ("yard-workbench", yard_workbench, "tavern"),
                              ("yard-weapon-rack", yard_weapon_rack, "tavern")):
    TOWN_BUILDINGS[name] = {"design": design, "palette": palette, **PROP_SPEC}
