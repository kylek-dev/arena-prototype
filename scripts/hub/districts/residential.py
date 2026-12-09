"""The residential quarter and the south gate (ADR 0081, district 4), run
into the build script's namespace after the other town files, using their
parts. Arrival Road runs south from the plaza between houses to the town's
gatehouse: the Lantern House (a home, enterable), terraced houses and the
gate."""


# ---------------------------------------------------------- the Lantern House

def bed(b, plan, x0, y0, x1, y1, blanket=CLOTH):
    """A box bed: an oak frame with a tall headboard at y1, a straw mattress
    and a blanket."""
    b.box((x0, y0, -0.02), (x1, y1, 0.42), BEAM, bevel=0.012)
    b.box((x0 - 0.04, y1 - 0.12, -0.02), (x1 + 0.04, y1 + 0.02, 1.15), BEAM, bevel=0.012)
    b.box((x0 + 0.06, y0 + 0.06, 0.4), (x1 - 0.06, y1 - 0.13, 0.58), PLASTER, bevel=0.04)
    b.box((x0 + 0.03, y0 + 0.03, 0.5), (x1 - 0.03, y1 - 0.75, 0.62), blanket, bevel=0.03)
    b.box((x0 + 0.18, y1 - 0.58, 0.58), (x1 - 0.18, y1 - 0.2, 0.7), PLASTER, bevel=0.05)
    plan["blocks"].append((x0 - 0.05, y0 - 0.05, x1 + 0.05, y1 + 0.05))


def chest(b, cx, cy, lx=1.0, ly=0.55):
    b.box((cx - lx / 2, cy - ly / 2, -0.02), (cx + lx / 2, cy + ly / 2, 0.5), DOOR, bevel=0.015)
    b.box((cx - lx / 2 - 0.02, cy - ly / 2 - 0.02, 0.5), (cx + lx / 2 + 0.02, cy + ly / 2 + 0.02, 0.6), DOOR, bevel=0.02)
    for s in (-1, 1):
        b.box((cx + s * (lx / 2 - 0.12) - 0.03, cy - ly / 2 - 0.03, -0.01), (cx + s * (lx / 2 - 0.12) + 0.03, cy + ly / 2 + 0.03, 0.62),
              IRON, bevel=0)


def spinning_wheel(b, x, y):
    """A spinning wheel on a slanted bench."""
    b.box((x - 0.5, y - 0.15, 0.3), (x + 0.5, y + 0.15, 0.38), BEAM, bevel=0.008)
    for dx in (-0.4, 0.4):
        for dy in (-0.1, 0.1):
            rod(b, Vector((x + dx, y + dy, 0.0)), Vector((x + dx * 0.9, y + dy, 0.31)), 0.025, BEAM)
    n = 14
    wheel = [Vector((x + 0.15 + 0.36 * math.cos(2 * math.pi * k / n), y - 0.02, 0.92 + 0.36 * math.sin(2 * math.pi * k / n))) for k in range(n)]
    inner = [Vector((x + 0.15 + 0.3 * math.cos(2 * math.pi * k / n), y - 0.03, 0.92 + 0.3 * math.sin(2 * math.pi * k / n))) for k in range(n)]
    for k in range(n):
        b.solid([wheel[k], wheel[(k + 1) % n], inner[(k + 1) % n], inner[k]], Y * 0.04, BEAM, bevel=0)
    for j, k in enumerate(range(0, n, 2)):
        rod(b, Vector((x + 0.15, y + 0.004 * (j % 3), 0.92)), inner[k] + Y * (0.02 + 0.004 * (j % 3)), 0.01, BEAM)
    for j, dx in enumerate((0.0, 0.3)):
        rod(b, Vector((x + dx, y + 0.03 * j, 0.37)), Vector((x + 0.15, y + 0.03 * j, 0.92)), 0.022, BEAM)
    octagon(b, (x - 0.35, y), 0.05, 0.38, 0.75, DOOR, bevel=0)
    octagon(b, (x - 0.35, y), 0.08, 0.6, 0.7, CLOTH, bevel=0)


