"""The guild quarter (ADR 0081, district 3), run into the build script's
namespace after `town_designs.py` and `craft.py`, using their parts. Guild
Road leads north from the plaza to Guild Court: the Adventurers' Guild
(enterable), Hollowroot Apothecary (enterable), the Mage Tower (a
landmark) and the Founders' Obelisk."""


def ngon(centre, r, z, n=16, phase=0.5):
    return [Vector((centre[0] + r * math.cos(2 * math.pi * (k + phase) / n),
                    centre[1] + r * math.sin(2 * math.pi * (k + phase) / n), z)) for k in range(n)]


def frustum(b, centre, r0, r1, z0, z1, material, n=16, phase=0.5):
    """A tapering n-sided solid (r1 = 0: a cone)."""
    bm = b.bm
    b.count += 1
    low = [bm.verts.new(p) for p in ngon(centre, r0, z0, n, phase)]
    if r1 <= 0:
        apex = bm.verts.new(Vector((centre[0], centre[1], z1)))
        faces = [bm.faces.new(low[::-1])] + [bm.faces.new((low[i], low[(i + 1) % n], apex)) for i in range(n)]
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


def candle_wheel(b, x, y, G, drop=1.2):
    b.box((x - 0.02, y - 0.02, G - drop), (x + 0.02, y + 0.02, G - 0.35), IRON, bevel=0)
    for k in range(6):
        a = 2 * math.pi * k / 6
        px, py = x + 0.45 * math.cos(a), y + 0.45 * math.sin(a)
        rod(b, Vector((x, y, G - drop)), Vector((px, py, G - drop - 0.05)), 0.015, IRON)
        octagon(b, (px, py), 0.03, G - drop - 0.07, G - drop + 0.03, DRESSED, bevel=0)
        effect("candle", (px, py, G - drop + 0.03), 0.07)


def notice_board(fr, b, a, z0, w, h, seed=4, d=0.0):
    """A plank board in an oak frame, pinned with notices and sealed
    contracts: the guild's quest board."""
    a0, a1, z1 = a - w / 2, a + w / 2, z0 + h
    fr.box(b, a0, a1, z0, z1, d - 0.02, d + 0.08, DOOR, bevel=0.006)
    fr.box(b, a0 - 0.1, a1 + 0.1, z1, z1 + 0.14, d - 0.02, d + 0.14, BEAM, bevel=0.01)
    fr.box(b, a0 - 0.1, a1 + 0.1, z0 - 0.14, z0, d - 0.02, d + 0.14, BEAM, bevel=0.01)
    for lo, hi in ((a0 - 0.1, a0), (a1, a1 + 0.1)):
        fr.box(b, lo, hi, z0, z1, d - 0.02, d + 0.13, BEAM, bevel=0.008)
    fr.box(b, a - 0.5, a + 0.5, z1 + 0.14, z1 + 0.42, d - 0.02, d + 0.1, GILT, bevel=0.01)
    rng = random.Random(seed)
    placed = []
    for k in range(int(w * h * 3.2)):
        nw, nh = rng.uniform(0.22, 0.36), rng.uniform(0.28, 0.44)
        for _ in range(25):
            na = rng.uniform(a0 + 0.06 + nw / 2, a1 - 0.06 - nw / 2)
            nz = rng.uniform(z0 + 0.06 + nh / 2, z1 - 0.06 - nh / 2)
            if all(abs(na - pa) > (nw + pw) / 2 - 0.08 or abs(nz - pz) > (nh + ph) / 2 - 0.08 for pa, pz, pw, ph, _ in placed):
                break
        else:
            continue
        # A notice lies one layer over every notice it overlaps; notices in
        # one layer never share area, and layers stand 9 mm apart.
        layer = 1 + max([l for pa, pz, pw, ph, l in placed
                         if abs(na - pa) < (nw + pw) / 2 and abs(nz - pz) < (nh + ph) / 2], default=-1)
        placed.append((na, nz, nw, nh, layer))
        t = d + 0.086 + 0.009 * layer
        fr.box(b, na - nw / 2, na + nw / 2, nz - nh / 2, nz + nh / 2, t - 0.006, t, PLASTER, bevel=0)
        if rng.random() < 0.35:
            fr.box(b, na - 0.04, na + 0.04, nz - nh / 2 + 0.03, nz - nh / 2 + 0.11, t - 0.002, t + 0.02, CLOTH, bevel=0)
        fr.box(b, na - 0.012, na + 0.012, nz + nh / 2 - 0.05, nz + nh / 2 - 0.026, t - 0.002, t + 0.012, IRON, bevel=0)


