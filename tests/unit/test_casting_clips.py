"""The casting and dagger clips (ADR 0134, 0138): what the libraries hold, and that adding them leaves a kit as it was."""
import io
import ast
import contextlib
import importlib.util
from pathlib import Path
import re
import struct
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.dont_write_bytecode = True
import animation_contracts as contracts  # noqa: E402
import character_kits as k  # noqa: E402
import quaternius_character as q  # noqa: E402

spec = importlib.util.spec_from_file_location('keys', ROOT / 'scripts/blender/cast_clip_keys.py')
KEYS = importlib.util.module_from_spec(spec)
spec.loader.exec_module(KEYS)
spec = importlib.util.spec_from_file_location('dagger_keys', ROOT / 'scripts/blender/dagger_clip_keys.py')
DAGGER_KEYS = importlib.util.module_from_spec(spec)
spec.loader.exec_module(DAGGER_KEYS)
KITS = [p.parent.name for p in sorted((ROOT / k.PREBUILT).glob('*/kit.json'))]


def rows(document, binary, index):
    """An accessor's rows, normalized shorts as floats."""
    accessor = document['accessors'][index]
    width = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[accessor['type']]
    code, size = {5126: ('f', 4), 5122: ('h', 2)}[accessor['componentType']]
    start = document['bufferViews'][accessor['bufferView']]['byteOffset'] + accessor.get('byteOffset', 0)
    out = [struct.unpack_from(f'<{width}{code}', binary, start + n * width * size)
           for n in range(accessor['count'])]
    return [tuple(v / 32767 for v in row) for row in out] if code == 'h' else out


def tracks(document, binary, name):
    animation = next(a for a in document['animations'] if a['name'] == name)
    return [(c['target']['node'], c['target']['path'],
             [t for t, in rows(document, binary, animation['samplers'][c['sampler']]['input'])],
             rows(document, binary, animation['samplers'][c['sampler']]['output']))
            for c in animation['channels']]


