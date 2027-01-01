"""The Candle Crypt's hall (ADR 0235): floor, outer walls with their sealed
gates, the starting rooms and the leaves of their gates, candles, and the dead
on the floor. Built by `crypt_kit.py`. The map is the same turned half round,
so most parts are one half and scene.json stands them twice.

The green light through the sealed gates and the candles' warm light are
painted into the floor (`lit`): they are no lights of the game's."""
import numpy as np

from crypt_cover import *  # noqa: F401,F403
from crypt_cover import CRYPT, DAMP, DARK, POSES, RUST, STONE, TRIM, Bones, chain, frame, stone_col
from model_kit import *  # noqa: F401,F403
from model_kit import OUT

HX, HY = CRYPT["floor"]["width"] / 2, CRYPT["floor"]["depth"] / 2
ROOM = CRYPT["rooms"][0]
RW, RD, RH = ROOM["width"] / 2, ROOM["depth"], ROOM["ceiling"]
WH, TOP = CRYPT["walls"]["north"], 21.0                         # the wall's main part, and where it is lost in the dark
GW, GH, BAY = 6.6, 7.2, 4.3                                     # a sealed gate's opening, and half the width of its bay
NORTH_GATES, SIDE_GATES = [-27, -11.6, 11.6, 27], [-18, 0, 18]
IRON = mixc(C("night-5"), C("stone-1"), .35)
MIST, BRIGHT = C("leaf-5"), mixc(C("leaf-6"), C("sand-8"), .35)
GREEN, WARM, FLAME = (.42, 1.0, .5), (1.0, .52, .2), (1.0, .33, .06)
# Closed hatches, 3.6 m wide (x, y), and groups of candles (x, y, how many): each also half round.
HATCHES = [(-3.4, 13.5), (-22, 1), (-29, 21), (-20, -22)]
CANDLES = [(-11.5, -6, 6), (-16.5, 3.4, 5), (-2.5, -2.7, 3), (-26.9, 5.6, 5), (-24.4, -10.9, 5), (-6.7, 29.1, 5), (6.7, 29.1, 6), (-4.2, 37.2, 6), (4.25, 39.2, 5)]
# The dead (pose, x, y, turn): along the outer walls, and one against the tomb.
DEAD = [("sit", -20.0, 29.45, .1), ("prone", -13, 27.5, .5), ("sprawl", -7.9, 25.9, 1.9), ("knees", 18.7, 28.2, 1.45), ("half", 31.2, 26.8, -.9), ("curl", -37.4, 12.4, .8), ("sit", -39.4, 8.9, math.pi / 2 - .15),
        ("headless", -36.8, 25.4, 2.4), ("rest", 37.6, 9.4, .3), ("sit", 39.4, 25.6, -math.pi / 2 + .2), ("sit", 2.1, 2.65, .9 + math.pi / 2)]
SKULLS = [(-34.9, 9.8, .6), (-22.4, 28.3, 2), (36.4, 23.2, 4), (12.9, 28.6, 5.2)]
SIT = (dict(pelvis=(0, 0, .12), neck=(.02, .1, .66), head=(.06, .02, .8), shL=(.2, .1, .6), shR=(-.2, .1, .6), elL=(.33, .0, .34), elR=(-.34, .02, .33), haL=(.3, -.26, .08), haR=(-.16, -.3, .24),
            hipL=(.1, -.03, .12), hipR=(-.1, -.03, .12), knL=(.16, -.44, .42), knR=(-.2, -.5, .1), ftL=(.2, -.74, .06), ftR=(-.3, -.96, .05)), (.25, -1, -.45), (), True, (0, -1, 0))


def top(x): return GH * (.66 + .34 * math.sqrt(max(0, 1 - min(1, abs(x) / (GW / 2)) ** 1.8)))


def rod(g, p, q, r, col, sides=6):
    p, q = Vector(p), Vector(q); d = q - p; up = d.normalized(); f = frame(up, (0, 1, 0) if abs(up.y) < .9 else (1, 0, 0))
    tube(g, Matrix.Translation(p) @ f.to_4x4(), r, r, d.length, col, sides)


