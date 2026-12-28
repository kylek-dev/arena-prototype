"""Build the class weapons of 2026-12-27 from Meshy's dense models: each has its own function here, its numbers beside it.

  KIT_CYCLES_DEVICE=CUDA blender -b --factory-startup -P scripts/weapons/build_class_weapons.py -- ID RAW.glb OUT.glb [WORK.blend]

Raw models lie along x, in their own units (1.9 long); every place named below is in those. Their shafts have the
concepts' proportion to their heads (measured on both pictures), so they keep it: only where the hand holds them are they
drawn in along their own middle line (weapon_parts.slim), slowly, to about 52 mm, which a closed hand still goes round.
Lengths and heads keep the model's shapes. The steps they share are in weapon_parts.py.
"""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from weapon_parts import Dense, bridge, close, cord, cut, finish, join, keep_relief, largest, mirror, nearest, piece, plate, reduce, resample, skirt, slim, smooth, tufts  # noqa: E402


def turned(p, angle, about=(0, 0)):
    """`p` turned in its x-y plane."""
    c, s = np.cos(angle), np.sin(angle)
    q = p[:, :2] - about
    return np.stack([c * q[:, 0] - s * q[:, 1] + about[0], s * q[:, 0] + c * q[:, 1] + about[1], p[:, 2]], 1)


def socket(p, grip, scale, way):
    """To the hand socket's frame: `way` is the raw x's direction up the grip (1 or -1) and the raw y's towards +Z."""
    q = (p - grip) * scale
    up, front = way
    return np.stack([q[:, 2] * up * front, q[:, 0] * up, q[:, 1] * front], 1)


def scythe(raw, out, work):
    """The Necromancer's: blade to +Z. The blade was a slab 34 mm thick: it is a piece of its own, thinned to a blade, and
    the bone's prongs, which clasp it, move in with it. The cloth hung square off the haft: it hangs down along it."""
    SCALE, THIN = 0.86, 0.34
    d = Dense(raw)
    p, at = d.co.copy(), d.middle
    under = lambda q: np.where(q[:, 0] > 0.70, 0.335 + 0.476 * (q[:, 0] - 0.695), 0.33)    # the haft's lower side
    thick = np.where(at[:, 1] > 0.24, 0.0193, 0.0235)
    blade = (at[:, 0] > 0.672) & (at[:, 1] < under(at)) & (np.abs(at[:, 2]) < thick)
    grey = d.tint[:, 0] < 1.15 * d.tint[:, 2]                                               # its root, among the ropes
    blade |= grey & (at[:, 0] > 0.685) & (at[:, 0] < 0.71) & (at[:, 1] < 0.352) & (np.abs(at[:, 2]) < 0.0235)

    # The haft.
    line = resample([(x, y, -0.003) for x, y in (
        (-1.0, -.055), (-.88, -.045), (-.76, -.008), (-.64, .034), (-.52, .060), (-.40, .077), (-.28, .096), (-.16, .121),
        (-.04, .152), (.08, .181), (.20, .219), (.32, .263), (.44, .313), (.56, .356), (.68, .405), (.84, .465), (.95, .51))])
    x = line[:, 0]
    grip = smooth(x, -.52, -.22) * (1 - smooth(x, -.10, .24))
    f = 0.95 - 0.28 * grip + 0.05 * smooth(x, .30, .66)
    haft = slim(p, line, f, 0.052)

    # The cloth, below its knot: bent down along the haft, its broad side half to the front.
    knot = np.array([0.585, 0.292, 0.0])
    drop = knot[1] - p[:, 1]
    cloth = (drop > 0) & (p[:, 0] > 0.45) & (p[:, 0] < 0.645) & (p[:, 1] < 0.24 + 0.45 * (p[:, 0] - 0.45))
    s = np.where(cloth, drop, 0)
    lean = np.arctan(0.33)
    BEND, TWIST = 0.05, np.radians(38)
    steps = np.linspace(0, 0.45, 200)
    turn = lambda t: smooth(t, 0, BEND) * (np.pi / 2 - lean + 0.10)
    ways = np.stack([-np.sin(turn(steps)), -np.cos(turn(steps))], 1)
    run = np.concatenate([[[0, 0]], np.cumsum((ways[1:] + ways[:-1]) / 2 * np.diff(steps)[:, None], 0)])
    a, w = turn(s), smooth(s, 0, BEND * 1.4) * TWIST
    across, through = p[:, 0] - knot[0], p[:, 2]
    side, deep = np.cos(w) * across - np.sin(w) * through, np.sin(w) * across + np.cos(w) * through
    # Clear of the haft: the middle of the cloth a little further off.
    off = -0.064 * smooth(s, 0, 0.12)
    right = np.stack([np.cos(a), -np.sin(a)], 1)
    hung = np.stack([knot[0] + np.interp(s, steps, run[:, 0]), knot[1] + np.interp(s, steps, run[:, 1])], 1) + right * (side - off)[:, None]
    haft[cloth] = np.concatenate([hung, deep[:, None]], 1)[cloth]
    p, q = haft, d.co

    # The blade's thickness, and the prongs in with it.
    z, limit = np.abs(q[:, 2]), 0.0195
    below = smooth(under(q) - q[:, 1], -0.004, 0.012) * (q[:, 0] > 0.655)
    near = np.where(z < limit, z * THIN, z - limit * (1 - THIN) - 0.0035)
    p[:, 2] = np.where(below > 0, np.sign(q[:, 2]) * (z * (1 - below) + near * below), p[:, 2])
    steel = q.copy(); steel[:, 2] *= THIN

    lay = lambda v: socket(turned(v, -np.arctan(0.275)), hand, SCALE, (1, -1))
    hand = turned(np.array([[-0.155, 0.122, -0.003]]), -np.arctan(0.275))[0]
    high_blade = piece('high Glow', d, blade, lay(steel)); largest(high_blade)
    # Made anew, whole under the bone and on into the haft.
    root = lambda x, y: (x < 0.80) & (y > 0.24) & (y < 0.355 + 0.476 * (x - 0.695)) & (x > 0.714 + 0.37 * np.maximum(0.335 - y, 0))
    low_blade = plate('blade', d, blade, root, lambda v: lay(v * (1, 1, THIN)), 0.018)
    high = piece('high', d, ~blade, lay(p)); largest(high); skirt(high, lambda v: v * (0.15, 1, 1))
    low = reduce(high, 4300, 'rest')
    finish('necromancer-scythe', d, [(high, low, 0.006), (high_blade, low_blade, 0.006)], {'blade': None}, out, work)


