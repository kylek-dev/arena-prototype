"""The hub town's buildings and props (ADR 0081), part of
`build_procedural_building.py`: that script executes this file into its own
namespace (after its parts and before `BUILDINGS`), so everything here uses
its `Builder`, `Facade`, materials and parts directly, and registers designs
in `TOWN_BUILDINGS`.

Blender axes as in the main script: z up, the front faces -y, the origin on
the ground at the middle of the main block. A design returns
`(trims, [(wall_solid, cutter), ...], front, plan)`; `plan` is the collision
plan (Blender x, y): `interior` and `doors` (walkable rectangles), `blocks`
(furniture), `solids` (camera boxes, with heights) and `anchors`.
"""

# The floor's top inside; bodies stand at 0, sinking 3 cm into planks.
FLOOR_Z = 0.03
# Foundations reach this far below the ground (a skirt on uneven ground).
SKIRT = -0.6
# A doorway's walkable rectangle reaches this far into the room, and past
# the lot's front line into the street (the rules join areas overlapping by
# more than a metre; the plan generator wants 1.2 m).
DOOR_IN, DOOR_OUT = 1.25, 1.45
# hub.rs::RECESS: the lot's front line stands this far ahead of the front face.
LOT_RECESS = 0.8
# Camera solids below this height count against where bodies walk; above
# it (lintels, ceilings, roofs) they may span the rooms.
HEADROOM = 2.4


class Frame:
    """A room-side frame on a wall: `a` along it, `z` up, `d` into the room
    from its inner face. Every axis is a world axis, so boxes stay boxes."""

    def __init__(self, origin, along, inward):
        self.origin, self.along, self.inward = Vector(origin), Vector(along), Vector(inward)

    def at(self, a, z=0.0, d=0.0):
        return self.origin + self.along * a + Z * z + self.inward * d

    def box(self, b, a0, a1, z0, z1, d0, d1, material, bevel=BEVEL):
        p, q = self.at(a0, z0, d0), self.at(a1, z1, d1)
        b.box(Vector(map(min, p, q)), Vector(map(max, p, q)), material, bevel)

    def rect(self, a0, a1, d0, d1):
        """A floor rectangle (x0, y0, x1, y1) for the plan."""
        p, q = self.at(a0, 0, d0), self.at(a1, 0, d1)
        return (min(p.x, q.x), min(p.y, q.y), max(p.x, q.x), max(p.y, q.y))


def walls_of(W, D, T):
    """The four facades of a W × D (half sizes) box, and the room-side
    frames of its walls (`a` running as the facade's `u`)."""
    faces = {
        "front": Facade((0, -D, 0), X, -Y),
        "back": Facade((0, D, 0), -X, Y),
        "left": Facade((-W, 0, 0), -Y, -X),
        "right": Facade((W, 0, 0), Y, X),
    }
    rooms = {
        "front": Frame((0, -D + T, 0), X, Y),
        "back": Frame((0, D - T, 0), -X, -Y),
        "left": Frame((-W + T, 0, 0), -Y, X),
        "right": Frame((W - T, 0, 0), Y, -X),
    }
    return faces, rooms


def shell(walls, W, D, T, top, bottom=SKIRT):
    """Hollow walls: one closed ring T thick round the footprint, from the
    foundation skirt to `top`, so rooms can be cut into."""
    path = [(-W, -D), (W, -D), (W, D), (-W, D)]
    walls.ring(path, [(-T, bottom), (0, bottom), (0, top), (-T, top)], WALL, closed=True)


def plinth(b, W, D, z1=0.55, out=0.07, material=DRESSED):
    """A dressed plinth course round the foot, sunk to the skirt: the
    building reads as standing on the ground, not on it."""
    path = [(-W, -D), (W, -D), (W, D), (-W, D)]
    b.ring(path, [(-0.05, SKIRT + 0.05), (out, SKIRT + 0.05), (out, z1 - 0.06), (out - 0.05, z1), (-0.05, z1)], material)


def town_window(f, b, cut, u0, w, h, z, T, shutters=True, through=True, material=WALL):
    """A casement window: through the wall (`through`: light and sightlines
    both ways) or a recess, with a dressed sill, oak lintels outside and in,
    a frame with a cross, clear glass and plank shutters."""
    back = -T - 0.1 if through else -0.42
    f.prism(cut, rect(u0 - w / 2, z, u0 + w / 2, z + h), back, 0.4, material, bevel=0)
    f.prism(b, rect(u0 - w / 2 - 0.12, z - 0.12, u0 + w / 2 + 0.12, z + 0.025), -0.372, 0.07, DRESSED, bevel=0.012)
    f.prism(b, rect(u0 - w / 2 - 0.25, z + h - 0.02, u0 + w / 2 + 0.25, z + h + 0.22), -0.42, 0.05, BEAM, bevel=0.015)
    if through:
        f.prism(b, rect(u0 - w / 2 - 0.05, z - 0.03, u0 + w / 2 + 0.05, z + 0.035), -T - 0.05, -0.33, BEAM, bevel=0.01)
        f.prism(b, rect(u0 - w / 2 - 0.2, z + h - 0.035, u0 + w / 2 + 0.2, z + h + 0.2), -T - 0.04, -T + 0.25, BEAM, bevel=0.012)
    f.prism(b, rect(u0 - w / 2 + 0.01, z + 0.012, u0 + w / 2 - 0.01, z + h - 0.008), -0.33, -0.30, GLASS, bevel=0)
    for side in (-1, 1):
        edge = u0 + side * w / 2
        lo, hi = sorted((edge + side * 0.02, edge - side * 0.06))
        f.prism(b, rect(lo, z - 0.02, hi, z + h + 0.02), -0.36, -0.26, DOOR, bevel=0.006)
    for z0, z1 in ((z, z + 0.07), (z + h - 0.06, z + h + 0.01)):
        f.prism(b, rect(u0 - w / 2 + 0.06, z0, u0 + w / 2 - 0.06, z1), -0.355, -0.265, DOOR, bevel=0.006)
    f.prism(b, rect(u0 - 0.03, z + 0.07, u0 + 0.03, z + h - 0.06), -0.35, -0.27, DOOR, bevel=0.005)
    f.prism(b, rect(u0 - w / 2 + 0.06, z + 0.55 * h - 0.03, u0 - 0.03, z + 0.55 * h + 0.03), -0.345, -0.275, DOOR, bevel=0.005)
    f.prism(b, rect(u0 + 0.03, z + 0.55 * h - 0.03, u0 + w / 2 - 0.06, z + 0.55 * h + 0.03), -0.345, -0.275, DOOR, bevel=0.005)
    if not shutters:
        return
    for side in (-1, 1):
        inner, outer = w / 2 + 0.08, w + 0.1
        lo, hi = sorted((u0 + side * inner, u0 + side * outer))
        f.prism(b, rect(lo, z + 0.02, hi, z + h - 0.02), -0.02, 0.05, DOOR, bevel=0.01)
        for strap in (z + 0.2, z + h - 0.2):
            a, c = sorted((u0 + side * (inner + 0.03), u0 + side * (outer - 0.08)))
            f.prism(b, rect(a, strap - 0.035, c, strap + 0.035), 0.045, 0.065, IRON, bevel=0.005)


def open_door(f, b, cut, u0, w, spring, T, leaves=True):
    """An open round-arched doorway through the wall: dressed jambs and
    voussoirs, a stone threshold, and plank leaves folded back flat against
    the room-side wall (inside the body's margin, so no one snags). Returns
    the arch's apex."""
    R = w / 2
    f.prism(cut, shifted(arch_outline(w, -0.08, spring, R, 0.32), u0), -T - 0.1, 0.4, WALL, bevel=0)
    lining(f, b, u0, w, -0.05, spring, R, 0.0, 0.34, -T - 0.025, 0.06, long=0.12)
    hood(f, b, u0, w, spring, R, 0.36, 0.5, drop=0.35, t1=0.17)
    f.prism(b, rect(u0 - w / 2 + 0.02, -0.12, u0 + w / 2 - 0.02, FLOOR_Z + 0.02), -T - 0.02, 0.45, DRESSED, bevel=0.012)
    if leaves:
        for side in (-1, 1):
            # Folded back inside: t just inside the wall's room face, from
            # the jamb stones' far edge out along the wall.
            near, far = w / 2 + 0.42, w / 2 + 0.42 + w / 2 - 0.06
            lo, hi = sorted((u0 + side * near, u0 + side * far))
            top = spring + 0.6
            f.prism(b, rect(lo, 0.08, hi, top), -T - 0.1, -T - 0.035, DOOR, bevel=0.01)
            for strap in (0.5, 1.5, top - 0.4):
                a, c = sorted((u0 + side * (near + 0.04), u0 + side * (far - 0.12)))
                f.prism(b, rect(a, strap - 0.05, c, strap + 0.05), -T - 0.115, -T - 0.095, IRON, bevel=0.005)
    return spring + R + 0.5


def closed_door(f, b, cut, u0, w=1.2, h=2.3, T=0.6):
    """A plank door set back in the wall (a sealed building's)."""
    f.prism(cut, rect(u0 - w / 2, -0.05, u0 + w / 2, h + 0.05), -0.45, 0.4, WALL, bevel=0)
    f.prism(b, rect(u0 - w / 2 - 0.3, h, u0 + w / 2 + 0.3, h + 0.28), -0.5, 0.06, BEAM, bevel=0.015)
    f.prism(b, rect(u0 - w / 2 - 0.3, -0.12, u0 + w / 2 + 0.3, 0.14), -0.48, 0.42, DRESSED, bevel=0.015)
    f.prism(b, rect(u0 - w / 2 - 0.02, 0.14, u0 + w / 2 + 0.02, h), -0.36, -0.3, DOOR, bevel=0.01)
    for strap in (0.45, 1.2, h - 0.4):
        f.prism(b, rect(u0 - w / 2 + 0.04, strap - 0.045, u0 + w / 2 - 0.14, strap + 0.045), -0.305, -0.285, IRON, bevel=0.005)
    f.prism(b, rect(u0 + w / 2 - 0.22, 1.0, u0 + w / 2 - 0.14, 1.12), -0.305, -0.24, IRON, bevel=0.008)


def glow_lantern(f, b, u, z):
    """The hall's wall lantern with a flame in it."""
    lantern(f, b, u, z)
    centre = f.at(u, z, 0.45)
    b.box(centre + Vector((-0.04, -0.04, -0.2)), centre + Vector((0.04, 0.04, -0.05)), FIRE, bevel=0)


