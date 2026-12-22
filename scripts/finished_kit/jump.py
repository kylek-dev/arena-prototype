"""The female's jump: straight up and down on the spot she left, arms floating out, the right leg curling (ADR 0175).

One movement in two parts. `flight(u)` is the whole time in the air, 0 leaving the ground to 1 touching it; `landing(t)`
the seconds after. Both begin and end in the pose she stands in, idle or with daggers drawn, and her feet come down where
they left and stay there. The height is the game's, which lifts her at once; for her push-off the clip holds the body back
from it (`held_back`) and lets it catch up. Posed as code, with the user in Blender on 2026-12-22; nothing captured.

    python jump.py            # then dagger_run.py, which writes those of the other stances

Replaces the values of `Jump_Start` and `Jump_Land` in the kit, from the stance with a weapon in the hands, `Idle`."""
import numpy as np

from backpedal import about, ease
from dagger_run import Rotation, between, cast, poses, unit

STARTS, LANDS = 41, 39                                      # keys, 30 to a second of clip; the game sets the pace
LANDING = .5                                                # seconds
SPEED, GRAVITY = 240, 20                                    # the rules' jump, millimetres and ticks (arena.rs)
AIR = (2 * SPEED // GRAVITY + 1) / 30                       # seconds in the air
# Where the arms float to, as the feet touch: outward, up, ahead. The forearm follows the upper arm, the hand the forearm.
UPPER, FORE = (.93, -.22, -.12), (.62, -.02, .74)
LAG, DRAG, OTHER = .045, .09, .025                           # of forearm, hand and the right arm, seconds
FOLD, SHRUG = 26, 9                                         # forearm lifted on the way up; shoulders (degrees)
LIMP = 1.7                                                  # how much of its drag the wrist shows
THIGH, KNEE = 14, 68                                        # right leg at its most curled, degrees
TOES, TOUCH = 34, 14                                        # feet pointed down in the air and as they touch, degrees
CROUCH, LEAN, OFF = .24, 9, .055                            # before she leaves: of DIP, degrees, seconds
DIP, BACK = .27, .10                                       # how far the hips give on landing, metres
CHEST, NECK, HEAD = 25, 20, 14                               # forward on landing, degrees


def ramp(t, a, b):
    return ease(np.clip((t - a) / (b - a), 0, 1))


def bump(t, a, top, b):
    return ramp(t, a, top) * (1 - ramp(t, top, b))


def afloat(t):
    """How far the arms have floated up, `t` seconds after the jump: all the while she is in the air, then they fall."""
    x = np.clip(t / AIR, 0, 1)
    return (.5 * x + .5 * (1 - (1 - x) ** 2.4)) * (1 - ramp(t, AIR, AIR + .26)) + .16 * bump(t, AIR + .06, AIR + .22, AIR + .42)


def height(t):
    """How high the rules have her `t` seconds after she jumps, metres."""
    ticks = np.arange(round(AIR * 30) + 1)
    return np.interp(t * 30, ticks, np.maximum(ticks * SPEED - GRAVITY * ticks * (ticks - 1) / 2, 0)) / 1000


def held_back(t):
    """How far below that she is drawn: she pushes off first."""
    return height(t) * (1 - ramp(t, OFF * .7, OFF + .17))


def flight(u):
    """How each part stands at `u` of the flight."""
    t = u * AIR
    push = bump(t, -.02, OFF, OFF + .09)
    hang = ramp(t, OFF + .02, OFF + .20) * (1 - ramp(u, .66, 1))
    return dict(time=t, sink=held_back(t), hang=hang, curl=ramp(u, .12, .50) * (1 - ramp(u, .58, .95)),
                toes=TOES * np.maximum(hang, bump(t, OFF, OFF + .07, OFF + .3)) + TOUCH * ramp(u, .7, 1), dip=CROUCH * push,
                chest=LEAN * push - 5 * bump(t, OFF + .03, .32, .8), neck=-3 * bump(u, .1, .4, .8), head=5 * bump(u, .5, .85, 1.3))


def landing(t):
    """The same `t` seconds after the feet touch."""
    jerk = bump(t, .02, .13, .36) - .12 * bump(t, .28, .38, .5)
    return dict(time=AIR + t, sink=0, hang=0, curl=0,
                toes=TOUCH * (1 - ramp(t, 0, .07)), dip=bump(t, -.03, .10, .42), chest=CHEST * bump(t, -.01, .12, .44),
                neck=NECK * jerk, head=HEAD * jerk + 5 * bump(1, .5, .85, 1.3) * (1 - ramp(t, 0, .1)))


def posed(kit, stance, s, holds=None):
    """`stance` moved as `s` says. `holds`: the turn the game gives each hand round its weapon, which is left out."""
    at = kit.index
    turn = lambda m: Rotation.from_matrix(m[:3, :3])  # noqa: E731
    own = {i: turn(stance[i]) if kit.parent.get(i) is None else turn(np.linalg.inv(stance[kit.parent[i]]) @ stance[i]) for i in kit.order}
    lean = {'pelvis': s['chest'] * .5, 'spine_01': s['chest'] * .65, 'spine_02': s['chest'] * .85, 'spine_03': s['chest'],
            'neck_01': s['chest'] * .6 + s['neck'], 'Head': s['chest'] * .3 + s['head']}
    def arm(side, t):
        """The upper arm's and the forearm's turn at a time."""
        upper, fore, hand = (at[f'{j}_{side}'] for j in ('upperarm', 'lowerarm', 'hand'))
        sign, t = (1, t) if side == 'l' else (-1, t - OTHER)
        a, b, c = (stance[k][:3, 3] for k in (upper, fore, hand))
        most = 1 if side == 'l' else .92
        up = between(b - a, np.array(UPPER) * [sign, 1, 1]).as_rotvec() * afloat(t) * most
        out = between(c - b, np.array(FORE) * [sign, 1, 1]).as_rotvec() * afloat(t - LAG) * most
        fold = about('x', -FOLD * bump(t, 0, .45 * AIR, AIR + .1))
        return Rotation.from_rotvec(up) * turn(stance[upper]), fold * Rotation.from_rotvec(out) * turn(stance[fore])
    arms = {}
    for side in 'lr':
        upper, fore = arm(side, s['time'])
        before = arm(side, s['time'] - DRAG)[1]
        drag = (before * fore.inv()).as_rotvec() * LIMP * (.35 if holds else 1)
        arms[side] = upper, fore, Rotation.from_rotvec(drag) * fore * own[at[f'hand_{side}']]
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
        up, bent = THIGH * curl + 5, KNEE * curl + 13
        down = lambda deg: np.array([sign * .05, -np.cos(np.radians(deg)), np.sin(np.radians(deg))])  # noqa: E731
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
        pole = unit(out) + np.array([0, 0, .6])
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


def main():
    from side_run import replace
    kit = cast.Kit('female')
    start, land = clips(kit, poses(kit, 'Idle')[0])
    replace(kit, {'Jump_Start': start, 'Jump_Land': land}, closed=False)
    print(f'{kit.id}: Jump_Start and Jump_Land, {len(start)} and {len(land)} poses')


if __name__ == '__main__':
    main()