def lectern(fr, b, a, d):
    """A reading desk on a post, an open book on its slope; the reader
    stands on the low (-d) side."""
    fr.box(b, a - 0.3, a + 0.3, -0.02, 0.08, d - 0.3, d + 0.3, BEAM, bevel=0.01)
    fr.box(b, a - 0.07, a + 0.07, 0.08, 1.04, d - 0.07, d + 0.07, BEAM, bevel=0.008)
    section = [(-0.28, 1.0), (0.28, 1.2), (0.28, 1.26), (-0.28, 1.06)]
    b.solid([fr.at(a - 0.32, z, d + dd) for dd, z in section], fr.along * 0.64, DOOR, bevel=0)
    top = lambda dd: 1.06 + (dd + 0.28) * 0.2 / 0.56
    book = [(-0.19, top(-0.19) - 0.006), (0.19, top(0.19) - 0.006), (0.19, top(0.19) + 0.035), (-0.19, top(-0.19) + 0.035)]
    b.solid([fr.at(a - 0.25, z, d + dd) for dd, z in book], fr.along * 0.5, PLASTER, bevel=0)
    cover = [(-0.205, top(-0.205) - 0.018), (0.205, top(0.205) - 0.018), (0.205, top(0.205) + 0.02), (-0.205, top(-0.205) + 0.02)]
    b.solid([fr.at(a - 0.27, z, d + dd) for dd, z in cover], fr.along * 0.54, CLOTH, bevel=0)


def outside_banner(f, b, u, z_top, width=0.95, length=2.0):
    """A cloth banner hung flat on a facade from an iron rod."""
    f.prism(b, rect(u - width / 2 - 0.1, z_top, u + width / 2 + 0.1, z_top + 0.05), -0.02, 0.1, IRON, bevel=0.004)
    outline = [(u - width / 2, z_top), (u + width / 2, z_top), (u + width / 2, z_top - length),
               (u, z_top - length - 0.3), (u - width / 2, z_top - length)]
    f.prism(b, outline, 0.02, 0.045, CLOTH, bevel=0)
    emblem = [(u - 0.22, z_top - 0.45), (u + 0.22, z_top - 0.45), (u + 0.22, z_top - 0.95), (u, z_top - 1.2), (u - 0.22, z_top - 0.95)]
    f.prism(b, emblem, 0.04, 0.055, GILT, bevel=0)


# ---------------------------------------------------- the Adventurers' Guild

GH_W, GH_D, GH_T, GH_G = 11.0, 6.0, 0.7, 7.0
GH_PITCH = 48.0