def tint(g, f):
    """Times every corner's colour by f(point): a number or a colour."""
    for face, cols in zip(g.f, g.c):
        for i, k in enumerate(face):
            t = f(g.v[k]); t = t if isinstance(t, tuple) else (t,) * 3; c = cols[i]; cols[i] = tuple(a * b for a, b in zip(c, t)) + (c[3],)


def stones(g, M, r, u0, u1, z0, z1, wide=1.9, high=.98, dark=1.0):
    """Courses of cut stones on a wall that looks to -y, each a worn face over the mortar."""
    if u1 - u0 < .3: return
    g.add([M @ Vector(p) for p in ((u0, .06, z0), (u1, .06, z0), (u1, .06, z1), (u0, .06, z1))], [(0, 1, 2, 3)], DARK)
    rows = max(1, round((z1 - z0) / high)); h = (z1 - z0) / rows
    for k in range(rows):
        n = max(1, round((u1 - u0) / wide)); step = (u1 - u0) / n; cuts = [u0] + [u0 + step * (i + (.5 if k % 2 else 0) + r.uniform(-.16, .16)) for i in range(0 if k % 2 else 1, n)] + [u1]
        for a, b in zip(cuts, cuts[1:]):
            out, c = r.uniform(.0, .07), .05; a, b, lo, hi = a + .02, b - .02, z0 + h * k + .02, z0 + h * (k + 1) - .02
            vs = [(a, .06, lo), (b, .06, lo), (b, .06, hi), (a, .06, hi), (a + c, -out, lo + c), (b - c, -out, lo + c), (b - c, -out, hi - c), (a + c, -out, hi - c)]
            col = tuple(q * dark for q in stone_col(r, min(5, lo))); edge = mixc(col, C("stone-4"), .3)
            g.add([M @ Vector(v) for v in vs], [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], [col, tuple(q * .5 for q in col), edge, edge, tuple(q * 1.15 for q in edge)])


def block(g, M, x0, x1, y0, y1, z0, z1, col, ch=.05):
    box(g, M @ Matrix.Translation(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)), x1 - x0, y1 - y0, z1 - z0, col, ch)


def warm_near(lights, reach=4.5, k=2.6):
    """The candles' light on a wall, for `tint`."""
    def f(p):
        t = sum(max(0, 1 - (Vector(p) - Vector(l)).length / reach) ** 2 for l in lights) * k
        return tuple(1 + t * c for c in WARM)
    return f


def loaded(name, size, paint):
    """Writes a tiling picture that `paint` makes of smooth noise."""
    rng = np.random.default_rng(len(name)); fy, fx = np.meshgrid(np.fft.fftfreq(size) * size, np.fft.fftfreq(size) * size, indexing="ij")
    def soft(at, sx=1, sy=1):
        q = np.fft.ifft2(np.fft.fft2(rng.normal(size=(size, size))) * np.exp(-((np.hypot(fx * sx, fy * sy) / at) ** 1.4))).real; return (q - q.mean()) / q.std()
    a = np.clip(paint(soft), 0, 1); image = bpy.data.images.new(name, size, size, alpha=False)
    image.pixels.foreach_set(np.dstack([a, np.ones((size, size))]).astype(np.float32).ravel())
    path = OUT / f"textures/{name}.jpg"; path.parent.mkdir(parents=True, exist_ok=True); image.filepath_raw, image.file_format = str(path), "JPEG"; image.save(quality=90); bpy.data.images.remove(image)


def stone_picture():
    def paint(soft):
        k = .8 + .075 * soft(5) + .05 * soft(16, 1, 2.2) + .03 * soft(60); crack = np.abs(soft(7)) < .018; k = np.where(crack & (soft(4) > .5), k * .72, k)
        return k[..., None] * np.array([1, 1.0, .98]) + np.clip(soft(4), 0, 2)[..., None] * np.array([-.03, .012, -.012])
    loaded("crypt-stone", 1024, paint)