def framing(f, b, u0, u1, z0, z1, openings=(), spacing=1.5, braces=True, shuttered=False, lift=0.0):
    """Timber framing on a plastered face between u0..u1, z0..z1: a sole
    plate (its foot 2 cm below z0, so it never lies flush with the face's
    underside) and wall plate, posts no more than `spacing` apart and either
    side of each opening ((u, w) pairs; clear of shutters if `shuttered`),
    and braces down from the corners. The plates and corner posts run 7 cm
    past the face's ends, so they wrap the corner instead of ending flush
    with the next face; give the faces either side of a corner different
    `lift`s so their plates don't lie flush either."""
    width = 0.22
    u0, u1 = u0 - 0.07, u1 + 0.07
    z0, z1 = z0 + lift, z1 + lift
    f.prism(b, rect(u0, z0 - 0.02, u1, z0 + 0.26), -0.04, 0.06, BEAM, bevel=0.012)
    f.prism(b, rect(u0, z1 - 0.24, u1, z1 - 0.012 - 2 * lift), -0.04, 0.06, BEAM, bevel=0.012)
    posts = [u0 + width / 2, u1 - width / 2]
    for u, w in openings:
        gap = w + 0.26 if shuttered else w / 2 + 0.36
        posts += [u - gap, u + gap]
    posts.sort()
    filled = []
    for a, c in zip(posts, posts[1:]):
        filled.append(a)
        gap = c - a
        if gap > spacing + 0.3 and not any(a < u < c for u, _ in openings):
            n = math.ceil(gap / spacing)
            filled += [a + gap * k / n for k in range(1, n)]
    filled.append(posts[-1])
    for u in filled:
        f.prism(b, rect(u - width / 2, z0 + 0.26, u + width / 2, z1 - 0.24), -0.035, 0.05, BEAM, bevel=0.01)
    # A mid rail between posts away from openings.
    mid = (z0 + z1) / 2
    for a, c in zip(filled, filled[1:]):
        if any(a - 0.4 < u < c + 0.4 for u, _ in openings):
            continue
        f.prism(b, rect(a + width / 2, mid - 0.09, c - width / 2, mid + 0.09), -0.03, 0.045, BEAM, bevel=0.008)
    if braces:
        h = z1 - 0.24 - (z0 + 0.26)
        for u, s in ((filled[0], 1), (filled[-1], -1)):
            p0 = (u + s * width / 2, z1 - 0.24)
            p1 = (u + s * (width / 2 + min(1.0, h * 0.6)), z0 + 0.26)
            k = 0.09
            outline = [(p0[0], p0[1] - 0.02), (p0[0], p0[1] - 0.02 - 2 * k * 1.6),
                       (p1[0] - s * 2 * k * 1.2, p1[1] + 0.02), (p1[0], p1[1] + 0.02)]
            f.prism(b, outline, -0.025, 0.04, BEAM, bevel=0.008)


def gable_roof(b, W, D, E, pitch, thick, over, verge, course, lip, rounded=False, offset=0.03):
    """A pitched roof with its ridge along x: a slab on the walls (its
    underside through their top edges at y = ±D, height E), overhanging
    `over` at the eaves and `verge` past the gables, with courses on top.
    Returns (under, top) as functions of y."""
    tan, cos = math.tan(math.radians(pitch)), math.cos(math.radians(pitch))
    under = lambda y: E + (D - abs(y)) * tan
    top = lambda y: under(y) + thick / cos
    yo, xr = D + over, W + verge
    slab = [(-yo, under(yo)), (-yo, top(yo)), (0, top(0)), (yo, top(yo)), (yo, under(yo)), (0, under(0))]
    b.solid([Vector((-xr, y, z)) for y, z in slab], X * 2 * xr, SLATE, bevel=0)
    roof_courses(b, pitch, top, yo, -xr - 0.02, xr + 0.02, course, lip, SLATE, offset=offset, rounded=rounded)
    # A ridge roll of the same material: an octagon along the ridge.
    r = 0.17
    ring_pts = [Vector((-xr - 0.05, r * math.cos(math.pi * (k + 0.5) / 4), top(0) + r * math.sin(math.pi * (k + 0.5) / 4) - 0.05))
                for k in range(8)]
    b.solid(ring_pts, X * (2 * xr + 0.1), SLATE, bevel=0)
    # Bargeboards along the verges (oak), over the slab's and courses' ends.
    for sx in (-1, 1):
        lo, hi = sorted((sx * (xr - 0.01), sx * (xr + 0.1)))
        for s in (-1, 1):
            pts = [(0, under(0) - 0.08), (s * (yo + 0.02), under(yo) - 0.08), (s * (yo + 0.02), top(yo) + 0.09),
                   (0, top(0) + 0.09)]
            b.solid([Vector((lo, y, z)) for y, z in pts], X * (hi - lo), BEAM, bevel=0.01)
    return under, top


def gable_ends(g, W, D, E, under, T=0.6, material=WALL):
    """The triangular gable walls over the end walls, up to the roof's
    underside."""
    for sx in (-1, 1):
        x0 = W - T if sx > 0 else -W
        g.solid([Vector((x0, y, z)) for y, z in ((-D, E), (D, E), (0, under(0)))], X * T, material, bevel=0)


def dormer(body, cut, b, x, y_face, top, pitch, w=2.2, h=2.0, window=(1.0, 1.1), lift=0.0):
    """A gabled dormer on the front slope (y < 0) of a roof whose upper
    surface is `top(y)`: a plastered, timber-framed front at y_face rising
    from the roof, cheeks running back until the roof buries them, a small
    tiled gable roof, a casement window. `body`/`cut` are a wall solid and
    its cutter (for the window's recess); trims go in `b`."""
    tan = math.tan(math.radians(pitch))
    z0 = top(y_face) - 0.25
    zt = z0 + h + lift
    back = y_face + (zt + 0.6 - top(y_face)) / tan
    body.box((x - w / 2, y_face, z0 - 0.4), (x + w / 2, back, zt), PLASTER, bevel=0)
    f = Facade((x, y_face, 0), X, -Y)
    ww, wh = window
    town_window(f, b, cut, 0.0, ww, wh, z0 + 0.45, 0.5, shutters=False, through=False, material=PLASTER)
    f.prism(b, rect(-w / 2 - 0.07, z0 - 0.06, w / 2 + 0.07, z0 + 0.2), -0.04, 0.06, BEAM, bevel=0.01)
    f.prism(b, rect(-w / 2 - 0.07, zt - 0.22, w / 2 + 0.07, zt - 0.01), -0.04, 0.06, BEAM, bevel=0.01)
    for s in (-1, 1):
        f.prism(b, rect(s * (w / 2 - 0.05) - 0.11, z0 + 0.2, s * (w / 2 - 0.05) + 0.11, zt - 0.22), -0.035, 0.05, BEAM,
                bevel=0.008)
    # The dormer's roof: a slab with its ridge running back into the main
    # roof, overhanging the front and cheeks, with a bargeboard on its face.
    dp, over = 50.0, 0.3
    rise = (w / 2 + over) * math.tan(math.radians(dp))
    thick = 0.22
    ridge = zt + (w / 2) * math.tan(math.radians(dp))
    section = [(-w / 2 - over, zt - over * math.tan(math.radians(dp))), (0, ridge), (w / 2 + over, zt - over * math.tan(math.radians(dp)))]
    lo = [(u, z) for u, z in section]
    hi = [(u, z + thick / math.cos(math.radians(dp))) for u, z in section]
    outline = lo + hi[::-1]
    roof_back = y_face + (ridge + 0.5 - top(y_face)) / tan
    b.solid([Vector((x + u, y_face - 0.35, z)) for u, z in outline], Y * (roof_back - y_face + 0.35), SLATE, bevel=0)
    gable = [(-w / 2, zt), (w / 2, zt), (0, ridge)]
    f.prism(body, gable, -0.1, 0.0, PLASTER, bevel=0)
    f.prism(b, [(u, z - 0.05) for u, z in lo] + [(u, z + 0.05) for u, z in hi[::-1]], 0.36, 0.42, BEAM, bevel=0.008)
    return ridge + thick


def chimney(b, x, y, z0, top, w=1.0, d=0.8, material=WALL):
    """A stack from inside the roof to `top`, with a dressed cap and pots."""
    b.box((x - w / 2, y - d / 2, z0), (x + w / 2, y + d / 2, top), material, bevel=0.015)
    b.box((x - w / 2 - 0.1, y - d / 2 - 0.1, top), (x + w / 2 + 0.1, y + d / 2 + 0.1, top + 0.14), DRESSED, bevel=0.012)
    b.box((x - w / 2 - 0.04, y - d / 2 - 0.04, top + 0.14), (x + w / 2 + 0.04, y + d / 2 + 0.04, top + 0.22), DRESSED, bevel=0.01)
    for dx in ((-0.22, 0.22) if w > 0.8 else (0.0,)):
        octagon(b, (x + dx, y), 0.13, top + 0.22, top + 0.62, DRESSED, bevel=0.01)
        octagon(b, (x + dx, y), 0.16, top + 0.62, top + 0.7, DRESSED, bevel=0.008)


def hanging_sign(f, b, u, z, out=1.5, emblem=GILT):
    """An iron bracket from the wall with a plank sign hung under it and a
    gilt emblem on each face: decoration, above heads, never collision."""
    f.profile(b, [(-0.05, z), (out, z), (out, z + 0.07), (-0.05, z + 0.07)], u - 0.03, u + 0.03, IRON, bevel=0.006)
    f.profile(b, [(-0.05, z - 0.55), (0.05, z - 0.55), (out * 0.6, z), (out * 0.6 - 0.09, z), (-0.05, z - 0.42)],
              u - 0.025, u + 0.025, IRON, bevel=0.005)
    for t in (out * 0.3, out * 0.9):
        f.profile(b, [(t - 0.015, z - 0.22), (t + 0.015, z - 0.22), (t + 0.015, z + 0.01), (t - 0.015, z + 0.01)],
                  u - 0.012, u + 0.012, IRON, bevel=0)
    f.profile(b, [(out * 0.22, z - 1.05), (out * 0.98, z - 1.05), (out * 0.98, z - 0.22), (out * 0.22, z - 0.22)],
              u - 0.04, u + 0.04, DOOR, bevel=0.012)
    f.profile(b, [(out * 0.38, z - 0.88), (out * 0.82, z - 0.88), (out * 0.82, z - 0.4), (out * 0.38, z - 0.4)],
              u - 0.06, u + 0.06, emblem, bevel=0.01)


