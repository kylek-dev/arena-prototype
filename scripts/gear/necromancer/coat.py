"""The coat: soot black, a standing collar and long sleeves, buttonless, closed down the front under an edge of faded
purple; from the belt down two halves lined with the same purple, open before and behind, torn at the hem in a few large
shapes. The skirt hangs in the net of drape.py."""
from base import *
import wear
import shirt as _shirt
from undershirt import along

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms with:hands"], "undercoat": [":1"], "leggings": [":1"]}
SEAM = 1.098                                     # the skirt is sewn on here, under the belt
OFF = .0010
SIDES = np.array([.14, .50, .95, 1.50, 2.05, 2.55, 3.02])        # the net's columns, round one half from the front
HEIGHTS = np.array([HINGE, .90, .67, .50, HEM])      # and its rows: the first ends where her hips are widest, or it would stand off them
ROWS = len(HEIGHTS) - 1


@lru_cache(None)
def bodice():
    """Trunk and sleeves: her outline, its hollows spanned as tailored cloth does."""
    b, t = body(), trunk()
    down = along(b)

    def keep(p):
        a = np.abs(angle(p))
        neck = np.interp(a, [0, .4, .9, 1.5, np.pi], [1.488, 1.494, 1.508, 1.518, 1.522])
        return np.minimum(neck - p[:, 2], np.where(np.abs(p[:, 0]) < .2, p[:, 2] - 1.078, .222 - down(p)))

    def off(p):
        x, d = np.abs(p[:, 0]), down(p)
        r = p - [0, .055, 0]
        have, a = np.hypot(r[:, 0], r[:, 1]), np.arctan2(r[:, 0], -r[:, 1])
        want = t.w.r(TOP - p[:, 2], a) + np.interp(p[:, 2], [1.07, 1.12, 1.135, 1.17, 1.25, 1.40], [.0040, .0050, .0085, .0135, .0110, .0090])
        lift = np.clip((want - have) * np.interp(np.abs(np.cos(a)), [0, .5], [.92, .97]), .0050, .040)
        y = smooth(p[:, 2], 1.445, 1.40)
        trunk_ = lift * y + (1 - y) * .0078
        sleeve = np.interp(d, [-.24, -.17, -.09, -.02, .03, .07, .12, .23], [.0075, .0090, .0105, .0115, .0100, .0060, .0042, .0036])
        s = smooth(x, .165, .215)
        return girded(p, trunk_ * (1 - s) + sleeve * s, .0050)
    s = Shell(b, SLEEVED, keep, off, ease=3)
    f = _shirt.folds(b)
    return s.fold(lambda p: .85 * f(p)[0] * smooth(np.abs(p[:, 0]), .17, .23) * (1 - smooth(down(p), .040, .070)))


# ---- the skirt ----
def skirt_off(u, v):
    """Its face off `fall`: a few long folds that open towards the hem."""
    a = np.abs(u) / .20
    f = smooth(v, .98, .60)
    return OFF + f * (.0052 * np.sin(9.5 * a + .6) + .0030 * np.sin(17 * a + 2.0)) * smooth(a, .02, .5) * smooth(np.pi - a, .02, .5)


def outline():
    """Her left half as (angle, height), from the front edge's top: down the edge, along the torn hem, up the slit behind."""
    front = [(.012, SEAM), (.020, 1.04), (.075, .98), (.18, .88), (.32, .74), (.47, .58), (.61, .44), (.665, .388)]
    # five tongues, no two alike, and two rents that run on up
    hem = [(.755, .366), (.84, .398), (.915, .404), (.955, .438), (.985, .512), (1.015, .428), (1.09, .386), (1.20, .402), (1.31, .396), (1.42, .368), (1.50, .402), (1.57, .450), (1.655, .466), (1.72, .404), (1.80, .370),
           (1.93, .388), (2.06, .384), (2.125, .420), (2.155, .528), (2.19, .436), (2.26, .400), (2.40, .370), (2.53, .386), (2.62, .424), (2.70, .436), (2.765, .392), (2.86, .374), (2.945, .366)]
    back = [(2.965, .430), (2.955, .462), (2.995, .490), (3.005, .550), (3.035, .566), (3.045, .625), (3.075, .650), (3.100, .700), (np.pi - .001, .725), (np.pi - .001, .925), (np.pi, .940), (np.pi, SEAM)]     # closed, but no seam, above .725: a calf kicked up opens it
    return np.array(front + hem + back), len(front) - 1