def bell_staff(raw, out, work):
    """The Tidesinger's: the hook opens to +Z. The bell hung to the staff's side; off its hook it goes, a quarter turn, and
    onto the hook's crown, where it hangs straight down inside the curl. The hook's bare belt gets its neighbour's wood."""
    SCALE = 0.92
    d = Dense(raw)
    at, q = d.middle, d.co
    bell = (at[:, 1] > -0.045) & (at[:, 1] < 0.162) & (at[:, 0] > 0.57) & (at[:, 0] < 0.762) & ((at[:, 1] < 0.135) | (np.abs(at[:, 0] - 0.665) < 0.03))
    rope = (at[:, 0] > 0.6485) & (at[:, 0] < 0.698) & (at[:, 1] > 0.12)
    belt = (at[:, 0] > 0.645) & (at[:, 0] < 0.7015) & (at[:, 1] > 0.12)
    line = resample([(x, y, -0.0145) for x, y in (
        (-1.0, -.138), (-.82, -.138), (-.64, -.134), (-.52, -.126), (-.40, -.114), (-.28, -.107), (-.16, -.099), (-.04, -.104),
        (.08, -.118), (.20, -.121), (.32, -.119), (.44, -.107), (.56, -.112), (.68, -.120), (.80, -.125), (.90, -.125))])
    x = line[:, 0]
    # The rope as thick as the wood beside it, less where the hand is; its bare band there less so.
    hold = np.abs(x - .275)
    f = 1 - 0.26 * smooth(x, .146, .158) * (1 - smooth(x, .385, .43)) - 0.18 * (1 - smooth(hold, .05, .10)) + 0.12 * (1 - smooth(hold, .014, .03))
    p = q.copy()
    shaft = (q[:, 1] < -0.03) | (q[:, 0] > 0.75)
    p[shaft] = slim(q[shaft], line, f, 0.056)

    # The bell and its rope: from round the hook's end to round its crown, which is thicker.
    was, now = np.array([0.673, 0.202, -0.010]), np.array([0.881, 0.018, -0.016])
    r = turned(q - was, -np.pi / 2)
    r[:, 0] += np.clip(r[:, 0] / 0.02, -1, 1) * 0.022
    r[:, 2] += np.clip(r[:, 2] / 0.02, -1, 1) * 0.009 * (1 - smooth(-r[:, 0], 0.045, 0.085))
    hung = r + now

    # The wood under the rope: the next stretch of the hook, laid over the bare belt.
    wood = (at[:, 0] > 0.703) & (at[:, 0] < 0.757) & (at[:, 1] > 0.14)
    u = (q[:, 0] - 0.703) / 0.054
    middle = lambda k, a, b: a + (b - a) * k
    patch = np.stack([0.640 + u * 0.066,
                      middle(u, .1985, .200) + (q[:, 1] - middle(u, .200, .192)) * middle(u, .0320, .0335) / middle(u, .0330, .0360),
                      middle(u, -.009, -.014) + (q[:, 2] + .0145) * middle(u, .0345, .0405) / .0415], 1)
    hand = np.array([0.275, -0.1195, -0.0145])
    lay = lambda v: socket(v, hand, SCALE, (1, 1))
    high = piece('high', d, ~(bell | belt), lay(p)); low_from = piece('whole', d, ~(bell | belt), lay(p)); bridge(low_from)
    more = piece('patch', d, wood, lay(patch)); join([high, more], 'high')
    high_bell = piece('high Glow', d, bell | rope, lay(hung)); close(high_bell)
    low = reduce(low_from, 3700, 'rest'); low_bell = reduce(high_bell, 1400, 'bell')
    low_from.hide_render = True
    edge = (0.015 - hand[1]) * SCALE
    cut(low, (0, 0, edge), (0, 0, 1))
    finish('tidesinger-bell-staff', d, [(high, low, 0.006), (high_bell, low_bell, 0.005)],
           {'bell': None, 'rest': lambda c: (c[:, 2] > edge) & (c[:, 1] > 0.2)}, out, work)