# ---------------------------------------------------------------- a sealed gate
def sealed():
    """One bay of the wall, its opening's middle at the origin, looking to -y."""
    st, ir, ch = Geo(), Geo(), Geo(); r = random.Random(12); I = Matrix(); n = 11
    for i in range(n):                                       # the arch, and the wall over it
        a, b = -GW / 2 + GW * i / n, -GW / 2 + GW * (i + 1) / n; za, zb = top(a), top(b); zm = (za + zb) / 2
        box(st, Matrix.Translation(((a + b) / 2, .62, zm + .24)) @ Matrix.Rotation(-math.atan2(zb - za, b - a), 4, "Y"), math.hypot(b - a, zb - za) + .03, 1.6, .74, tuple(q * r.uniform(.88, 1.1) for q in TRIM), .07)
        block(st, I, a, b, .1, 1.2, zm + .2, WH, mixc(STONE[1], DARK, .25), 0)
    for s in (-1, 1):
        for k in range(4):
            h = GH * .66 / 4; x = s * (GW / 2 + .5); block(st, I, x - .5, x + .5, -.14 - .03 * (k % 2), 1.4, h * k, h * (k + 1) - .03, tuple(q * r.uniform(.88, 1.1) for q in TRIM), .07)
        x = s * (GW / 2 + .5); block(st, I, x - .5, x + .5, .04, 1.2, GH * .66, WH, STONE[1], .04); block(st, I, x - .5, x + .5, .1, 1.3, 0, WH, DARK, 0)
        block(st, I, *sorted((s * GW / 2, s * (GW / 2 + .4))), 1.3, 6, 0, 8, STONE[0], 0)
    block(st, I, -GW / 2, GW / 2, 1.2, 6, 7.5, 7.9, DARK, 0); block(st, I, -GW / 2 - .1, GW / 2 + .1, -.02, 6, -.3, -.012, STONE[0], 0)
    bars = 9
    for i in range(bars + 1):
        x = -GW / 2 + .12 + (GW - .24) * i / bars; rod(ir, (x, .5, -.05), (x, .5, top(x) + .1), .085, IRON, 6)
    for z in (.5, 2.5, 4.5): block(ir, I, -GW / 2, GW / 2, .42, .58, z - .09, z + .09, IRON, .02)
    for s in (-1, 1):
        line = lambda p, q, sag: [Vector(p).lerp(Vector(q), t / 6) + Vector((0, 0, -sag * 4 * (t / 6) * (1 - t / 6))) for t in range(7)]
        chain(ch, line((s * 3.25, .28, 4.9), (0, .2, 3.1), .22), .26, .05); chain(ch, line((s * 3.25, .28, 1.0), (0, .2, 2.5), .18), .26, .05)
    block(ch, I, -.52, .52, .02, .34, 2.15, 3.25, RUST, .06); block(ch, I, -.07, .07, 0, .04, 2.45, 2.72, C("night-1"), 0); block(ch, I, -.13, .13, -.005, .04, 2.66, 2.86, C("night-1"), .03)
    pts = [(.33 * math.cos(math.pi * i / 8), .18, 3.2 + .42 * math.sin(math.pi * i / 8)) for i in range(9)]
    for p, q in zip(pts, pts[1:]): rod(ch, p, q, .075, RUST, 6)
    # The light far back: bright low in the middle, gone at the sides.
    back = Geo(); w, h = 12, 10; vs = [(-GW / 2 - .1 + (GW + .2) * i / w, 5.6, 7.7 * j / h) for j in range(h + 1) for i in range(w + 1)]
    def shine(v):
        d = math.hypot(v[0] / 3.6, (v[2] - 2.6) / 5.4); return mixc(BRIGHT, tuple(q * .25 for q in MIST), min(1, d) ** .8)
    back.add(vs, [(j * (w + 1) + i, j * (w + 1) + i + 1, (j + 1) * (w + 1) + i + 1, (j + 1) * (w + 1) + i) for j in range(h) for i in range(w)], {i: shine(v) for i, v in enumerate(vs)})
    return st, ir, ch, back


