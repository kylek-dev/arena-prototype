"""The casting clips (ADR 0134), weapon moves (ADR 0139) and stances (ADR 0143): what the libraries hold, and that adding them leaves a kit as it was."""
import importlib.util
import json
from pathlib import Path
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
KITS = [p.parent.name for p in sorted((ROOT / k.PREBUILT).glob('*/kit.json'))]
# A kit made from another (the undead) takes that kit's clips (character_kits.prebuilt).
DONOR = {p.parent.name: json.loads(p.read_text()).get('clips', p.parent.name)
         for p in (ROOT / k.PREBUILT).glob('*/kit.json')}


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
            document, buffers = q.read_asset(ROOT / k.CASTING / f'{DONOR[kit]}.glb')
            cls.libraries[kit] = (document, buffers[0])
            for name in k.CASTING_CLIPS:
                cls.tracks[kit, name] = tracks(document, buffers[0], name)

    def pose(self, kit, name, seconds):
        document, _ = self.libraries[kit]
        world = contracts.world_pose(document, self.tracks[kit, name], seconds)
        return {node['name']: world[i] for i, node in enumerate(document['nodes'])}

    def apart(self, a, b):
        """The largest distance between two poses' joints (m), and turn between them (dot)."""
        return (max(sum((x - y) ** 2 for x, y in zip(a[j][0], b[j][0])) ** 0.5 for j in a),
                min(abs(sum(x * y for x, y in zip(a[j][1], b[j][1]))) for j in a))

    def test_every_finished_kit_has_its_library_on_its_own_skeleton(self):
        self.assertTrue(KITS)
        for kit in KITS:
            document, _ = self.libraries[kit]
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.CASTING_CLIPS)
            self.assertEqual(tuple(KEYS.CLIPS), k.CASTING_CLIPS)
            self.assertNotIn('meshes', document)
            body, _ = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            joints = {body['nodes'][i]['name']: body['nodes'][i] for i in body['skins'][0]['joints']}
            self.assertEqual({n['name'] for n in document['nodes']},
                             {name for name in joints if not name.startswith('shoulder_')})
            for node in document['nodes']:
                for key in ('translation', 'rotation'):
                    self.assertEqual(node.get(key), joints[node['name']].get(key), node['name'])
            # two kits cost the browser little: one is a small part of its body's file
            self.assertLess((ROOT / k.CASTING / f'{DONOR[kit]}.glb').stat().st_size, 260_000)

    def test_clips_meet_idle_and_each_other_and_holds_close(self):
        for kit in KITS:
            body, buffers = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            world = contracts.world_pose(body, tracks(body, buffers[0], 'Idle'), 0.0)
            names = {n['name'] for n in self.libraries[kit][0]['nodes']}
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
            library = k.share_textures.read_glb((ROOT / k.CASTING / f'{DONOR[kit]}.glb').read_bytes())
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
            none = [(Path(temp) / 'none.glb', ('A',))]
            self.assertEqual(k.ship_glb(source, out, none), [])
            self.assertEqual(out.read_bytes(), data)
            # with some of them its later clips would sit in others' places
            with self.assertRaisesRegex(ValueError, 'is missing'):
                k.ship_glb(source, out, [(source, ('A',)), *none])

    def test_a_weapon_move_ends_where_it_begins_and_its_upper_half_leaves_the_legs(self):
        legs = {'root', 'pelvis', *(f'{j}_{s}' for j in ('thigh', 'calf', 'foot', 'ball') for s in 'lr')}
        for kit in KITS:
            document, buffers = q.read_asset(ROOT / k.WEAPONS / f'{DONOR[kit]}.glb')
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.WEAPON_CLIPS)
            self.assertNotIn('meshes', document)
            names = [n['name'] for n in document['nodes']]
            for clip in k.WEAPON_CLIPS:
                rows_of = tracks(document, buffers[0], clip)
                world = [contracts.world_pose(document, rows_of, t) for t in (0.0, 1.0, 1.12, 0.367)]
                start, end, after, blow = ({n: w[i] for i, n in enumerate(names)} for w in world)
                for other in (end, after):
                    distance, turn = self.apart(start, other)
                    self.assertLess(distance, 0.004, f'{kit} {clip}')
                    self.assertGreater(turn, 0.9995, f'{kit} {clip}')
                # the blow: the right hand is out in front, well ahead of where it began
                self.assertGreater(blow['hand_r'][0][2] - start['hand_r'][0][2], 0.3, f'{kit} {clip}')
                moved = {names[n] for n, *_ in rows_of}
                self.assertEqual(moved, set(names) - legs if clip.endswith('_Upper') else set(names))

    def test_one_cut_of_the_pair_ends_where_the_other_begins(self):
        legs = {'root', 'pelvis', *(f'{j}_{s}' for j in ('thigh', 'calf', 'foot', 'ball') for s in 'lr')}
        # the pair goes with the stances, and the last of its cuts comes home to the right one's guard
        self.assertEqual([p.stem for p in sorted((ROOT / k.PAIRS).glob('*.glb'))], self.stances())
        for kit in self.stances():
            document, buffers = q.read_asset(ROOT / k.PAIRS / f'{kit}.glb')
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.PAIR_CLIPS)
            self.assertNotIn('meshes', document)
            names = [n['name'] for n in document['nodes']]

            def pose(clip, at, of=(document, buffers[0])):
                world = contracts.world_pose(of[0], tracks(*of, clip), at)
                return {n: world[i] for i, n in enumerate(names)}
            first, data = q.read_asset(ROOT / k.WEAPONS / f'{kit}.glb')
            self.assertEqual([n['name'] for n in first['nodes']], names)
            right = (first, data[0])
            for part in ('', '_Upper'):
                for a, at, b, start in (
                        (pose(f'Dagger_Pair_Right{part}', 1.0), 'right', f'Dagger_Pair_Left{part}', 0.0),
                        (pose(f'Dagger_Pair_Left{part}', 1.0), 'left', f'Dagger_Pair_Right{part}', 0.0),
                        (pose(f'Dagger_Slash_Left{part}', 0.6), 'parting', f'Dagger_Pair_Left{part}', 0.6)):
                    distance, turn = self.apart(a, pose(b, start))
                    self.assertLess(distance, 0.004, f'{at}{part}')
                    self.assertGreater(turn, 0.9995, f'{at}{part}')
                for a, b in ((pose(f'Dagger_Slash_Left{part}', 1.0), pose(f'Dagger_Slash_Right{part}', 0.0, right)),
                             (pose(f'Dagger_Pair_Right{part}', 0.6), pose(f'Dagger_Slash_Right{part}', 0.6, right))):
                    self.assertLess(self.apart(a, b)[0], 0.03, part)
                # the blow: the left hand is out in front
                blow = pose(f'Dagger_Pair_Left{part}', 0.367)
                self.assertGreater(blow['hand_l'][0][2] - blow['spine_03'][0][2], 0.4, part)
            for clip in k.PAIR_CLIPS:
                moved = {names[n] for n, *_ in tracks(document, buffers[0], clip)}
                self.assertEqual(moved, set(names) - legs if clip.endswith('_Upper') else set(names))

    def test_a_run_with_daggers_keeps_the_gaits_legs_and_step_and_closes(self):
        self.assertEqual([p.stem for p in sorted((ROOT / k.RUNS).glob('*.glb'))], self.stances())
        gaits = dict(zip(k.RUN_CLIPS, ('Move_Forward', 'Move_Backward', 'Strafe_Left', 'Strafe_Right')))
        arms = tuple(f'{joint}_{s}' for s in 'lr' for joint in (
            'upperarm', 'lowerarm', 'hand', 'index', 'middle', 'ring', 'pinky', 'thumb'))
        for kit in self.stances():
            path = ROOT / k.RUNS / f'{kit}.glb'
            self.assertLess(path.stat().st_size, 180_000)
            document, buffers = q.read_asset(path)
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.RUN_CLIPS)
            self.assertNotIn('meshes', document)
            whole, blob = k.share_textures.read_glb((ROOT / k.PREBUILT / kit / f'{kit}.glb').read_bytes())

            def pose(of, data, clip, seconds):
                world = contracts.world_pose(of, tracks(of, data, clip), seconds)
                return {n['name']: world[i] for i, n in enumerate(of['nodes']) if 'name' in n}
            for clip, gait in gaits.items():
                ends = [max(times[-1] for _, _, times, _ in tracks(*of)) for of in (
                    (document, buffers[0], clip), (whole, blob, gait))]
                self.assertAlmostEqual(*ends, 4)
                distance, turn = self.apart(pose(document, buffers[0], clip, 0), pose(document, buffers[0], clip, ends[0]))
                self.assertLess(distance, 0.001, clip)
                self.assertGreater(turn, 0.9999, clip)
                for at in (0.0, 0.25, 0.6):
                    ours, theirs = pose(document, buffers[0], clip, at), pose(whole, blob, gait, at)
                    # backwards the arms hang from the shoulders of a stance, not of the gait (ADR 0174)
                    own = arms + (('clavicle_l', 'clavicle_r') if clip == 'Dagger_Run_Backward' else ())
                    body = [n for n in ours if not (n.endswith(('_l', '_r')) and n.startswith(
                        tuple(a[:-2] for a in own)))]
                    self.assertIn('foot_l', body)
                    distance, turn = self.apart({n: ours[n] for n in body}, {n: theirs[n] for n in body})
                    self.assertLess(distance, 0.004, f'{clip} {at}')
                    self.assertGreater(turn, 0.9995, f'{clip} {at}')

    def test_a_jump_begins_and_ends_on_the_ground_in_its_stance(self):
        for kit in self.stances():
            def poses(path):
                document, buffers = q.read_asset(path)

                def pose(clip, seconds):
                    world = contracts.world_pose(document, tracks(document, buffers[0], clip), seconds)
                    return {n['name']: world[i] for i, n in enumerate(document['nodes']) if 'name' in n}
                return pose
            jump, stance = poses(ROOT / k.RUNS / f'{kit}.glb'), poses(ROOT / k.STANCES / f'{kit}.glb')
            for name, stands in (('Dagger', 'Dagger_Out'), ('Rest', 'Dagger_Away')):
                start, land = f'{name}_Jump_Start', f'{name}_Jump_Land'
                still = stance(stands, 0)
                feet = [n for n in still if n.startswith(('ball_', 'foot_'))]
                for clip, at in ((start, 0), (land, 0.3), (land, 38 / 30)):
                    now = jump(clip, at)
                    self.assertLess(self.apart({n: now[n] for n in feet if n.startswith('ball_')},
                                               {n: still[n] for n in feet if n.startswith('ball_')})[0], 0.02, f'{clip} {at}')
                body = [n for n in still if n.startswith(('pelvis', 'spine', 'thigh', 'calf', 'foot', 'ball'))]
                end = jump(land, 38 / 30)
                self.assertLess(self.apart({n: end[n] for n in body}, {n: still[n] for n in body})[0], 0.03, name)
                # one movement: the landing goes on where the flight ends
                self.assertLess(self.apart(jump(start, 40 / 30), jump(land, 0))[0], 0.06, name)

    def test_a_kit_has_every_optional_library_or_none(self):
        with tempfile.TemporaryDirectory() as temp:
            some = [(Path(temp), ('A',)), k.OPTIONAL_LIBRARIES[0]]
            with self.assertRaisesRegex(ValueError, 'some of the optional'):
                k.prebuilt(Path(temp), optional=some)

    def test_the_shoulders_helpers_come_last_and_no_clip_moves_them(self):
        document, _ = k.share_textures.read_glb(
            (ROOT / k.PREBUILT / 'meshy-human-female/meshy-human-female.glb').read_bytes())
        names = [document['nodes'][i]['name'] for i in document['skins'][0]['joints']]
        self.assertEqual((len(names), names[65:]), (67, ['shoulder_l', 'shoulder_r']))
        moved = {document['nodes'][c['target']['node']]['name']
                 for a in document['animations'] for c in a['channels']}
        self.assertFalse(moved & set(names[65:]))
        for folder, _ in (*k.LIBRARIES, *k.OPTIONAL_LIBRARIES):
            library, _ = k.share_textures.read_glb((folder / 'meshy-human-female.glb').read_bytes())
            self.assertFalse({n['name'] for n in library['nodes']} & set(names[65:]))

    def stances(self):
        return [p.stem for p in sorted((ROOT / k.STANCES).glob('*.glb'))]

    def test_a_move_between_two_stances_starts_and_ends_in_them(self):
        self.assertIn('meshy-human-female', self.stances())
        for kit in self.stances():
            self.assertIn(kit, KITS)
            path = ROOT / k.STANCES / f'{kit}.glb'
            self.assertLess(path.stat().st_size, 500_000)
            document, buffers = q.read_asset(path)
            self.assertEqual(tuple(a['name'] for a in document['animations']), k.STANCE_CLIPS)
            joints = [i for i, n in enumerate(document['nodes']) if not n['name'].startswith(('socket_', 'face_'))]
            self.assertEqual(len(joints), 65)

            def pose(clip, at):
                rows_of = tracks(document, buffers[0], clip)
                seconds = at * max(times[-1] for _, _, times, _ in rows_of)
                world = contracts.world_pose(document, rows_of, seconds)
                return {document['nodes'][i]['name']: world[i] for i in joints}
            for clip, start, end in (
                    ('Dagger_Away', 'Dagger_Away', 'Dagger_Away'), ('Dagger_Out', 'Dagger_Out', 'Dagger_Out'),
                    ('Dagger_Ready', 'Dagger_Ready', 'Dagger_Ready'), ('Dagger_To_Ready', 'Dagger_Out', 'Dagger_Ready'),
                    ('Dagger_To_Out', 'Dagger_Ready', 'Dagger_Out'), ('Dagger_Draw', 'Dagger_Away', 'Dagger_Out'),
                    ('Dagger_Draw_Ready', 'Dagger_Away', 'Dagger_Ready'), ('Dagger_Stow', 'Dagger_Out', 'Dagger_Away')):
                for at, stance in ((0, start), (1, end)):
                    distance, turn = self.apart(pose(clip, at), pose(stance, 0))
                    # as accepted; the client fades over what is left
                    self.assertLess(distance, 0.01, f'{clip} {at}')
                    self.assertGreater(turn, 0.998, f'{clip} {at}')
            legs = {'root', 'pelvis', *(f'{j}_{s}' for j in ('thigh', 'calf', 'foot', 'ball') for s in 'lr')}
            for clip in k.STANCE_CLIPS:
                moved = {document['nodes'][n]['name'] for n, *_ in tracks(document, buffers[0], clip)}
                self.assertEqual(bool(moved & legs), not clip.endswith('_Upper'), clip)

    def test_every_other_clip_of_a_kit_with_stances_holds_their_sockets_and_face_at_rest(self):
        for kit in self.stances():
            document, blob = k.share_textures.read_glb((ROOT / k.PREBUILT / kit / f'{kit}.glb').read_bytes())
            for folder, clips in (*k.LIBRARIES, *k.OPTIONAL_LIBRARIES):
                library = k.share_textures.read_glb((folder / f'{kit}.glb').read_bytes())
                blob = k.add_clips(document, blob, *library, clips)
            controls = {'socket_weapon_l', 'socket_weapon_r', 'face_eyes', 'face_mouth', 'face_brow'}
            own = len(document['animations']) - len(k.STANCE_CLIPS)  # the stances are last
            for n, animation in enumerate(document['animations']):
                at = {}
                for node, path, times, values in tracks(document, blob, animation['name']):
                    node = document['nodes'][node]
                    if node['name'] in controls:
                        at.setdefault(node['name'], set()).add(path)
                        if n < own:
                            self.assertEqual(len(times), 1, animation['name'])
                            for a, b in zip(values[0], node[path]):
                                self.assertAlmostEqual(a, b, 5)
                self.assertEqual(set(at), controls, animation['name'])
                self.assertEqual(at['socket_weapon_r'], {'rotation', 'translation'}, animation['name'])


if __name__ == '__main__':
    unittest.main()