def lantern_house():
    """A family home off Arrival Road, open to visitors: brick below, a
    cream plastered and timber-framed jetty above, a clay-tile roof with a
    dormer, a lantern burning by an oak-framed open door. Inside, one room:
    a hearth with a pot over the fire, a table set for supper with benches,
    a box bed under a quilt, a chest, a dresser of crockery, a spinning
    wheel, a rag rug."""
    W, D, G = 5.8, 4.6, 4.4

    def interior(b, plan, rooms, cut_up):
        back, left, right = rooms["back"], rooms["left"], rooms["right"]
        hearth(left, b, 0.6, G, width=2.8, depth=0.9)
        plan["blocks"].append(left.rect(-1.1, 2.3, 0.0, 1.2))
        b.box((-W + 0.6 + 0.5 - 0.02, -0.6 - 0.02, 0.43), (-W + 0.6 + 0.5 + 0.02, -0.6 + 0.02, 1.36), IRON, bevel=0)
        frustum(b, (-W + 0.6 + 0.5, -0.6), 0.18, 0.24, 0.2, 0.45, IRON, n=10)
        dining_set(b, plan, 0.2, -1.2, 2.2, 0.85, seed=41)
        bed(b, plan, 2.4, 1.6, 4.6, 3.95, blanket=CLOTH)
        chest(b, 3.5, 1.05)
        plan["blocks"].append((2.95, 0.75, 4.05, 1.35))
        shelves(back, b, -1.8, 1.2, 2.4, depth=0.4, seed=43, stock=("jar", "box", "jar"))
        plan["blocks"].append(back.rect(-1.8, 1.2, 0.0, 0.45))
        spinning_wheel(b, -3.9, 2.8)
        plan["blocks"].append((-4.45, 2.55, -3.35, 3.1))
        rug(b, 0.2, 1.4, 2.4, 1.6)
        for x in (-2.0, 2.0):
            b.box((x - 0.02, -0.02, G - 1.1), (x + 0.02, 0.02, G - 0.3), IRON, bevel=0)
            lamp = Vector((x, 0.0, G - 1.28))
            b.box(lamp - Vector((0.14, 0.14, 0.15)), lamp + Vector((0.14, 0.14, 0.15)), GLASS, bevel=0)
            b.box(lamp - Vector((0.06, 0.06, 0.1)), lamp + Vector((0.06, 0.06, 0.06)), FIRE, bevel=0)
            b.box(lamp + Vector((-0.17, -0.17, 0.15)), lamp + Vector((0.17, 0.17, 0.2)), IRON, bevel=0.005)
        plan["anchors"].extend([
            {"kind": "hearth", "at": (-3.4, -0.6), "dir": (-1, 0), "note": "the householder at the hearth"},
            {"kind": "gather", "at": (-1.6, -1.2), "dir": (1, 0), "note": "at the supper table"},
            {"kind": "gather", "at": (-3.9, 2.0), "dir": (0, 1), "note": "at the spinning wheel"},
        ])

    def extras(b, faces, up_faces, top):
        glow_lantern(faces["front"], b, 2.4, 2.6)
        for x in (-3.9, 3.9):
            b.box((x - 0.55, -D - 0.62, 0.0), (x + 0.55, -D - 0.18, 0.42), DOOR, bevel=0.01)
            b.box((x - 0.5, -D - 0.57, 0.4), (x + 0.5, -D - 0.23, 0.5), CLOTH, bevel=0.04)

    return town_house(W, D, G, T=0.6, E=7.0, J=0.4, pitch=50.0, thick=0.3, over=0.5, verge=0.35, course=0.25,
                      door=("open-square", 0.0, 3.0, 3.0),
                      windows={"front": [(-3.9, 1.2, 1.4, 1.0, True), (3.9, 1.2, 1.4, 1.0, True)],
                               "right": [(0.0, 1.1, 1.3, 1.1, True)]},
                      upper_windows={"front": [(-3.3, 1.0), (0.0, 0.9), (3.3, 1.0)], "back": [(-2.0, 0.9), (2.0, 0.9)],
                                     "left": [(0.0, 0.9)], "right": [(0.0, 0.9)]},
                      chimneys=((-4.9, -0.6, 1.0),), dormers=(0.0,), stud=0.75, interior=interior, extras=extras)


# -------------------------------------------------------------- the south gate

