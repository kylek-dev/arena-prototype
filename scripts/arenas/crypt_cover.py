"""The Candle Crypt's cover (ADR 0235): one side of a long wall with
burial niches, what lies in them, the chained tomb and a coffin. Built by
`crypt_kit.py`. Each fills the rules' shape of `assets/maps/candle-crypt.json`
and stands on its middle; a wall is two sides back to back."""
from model_kit import *  # noqa: F401,F403
from model_kit import OUT

CRYPT = json.loads((ROOT / "assets/maps/candle-crypt.json").read_text(encoding="utf8"))
WALL, COFFIN, TOMB = CRYPT["blocks"][0], CRYPT["blocks"][2], CRYPT["rounds"][0]
DEEP, LONG, HIGH = WALL["width"] / 2, WALL["depth"], WALL["height"]

MOSS = mixc(C("stone-1"), C("leaf-2"), .22)                     # the grey-green of the chosen pictures
STONE = [mixc(MOSS, C("stone-3"), t) for t in (.12, .3, .5)]
TRIM = mixc(MOSS, C("stone-3"), .85)
DAMP, DARK = mixc(C("teal-1"), C("night-4"), .5), C("night-3")
RUST = mixc(C("sand-3"), C("night-7"), .45)

# The niches, each 2.5 m long, 1.05 m high and 1.15 m deep: five in a row, two rows.
NICHE, TALL, BACK, CAP = 2.5, 1.05, DEEP - 1.15, .4
LOW, UP = .65, 2.35
ALONG = [-7.3, -3.65, 0, 3.65, 7.3]
NICHES = [(y, z) for z in (LOW, UP) for y in ALONG]
# What is in them, the low row first: "" nothing, "potions", "bones", or one of
# the dead by pose, with "<" those whose head is to the south. 1 and 2 are the
# two sides of the west wall, 3 and 4 of the east one: no pose twice on a wall.
FILLS = {
    1: ["hang", "", "<curl", "potions", "", "potions", "<propped", "", "bones", "<sprawl"],
    2: ["", "<prone", "potions", "", "rest", "half", "", "headless", "<knees", "potions"],
    3: ["potions", "<headless", "", "propped", "", "", "prone", "potions", "<hang", "bones"],
    4: ["<rest", "", "", "knees", "potions", "curl", "potions", "", "<half", "sprawl"],
}


def stone_col(r, z):
    c = mixc(r.choice(STONE), r.choice(STONE), r.random())
    return mixc(tuple(q * r.uniform(.86, 1.14) for q in c), DAMP, max(0, .55 - z * .5))


def face(g, r, y0, y1, z0, z1, width=1.2):
    """A course of cut stones on the wall's face, over its mortar."""
    box(g, Matrix.Translation(((BACK + DEEP - .09) / 2, (y0 + y1) / 2, (z0 + z1) / 2)), DEEP - .09 - BACK, y1 - y0, z1 - z0, DARK, 0)
    n = max(1, round((y1 - y0) / width))
    cuts = [y0] + [y0 + (y1 - y0) * (i + r.uniform(-.16, .16)) / n for i in range(1, n)] + [y1]
    for a, b in zip(cuts, cuts[1:]):
        out = DEEP - .02 - r.uniform(0, .045)
        box(g, Matrix.Translation((out - .15, (a + b) / 2, (z0 + z1) / 2)), .3, b - a - .03, z1 - z0 - .03, stone_col(r, (z0 + z1) / 2), .035)


