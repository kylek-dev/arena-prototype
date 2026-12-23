"""The female's backpedal: low steps back, flat on her feet, arms low at her sides (ADR 0174).

    python backpedal.py            # then dagger_run.py, which writes the one with daggers

Walking back is half as fast as walking ahead, 3.6 m/s, and a run backwards no longer fits. One cycle is the gaits' 28
frames; the game plays it `PACE` times as fast as made, so that the planted foot keeps its place on the ground. Nothing is
captured or generated: the feet are drawn here, the legs solved to them, the back leans away from where she looks, and
the arms are those of a pose she already stands in, her idle or (with daggers) her stance with both drawn, hung alike.

Made in Blender with the user on 2026-12-22. Replaces the values of `Move_Backward` in the kit; running it twice changes
nothing more."""
import os

import numpy as np

from dagger_run import FPS, Rotation, between, cast, poses, unit

FRAMES, PLANTED = 28, 10
PACE = 1.6                                                  # clip speed at 3.6 m/s
STEP = 3.6 / PACE / FPS                                     # how far a planted foot goes in a frame, metres
LAND, APART, LIFT = -.34, .095, .060                        # ball of the foot: where it lands, its side, its height
HEEL = (18, 0, 0, 12)                                       # heel up, degrees: landing, passing, leaving, in the air
START = 7                                                   # so that its step meets the run's, played in reverse
LOW, BOB, SWAY = .072, .009, .014
# How far each part leans (degrees, back is negative): she leans away, and her head stays level.
LEAN = {'pelvis': -1, 'spine_01': -2, 'spine_02': -4, 'spine_03': -5, 'neck_01': -2, 'Head': 0}
HANG = (.30, -1, .06)                                       # shoulder to hand with a dagger: outward, up, ahead
EMPTY = (.19, -1, .06)                                      # and without
BLADE = (.16, -.36, .92)                                    # where a dagger points: outward, up, ahead
ARM = 7                                                     # the arms' swing against the legs, degrees


def ease(t):
    return t * t * (3 - 2 * t)


def about(axis, degrees):
    return Rotation.from_euler(axis, degrees, degrees=True)


def ball(phase, ground):
    """Ball of a foot `phase` frames after it lands: height, how far ahead, and the heel's lift."""
    leave = LAND + PLANTED * STEP
    if phase <= PLANTED:
        t = phase / PLANTED
        heel = HEEL[0] + (HEEL[1] - HEEL[0]) * ease(min(t * 3, 1)) + (HEEL[2] - HEEL[1]) * ease(max(t * 2 - 1, 0))
        return ground, LAND + phase * STEP, heel
    t = (phase - PLANTED) / (FRAMES - PLANTED)
    # leaves and meets the ground at the ground's own speed
    v = STEP * (FRAMES - PLANTED)
    ahead = (2 * t**3 - 3 * t**2 + 1) * leave + (t**3 - 2 * t**2 + t) * v + (3 * t**2 - 2 * t**3) * LAND + (t**3 - t**2) * v
    heel = HEEL[2] + (HEEL[3] - HEEL[2]) * ease(min(t * 2, 1)) + (HEEL[0] - HEEL[3]) * ease(max(t * 2 - 1, 0))
    return ground + LIFT * np.sin(np.pi * t) ** 1.5, ahead, heel


def stood(kit, world):
    """Joints' own rotations in a pose, with chest and head brought to face ahead over straight hips."""
    own = {}
    for i in kit.order:
        p = kit.parent.get(i)
        own[i] = Rotation.from_matrix((world[i] if p is None else np.linalg.inv(world[p]) @ world[i])[:3, :3])
    return own