def gate():
    st, ir, ch, back = sealed(); st.obj("arch", painted("crypt-stone", edge="stone-4", edge_k=.45, radius=.05)); ir.obj("bars", painted("iron", edge="stone-5", edge_k=.3, radius=.02, rough=.6))
    ch.obj("chains", painted("chain", edge="sand-4", edge_k=.4, radius=.02, rough=.6)); back.obj("light", light("mist"))
    def lit():
        sun(area=(5, 6), at=(0, 5.2, 3.6), to=(0, -2, 2.6), watts=900, color=GREEN)
    return dict(bake=2048, shade=.6, glow={"mist": 1.0}, lit=lit, ambient=.85)


def sun(at, to, watts, color, area=None, angle=None, soft=.25):
    kind = "AREA" if area else "SPOT" if angle else "POINT"; l = bpy.data.lights.new("lit", kind); l.energy, l.color = watts, color
    if area: l.shape, l.size, l.size_y = "RECTANGLE", *area
    else: l.shadow_soft_size = soft
    if angle: l.spot_size, l.spot_blend = math.radians(angle), .5
    o = bpy.data.objects.new("lit", l); o.location = at; o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler(); bpy.context.scene.collection.objects.link(o)


# ---------------------------------------------------------------- floor
def bays():
    """Where every sealed gate stands."""
    for x in NORTH_GATES:
        yield place(x, HY, 0); yield place(x, -HY, 0, math.pi)
    for y in SIDE_GATES: yield place(HX, y, 0, -math.pi / 2); yield place(-HX, y, 0, math.pi / 2)


def floor_lights():
    """What shines on the floor, and what stands in its way."""
    st, ir, ch, _ = sealed(); m = bpy.data.materials.new("caster"); solid = Geo()
    for g in (st, ir, ch):
        me = g.data("caster", m)
        for M in bays(): put("caster", me, M)
    for M in bays():
        sun(at=M @ Vector((.7, 20, 8.2)), to=M @ Vector((0, 0, 2.9)), watts=190000, color=GREEN, angle=46, soft=.16)
    for s in (-1, 1):                                        # the walls between the bays
        edges = [-HX - 1] + [e for x in NORTH_GATES[:2] for e in (x - BAY + .6, x + BAY - .6)] + [-RW] + [RW] + [e for x in NORTH_GATES[2:] for e in (x - BAY + .6, x + BAY - .6)] + [HX + 1]
        for a, b in zip(edges[::2], edges[1::2]): block(solid, Matrix(), a, b, *sorted((s * (HY + .3), s * (HY + 1.2))), -.1, 9, DARK, 0)
        edges = [-HY - 1] + [e for y in SIDE_GATES for e in (y - BAY + .6, y + BAY - .6)] + [HY + 1]
        for a, b in zip(edges[::2], edges[1::2]): block(solid, Matrix(), *sorted((s * (HX + .3), s * (HX + 1.2))), a, b, -.1, 9, DARK, 0)
        for e in (-1, 1): block(solid, Matrix(), *sorted((e * (RW + .02), e * (RW + .5))), *sorted((s * HY, s * (HY + RD))), -.1, RH, DARK, 0)
    for b in CRYPT["blocks"]: block(solid, place(b["x"], -b["z"], 0), -b["width"] / 2, b["width"] / 2, -b["depth"] / 2, b["depth"] / 2, .0, b["height"], DARK, 0)
    t = CRYPT["rounds"][0]; tube(solid, Matrix(), t["radius"], t["radius"], t["height"], DARK, 32); solid.obj("caster", m)
    for x, y, n in CANDLES:
        for s in (-1, 1): sun(at=(s * x, s * y, .75), to=(0, 0, 0), watts=80 * n, color=FLAME, soft=.12)
    for x, y in HATCHES:
        for s in (-1, 1): sun(at=(s * x, s * y, .55), to=(0, 0, 0), watts=55, color=GREEN, soft=.5)