def wall():
    r = random.Random(41); g = Geo(); end = LONG / 2
    box(g, Matrix.Translation((BACK / 2, 0, HIGH / 2)), BACK, LONG - .1, HIGH - .05, mixc(DAMP, DARK, .45), 0)
    inner = end - .75
    def row(openings, half, z0, z1):
        at = -inner
        for y in openings: face(g, r, at, y - half, z0, z1, .9); at = y + half
        face(g, r, at, inner, z0, z1, .9)
    def course(z0, z1, n):
        for i in range(n): face(g, r, -inner, inner, z0 + (z1 - z0) * i / n, z0 + (z1 - z0) * (i + 1) / n)
    course(0, LOW, 1)
    for z in (LOW, UP):                                      # two stones high between the niches
        for k in (0, 1): row(ALONG, NICHE / 2, z + TALL * k / 2, z + TALL * (k + 1) / 2)
    course(LOW + TALL, UP, 1); course(UP + TALL, HIGH - CAP, 1)
    def slab(y, z, w, h, d, c):
        box(g, Matrix.Translation((DEEP - d / 2, y, z)), d, w, h, tuple(q * r.uniform(.9, 1.1) for q in c), .03)
    for y, z in NICHES:                                      # sill and lintel, a little proud
        slab(y, z - .05, NICHE + .34, .14, .5, TRIM); slab(y, z + TALL + .08, NICHE + .5, .2, .4, TRIM)
    for s in (-1, 1):                                        # the two ends, whole to the middle
        for i in range(5):
            h = (HIGH - CAP) / 5; box(g, Matrix.Translation((DEEP / 2, s * (end - .385), h * (i + .5))), DEEP, .77 - .03 * (i % 2), h - .025, mixc(stone_col(r, h * i), TRIM, .5), .05)
    box(g, Matrix.Translation((DEEP / 2, 0, HIGH - CAP / 2)), DEEP, LONG, CAP, TRIM, .07)
    box(g, Matrix.Translation((DEEP / 2, 0, .11)), DEEP, LONG, .22, mixc(TRIM, DAMP, .5), .05)
    g.obj("wall", painted("crypt-stone", edge="stone-4", edge_k=.45, radius=.05))
    return dict(bake=2048, shade=.75)


# ---------------------------------------------------------------- the dead
def frame(up, fwd):
    up = Vector(up).normalized(); fwd = Vector(fwd); fwd = (fwd - up * fwd.dot(up)).normalized(); side = fwd.cross(up).normalized()
    return Matrix((side, fwd, up)).transposed()