def hangs(p):
    """What the skirt rides at a point: the pelvis at the belt, the net's joints below."""
    a = np.abs(angle(p))
    z = p[:, 2]
    h = np.where(p[:, 0] >= 0, 0, 1)
    x = np.clip((HINGE + .03 - z) / .06, 0, 1)
    x = x * x * (3 - 2 * x)
    C = np.stack([np.interp(a, SIDES, np.eye(len(SIDES))[c]) for c in range(len(SIDES))], 1)
    k_ = np.interp(-z, -(HEIGHTS[1:] + HEIGHTS[:-1]) / 2, np.arange(ROWS))
    lo = np.minimum(k_.astype(int), ROWS - 2)
    f = k_ - lo
    f = f * f * (3 - 2 * f)
    out = {"pelvis": 1 - x}
    both = .5 * smooth(np.pi - a, .22, .0)                             # behind, above the slit, the halves are one cloth
    both = both * smooth(z, .925, .965)
    for s in (0, 1):
        for c in range(len(SIDES)):
            for r in range(ROWS):
                w = x * C[:, c] * np.where(h == s, 1 - both, both) * ((lo == r) * (1 - f) + (lo + 1 == r) * f)
                if w.max(initial=0) > .002:
                    out[f"sway_{s * len(SIDES) + c}_{r}"] = w
    return out


def net_points():
    """The net's points at rest, in glTF's space: (columns, rows + 1, 3)."""
    from kitpose import G2B
    z = HEIGHTS
    L = np.stack([fall().at(np.full(ROWS + 1, a * .20), z, 0.) for a in SIDES]) @ G2B[:3, :3]
    return np.concatenate([L, L * [-1, 1, 1]])


@lru_cache(None)
def net():
    from drape import Net
    return Net(body().kit, net_points())


def tells(name="human-female", points=None):
    """`points`: the net's on another body, as carry_over.py put them."""
    if name != "human-female":
        from drape import Net
        from kitpose import Kit
        return {"drape": Net(Kit(name), points).tells(), "behind": .031}
    # the scythe on her back stands off the cloth (`behind`); a short cut's tips lie inside the collar, not through it: how deep behind her they reach by height
    return {"drape": net().tells(), "behind": .026, "tuck": {"what": "Hair_Shag*", "from": .02, "wide": .115, "line": [[1.600, .400], [1.578, .099], [1.480, .099]]}}


TELLS = tells


def woven(p, n, d):
    h, a = hide_relief(77, .5, .06, edge=0)(p, n, d)
    return .8 * h + .00025 * noise(p, .0016, 78), a


def collar(b, dense):
    """Standing, high, a little open in front and edged with the purple."""
    from helmet import loop_bar
    c = b.cloud(["Body_Neck", "Body_Chest", "Body_Shoulders", "Body_Head"], lambda p: (p[:, 2] > 1.44) & (p[:, 2] < 1.60) & (np.abs(p[:, 0]) < .13))
    c = c[(c[:, 1] > -.045) | (c[:, 2] < 1.53)]
    y0, N = .035, 120
    ring = np.linspace(-np.pi, np.pi, N, endpoint=False)
    way = np.c_[np.sin(ring), -np.cos(ring)]

    def neck(z):
        q = c[np.abs(c[:, 2] - z) < .006][:, :2] - [0, y0]
        i = np.argmax(way @ (q / np.linalg.norm(q, axis=1)[:, None]).T, 0)
        r = np.zeros(N)
        np.maximum.at(r, i, np.linalg.norm(q, axis=1))
        ok = r > 0
        return gaussian_filter1d(np.interp(ring, ring[ok], r[ok], period=2 * np.pi), 3, mode="wrap")
    from scipy.ndimage import map_coordinates
    stand = neck(1.525)
    zs = np.linspace(1.46, 1.575, 14)
    R = gaussian_filter1d(np.array([np.maximum(np.minimum(neck(min(z, 1.55)) + .0085, stand + .030), stand + .0085) for z in zs]), 1.5, axis=0)
    open_ = .085
    a = np.linspace(open_, 2 * np.pi - open_, 700 if dense else 38)
    far = np.pi - np.abs(a - np.pi)
    top, low = np.interp(far, [0, .25, .6, 1.3, np.pi], [1.515, 1.531, 1.541, 1.556, 1.566]), np.interp(far, [0, .6, 1.4, np.pi], [1.478, 1.484, 1.500, 1.504])
    grid = np.concatenate([R, R[:, :1]], 1)

    def bar(name, lo, hi, t, sec, mat, n=1):
        z = lo[:, None] + (hi - lo)[:, None] * sec[None, :, 0]
        r = map_coordinates(grid, [(z - zs[0]) / (zs[-1] - zs[0]) * 13, np.broadcast_to(((a + np.pi) % (2 * np.pi) / (2 * np.pi) * N)[:, None], z.shape)], order=1, mode="nearest") + sec[None, :, 1]
        P = np.stack([r * np.sin(a)[:, None], y0 - r * np.cos(a)[:, None], z], -1)
        q = loop_bar(name, P, sec * [.06, 1], dense, 1 if dense else 3, ring=False, mat=mat, relief=lambda p, n_, *_: woven(p, n_, np.full(p.shape[:2], .02)))
        q.carry = {} if dense else b.carry(q.v, ["Body_Neck", "Body_Chest", "Body_Shoulders"], near=60, keep=4)
        return q
    t = .0036
    sec = np.array([(0, t), (.5, t), (.95, t), (1, t * .5), (.95, 0), (.5, 0), (0, 0)])
    edge = np.array([(0, t + .0010), (1, t + .0010), (1.25, t * .5), (1, -.0010), (0, -.0010)])
    rim = bar("collar_edge", top - .0065, top - .0005, t, edge, PURPLE)
    rim.scale = {int(c): .5 for c in np.unique(rim.chart)}         # laid out twice as wide as it is
    return [bar("collar", low, top, t, sec, CLOTH), rim]