def south_gatehouse():
    """The town's gate at the end of Arrival Road, standing in the town
    wall: a crenellated gate block of grey stone between two round towers
    under slate cones, a round-arched passage through it to the Tourney
    Field (ADR 0083), its ironbound oak gates swung open against the passage
    walls, a portcullis raised in its slot, banners and great lanterns on
    both faces. About 17 m tall."""
    b = Builder()
    walls, cut = Builder(200000), Builder(500000)
    towers, tcut = Builder(300000), Builder(600000)
    GW, GD, GH = 4.6, 2.6, 10.5
    TR, TX, TH = 2.8, 6.6, 12.5
    walls.box((-GW, -GD, SKIRT), (GW, GD, GH), WALL, bevel=0)
    for s in (-1, 1):
        towers.solid(ngon((s * TX, 0), TR, SKIRT), Vector((0, 0, TH - SKIRT)), WALL, bevel=0)
        b.solid(ngon((s * TX, 0), TR + 0.16, SKIRT + 0.1), Vector((0, 0, 0.8 - SKIRT - 0.1)), DRESSED, bevel=0.015)
        b.solid(ngon((s * TX, 0), TR + 0.1, 6.2), Vector((0, 0, 0.24)), DRESSED, bevel=0.012)
        b.solid(ngon((s * TX, 0), TR + 0.3, TH - 0.02), Vector((0, 0, 0.3)), DRESSED, bevel=0.012)
        for k in range(16):
            f = round_face(TR + 0.3, k, 16, centre=(s * TX, 0))
            half = (TR + 0.3) * math.sin(math.pi / 16)
            z0 = TH + 0.26 - 0.006 * (k % 2)
            h = 1.1 if k % 2 == 0 else 0.5
            f.prism(b, [(-half - 0.03, z0), (half + 0.03, z0), (half + 0.03, z0 + 0.02 + h), (-half - 0.03, z0 + 0.02 + h)],
                    -0.38 - 0.002 * (k % 2), 0.0 - 0.002 * (k % 2), DRESSED if k % 2 else WALL, bevel=0.01)
        frustum(b, (s * TX, 0), TR - 0.1, 0.0, TH + 0.2, TH + 5.2, SLATE, n=16)
        octagon(b, (s * TX, 0), 0.06, TH + 5.0, TH + 5.9, GILT, bevel=0)
        for k, z in ((11, 3.0), (11, 8.0), (13 if s > 0 else 9, 4.4)):
            town_window(round_face(TR, k, 16, centre=(s * TX, 0)), b, tcut, 0.0, 0.5, 1.3, z, 0.6, shutters=False, through=False)
    front = Facade((0, -GD, 0), X, -Y)
    back = Facade((0, GD, 0), -X, Y)
    for f in (front, back):
        f.prism(b, rect(-GW - 0.02, GH - 0.02, GW + 0.02, GH + 0.3), -0.05, 0.14, DRESSED, bevel=0.012)
        n = 7
        for k in range(n):
            u0 = -GW + k * (2 * GW) / n
            if k % 2 == 0:
                f.prism(b, rect(u0 + 0.01, GH + 0.28, u0 + (2 * GW) / n - 0.01, GH + 1.4), -0.6, 0.02 + 0.003 * k, WALL, bevel=0.01)
    # The gate: a round-arched passage through, lining stones on both faces.
    w, spring = 4.2, 3.6
    arch = [(-w / 2, -0.05)] + [(-w / 2 * math.cos(math.pi * k / 12), spring + w / 2 * math.sin(math.pi * k / 12)) for k in range(13)] + [(w / 2, -0.05)]
    cut.solid([front.at(u, z, 0.05) for u, z in arch], Y * (2 * GD + 0.1), WALL, bevel=0)
    for f, k in ((f, k) for f in (front, back) for k in range(13)):
        ang0, ang1 = math.pi * (k - 0.5) / 12, math.pi * (k + 0.5) / 12
        if k == 0:
            ang0 = 0.0
        if k == 12:
            ang1 = math.pi
        r0, r1 = w / 2 - 0.02, w / 2 + 0.55 + 0.12 * (k % 2)
        quad = [(r0 * -math.cos(ang0), spring + r0 * math.sin(ang0)), (r1 * -math.cos(ang0), spring + r1 * math.sin(ang0)),
                (r1 * -math.cos(ang1), spring + r1 * math.sin(ang1)), (r0 * -math.cos(ang1), spring + r0 * math.sin(ang1))]
        f.prism(b, quad, -0.3, 0.06 + 0.004 * (k % 2), DRESSED, bevel=0.008)
    for f in (front, back):
        for s in (-1, 1):
            for j, z in enumerate((0.0, 0.9, 1.8, 2.7)):
                u0, u1 = sorted((s * (w / 2 - 0.02), s * (w / 2 + 0.45 + 0.15 * (j % 2))))
                f.prism(b, rect(u0, z - (0.05 if j == 0 else 0.0), u1, z + 0.9 - 0.004), -0.3, 0.06 + 0.004 * (j % 2), DRESSED, bevel=0.008)
    # The gates, swung open flat against the passage walls, ironbound.
    for s in (-1, 1):
        x0, x1 = sorted((s * (w / 2 - 0.02), s * (w / 2 - 0.16)))
        y0, y1 = -GD + 0.35, -GD + 0.35 + w / 2 - 0.05
        b.box((x0, y0, 0.0), (x1, y1, spring - 0.05), DOOR, bevel=0)
        xi = s * (w / 2 - 0.16)
        for z in (0.5, 1.5, 2.6):
            b.box((min(xi, xi - s * 0.03), y0 + 0.05, z), (max(xi, xi - s * 0.03), y1 - 0.05, z + 0.11), IRON, bevel=0)
        b.box((min(xi + s * 0.004, xi - s * 0.05), y1 - 0.35, 1.64), (max(xi + s * 0.004, xi - s * 0.05), y1 - 0.25, 1.88), IRON, bevel=0)
    # The portcullis, raised: its spiked foot shows under the arch's crown.
    for u in linspace(-w / 2 + 0.25, w / 2 - 0.25, 8):
        front.prism(b, rect(u - 0.04, spring + 1.3, u + 0.04, spring + w / 2 + 0.3), -0.75, -0.67, IRON, bevel=0)
    front.prism(b, rect(-w / 2 + 0.1, spring + 1.5, w / 2 - 0.1, spring + 1.58), -0.76, -0.66, IRON, bevel=0)
    for f in (front, back):
        for u in (-3.4, 3.4):
            outside_banner(f, b, u, 9.6, width=1.1, length=3.2)
            glow_lantern(f, b, u, 3.3)
    # The passage is walkable: a doorway out of each face (ADR 0083).
    half = w / 2 - 0.25
    plan = {"interior": [(-half, -GD, half, GD)], "blocks": [],
            "doors": [(-half, -GD - 2.1, half, -GD + 1.3), (-half, GD - 1.3, half, GD + 2.1)],
            "anchors": [
        {"kind": "gather", "at": (2.8, -GD - 2.4), "dir": (-1, 0), "note": "the gate warden"},
        {"kind": "gather", "at": (-2.8, GD + 2.4), "dir": (1, 0), "note": "the warden outside the gate"}], "solids": [
        (-GW, -GD, 0, -w / 2, GD, GH + 1.4), (w / 2, -GD, 0, GW, GD, GH + 1.4),
        (-w / 2, -GD, spring + w / 2, w / 2, GD, GH + 1.4),
        (-TX - TR - 0.3, -TR - 0.3, 0, -TX + TR + 0.3, TR + 0.3, TH + 1.4),
        (TX - TR - 0.3, -TR - 0.3, 0, TX + TR + 0.3, TR + 0.3, TH + 1.4)]}
    return b, [(walls, cut), (towers, tcut)], TR + 0.3, plan