def floor():
    """The north half and its room's floor: slabs, closed hatches. All seen from above, so its picture is laid flat."""
    r = random.Random(31); g, base, rim, glow_, ir = (Geo() for _ in range(5))
    def slabs(x0, x1, y0, y1):
        ys = [y0]
        while y1 - ys[-1] > 3.4: ys.append(ys[-1] + r.uniform(1.9, 2.7))
        ys.append(y1)
        for a, b in zip(ys, ys[1:]):
            xs = [x0]
            while x1 - xs[-1] > 4.4: xs.append(xs[-1] + r.uniform(1.9, 3.7))
            xs.append(x1)
            for p, q in zip(xs, xs[1:]):
                z = -r.uniform(.002, .022); c, e = .05, .025; col = tuple(k * r.uniform(.8, 1.12) for k in mixc(STONE[r.randrange(2)], DAMP, r.uniform(.15, .5)))
                vs = [(p + e, a + e, -.06), (q - e, a + e, -.06), (q - e, b - e, -.06), (p + e, b - e, -.06), (p + e + c, a + e + c, z), (q - e - c, a + e + c, z), (q - e - c, b - e - c, z), (p + e + c, b - e - c, z)]
                g.add(vs, [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], [col] + [mixc(col, C("stone-4"), .22)] * 4)
    slabs(-HX, 0, 0, HY); slabs(0, HX, 0, HY); slabs(-RW, RW, HY, HY + RD)
    for x0, x1, y0, y1 in ((-HX, 0, 0, HY), (0, HX, 0, HY), (-RW, RW, HY, HY + RD)): base.add([(x0, y0, -.058), (x1, y0, -.058), (x1, y1, -.058), (x0, y1, -.058)], [(0, 1, 2, 3)], DARK)
    for x, y in HATCHES + [(-x, -y) for x, y in HATCHES]:
        if y < 0: continue
        M = place(x, y, 0); w = 1.8
        for s in (-1, 1): block(rim, M, -w, w, *sorted((s * w, s * (w - .32))), -.05, .035, TRIM, .03); block(rim, M, *sorted((s * w, s * (w - .32))), -w + .32, w - .32, -.05, .035, TRIM, .03)
        k = 6; n = w - .3; vs = [(-n + 2 * n * i / k, -n + 2 * n * j / k, .004) for j in range(k + 1) for i in range(k + 1)]
        glow_.add([M @ Vector(v) for v in vs], [(j * (k + 1) + i, j * (k + 1) + i + 1, (j + 1) * (k + 1) + i + 1, (j + 1) * (k + 1) + i) for j in range(k) for i in range(k)], {i: mixc(tuple(q * .8 for q in MIST), tuple(q * .16 for q in MIST), (math.hypot(v[0], v[1]) / 1.9) ** 1.2) for i, v in enumerate(vs)})
        for i in range(8):
            a = -n + 2 * n * (i + .5) / 8; block(ir, M, a - .045, a + .045, -n, n, .006, .028, IRON, 0); block(ir, M, -n, n, a - .045, a + .045, .006, .022, IRON, 0)
    north = [(x, y) for x, y in HATCHES + [(-x, -y) for x, y in HATCHES] if y > 0]
    def lay(name, v, c):
        """Metres in the picture: two quarters one over the other, and beside them the room, the hatches' layers and the base."""
        if name == "base": return 59.5 + v.x * .01, 2 + v.y * .01
        if name == "slabs": return (v.x + 46.5, v.y - HY + .3) if c.y > HY else (v.x + HX + .3, v.y + .2) if c.x < 0 else (v.x + .3, v.y + HY + .6)
        k = min(range(len(north)), key=lambda i: math.hypot(c.x - north[i][0], c.y - north[i][1])); x, y = north[k]
        return v.x - x + 43.4 + 4.2 * ("rim", "glow", "bars").index(name), v.y - y + 15 + 4.2 * k
    stone = painted("crypt-floor", edge="stone-4", edge_k=.3, radius=.05, scale=.22, paint=.4)
    for o in (g.obj("slabs", stone), base.obj("base", stone), rim.obj("rim", stone), ir.obj("bars", painted("iron", edge="stone-5", edge_k=.3, radius=.02)), glow_.obj("glow", light("hatch"))):
        uv = o.data.uv_layers.new(name="atlas"); M = o.matrix_world; name = o.name.split(".")[0]
        for p in o.data.polygons:
            for li in p.loop_indices:
                u = lay(name, M @ o.data.vertices[o.data.loops[li].vertex_index].co, M @ p.center); uv.data[li].uv = (u[0] / 61, u[1] / 61)
    return dict(bake=4096, shade=.55, glow={"hatch": .8}, lit=floor_lights, ambient=.62)