def adventurers_guild():
    """The guild hall at the head of Guild Court: a long, tall ashlar hall
    under a steep slate roof with dormers, buttressed between its windows, a
    copper fleche on the ridge and a crest over a great round arch. Inside,
    one 20.6 × 10.6 m room under a 7 m beamed ceiling: the quest board
    on the back wall between two lecterns, long tables either side of the
    lane from the door, the clerk's counter and shelves on the west wall, a
    hearth on the east wall, banners and candle wheels."""
    W, D, T, G = GH_W, GH_D, GH_T, GH_G

    def interior(b, plan, rooms, cut_up):
        back, left, right = rooms["back"], rooms["left"], rooms["right"]
        notice_board(back, b, 0.0, 1.1, 3.4, 2.0, seed=4)
        for a in (-3.5, 3.5):
            wall_banner(back, b, a, 6.4, width=1.1, length=2.0)
        for x in (-2.8, 2.8):
            lectern(Frame((x, 3.3, 0), X, Y), b, 0.0, 0.0)
            plan["blocks"].append((x - 0.35, 3.0, x + 0.35, 3.6))
        # The clerk: shelves of ledgers on the west wall, a counter before them.
        shelves(left, b, -3.0, 1.0, 2.8, depth=0.42, seed=13, stock=("box", "jar", "box"))
        plan["blocks"].append(left.rect(-3.0, 1.0, 0.0, 0.47))
        counter(left, b, -3.0, 1.0, 1.6, 2.25)
        plan["blocks"].append(left.rect(-3.05, 1.05, 1.55, 2.3))
        for a in (-1.8, 0.0):
            round_shield(left, b, a, 3.8)
        wall_banner(left, b, 3.8, 6.3, width=1.0, length=2.2)
        wall_banner(left, b, -4.2, 6.3, width=1.0, length=2.2)
        hearth(right, b, 0.0, G, width=3.2, depth=1.0)
        plan["blocks"].append(right.rect(-1.9, 1.9, 0.0, 1.3))
        weapon_rack(right, b, 2.4, 4.6, seed=11)
        plan["blocks"].append(right.rect(2.4, 4.6, 0.0, 0.5))
        for k, (cx, cy) in enumerate(((-4.6, -1.6), (4.6, -1.6), (-4.6, 1.2), (4.6, 1.2))):
            dining_set(b, plan, cx, cy, 3.4, 0.9, seed=k + 31)
        for x, y in ((-4.6, -0.2), (4.6, -0.2), (0.0, 1.6), (0.0, -2.8)):
            candle_wheel(b, x, y, G, drop=1.5)
        plan["anchors"].extend([
            {"kind": "quest-board", "at": (0.0, 3.9), "dir": (0, 1), "note": "reading the quest board"},
            {"kind": "lectern", "at": (-2.8, 2.6), "dir": (0, 1), "note": "the west lectern"},
            {"kind": "lectern", "at": (2.8, 2.6), "dir": (0, 1), "note": "the east lectern"},
            {"kind": "vendor", "at": tuple(left.at(-1.0, 0, 1.05))[:2], "dir": (1, 0), "note": "the guild clerk, behind the counter"},
            {"kind": "gather", "at": tuple(left.at(-1.0, 0, 2.9))[:2], "dir": (-1, 0), "note": "at the clerk's counter"},
            {"kind": "hearth", "at": (8.2, 0.0), "dir": (1, 0), "note": "warming by the hearth"},
            {"kind": "gather", "at": (-4.6, -0.2), "dir": (0, 1), "note": "between the west tables"},
        ])

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        for u in (-6.3, 6.3):
            buttress(f, b, u, width=0.8, stages=((0.7, 3.2), (0.52, 5.4), (0.36, None)), top_z=G - 0.25)
        for u in (-2.75, 2.75):
            outside_banner(f, b, u, 6.5)
            glow_lantern(f, b, u, 2.75)
        # The guild's arms on a carved stone corbel.
        f.prism(b, [(-0.4, 5.2), (0.4, 5.2), (0.55, 5.55), (-0.55, 5.55)], -0.02, 0.22, DRESSED, bevel=0.01)
        kite_shield(b, f.at(0.0, 0.0, 0.02), f.right, f.normal, 6.95, size=1.05, field=CLOTH)
        g = faces["back"]
        for u in (-6.3, 6.3):
            buttress(g, b, u, width=0.8, stages=((0.6, 3.2), (0.45, 5.4), (0.32, None)), top_z=G - 0.25)
        # The fleche: an open octagonal lantern on the ridge, a copper spire.
        ridge = top(0)
        octagon(b, (0, 0), 0.95, ridge - 0.9, ridge + 0.25, DRESSED, bevel=0.01)
        for k in range(8):
            ang = math.pi * (k + 0.5) / 4
            x, y = 0.72 * math.cos(ang), 0.72 * math.sin(ang)
            b.box((x - 0.09, y - 0.09, ridge + 0.24), (x + 0.09, y + 0.09, ridge + 1.75), DRESSED, bevel=0.01)
        octagon(b, (0, 0), 0.5, ridge + 0.24, ridge + 1.2, GLASS, bevel=0)
        octagon(b, (0, 0), 0.22, ridge + 0.5, ridge + 0.9, FIRE, bevel=0)
        octagon(b, (0, 0), 1.0, ridge + 1.74, ridge + 1.92, DRESSED, bevel=0.01)
        frustum(b, (0, 0), 0.98, 0.0, ridge + 1.91, ridge + 5.4, COPPER, n=8)
        finial(b, 0.0, 0.0, ridge + 5.25, 1.3)

    b, solids, front, plan = town_house(
        W, D, G, T=T, pitch=GH_PITCH, thick=0.32, over=0.55, verge=0.4, course=0.25,
        door=("open-arch", 0.0, 3.6, 3.4),
        windows={"front": [(-4.4, 1.4, 2.8, 2.2, False), (4.4, 1.4, 2.8, 2.2, False),
                           (-8.4, 1.4, 2.8, 2.2, False), (8.4, 1.4, 2.8, 2.2, False)],
                 "back": [(-6.2, 1.4, 2.8, 2.6, False), (6.2, 1.4, 2.8, 2.6, False)],
                 "left": [(-4.1, 1.1, 2.4, 2.6, False), (3.9, 1.1, 2.4, 2.6, False)],
                 "right": [(-3.6, 1.1, 2.4, 2.6, False), (3.6, 1.1, 2.4, 2.6, False)]},
        chimneys=((9.6, 0.0, 1.1),), dormers=(-4.4, 4.4), framed=False, quoined=True, plinth_top=0.5,
        gable_material=WALL, interior=interior, extras=extras)
    return b, solids, front, plan