# ------------------------------------------------------------------ props

def flower_planter():
    """A long oak planter box of flowers and greenery."""
    b = Builder()
    b.box((-0.9, -0.3, -0.02), (0.9, 0.3, 0.5), DOOR, bevel=0.015)
    for s in (-1, 1):
        b.box((s * 0.9 - 0.06, -0.34, -0.02), (s * 0.9 + 0.06, 0.34, 0.56), BEAM, bevel=0.01)
    rng = random.Random(51)
    for k in range(16):
        x, y = rng.uniform(-0.75, 0.75), rng.uniform(-0.18, 0.18)
        s = rng.uniform(0.08, 0.15)
        b.box((x - s, y - s, 0.45 + 0.002 * k), (x + s, y + s, 0.55 + rng.uniform(0.1, 0.3)), CLOTH if k % 3 else GILT, bevel=0.04)
    return prop(b, [(-1.0, -0.4, 1.0, 0.4)], 0.4)


PALETTES["home"] = {**PALETTES["tavern"], "plaster": (232, 222, 196), "cloth": (120, 56, 48)}
PALETTES["gate"] = {"wall": ((104, 104, 108), (150, 140, 120)), "dressed_lift": 1.3, "slate": None, **METALS,
                    "cloth": (40, 62, 120)}
PALETTES["planter"] = {**PALETTES["tavern"], "cloth": (80, 118, 60), "gilt": (200, 120, 150)}
TOWN_BUILDINGS["lantern-house"] = {
    "design": lantern_house, "palette": "home",
    "sets": {"wall": "brick", "dressed": "dressed-stone", "slate": "clay-tiles", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "glass-square"},
    "roof": {"pitch": 50.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["south-gatehouse"] = {
    "design": south_gatehouse, "palette": "gate",
    "sets": {"dressed": "dressed-stone", "slate": "slate", "door": "oak-planks", "iron": "wrought-iron",
             "glass": "glass-clear"},
    "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["flower-planter"] = {"design": flower_planter, "palette": "planter", **PROP_SPEC}