class Bones:
    """Bones of one skeleton in its own frame: back on z = 0, head to +y."""
    def __init__(s, tone): s.g = Geo(); s.tone = tone

    def col(s, z): return tuple(q * s.tone * (.42 + .58 * min(1, max(0, z / .3))) for q in mixc(C("sand-5"), C("sand-7"), .55))

    def rings(s, rows, sides, col=None):
        """Skin over rings [(centre, side, other side)], closed at both ends."""
        vs = [c + a * math.cos(2 * math.pi * i / sides) + b * math.sin(2 * math.pi * i / sides) for c, a, b in rows for i in range(sides)]
        fs = [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i) for k in range(len(rows) - 1) for i in range(sides)]
        fs += [tuple(reversed(range(sides))), tuple(range((len(rows) - 1) * sides, len(rows) * sides))]
        s.g.add(vs, fs, {i: col or s.col(v.z) for i, v in enumerate(vs)})

    def bone(s, p, q, r, knob=1.6, sides=6, profile=None):
        p, q = Vector(p), Vector(q); d = q - p
        if d.length < 1e-4: return
        a = d.orthogonal().normalized(); b = d.normalized().cross(a)
        rows = profile or [(0, knob * .7), (.05, knob), (.17, 1), (.5, .8), (.83, 1), (.95, knob), (1, knob * .7)]
        s.rings([(p + d * t, a * r * k, b * r * k) for t, k in rows], sides)

    def rod(s, p, q, r, sides=4): s.bone(p, q, r, sides=sides, profile=[(0, 1), (1, 1)])

    def ball(s, c, r, size=(1, 1, 1), F=None, sides=8, rows=5, col=None):
        F = F or Matrix.Identity(3); X, Y, Z = (F @ Vector(v) for v in ((1, 0, 0), (0, 1, 0), (0, 0, 1))); out = []
        for i in range(rows + 1):
            t = math.pi * (.06 + .88 * i / rows); out.append((Vector(c) - Z * r * size[2] * math.cos(t), X * r * size[0] * math.sin(t), Y * r * size[1] * math.sin(t)))
        s.rings(out, sides, col)

    def skull(s, c, F, jaw=True):
        c = Vector(c); P = lambda x, y, z: c + F @ Vector((x, y, z)); dark = tuple(q * .5 for q in C("night-1"))
        s.ball(P(0, -.02, .05), .135, (.92, 1.12, 1), F, 10, 6); s.ball(P(0, .075, -.04), .085, (1, .8, .85), F)
        for e in (-1, 1): s.ball(P(.052 * e, .122, .022), .038, (1, .45, 1.05), F, 7, 4, dark); s.ball(P(.078 * e, .075, -.03), .034, (1, 1, .7), F, 6, 3)
        s.ball(P(0, .142, -.035), .018, (.8, .5, 1.4), F, 4, 3, dark)
        s.rings([(P(0, .118, -.075), F @ Vector((.046, 0, 0)), F @ Vector((0, .024, 0))), (P(0, .122, -.108), F @ Vector((.04, 0, 0)), F @ Vector((0, .02, 0)))], 8)
        if jaw:
            pts = [P(-.08, 0, -.06), P(-.06, .09, -.145), P(0, .125, -.155), P(.06, .09, -.145), P(.08, 0, -.06)]
            for a, b in zip(pts, pts[1:]): s.rod(a, b, .022, 5)

    def body(s, J, look, missing=(), jaw=True, chest=(0, 0, 1)):
        V = {k: Vector(v) for k, v in J.items()}; F = frame(V["neck"] - V["pelvis"], chest); spine = lambda t: V["pelvis"].lerp(V["neck"], t)
        s.bone(spine(0), spine(1), .03, sides=6, profile=[((i + .5 * k) / 8, 1.25 if k else .75) for i in range(8) for k in (0, 1)])
        for i in range(6):
            t = .42 + .5 * i / 5; w = .175 - .045 * abs(i - 2.4) / 3; d = .21 - .03 * abs(i - 3) / 3
            for e in (-1, 1):
                last = None
                for a in range(5):
                    th = math.pi * .93 * a / 4; q = spine(t) + F @ Vector((e * w * math.sin(th), d * (1 - math.cos(th)) / 2, -.05 * math.sin(th / 2)))
                    if last is not None: s.rod(last, q, .018, 3)
                    last = q
        s.rod(spine(.5) + F @ Vector((0, .205, 0)), spine(.92) + F @ Vector((0, .195, 0)), .024, 5)
        for e, h in ((-1, "L"), (1, "R")):
            s.ball(spine(0).lerp(V["hip" + h], .55) + F @ Vector((0, .01, .03)), .09, (.95, .42, .95), F, 8, 4); s.rod(V["neck"] - F @ Vector((0, 0, .05)), V["sh" + h], .02, 5)
            for a, b, r in (("sh", "el", .027), ("el", "ha", .021), ("hip", "kn", .036), ("kn", "ft", .029)):
                if a + h in missing: continue
                p, q = V[a + h], V[b + h]; s.bone(p, q, r)
                if a in ("el", "kn"):
                    d = (q - p).normalized(); flat = d.cross(Vector((0, 0, 1))); flat = flat.normalized() if flat.length > .2 else Vector((0, 1, 0)); s.rod(p + flat * .034, q + flat * .02, r * .5)
                    toe = d if a == "el" else (Vector((0, 0, .8)) + d * .5).normalized()
                    for f in range(-2, 3): s.rod(q, q + toe * (.14 - .012 * abs(f)) + flat * .027 * f, .0115, 3)
        if "head" not in missing: s.skull(V["head"], frame(V["head"] - V["neck"], look), jaw)


LYING = dict(pelvis=(0, 0, .13), neck=(0, .62, .13), head=(0, .78, .15), shL=(-.21, .56, .12), shR=(.21, .56, .12), elL=(-.34, .28, .05), elR=(.34, .28, .05), haL=(-.36, -.02, .04), haR=(.36, -.02, .04),
             hipL=(-.12, -.05, .12), hipR=(.12, -.05, .12), knL=(-.16, -.52, .09), knR=(.16, -.52, .09), ftL=(-.18, -.98, .06), ftR=(.18, -.98, .06))