# ------------------------------------------------------------- furnishings

def table(b, cx, cy, lx, ly, h=0.8, things=0, seed=1):
    """A trestle table, its top of planks; `things` tankards and plates on it."""
    b.box((cx - lx / 2, cy - ly / 2, h - 0.07), (cx + lx / 2, cy + ly / 2, h), FLOOR, bevel=0.015)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = cx + sx * (lx / 2 - 0.14), cy + sy * (ly / 2 - 0.12)
            b.box((x - 0.05, y - 0.05, -0.02), (x + 0.05, y + 0.05, h - 0.069), BEAM, bevel=0.008)
    along_x = lx >= ly
    if along_x:
        b.box((cx - lx / 2 + 0.2, cy - 0.04, 0.2), (cx + lx / 2 - 0.2, cy + 0.04, 0.28), BEAM, bevel=0.006)
    else:
        b.box((cx - 0.04, cy - ly / 2 + 0.2, 0.2), (cx + 0.04, cy + ly / 2 - 0.2, 0.28), BEAM, bevel=0.006)
    rng = random.Random(seed)
    placed = []
    for k in range(things):
        for _ in range(20):
            x = cx + rng.uniform(-lx / 2 + 0.2, lx / 2 - 0.2)
            y = cy + rng.uniform(-ly / 2 + 0.15, ly / 2 - 0.15)
            if all((x - px) ** 2 + (y - py) ** 2 > 0.33 ** 2 for px, py in placed):
                break
        else:
            continue
        placed.append((x, y))
        if rng.random() < 0.6:
            octagon(b, (x, y), 0.06, h, h + 0.17, rng.choice((COPPER, IRON, DOOR)), bevel=0.005)
        else:
            octagon(b, (x, y), 0.14, h, h + 0.02, DRESSED, bevel=0.004)


def bench(b, cx, cy, lx, ly, h=0.46):
    b.box((cx - lx / 2, cy - ly / 2, h - 0.06), (cx + lx / 2, cy + ly / 2, h), FLOOR, bevel=0.012)
    along_x = lx >= ly
    for s in (-1, 1):
        if along_x:
            x = cx + s * (lx / 2 - 0.2)
            b.box((x - 0.04, cy - ly / 2 + 0.03, -0.02), (x + 0.04, cy + ly / 2 - 0.03, h - 0.059), BEAM, bevel=0.006)
        else:
            y = cy + s * (ly / 2 - 0.2)
            b.box((cx - lx / 2 + 0.03, y - 0.04, -0.02), (cx + lx / 2 - 0.03, y + 0.04, h - 0.059), BEAM, bevel=0.006)


def dining_set(b, plan, cx, cy, lx, ly, seed=1):
    """A table with a bench down each long side, blocked as one."""
    table(b, cx, cy, lx, ly, things=5, seed=seed)
    if lx >= ly:
        for s in (-1, 1):
            bench(b, cx, cy + s * (ly / 2 + 0.32), lx - 0.2, 0.32)
        plan["blocks"].append((cx - lx / 2, cy - ly / 2 - 0.5, cx + lx / 2, cy + ly / 2 + 0.5))
    else:
        for s in (-1, 1):
            bench(b, cx + s * (lx / 2 + 0.32), cy, 0.32, ly - 0.2)
        plan["blocks"].append((cx - lx / 2 - 0.5, cy - ly / 2, cx + lx / 2 + 0.5, cy + ly / 2))


def barrel(b, cx, cy, z0=0.0, r=0.33, h=0.86):
    """An upright barrel: twelve staves' worth of oak, two iron hoops."""
    n = 12
    pts = lambda radius, z: [Vector((cx + radius * math.cos(2 * math.pi * (k + 0.5) / n),
                                     cy + radius * math.sin(2 * math.pi * (k + 0.5) / n), z)) for k in range(n)]
    b.solid(pts(r * 0.9, z0), Vector((0, 0, h * 0.18)), DOOR, bevel=0)
    b.solid(pts(r, z0 + h * 0.18), Vector((0, 0, h * 0.64)), DOOR, bevel=0)
    b.solid(pts(r * 0.9, z0 + h * 0.82), Vector((0, 0, h * 0.18)), DOOR, bevel=0)
    for z in (z0 + h * 0.22, z0 + h * 0.7):
        b.solid(pts(r + 0.012, z), Vector((0, 0, 0.05)), IRON, bevel=0)
    b.solid(pts(r * 0.82, z0 + h - 0.004), Vector((0, 0, 0.012)), BEAM, bevel=0)


def crate(b, cx, cy, s=0.7, z0=0.0, turn=0.0):
    """A plank crate with oak battens round its edges."""
    c, sn = math.cos(turn), math.sin(turn)
    corners = [Vector((cx + c * x - sn * y, cy + sn * x + c * y, z0)) for x, y in
               ((-s / 2, -s / 2), (s / 2, -s / 2), (s / 2, s / 2), (-s / 2, s / 2))]
    b.solid(corners, Vector((0, 0, s)), DOOR, bevel=0.012)
    for z in (z0 + 0.02, z0 + s - 0.1):
        grown = [Vector((cx + (p.x - cx) * 1.03, cy + (p.y - cy) * 1.03, z)) for p in corners]
        b.solid(grown, Vector((0, 0, 0.08)), BEAM, bevel=0.008)


def shelves(fr, b, a0, a1, height, depth=0.45, levels=4, seed=3, stock=("bottle", "jar", "box")):
    """Shelving against a wall (`fr`: the wall's room-side frame) from a0 to
    a1, with stock on each board."""
    rng = random.Random(seed)
    uprights = (a0, a1 - 0.06) + tuple(a0 + (a1 - a0) * k / 3 for k in (1, 2))
    for a in uprights:
        fr.box(b, a, a + 0.06, -0.02, height, 0.0, depth, BEAM, bevel=0.006)
    def clear(a, width):
        """The first place from a where an item `width` wide misses every upright."""
        for u in sorted(uprights):
            if a < u + 0.08 and a + width > u - 0.02:
                a = u + 0.1
        return a
    fr.box(b, a0, a1, -0.02, height, -0.02, 0.012, FLOOR, bevel=0)
    for k in range(levels):
        z = 0.25 + k * (height - 0.35) / (levels - 1)
        fr.box(b, a0 + 0.03, a1 - 0.03, z - 0.04, z, 0.012, depth - 0.01, FLOOR, bevel=0.005)
        if k == levels - 1 and height > 2.6:
            continue
        a = a0 + 0.15
        while a < a1 - 0.2:
            kind = rng.choice(stock)
            a = clear(a, {"bottle": 0.1, "jar": 0.17, "box": 0.3}.get(kind, 0.35))
            if a > a1 - 0.45:
                break
            d = rng.uniform(0.12, depth - 0.15)
            p = fr.at(a, z, d)
            if kind == "bottle":
                octagon(b, (p.x, p.y), 0.045, z, z + 0.2, GLASS, bevel=0)
                octagon(b, (p.x, p.y), 0.018, z + 0.2, z + 0.29, GLASS, bevel=0)
                a += 0.13
            elif kind == "jar":
                octagon(b, (p.x, p.y), 0.08, z, z + 0.18, rng.choice((COPPER, DRESSED, IRON)), bevel=0.005)
                a += 0.22
            elif kind == "box":
                s = rng.uniform(0.18, 0.3)
                fr.box(b, a, a + s, z, z + s * 0.8, 0.05, 0.05 + s, rng.choice((DOOR, CLOTH)), bevel=0.008)
                a += s + 0.06
            else:
                fr.box(b, a, a + 0.35, z, z + 0.25, 0.08, depth - 0.06, CLOTH, bevel=0.02)
                a += 0.42
            a += rng.uniform(0.0, 0.08)


def counter(fr, b, a0, a1, d0, d1, h=1.05):
    """A serving counter in a room frame: plank front, oak top overhanging."""
    fr.box(b, a0 + 0.06, a1 - 0.06, -0.02, h - 0.06, d0 + 0.06, d1 - 0.06, DOOR, bevel=0.01)
    fr.box(b, a0, a1, h - 0.06, h, d0, d1, FLOOR, bevel=0.012)
    fr.box(b, a0 + 0.04, a1 - 0.04, -0.02, 0.14, d0 + 0.04, d1 - 0.04, BEAM, bevel=0.008)


def hearth(fr, b, a, G, width=3.0, depth=0.95):
    """A stone hearth against a wall, centred at `a`: cheeks, a dressed
    mantel, the breast up to the ceiling, a hearthstone and a log fire."""
    hw = width / 2
    for s in (-1, 1):
        lo, hi = sorted((a + s * 0.75, a + s * hw))
        fr.box(b, lo, hi, -0.02, 1.35, -0.02, depth, WALL, bevel=0.02)
    fr.box(b, a - hw - 0.12, a + hw + 0.12, 1.35, 1.62, -0.02, depth + 0.14, DRESSED, bevel=0.015)
    fr.box(b, a - hw + 0.2, a + hw - 0.2, 1.62, G + 0.02, -0.02, depth - 0.25, WALL, bevel=0.015)
    fr.box(b, a - hw - 0.3, a + hw + 0.3, -0.05, FLOOR_Z + 0.06, -0.035, depth + 0.55, DRESSED, bevel=0.012)
    fr.box(b, a - 0.73, a + 0.73, 1.0, 1.36, -0.02, 0.35, WALL, bevel=0.01)
    # The fire: glowing embers, logs across them, tongues of flame.
    fr.box(b, a - 0.5, a + 0.5, FLOOR_Z + 0.06, FLOOR_Z + 0.2, 0.15, 0.7, FIRE, bevel=0.02)
    for k, (d, lift) in enumerate(((0.3, 0.2), (0.55, 0.24), (0.42, 0.33))):
        p, q = fr.at(a - 0.55, FLOOR_Z + lift, d), fr.at(a + 0.55, FLOOR_Z + lift + (0.04 if k == 2 else 0), d)
        rod(b, p, q, 0.06, BEAM)
    for k, (da, d, h) in enumerate(((-0.25, 0.4, 0.55), (0.05, 0.48, 0.75), (0.3, 0.38, 0.5))):
        base = fr.at(a + da, FLOOR_Z + 0.2, d)
        pyramid(b, base, 0.09, 0.09, h, FIRE)
    # Iron fire-dogs and a pot crane.
    for s in (-1, 1):
        fr.box(b, a + s * 0.62 - 0.03, a + s * 0.62 + 0.03, FLOOR_Z, 0.45, 0.6, 0.66, IRON, bevel=0.005)


