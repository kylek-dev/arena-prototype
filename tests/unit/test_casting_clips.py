"""The casting and dagger clips (ADR 0134, 0138): what the libraries hold, and that adding them leaves a kit as it was."""
import io
import contextlib
import importlib.util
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
            self.assertLess((ROOT / k.DAGGERS / f'{kit}.glb').stat().st_size, 420_000)
            ready = self.pose(kit, 'Dagger_Idle', 0)
            distance, turn = self.apart(ready, self.pose(kit, 'Dagger_Idle', DAGGER_KEYS.CLIPS['Dagger_Idle']['length'] / 1000))
            self.assertLess(distance, 0.004)
            self.assertGreater(turn, 0.9995)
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

    def test_the_daggers_gaits_keep_the_kits_own_legs(self):
        legs = [f'{joint}_{side}' for joint in ('thigh', 'calf', 'foot', 'ball') for side in 'lr']
        for kit in KITS:
            body, buffers = q.read_asset(ROOT / k.PREBUILT / kit / f'{kit}.glb')
            for name in ('Move_Forward', 'Strafe_Left', 'Jump', 'Jump_Land'):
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