FOLDED = dict(elL=(-.31, .25, .09), elR=(.31, .25, .09), haL=(.05, .33, .37), haR=(-.05, .4, .38))
# How they lie, nobody as another: joints, where the face looks, what is gone,
# whether the jaw is there, where the chest faces. The opening is to +x.
POSES = {
    "rest": ({**LYING, **FOLDED}, (.5, 0, 1), (), True, (0, 0, 1)),
    "headless": ({**LYING, "elL": (-.36, .3, .05), "haL": (-.1, .1, .25), "knR": (.3, -.48, .09), "ftR": (.1, -.84, .06)}, (0, 0, 1), ("head",), True, (0, 0, 1)),
    "sprawl": ({**LYING, "elL": (-.38, .72, .06), "haL": (-.14, .93, .05), "elR": (.45, .5, .06), "haR": (.5, .8, .05), "knL": (-.34, -.42, .22), "ftL": (-.42, -.8, .05), "knR": (.3, -.45, .08), "ftR": (.5, -.76, .05)}, (-.7, .2, .5), (), True, (0, 0, 1)),
    "knees": ({**LYING, **FOLDED, "haR": (.3, -.02, .05), "knL": (-.1, -.3, .4), "ftL": (-.15, -.6, .06), "knR": (.2, -.34, .38), "ftR": (.17, -.68, .06)}, (1, 0, .6), (), True, (0, 0, 1)),
    "hang": ({**LYING, "shR": (.24, .56, .14), "elR": (.5, .44, .1), "haR": (.53, .4, -.27), "haL": (-.02, .3, .36), "elL": (-.31, .25, .09), "knL": (-.2, -.36, .34), "ftL": (-.14, -.74, .06)}, (.9, 0, .5), (), True, (0, 0, 1)),
    "half": ({**LYING, "haR": (.3, .02, .04), "elR": (.42, .3, .05), "knL": (-.05, -.53, .09), "ftL": (.16, -.95, .06)}, (1, 0, .2), ("knR", "elL"), False, (0, 0, 1)),
    "curl": (dict(pelvis=(0, 0, .2), neck=(.05, .55, .22), head=(.15, .7, .2), shL=(.02, .5, .41), shR=(.02, .5, .05), elL=(.28, .33, .24), haL=(.38, .56, .07), elR=(.26, .42, .05), haR=(.4, .66, .04),
                  hipL=(0, -.04, .3), hipR=(0, -.04, .1), knL=(.38, -.28, .2), knR=(.36, -.18, .06), ftL=(.2, -.7, .1), ftR=(.1, -.62, .05)), (1, .1, -.15), (), True, (1, 0, .1)),
    "prone": (dict(pelvis=(0, 0, .17), neck=(.02, .6, .27), head=(.08, .76, .19), shL=(-.2, .56, .24), shR=(.23, .55, .24), elL=(-.36, .72, .08), haL=(-.24, .9, .04), elR=(.47, .42, .09), haR=(.52, .36, -.26),
                   hipL=(-.12, -.05, .15), hipR=(.12, -.05, .15), knL=(-.3, -.46, .06), knR=(.14, -.52, .07), ftL=(-.12, -.84, .1), ftR=(.2, -.95, .05)), (1, .2, -.2), (), True, (0, 0, -1)),
    "propped": (dict(pelvis=(0, 0, .12), neck=(.04, .5, .5), head=(.13, .6, .62), shL=(-.19, .45, .47), shR=(.24, .43, .44), elL=(-.32, .2, .25), haL=(-.08, .05, .2), elR=(.42, .22, .2), haR=(.46, -.04, .04),
                     hipL=(-.12, -.04, .12), hipR=(.12, -.04, .12), knL=(-.16, -.42, .32), knR=(.24, -.5, .09), ftL=(-.16, -.78, .06), ftR=(.4, -.9, .06)), (.9, -.4, -.1), (), True, (0, 0, 1)),
}