def stair(fr, b, a0, a1, d0, d1, top, rise=0.24):
    """A decorative oak stair up a wall from a0 to a1 (rising toward a1),
    d0..d1 out from the wall, one solid (no stacked boxes to flicker)."""
    n = max(2, round(top / rise))
    run = (a1 - a0) / n
    profile = [(a0, -0.02)]
    for k in range(n):
        z = (k + 1) * top / n
        profile += [(a0 + k * run, z), (a0 + (k + 1) * run, z)]
    profile += [(a1, -0.02)]
    pts = [fr.at(a, z, d0) for a, z in profile]
    b.solid(pts, fr.at(0, 0, d1) - fr.at(0, 0, d0), FLOOR, bevel=0)
    # A handrail on newel posts along the open side.
    for k in range(0, n + 1, 4):
        a = a0 + k * run
        z = k * top / n
        fr.box(b, a - 0.05, a + 0.05, -0.02, z + 0.95, d1 - 0.1, d1 + 0.025, BEAM, bevel=0.008)
    p, q = fr.at(a0, 0.95, d1 - 0.05), fr.at(a1, top + 0.95, d1 - 0.05)
    rod(b, p, q, 0.04, BEAM)


def rug(b, cx, cy, lx, ly):
    b.box((cx - lx / 2, cy - ly / 2, FLOOR_Z - 0.01), (cx + lx / 2, cy + ly / 2, FLOOR_Z + 0.012), CLOTH, bevel=0.005)


def wall_banner(fr, b, a, z_top, width=1.1, length=2.4, d=0.02):
    """A cloth banner on an iron rod, its foot cut to a point."""
    fr.box(b, a - width / 2 - 0.12, a + width / 2 + 0.12, z_top, z_top + 0.05, d, d + 0.06, IRON, bevel=0.005)
    outline = [(a - width / 2, z_top), (a + width / 2, z_top), (a + width / 2, z_top - length),
               (a, z_top - length - 0.35), (a - width / 2, z_top - length)]
    b.solid([fr.at(u, z, d + 0.06) for u, z in outline], fr.inward * 0.02, CLOTH, bevel=0)


def plan_walls(W, D, T, top, doors=()):
    """Camera solids for a box of hollow walls to `top`: each wall a box, the
    front split round its doorways ((u, w, apex) on the front)."""
    solids = [(-W, D - T, 0, W, D, top), (-W, -D, 0, -W + T, D, top), (W - T, -D, 0, W, D, top)]
    edges = [-W]
    for u, w, apex_z in sorted(doors):
        solids.append((edges[-1], -D, 0, u - w / 2, -D + T, top))
        solids.append((u - w / 2, -D, apex_z, u + w / 2, -D + T, top))
        edges.append(u + w / 2)
    solids.append((edges[-1], -D, 0, W, -D + T, top))
    return solids


def front_door_area(u, w, D, T):
    """A front doorway's walkable rectangle: through the wall, DOOR_IN into
    the room and DOOR_OUT past the lot's front line."""
    return (u - w / 2, -D - LOT_RECESS - DOOR_OUT, u + w / 2, -D + T + DOOR_IN)


# ------------------------------------------------------- The Gilded Tankard

TV_W, TV_D, TV_T = 9.0, 7.0, 0.65
TV_G, TV_E, TV_JETTY = 5.4, 8.6, 0.45
TV_PITCH = 45.0
TV_DOOR = (0.0, 3.2, 3.0)  # u, width, spring


def gilded_tankard():
    """The market square's tavern: a fieldstone ground floor with a broad
    open arch, a jettied timber-framed upper storey, a steep clay-tile roof,
    two chimneys and a gilt tankard sign. Inside: one 16 × 12 m room under a
    5.4 m beamed ceiling, the bar facing the door, a hearth on the east wall,
    tables either side of a clear lane, barrels and a stair."""
    W, D, T, G, E, J = TV_W, TV_D, TV_T, TV_G, TV_E, TV_JETTY
    b = Builder()
    walls, cut = Builder(200000), Builder(500000)
    upper, cut_up = Builder(300000), Builder(600000)
    gab, cut_gab = Builder(100000), Builder(700000)
    faces, rooms = walls_of(W, D, T)
    up_faces, _ = walls_of(W + J, D + J, T)
    plan = {"interior": [(-W + T, -D + T, W - T, D - T)], "doors": [], "blocks": [], "solids": [], "anchors": []}

    shell(walls, W, D, T, G + 0.03)
    plinth(b, W, D, z1=0.4)
    for sx in (-1, 1):
        for sy in (-1, 1):
            quoins(b, (sx * W, sy * D), (0, sy), (sx, 0), SKIRT + 0.1, G - 0.02)
    u, w, spring = TV_DOOR
    apex_z = open_door(faces["front"], b, cut, u, w, spring, T)
    plan["doors"].append(front_door_area(u, w, D, T))
    # Front windows clear of the door leaves folded back inside (to 3.6 m
    # either side); the back's over the barrels and beside the shelves; the
    # west's clear of the stair, the east's either side of the hearth.
    for uw in (-4.6, 4.6):
        town_window(faces["front"], b, cut, uw, 1.1, 1.7, 1.0, T)
    for uw in (-7.3, 7.3):
        town_window(faces["front"], b, cut, uw, 1.0, 1.7, 1.0, T, shutters=False)
    for uw in (-5.4, 5.4):
        town_window(faces["back"], b, cut, uw, 1.0, 1.5, 1.8, T, shutters=False)
    for uw in (-2.0, -4.6):
        town_window(faces["left"], b, cut, uw, 1.0, 1.6, 1.1, T)
    for uw in (-4.6, 4.6):
        town_window(faces["right"], b, cut, uw, 1.0, 1.5, 1.2, T)
    for uw in (-2.6, 2.6):
        glow_lantern(faces["front"], b, uw, 2.6)

    # The jettied upper storey: one plastered block on the walls, its
    # underside the room's ceiling, joist ends showing under the jetty.
    upper.box((-W - J, -D - J, G), (W + J, D + J, E), PLASTER, bevel=0)
    for f, half in (("front", W + J), ("back", W + J), ("left", D + J), ("right", D + J)):
        windows = [(-half * 0.55, 1.0), (0.0, 1.0), (half * 0.55, 1.0)] if f in ("front", "back") else [(0.0, 0.9)]
        for uw, ww in windows:
            town_window(up_faces[f], b, cut_up, uw, ww, 1.3, G + 1.1, T, shutters=f == "front", through=False,
                        material=PLASTER)
        framing(up_faces[f], b, -half, half, G, E, openings=windows, shuttered=f == "front",
                lift=0.0 if f in ("front", "back") else 0.012)
    for x in linspace(-W - J + 0.3, W + J - 0.3, 16):
        for s in (-1, 1):
            y0, y1 = sorted((s * (D - 0.1), s * (D + J + 0.05)))
            b.box((x - 0.1, y0, G - 0.22), (x + 0.1, y1, G + 0.02), BEAM, bevel=0.01)
    # Ceiling beams across the room, their ends in the walls.
    for x in linspace(-W + T + 1.2, W - T - 1.2, 7):
        b.box((x - 0.16, -D + T - 0.08, G - 0.36), (x + 0.16, D - T + 0.08, G + 0.02), BEAM, bevel=0.015)
    b.box((-W + T - 0.06, -0.2, G - 0.52), (W - T + 0.06, 0.2, G - 0.33), BEAM, bevel=0.015)

    under, top = gable_roof(b, W + J, D + J, E, TV_PITCH, 0.32, 0.55, 0.4, 0.25, 0.04)
    gable_ends(gab, W + J, D + J, E, under, T=0.5, material=PLASTER)
    # Gable framing: a collar, a king post over a window, raking struts.
    for sx in (-1, 1):
        g = up_faces["right" if sx > 0 else "left"]
        g.prism(b, rect(-0.11, E + 2.05, 0.11, under(0) - 0.5), -0.035, 0.05, BEAM, bevel=0.01)
        collar = E + 3.6
        half = (D + J) - (collar - E) / math.tan(math.radians(TV_PITCH)) - 0.3
        g.prism(b, rect(-half, collar, half, collar + 0.22), -0.03, 0.048, BEAM, bevel=0.01)
        for s in (-1, 1):
            y0, y1 = s * (D + J - 0.35), s * 1.4
            g.prism(b, [(y0, E + 0.02), (y0 - s * 0.28, E + 0.02), (y1 - s * 0.24, collar), (y1, collar)],
                    -0.03, 0.045, BEAM, bevel=0.008)
        town_window(g, b, cut_gab, 0.0, 0.8, 1.0, E + 0.7, 0.5, shutters=False, through=False, material=PLASTER)
    chimney(b, W - 1.3, 1.2, G + 0.5, top(0) + 1.6, material=WALL)
    chimney(b, -W + 2.0, 1.0, G + 0.5, top(0) + 1.3, w=0.8, d=0.7, material=WALL)
    dorm, cut_dorm = Builder(800000), Builder(900000)
    for xd in (-4.6, 4.6):
        dormer(dorm, cut_dorm, b, xd, -D - J + 2.4, top, TV_PITCH)
    hanging_sign(faces["front"], b, 3.25, 4.9, out=1.7)

    # Inside. The bar across the back, facing the door; shelves of bottles
    # and a rack of barrels behind it; the hearth on the east wall; tables
    # either side of a clear lane from the door; a stair up the west wall.
    floor = Builder(400000)
    floor.box((-W + T - 0.02, -D + T - 0.02, -0.12), (W - T + 0.02, D - T + 0.02, FLOOR_Z), FLOOR, bevel=0)
    back, east, west = rooms["back"], rooms["right"], rooms["left"]
    counter(back, b, -3.2, 3.2, 2.3, 3.0)
    counter(back, b, 2.5, 3.2, 0.0, 2.3)
    plan["blocks"].append(back.rect(-3.2, 3.2, 2.25, 3.05))
    plan["blocks"].append(back.rect(2.45, 3.25, 0.0, 2.3))
    shelves(back, b, -3.0, 2.2, 3.2, depth=0.42, seed=5, stock=("bottle", "bottle", "jar", "box"))
    plan["blocks"].append(back.rect(-3.0, 2.2, 0.0, 0.45))
    # Under the bar, its shelf for tankards.
    for k, x in enumerate(linspace(-2.6, 2.6, 6)):
        p = back.at(x, 1.07, 2.65)
        octagon(b, (p.x, p.y), 0.06, 1.05, 1.22, COPPER if k % 2 else IRON, bevel=0.005)
    # Barrels on a cradle in the back-west corner, two high.
    for k, a in enumerate((4.0, 4.75, 5.5, 6.25, 7.0)):
        p = back.at(a, 0, 0.45)
        barrel(b, p.x, p.y, 0.0)
        if k % 2 == 0:
            barrel(b, p.x, p.y, 0.88, r=0.3, h=0.8)
    plan["blocks"].append(back.rect(3.6, 7.65, 0.0, 0.85))
    hearth(east, b, 0.0, G)
    plan["blocks"].append(east.rect(-1.9, 1.9, 0.0, 1.5))
    rug(b, W - T - 2.6, 0.0, 1.6, 2.6)
    # Settles by the fire.
    for s in (-1, 1):
        p = east.at(s * 2.4, 0, 1.6)
        bench(b, p.x, p.y, 1.6, 0.4)
        plan["blocks"].append((p.x - 0.8, p.y - 0.25, p.x + 0.8, p.y + 0.25))
    # Tables: two each side of the lane (x ±2 clear), front and middle.
    for k, (cx, cy) in enumerate(((-5.4, -3.4), (-5.4, 0.6), (4.6, -3.6))):
        dining_set(b, plan, cx, cy, 2.6, 0.9, seed=k + 2)
    dining_set(b, plan, 3.6, 0.3, 0.9, 2.2, seed=9)
    # The stair climbs the west wall toward the back (y -5.6 to -0.6) into
    # a stairwell cut up into the storey above.
    stair(west, b, 5.6, 0.6, 0.0, 1.1, G)
    plan["blocks"].append(west.rect(0.4, 5.8, 0.0, 1.15))
    cut_up.box((-W + T - 0.05, -3.3, G - 0.1), (-W + T + 1.2, -0.3, G + 1.4), PLASTER, bevel=0)
    lights = [(-2.0, -2.0), (2.0, -2.0), (0.0, 1.2)]
    for x, y in lights:
        # Iron candle wheels hung from the beams.
        b.box((x - 0.02, y - 0.02, G - 1.2), (x + 0.02, y + 0.02, G - 0.35), IRON, bevel=0)
        for k in range(6):
            a = 2 * math.pi * k / 6
            px, py = x + 0.45 * math.cos(a), y + 0.45 * math.sin(a)
            rod(b, Vector((x, y, G - 1.2)), Vector((px, py, G - 1.25)), 0.015, IRON)
            octagon(b, (px, py), 0.03, G - 1.27, G - 1.17, DRESSED, bevel=0)
            octagon(b, (px, py), 0.015, G - 1.17, G - 1.11, FIRE, bevel=0)
    # Barrels and a bench outside, between the windows and clear of the street.
    for x in (-7.75, -7.05):
        barrel(b, x, -D - 0.42, 0.0, r=0.3, h=0.8)
    bench(b, 5.0, -D - 0.35, 1.5, 0.36)

    plan["solids"] = plan_walls(W, D, T, G, doors=[(u, w, apex_z)]) + [
        (-W - J - 0.6, -D - J - 0.6, G, W + J + 0.45, D + J + 0.6, top(0) + 0.3),
    ]
    plan["anchors"] = [
        {"kind": "bar", "at": tuple(back.at(0.0, 0, 1.3))[:2], "dir": (0, -1), "note": "the barkeep, behind the bar"},
        {"kind": "vendor", "at": tuple(back.at(0.0, 0, 4.0))[:2], "dir": (0, 1), "note": "a customer's place at the bar"},
        {"kind": "hearth", "at": tuple(east.at(0.0, 0, 2.7))[:2], "dir": (1, 0), "note": "by the fire"},
        {"kind": "gather", "at": (0.0, -2.0), "dir": (0, 1), "note": "the lane inside the door"},
        {"kind": "gather", "at": (-5.4, -1.4), "dir": (0, 1), "note": "between the west tables"},
    ]
    return b, [(walls, cut), (upper, cut_up), (gab, cut_gab), (dorm, cut_dorm), (floor, None)], D, plan