# ---------------------------------------------------------------- walls
def wall_line(length, gates, door):
    """A whole side that looks to -y, its face at y = 0: the stones between the bays, and the dark part over them."""
    g = Geo(); I = Matrix(); r = random.Random(round(length)); half = length / 2; at = -half
    gaps = sorted([(x - BAY, x + BAY) for x in gates] + ([(-RW - .9, RW + .9)] if door else []))
    for a, b in gaps + [(half, half)]:
        stones(g, I, r, at, a, 0, WH)
        if a - at > 3: m = (a + at) / 2; block(g, I, m - .55, m + .55, -.2, .3, 0, WH, TRIM, .07); block(g, I, m - .75, m + .75, -.28, .3, 0, .6, TRIM, .07)
        at = b
    if door:
        for s in (-1, 1):
            for k in range(4): h = RH / 4; block(g, I, *sorted((s * (RW + .02), s * (RW + .9))), -.2 - .03 * (k % 2), 1.6, h * k, h * (k + 1) - .03, tuple(q * r.uniform(.88, 1.1) for q in TRIM), .07)
        block(g, I, -RW - .9, RW + .9, -.26, 1.6, RH + .02, WH - .02, TRIM, .09)
        for i in range(5): x = (i - 2) * 2.1; block(g, I, x - .42, x + .42, -.34, 0, RH + .5, RH + 1.5, STONE[2], .1)
    block(g, I, -half, half, -.34, .4, WH, WH + .55, TRIM, .08)
    stones(g, I, r, -half, half, WH + .55, TOP, 2.9, 1.5)
    posts = [-half] + [x + s * (BAY + .0) for x in gates for s in (-1, 1)] + [half]; posts = sorted(posts)
    spans = [x for x in posts if abs(x) < half - .1]; merged = []
    for x in spans:
        if merged and x - merged[-1] < 3.2: merged[-1] = (merged[-1] + x) / 2
        else: merged.append(x)
    for x in merged: block(g, I, x - .6, x + .6, -.3, .3, WH + .55, 15.4, TRIM, .09); block(g, I, x - .8, x + .8, -.42, .3, 15.4, 16, TRIM, .09)
    for a, b in zip(merged, merged[1:]):                     # blind arches from post to post
        k = 9; pts = [(a + (b - a) * i / k, 16 + min(3.6, (b - a) * .36) * math.sin(math.pi * i / k)) for i in range(k + 1)]
        for (x0, z0), (x1, z1) in zip(pts, pts[1:]): box(g, Matrix.Translation(((x0 + x1) / 2, .02, (z0 + z1) / 2)) @ Matrix.Rotation(-math.atan2(z1 - z0, x1 - x0), 4, "Y"), math.hypot(x1 - x0, z1 - z0) + .1, .55, .7, TRIM, .07)
    for s in (-1, 1): block(g, I, *sorted((s * half, s * (half - .7))), -.7, .3, 0, 16, TRIM, .09)
    # Darker to the floor and up into the vault, a breath of green round the gates.
    def shade(p):
        up = 1 if p[2] < WH else max(.0, 1 - (p[2] - WH) / (TOP - WH)) ** 1.3 * .9; foot = .62 + .38 * min(1, p[2] / 1.6)
        green = sum(max(0, 1 - math.hypot(p[0] - x, (p[2] - 3) * .8) / 7.5) ** 2 for x in gates) * .55
        return tuple(up * foot * (1 + green * c) for c in (.15, 1, .35))
    tint(g, shade); return g