# Bottles as rings of (radius, height); the drink reaches up to the mark.
BOTTLES = [
    ([(.02, 0), (.13, .01), (.19, .1), (.2, .18), (.15, .28), (.06, .34), (.05, .46), (.075, .47), (.075, .5)], .25),        # round flask
    ([(.02, 0), (.08, .01), (.09, .05), (.09, .36), (.045, .42), (.045, .5), (.065, .51), (.065, .54)], .3),                 # tall vial
    ([(.02, 0), (.15, .01), (.16, .05), (.13, .22), (.07, .27), (.07, .33), (.1, .34), (.1, .37)], .17),                     # squat jar
    ([(.02, 0), (.17, .01), (.18, .04), (.05, .32), (.045, .42), (.07, .43), (.07, .46)], .2),                                # cone
]
DRINKS = ["leaf-4", "ember-3", "arcane-4", "sky-4", "gold-3", "teal-4"]


def bottle(g, M, kind, drink, sides=12):
    rows, full = BOTTLES[kind]; top = rows[-1][1]; cork = [(rows[-1][0] * .6, top - .01), (rows[-1][0] * .7, top + .06), (.01, top + .065)]
    glass = mixc(C("teal-5"), C("stone-3"), .5); vs, cs = [], {}
    rows = [(q, z, None) for q, z in rows] + [(q, z, C("wood-2")) for q, z in cork]
    for q, z, own in rows:
        for i in range(sides):
            a = 2 * math.pi * i / sides; c = own or (C(drink, .75 + .5 * z / full) if z <= full else glass)
            if not own and i in (1, 2) and .04 < z: c = mixc(c, C("sand-8"), .55)          # a painted shine
            cs[len(vs)] = c; vs.append(M @ Vector((q * math.cos(a), q * math.sin(a), z)))
    n = len(rows); g.add(vs, [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i) for k in range(n - 1) for i in range(sides)], cs)


def potions(g, r, y, z):
    """Three to five on the sill's side, one of them fallen over."""
    kinds = r.sample(range(4), 4) + [r.randrange(4)]; drinks = r.sample(DRINKS, 5); n = r.randint(3, 5); at = -.95 + r.uniform(0, .2)
    for i in range(n):
        size = r.uniform(1.15, 1.5); M = place(DEEP - r.uniform(.33, .6), y + at, z + .02, r.uniform(-.4, .4), size)
        if i == n // 2: M = place(DEEP - .5, y + at, z + .02 + .17 * size, r.uniform(-.5, .5), size) @ Matrix.Rotation(math.radians(-84), 4, "X"); at += .32
        bottle(g, M, kinds[i], drinks[i]); at += 1.75 / n


def dead(side):
    """What one side of a wall holds: the dead as they came to rest, potions, a few bones."""
    g = Geo(); r = random.Random(9 + side); size = 1.1
    for (y, z), name in zip(NICHES, FILLS[side]):
        if not name: continue
        if name == "potions": potions(g, r, y, z); continue
        b = Bones(r.uniform(.86, 1.04))
        if name == "bones":
            for _ in range(6): a = r.uniform(0, math.pi); c = Vector((r.uniform(-.25, .2), r.uniform(-.8, .8), .045)); d = Vector((math.cos(a), math.sin(a), 0)) * r.uniform(.1, .2); b.bone(c - d, c + d, .027)
            g.merge(b.g, place(DEEP - .45, y, z + .02)); continue
        pose = name.lstrip("<"); J, look, missing, jaw, chest = POSES[pose]; b.body(J, look, missing, jaw, chest)
        if pose == "headless": b.skull((.28, .84, .1), frame((0, .25, 1), (1, .2, 0)), False)       # rolled to the front
        # Mirrored, not turned: the open side stays in front.
        at, askew = y + r.uniform(-.07, .07), r.uniform(-.13, .13); scale = (size, -size if name[0] == "<" else size, size)
        M = place(DEEP - .5, at, z + .02, askew, scale); out = max((M @ Vector(v)).x for v in b.g.v) - DEEP - .17
        g.merge(b.g, place(DEEP - .5 - max(0, out), at, z + .02, askew, scale))         # no hand far out of the wall
    # Darker toward the back of a niche, as its own shade would make it.
    shade = [.45 + .55 * min(1, max(0, (x - BACK) / (DEEP - .35 - BACK))) for x, _, _ in g.v]
    g.c = [[tuple(q * shade[k] for q in c[:3]) + (0.0,) for c, k in zip(cs, f)] for cs, f in zip(g.c, g.f)]
    bone_picture(); o = g.obj("dead", painted("bone"))
    bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(o.data); bm.free()
    for p in o.data.polygons: p.use_smooth = True
    return dict(tile="bone", metres=.8, rough=.8)