# ------------------------------------------------------- Hollowroot Apothecary

def cauldron(b, x, y):
    """A black iron cauldron on three legs over glowing coals, its brew
    glowing."""
    octagon(b, (x, y), 0.5, -0.02, 0.06, DRESSED, bevel=0.01)
    octagon(b, (x, y), 0.3, 0.06, 0.16, FIRE, bevel=0.01)
    effect("fire", (x, y, 0.16), 0.4)
    for k in range(3):
        ang = 2 * math.pi * k / 3
        px, py = x + 0.42 * math.cos(ang), y + 0.42 * math.sin(ang)
        rod(b, Vector((px, py, 0.0)), Vector((x + 0.34 * math.cos(ang), y + 0.34 * math.sin(ang), 0.5)), 0.03, IRON)
    frustum(b, (x, y), 0.34, 0.5, 0.3, 0.62, IRON, n=12)
    frustum(b, (x, y), 0.5, 0.46, 0.62, 0.92, IRON, n=12)
    frustum(b, (x, y), 0.53, 0.53, 0.9, 0.97, IRON, n=12)
    octagon(b, (x, y), 0.43, 0.84, 0.935, FIRE, bevel=0)
    rod(b, Vector((x + 0.1, y - 0.1, 0.9)), Vector((x + 0.32, y - 0.38, 1.6)), 0.025, BEAM)


def herb_bundles(plan, xs, y, z):
    """Bundles of drying herbs hung from a beam at height z: the user's
    Hanging Herb Bundles model (ADR 0084), one 1.6 m pole of four at each x."""
    for k, x in enumerate(xs):
        plan.setdefault("inserts", []).append(("herb-bundles", (x, y, z - 0.93), 180.0 * (k % 2), None))


