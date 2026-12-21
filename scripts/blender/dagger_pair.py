"""The human female's second dagger cut, with the left hand, and the way between the two (ADR 0145).

`motion_clips.py` asks `poses` for three clips of it. The right cut is `power_slash.py`'s, as it stands. The left one
comes from the side, out wide at the shoulder and across the target, not as the right one's mirror image: "different
angle" (the user, who accepted it in Blender on 2026-12-20). It is thought of as a right-hand cut on the same body
work, then mirrored.

While blow follows blow there is no guard between them: from `GO` on a cut goes out of its stop straight into the
other hand's hold, one foot back, then the other forward, and is there at `IN`. The last one goes home to the guard.

Times are frames, thirty a blow, as in `power_slash.py`; a pair is sixty long, its blows on 11 and 41.
"""
import math

import numpy as np

import power_slash as ps
from motion_clips import about, between, locals_of, smooth, upright

GO, IN, HOME = 18.0, 35.0, 30.0
curve = ps.curve

# ---- the side cut, as a right-hand one ----
# What of `power_slash`'s body it has otherwise: upright in the wind-up, the weight lower in the stop, and the other
# arm thrown straight back.
BODY = {
    'LEAN': curve((-2, 0), (5, -2), (8, -4), (10, 2), (11, 7), (12.5, 13), (14.5, 11), (20, 10), (32, 0)),
    'COIL': curve((-2, 0), (5, -10), (8.3, -16), (10, -8), (11, 0), (32, 0)),
    'SQUARE': curve((-2, 0), (8.5, 0), (10, 4), (12.5, 10), (20, 10), (32, 0)),
    'FACE': curve((-2, 0), (10.5, 0), (12.5, 14), (20, 14), (32, 0)),
    'DROP': curve((-2, 0), (5, 0.0), (8, 0.005), (10, -0.03), (11, -0.07), (12.5, -0.115), (14.5, -0.10),
                  (20, -0.095), (32, 0)),
    'THROWN_ARM': ((0.72, -0.52, -0.46), (0.66, -0.62, -0.10), (0.42, -0.42, -0.80))}
# Frame; upper arm, forearm and blade in the chest's frame (out to its own side, up, forward); and how far the wrist
# leans the blade along the forearm (degrees). The blade stays well across the forearm: in line with it, its roll
# would mean nothing and flip.
ARM = ((5.0, (0.90, 0.04, -0.36), (0.74, 0.60, -0.30), (0.42, 0.62, -0.66), 0),
       (8.3, (0.88, 0.10, -0.48), (0.76, 0.54, -0.40), (0.45, 0.42, -0.80), 0),
       (9.8, (0.92, 0.10, 0.28), (0.78, 0.30, 0.45), (0.45, 0.75, -0.50), 14),
       (11.0, (0.46, -0.14, 0.88), (0.16, 0.36, 0.92), (0.62, 0.70, -0.30), 18),
       (12.0, (0.16, -0.27, 0.95), (-0.52, 0.32, 0.79), (0.40, 0.88, -0.05), 18),
       (12.8, (0.08, -0.34, 0.94), (-0.82, 0.20, 0.54), (0.15, 0.97, 0.0), 14),
       (20.0, (0.06, -0.38, 0.92), (-0.84, 0.14, 0.52), (0.12, 0.97, 0.0), 10))
ABOVE = {'upperarm_r': 'spine_03', 'lowerarm_r': 'upperarm_r', 'hand_r': 'lowerarm_r'}
# Frames each is ahead of the body: the shoulder leads, the wrist is last.
AHEAD = {'upperarm_r': 0.15, 'lowerarm_r': 0, 'hand_r': -0.2}
# How much of the chest's lean the arm follows, and how far the collarbone goes back and across with it. An arm
# crosses the chest by 85 degrees at most, the rest is the collarbone's and the chest's: more, and the shoulder folds.
LEVEL = 0.35
REACH = curve((-2, -1), (8.3, -1), (11, .6), (12.8, 1), (20, 1), (32, 0))
# Between two cuts: how far ahead of the arms the body is, and for the foot that goes back first and the one that
# steps up then, when it lifts and lands (shares of the way) and how high (m).
EARLY = {'pelvis': .10, 'spine_01': .08, 'spine_02': .06, 'spine_03': .04}
STEPS = ((.02, .52, .05), (.42, .98, .07))