def open_square_door(f, b, cut, u0, w, h, T, leaves=True):
    """An open square-headed doorway framed in oak: posts, a heavy lintel on
    carved brackets, a stone threshold, leaves folded back inside. Returns
    the opening's top."""
    f.prism(cut, rect(u0 - w / 2 - 0.25, -0.08, u0 + w / 2 + 0.25, h + 0.4), -T - 0.1, 0.4, WALL, bevel=0)
    for side in (-1, 1):
        lo, hi = sorted((u0 + side * w / 2, u0 + side * (w / 2 + 0.27)))
        f.prism(b, rect(lo, -0.05, hi, h + 0.02), -T - 0.02, 0.05, BEAM, bevel=0.015)
        bl, bh = sorted((u0 + side * w / 2, u0 + side * (w / 2 - 0.45)))
        outline = [(u0 + side * w / 2, h - 0.5), (u0 + side * w / 2, h + 0.02), (u0 + side * (w / 2 - 0.45), h + 0.02)]
        f.prism(b, outline, -0.25, 0.03, BEAM, bevel=0.008)
    f.prism(b, rect(u0 - w / 2 - 0.45, h, u0 + w / 2 + 0.45, h + 0.42), -T - 0.03, 0.08, BEAM, bevel=0.018)
    f.prism(b, rect(u0 - w / 2 + 0.02, -0.12, u0 + w / 2 - 0.02, FLOOR_Z + 0.02), -T - 0.02, 0.45, DRESSED, bevel=0.012)
    if leaves:
        for side in (-1, 1):
            near, far = w / 2 + 0.35, w / 2 + 0.35 + w / 2 - 0.06
            lo, hi = sorted((u0 + side * near, u0 + side * far))
            f.prism(b, rect(lo, 0.08, hi, h - 0.05), -T - 0.1, -T - 0.035, DOOR, bevel=0.01)
            for strap in (0.5, 1.5, h - 0.45):
                a, c = sorted((u0 + side * (near + 0.04), u0 + side * (far - 0.12)))
                f.prism(b, rect(a, strap - 0.05, c, strap + 0.05), -T - 0.115, -T - 0.095, IRON, bevel=0.005)
    return h + 0.42


def awning(f, b, u0, u1, z, out=1.6, drop=0.55):
    """A canvas awning on iron brackets: a sloping sheet from the wall with
    a scalloped valance, its posts' feet on the wall (nothing on the street)."""
    pts = [(-0.02, z), (out, z - drop), (out, z - drop + 0.05), (-0.02, z + 0.05)]
    f.profile(b, pts, u0, u1, CLOTH, bevel=0)
    n = max(2, round((u1 - u0) / 0.5))
    for k in range(n):
        a, c = u0 + (u1 - u0) * k / n, u0 + (u1 - u0) * (k + 1) / n
        f.prism(b, [(a, z - drop), (c, z - drop), ((a + c) / 2, z - drop - 0.28)], out - 0.02, out + 0.01, CLOTH, bevel=0)
    for u in (u0 + 0.1, (u0 + u1) / 2, u1 - 0.1):
        f.profile(b, [(-0.05, z - 0.7), (0.04, z - 0.7), (out - 0.12, z - drop - 0.02), (out - 0.12, z - drop + 0.03)],
                  u - 0.02, u + 0.02, IRON, bevel=0)
        f.profile(b, [(-0.05, z - 0.03), (out - 0.07, z - drop - 0.03), (out - 0.07, z - drop + 0.01), (-0.05, z + 0.01)],
                  u - 0.013, u + 0.013, IRON, bevel=0)


