"""The runs with a dagger in each hand, forward, backward and to the sides, as clips for the game (ADRs 0172 to 0174); and
her jumps from the stances with daggers and with empty hands (jump.py, ADR 0175).

    python dagger_run.py [--check]

The gaits were made for empty hands: with the daggers seated in them the blades swung up to 73 degrees off their mean,
from level to upright. Here the arms pump `PUMP` as far about the same middle, in the chest's own frame, and the hands
turn against the forearms so that each blade keeps `ELEVATION` and `OUTWARD`, but for `FOLLOW` of what the arm would do
to it. The forearm takes the roll, the wrist bends no further than `WRIST`. Legs, hips, spine and head are the gait's.
Backwards the arms hang instead (backpedal.py).

The user accepted the forward run in Blender on 2026-12-22. Writes assets/animations/runs/<kit id>.glb, which the web
build adds to the kit (scripts/character_kits.py). The clips leave out the turn the game gives a hand round its weapon
(assets/data/weapon_holds.toml, `weapon_hold.rs`): run this again after weapon_hold.py, side_run.py, backpedal.py
and jump.py."""
import os
import sys
import tomllib
import types

import numpy as np
from scipy.spatial.transform import Rotation

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, '../blender')]
# cast_clips.py is a Blender script; its kit reader and its writer need no Blender.
sys.modules.setdefault('bpy', types.ModuleType('bpy'))
sys.modules.setdefault('mathutils', types.SimpleNamespace(Matrix=None, Vector=None))
import cast_clips as cast  # noqa: E402
from gltfkit import accessor  # noqa: E402

# Each clip's gait, how far the blades turn to her left with her chest (degrees), and how far the hands are carried from
# where the gait has them: a strafe's hips turn under the pommels.
SIDE = (.05, .03, .08)
GAITS = {'Dagger_Run_Forward': ('Move_Forward', 0, (0, 0, 0)), 'Dagger_Run_Backward': None,
         'Dagger_Run_Left': ('Strafe_Left', 30, SIDE), 'Dagger_Run_Right': ('Strafe_Right', -30, SIDE)}
WEAPON, FPS = 'moonlit-voidblade', 30
PUMP, FOLLOW, ELEVATION, OUTWARD, WRIST = .66, .30, 48, 12, 30


def unit(v):
    return v / np.linalg.norm(v)


def between(a, b):
    """The shortest turn from one direction to another."""
    a, b = unit(a), unit(b)
    return Rotation.from_quat([*np.cross(a, b), 1 + a @ b])


def evened(turns, rounds=2):
    """Each averaged with its neighbours round the loop."""
    n = len(turns)
    for _ in range(rounds):
        turns = [Rotation.concatenate([turns[i - 1], turns[i], turns[i], turns[(i + 1) % n]]).mean() for i in range(n)]
    return turns


def poses(kit, name):
    """A clip's joints in the world, a frame each at 30 a second, the last one the first again."""
    clip = next(a for a in kit.doc['animations'] if a['name'] == name)
    tracks, end = {}, 0
    for c in clip['channels']:
        s = clip['samplers'][c['sampler']]
        times = accessor(kit.doc, kit.bin, s['input']).ravel().astype(float)
        tracks[c['target']['node'], c['target']['path']] = times, accessor(kit.doc, kit.bin, s['output']).astype(float)
        end = max(end, times[-1])
    out = []
    for f in range(round(end * FPS) + 1):
        local = {i: m.copy() for i, m in kit.rest.items()}
        for (node, path), (times, values) in tracks.items():
            if node not in local or path == 'scale':
                continue
            j = int(np.clip(np.searchsorted(times, f / FPS, 'right') - 1, 0, len(times) - 1))
            k = min(j + 1, len(times) - 1)
            w = 0 if j == k else (f / FPS - times[j]) / (times[k] - times[j])
            a, b = values[j], values[k]
            if path == 'translation':
                local[node][:3, 3] = a * (1 - w) + b * w
            else:
                local[node][:3, :3] = Rotation.from_quat(a * (1 - w) + b * w * (1 if a @ b >= 0 else -1)).as_matrix()
        out.append(kit.world(local))
    return out