def parts(dense, b):
    s = bodice()
    q = s.dense("bodice", CLOTH, wear.coat, 4) if dense else s.part("bodice", CLOTH)
    if not dense:
        c = q.v[q.f].mean(1)                              # the body's own sheet draws a forearm smaller than a chest: apart, and larger
        for n, side in ((20, c[:, 0] > .2), (21, c[:, 0] < -.2)):
            q.chart[side & (c[:, 2] < 1.29) & (q.chart == 0)] = n
            q.scale[n] = 1.5
        q.carry = settled(q.v, q.carry)
        import boneguards
        q.carry = boneguards.under(q.v, q.carry)
    out = [q] + collar(b, dense)
    # the edge down the front, from the collar's opening to the belt
    t = Round(Wrap(cloud_of(s, lambda p: (np.abs(p[:, 0]) < .16) & (p[:, 2] < 1.50)), [[0, .045, TOPZ], [0, .045, 1.05]], hull=True, soft=(.006, .05)), .15, TOPZ)
    strip = ribbon("front_edge", t, lambda x: np.c_[0 * np.asarray(x, float), 1.496 - (1.496 - 1.070) * np.asarray(x, float)], .021, dense, PURPLE, .0022, thick=.0040, low=17, across=2, pieces=1, relief=wear.strip)
    if not dense:
        strip.carry = settled(strip.v, b.carry(strip.v * [0, 1, 1], SLEEVED, near=40, keep=4))
    out.append(strip)
    # the skirt's left half: its face, its lining, the purple down its front edge
    f = fall()
    o, corner = outline()
    e = o * [.20, 1]
    at_edge = lambda d: np.array([[u + d * smooth(v, SEAM + .001, SEAM - .03) + .3 * d * (v > SEAM - .03), v] for u, v in e[:corner + 1]])
    cloth = np.r_[at_edge(.0135), e[corner + 1:]]
    r = np.r_[0, np.full(len(cloth) - 2, .006), 0]
    p = panel("skirt", f, cloth, dense, CLOTH, skirt_off, thick=CUT, r=r, step=.026, relief=wear.coat, inner=.5)
    # the purple edge is a strip of its own, laid over the cloth's: a wide binding would let the cloth through where it curves
    strip = np.r_[e[:corner + 1], [e[corner] + [.0200, -.0150]], at_edge(.0190)[::-1]]
    bind = panel("skirt_edge", f, strip, dense, PURPLE, lambda u, v: skirt_off(u, v) + .0012, thick=CUT + .0024, r=0, step=.020, relief=wear.strip, inner=.5)
    side = [*lined(p, PURPLE), bind]
    if not dense:
        for x in side:
            x.carry = hangs(x.v)
    both = side + mirrored(side)
    if not dense:
        for x in both[len(side):]:
            x.carry = hangs(x.v)
    return out + both


def follow():
    return net().followers()