def town_house(W, D, G, *, T=0.6, E=None, J=0.0, pitch=45.0, thick=0.3, over=0.5, verge=0.35, course=0.25,
               lip=0.04, rounded=False, door=None, windows=None, upper_windows=None, chimneys=(), dormers=(),
               framed=True, quoined=True, plinth_top=0.4, gable_material=PLASTER, interior=None, extras=None,
               shuttered_upper=False, stud=1.5):
    """A town building: hollow walls of the role `wall` to G, an upper storey
    to E (a plastered, timber-framed block, jettied out J) or none, a pitched
    roof with dormers and chimneys, and a front door:
    `("open-arch", u, w, spring)`, `("open-square", u, w, h)` or
    `("closed", u)`. Enterable (an open door): a planked floor, a beamed
    ceiling at G and `interior(b, plan, rooms, cut_up)` to furnish it, and
    a collision plan; sealed: plan None. `windows`/`upper_windows`: face ->
    [(u, w, h, z, shutters)] / [(u, w)]. `extras(b, faces, up_faces, top)`
    adds signs, awnings and lamps."""
    E = E if E is not None else G
    b = Builder()
    walls, cut = Builder(200000), Builder(500000)
    upper, cut_up = Builder(300000), Builder(600000)
    gab, cut_gab = Builder(100000), Builder(700000)
    dorm, cut_dorm = Builder(800000), Builder(900000)
    faces, rooms = walls_of(W, D, T)
    up_faces, _ = walls_of(W + J, D + J, T)
    enterable = door is not None and door[0].startswith("open")
    plan = {"interior": [(-W + T, -D + T, W - T, D - T)], "doors": [], "blocks": [], "solids": [], "anchors": []}

    # The walls stop 3 cm into the jettied storey above (clear of its
    # joists' tops); flush storeys and gables sit right on them, or their
    # faces would overlap in a band.
    shell(walls, W, D, T, G + (0.03 if J > 0 else 0.0))
    plinth(b, W, D, z1=plinth_top)
    if quoined:
        for sx in (-1, 1):
            for sy in (-1, 1):
                quoins(b, (sx * W, sy * D), (0, sy), (sx, 0), SKIRT + 0.1, G - 0.02)
    apex_z = None
    if door:
        if door[0] == "open-arch":
            _, u, w, spring = door
            apex_z = open_door(faces["front"], b, cut, u, w, spring, T)
        elif door[0] == "open-square":
            _, u, w, h = door
            apex_z = open_square_door(faces["front"], b, cut, u, w, h, T)
        else:
            # ("closed", u) or ("closed", u, w, h): a wider or taller door.
            closed_door(faces["front"], b, cut, door[1], *door[2:4], T=T)
        if enterable:
            plan["doors"].append(front_door_area(door[1], door[2], D, T))
    for face, items in (windows or {}).items():
        for u, w, h, z, sh in items:
            town_window(faces[face], b, cut, u, w, h, z, T, shutters=sh, through=enterable)
    if E > G:
        upper.box((-W - J, -D - J, G), (W + J, D + J, E), PLASTER, bevel=0)
        for face, half in (("front", W + J), ("back", W + J), ("left", D + J), ("right", D + J)):
            items = (upper_windows or {}).get(face, [])
            for u, w in items:
                town_window(up_faces[face], b, cut_up, u, w, 1.3, G + 1.0, T, shutters=shuttered_upper and face == "front",
                            through=False, material=PLASTER)
            if framed:
                framing(up_faces[face], b, -half, half, G, E, openings=items, spacing=stud,
                        shuttered=shuttered_upper and face == "front", lift=0.0 if face in ("front", "back") else 0.012)
        if J > 0:
            for x in linspace(-W - J + 0.3, W + J - 0.3, max(4, round(2 * W / 1.15))):
                for s in (-1, 1):
                    y0, y1 = sorted((s * (D - 0.1), s * (D + J + 0.05)))
                    b.box((x - 0.1, y0, G - 0.22), (x + 0.1, y1, G + 0.02), BEAM, bevel=0.01)
    elif enterable:
        # One tall storey: a planked ceiling on the walls at G.
        upper.box((-W + T - 0.02, -D + T - 0.02, G), (W - T + 0.02, D - T + 0.02, G + 0.2), FLOOR, bevel=0)
    top_wall = max(E, G)
    under, top = gable_roof(b, W + J, D + J, top_wall + (0.0 if E > G else 0.03), pitch, thick, over, verge, course, lip,
                            rounded=rounded)
    gable_ends(gab, W + J, D + J, top_wall, under, T=0.5, material=gable_material if E > G else WALL)
    for sx in (-1, 1):
        g = up_faces["right" if sx > 0 else "left"]
        if gable_material == PLASTER and framed:
            g.prism(b, rect(-0.11, top_wall + 1.9, 0.11, under(0) - 0.45), -0.035, 0.05, BEAM, bevel=0.01)
        rise = under(0) - top_wall
        if rise > 2.6:
            town_window(g, b, cut_gab, 0.0, 0.7, 0.9, top_wall + 0.7, 0.5, shutters=False, through=False,
                        material=gable_material if E > G else WALL)
    for x, y, scale in chimneys:
        chimney(b, x, y, G + 0.5, top(0) + 1.2 * scale, w=0.9 * scale, d=0.75 * scale, material=WALL)
    for xd in dormers:
        dormer(dorm, cut_dorm, b, xd, -D - J + 2.0, top, pitch)
    if enterable:
        for x in linspace(-W + T + 1.1, W - T - 1.1, max(2, round((2 * W - 2 * T) / 2.3))):
            b.box((x - 0.15, -D + T - 0.08, G - 0.32), (x + 0.15, D - T + 0.08, G + 0.02), BEAM, bevel=0.015)
    if extras:
        extras(b, faces, up_faces, top)
    solids = [(walls, cut), (upper, cut_up), (gab, cut_gab), (dorm, cut_dorm)]
    roof_box = (-W - J - over - 0.1, -D - J - over - 0.1, G, W + J + verge + 0.1, D + J + over + 0.1, top(0) + 0.3)
    if not enterable:
        # Sealed: the camera meets its walls from the ground and its roof
        # (with the jetty and eaves) from the top of the ground storey; the
        # awnings, signs and lamps are no collision.
        return b, solids, D, {"interior": [], "doors": [], "blocks": [], "anchors": [],
                              "solids": [(-W, -D, 0, W, D, G), roof_box]}
    floor = Builder(400000)
    floor.box((-W + T - 0.02, -D + T - 0.02, -0.12), (W - T + 0.02, D - T + 0.02, FLOOR_Z), FLOOR, bevel=0)
    solids.append((floor, None))
    if interior:
        interior(b, plan, rooms, cut_up)
    plan["solids"] = plan_walls(W, D, T, G, doors=[(door[1], door[2], apex_z)]) + [roof_box]
    return b, solids, D, plan


# ------------------------------------------------------ Thistlewick's store

ST_W, ST_D, ST_T, ST_G, ST_E, ST_J = 6.5, 5.0, 0.6, 4.6, 7.4, 0.35
ST_PITCH = 50.0


def thistlewick_store():
    """The market's general store, on the square's east side facing west: a
    brick ground floor behind a green canvas awning, an ochre close-studded
    upper storey, a steep shingle roof with a dormer. Inside: a counter
    across the room, shelves of goods on three walls, sacks and crates."""
    W, D, T, G = ST_W, ST_D, ST_T, ST_G

    def interior(b, plan, rooms, cut_up):
        back, left, right = rooms["back"], rooms["left"], rooms["right"]
        # The counter across the back third, a gap at its north end.
        counter(back, b, -3.4, 4.4, 2.4, 3.05)
        plan["blocks"].append(back.rect(-3.4, 4.4, 2.35, 3.1))
        shelves(back, b, -5.6, 5.6, 3.3, depth=0.45, seed=11, stock=("box", "jar", "sack", "box"))
        plan["blocks"].append(back.rect(-5.6, 5.6, 0.0, 0.5))
        for fr, seed in ((left, 12), (right, 13)):
            shelves(fr, b, -3.6, 0.4, 3.0, depth=0.42, seed=seed, stock=("jar", "bottle", "box", "sack"))
            plan["blocks"].append(fr.rect(-3.6, 0.4, 0.0, 0.47))
        # Goods on the counter: scales and jars.
        for k, a in enumerate((-2.6, -1.4, 2.8, 3.6)):
            p = back.at(a, 0, 2.72)
            octagon(b, (p.x, p.y), 0.1 if k % 2 else 0.07, 1.05, 1.3 if k % 2 else 1.2, COPPER if k % 2 else GLASS, bevel=0.005)
        # A display table and barrels of apples and grain by the door.
        table(b, -3.3, -1.8, 1.8, 1.0, things=6, seed=21)
        plan["blocks"].append((-4.2, -2.3, -2.4, -1.3))
        for k, (x, y) in enumerate(((3.6, -2.6), (4.4, -2.6), (4.0, -1.8))):
            barrel(b, x, y, 0.0, r=0.32, h=0.8)
            octagon(b, (x, y), 0.26, 0.8, 0.86, CLOTH if k % 2 else DRESSED, bevel=0)
        plan["blocks"].append((3.25, -2.95, 4.75, -1.45))
        for k, (x, y) in enumerate(((-5.4, 2.6), (-5.4, 1.85))):
            crate(b, x, y, 0.65, turn=0.05 * k)
        crate(b, -5.4, 2.25, 0.55, z0=0.65, turn=0.3)
        plan["blocks"].append((-5.9, 1.45, -5.0, 3.0))
        for x in (-2.0, 2.0):
            b.box((x - 0.02, 0.6 - 0.02, G - 1.17), (x + 0.02, 0.6 + 0.02, G - 0.32), IRON, bevel=0)
            lamp = Vector((x, 0.6, G - 1.35))
            b.box(lamp - Vector((0.14, 0.14, 0.15)), lamp + Vector((0.14, 0.14, 0.15)), GLASS, bevel=0)
            b.box(lamp - Vector((0.06, 0.06, 0.1)), lamp + Vector((0.06, 0.06, 0.06)), FIRE, bevel=0)
            b.box(lamp + Vector((-0.17, -0.17, 0.15)), lamp + Vector((0.17, 0.17, 0.2)), IRON, bevel=0.005)
        plan["anchors"].extend([
            {"kind": "vendor", "at": tuple(back.at(0.5, 0, 1.4))[:2], "dir": (0, -1), "note": "the shopkeeper, behind the counter"},
            {"kind": "gather", "at": tuple(back.at(0.5, 0, 4.0))[:2], "dir": (0, 1), "note": "a customer at the counter"},
        ])

    def extras(b, faces, up_faces, top):
        f = faces["front"]
        awning(f, b, -W + 0.6, -1.85, 3.5)
        awning(f, b, 1.85, W - 0.6, 3.5)
        hanging_sign(f, b, -2.2, 4.25, out=1.5, emblem=COPPER)
        for u in (-1.9, 1.9):
            glow_lantern(f, b, u, 2.2)
        # Sacks and a crate against the front, inside the lot's recess.
        for k, u in enumerate((-5.2, -4.5)):
            crate(b, u, -D - 0.4, 0.55, turn=0.1 * k)
        for u in (4.4, 5.0):
            barrel(b, u, -D - 0.4, 0.0, r=0.28, h=0.76)

    return town_house(
        W, D, G, T=T, E=ST_E, J=ST_J, pitch=ST_PITCH, thick=0.28, over=0.5, verge=0.35, course=0.25,
        door=("open-square", 0.0, 3.0, 3.1),
        windows={"front": [(-4.1, 1.5, 1.6, 0.95, False), (4.1, 1.5, 1.6, 0.95, False)],
                 "left": [(2.5, 1.0, 1.4, 1.2, True)], "right": [(2.0, 1.0, 1.4, 1.2, True)]},
        upper_windows={"front": [(-4.0, 1.0), (0.0, 1.0), (4.0, 1.0)], "back": [(-3.0, 1.0), (3.0, 1.0)],
                       "left": [(0.0, 0.9)], "right": [(0.0, 0.9)]},
        chimneys=((W - 1.4, 1.0, 1.0),), dormers=(-2.6,), stud=0.75, interior=interior, extras=extras)


TOWN_DECALS = [
    {"pieces": ["moss-a", "moss-b", "moss-c"], "count": 8, "where": "foot"},
    {"pieces": ["lichen"], "count": 4, "where": "wall", "z": (0.8, 3.4)},
    {"pieces": ["cracks-a", "cracks-b"], "count": 3, "where": "wall", "z": (1.2, 3.2)},
    {"pieces": ["spall", "chips"], "count": 4, "where": "wall", "z": (0.6, 3.2)},
    {"pieces": ["stain-dark", "stain-pale"], "count": 5, "where": "under", "z": (0.0, 3.0)},
    {"pieces": ["mud"], "count": 8, "where": "base"},
]

PALETTES["store"] = {"wall": None, "dressed": (160, 148, 130), "slate": None, **METALS,
                     "plaster": (214, 184, 128), "cloth": (52, 96, 64)}
