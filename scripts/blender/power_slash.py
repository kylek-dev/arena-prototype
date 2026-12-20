"""The human female's dagger slash (ADR 0142): a captured cut, given the weight of a whole body.

`motion_clips.py` asks `poses` for it. The capture is Meshy's "Weapon Combo", of which one cut is used. The user
set everything here watching it in Blender, 2026-12-20; the numbers below are theirs to change, in that order:

- **a guard that stays up** (`settled`): the capture winds up by turning its back and dropping the left arm behind
  it. The chest turns away less, and the left arm keeps the place it has at the blow.
- **feet that stand** (`grounded`): hips to the target, knees over the toes, the back foot gliding in on its ball.
- **weight** (`powered`): raised and held high behind the head, then a cut of a seventh of a second that the hips
  lead and the wrist ends; the front foot stamps, the body drops 20 cm with the blade, the left arm is thrown back,
  and everything stops dead for a quarter of a second before it walks back to the guard.

Times are frames of a second cut in thirty, the blow on `BLOW`, as the rules have it. World matrices throughout: x to
the body's left, y up, z the way it faces.
"""
import math

import numpy as np

from cast_clips import axis, power, unit
from motion_clips import BLADE, about, between, fitted, locals_of, posed, smooth, upright

LOOP, BLOW = 30, 11
# Frames of the capture where the cut begins, lands and is spent, and the share of its step forward that stays.
BEGIN, LANDS, SPENT, TRAVEL = 8, 22, 29, 0.5
# The last frame of the cut in the loop; then the way back.
END = BLOW + SPENT - LANDS
# What this cut may do that `motion_clips.STANCE` keeps the first one from: lean, and a raised arm.
STANCE = {'lean': 0.6, 'raised': 0.35, 'behind': 0.5, 'rolled': (-28, 50), 'rise': 0.4}

X, Y, Z = np.eye(3)
ARM = ('upperarm', 'lowerarm', 'hand')


def curve(*keys):
    """Smooth through the (frame, value) keys, never past them."""
    t, v = np.array(keys, float).T
    h = np.diff(t)
    d = np.diff(v) / h
    slope = np.zeros(len(t))
    for i in range(1, len(t) - 1):
        if d[i - 1] * d[i] > 0:
            a, b = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            slope[i] = (a + b) / (a / d[i - 1] + b / d[i])

    def at(x):
        x = min(max(x, t[0]), t[-1])
        i = min(int(np.searchsorted(t, x, 'right')) - 1, len(h) - 1)
        u = (x - t[i]) / h[i]
        return ((2 * u**3 - 3 * u * u + 1) * v[i] + (u**3 - 2 * u * u + u) * h[i] * slope[i]
                + (3 * u * u - 2 * u**3) * v[i + 1] + (u**3 - u * u) * h[i] * slope[i + 1])
    return at


# ---- the wind-up ----
# The chest turns away freely up to `turned` degrees and then by `more` of the rest; the left arm keeps `guard` of its
# place at the blow and the collarbone `collar` of its own movement, let go between the frames `until`.
GUARD = {'turned': -45, 'more': 0.35, 'guard': 0.9, 'collar': 0.4, 'until': (5, 11)}
# The hips keep `hips` of their turn away and `level` of their lean, tucked by `tuck` degrees, the body `taller` and
# `ahead` (m); the back foot stands `back` (m: side, forward) turned by `toe`; the `knees` face so many degrees at the
# first frame and at the blow, until the frames `free`.
WIND = {'hips': 0.3, 'level': 0.2, 'tuck': 9, 'taller': 0.035, 'ahead': 0.06, 'back': (-0.25, -0.30), 'toe': -42,
        'knees': {'l': (-2, 18), 'r': (-38, -14)}, 'free': (8, 12)}
# The front foot in the cut: narrower than captured (m), and its toe out (degrees).
FRONT = {'narrow': 0.15, 'toe': 6}

# ---- the weight ----
# The loop's frame shown at each frame: gathered by 5, held to 8, cut by 12.6, stopped to 20, then back.
TIME = curve((-2, -2.2), (0, 0), (5, 6.3), (8.3, 7.3), (10, 9.2), (11, 11.6), (12, 15.4), (12.8, 17.3), (20, 18.2),
             (26, 25), (30, 30), (32, 32.4))