def side(length, gates, door):
    stone_picture(); g = wall_line(length, gates, door)
    if door: tint(g, warm_near([(x, y - HY - .0, .6) for x, y, _ in CANDLES if 28 < y < 30]))
    g.obj("hall", painted("crypt-stone")); return dict(tile="crypt-stone", metres=4)


def room():
    """The north starting room, its opening's middle at the origin: three walls and the vault."""
    stone_picture(); g = Geo(); r = random.Random(7); out = 1.55
    stones(g, place(0, RD, 0), r, -RW, RW, 0, RH, 1.6, .9)
    for s in (-1, 1):
        M = place(s * RW, (RD + out) / 2, 0, -s * math.pi / 2); w = (RD - out) / 2; stones(g, M, r, -w, w, 0, RH, 1.6, .9)
        for y in (3.3, 7.2): block(g, Matrix(), *sorted((s * RW, s * (RW - .22))), y - .35, y + .35, 0, RH - .5, TRIM, .06)
    g.add([(-RW, out, RH - .02), (-RW, RD, RH - .02), (RW, RD, RH - .02), (RW, out, RH - .02)], [(0, 1, 2, 3)], STONE[0])
    for y in (3.3, 7.2): block(g, Matrix(), -RW, RW, y - .35, y + .35, RH - .55, RH, TRIM, .06)
    tint(g, lambda p: .55 + .45 * min(1, p[2] / 1.5)); tint(g, warm_near([(x, y - HY, .8) for x, y, _ in CANDLES if y > 30], 8, 2.4))
    g.obj("room", painted("crypt-stone")); return dict(tile="crypt-stone", metres=4)


def leaf():
    """One leaf of a starting gate: its hinge at the origin, +x to the middle of the opening."""
    w, h = RW - .14, RH - .1; ir, br = Geo(), Geo(); I = Matrix()
    for x in (.12, w - .11): block(ir, I, x - .11, x + .11, -.13, .13, .05, h, IRON, .03)
    for z in (.28, 2.3, 4.5, h - .16): block(ir, I, 0, w, -.11, .11, z - .15, z + .15, IRON, .03)
    for i in range(1, 8):
        x = .12 + (w - .23) * i / 8; rod(ir, (x, 0, .08), (x, 0, h), .07, IRON, 6)
        for z in (.28, 2.3, 4.5):
            for s in (-1, 1): box(br, Matrix.Translation((x, s * .125, z)) @ Matrix.Rotation(math.pi / 4, 4, "Y"), .13, .07, .13, RUST, .02)
    for a, b in ((2.45, 4.35), (4.35, 2.45)): rod(ir, (.25, 0, a), (w - .25, 0, b), .06, IRON, 6)
    for z in (1.0, 3.4, 5.9): rod(br, (0.02, 0, z - .28), (0.02, 0, z + .28), .17, RUST, 10)
    for s in (-1, 1):
        ring = [(w - .6 + .27 * math.cos(2 * math.pi * i / 10), s * .2, 1.95 + .27 * math.sin(2 * math.pi * i / 10)) for i in range(11)]
        for p, q in zip(ring, ring[1:]): rod(br, p, q, .045, RUST, 5)
    ir.obj("iron", painted("iron", edge="stone-5", edge_k=.4, radius=.02, rough=.6)); br.obj("rust", painted("rust", edge="sand-4", edge_k=.4, radius=.02, rough=.6))
    return dict(bake=1024, shade=.5, rough=.65)