def crook(raw, out, work):
    """The Wildkeeper's: the curl opens to +Z. Drawn in along its line in the leather. The model's curl, as large as the
    concept's, was too large in the game (the user, 2026-12-27): from the bend on it is drawn together by HEAD about that
    bend, its wood by WOOD only, so that it stays a stout piece of the same shaft."""
    SCALE, HEAD, WOOD = 0.84, 0.68, 0.76
    d = Dense(raw)
    line = resample([(x, y, 0.0) for x, y in (
        (-1.0, .019), (-.88, .018), (-.76, .008), (-.66, .0), (-.58, .010), (-.46, .015), (-.34, .010), (-.22, .010), (-.10, .009),
        (.02, .008), (.12, .004), (.22, .014), (.30, .0), (.38, -.075), (.45, -.165), (.53, -.225), (.64, -.256), (.75, -.232),
        (.83, -.155), (.873, -.05), (.878, .06), (.845, .16), (.76, .24), (.65, .266), (.55, .242), (.49, .195), (.46, .15))], 400)
    k = np.arange(len(line))
    x = np.where(k < np.argmax(line[:, 1] < -0.12), line[:, 0], 1.0)              # past the shoulder: all curl
    # Slowly to the leather's ends, and there on to the hand; leather and cords stand off the core as in the model.
    hold = np.abs(x + .24)
    f = 0.95 - 0.17 * (1 - smooth(hold, .15, .52)) - 0.29 * (1 - smooth(hold, .055, .17))
    p = slim(d.co, line, f, 0.055 + 0.03 * smooth(x, 0, .3))
    q = d.co[:, 0]
    p = keep_relief(p, d.co, line, f, smooth(q, -.405, -.39) * (1 - smooth(q, -.085, -.07)))
    # The smaller curl: its line drawn together, and what lies round the line set round the new one.
    bend = np.array([0.30, 0.0, 0.0])
    middle, along = nearest(d.co, line)
    past = along > np.argmin(np.linalg.norm(line - bend, axis=1))
    run = np.linalg.norm(middle - bend, axis=1)
    small = lambda v: bend + (v - bend) * HEAD
    stout = 1 - (1 - WOOD) * smooth(run, 0, 0.30)
    p[past] = (small(middle) + (p - middle) * stout[:, None])[past]
    p = tufts(p, d, d.tint[:, 1] > 1.02 * d.tint[:, 0], 0.004)
    hand = np.array([-0.24, 0.010, 0.0])
    lay = lambda v: socket(v, hand, SCALE, (1, 1))
    high = piece('high', d, np.ones(len(d.tri), bool), lay(p))
    low = reduce(high, 4720, 'rest')
    # The curl begins past the amber.
    foot, way = lay(small(np.array([[0.462, -0.178, 0.0]])))[0], np.array([0, 0.70, -0.71])
    cut(low, foot, way)
    lit = lambda c: ((c - foot) @ way > 0) | ((c[:, 2] > 0.065) & (c[:, 1] > 0.499))
    finish('wildkeeper-crook', d, [(high, low, 0.006)], {'rest': lit}, out, work)


