"""The female's jump: straight up and down on the spot she left, arms floating out, the right leg curling (ADR 0175).

One movement in two parts. `flight(u)` is the whole time in the air, 0 leaving the ground to 1 touching it; `landing(t)`
the seconds after. Both begin and end in the pose she stands in, idle or with daggers drawn, and her feet come down where
they left and stay there. The height is the game's, which lifts her at once; for her push-off the clip holds the body back
from it (`held_back`) and lets it catch up. Posed as code, with the user in Blender on 2026-12-22; nothing captured.

    python jump.py            # then dagger_run.py, which writes those of the other stances

`falling(u)` is a loop for a longer fall than a jump's: the top of the jump, floating. `flight` holds the same pose at
`HOLD` of character_animation.rs, where the game goes into the loop and out of it.

Replaces the values of `Jump_Start`, `Jump_Land` and `Jump` (the loop) in the kit, from the stance with a weapon in the
hands, `Idle`."""
import numpy as np
from scipy.interpolate import PchipInterpolator

from backpedal import about, ease
from dagger_run import Rotation, between, cast, poses, unit

STARTS, LANDS = 41, 39                                      # keys, 30 to a second of clip; the game sets the pace
LANDING = .80                                               # seconds
SPEED, GRAVITY = 240, 20                                    # the rules' jump, millimetres and ticks (arena/movement.rs)
AIR = (2 * SPEED // GRAVITY + 1) / 30                       # seconds in the air
TOP = .54                                                   # when her arms are up, seconds: past the highest point, 0.42
FALL = 2.5                                                  # seconds of the loop of a long fall
# Where the arms point, by seconds: outward, up, ahead. None: as she stands. Drawn in a little as she pushes off, then
# rising to the user's drawing of the top of the jump: upper arms out at the shoulders' height, forearms up. They fall the
# moment her feet touch, and hang by her sides before she begins to stand up; as she bounces they swing a little.
UPPER = ((0, None), (.10, (.27, -.94, -.20)), (.22, (.48, -.87, -.08)), (.38, (.80, -.59, .04)), (TOP, (.985, -.14, .08)), (AIR, (.985, -.12, .06)),
         (AIR + .09, (.72, -.69, .05)), (AIR + .19, (.38, -.92, -.02)), (AIR + .36, (.36, -.93, -.12)), (AIR + .50, (.34, -.94, .01)),
         (AIR + .70, None))
FORE = ((0, None), (.10, (.19, -.92, .34)), (.22, (.50, -.67, .55)), (.32, (.74, -.21, .64)), (.42, (.74, .42, .52)), (TOP, (.36, .91, .20)),
        (AIR, (.38, .91, .17)), (AIR + .10, (.72, -.17, .66)), (AIR + .21, (.40, -.90, .20)), (AIR + .38, (.30, -.95, .12)),
        (AIR + .53, (.20, -.93, .30)), (AIR + .73, None))
HAND = ((0, 0), (.10, 3), (.36, -14), (.62, -6), (AIR, 14), (AIR + .11, 26), (AIR + .25, -16),
        (AIR + .42, 8), (AIR + .58, -5), (AIR + .76, 0))    # degrees the hand is lifted from the forearm's line
# In the air her palms turn to the front, thumbs up, so that what she holds stands upright: when, by seconds, and how
# much of that turn the forearm takes, for the wrist not to be wrung. The upper arm turns until the elbow bends the way it
# does, all but the rest of `HINGE`.
FRONT = ((0, 0), (.09, 0), (.30, .45), (TOP - .04, 1), (AIR, 1), (AIR + .20, .16), (AIR + .32, .12), (AIR + .55, 0))   # the last of it keeps a blade off her leg
ROLLS, HINGE = .55, .75
BLADE = np.array([.241, .128, .962])                        # along a held blade in the left hand (weapon_hold.py), mirrored in x
# Held loosely it trails the rising hand, then leans in over her head, once and slowly: degrees outward and ahead, by seconds.
DRIFT = ((0, (0, 0)), (.28, (4, -6)), (TOP, (-26, 3)), (AIR, (-29, 5)), (AIR + .35, (0, 0)))
OTHER, LESS = .04, .95                                      # the right arm is later (seconds) and goes less far
# How far the hips are down after landing, of DIP: deep at once, then she pops up past where she stands and bounces once.
SPRING = ((0, 0), (.12, 1), (.17, .97), (.39, -.055), (.52, .085), (.65, -.012), (.76, 0))
SHRUG = 2                                                   # shoulders, degrees: more, and raised arms, stretch the chest
THIGH, KNEE = 9, 34                                         # right leg at its most curled, degrees
APART = .06, .15                                            # how far out the left and the right leg hang
TOES, TOUCH = 34, 14                                        # feet pointed down in the air and as they touch, degrees
# Before she leaves: the knees bend, then drive her up until they are straight and she is on her toes, and only then do
# her feet leave the ground. By seconds, of CROUCH, itself of DIP; LEAN and TIPTOE in degrees.
PUSH = ((0, 0), (.07, 1), (.135, -.58), (.27, 0))
CROUCH, LEAN, TIPTOE, OFF = .46, 16, 34, .115
DIP, BACK, HEELS = .38, .09, 26                              # how far the hips give on landing, metres; heels lifted, degrees
CHEST, NECK, HEAD = 76, 4, 6                                 # forward on landing, degrees


def ramp(t, a, b):
    return ease(np.clip((t - a) / (b - a), 0, 1))


def bump(t, a, top, b):
    return ramp(t, a, top) * (1 - ramp(t, top, b))


def afloat(t):
    """How far the arms have floated up, `t` seconds after the jump: all the while she is in the air, then they fall."""
    return ramp(t, .05, TOP) * (1 - ramp(t, AIR, AIR + .26)) + .16 * bump(t, AIR + .06, AIR + .22, AIR + .42)


def keyed(keys, t):
    """The value of `keys` at `t`, smoothly and never past a key."""
    return PchipInterpolator([k for k, _ in keys], [v for _, v in keys])(np.clip(t, 0, keys[-1][0]))


def frame(along, over):
    """The turn that takes y along `along` and z as near `over` as may be."""
    y = unit(np.array(along, float))
    z = np.array(over, float)
    z = unit(z - y * (z @ y))
    return Rotation.from_matrix(np.stack([np.cross(y, z), y, z], 1))


def height(t):
    """How high the rules have her `t` seconds after she jumps, metres."""
    ticks = np.arange(round(AIR * 30) + 1)
    return np.interp(t * 30, ticks, np.maximum(ticks * SPEED - GRAVITY * ticks * (ticks - 1) / 2, 0)) / 1000


def held_back(t):
    """How far below that she is drawn: she pushes off first."""
    return height(t) * (1 - ramp(t, OFF - .03, OFF + .215))


def flight(u):
    """How each part stands at `u` of the flight."""
    t = u * AIR
    push = float(keyed(PUSH, t))
    hang = ramp(t, OFF + .04, OFF + .20) * (1 - ramp(u, .66, 1))
    toes = np.maximum(TOES * hang, TIPTOE * bump(t, .06, .135, .40))
    return dict(time=t, sink=held_back(t), hang=hang, curl=ramp(u, .16, .52) * (1 - ramp(u, .55, .90)),
                toes=toes + TOUCH * ramp(u, .7, 1), dip=CROUCH * push,
                chest=LEAN * max(push, 0) - 5 * bump(t, OFF + .02, .32, .8), neck=-3 * bump(u, .1, .4, .8), head=5 * bump(u, .5, .85, 1.3))


def landing(t):
    """The same `t` seconds after the feet touch."""
    jerk = bump(t, .02, .13, .38) - .12 * bump(t, .34, .46, .6)
    deep = float(keyed(SPRING, t)) if t > .12 else 1 - (1 - t / .12) ** 2   # the fall goes on into it
    pop = bump(t, .30, .39, .50)
    return dict(time=AIR + t, sink=0, hang=0, curl=0,
                toes=TOUCH * (1 - ramp(t, 0, .07)) + HEELS * deep ** 2 + 9 * pop, dip=deep, chest=CHEST * bump(t, -.02, .13, .42) + 4 * bump(t, .42, .53, .72),
                neck=NECK * jerk, head=HEAD * jerk + 5 * bump(1, .5, .85, 1.3) * (1 - ramp(t, 0, .1)))


def falling(u):
    """The same at `u` of the loop of a long fall: the top of the jump, floating slowly."""
    wave = lambda n, begins: np.sin(2 * np.pi * (n * u + begins))  # noqa: E731
    return dict(time=.66, sink=0, hang=1, curl=.35 + .20 * wave(1, .1), toes=TOES + 4 * wave(1, .6), dip=0, chest=2 + 1.5 * wave(1, .3), neck=0, head=3 - 1.5 * wave(1, .2),
                bob={'l': (.13 * wave(1, 0), .09 * wave(1, -.12)), 'r': (.13 * wave(1, -.22), .09 * wave(1, -.34))},
                blade={'l': 7 * wave(1, -.2), 'r': 7 * wave(1, -.42)}, swing={'l': 6 * wave(1, .15), 'r': 0})


def posed(kit, stance, s, holds=None):
    """`stance` moved as `s` says. `holds`: the turn the game gives each hand round its weapon, which is left out."""
    at = kit.index
    turn = lambda m: Rotation.from_matrix(m[:3, :3])  # noqa: E731
    own = {i: turn(stance[i]) if kit.parent.get(i) is None else turn(np.linalg.inv(stance[kit.parent[i]]) @ stance[i]) for i in kit.order}
    lean = {'pelvis': s['chest'] * .5, 'spine_01': s['chest'] * .65, 'spine_02': s['chest'] * .85, 'spine_03': s['chest'],
            'neck_01': s['chest'] * .6 + s['neck'], 'Head': s['chest'] * .3 + s['head']}
    def arm(side, t):
        """The upper arm's, the forearm's and the hand's turn at a time."""
        upper, fore, hand = (at[f'{j}_{side}'] for j in ('upperarm', 'lowerarm', 'hand'))
        sign, t = (1, t) if side == 'l' else (-1, t - OTHER * (1 - .7 * ramp(t, AIR - .25, AIR)))   # they land together
        a, b, c = (stance[k][:3, 3] for k in (upper, fore, hand))
        most = 1 if side == 'l' else LESS
        grip = own[hand] * Rotation.from_quat(holds[side]['hand']) if holds else own[hand]   # as the game shows it

        bob = s.get('bob', {}).get(side, (0, 0))

        def pointed(own, keys, bob):
            own = unit(own)
            keys = [(k, own if v is None else unit(own * (1 - most) + unit(np.array(v) * [sign, 1, 1]) * most)) for k, v in keys]
            return between(own, unit(keyed(keys, t)) + [0, bob, 0])
        up, out = pointed(b - a, UPPER, bob[0]), pointed(c - b, FORE, bob[1])
        way = out.apply(unit(c - b))
        hinge = unit(np.cross(way, [sign * .3, 1, -.3]))    # lifts the hand, whichever way the forearm points
        lift = Rotation.from_rotvec(hinge * np.radians(keyed(HAND, t)) * most * (.35 if holds else 1))
        front = float(keyed(FRONT, t))
        plain = out * turn(stance[fore])
        loose = lift * plain * grip
        # the hand with the blade upright and the fingers outward, the palm so to the front
        blade = BLADE * [sign, 1, 1]
        fingers = np.array([0, 1, 0]) - blade * blade[1]
        upright = frame([0, 1, 0], [sign, 0, .12]) * frame(blade, fingers).inv()
        outward, ahead = np.radians(keyed(DRIFT, t) + [s.get('blade', {}).get(side, 0), 0])
        upright = Rotation.from_rotvec([ahead, 0, -sign * outward]) * upright
        # how far that is rolled about the forearm, thumb first forward and then up
        r = (upright * (plain * grip).inv()).as_quat()
        roll = np.degrees(2 * np.arctan2(r[:3] @ way, r[3])) * -sign
        roll = (roll + 60) % 360 - 60
        about_arm = lambda axis, share: Rotation.from_rotvec(unit(axis) * np.radians(-sign * roll * share * front))  # noqa: E731
        rolled = about_arm(way, 1) * loose
        rest = (upright * (Rotation.from_rotvec(way * np.radians(-sign * roll)) * plain * grip).inv()).as_rotvec()
        settled = Rotation.from_rotvec(rest) * Rotation.from_rotvec(way * np.radians(-sign * roll * front)) * plain * grip
        steady = Rotation.from_rotvec((settled * rolled.inv()).as_rotvec() * front) * rolled
        # where the forearm lies round the upper arm, against where a plain bend takes it
        raised, axis = up * turn(stance[upper]), up.apply(unit(b - a))
        bend = kit.rest_world[hand][:3, 3] - kit.rest_world[fore][:3, 3]
        plainly = (raised * turn(kit.rest_world[upper]).inv()).apply(bend)
        flat = lambda v: unit(v - axis * (v @ axis))  # noqa: E731
        aside = np.arctan2(np.cross(flat(plainly), flat(way)) @ axis, flat(plainly) @ flat(way))
        return (Rotation.from_rotvec(axis * aside * HINGE * front) * raised, about_arm(way, ROLLS) * plain, steady)
    arms = {}
    for side in 'lr':
        arms[side] = arm(side, s['time'])
    pose, q = {}, {}

    def put(i):
        p, m = kit.parent.get(i), np.eye(4)
        m[:3, 3] = stance[i][:3, 3] if p is None else (pose[p] @ np.linalg.inv(stance[p]) @ stance[i])[:3, 3]
        if i == at['pelvis']:
            m[:3, 3] = stance[i][:3, 3] - [0, DIP * s['dip'], BACK * s['dip']]
        m[:3, :3] = (q[i] if i in q else own[i] if p is None else turn(pose[p]) * own[i]).as_matrix()
        pose[i] = m
    for i in kit.order:
        name = kit.name[i]
        sign = 1 if name.endswith('_l') else -1
        if name in lean:
            q[i] = about('x', lean[name]) * turn(stance[i])
        put(i)
        if name.startswith('clavicle'):
            q[i] = about('z', sign * SHRUG * afloat(s['time'] + .06)) * turn(pose[i])
        elif name[:-2] in ('upperarm', 'lowerarm', 'hand'):
            # leaning, she takes them with her
            q[i] = about('x', s['chest'] * .4) * arms[name[-1]][('upperarm', 'lowerarm', 'hand').index(name[:-2])]
            if holds and name.startswith('hand'):
                q[i] = q[i] * Rotation.from_quat(holds[name[-1]]['hand']).inv()
        put(i)
    for side, sign in (('l', 1), ('r', -1)):
        thigh, calf, foot, toes = (at[f'{j}_{side}'] for j in ('thigh', 'calf', 'foot', 'ball'))
        hip = pose[thigh][:3, 3]
        a, b = (np.linalg.norm(kit.rest[j][:3, 3]) for j in (calf, foot))
        curl = s['curl'] if side == 'r' else 0
        up, bent = THIGH * curl + 5 + s.get('swing', {}).get(side, 0), KNEE * curl + 13
        down = lambda deg: np.array([sign * APART[side == 'r'], -np.cos(np.radians(deg)), np.sin(np.radians(deg))])  # noqa: E731
        free = hip + a * down(up) + b * down(up - bent)
        pitch = s['toes'] + (bent - up - 8) * s['hang'] * (curl > 0)
        q[foot] = about('x', pitch) * turn(stance[foot])
        q[toes] = about('x', pitch * (.5 + .5 * s['hang'])) * turn(stance[toes])
        # on the ground the ball of the foot stays where it stood
        planted = stance[toes][:3, 3] - q[foot].apply(turn(stance[foot]).inv().apply(stance[toes][:3, 3] - stance[foot][:3, 3]))
        reach = planted * (1 - s['hang']) + free * s['hang'] - hip
        n = min(np.linalg.norm(reach), (a + b) * .997)
        reach = unit(reach)
        along = (a * a - b * b + n * n) / (2 * n)
        out = stance[calf][:3, 3] - (stance[thigh][:3, 3] + stance[foot][:3, 3]) / 2
        pole = unit(out) + np.array([0, 0, .6]) * max(s['hang'], min(abs(s['dip']) / .3, 1))   # standing, as she stands
        pole = unit(pole - reach * (pole @ reach))
        knee = hip + reach * along + pole * np.sqrt(max(a * a - along * along, 0))
        q[thigh] = between(stance[calf][:3, 3] - stance[thigh][:3, 3], knee - hip) * turn(stance[thigh])
        q[calf] = between(stance[foot][:3, 3] - stance[calf][:3, 3], hip + reach * n - knee) * turn(stance[calf])
    for i in kit.order:
        put(i)
    for i in kit.order:
        if kit.parent.get(i) is not None:
            pose[i][1, 3] -= s['sink']
    return pose


def clips(kit, stance, holds=None):
    """The poses of `Jump_Start` and `Jump_Land` from a stance, as many as the kit's own have."""
    return ([posed(kit, stance, flight(u), holds) for u in np.linspace(0, 1, STARTS)],
            [posed(kit, stance, landing(t), holds) for t in np.linspace(0, LANDING, LANDS)])


def fall(kit, stance, holds=None):
    """The poses of the loop of a long fall, the last the first again."""
    loop = [posed(kit, stance, falling(u), holds) for u in np.arange(0, 1, 1 / (30 * FALL))]
    return [*loop, loop[0]]


def main():
    from side_run import replace
    kit = cast.Kit('female')
    stance = poses(kit, 'Idle')[0]
    start, land = clips(kit, stance)
    loop = fall(kit, stance)
    replace(kit, {'Jump_Start': start, 'Jump_Land': land, 'Jump': loop}, closed=False)
    print(f'{kit.id}: Jump_Start, Jump_Land and Jump, {len(start)}, {len(land)} and {len(loop)} poses')


if __name__ == '__main__':
    main()