# ---------------------------------------------------------------- candles and the dead
def candles():
    wax, fl = Geo(), Geo(); r = random.Random(17); n = 0
    for x, y, count in CANDLES:
        for i in range(count):
            a = i * 2.4 + x; d = .13 + .17 * math.sqrt(i); h = r.uniform(.14, .5) * (1.1 if i < 2 else .8); w = r.uniform(.05, .075); M = place(x + d * math.cos(a), y + d * math.sin(a), 0)
            pale = mixc(C("sand-7"), C("sand-8"), r.random()); tube(wax, M, w * 2.1, w * 1.7, .025, mixc(pale, C("sand-4"), .5), 8); tube(wax, M @ Matrix.Translation((0, 0, .02)), w * 1.1, w * .9, h, pale, 8)
            tube(wax, M @ Matrix.Translation((0, 0, h + .02)), .008, .006, .05, C("night-1"), 4)
            if i < 2:                                        # the game's own flame
                n += 1; e = bpy.data.objects.new(f"fx-candle-{n}", None); e.location = M @ Vector((0, 0, h + .05)); e.scale = (.2,) * 3; bpy.context.scene.collection.objects.link(e)
                continue
            tip = [(M @ Vector((q * math.cos(t), q * math.sin(t), h + z))) for q, z in ((.022, .07), (.03, .11)) for t in (0, 2.1, 4.2)] + [M @ Vector((0, 0, h + .045)), M @ Vector((0, 0, h + .21))]
            fl.add(tip, [(0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5), (1, 0, 6), (2, 1, 6), (0, 2, 6), (3, 4, 7), (4, 5, 7), (5, 3, 7)], {**{k: C("gold-4") for k in range(7)}, 7: C("ember-4")})
    wax.obj("wax", painted("wax", edge="sand-8", edge_k=.3, radius=.01, paint=.15)); fl.obj("flame", light("flame"))
    return dict(bake=1024, shade=.3, glow={"flame": 2.5, "wax": .12})


def fallen():
    """The dead on the floor, half of them: scene.json stands them twice."""
    from crypt_cover import bone_picture
    g = Geo(); r = random.Random(3); size = 1.15
    for pose, x, y, turn in DEAD:
        J, look, missing, jaw, chest = SIT if pose == "sit" else POSES[pose]; J = {k: (v[0], v[1], max(.03, v[2])) for k, v in J.items()}
        b = Bones(r.uniform(.8, 1.0)); b.body(J, look, missing, jaw, chest)
        if pose == "headless": b.skull((.5, .9, .1), frame((0, .25, 1), (1, .2, 0)), False)
        g.merge(b.g, place(x, y, .005, turn, size))
    for x, y, turn in SKULLS: b = Bones(.9); b.skull((0, 0, .11), frame((0, .2, 1), (1, .2, 0)), False); g.merge(b.g, place(x, y, 0, turn, 1.3))
    bone_picture(); o = g.obj("dead", painted("bone")); bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(o.data); bm.free()
    for p in o.data.polygons: p.use_smooth = True
    return dict(tile="bone", metres=.8, rough=.8)


def sky():
    """The dark over the walls: six squares one under the other, as `sky.rs` reads them."""
    n = 512; t = (np.arange(n) + .5) / n * 2 - 1; u, v = np.meshgrid(t, t); low, high = np.array(C("night-2")) * .5, np.array(mixc(C("teal-1"), C("leaf-1"), .5)) * .55; rng = np.random.default_rng(1); faces = []
    for face in range(6):
        up = {2: 1 / np.sqrt(1 + u * u + v * v), 3: -1 / np.sqrt(1 + u * u + v * v)}.get(face, -v / np.sqrt(1 + u * u + v * v))
        k = np.exp(-(up / .38) ** 2)[..., None]; c = low * (1 - k) + high * k; s = np.where(c < .0031308, c * 12.92, 1.055 * np.maximum(c, 1e-6) ** (1 / 2.4) - .055); faces.append(s + rng.uniform(-.5, .5, s.shape) / 255)
    a = np.clip(np.concatenate(faces), 0, 1)[::-1]; image = bpy.data.images.new("sky", n, 6 * n, alpha=False); image.pixels.foreach_set(np.dstack([a, np.ones(a.shape[:2])]).astype(np.float32).ravel())
    image.filepath_raw, image.file_format = str(OUT / "textures/sky.png"), "PNG"; image.save()


def candles_and_sky(): sky(); return candles()


PARTS = {"floor": floor, "gate": gate, "hall-north": lambda: side(2 * HX, NORTH_GATES, True), "hall-side": lambda: side(2 * HY, SIDE_GATES, False),
         "room": room, "leaf": leaf, "candles": candles_and_sky, "fallen": fallen}