def vial_cane(raw, out, work):
    """The Plague Doctor's: round about its own line, so each stretch is drawn in by a number."""
    SCALE = 0.58
    d = Dense(raw)
    p, x = d.co.copy(), d.co[:, 0]
    # The shaft, its ring, the leather, the collar, the vial: each keeps its own straight sides.
    # The vial is drawn in the most: the concept's is two and a half shafts wide, the model's was three and a quarter.
    f = np.select([x < .2105, x < .238, x < .498, x < .5168], [1, .90, .635, .70], .76)
    p[:, 1:] *= f[:, None]
    lay = lambda v: socket(v, np.array([0.355, 0, 0]), SCALE, (1, 1))
    high = piece('high', d, np.ones(len(d.tri), bool), lay(p))
    low = reduce(high, 4750, 'rest')
    edge = (0.516 - 0.355) * SCALE
    cut(low, (0, edge, 0), (0, 1, 0))
    finish('plaguedoctor-vial-cane', d, [(high, low, 0.004)], {'rest': lambda c: c[:, 1] > edge}, out, work)


def needle(raw, out, work):
    """The Bloodbinder's: point up, eye below the hand. The loose loop of cord went over the hand: a short stiff one, tied
    through the eye, takes its place. The eye is made whole from its one clean quarter."""
    SCALE = 0.62
    d = Dense(raw)
    at, t = d.middle, d.tint
    red = (t[:, 0] > 2.2 * t[:, 1]) & (t[:, 0] > 0.05)
    x = at[:, 0]
    # The loop's roots spoilt both ends of the winding and the steel beside them: each piece is taken where it is clean, and
    # drawn out along the needle to where it ends.
    blade, eye, winding = x < 0.185, (x > 0.615) & ~red, (x > 0.250) & (x < 0.553) & (at[:, 1] < -0.0165)
    line = np.array([(-.96, -.054), (-.88, -.055), (-.76, -.062), (-.64, -.068), (-.52, -.076), (-.40, -.083), (-.28, -.083),
                     (-.16, -.078), (-.04, -.073), (.08, -.070), (.20, -.070), (.40, -.068), (.58, -.073), (1, -.073)])
    CENTRE = 0.0055

    hand = np.array([0.36, -0.068, CENTRE])

    def lay(v, wide, thick, x=None):
        """Drawn in across and through; `x`: where along the line it comes to lie."""
        y = np.interp(v[:, 0], line[:, 0], line[:, 1])
        return socket(np.stack([v[:, 0] if x is None else x, y + (v[:, 1] - y) * wide, CENTRE + (v[:, 2] - CENTRE) * thick], 1),
                      hand, SCALE, (-1, 1))
    q = d.co
    high = piece('high', d, winding, lay(q, 0.74, 0.74, 0.2215 + (q[:, 0] - 0.250) * 1.2)); largest(high); close(high)
    high_blade = piece('high Glow', d, blade, lay(q, 0.88, 0.50, q[:, 0] + 0.055 * smooth(q[:, 0], .06, .185))); largest(high_blade); close(high_blade)
    high_eye = piece('high eye', d, eye, lay(q, 0.92, 0.65, q[:, 0] - 0.040 * (1 - smooth(q[:, 0], .615, .74))))
    mirror(high_eye, lay(np.array([[0.8, -0.073, CENTRE]]), 1, 1)[0], ((0, -1), (2, 1))); largest(high_eye); close(high_eye)
    # From the winding's end out, back round the eye's rim, a knot, and a loose end; all below the hand.
    loop = np.array([(0, -.126, .014), (.004, -.142, .034), (.007, -.172, .062), (.007, -.212, .076), (.004, -.252, .070), (.002, -.284, .050),
                     (.014, -.296, .032), (.021, -.299, .020), (.012, -.301, .007), (-.008, -.303, .005), (-.021, -.305, .018), (-.013, -.308, .034),
                     (0, -.312, .044), (.004, -.326, .060), (.005, -.348, .073), (.002, -.372, .078)])
    high_cord, low_cord = cord('cord', d, winding & red, loop, 0.0062, lambda v: lay(v, 1, 1), ((.76, 0.0125), (.985, 0.0095)))
    low, low_blade, low_eye = reduce(high, 2470, 'rest'), reduce(high_blade, 1300, 'blade'), reduce(high_eye, 1000, 'eye')
    finish('bloodbinder-needle', d, [(high, low, 0.004), (high_blade, low_blade, 0.003), (high_eye, low_eye, 0.003), (high_cord, low_cord, 0.005)],
           {'blade': None}, out, work)