class Pair:
    def __init__(self, kit, flesh, source):
        self.kit, self.slash = kit, ps.Slash(kit, flesh)
        self.loop = self.slash.loop(source)
        self.keys = [(at, self.held(goal, tilt)) for at, *goal, tilt in ARM]
        other = {'l': 'r', 'r': 'l'}
        self.other = {i: kit.index.get(n[:-1] + other[n[-1]], i) if n[-2:] in ('_l', '_r') else i
                      for i, n in kit.name.items()}

    def held(self, goal, tilt):
        """An arm of ARM as turns under its parents, its upper arm rolled no further than a shoulder goes."""
        slash = self.slash
        arm, bone = slash.arm('r', goal), ps.unit(slash.place('lowerarm_r') - slash.place('upperarm_r'))
        points = arm['upperarm_r'] @ bone
        roll = about(bone, points).T @ arm['upperarm_r']
        way = np.array([roll[2, 1] - roll[1, 2], roll[0, 2] - roll[2, 0], roll[1, 0] - roll[0, 1]]) / 2
        roll = math.degrees(math.atan2(way @ bone, (np.trace(roll) - 1) / 2))
        upper = ps.axis(points, math.copysign(min(abs(roll), ps.ROLL), roll) - roll) @ arm['upperarm_r']
        fore = arm['lowerarm_r'] @ ps.unit(slash.place('hand_r') - slash.place('lowerarm_r'))
        hand = ps.axis(ps.unit(np.cross(arm['hand_r'] @ slash.blades['r'], fore)), tilt) @ arm['hand_r']
        return {'upperarm_r': upper, 'lowerarm_r': upper.T @ arm['lowerarm_r'], 'hand_r': arm['lowerarm_r'].T @ hand}

    def arm(self, name, t):
        t = min(max(t, self.keys[0][0]), self.keys[-1][0])
        i = max(k for k in range(len(self.keys) - 1) if self.keys[k][0] <= t)
        (begin, a), (end, b) = self.keys[i:i + 2]
        u = (t - begin) / (end - begin)
        if i in (0, len(self.keys) - 2):
            u = smooth(u)
        return a[name] @ ps.power(a[name].T @ b[name], u)

    def right(self, t):
        return self.slash.powered(self.loop, [t])[0]

    def left(self, t):
        return self.mirrored(self.side(t))

    def side(self, t):
        usual = {k: getattr(ps, k) for k in BODY}
        try:
            for k, v in BODY.items():
                setattr(ps, k, v)
            world = self.right(t)
        finally:
            for k, v in usual.items():
                setattr(ps, k, v)
        slash, reach = self.slash, REACH(t)

        def change(name, m, _, new):
            if name == 'clavicle_r':
                chest = slash.turned(new, 'spine_03')
                m[:3, :3] = (ps.axis(chest @ ps.Y, (26 if reach > 0 else 10) * reach)
                             @ ps.axis(chest @ ps.Z, -12 * max(reach, 0)) @ m[:3, :3])
            if name in ABOVE:
                above = slash.turned(new, ABOVE[name])
                if name == 'upperarm_r':
                    above = upright(above, LEVEL)
                m[:3, :3] = above @ self.arm(name, t + AHEAD[name]) @ slash.bone(name)[:3, :3]
        return slash.rebuilt(world, change)

    def mirrored(self, world):
        """The same pose by the other side."""
        flip, rest = np.diag([-1., 1, 1, 1]), self.kit.rest_world
        return {i: flip @ world[k] @ np.linalg.inv(rest[k]) @ flip @ rest[i] for i, k in self.other.items()}

    def way(self, stop, hold, u, back):
        """`u` of the way from a stop to `hold`, the foot of the side `back` going first."""
        kit, slash = self.kit, self.slash
        a, b = locals_of(kit, stop), locals_of(kit, hold)
        bulge = math.sin(math.pi * min(max(u, 0), 1))
        world = kit.world({i: between(a[i], b[i], smooth(u + EARLY.get(kit.name[i], 0) * bulge)) for i in kit.order})
        feet = {}
        for s, (lifts, lands, high) in zip((back, 'r' if back == 'l' else 'l'), STEPS):
            foot, x = kit.index[f'foot_{s}'], min(max((u - lifts) / (lands - lifts), 0), 1)
            feet[s] = between(stop[foot], hold[foot], smooth(x))
            feet[s][1, 3] += high * math.sin(math.pi * x)
        world = slash.legs(world, feet)
        # The toes bend on the way: what is still in the floor is lifted.
        for s in 'lr':
            feet[s][1, 3] += max(slash.floor[s] - kit.at(world, f'ball_{s}')[1], 0)
        return slash.legs(world, feet)

    def blow(self, t, now, then, back, there=IN):
        """Frame `t` of the cut `now`, which from GO on goes to the pose `then`, reached at `there`."""
        if t <= GO:
            return now(t)
        return self.way(now(min(GO + (t - GO) * .3, 19.9)), then, (t - GO) / (there - GO), back)

    def both(self, t):
        """Frame `t` of the pair, which runs round."""
        t %= 60
        if IN - 30 <= t < IN:
            return self.blow(t, self.right, self.left(5), 'l')
        return self.blow(t + 30 if t < 30 else t - 30, self.left, self.right(5), 'r')

    def last(self, t):
        """Frame `t` of a left cut that no blow follows."""
        return self.both(30 + t) if t <= GO else self.blow(t, self.left, self.right(0), 'r', HOME)


def poses(kit, flesh, source, times, clip):
    """World poses of the `clip` at `times` (s)."""
    pair = Pair(kit, flesh, source)
    at = {'Dagger_Pair_Right': pair.both, 'Dagger_Pair_Left': lambda t: pair.both(30 + t),
          'Dagger_Slash_Left': pair.last}[clip]
    return [at(t * 30) for t in times]