PALETTES["tavern"] = {"wall": None, "dressed": (150, 141, 124), "slate": None, **METALS,
                      "plaster": (222, 208, 178), "cloth": (128, 40, 32)}

TOWN_BUILDINGS = {
    "gilded-tankard": {"design": gilded_tankard, "palette": "tavern",
                       "sets": {"wall": {"set": "fieldstone", "saturation": 0.5}, "dressed": "dressed-stone",
                                "slate": "clay-tiles", "door": "oak-planks", "iron": "wrought-iron",
                                "glass": "glass-clear"},
                       "roof": {"pitch": TV_PITCH, "snap": 0.2},
                       "grime": True, "decals": TOWN_DECALS},
}
TOWN_BUILDINGS["thistlewick-store"] = {
    "design": thistlewick_store, "palette": "store",
    "sets": {"wall": "brick", "dressed": "dressed-stone", "slate": "shingles", "door": "oak-planks", "iron": "wrought-iron",
             "glass": "glass-square"},
    "roof": {"pitch": ST_PITCH, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}


# ------------------------------------------------------------------ props
# Street furniture: each a small model with only `blocks` in its plan (the
# rules keep bodies out; the camera ignores it), placed by its middle
# (`"centre": true` in buildings.json). Front at -y.

def prop(b, blocks, front, anchors=()):
    return b, [], front, {"interior": [], "doors": [], "blocks": blocks, "solids": [], "anchors": list(anchors)}


def market_stall():
    """A market stall: four posts, a canvas roof sloping to the front over
    a planked counter heaped with goods, a back table, a pocket between for
    the trader (open at the sides)."""
    b = Builder()
    w, d = 1.7, 1.05
    for x in (-w + 0.08, w - 0.08):
        for y, h in ((-d + 0.08, 2.35), (d - 0.08, 2.75)):
            b.box((x - 0.07, y - 0.07, -0.3), (x + 0.07, y + 0.07, h), BEAM, bevel=0.012)
    # The canvas roof: a sheet from the back rail down over the front.
    rise = lambda y: 2.35 + (y + d + 0.35) * (0.4 / (2 * d + 0.35))
    pts = [Vector((-w - 0.15, -d - 0.35, rise(-d - 0.35))), Vector((-w - 0.15, d + 0.1, rise(d + 0.1))),
           Vector((-w - 0.15, d + 0.1, rise(d + 0.1) + 0.04)), Vector((-w - 0.15, -d - 0.35, rise(-d - 0.35) + 0.04))]
    b.solid([Vector((p.x, p.y, p.z + 0.02)) for p in pts], X * (2 * w + 0.3), CLOTH, bevel=0)
    n = 7
    for k in range(n):
        x0 = -w - 0.15 + (2 * w + 0.3) * k / n
        x1 = x0 + (2 * w + 0.3) / n
        z = rise(-d - 0.35) + 0.02
        b.solid([Vector((x0, -d - 0.36, z)), Vector((x1, -d - 0.36, z)), Vector(((x0 + x1) / 2, -d - 0.36, z - 0.3))],
                Y * 0.03, CLOTH, bevel=0)
    for y in (-d + 0.08, d - 0.08):
        z = 2.35 if y < 0 else 2.75
        b.box((-w, y - 0.05, z - 0.2), (w, y + 0.05, z - 0.06), BEAM, bevel=0.008)
    # Counter at the front, a back table, goods.
    b.box((-w + 0.16, -d + 0.02, -0.02), (w - 0.16, -d + 0.62, 0.86), DOOR, bevel=0.01)
    b.box((-w + 0.1, -d - 0.04, 0.86), (w - 0.1, -d + 0.68, 0.92), FLOOR, bevel=0.01)
    b.box((-w + 0.2, d - 0.55, 0.72), (w - 0.2, d - 0.12, 0.78), FLOOR, bevel=0.008)
    for x in (-w + 0.3, w - 0.3):
        b.box((x - 0.04, d - 0.5, -0.02), (x + 0.04, d - 0.18, 0.721), BEAM, bevel=0.005)
    rng = random.Random(4)
    for k in range(5):
        x = -w + 0.5 + k * (2 * w - 1.0) / 4
        b.box((x - 0.26, -d + 0.1, 0.92), (x + 0.26, -d + 0.52, 1.06), DOOR, bevel=0.01)
        colour = rng.choice((COPPER, GILT, CLOTH, FIRE, GLASS))
        for j in range(6):
            px, py = x + rng.uniform(-0.18, 0.18), -d + 0.31 + rng.uniform(-0.12, 0.12)
            octagon(b, (px, py), 0.055, 1.064 + 0.002 * j, 1.15 + 0.01 * j, colour, bevel=0.01)
    for k, x in enumerate((-0.9, 0.2, 1.0)):
        crate(b, x, d - 0.33, 0.4, z0=0.78, turn=0.15 * k)
    barrel(b, w - 0.35, 0.0, 0.0, r=0.25, h=0.7)
    blocks = [(-w + 0.05, -d - 0.05, w - 0.05, -d + 0.7), (-w + 0.05, d - 0.6, w - 0.05, d + 0.0),
              (w - 0.62, -0.3, w - 0.05, 0.3)]
    return prop(b, blocks, d, [{"kind": "vendor", "at": (-0.4, 0.0), "dir": (0, -1), "note": "the trader"}])


def town_well():
    """A round stone well under a little shingled roof on two posts, with a
    winch, rope and bucket."""
    b = Builder()
    walls = Builder(200000)
    r, rin = 1.05, 0.72
    n = 20
    ring = lambda radius, z: [Vector((radius * math.cos(2 * math.pi * k / n), radius * math.sin(2 * math.pi * k / n), z)) for k in range(n)]
    walls.solid(ring(r, SKIRT), Vector((0, 0, 0.82 - SKIRT)), WALL, bevel=0)
    cut = Builder(500000)
    cut.solid(ring(rin, -0.4), Vector((0, 0, 1.5)), WALL, bevel=0)
    b.solid(ring(r + 0.08, 0.82), Vector((0, 0, 0.14)), DRESSED, bevel=0)
    b.solid(ring(rin + 0.03, -0.35), Vector((0, 0, 0.05)), GLASS, bevel=0)
    for s in (-1, 1):
        b.box((s * (r - 0.05) - 0.09, -0.09, 0.9), (s * (r - 0.05) + 0.09, 0.09, 2.7), BEAM, bevel=0.012)
    rod(b, Vector((-r - 0.1, 0, 1.55)), Vector((r + 0.1, 0, 1.55)), 0.07, BEAM)
    b.box((r + 0.08, -0.03, 1.5), (r + 0.14, 0.03, 1.85), IRON, bevel=0)
    b.box((-0.01, -0.01, 1.06), (0.01, 0.01, 1.5), CLOTH, bevel=0)
    octagon(b, (0, 0), 0.14, 0.85 + 0.15, 1.12, DOOR, bevel=0.005)
    # The roof: two shingled slopes on a ridge across the posts.
    pitch = 40.0
    t = math.tan(math.radians(pitch))
    for s in (-1, 1):
        y0, y1 = 0.0, s * 1.25
        lo, hi = 2.7 + 0.25 * t * 0 + 0.55, 2.7 + 0.55 - 1.25 * t
        pts = [Vector((-1.35, y0, lo)), Vector((-1.35, y1, hi)), Vector((-1.35, y1, hi + 0.08)), Vector((-1.35, y0, lo + 0.08))]
        b.solid(pts, X * 2.7, SLATE, bevel=0)
    b.box((-1.4, -0.1, 3.25), (1.4, 0.1, 3.37), BEAM, bevel=0.01)
    return b, [(walls, cut)], r + 0.1, {"interior": [], "doors": [], "blocks": [(-r - 0.1, -r - 0.1, r + 0.1, r + 0.1)],
                                         "solids": [], "anchors": [{"kind": "gather", "at": (0.0, -2.0), "dir": (0, 1), "note": "by the well"}]}


def lamppost():
    """A wrought-iron lamppost on a dressed stone base, a lit lantern on top."""
    b = Builder()
    b.box((-0.25, -0.25, SKIRT), (0.25, 0.25, 0.35), DRESSED, bevel=0.02)
    b.box((-0.18, -0.18, 0.35), (0.18, 0.18, 0.45), DRESSED, bevel=0.015)
    octagon(b, (0, 0), 0.07, 0.5, 3.4, IRON, bevel=0)
    octagon(b, (0, 0), 0.11, 0.45, 0.75, IRON, bevel=0.01)
    octagon(b, (0, 0), 0.1, 3.4, 3.48, IRON, bevel=0.005)
    lamp = Vector((0, 0, 3.75))
    b.box(lamp - Vector((0.17, 0.17, 0.27)), lamp + Vector((0.17, 0.17, 0.2)), GLASS, bevel=0)
    b.box(lamp - Vector((0.07, 0.07, 0.18)), lamp + Vector((0.07, 0.07, 0.08)), FIRE, bevel=0)
    for dx in (-0.17, 0.17):
        for dy in (-0.17, 0.17):
            b.box(lamp + Vector((dx - 0.018, dy - 0.018, -0.28)), lamp + Vector((dx + 0.018, dy + 0.018, 0.21)), IRON, bevel=0)
    b.box(lamp + Vector((-0.2, -0.2, -0.33)), lamp + Vector((0.2, 0.2, -0.265)), IRON, bevel=0.008)
    b.box(lamp + Vector((-0.22, -0.22, 0.2)), lamp + Vector((0.22, 0.22, 0.25)), IRON, bevel=0.008)
    pyramid(b, lamp + Vector((0, 0, 0.25)), 0.2, 0.2, 0.3, IRON)
    finial(b, 0.0, 0.0, 4.3, 0.4)
    return prop(b, [(-0.3, -0.3, 0.3, 0.3)], 0.3)


def town_bench():
    """A stone bench: two dressed supports, an oak seat and a back rail."""
    b = Builder()
    for x in (-0.75, 0.75):
        b.box((x - 0.16, -0.25, SKIRT), (x + 0.16, 0.25, 0.42), DRESSED, bevel=0.02)
    b.box((-0.95, -0.28, 0.42), (0.95, 0.28, 0.5), FLOOR, bevel=0.012)
    for x in (-0.75, 0.75):
        b.box((x - 0.06, 0.18, 0.5), (x + 0.06, 0.26, 1.0), BEAM, bevel=0.008)
    b.box((-0.95, 0.16, 0.86), (0.95, 0.27, 1.02), FLOOR, bevel=0.01)
    return prop(b, [(-1.0, -0.32, 1.0, 0.32)], 0.32)


def goods_pile():
    """Crates, barrels and a sack heap, as left by a carter."""
    b = Builder()
    crate(b, -0.45, 0.15, 0.7)
    crate(b, 0.32, 0.3, 0.6, turn=0.2)
    crate(b, -0.35, 0.2, 0.5, z0=0.7, turn=-0.15)
    barrel(b, 0.65, -0.35, 0.0, r=0.3, h=0.82)
    barrel(b, -0.2, -0.45, 0.0, r=0.27, h=0.76)
    for k, (x, y) in enumerate(((0.25, -0.15), (0.0, 0.5))):
        b.box((x - 0.22, y - 0.16, 0.6 + 0.001 * k), (x + 0.22, y + 0.16, 0.86), CLOTH, bevel=0.06)
    return prop(b, [(-0.9, -0.8, 1.0, 0.7)], 0.8)


def hand_cart():
    """A two-wheeled hand cart loaded with sacks, its shafts on the ground."""
    b = Builder()
    b.box((-0.7, -0.5, 0.62), (0.7, 0.5, 0.7), FLOOR, bevel=0.01)
    for s in (-1, 1):
        b.box((-0.7, s * 0.5 - 0.03, 0.7), (0.7, s * 0.5 + 0.03, 1.0), DOOR, bevel=0.008)
    b.box((0.67, -0.47, 0.7), (0.73, 0.47, 1.0), DOOR, bevel=0.008)
    for s in (-1, 1):
        n = 14
        rim = [Vector((0.6 * math.cos(2 * math.pi * k / n), s * 0.58, 0.6 + 0.6 * math.sin(2 * math.pi * k / n))) for k in range(n)]
        b.solid(rim, Y * s * 0.08, BEAM, bevel=0)
        octagon_y = [Vector((0.12 * math.cos(math.pi * k / 4), s * 0.56, 0.6 + 0.12 * math.sin(math.pi * k / 4))) for k in range(8)]
        b.solid(octagon_y, Y * s * 0.14, IRON, bevel=0)
    for s in (-1, 1):
        rod(b, Vector((-0.7, s * 0.42, 0.66)), Vector((-2.0, s * 0.32, 0.05)), 0.04, BEAM)
    for k, x in enumerate((-0.35, 0.1, 0.45)):
        b.box((x - 0.2, -0.3, 0.7 + 0.001 * k), (x + 0.2, 0.3, 1.08), CLOTH, bevel=0.07)
    return prop(b, [(-2.05, -0.7, 0.75, 0.7)], 0.7)


def banner_pole():
    """A tall pole on a stone foot flying a long swallow-tailed banner."""
    b = Builder()
    b.box((-0.3, -0.3, SKIRT), (0.3, 0.3, 0.3), DRESSED, bevel=0.02)
    octagon(b, (0, 0), 0.08, 0.3, 7.2, BEAM, bevel=0)
    finial(b, 0.0, 0.0, 7.2, 0.75)
    b.box((-0.04, -0.04, 6.85), (1.5, 0.04, 6.93), IRON, bevel=0)
    outline = [(0.12, 6.85), (1.45, 6.85), (1.45, 3.6), (0.78, 3.95), (0.12, 3.6)]
    b.solid([Vector((x, -0.015, z)) for x, z in outline], Y * 0.03, CLOTH, bevel=0)
    return prop(b, [(-0.35, -0.35, 0.35, 0.35)], 0.35)


def signpost():
    """A signpost with three pointing boards on a stone foot."""
    b = Builder()
    b.box((-0.22, -0.22, SKIRT), (0.22, 0.22, 0.25), DRESSED, bevel=0.02)
    b.box((-0.08, -0.08, 0.25), (0.08, 0.08, 3.0), BEAM, bevel=0.012)
    pyramid(b, Vector((0, 0, 3.0)), 0.1, 0.1, 0.18, BEAM)
    for k, (angle, z) in enumerate(((0.0, 2.6), (2.2, 2.25), (4.0, 1.9))):
        c, s = math.cos(angle), math.sin(angle)
        pts = [(0.1, -0.13), (0.95, -0.13), (1.12, 0.0), (0.95, 0.13), (0.1, 0.13)]
        b.solid([Vector((c * x, s * x, z + y)) for x, y in pts], Vector((-s * 0.04, c * 0.04, 0)), DOOR, bevel=0.006)
    return prop(b, [(-0.3, -0.3, 0.3, 0.3)], 0.3)


PROP_SPEC = {"sets": {"wall": {"set": "fieldstone", "saturation": 0.45}, "dressed": "dressed-stone", "slate": "shingles",
                      "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear"},
             "occlusion_size": 1024}
PALETTES["stall-red"] = {**PALETTES["tavern"], "cloth": (146, 44, 38)}
PALETTES["stall-blue"] = {**PALETTES["tavern"], "cloth": (44, 70, 128)}
PALETTES["stall-gold"] = {**PALETTES["tavern"], "cloth": (188, 150, 64)}
for name, design, palette in (
    ("market-stall-red", market_stall, "stall-red"), ("market-stall-blue", market_stall, "stall-blue"),
    ("market-stall-gold", market_stall, "stall-gold"), ("town-well", town_well, "tavern"),
    ("lamppost", lamppost, "tavern"), ("town-bench", town_bench, "tavern"), ("goods-pile", goods_pile, "stall-gold"),
    ("hand-cart", hand_cart, "stall-gold"), ("banner-pole-red", banner_pole, "stall-red"),
    ("banner-pole-blue", banner_pole, "stall-blue"), ("signpost", signpost, "tavern"),
):
    TOWN_BUILDINGS[name] = {"design": design, "palette": palette, **PROP_SPEC}


# ------------------------------------------------------------- row houses
# Sealed houses that frame the streets and squares: three variants, each
# placed on several lots (turned, so no two neighbours match).

def row_house_a():
    """Fieldstone below, a jettied plastered upper storey, a steep clay-tile
    roof with a dormer and a chimney."""
    def extras(b, faces, up_faces, top):
        glow_lantern(faces["front"], b, -1.6, 2.3)
    return town_house(4.6, 4.0, 3.7, E=6.4, J=0.35, pitch=50.0, thick=0.28, course=0.25,
                      door=("closed", -0.7),
                      windows={"front": [(-3.1, 0.9, 1.2, 1.0, True), (2.2, 0.9, 1.2, 1.0, True)],
                               "back": [(-2.0, 0.9, 1.2, 1.0, False), (2.0, 0.9, 1.2, 1.0, False)],
                               "left": [(0.0, 0.8, 1.1, 1.1, True)], "right": [(0.0, 0.8, 1.1, 1.1, True)]},
                      upper_windows={"front": [(-2.4, 0.9), (2.4, 0.9)], "back": [(0.0, 0.9)]},
                      chimneys=((3.2, 1.2, 0.9),), dormers=(0.0,), shuttered_upper=True, extras=extras)


def row_house_b():
    """Brick below, an ochre close-studded upper storey, shingles, two
    dormers and a broad chimney."""
    def extras(b, faces, up_faces, top):
        awning(faces["front"], b, 0.4, 3.8, 2.9, out=1.1, drop=0.4)
    return town_house(4.4, 4.2, 3.5, E=6.3, J=0.0, pitch=48.0, thick=0.26, course=0.25,
                      door=("closed", -2.4),
                      windows={"front": [(-0.4 + 2.5, 1.2, 1.3, 0.95, False)],
                               "back": [(-2.0, 0.9, 1.2, 1.0, True), (2.0, 0.9, 1.2, 1.0, True)],
                               "left": [(1.0, 0.8, 1.1, 1.1, True)], "right": [(-1.0, 0.8, 1.1, 1.1, True)]},
                      upper_windows={"front": [(-2.6, 0.9), (0.0, 0.9), (2.6, 0.9)], "back": [(-2.2, 0.9), (2.2, 0.9)],
                                     "left": [(0.0, 0.8)], "right": [(0.0, 0.8)]},
                      chimneys=((-3.0, 1.4, 1.1),), dormers=(-1.8, 1.8), stud=0.7, extras=extras)


def row_house_c():
    """A single tall storey of grey ashlar under a slate roof, two dormers,
    quoins and a lantern: the plainer, older stock."""
    def extras(b, faces, up_faces, top):
        glow_lantern(faces["front"], b, 1.4, 2.4)
    return town_house(5.0, 3.8, 4.4, E=4.4, J=0.0, pitch=45.0, thick=0.26, course=0.25,
                      door=("closed", 0.4),
                      windows={"front": [(-3.2, 0.9, 1.4, 1.1, True), (3.3, 0.9, 1.4, 1.1, True)],
                               "back": [(-2.5, 0.9, 1.3, 1.2, False), (2.5, 0.9, 1.3, 1.2, False)],
                               "left": [(0.0, 0.8, 1.2, 1.2, True)], "right": [(0.0, 0.8, 1.2, 1.2, True)]},
                      chimneys=((3.6, 1.0, 1.0), (-3.6, 1.0, 0.9)), dormers=(-1.9, 1.9), framed=False,
                      gable_material=WALL, extras=extras)


PALETTES["house-a"] = {**PALETTES["tavern"], "plaster": (228, 220, 200)}
PALETTES["house-b"] = {**PALETTES["store"], "plaster": (196, 160, 118)}
PALETTES["house-c"] = {**PALETTES["tavern"], "plaster": (210, 204, 190)}
TOWN_BUILDINGS["row-house-a"] = {
    "design": row_house_a, "palette": "house-a",
    "sets": {"wall": {"set": "fieldstone", "saturation": 0.45}, "dressed": "dressed-stone", "slate": "clay-tiles",
             "door": "oak-planks", "iron": "wrought-iron", "glass": "glass-clear"},
    "roof": {"pitch": 50.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["row-house-b"] = {
    "design": row_house_b, "palette": "house-b",
    "sets": {"wall": "brick", "dressed": "dressed-stone", "slate": "shingles", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "glass-square"},
    "roof": {"pitch": 48.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
TOWN_BUILDINGS["row-house-c"] = {
    "design": row_house_c, "palette": "house-c",
    "sets": {"wall": "ashlar", "dressed": "dressed-stone", "slate": "slate", "door": "oak-planks",
             "iron": "wrought-iron", "glass": "glass-clear"},
    "roof": {"pitch": 45.0, "snap": 0.2}, "grime": True, "decals": TOWN_DECALS}