class CastingClips(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.libraries, cls.tracks = {}, {}
        for kit in KITS:
            for folder, clips in k.LIBRARIES:
                document, buffers = q.read_asset(ROOT / folder / f'{kit}.glb')
                cls.libraries[kit, folder] = (document, buffers[0])
                for name in clips:
                    cls.tracks[kit, name] = tracks(document, buffers[0], name)

    def pose(self, kit, name, seconds):
        document, _ = self.libraries[kit, k.CASTING if name in k.CASTING_CLIPS else k.DAGGERS]
        world = contracts.world_pose(document, self.tracks[kit, name], seconds)
        return {node['name']: world[i] for i, node in enumerate(document['nodes'])}

    def apart(self, a, b):
        """The largest distance between two poses' joints (m), and turn between them (dot)."""
        return (max(sum((x - y) ** 2 for x, y in zip(a[j][0], b[j][0])) ** 0.5 for j in a),
                min(abs(sum(x * y for x, y in zip(a[j][1], b[j][1]))) for j in a))

    def test_every_finished_kit_has_its_library_on_its_own_skeleton(self):
        self.assertTrue(KITS)
        for kit in KITS:
            document, _ = self.libraries[kit, k.CASTING]
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.CASTING_CLIPS)
            self.assertEqual(tuple(KEYS.CLIPS), k.CASTING_CLIPS)
            self.assertNotIn('meshes', document)
            body, _ = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            joints = {body['nodes'][i]['name']: body['nodes'][i] for i in body['skins'][0]['joints']}
            self.assertEqual({n['name'] for n in document['nodes']}, set(joints))
            for node in document['nodes']:
                for key in ('translation', 'rotation'):
                    self.assertEqual(node.get(key), joints[node['name']].get(key), node['name'])
            # two kits cost the browser little: one is a small part of its body's file
            self.assertLess((ROOT / k.CASTING / f'{kit}.glb').stat().st_size, 260_000)

    def test_clips_meet_idle_and_each_other_and_holds_close(self):
        for kit in KITS:
            body, buffers = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            world = contracts.world_pose(body, tracks(body, buffers[0], 'Idle'), 0.0)
            names = {n['name'] for n in self.libraries[kit, k.CASTING][0]['nodes']}
            idle = {n['name']: world[i] for i, n in enumerate(body['nodes']) if n['name'] in names}
            for part in ('Throw', 'Heavy', 'Crush'):
                charge, release = f'Cast_{part}_Charge', f'Cast_{part}_Release'
                hold = [t / 1000 for t in KEYS.CLIPS[charge]['hold']]
                end = KEYS.CLIPS[release]['length'] / 1000
                for a, b, what in (
                        (idle, self.pose(kit, charge, 0), 'starts at Idle'),
                        (self.pose(kit, charge, hold[0]), self.pose(kit, charge, hold[1]), 'hold closes'),
                        (self.pose(kit, charge, hold[0]), self.pose(kit, release, 0), 'release leaves the hold'),
                        (self.pose(kit, release, end), idle, 'ends at Idle')):
                    distance, turn = self.apart(a, b)
                    self.assertLess(distance, 0.004, f'{kit} {part}: {what}')
                    self.assertGreater(turn, 0.9995, f'{kit} {part}: {what}')

    def test_feet_stay_planted_and_above_the_floor(self):
        for kit in KITS:
            for name, clip in KEYS.CLIPS.items():
                count = round(clip['length'] * 60 / 1000)
                poses = [self.pose(kit, name, n / 60) for n in range(count + 1)]
                for side in 'lr':
                    ball = [p[f'ball_{side}'][0] for p in poses]
                    floor = self.pose(kit, name, 0)[f'ball_{side}'][0][1]
                    if 'Release' in name:
                        floor = poses[-1][f'ball_{side}'][0][1]
                    self.assertGreater(min(p[1] for p in ball), floor - 0.003, f'{kit} {name}')
                    for a, b in zip(ball, ball[1:]):
                        if max(a[1], b[1]) < floor + 0.002:
                            moved = ((a[0] - b[0]) ** 2 + (a[2] - b[2]) ** 2) ** 0.5
                            self.assertLess(moved, 0.004, f'{kit} {name} {side}: a planted foot slides')

    def test_strikes_land_at_once(self):
        # The projectile leaves the hand as the release starts: the arm is out within 80 ms.
        for kit in KITS:
            for part in ('Throw', 'Heavy'):
                name = f'Cast_{part}_Release'
                strike = KEYS.CLIPS[name]['strike'] / 1000
                self.assertLessEqual(strike, 0.08)
                reach = [self.pose(kit, name, n / 60)['hand_r'][0][2] for n in range(30)]
                self.assertGreater(self.pose(kit, name, strike)['hand_r'][0][2], 0.9 * max(reach))
                self.assertGreater(max(reach) - reach[0], 0.4)
            apart = [abs(p['hand_r'][0][0] - p['hand_l'][0][0]) for p in (
                self.pose(kit, 'Cast_Crush_Release', t) for t in (0, 0.067))]
            self.assertGreater(apart[0], 0.6)
            self.assertLess(apart[1], 0.25)

    def test_a_shipped_kit_gains_the_clips_and_changes_nothing_else(self):
        for kit in KITS:
            source = (ROOT / k.PREBUILT / kit / f'{kit}.glb').read_bytes()
            before, blob = k.share_textures.read_glb(source)
            after, _ = k.share_textures.read_glb(source)
            library = k.share_textures.read_glb((ROOT / k.CASTING / f'{kit}.glb').read_bytes())
            longer = k.add_clips(after, blob, *library, k.CASTING_CLIPS)
            self.assertEqual(longer[:len(blob)], blob)
            for key in before:
                if key in ('animations', 'accessors', 'bufferViews'):
                    self.assertEqual(after[key][:len(before[key])], before[key], key)
                elif key != 'buffers':
                    self.assertEqual(after[key], before[key], key)
            self.assertEqual([a['name'] for a in after['animations']],
                             [a['name'] for a in before['animations']] + list(k.CASTING_CLIPS))
            # the same curves, on the kit's joints of the same names
            for name in k.CASTING_CLIPS:
                ours = [(after['nodes'][n]['name'], *rest) for n, *rest in tracks(after, longer, name)]
                theirs = [(library[0]['nodes'][n]['name'], *rest) for n, *rest in tracks(*library, name)]
                self.assertEqual(ours, theirs)
            with self.assertRaisesRegex(ValueError, 'already has'):
                k.add_clips(after, longer, *library, k.CASTING_CLIPS)

    def test_a_kit_without_a_library_ships_as_built(self):
        with tempfile.TemporaryDirectory() as temp:
            source, out = Path(temp) / 'hero.glb', Path(temp) / 'out.glb'
            data = k.share_textures.write_glb({'asset': {'version': '2.0'}}, b'abcd')
            source.write_bytes(data)
            self.assertEqual(k.ship_glb(source, out, [(Path(temp) / 'none.glb', k.CASTING_CLIPS)]), [])
            self.assertEqual(out.read_bytes(), data)
            # One of two is not enough: the game finds clips by their place.
            there = ROOT / k.CASTING / f'{KITS[0]}.glb'
            with contextlib.redirect_stdout(io.StringIO()) as said:
                k.ship_glb(source, out, [(there, k.CASTING_CLIPS), (Path(temp) / 'none.glb', k.DAGGER_CLIPS)])
            self.assertEqual(out.read_bytes(), data)
            self.assertIn('none.glb', said.getvalue())

    def test_every_kit_ships_both_libraries_in_the_games_order(self):
        for kit in KITS:
            with tempfile.TemporaryDirectory() as temp:
                out = Path(temp) / f'{kit}.glb'
                k.ship_glb(ROOT / k.PREBUILT / kit / f'{kit}.glb', out,
                           [(ROOT / folder / f'{kit}.glb', clips) for folder, clips in k.LIBRARIES])
                shipped, _ = k.share_textures.read_glb(out.read_bytes())
                self.assertEqual([a['name'] for a in shipped['animations']][10:],
                                 [*k.CASTING_CLIPS, *k.DAGGER_CLIPS])

    def test_the_dagger_library_holds_the_stance_and_its_strikes_meet_it(self):
        for kit in KITS:
            document, _ = self.libraries[kit, k.DAGGERS]
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.DAGGER_CLIPS)
            self.assertEqual(DAGGER_KEYS.ORDER, k.DAGGER_CLIPS)
            self.assertNotIn('meshes', document)
            self.assertLess((ROOT / k.DAGGERS / f'{kit}.glb').stat().st_size, 620_000)
            ready = self.pose(kit, 'Dagger_Ready', 0)
            for name, spec in DAGGER_KEYS.CLIPS.items():
                end = self.pose(kit, name, spec['length'] / 1000)
                if 'strike' in spec:
                    # within the stance's own breathing
                    distance, _ = self.apart(end, ready)
                    self.assertLess(distance, 0.03, f'{kit} {name}')
                    self.assertLessEqual(spec['strike'], 80)
            hold = [t / 1000 for t in DAGGER_KEYS.CLIPS['Dagger_Call_Charge']['hold']]
            for a, b in ((self.pose(kit, 'Dagger_Call_Charge', hold[0]), self.pose(kit, 'Dagger_Call_Charge', hold[1])),
                         (self.pose(kit, 'Dagger_Call_Charge', hold[0]), self.pose(kit, 'Dagger_Call_Release', 0))):
                distance, _ = self.apart(a, b)
                self.assertLess(distance, 0.004, kit)

    def test_the_dagger_stances_close_and_every_move_between_them_meets_both(self):
        own = {'ready': 'Dagger_Ready', 'relaxed': 'Dagger_Idle', 'rest': 'Dagger_Rest', 'aloft': 'Dagger_Jump'}
        for kit in KITS:
            stood = {posture: self.pose(kit, name, 0) for posture, name in own.items()}
            for name, at, posture in (
                    # each loop ends as it starts
                    *((name, 1, posture) for posture, name in own.items()),
                    ('Dagger_To_Ready', 0, 'relaxed'), ('Dagger_To_Ready', 1, 'ready'),
                    ('Dagger_To_Idle', 0, 'ready'), ('Dagger_To_Idle', 1, 'relaxed'),
                    ('Dagger_Draw', 0, 'rest'), ('Dagger_Draw', 1, 'relaxed'),
                    ('Dagger_Draw_Ready', 0, 'rest'), ('Dagger_Draw_Ready', 1, 'ready'),
                    ('Dagger_Stow', 0, 'relaxed'), ('Dagger_Stow', 1, 'rest'),
                    ('Dagger_Jump_Start', 1, 'aloft'),
                    ('Dagger_Jump_Land', 1, 'relaxed'), ('Dagger_Ready_Land', 1, 'ready')):
                there = self.pose(kit, name, at * DAGGER_KEYS.CLIPS[name]['length'] / 1000)
                distance, turn = self.apart(there, stood[posture])
                self.assertLess(distance, 0.004, f'{kit} {name} at {at} is not {posture}')
                self.assertGreater(turn, 0.9995, f'{kit} {name} at {at} is not {posture}')

    def test_the_dagger_stances_stand_still_and_no_joint_jumps(self):
        standing = ('Dagger_Idle', 'Dagger_Ready', 'Dagger_Rest', 'Dagger_Draw', 'Dagger_Stow')
        stepping = ('Dagger_To_Ready', 'Dagger_To_Idle', 'Dagger_Draw_Ready')
        for kit in KITS:
            for name in (*standing, *stepping, 'Dagger_Jump_Land', 'Dagger_Ready_Land'):
                length = DAGGER_KEYS.CLIPS[name]['length'] / 1000
                poses = [self.pose(kit, name, min(n / 60, length)) for n in range(round(length * 60) + 1)]
                for a, b in zip(poses, poses[1:]):
                    for side in 'lr':
                        moved = sum((x - y) ** 2 for x, y in zip(a[f'ball_{side}'][0], b[f'ball_{side}'][0])) ** 0.5
                        self.assertLess(moved, 0.004 if name in standing else 0.12, f'{kit} {name} {side}')
                    # a hand may be quick, but never leaps
                    for hand in ('hand_l', 'hand_r'):
                        moved = sum((x - y) ** 2 for x, y in zip(a[hand][0], b[hand][0])) ** 0.5
                        self.assertLess(moved, 0.16, f'{kit} {name} {hand}')

    def test_the_game_and_the_dagger_clips_agree_on_the_sheathed_pair(self):
        # The clips reach for the daggers where the game hangs them, and
        # the game moves them to the hands when the clips' hands close.
        source = (ROOT / 'crates/arena-client/src/held_weapon.rs').read_text()
        pair = source.split('const BACK_PAIR')[1].split('];')[0]
        game = [[float(v) for v in re.findall(r'-?\d+\.\d+', part)] for part in pair.split('BackPose {')[1:]]
        blender = (ROOT / 'scripts/blender/dagger_clips.py').read_text()
        module = ast.parse(blender)
        back = next(ast.literal_eval(node.value) for node in module.body if isinstance(node, ast.Assign)
                    and getattr(node.targets[0], 'id', None) == 'BACK')
        self.assertEqual([self.flat(back[side]) for side in 'rl'], game)
        source = (ROOT / 'crates/arena-client/src/stances.rs').read_text().split('#[cfg(test)]')[0]
        for clip, name in (('DaggerDraw', 'Draw'), ('DaggerDrawReady', 'Draw_Ready'), ('DaggerStow', 'Stow')):
            rust = re.search(rf'Clip::{clip},\s*length: ([\d.]+),\s*takes: Some\(\[([\d.]+), ([\d.]+)\]\)', source)
            spec = DAGGER_KEYS.CLIPS[f'Dagger_{name}']
            for game, keys in zip(map(float, rust.groups()), (spec['length'], *spec['takes'])):
                self.assertAlmostEqual(game, keys / 1000, delta=0.0015, msg=name)

    def test_the_two_draws_hold_the_same_arms_where_the_game_goes_from_one_to_the_other(self):
        source = (ROOT / 'crates/arena-client/src/stances.rs').read_text()
        rust = re.search(r'DAGGERS_CROSS: Crossing = Crossing \{\s*over: \[([\d.]+), ([\d.]+)\],\s*feet: ([\d.]+),\s*'
                         r'lowered: ([\d.]+)', source)
        over, over_ready, feet, lowered = map(float, rust.groups())
        draw, ready = (DAGGER_KEYS.CLIPS[name] for name in ('Dagger_Draw', 'Dagger_Draw_Ready'))
        marks = [(0, 0), *((a / 1000, b / 1000) for a, b in zip(draw['takes'], ready['takes'])), (over, over_ready),
                 (draw['length'] / 1000, ready['length'] / 1000)]

        def apart(a, b, joint):
            return sum((x - y) ** 2 for x, y in zip(a[joint][0], b[joint][0])) ** 0.5
        for kit in KITS:
            for (t, m), (t_end, m_end) in zip(marks[:-2], marks[1:]):
                for share in (0, 0.25, 0.5, 0.75, 1):
                    time, mapped = t + (t_end - t) * share, m + (m_end - m) * share
                    a, b = self.pose(kit, 'Dagger_Draw', time), self.pose(kit, 'Dagger_Draw_Ready', mapped)
                    for side in 'lr':
                        self.assertLess(apart(a, b, f'hand_{side}'), 0.07, f'{kit} {side} hand at {time}')
                        if mapped <= feet:
                            self.assertLess(apart(a, b, f'foot_{side}'), 0.002, f'{kit} {side} foot at {time}')
            # past that its arms are on their way to the relaxed stance
            a, b = self.pose(kit, 'Dagger_Draw', lowered), self.pose(kit, 'Dagger_To_Ready', 0)
            for side in 'lr':
                self.assertLess(apart(a, b, f'hand_{side}'), 0.32, f'{kit} {side}')
                self.assertLess(apart(a, b, f'foot_{side}'), 0.002, f'{kit} {side}')

    def flat(self, value):
        if isinstance(value, (int, float)):
            return [float(value)]
        return [v for part in (value.values() if isinstance(value, dict) else value) for v in self.flat(part)]

    def test_the_daggers_gaits_keep_the_kits_own_legs(self):
        legs = [f'{joint}_{side}' for joint in ('thigh', 'calf', 'foot', 'ball') for side in 'lr']
        for kit in KITS:
            body, buffers = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            for name in ('Move_Forward', 'Move_Backward', 'Strafe_Left', 'Strafe_Right'):
                own = tracks(body, buffers[0], name)
                for seconds in (0.0, 0.3, 0.6):
                    world = contracts.world_pose(body, own, seconds)
                    kits = {node['name']: world[i] for i, node in enumerate(body['nodes'])}
                    armed = self.pose(kit, f'Dagger_{name}', seconds)
                    for joint in legs:
                        apart = sum((x - y) ** 2 for x, y in zip(kits[joint][0], armed[joint][0])) ** 0.5
                        self.assertLess(apart, 0.002, f'{kit} {name} {joint}')


if __name__ == '__main__':
    unittest.main()