def carried(kit, world, holds, away=(0, 0, 0)):
    """The poses `world` of one loop with both blades kept steady, the hands `away` (outward, up, forward; metres) from
    where the gait has them; the most each wrist bends (degrees)."""
    new, most = [dict(w) for w in world], {}
    turn = lambda w, joint: Rotation.from_matrix(w[kit.index[joint]][:3, :3])  # noqa: E731
    chest = [(kit.at(w, 'spine_03'), turn(w, 'spine_03')) for w in world]
    for side, sign in (('r', -1), ('l', 1)):
        upper, lower, hand = (f'{j}_{side}' for j in ('upperarm', 'lowerarm', 'hand'))
        hold, seat = (Rotation.from_quat(holds[side][k]) for k in ('hand', 'rotation'))

        def damped(joint):
            p = np.array([q.inv().apply(kit.at(w, joint) - at) for w, (at, q) in zip(world, chest)])
            return p.mean(0) + (p - p.mean(0)) * PUMP
        arms = []
        for w, (at, q), wrist, elbow in zip(world, chest, damped(hand), damped(lower)):
            S, E, H = (kit.at(w, j) for j in (upper, lower, hand))
            a, b = np.linalg.norm(E - S), np.linalg.norm(H - E)
            reach = at + q.apply(wrist) + np.array([sign * away[0], *away[1:]]) - S
            n = min(np.linalg.norm(reach), (a + b) * .985)
            reach = unit(reach)
            along = (a * a - b * b + n * n) / (2 * n)
            pole = at + q.apply(elbow) - S
            pole = unit(pole - reach * (pole @ reach))
            e = S + reach * along + pole * np.sqrt(max(a * a - along * along, 0))
            h = S + reach * n
            u = between(E - S, e - S) * turn(w, upper)
            f = u * turn(w, upper).inv() * turn(w, lower)
            f = between(f.apply(turn(w, lower).inv().apply(H - E)), h - e) * f
            arms.append((u, f, e, h))
        # the wrist as the gait mostly has it, and the blade's direction in the hand
        neutral = Rotation.concatenate([turn(w, lower).inv() * turn(w, hand) * hold for w in world]).mean()
        socket = next(n for n in kit.doc['nodes'] if n.get('name') == f'socket_weapon_{side}')
        blade = (Rotation.from_quat(socket.get('rotation', [0, 0, 0, 1])) * seat).apply([0, 1, 0])
        loose = [f * neutral for _, f, _, _ in arms]
        middle = Rotation.concatenate(loose).mean()
        up, out = np.radians(ELEVATION), np.radians(OUTWARD)
        steady = between(middle.apply(blade), [sign * np.sin(out) * np.cos(up), np.sin(up),
                                              np.cos(out) * np.cos(up)]) * middle
        hands = evened([steady * Rotation.from_rotvec((steady.inv() * x).as_rotvec() * FOLLOW) for x in loose])
        bends = []
        for pose, (u, f, e, h), wanted in zip(new, arms, hands):
            x, y, z, w = (wanted * neutral.inv() * f.inv()).as_quat()
            axis = unit(h - e)
            roll = (2 * np.arctan2(np.array([x, y, z]) @ axis, w) + np.pi) % (2 * np.pi) - np.pi
            f = Rotation.from_rotvec(axis * roll) * f
            bend = ((f * neutral).inv() * wanted).as_rotvec()
            size = np.degrees(np.linalg.norm(bend))
            bends.append(min(size, WRIST))
            grip = f * neutral * Rotation.from_rotvec(bend * min(1, WRIST / max(size, 1e-9))) * hold.inv()
            old = {i: pose[i] for i in kit.order}
            for joint, q, p in ((upper, u, None), (lower, f, e), (hand, grip, h)):
                m = old[kit.index[joint]].copy()
                m[:3, :3] = q.as_matrix()
                if p is not None:
                    m[:3, 3] = p
                pose[kit.index[joint]] = m
            for i in kit.order:                             # the fingers go with the hand
                p = kit.parent.get(i)
                if p is not None and (p == kit.index[hand] or kit.name[i].endswith(f'_{side}')
                                      and kit.name[i].startswith((*cast.FINGERS, 'thumb'))):
                    pose[i] = pose[p] @ np.linalg.inv(old[p]) @ old[i]
        most[side] = max(bends)
    return new, most


def swing(kit, world, holds, side):
    """How far the blade gets from its mean direction, degrees."""
    socket = next(n for n in kit.doc['nodes'] if n.get('name') == f'socket_weapon_{side}')
    seated = Rotation.from_quat(holds[side]['hand']) * Rotation.from_quat(
        socket.get('rotation', [0, 0, 0, 1])) * Rotation.from_quat(holds[side]['rotation'])
    v = np.array([w[kit.index[f'hand_{side}']][:3, :3] @ seated.apply([0, 1, 0]) for w in world])
    return np.degrees(np.arccos(np.clip(v @ unit(v.mean(0)), -1, 1))).max()


def main(check):
    import jump
    from backpedal import standing, with_daggers
    kit = cast.Kit('female')
    with open(os.path.join(cast.ROOT, 'assets/data/weapon_holds.toml'), 'rb') as f:
        holds = tomllib.load(f)[WEAPON][kit.id]
    clips = {}
    for name, made in GAITS.items():
        if made is None:
            loop = with_daggers(kit, holds)
            clips[name] = np.arange(len(loop) + 1) / FPS, [*loop, loop[0]]
            print(f'{name}: {len(loop)} frames, arms hanging')
            continue
        gait, turn, away = made
        world = poses(kit, gait)
        ahead, back = np.eye(4), np.eye(4)
        back[:3, :3] = Rotation.from_euler('y', turn, degrees=True).as_matrix()
        ahead[:3, :3] = back[:3, :3].T
        loop, most = carried(kit, [{i: ahead @ m for i, m in w.items()} for w in world[:-1]], holds, away)
        loop = [{i: back @ m for i, m in w.items()} for w in loop]
        clips[name] = np.arange(len(world)) / FPS, [*loop, loop[0]]
        print(f'{name}: {len(loop)} frames;', '; '.join(
            f'{s} blade {swing(kit, world, holds, s):.0f} -> {swing(kit, loop, holds, s):.0f} degrees off its mean, '
            f'wrist bends {most[s]:.0f}' for s in 'rl'))
    stances = os.path.join(cast.ROOT, 'assets/animations/stances', f'{kit.id}.glb')
    for name, stance, held in (('Dagger', 'Dagger_Out', holds), ('Rest', 'Dagger_Away', None)):
        stood = standing(kit, stances, stance)
        for part, made in zip(('Jump_Start', 'Jump_Land', 'Fall'), (*jump.clips(kit, stood, held), jump.fall(kit, stood, held))):
            clips[f'{name}_{part}'] = np.arange(len(made)) / FPS, made
    if not check:
        out = os.path.join(cast.ROOT, 'assets/animations/runs', f'{kit.id}.glb')
        os.makedirs(os.path.dirname(out), exist_ok=True)
        size = cast.write(kit, clips, out, generator='dagger_run.py', copyright=(
            'Runs with daggers: MIT, see LICENSE.txt; the gait under them is the kit\'s own (Quaternius, CC0).'))
        print(f'{kit.id}: {size} bytes')


if __name__ == '__main__':
    main('--check' in sys.argv)