# Frames a bone is ahead of it: the hips lead, the wrist is last.
LEAD = {'pelvis': 0.7, 'spine_01': 0.5, 'spine_02': 0.4, 'spine_03': 0.3, 'clavicle_l': 0.3, 'upperarm_l': 0.3,
        'lowerarm_l': 0.3, 'hand_l': 0.3, 'lowerarm_r': -0.15, 'hand_r': -0.4}
# The body, in metres: up in the hold and down with the blade; back, then through; and between its feet.
DROP = curve((-2, 0), (0, 0), (5, 0.015), (8, 0.03), (10, -0.01), (11, -0.06), (12.5, -0.105), (14.5, -0.085),
             (20, -0.08), (27, 0), (32, 0))
DRIVE = curve((-2, -0.10), (0, -0.10), (5, -0.13), (8, -0.15), (10, -0.04), (11, 0.04), (12.5, 0.10), (14.5, 0.085),
              (20, 0.08), (28, -0.10), (32, -0.10))
SHIFT = curve((-2, 0), (5, -0.01), (8.2, -0.025), (11, -0.05), (21, -0.05), (27, 0), (32, 0))
# Degrees: the lean from the hips, the chest coiled away, the hips and the chest squarer to the target at the end.
LEAN = curve((-2, 0), (0, 0), (5, -5), (8, -8), (10, 0), (11, 8), (12.5, 18), (14.5, 15), (20, 14), (27, 0), (32, 0))
COIL = curve((-2, 0), (0, 0), (5, -5), (8, -10), (10, -4), (11, 0), (32, 0))
SQUARE = curve((-2, 0), (8.5, 0), (10, 12), (12.5, 27), (20, 27), (27, 0), (32, 0))
FACE = curve((-2, 0), (10.5, 0), (12.5, 36), (20, 36), (27, 0), (32, 0))
# How level the hips are at the end (0 to 1).
FLAT = curve((-2, 0), (9, 0), (12, 1), (20, 1), (27, 0), (32, 0))
# The front foot: how far back it waits (m), when it lifts and lands and how high, then when it goes back and how
# high; and how much wider it lands (m).
STEP = {'back': -0.20, 'lifts': 8.2, 'lands': 10.6, 'high': 0.055, 'leaves': 21.0, 'home': 26.5, 'low': 0.04}
WIDE = curve((-2, 0), (8.2, 0), (10.6, 0.10), (21, 0.10), (26.5, 0), (32, 0))
# How much of the raised pose the right arm has; its wrist lets go later, which is the whip.
RAISED = curve((-2, 0), (1, 0), (5, 0.93), (8.4, 1), (9.6, 0.72), (10.5, 0.2), (11.2, 0), (32, 0))
WRIST = curve((-2, 0), (1, 0), (5, 0.93), (8.4, 1), (9.9, 0.75), (10.8, 0.25), (11.6, 0), (32, 0))
# How much of the thrown pose the left arm has.
THROWN = curve((-2, 0), (9, 0), (10.5, 0.4), (12.5, 1), (21, 1), (27, 0), (32, 0))
# Degrees the right arm swings wide of the head on its way up.
CLEAR_OF_HEAD = curve((-2, 0), (1, 0), (3, 24), (5.5, 0), (32, 0))
# Where an arm points in the chest's frame (out to its own side, up, forward): upper arm, forearm, blade.
RAISED_ARM = ((0.9, 0.26, 0.16), (-0.30, 0.93, -0.14), (-0.35, 0.25, -0.90))
THROWN_ARM = ((0.84, -0.52, -0.05), (0.74, -0.50, 0.45), (0.5, 0.45, 0.74))
# A raised arm: degrees the upper arm rolls at most (more and the skin of the shoulder wrings; the forearm has the
# rest), what the collarbone takes of it, and how far it lifts.
ROLL, COLLAR_ROLL, COLLAR_LIFT = 70, 12, 8


def yaw(degrees):
    return axis(Y, degrees)


def heading(turned):
    """Degrees `turned` faces to the left."""
    way = turned @ Z
    return math.degrees(math.atan2(way[0], way[2]))


def limb(along, front):
    """The axes of a limb that points `along` and bends toward `front`."""
    y = unit(along)
    z = unit(front - y * (front @ y))
    return np.stack([np.cross(y, z), y, z], 1)


