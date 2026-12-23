"""The accepted stances (ADR 0143) made to stand evenly: on both feet, hips level, arms alike.

The user's choice in Blender, 2026-12-22. She rested on one leg and changed to the other within the loop, hips tipped
5.5 degrees and pushed out over it, and swung an arm out against them. Now her feet are side by side, both knees bent
alike, and only a small sway about the ankles is left; breath, gaze, the look at her hand and the flip of a dagger are
as they were. Her arms hang by her sides, wrists straight, blades ahead beside the legs (the user's choice of 2026-12-23: they
stood off, forearms pumping, wrists bent by up to 42 degrees and the blades across her thighs).

`even` makes a relaxed stance's loop so. `fitted` takes a move that begins or ends in one along: the hips and the back
with the whole of it or less and less, a foot only while it steps, an arm only until it reaches for something."""
import numpy as np

WIDE, OUT, AHEAD, KNEES = .115, 12., -.070, 30.   # half the way between the feet and their place, m; toes out, knees, degrees
HIPS = .018                                       # the hips ahead of the ankles, m
# How the arms hang, degrees: upper arm outward and ahead, forearm outward and ahead, the thumb's side turned outward, the
# hand from the forearm's line towards the little finger (a blade held square to it then points a little down).
HANG = {'Dagger_Away': (10.5, -4., 5., 11., -14., 0.), 'Dagger_Out': (11., -4., 7., 12., 5., 5.)}
WRUNG = 12.                                       # of the hand's turn about the forearm the wrist keeps this much, degrees
FLIP = 340, 378, 452, 478                         # of the loop with the daggers out: the right hand has its own to do
# How the poses were made: the weight on the left leg (1) or the right (-1) moved the hips by SHIFT; it turned them and the chest.
SHIFT, TILT, TURN, LATE = .04505, 5.5, 7., 6.6
SPINE = {'spine_01': .3, 'spine_02': .65}
FINGERS = 'index', 'middle', 'ring', 'pinky', 'thumb'
rad = np.radians


def unit(v):
    return v / np.linalg.norm(v)


def ease(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def turn(axis, angle):
    a = np.asarray(axis, float)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def yaw(degrees):
    return turn((0, 1, 0), rad(degrees))


def roll(degrees):
    return turn((0, 0, 1), rad(degrees))


def share(r, u):
    """`u` of a turn."""
    angle = np.arccos(np.clip((np.trace(r) - 1) / 2, -1, 1))
    if angle < 1e-7:
        return np.eye(3)
    return turn(np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) / (2 * np.sin(angle)), angle * u)


def between(a, b):
    a, b = unit(a), unit(b)
    v = np.cross(a, b)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + a @ b)


def framed(a, b):
    """Axes along `a`, and along `b` as far as it is square to it."""
    a = unit(a)
    b = unit(b - a * (b @ a))
    return np.stack([a, b, np.cross(a, b)], 1)


def twist(r, axis):
    """The part of a turn that is about `axis`, degrees from -180 to 180."""
    w = np.sqrt(max(1 + np.trace(r), 1e-12)) / 2
    v = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) / (4 * w)
    return (np.degrees(2 * np.arctan2(v @ axis, w)) + 180) % 360 - 180


def placed(r, at):
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = r, at
    return m