def hollowroot_apothecary():
    """A herbalist's shop: moss-jointed stone below, a sage-green plastered
    and timber-framed jetty above, a steep clay-tile roof, shuttered windows,
    herbs drying under the jetty and a hanging sign. Inside: shelves of jars
    and bottles behind a long counter, a cauldron glowing in the corner, a
    work table, herbs hung from every beam."""
    W, D, G = 5.6, 4.6, 4.6

    def interior(b, plan, rooms, cut_up):
        back, left, right = rooms["back"], rooms["left"], rooms["right"]
        shelves(back, b, -4.8, 4.8, 3.2, depth=0.42, seed=17, stock=("jar", "bottle", "jar", "box"))
        plan["blocks"].append(back.rect(-4.8, 4.8, 0.0, 0.47))
        counter(back, b, -2.6, 3.0, 1.6, 2.25)
        plan["blocks"].append(back.rect(-2.65, 3.05, 1.55, 2.3))
        shelves(right, b, -3.0, 0.4, 2.8, depth=0.42, seed=19, stock=("jar", "box", "bottle"))
        plan["blocks"].append(right.rect(-3.0, 0.4, 0.0, 0.47))
        cauldron(b, -3.6, 0.4)
        plan["blocks"].append((-4.15, -0.15, -3.05, 0.95))
        table(b, 3.0, -2.0, 1.2, 1.6, things=5, seed=23)
        plan["blocks"].append((2.35, -2.85, 3.65, -1.15))
        for y in (-2.2, 2.2):
            herb_bundles(plan, (-2.8, 0.0, 2.8), y, G - 0.32)
        for x in (-2.2, 2.4):
            b.box((x - 0.02, -0.02, G - 1.17), (x + 0.02, 0.02, G - 0.32), IRON, bevel=0)
            lamp = Vector((x, 0.0, G - 1.35))
            b.box(lamp - Vector((0.14, 0.14, 0.15)), lamp + Vector((0.14, 0.14, 0.15)), GLASS, bevel=0)
            b.box(lamp - Vector((0.06, 0.06, 0.1)), lamp + Vector((0.06, 0.06, 0.06)), FIRE, bevel=0)
            b.box(lamp + Vector((-0.17, -0.17, 0.15)), lamp + Vector((0.17, 0.17, 0.2)), IRON, bevel=0.005)
        plan["anchors"].extend([
            {"kind": "vendor", "at": tuple(back.at(0.2, 0, 1.05))[:2], "dir": (0, -1), "note": "the herbalist, behind the counter"},
            {"kind": "gather", "at": tuple(back.at(0.2, 0, 3.0))[:2], "dir": (0, 1), "note": "a customer at the counter"},
            {"kind": "cauldron", "at": (-2.7, 0.4), "dir": (-1, 0), "note": "stirring the cauldron"},
        ])

    def extras(b, faces, up_faces, top):
        hanging_sign(faces["front"], b, 3.6, 3.9, out=1.2, emblem=COPPER)

    built = town_house(W, D, G, T=0.6, E=7.4, J=0.35, pitch=55.0, thick=0.3, over=0.5, verge=0.35, course=0.25,
                       door=("open-square", 0.0, 3.0, 3.1),
                       windows={"front": [(-3.7, 1.3, 1.5, 1.1, True), (3.7, 1.3, 1.5, 1.1, True)],
                                "left": [(-2.6, 1.1, 1.4, 1.2, True), (2.4, 1.1, 1.4, 1.2, True)]},
                       upper_windows={"front": [(-3.2, 1.0), (0.0, 0.9), (3.2, 1.0)], "back": [(0.0, 1.0)],
                                      "left": [(0.0, 0.9)], "right": [(0.0, 0.9)]},
                       chimneys=((-3.8, 1.4, 0.9),), framed=True, stud=0.9, shuttered_upper=True,
                       interior=interior, extras=extras)
    # More drying under the jetty, outside.
    herb_bundles(built[3], (-3.8, 3.8), -D - 0.2, G + 0.12)
    return built


# ------------------------------------------------------------ the Mage Tower

MT_N = 16