def split_staff(raw, out, work):
    """The Riftcaller's: two blades side by side across Z, the gap between them open. The blades were slabs 40 mm thick: they
    are a piece of their own, thinned, and the copper clasps lie down onto them."""
    SCALE, THIN, FLAT = 0.95, 0.33, 0.66
    d = Dense(raw)
    at, t, q = d.middle, d.tint, d.co
    lip = lambda v: np.interp(np.abs(v[:, 1]), [0, .025, .05, .075, .10, .12], [-.162, -.151, -.138, -.121, -.104, -.095])
    copper = t[:, 0] > 1.25 * t[:, 2]
    blade = (at[:, 0] < lip(at)) & ((np.abs(at[:, 2]) < 0.0218) | ~copper & (at[:, 0] < lip(at) - 0.004)) & ~(copper & (at[:, 0] > -0.13) & (np.abs(at[:, 1]) > 0.08))
    p, x = q.copy(), q[:, 0]
    wound = smooth(x, .02, .22) * (1 - smooth(x, .38, .62))
    p[:, 1] *= 1 - 0.03 * smooth(x, -.06, .13) - 0.23 * wound
    deep = FLAT + (0.95 - FLAT) * smooth(x, -.03, .12) - 0.04 * wound
    z = np.abs(q[:, 2])
    wood = np.where(x > -.03, z * deep, np.where(z < .0235, z * FLAT, z - .0235 * (1 - FLAT)))
    steel = np.where(z < .021, z * THIN, z - .021 * (1 - THIN) - .0008)
    on = smooth(lip(q) - x, -.014, 0)
    p[:, 2] = np.sign(q[:, 2]) * (wood * (1 - on) + steel * on)
    thin = q.copy(); thin[:, 2] *= THIN
    lay = lambda v: socket(v, np.array([0.30, 0, 0]), SCALE, (-1, 1))
    high_blade = piece('high Glow', d, blade, lay(thin)); largest(high_blade, 2)
    root = lambda x, y: (x > np.interp(np.abs(y), [0, .09], [-.163, -.112])) & (x < -.085) & (np.abs(y) < .088)
    low_blade = plate('blade', d, blade, root, lambda v: lay(v * (1, 1, THIN)), 0.016)
    high = piece('high', d, ~blade, lay(p)); largest(high)
    low = reduce(high, 3800, 'rest')
    finish('riftcaller-split-staff', d, [(high, low, 0.004), (high_blade, low_blade, 0.006)], {'blade': None}, out, work)


WEAPONS = {'necromancer-scythe': scythe, 'tidesinger-bell-staff': bell_staff, 'wildkeeper-crook': crook,
           'plaguedoctor-vial-cane': vial_cane, 'bloodbinder-needle': needle, 'riftcaller-split-staff': split_staff}
name, *paths = sys.argv[sys.argv.index('--') + 1:]
WEAPONS[name](*[*paths, None][:3])