class Stand:
    def __init__(self, kit, poses):
        """`poses`: those of the two relaxed stances by name, each a world matrix by joint."""
        self.at, self.parent, self.rest = kit.index, kit.parent, kit.rest_world
        first = poses['Dagger_Away'][0]
        self.order = [i for i in kit.order if i in first]
        self.name = {i: n for n, i in kit.index.items()}
        self.old = {name: loop[0] for name, loop in poses.items()}
        self.bare = {name: self.body(loop, 0) for name, loop in poses.items()}
        self.new = {name: self.arms(self.bare[name], name, 0, len(loop) - 1) for name, loop in poses.items()}

    def carried(self, new, pose, i):
        p = self.parent.get(i)
        return new[p] @ np.linalg.inv(pose[p]) @ pose[i] if p in new else pose[i].copy()

    def even(self, name, loop):
        return [self.arms(self.body(loop, k), name, k, len(loop) - 1) for k in range(len(loop))]

    def body(self, loop, k):
        """Pose `k` of the loop with the hips over both feet, and the back and all it carries with them."""
        at, count = self.at, len(loop) - 1
        pose, u = loop[k], 2 * np.pi * k / count
        weight = np.array([p[at['pelvis']][0, 3] for p in loop]) / SHIFT
        h, late = weight[k], np.interp((k - LATE) % count, np.arange(count + 1), weight)
        sway = lambda u: .006 * np.sin(3 * u) + .002 * np.sin(5 * u + 1)  # noqa: E731
        hips = yaw(-TURN * h) @ roll(-TILT * h)
        chest = yaw(-.4 * TURN * h + 4 * (late - h) + 2 * late) @ roll(.6 * TILT * h) @ roll(-35 * sway(u - .12))
        turned = {'spine_03': chest} | {n: hips @ share(hips.T @ chest, v) for n, v in SPINE.items()}
        pelvis = pose[at['pelvis']]
        hip = {s: hips @ (pose[at[f'thigh_{s}']][:3, 3] - pelvis[:3, 3]) for s in 'lr'}
        middle = (hip['l'] + hip['r']) / 2
        place = np.array([sway(u) - middle[0], 9., AHEAD + HIPS + .004 * np.sin(2 * u + .7) + .0015 * np.sin(7 * u) - middle[2]])
        ankle, bones = {}, {}
        for s, sign in (('l', 1), ('r', -1)):
            t, c, f = (pose[at[f'{j}_{s}']][:3, 3] for j in ('thigh', 'calf', 'foot'))
            a, b = bones[s] = np.linalg.norm(c - t), np.linalg.norm(f - c)
            ankle[s] = np.array([sign * WIDE, f[1], AHEAD])
            flat = (place + hip[s] - ankle[s])[[0, 2]]
            place[1] = min(place[1], ankle[s][1] + np.sqrt(a * a + b * b + 2 * a * b * np.cos(rad(KNEES)) - flat @ flat) - hip[s][1])
        new = {}
        for i in self.order:
            name, m = self.name[i], self.carried(new, pose, i)
            if name == 'pelvis':
                m = placed(hips @ pelvis[:3, :3], place)
            elif name in turned:
                m[:3, :3] = turned[name] @ pose[i][:3, :3]
            elif name == 'Head':   # looks where it looked
                m[:3, :3] = pose[i][:3, :3]
            new[i] = m
        for s, sign in (('l', 1), ('r', -1)):
            t, c, f, ball = (at[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot', 'ball'))
            (a, b), start = bones[s], new[t][:3, 3].copy()
            way = ankle[s] - start
            n = np.linalg.norm(way)
            way /= n
            toes = lambda w: np.degrees(np.arctan2(*(w[ball] - w[f])[[0, 2], 3]))  # noqa: B023, E731
            pole = np.array([sign * np.sin(rad(OUT)), 0, np.cos(rad(OUT))])
            pole = unit(pole - way * (pole @ way))
            along = (a * a - b * b + n * n) / (2 * n)
            knee = start + way * along + pole * np.sqrt(max(a * a - along * along, 0))
            facing = yaw(sign * OUT - toes(self.rest))
            for i, j, o, to in ((t, c, start, knee - start), (c, f, knee, ankle[s] - knee)):
                r = self.rest
                new[i] = placed(between(facing @ (r[j] - r[i])[:3, 3], to) @ facing @ r[i][:3, :3], o)
            new[f] = placed(yaw(sign * OUT - toes(pose)) @ pose[f][:3, :3], ankle[s])
            for i in self.order:
                if self.name[i].startswith('ball') and self.name[i].endswith(s):
                    new[i] = self.carried(new, pose, i)
        return new

    def arm(self, new, s, turns):
        """The arm of `s` with each bone turned by its own of `turns`, the fingers with the hand."""
        old, new = new, dict(new)
        for i in self.order:
            name = self.name[i]
            if not name.endswith(f'_{s}') or not name.startswith(('upperarm', 'lowerarm', 'hand', *FINGERS)):
                continue
            m = self.carried(new, old, i)
            if name[:-2] in turns:
                m[:3, :3] = turns[name[:-2]] @ old[i][:3, :3]
            new[i] = m
        return new

    def arms(self, new, name, k, count):
        """Both arms hanging by her sides all the while, with a breath of movement."""
        out, ahead, fore_out, fore_ahead, turned, bent = HANG[name]
        u, at, rest = 2 * np.pi * k / count, self.at, self.rest
        for s, sign, phase in (('l', 1, 0.), ('r', -1, 2.1)):
            much = 1.
            if name == 'Dagger_Out' and s == 'r':
                much = 1 - ease((k - FLIP[0]) / (FLIP[1] - FLIP[0])) * (1 - ease((k - FLIP[2]) / (FLIP[3] - FLIP[2])))
            if much <= 0:
                continue
            arm, fore, hand = (at[f'{j}_{s}'] for j in ('upperarm', 'lowerarm', 'hand'))
            a, b, c, middle, index, pinky = (new[at[f'{j}_{s}']][:3, 3] for j in ('upperarm', 'lowerarm', 'hand', 'middle_01', 'index_01', 'pinky_01'))
            hung = lambda o, f: unit(np.array([sign * np.tan(rad(o)), -1, np.tan(rad(f))]))  # noqa: B023, E731
            one, two, late = np.sin(2 * u + phase), np.sin(3 * u + 1.7 * phase + .6), np.sin(2 * u + phase - .6)
            upper = hung(out + .7 * one, ahead + two)
            lower = hung(fore_out + .8 * late, fore_ahead + 1.6 * two + .8 * late)
            thumb = yaw(sign * (turned + 1.2 * late)) @ np.array([0, 0, 1.])
            across = framed(lower, thumb)
            fingers = np.cos(rad(bent)) * across[:, 0] - np.sin(rad(bent)) * across[:, 1]
            turns = {'upperarm': between(b - a, upper), 'lowerarm': between(c - b, lower),
                     'hand': framed(fingers, thumb) @ framed(middle - c, index - pinky).T}
            # The forearm turns along with the hand, so that the wrist is not wrung.
            r = turns['lowerarm'] @ new[fore][:3, :3]
            bone = rest[fore][:3, :3].T
            wrung = twist(r.T @ turns['hand'] @ new[hand][:3, :3] @ (bone @ rest[hand][:3, :3]).T, unit(bone @ (rest[hand] - rest[fore])[:3, 3]))
            turns['lowerarm'] = turn(lower, rad(wrung - np.clip(wrung, -WRUNG, WRUNG))) @ turns['lowerarm']
            new = self.arm(new, s, {n: share(t, much) for n, t in turns.items()})
        return new

    def fitted(self, poses, start, end):
        """The poses of a move from the stance `start` to `end`; one that is not a relaxed one stays as it was."""
        at, count = self.at, len(poses) - 1
        known = start if start in self.old else end
        A, B = self.old[known], self.bare[known]
        out = []
        for k, pose in enumerate(poses):
            t = k / count
            much = 1. if {start, end} <= set(self.old) else 1 - ease(t) if start in self.old else ease(t)
            change = {i: B[i][:3, :3] @ A[i][:3, :3].T for i in self.order}
            new = {}
            for i in self.order:
                name, m = self.name[i], self.carried(new, pose, i)
                if name == 'pelvis':
                    m = placed(share(change[i], much) @ pose[i][:3, :3], pose[i][:3, 3] + much * (B[i] - A[i])[:3, 3])
                elif name.startswith('spine'):
                    m[:3, :3] = share(change[i], much) @ pose[i][:3, :3]
                elif name == 'Head':
                    m[:3, :3] = pose[i][:3, :3]
                new[i] = m
            for s in 'lr':
                self.leg(new, pose, poses, s, much, start, end, A, B, change)
                for stance, near in ((start, 1 - ease(t / .3)), (end, ease((t - .7) / .3))):
                    if stance in self.old and near > 0:
                        bare, hung = self.bare[stance], self.new[stance]
                        turns = {j: share(hung[at[f'{j}_{s}']][:3, :3] @ bare[at[f'{j}_{s}']][:3, :3].T, near) for j in ('upperarm', 'lowerarm', 'hand')}
                        new = self.arm(new, s, turns)
            out.append(new)
        return out

    def leg(self, new, pose, poses, s, much, start, end, A, B, change):
        t, c, f = (self.at[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot'))
        # a foot goes to its other place only as it steps
        first, last = poses[0][f][:3, 3], poses[-1][f][:3, 3]
        gone = ease(np.linalg.norm(pose[f][:3, 3] - first) / max(np.linalg.norm(last - first), 1e-6))
        foot = 1. if {start, end} <= set(self.old) else 1 - gone if start in self.old else gone
        ankle = pose[f][:3, 3] + foot * (B[f] - A[f])[:3, 3]
        a, b = (np.linalg.norm(pose[j][:3, 3] - pose[i][:3, 3]) for i, j in ((t, c), (c, f)))
        thigh, calf = (share(change[i], foot) @ pose[i][:3, :3] for i in (t, c))
        hip = new[t][:3, 3].copy()
        # as the leg would lie so turned, then straight to where the foot is
        shin = lambda r, i, j: r @ pose[i][:3, :3].T @ (pose[j] - pose[i])[:3, 3]  # noqa: E731
        k, e = shin(thigh, t, c), shin(calf, c, f)
        way = ankle - hip
        n = min(np.linalg.norm(way), (a + b) * .9995)
        way = unit(way)
        line = unit(k + e)
        bent = k - line * (k @ line)
        bent = unit(bent - way * (bent @ way))
        along = (a * a - b * b + n * n) / (2 * n)
        to = way * along + bent * np.sqrt(max(a * a - along * along, 0))
        new[t] = placed(between(k, to) @ thigh, hip)
        new[c] = placed(between(e, way * n - to) @ calf, hip + to)
        new[f] = placed(share(change[f], foot) @ pose[f][:3, :3], hip + way * n)
        for i in self.order:
            if self.name[i].startswith('ball') and self.name[i].endswith(s):
                new[i] = self.carried(new, pose, i)