def mage_tower():
    """The quarter's landmark: a round tower of violet-black rune stone in
    three stages, a corbelled and crenellated gallery, a belfry stage of
    tall stained-glass lights and a copper spire carrying a glowing
    crystal: about 31 m tall. Sealed, its rune-carved door shut."""
    n = MT_N
    b = Builder()
    low, cut_low = Builder(200000), Builder(500000)
    mid, cut_mid = Builder(300000), Builder(600000)
    top_, cut_top = Builder(400000), Builder(700000)
    R0, R1, R2 = 4.6, 4.0, 3.1
    Z1, Z2, Z3, Z4 = 9.0, 19.5, 20.1, 24.2
    low.solid(ngon((0, 0), R0, SKIRT), Vector((0, 0, Z1 - SKIRT)), WALL, bevel=0)
    mid.solid(ngon((0, 0), R1, Z1 - 0.02), Vector((0, 0, Z2 - Z1 + 0.02)), WALL, bevel=0)
    top_.solid(ngon((0, 0), R2, Z3 - 0.02), Vector((0, 0, Z4 - Z3 + 0.02)), WALL, bevel=0)
    b.solid(ngon((0, 0), R0 + 0.18, SKIRT + 0.1), Vector((0, 0, 0.7 - SKIRT - 0.1)), DRESSED, bevel=0.015)
    # Bands at the stage joints.
    b.solid(ngon((0, 0), R0 + 0.12, Z1 - 0.22), Vector((0, 0, 0.36)), DRESSED, bevel=0.012)
    b.solid(ngon((0, 0), R1 + 0.1, 13.6), Vector((0, 0, 0.26)), DRESSED, bevel=0.012)
    # The gallery: corbels, a floor slab and a crenellated parapet.
    for k in range(n):
        f = round_face(R1, k, n)
        f.prism(b, [(-0.25, Z2 - 1.0), (0.25, Z2 - 1.0), (0.25, Z2 - 0.01), (-0.25, Z2 - 0.01)], -0.05, 0.55, DRESSED, bevel=0.01)
        f.prism(b, [(-0.2, Z2 - 1.35), (0.2, Z2 - 1.35), (0.2, Z2 - 1.0), (-0.2, Z2 - 1.0)], -0.05, 0.3, DRESSED, bevel=0.01)
    b.solid(ngon((0, 0), R1 + 0.75, Z2 - 0.02), Vector((0, 0, 0.32)), DRESSED, bevel=0.012)
    for k in range(n):
        f = round_face(R1 + 0.75, k, n)
        half = (R1 + 0.75) * math.sin(math.pi / n)
        h = 1.15 if k % 2 == 0 else 0.6
        z0 = Z2 + 0.28 - 0.006 * (k % 2)
        f.prism(b, [(-half - 0.03, z0), (half + 0.03, z0), (half + 0.03, z0 + 0.02 + h), (-half - 0.03, z0 + 0.02 + h)],
                -0.42 - 0.002 * (k % 2), 0.0 - 0.002 * (k % 2), DRESSED if k % 2 else WALL, bevel=0.01)
    b.solid(ngon((0, 0), R2 + 0.14, Z4 - 0.1), Vector((0, 0, 0.3)), DRESSED, bevel=0.012)
    # The spire, its crystal.
    frustum(b, (0, 0), R2 + 0.45, 0.0, Z4 + 0.15, Z4 + 6.4, COPPER, n=n)
    b.solid(ngon((0, 0), R2 + 0.5, Z4 + 0.06), Vector((0, 0, 0.12)), COPPER, bevel=0)
    finial(b, 0.0, 0.0, Z4 + 6.25, 1.2)
    pyramid(b, Vector((0, 0, Z4 + 7.05)), 0.24, 0.24, 0.75, FIRE)
    pyramid(b, Vector((0, 0, Z4 + 7.05)), 0.24, 0.24, -0.4, FIRE)
    # The door and its steps, on the front face (-y).
    front = round_face(R0, 11, n)
    closed_door(front, b, cut_low, 0.0, w=1.3, h=2.6, T=0.7)
    for k, (out, z) in enumerate(((0.62, 0.16), (0.36, 0.32))):
        front.prism(b, rect(-1.05 + 0.08 * k, -0.2, 1.05 - 0.08 * k, z), -0.1, out, DRESSED, bevel=0.012)
    for k in (10, 12):
        glow_lantern(round_face(R0, k, n), b, 0.0, 2.4)
    # Lancet windows climbing the stages.
    for k, z in ((3, 3.2), (7, 5.6), (13, 6.2), (15, 3.0)):
        town_window(round_face(R0, k, n), b, cut_low, 0.0, 0.62, 1.7, z, 0.6, shutters=False, through=False)
    for k, z in ((1, 11.0), (5, 15.0), (9, 12.4), (11, 15.6), (13, 10.6), (15, 14.6)):
        town_window(round_face(R1, k, n), b, cut_mid, 0.0, 0.6, 1.7, z, 0.6, shutters=False, through=False)
    for k in range(1, n, 4):
        town_window(round_face(R2, k, n), b, cut_top, 0.0, 0.8, 2.5, Z3 + 0.6, 0.6, shutters=False, through=False)
    plan = {"interior": [], "doors": [], "blocks": [], "anchors": [], "solids": [
        (-R0, -R0, 0, R0, R0, Z1), (-R1 - 0.75, -R1 - 0.75, Z1, R1 + 0.75, R1 + 0.75, Z2 + 1.45),
        (-R2 - 0.5, -R2 - 0.5, Z2 + 1.45, R2 + 0.5, R2 + 0.5, Z4 + 4.0)]}
    return b, [(low, cut_low), (mid, cut_mid), (top_, cut_top)], R0 * math.cos(math.pi / n), plan


# ------------------------------------------------------------------ props