def backpedal(kit, stance, daggers=None):
    """The loop's poses; `stance` is the pose whose arms and hands she keeps. `daggers`: for each hand, the blade's direction in
    it as it is seen, and the turn the game gives it there, which the clip leaves out."""
    at, rest = kit.index, kit.world(dict(kit.rest))
    turn = lambda m: Rotation.from_matrix(m[:3, :3])  # noqa: E731
    own = stood(kit, stance)
    ground = rest[at['ball_l']][1, 3]
    out = []
    for f in np.roll(range(FRAMES), -START):
        side = np.cos(2 * np.pi * (f - PLANTED / 2) / FRAMES)       # 1 in the middle of the left foot's stand, -1 right
        beat = np.cos(4 * np.pi * (f - PLANTED / 2) / FRAMES)
        swing = np.sin(2 * np.pi * (f - PLANTED / 2) / FRAMES)      # the left leg behind (-) or ahead (+)
        pose, q = {}, {}
        q[at['pelvis']] = about('y', -5 * swing) * about('x', LEAN['pelvis']) * about('z', -1.5 * side) * turn(rest[at['pelvis']])

        def put(i):
            p, m = kit.parent.get(i), np.eye(4)
            m[:3, 3] = kit.rest[i][:3, 3] if p is None else (pose[p] @ kit.rest[i])[:3, 3]
            if i == at['pelvis']:
                m[:3, 3] = rest[i][:3, 3] + [SWAY * side, -LOW - BOB * beat, 0]
            m[:3, :3] = (q[i] if i in q else own[i] if p is None else turn(pose[p]) * own[i]).as_matrix()
            pose[i] = m
        yaw = {'spine_01': -2 * swing, 'spine_02': swing, 'spine_03': 4 * swing, 'neck_01': 2 * swing, 'Head': 0}
        for i in kit.order:
            name = kit.name[i]
            put(i)
            if name in yaw:
                q[i] = about('y', yaw[name]) * about('x', LEAN[name]) * turn(rest[i])
                put(i)
            if name in ('upperarm_l', 'upperarm_r'):
                fore, hand = (at[f'{j}_{name[-1]}'] for j in ('lowerarm', 'hand'))
                now = turn(pose[i]).apply(kit.rest[fore][:3, 3] + own[fore].apply(kit.rest[hand][:3, 3]))
                sign = 1 if name[-1] == 'l' else -1
                q[i] = about('x', sign * ARM * swing) * between(now, unit(np.array(HANG if daggers else EMPTY) * [sign, 1, 1])) * turn(pose[i])
                put(i)
            if daggers and name in daggers:
                blade, hold = daggers[name]
                aim = unit(np.array(BLADE) * [1 if name[-1] == 'l' else -1, 1, 1])
                swung = about('x', (ARM if name[-1] == 'l' else -ARM) * swing * .5).apply(aim)
                q[i] = between(turn(pose[i]).apply(blade), swung) * turn(pose[i]) * hold.inv()
                put(i)
        for s, sign, first in (('l', 1, 0), ('r', -1, FRAMES // 2)):
            thigh, calf, foot, toes = (at[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot', 'ball'))
            y, ahead, heel = ball((f - first) % FRAMES, ground)
            q[foot] = about('y', sign * 7) * about('x', heel) * turn(rest[foot])
            air = np.clip((y - ground) / LIFT, 0, 1)
            q[toes] = about('y', sign * 7) * about('x', heel * .55 * air) * turn(rest[toes])
            ankle = np.array([sign * APART, y, ahead]) - q[foot].apply(kit.rest[toes][:3, 3])
            hip = pose[thigh][:3, 3]
            a, b = np.linalg.norm(kit.rest[calf][:3, 3]), np.linalg.norm(kit.rest[foot][:3, 3])
            reach = ankle - hip
            n = min(np.linalg.norm(reach), (a + b) * .995)
            reach = unit(reach)
            along = (a * a - b * b + n * n) / (2 * n)
            pole = np.array([sign * .12, 0, 1.])
            pole = unit(pole - reach * (pole @ reach))
            knee = hip + reach * along + pole * np.sqrt(max(a * a - along * along, 0))
            base = {j: about('y', sign * 4) * turn(rest[j]) for j in (thigh, calf)}
            q[thigh] = between(base[thigh].apply(kit.rest[calf][:3, 3]), knee - hip) * base[thigh]
            q[calf] = between(base[calf].apply(kit.rest[foot][:3, 3]), hip + reach * n - knee) * base[calf]
        for i in kit.order:
            put(i)
        out.append(pose)
    return out


def standing(kit, path, name):
    """The first pose of a clip in a library."""
    from gltfkit import read_glb
    other = cast.Kit('female')
    doc, data = read_glb(path)
    names = {n.get('name'): i for i, n in enumerate(kit.doc['nodes'])}
    clip = next(a for a in doc['animations'] if a['name'] == name)
    joints = {kit.name[i] for i in kit.order}               # not the weapons, which it moves as well
    clip['channels'] = [c for c in clip['channels'] if doc['nodes'][c['target']['node']]['name'] in joints]
    for c in clip['channels']:
        c['target']['node'] = names.get(doc['nodes'][c['target']['node']]['name'], -1)
    other.doc, other.bin = {**kit.doc, 'animations': [clip], 'accessors': doc['accessors'],
                            'bufferViews': doc['bufferViews']}, data
    return poses(other, name)[0]


def with_daggers(kit, holds):
    """The loop with a dagger in each hand."""
    daggers = {}
    for s in 'rl':
        socket = next(n for n in kit.doc['nodes'] if n.get('name') == f'socket_weapon_{s}')
        seat = Rotation.from_quat(socket.get('rotation', [0, 0, 0, 1])) * Rotation.from_quat(holds[s]['rotation'])
        daggers[f'hand_{s}'] = seat.apply([0, 1, 0]), Rotation.from_quat(holds[s]['hand'])
    stances = os.path.join(cast.ROOT, 'assets/animations/stances', f'{kit.id}.glb')
    return backpedal(kit, standing(kit, stances, 'Dagger_Out'), daggers)


def main():
    from side_run import replace
    kit = cast.Kit('female')
    replace(kit, {'Move_Backward': backpedal(kit, poses(kit, 'Idle')[0])})
    print(f'{kit.id}: Move_Backward, {FRAMES} frames, made for {3.6 / PACE:.2f} m/s')


if __name__ == '__main__':
    main()
