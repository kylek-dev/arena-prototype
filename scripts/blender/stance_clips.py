"""How a fighter with a dagger in each hand stands, and the moves between, as clips for the game (ADR 0141).

    blender -b --factory-startup -P scripts/blender/stance_clips.py -- [--check] [--only female]

The poses were worked out with the user in a live Blender, frame by frame, 2026-12-19, and are kept as accepted in
the art workspace (`$PITBORN_STANCES`, by default ~/dev/pitborn-gen/nightblade/stances-live): poses-<body>.npz, with
the scripts that made them. This only turns them into a library a kit, assets/animations/stances/<kit id>.glb, which
the web build adds to the kit (scripts/character_kits.py). A body without poses has no library and stands as before.

- **The daggers** move in the hands (the flip in the relaxed stance, the grip that changes while one is drawn):
  `socket_weapon_r` and `_l` carry them, so that the weapon the game seats there is where it was in Blender. While
  one lies on the back its socket waits where the hand will take it.
- **The face** goes along on two nodes the female kit has for it (scripts/finished_kit/face.py): `face_eyes` holds
  the look to her left, the look down (-1 to 1) and the lids (1 shut), `face_mouth` the open, the pressed and the
  smiling mouth, `face_brow` the brows. The client turns them into shapes (`face.rs`).
- **From the waist up** (`<name>_Upper`), for a body that runs: the draws and the stow without hips and legs.
- The fingers are the clip's own here: the game closes a hand on its weapon in every other clip (ADR 0140).
"""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cast_clips as cast  # noqa: E402
import motion_clips as motion  # noqa: E402
from cast_clips import ROOT, SIDES, mat_to_quat  # noqa: E402

SOURCE = os.path.expanduser(os.environ.get('PITBORN_STANCES', '~/dev/pitborn-gen/nightblade/stances-live'))
# The order the game finds them in: the three stances, the moves, and those a running body plays over its gait.
# `PASSAGES` in arena-client's stances.rs has the same lengths and changes of hand.
STANCES = ('Dagger_Away', 'Dagger_Out', 'Dagger_Ready')
MOVES = ('Dagger_To_Ready', 'Dagger_To_Out', 'Dagger_Draw', 'Dagger_Draw_Ready', 'Dagger_Stow')
UPPER = ('Dagger_Draw', 'Dagger_Draw_Ready', 'Dagger_Stow')
LOOK = 19.0   # degrees of a full look (face.py's shapes)


def straight(times, values, tolerance):
    """Indices of the keys that keep every dropped one within `tolerance` of the line between its neighbours."""
    values, keep, a = np.asarray(values, float), [0], 0
    while a < len(values) - 1:
        b = a + 1
        while b + 1 < len(values):
            f = ((times[a + 1:b + 1] - times[a]) / (times[b + 1] - times[a]))[:, None]
            line = values[a] * (1 - f) + values[b + 1] * f
            if np.linalg.norm(line - values[a + 1:b + 1], axis=1).max() > tolerance:
                break
            b += 1
        keep.append(b)
        a = b
    return keep


def held(kit, flesh, name, poses, weapons, times, takes):
    """Where each weapon's socket must be in its hand, and the seconds at which it changes between hand and back."""
    tracks, at = {}, {}
    for s in SIDES:
        rest = next(cast.local_matrix(n) for n in kit.doc['nodes'] if n.get('name') == f'socket_weapon_{s}')
        unseat = np.linalg.inv(np.linalg.inv(rest) @ flesh.socket[s])
        hand = kit.index[f'hand_{s}']
        local = [np.linalg.inv(pose[hand]) @ w @ unseat for pose, w in zip(poses, weapons[s])]
        if name == 'Dagger_Away':
            local = [rest] * len(local)
        elif takes is not None:
            take, stow = takes['rl'.index(s)], name == 'Dagger_Stow'
            mine = [n for n, t in enumerate(times) if (t <= take + 1e-6 if stow else t >= take - 1e-6)]
            first, last = mine[0], mine[-1]
            at[s] = float(times[last if stow else first])
            local = [local[min(max(n, first), last)] for n in range(len(local))]
        q = np.array([mat_to_quat(motion.rotation(m)) for m in local])
        for n in range(1, len(q)):
            if q[n] @ q[n - 1] < 0:
                q[n] = -q[n]
        keep = cast.reduce(times, q, 0.1)
        tracks[f'socket_weapon_{s}', 'rotation'] = (times[keep], q[keep])
        p = np.array([m[:3, 3] for m in local])
        keep = straight(times, p, 0.0002)
        tracks[f'socket_weapon_{s}', 'translation'] = (times[keep], p[keep])
    return tracks, at


def face(times, rows):
    yaw, pitch, blink, brow, opened, press, smirk = np.asarray(rows, float).T
    tracks = {}
    for node, values in (('face_eyes', (yaw / LOOK, pitch / LOOK, blink)), ('face_mouth', (opened, press, smirk)),
                         ('face_brow', (brow, brow * 0, brow * 0))):
        values = np.stack(values, 1)
        keep = straight(times, values, 0.004)
        tracks[node, 'translation'] = (times[keep], values[keep])
    return tracks


def build(body, check):
    path = os.path.join(SOURCE, f'poses-{body}.npz')
    if not os.path.exists(path):
        print(f'{body}: no accepted poses')
        return
    kit, data = cast.Kit(body), np.load(path)
    flesh = motion.Flesh(kit)
    order = [kit.index[n] for n in data['names']]
    clips, props, only = {}, {}, {}
    for name in (*STANCES, *MOVES):
        poses = []
        for frame in data[f'{name}/pose']:
            world = dict(zip(order, frame))
            for i in world:
                world[i] = world[i].copy()
                world[i][:3, :3] = motion.rotation(world[i])
            poses.append(world)
        fps, count = int(data[f'{name}/fps']), len(poses)
        times = np.arange(count) / fps
        if name in MOVES:
            times[-1] = float(data[f'{name}/end'])
        weapons = {s: data[f'{name}/weapon_{s}'] for s in SIDES}
        takes = data[f'{name}/takes'] if f'{name}/takes' in data else None
        tracks, at = held(kit, flesh, name, poses, weapons, times, takes)
        clips[name] = (times, poses)
        props[name] = tracks | face(times, data[f'{name}/face'])
        ends = [max(np.linalg.norm(poses[a][i][:3, 3] - poses[b][i][:3, 3]) for i in order) for a, b in ((0, -1),)]
        print(f'{kit.id} {name}: {times[-1]:.4f} s, {count} poses' + (
            f', hand and back change at r {at["r"]:.4f} l {at["l"]:.4f} s' if at else '') + (
            f', closes within {ends[0] * 1000:.2f} mm' if name in STANCES else ''))
    for name in UPPER:
        times, poses = clips[name]
        clips[f'{name}_Upper'] = (times, [motion.upper(kit, w) for w in poses])
        props[f'{name}_Upper'] = props[name]
        only[f'{name}_Upper'] = [n for n in kit.index if n not in motion.LEGS]
    if not check:
        out = os.path.join(ROOT, 'assets/animations/stances', f'{kit.id}.glb')
        size = cast.write(kit, clips, out, only=only, generator='stance_clips.py', props=props,
                          copyright='Stance clips: MIT, see LICENSE.txt. Joint names and rest pose of the kit.')
        print(f'{kit.id}: {size} bytes')


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for body in ('male', 'female'):
        if '--only' not in args or args[args.index('--only') + 1] == body:
            build(body, '--check' in args)


if __name__ == '__main__':
    main()