def knee(hip, foot, thigh, calf, toward):
    """Where the knee and the foot are, the knee bent `toward`."""
    reach = min(np.linalg.norm(foot - hip), (thigh + calf) * 0.995)
    way = unit(foot - hip)
    pole = unit(toward - way * (toward @ way))
    x = (thigh**2 - calf**2 + reach**2) / (2 * reach)
    return hip + way * x + pole * math.sqrt(max(thigh**2 - x * x, 0)), hip + way * reach


class Slash:
    def __init__(self, kit, flesh):
        self.kit, self.rest, self.index = kit, kit.rest_world, kit.index
        self.floor = {s: kit.at(kit.idle_world, f'ball_{s}')[1] - 0.004 for s in 'lr'}
        line = np.array(BLADE[0])
        along = unit(np.array([0, *(line[-1] - line[0])]))
        # Where each dagger points when its hand is as in the rest pose.
        self.blades = {s: (self.bone(f'hand_{s}') @ flesh.socket[s])[:3, :3] @ along for s in 'rl'}

    def bone(self, name):
        return self.rest[self.index[name]]

    def place(self, name):
        return self.bone(name)[:3, 3]

    def turned(self, world, name):
        """How far a bone has turned from the rest pose, in the world."""
        return world[self.index[name]][:3, :3] @ self.bone(name)[:3, :3].T

    def rebuilt(self, world, change):
        """`world`, each bone carried by its parent and then given to `change(name, matrix, parent name, new)`."""
        kit, new = self.kit, {}
        for i in kit.order:
            parent = kit.parent.get(i)
            if parent is None:
                new[i] = world[i].copy()
                continue
            new[i] = new[parent] @ np.linalg.inv(world[parent]) @ world[i]
            change(kit.name[i], new[i], kit.name[parent], new)
        return new

    def ball(self, foot, s):
        return (foot @ np.linalg.inv(self.bone(f'foot_{s}')) @ self.bone(f'ball_{s}'))[:3, 3]

    def legs(self, world, feet):
        """The legs bent so that the feet are where `feet` says, never in the floor, knees toward where they were."""
        out = dict(world)
        for s in 'lr':
            thigh, calf, foot, ball = (self.index[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot', 'ball'))
            goal = feet[s].copy()
            low = (goal @ np.linalg.inv(world[foot]) @ world[ball])[1, 3]
            goal[1, 3] += max(self.floor[s] - low, 0)
            hip, bent, ankle = (world[i][:3, 3] for i in (thigh, calf, foot))
            toward = about(ankle - hip, goal[:3, 3] - hip) @ (bent - hip)
            at, down = knee(hip, goal[:3, 3], np.linalg.norm(bent - hip), np.linalg.norm(ankle - bent), toward)
            out[thigh], out[calf] = world[thigh].copy(), world[calf].copy()
            out[thigh][:3, :3] = about(bent - hip, at - hip) @ world[thigh][:3, :3]
            out[calf][:3, :3] = about(ankle - bent, down - at) @ world[calf][:3, :3]
            out[calf][:3, 3] = at
            goal[:3, 3] = down
            out[foot], out[ball] = goal, goal @ np.linalg.inv(world[foot]) @ world[ball]
        return out

    # ---- the capture on our body, as a loop of `LOOP` frames ----

    def captured(self, source):
        """The cut with `TRAVEL` of its step, one pose a frame, and where its feet are."""
        pose = lambda frame: posed(self.kit, fitted(self.kit, source, frame / 30), STANCE)
        first, poses = pose(BEGIN), []
        for n in range(LOOP + 1):
            frame = BEGIN + (LANDS - BEGIN) * n / BLOW if n <= BLOW else min(LANDS + n - BLOW, SPENT)
            poses.append(pose(frame))
        flat, start = np.array([1, 0, 1]), lambda world, name: world[self.index[name]][:3, 3]
        origin, out = start(first, 'pelvis') * flat, []
        for world in self.settled(poses):
            away = lambda name: (start(world, name) - start(first, name)) * flat * (1 - TRAVEL) + origin
            moved, feet = {i: m.copy() for i, m in world.items()}, {}
            for s in 'lr':
                feet[s] = world[self.index[f'foot_{s}']].copy()
                feet[s][:3, 3] -= away(f'foot_{s}')
            for i in moved:
                if i != self.index['root']:
                    moved[i][:3, 3] -= away('pelvis')
            out.append((self.legs(moved, feet), feet))
        return [list(part) for part in zip(*out)]

    def settled(self, poses):
        """A wind-up that keeps its guard: the chest turns away less, and the left arm stays before it."""
        guard, (hold, free) = poses[BLOW], GUARD['until']
        above = dict(zip([f'{j}_l' for j in ARM], ['spine_03', 'upperarm_l', 'lowerarm_l']))
        out = []
        for n, world in enumerate(poses):
            if n >= BLOW:
                out.append(world)
                continue
            was = lambda name: self.turned(world, name)
            faces, limit = heading(was('spine_03')), GUARD['turned']
            back = yaw(0 if faces > limit else limit + (faces - limit) * GUARD['more'] - faces)
            now = {j: back @ was(j) for j in ('spine_03', 'clavicle_l', 'clavicle_r', *(f'{j}_r' for j in ARM))}
            chest, hips = now['spine_03'], was('pelvis')
            for joint, share in (('spine_01', 0.3), ('spine_02', 0.65)):
                now[joint] = hips @ power(hips.T @ chest, share)
            now['Head'] = was('Head')
            now['neck_01'] = chest @ power(chest.T @ now['Head'], 0.5)
            much = GUARD['guard'] * (1 - smooth((n - hold) / (free - hold)))
            now['clavicle_l'] = chest @ power(chest.T @ now['clavicle_l'], 1 - much * (1 - GUARD['collar']))
            for joint, up in above.items():
                own = was(up).T @ was(joint)
                want = self.turned(guard, up).T @ self.turned(guard, joint)
                now[joint] = now[up] @ own @ power(own.T @ want, much)

            def change(name, m, _parent, _new):
                if name in now:
                    m[:3, :3] = now[name] @ self.bone(name)[:3, :3]
            out.append(self.rebuilt(world, change))
        return out

    def loop(self, source):
        """The cut on planted feet and the way back to its first pose, one pose a frame."""
        poses, feet = self.captured(source)
        # The front foot stands where it lands, flat on the floor.
        front = self.bone('foot_l').copy()
        front[:3, :3] = yaw(FRONT['toe']) @ front[:3, :3]
        lands = self.ball(feet[BLOW]['l'], 'l')
        front[:3, 3] += np.array([lands[0] - FRONT['narrow'], self.floor['l'], lands[2]]) - self.ball(front, 'l')
        for n in range(BLOW, LOOP + 1):
            feet[n]['l'] = front.copy()
        poses = [self.legs(world, f) for world, f in zip(poses, feet)]
        for n in range(END + 1):
            poses[n], feet[n] = self.grounded(n, poses[n], feet[n], feet[BLOW])
        first, last, out = locals_of(self.kit, poses[0]), locals_of(self.kit, poses[END]), poses[:END + 1]
        for n in range(END + 1, LOOP):
            x = (n - END) / (LOOP - END)
            even = x * x / 0.32 if x < 0.2 else 1 - (1 - x)**2 / 0.32 if x > 0.8 else (x - 0.1) / 0.8
            u = 0.35 * smooth(x) + 0.65 * even
            steps = {}
            # One foot after the other, lifted.
            for s, (starts, ends) in {'l': (0.0, 0.75), 'r': (0.25, 1.0)}.items():
                y = min(max(x - starts, 0) / (ends - starts), 1)
                a, b = feet[END][s], feet[0][s]
                steps[s] = between(a, b, smooth(y))
                steps[s][1, 3] += min(0.07, np.linalg.norm(a[:3, 3] - b[:3, 3]) * 0.3) * math.sin(math.pi * y)
            out.append(self.legs(self.kit.world({j: between(last[j], first[j], u) for j in self.kit.order}), steps))
        return out

    def grounded(self, n, world, feet, landed):
        """Frame `n` of the cut with its hips to the target, its knees over its toes and its back foot gliding in."""
        early = 1 - smooth(min(n / BLOW, 1))
        hips = self.turned(world, 'pelvis')
        faces = heading(hips)
        if faces < 0:
            hips = yaw(-faces * (1 - WIND['hips'])) @ hips
        elif faces > 25:
            hips = yaw((25 - faces) * 0.6) @ hips
        hips = upright(hips, 1 - early * (1 - WIND['level'])) @ axis(X, -WIND['tuck'])
        twist = hips.T @ self.turned(world, 'spine_03')

        def change(name, m, _parent, _new):
            share = {'pelvis': 0.0, 'spine_01': 0.3, 'spine_02': 0.65, 'spine_03': 1.0}.get(name)
            if share is None:
                return
            m[:3, :3] = hips @ power(twist, share) @ self.bone(name)[:3, :3]
            if name == 'pelvis':
                m[:3, 3] = world[self.index[name]][:3, 3] + np.array([0, WIND['taller'], WIND['ahead']]) * early
        body = self.rebuilt(world, change)
        u = smooth(min((n - 2) / (BLOW - 2), 1))
        end, flat = landed['r'], yaw(WIND['toe']) @ self.bone('foot_r')[:3, :3]
        back = self.bone('foot_r').copy()
        back[:3, :3] = flat @ power(flat.T @ end[:3, :3], u)
        (side, behind), to = WIND['back'], self.ball(end, 'r')
        stands = (np.array([side, self.floor['r'], behind]) * (1 - u)
                  + np.array([to[0], max(to[1], self.floor['r']), to[2]]) * u)
        back[:3, 3] += stands - self.ball(back, 'r')
        feet = {'l': landed['l'].copy(), 'r': back} if n <= BLOW else feet
        out, (hold, free) = self.legs(body, feet), WIND['free']
        much = 1 - smooth((n - hold) / (free - hold))
        if much > 0:
            for s in 'lr':
                first, last = WIND['knees'][s]
                self.point_knee(out, s, yaw(first + (last - first) * u) @ Z, much)
        return out, feet

    def point_knee(self, world, s, toward, much):
        """Turns a leg about the line from hip to foot until its knee points `toward`, by `much`."""
        thigh, calf, foot, ball = (self.index[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot', 'ball'))
        hip, ankle = world[thigh][:3, 3], world[foot][:3, 3]
        upper, lower = (self.place(f'{b}_{s}') - self.place(f'{a}_{s}')
                        for a, b in (('thigh', 'calf'), ('calf', 'foot')))
        at, _ = knee(hip, ankle, np.linalg.norm(upper), np.linalg.norm(lower), toward)
        was = {i: world[i] for i in (thigh, calf, foot, ball)}
        for i, along, rest in ((thigh, at - hip, upper), (calf, ankle - at, lower)):
            goal = was[i].copy()
            goal[:3, :3] = limb(along, toward) @ limb(rest, Z).T @ self.rest[i][:3, :3]
            if i == thigh:
                world[i] = between(was[i], goal, much)
            else:
                world[i] = world[thigh] @ np.linalg.inv(self.rest[thigh]) @ self.rest[i]
                world[i][:3, :3] = between(was[i], goal, much)[:3, :3]
        stands = was[foot].copy()
        stands[:3, 3] = (world[calf] @ np.linalg.inv(self.rest[calf]) @ self.rest[foot])[:3, 3]
        world[foot], world[ball] = stands, stands @ np.linalg.inv(was[foot]) @ was[ball]

    # ---- the weight ----

    def arm(self, s, goal, most=75):
        """The turns of upper arm, forearm and hand, on an unturned chest, for an arm that points as `goal` says: an
        elbow that bends like one, and a blade turned by the forearm, not by the wrist."""
        own = np.array([1.0 if s == 'l' else -1.0, 1, 1])
        upper, fore, blade = (unit(np.array(v) * own) for v in goal)
        bone = self.place(f'lowerarm_{s}') - self.place(f'upperarm_{s}')
        rest = self.place(f'hand_{s}') - self.place(f'lowerarm_{s}')
        shoulder = limb(upper, fore) @ limb(bone, Z).T
        elbow = limb(fore, -upper) @ limb(rest, Z).T
        across = lambda v: v - fore * (v @ fore)
        is_, want = across(elbow @ self.blades[s]), across(blade)
        roll = math.degrees(math.atan2(np.cross(is_, want) @ fore, is_ @ want))
        roll = max(-most, min(most, roll))
        return {f'upperarm_{s}': shoulder, f'lowerarm_{s}': axis(fore, roll * 0.6) @ elbow,
                f'hand_{s}': axis(fore, roll) @ elbow}

    def raised(self):
        """The right arm raised, its upper arm rolled no further than a shoulder goes, and which way it rolls."""
        arm, name = self.arm('r', RAISED_ARM), 'upperarm_r'
        bone = unit(self.place('lowerarm_r') - self.place(name))
        points = arm[name] @ bone
        r = about(bone, points).T @ arm[name]
        way = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) / 2
        roll = math.degrees(math.atan2(way @ bone, (np.trace(r) - 1) / 2))
        arm[name] = axis(points, math.copysign(min(abs(roll), ROLL), roll) - roll) @ arm[name]
        return arm, math.copysign(1, roll)

    def powered(self, loop, times):
        """The poses at `times` (frames, whole or not) of the `loop`, given its weight."""
        kit, locals_ = self.kit, [locals_of(self.kit, world) for world in loop]
        (right, way), left = self.raised(), self.arm('l', THROWN_ARM)
        goal = {**right, **left}
        bone = self.place('upperarm_r') - self.place('clavicle_r')

        def mixed(of, frame):
            frame %= len(loop)
            n = int(frame)
            return between(of(n), of((n + 1) % len(loop)), frame - n)

        def foot(s, frame):
            return mixed(lambda n: loop[n][self.index[f'foot_{s}']], frame)

        out = []
        for t in times:
            shown = {lead: {} for lead in (False, True)}
            for lead in shown:
                shown[lead] = kit.world({j: mixed(lambda n, j=j: locals_[n][j],
                                                  TIME(t + (LEAD.get(kit.name[j], 0) if lead else 0)))
                                         for j in kit.order})
            world, eyes = shown[True], shown[False]

            def change(name, m, parent, new, t=t, world=world, eyes=eyes):
                bone_ = self.bone(name)[:3, :3]
                if name == 'pelvis':
                    q = yaw(-SQUARE(t)) @ self.turned(world, name)
                    m[:3, :3] = axis(q @ X, LEAN(t) * 0.45) @ upright(q, 0.1 + 0.9 * (1 - FLAT(t))) @ bone_
                    m[:3, 3] += [SHIFT(t), DROP(t), DRIVE(t)]
                elif name in ('spine_01', 'spine_02', 'spine_03'):
                    m[:3, :3] = (yaw((COIL(t) + SQUARE(t) - FACE(t)) / 3) @ axis(X, LEAN(t) * 0.2)) @ m[:3, :3]
                elif name == 'clavicle_r':
                    # The shoulder rises with the arm.
                    forward = self.turned(new, 'spine_03') @ Z
                    m[:3, :3] = axis(forward, -COLLAR_LIFT * RAISED(t)) @ m[:3, :3]
                    m[:3, :3] = axis(m[:3, :3] @ bone_.T @ bone, way * COLLAR_ROLL * RAISED(t)) @ m[:3, :3]
                elif name == 'Head':
                    # The eyes stay on the target.
                    m[:3, :3] = eyes[self.index[name]][:3, :3]
                if name in goal:
                    # Against its parent, so the elbow stays an elbow on the way.
                    above = 'spine_03' if name.startswith('upperarm') else parent
                    carried = self.turned(new, above)
                    own = carried.T @ m[:3, :3] @ bone_.T
                    want = goal.get(above, np.eye(3)).T @ goal[name]
                    much = (THROWN if name.endswith('_l') else WRIST if name == 'hand_r' else RAISED)(t)
                    m[:3, :3] = carried @ own @ power(own.T @ want, much) @ bone_
                if name == 'upperarm_r' and CLEAR_OF_HEAD(t) > 0:
                    m[:3, :3] = axis(self.turned(new, 'spine_03') @ Z, -CLEAR_OF_HEAD(t)) @ m[:3, :3]
            body = self.rebuilt(world, change)
            feet = {'l': foot('l', TIME(t + LEAD['pelvis'])), 'r': foot('r', TIME(t))}
            feet['l'][:3, 3] += [WIDE(t), *self.step(t)]
            out.append(self.legs(body, feet))
        return out

    @staticmethod
    def step(t):
        """How high the front foot is and how far behind where it lands (m)."""
        back, k = STEP['back'], STEP
        if k['lifts'] <= t <= k['lands']:
            u = (t - k['lifts']) / (k['lands'] - k['lifts'])
            return k['high'] * math.sin(math.pi * u), back * (1 - smooth(u))
        if k['lands'] < t < k['leaves']:
            return 0, 0
        if k['leaves'] <= t <= k['home']:
            u = (t - k['leaves']) / (k['home'] - k['leaves'])
            return k['low'] * math.sin(math.pi * u), back * smooth(u)
        return 0, back


def poses(kit, flesh, source, times):
    """World poses at `times` (s) of the clip; from its end on, the pose it began in."""
    slash = Slash(kit, flesh)
    return slash.powered(slash.loop(source), [0.0 if t * LOOP > LOOP - 1e-6 else t * LOOP for t in times])