def founders_obelisk():
    """A marble obelisk on stepped dressed stone, gilt-capped."""
    b = Builder()
    for k, (h, z0, z1) in enumerate(((2.0, SKIRT, 0.28), (1.62, 0.28, 0.56), (1.26, 0.56, 0.84))):
        b.box((-h, -h, z0), (h, h, z1), DRESSED, bevel=0.015)
    b.box((-0.88, -0.88, 0.84), (0.88, 0.88, 2.5), WALL, bevel=0.015)
    b.box((-1.0, -1.0, 2.5), (1.0, 1.0, 2.7), DRESSED, bevel=0.015)
    b.box((-0.98, -0.98, 0.83), (0.98, 0.98, 1.02), DRESSED, bevel=0.012)
    # On each face a moulded stone frame round the founders' arms.
    for k, (along, out) in enumerate(((X, -Y), (-X, Y), (Y, X), (-Y, -X))):
        at = out * 0.88
        lift = 0.003 * (k % 2)
        for u0, u1, z0, z1 in ((-0.52, 0.52, 1.12, 1.24), (-0.52, 0.52, 2.28, 2.4), (-0.52, -0.4, 1.24, 2.28),
                               (0.4, 0.52, 1.24, 2.28)):
            pts = [at + along * u0 + Z * z0, at + along * u1 + Z * z0, at + along * u1 + Z * z1, at + along * u0 + Z * z1]
            b.solid([p - out * 0.02 for p in pts], out * (0.07 + lift), DRESSED, bevel=0)
        kite_shield(b, at + out * 0.002, along, out, 2.12, size=0.56, field=CLOTH)
    frustum(b, (0, 0), 0.92, 0.6, 2.68, 10.2, WALL, n=4)
    # A copper pyramidion on a stone collar, a gilt finial.
    b.box((-0.47, -0.47, 10.1), (0.47, 0.47, 10.24), DRESSED, bevel=0.01)
    pyramid(b, Vector((0, 0, 10.24)), 0.43, 0.43, 0.72, COPPER)
    finial(b, 0.0, 0.0, 10.9, 0.9)
    return prop(b, [(-2.0, -2.0, 2.0, 2.0)], 2.0)


def guild_noticeboard():
    """A free-standing notice board under a little shingled roof."""
    b = Builder()
    fr = Frame((0, 0.1, 0), -X, -Y)
    notice_board(fr, b, 0.0, 0.9, 1.8, 1.2, seed=9)
    for x in (-1.08, 1.08):
        b.box((x - 0.08, -0.08, SKIRT), (x + 0.08, 0.16, 2.55), BEAM, bevel=0.01)
    for s in (-1, 1):
        b.solid([Vector((-1.35, 0.04, 2.45)), Vector((-1.35, 0.04 + s * 0.55, 2.2)), Vector((-1.35, 0.04 + s * 0.55, 2.26)),
                 Vector((-1.35, 0.04, 2.51))], X * 2.7, SLATE, bevel=0)
    return prop(b, [(-1.2, -0.25, 1.2, 0.3)], 0.3, anchors=[
        {"kind": "quest-board", "at": (0.0, -0.9), "dir": (0, 1), "note": "reading the court's notice board"}])


PALETTES["guild"] = {"wall": None, "dressed": (176, 170, 158), "slate": None, **METALS,
                     "plaster": (210, 204, 190), "cloth": (40, 62, 120)}
PALETTES["apothecary"] = {"wall": None, "dressed": (150, 141, 124), "slate": None, **METALS,
                          "plaster": (176, 192, 156), "cloth": (82, 116, 64)}
PALETTES["mage"] = {"wall": None, "dressed": (92, 84, 104), "slate": None, **METALS, "copper": (70, 140, 128),
                    "cloth": (90, 50, 120)}
PALETTES["obelisk"] = {"wall": None, "dressed": (168, 162, 150), "slate": None, **METALS}
TOWN_BUILDINGS["adventurers-guild"] = {
    "design": adventurers_guild, "palette": "guild",
    "sets": {"wall": "ashlar", "dressed": "dressed-stone", "slate": "slate", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "stained-glass", "copper": "copper-seam"},
    "roof": {"pitch": GH_PITCH, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["hollowroot-apothecary"] = {
    "design": hollowroot_apothecary, "palette": "apothecary",
    "sets": {"wall": {"set": "moss-ashlar", "saturation": 0.55}, "dressed": "dressed-stone", "slate": "clay-tiles", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "glass-clear", "copper": "copper-seam"},
    "roof": {"pitch": 55.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["mage-tower"] = {
    "design": mage_tower, "palette": "mage",
    "sets": {"wall": "dark-arcane", "dressed": "dressed-stone", "door": "oak-planks-runes", "iron": "wrought-iron",
             "glass": "stained-glass", "copper": "copper-seam"},
    "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["founders-obelisk"] = {
    "design": founders_obelisk, "palette": "obelisk",
    "sets": {"wall": "marble", "dressed": "dressed-stone", "iron": "wrought-iron"}, "occlusion_size": 1024}
TOWN_BUILDINGS["guild-noticeboard"] = {"design": guild_noticeboard, "palette": "tavern", **PROP_SPEC}