def bone_picture(size=256):
    """Soft stains that tile, light enough to leave the corners' colours."""
    import numpy as np
    rng = np.random.default_rng(3); freq = np.hypot(*np.meshgrid(np.fft.fftfreq(size) * size, np.fft.fftfreq(size) * size))
    noise_ = np.fft.ifft2(np.fft.fft2(rng.normal(size=(size, size))) * np.exp(-(freq / 9) ** 1.2)).real
    t = np.clip((noise_ - noise_.min()) / np.ptp(noise_), 0, 1)[..., None]; a, b = np.array([.72, .62, .47]), np.array([1, .98, .93])
    image = bpy.data.images.new("bone", size, size, alpha=False); image.pixels.foreach_set(np.dstack([a + (b - a) * np.clip(t * 1.7 - .25, 0, 1), np.ones((size, size))]).astype(np.float32).ravel())
    path = OUT / "textures/bone.jpg"; path.parent.mkdir(parents=True, exist_ok=True); image.filepath_raw, image.file_format = str(path), "JPEG"; image.save(quality=90); bpy.data.images.remove(image)


# ---------------------------------------------------------------- tomb and coffin
def disc(g, rows, sides, col):
    """A turned stone: rings of (radius, height) from the floor up, its top flat."""
    vs = [(q * math.cos(2 * math.pi * i / sides), q * math.sin(2 * math.pi * i / sides), z) for q, z in rows for i in range(sides)]; fs, cs = [], []
    for k in range(len(rows) - 1):
        for i in range(sides): j = (i + 1) % sides; fs.append((k * sides + i, k * sides + j, (k + 1) * sides + j, (k + 1) * sides + i)); cs.append(tuple(q * (.9 + .2 * ((i * 7 // 3) % 5) / 4) for q in col))
    fs.append(tuple(range((len(rows) - 1) * sides, len(rows) * sides))); cs.append(col); g.add(vs, fs, cs)


def chain(g, points, size=.3, r=.052):
    """Flat-lying links along a line of points, each leaning the other way."""
    points = [Vector(p) for p in points]; runs = [(b - a).length for a, b in zip(points, points[1:])]; total = sum(runs); n = round(total / .43)
    def on(d):
        for a, b, run in zip(points, points[1:], runs):
            if d <= run: return a.lerp(b, d / run), (b - a).normalized()
            d -= run
        return points[-1], (points[-1] - points[-2]).normalized()
    for i in range(n):
        c, d = on(total * (i + .5) / n); side = d.cross(Vector((0, 0, 1)));
        side = (side.normalized() if side.length > .1 else Vector((0, 1, 0))); up = side.cross(d); lean = math.radians(28 if i % 2 else -28); w = side * math.cos(lean) + up * math.sin(lean); o = d.cross(w); rim = 10
        vs = []
        for k in range(rim):
            a = 2 * math.pi * k / rim; out = d * size * math.cos(a) + w * size * .58 * math.sin(a); q = out.normalized(); vs += [c + out + q * r * math.cos(t) + o * r * math.sin(t) for t in (0, math.pi / 2, math.pi, 3 * math.pi / 2)]
        fs = [(k * 4 + t, ((k + 1) % rim) * 4 + t, ((k + 1) % rim) * 4 + (t + 1) % 4, k * 4 + (t + 1) % 4) for k in range(rim) for t in range(4)]; g.add(vs, fs, tuple(q * (.85 + .3 * (i % 3) / 2) for q in RUST))


def tomb():
    R, H = TOMB["radius"], TOMB["height"]; g = Geo(); r = random.Random(5); sides = 40
    disc(g, [(R, 0), (R, .24), (R - .06, .3), (R - .35, .3)], sides, mixc(TRIM, DAMP, .35))
    disc(g, [(R - .32, .28), (R - .38, .4), (R - .38, H - .36)], sides, STONE[1])
    disc(g, [(R - .3, H - .3), (R - .08, H - .26), (R - .04, H - .2), (R - .04, H - .06), (R - .1, H - .002), (R - .5, H - .002)], sides, TRIM)
    for i in range(12):                                      # ribs round the drum
        a = 2 * math.pi * (i + .5) / 12; box(g, Matrix.Rotation(a, 4, "Z") @ Matrix.Translation((R - .36, 0, .66)), .16, .3, .72, mixc(STONE[2], TRIM, .5), .03)
    for i in range(6):                                       # the lid's slabs, laid in a ring round its middle
        a, b = (2 * math.pi * (i + e) / 6 + .0 for e in (.012, .988)); pts = [(q * math.cos(a + (b - a) * k / 6), q * math.sin(a + (b - a) * k / 6)) for q, ks in ((R - .52, range(7)), (.86, range(6, -1, -1))) for k in ks]; n = len(pts)
        g.add([(x, y, H) for x, y in pts] + [(x, y, H - .1) for x, y in pts], [tuple(range(n))] + [(k, k + n, (k + 1) % n + n, (k + 1) % n) for k in range(n)], stone_col(r, 2))
    disc(g, [(.82, H - .08), (.82, H + .04), (.76, H + .07)], 24, TRIM)
    seam = Geo(); disc(seam, [(R - .36, H - .37), (R - .3, H - .33), (R - .36, H - .29)], sides, C("leaf-5"))
    irons = Geo(); edge = R - .02
    for i in range(6):
        a = math.pi / 6 + i * math.pi / 3; d = Vector((math.cos(a), math.sin(a), 0)); up = Vector((0, 0, 1))
        chain(irons, [d * .55 + up * (H + .1), d * (R - .35) + up * (H + .05), d * edge + up * (H - .08), d * (R + .02) + up * (H - .42), d * (R - .12) + up * .36]); box(irons, Matrix.Translation(d * (R - .14) + up * .34) @ Matrix.Rotation(a, 4, "Z"), .2, .34, .12, C("night-4"), .02)
    box(irons, Matrix.Translation((0, 0, H + .13)) @ Matrix.Rotation(.3, 4, "Z"), .62, .72, .16, mixc(RUST, C("night-5"), .4), .04)       # the lock, lying flat
    box(irons, Matrix.Translation((0, 0, H + .215)) @ Matrix.Rotation(.3, 4, "Z"), .1, .26, .02, C("night-1"), 0)
    g.obj("tomb", painted("crypt-stone", edge="stone-4", edge_k=.45, radius=.05)); irons.obj("chains", painted("iron", edge="sand-4", edge_k=.4, radius=.02, rough=.6)); seam.obj("seam", painted("seam", edge="leaf-6"))
    return dict(bake=2048, shade=.65, glow={"seam": 1.0})


def coffin():
    W, L, H = COFFIN["width"], COFFIN["depth"], COFFIN["height"]; g = Geo(); at = lambda x, y, z: Matrix.Translation((x, y, z))
    box(g, at(0, 0, .11), W, L, .22, mixc(TRIM, DAMP, .35), .05); box(g, at(0, 0, .56), W - .42, L - .42, .72, STONE[1], .04)
    for s in (-1, 1):
        for y in (-2.1, 0, 2.1): box(g, at(s * (W / 2 - .2), y, .56), .12, 1.55, .5, STONE[0], .04)
        for y in (-L / 2 + .24, -1.05, 1.05, L / 2 - .24): box(g, at(s * (W / 2 - .19), y, .57), .2, .26, .7, TRIM, .04)
        box(g, at(0, s * (L / 2 - .2), .56), 1.7, .12, .5, STONE[0], .04)
    box(g, at(0, 0, H - .17), W - .04, L - .04, .33, TRIM, .09)
    box(g, at(0, 0, H - .01), .34, L - 1.4, .05, STONE[2], .02); box(g, at(0, 1.1, H - .012), 1.5, .34, .05, STONE[2], .02)
    g.obj("coffin", painted("crypt-stone", edge="stone-4", edge_k=.45, radius=.05)); return dict(bake=1024, shade=.65)


PARTS = {"wall": wall, **{f"niches-{side}": (lambda side=side: dead(side)) for side in FILLS}, "tomb": tomb, "coffin": coffin}
