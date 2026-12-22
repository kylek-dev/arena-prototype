"""Renderer-free regressions for the actual Blender export/build adaptation."""

import importlib.util
import json
from pathlib import Path
import struct
import unittest


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('prepare_weapon', ROOT / 'scripts/prepare_weapon.py')
prepare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare)


def glb(document):
    payload = json.dumps(document).encode()
    payload += b' ' * (-len(payload) % 4)
    return struct.pack('<IIIII', 0x46546C67, 2, 20 + len(payload), len(payload), 0x4E4F534A) + payload


def document(data):
    size = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + size]), data[20 + size:]


class WeaponExportTests(unittest.TestCase):
    def test_finished_weapons_ship_as_built_and_bad_folders_fail(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            source, target = Path(tmp) / 'weapons', Path(tmp) / 'public'
            (source / 'great').mkdir(parents=True)
            marked = glb({'nodes': [{'name': 'Great', 'mesh': 0, 'children': [1]}, {'name': 'Glow', 'mesh': 1}],
                          'scenes': [{'nodes': [0]}]})
            (source / 'great' / 'great.glb').write_bytes(marked)
            self.assertEqual(prepare.finished_weapons(source, target), ['great'])
            self.assertEqual((target / 'great.glb').read_bytes(), marked)
            (source / 'empty').mkdir()
            with self.assertRaisesRegex(ValueError, 'empty.glb is missing'):
                prepare.finished_weapons(source, target)
            (source / 'empty' / 'empty.glb').write_bytes(b'not a glb')
            with self.assertRaisesRegex(ValueError, 'not a GLB'):
                prepare.finished_weapons(source, target)
            # A weapon that does not mark the part that glows is refused.
            (source / 'empty' / 'empty.glb').write_bytes(glb({'nodes': [{'name': 'Empty', 'mesh': 0}], 'scenes': [{'nodes': [0]}]}))
            with self.assertRaisesRegex(ValueError, 'no Glow part'):
                prepare.finished_weapons(source, target)

    def test_a_glow_part_is_a_mesh_node_named_glow_reachable_from_the_scene(self):
        parts = lambda nodes, roots=(0,): prepare.glow_parts(glb({'nodes': nodes, 'scenes': [{'nodes': list(roots)}]}))
        self.assertEqual(parts([{'name': 'Sword', 'mesh': 0, 'children': [1, 2]}, {'name': 'Glow', 'mesh': 1},
                                {'name': 'Glow.001', 'mesh': 2}]), ['Glow', 'Glow.001'])
        self.assertEqual(parts([{'name': 'Glow.Dawn swept blade', 'mesh': 0}]), ['Glow.Dawn swept blade'])
        self.assertEqual(parts([{'name': 'Glower', 'mesh': 0}, {'name': 'glow', 'mesh': 1}], (0, 1)), [])
        self.assertEqual(parts([{'name': 'Sword', 'mesh': 0}, {'name': 'Glow', 'mesh': 1}]), [])   # not in the scene
        self.assertEqual(parts([{'name': 'Glow', 'children': [1]}, {'name': 'Blade', 'mesh': 0}]), [])  # no mesh of its own

    def test_every_shipped_weapon_marks_the_part_that_glows(self):
        # The user's decision of 2026-12-21 (ADR 0150): the glow draws exactly the marked part.
        for folder in sorted((ROOT / 'assets/weapons').iterdir()):
            self.assertEqual(prepare.glow_parts((folder / f'{folder.name}.glb').read_bytes()), ['Glow'], folder.name)
        staff = prepare.glow_parts(prepare.staff_glb((ROOT / 'assets/Aetherthorn.glb').read_bytes()))
        self.assertEqual(staff, ['Glow.Primary six sided power crystal'])
        glaive = prepare.glow_parts(prepare.weapon_glb((ROOT / prepare.SOURCE).read_bytes()))
        for side in ('Dawn', 'Dusk'):
            self.assertIn(f'Glow.{side} swept blade', glaive)
            self.assertIn(f'Glow.{side} jade face.001', glaive)
            self.assertNotIn(f'Glow.{side} armored root', glaive)
        self.assertEqual(len(glaive), 30)

    def test_the_tracked_greatsword_is_a_finished_weapon(self):
        glb = ROOT / 'assets/weapons/gladiator-greatsword/gladiator-greatsword.glb'
        doc, _ = document(glb.read_bytes())
        # The root, and its blade marked as the part that glows (scripts/weapons/mark_glow.py).
        root, = doc['scenes'][doc.get('scene', 0)]['nodes']
        self.assertEqual(doc['nodes'][root]['name'], 'Greatsword')
        self.assertEqual([doc['nodes'][i]['name'] for i in doc['nodes'][root]['children']], ['Glow'])
        self.assertEqual(len(doc['materials']), 1)
        self.assertNotIn('skins', doc)                    # rigid: the client parents it under the hand socket
        self.assertLessEqual(sum(doc['accessors'][p['indices']]['count'] for m in doc['meshes'] for p in m['primitives']) // 3, 5000)

    def test_the_tracked_dagger_is_a_finished_weapon_held_by_its_grip(self):
        glb = ROOT / 'assets/weapons/moonlit-voidblade/moonlit-voidblade.glb'
        doc, _ = document(glb.read_bytes())
        root, = doc['scenes'][doc.get('scene', 0)]['nodes']
        self.assertEqual(doc['nodes'][root]['name'], 'MoonlitVoidblade')
        self.assertEqual([doc['nodes'][i]['name'] for i in doc['nodes'][root]['children']], ['Glow'])
        self.assertNotIn('skins', doc)
        parts = [p for m in doc['meshes'] for p in m['primitives']]
        self.assertEqual({p['material'] for p in parts}, {0})  # the blade keeps the dagger's material
        self.assertLessEqual(sum(doc['accessors'][p['indices']]['count'] for p in parts) // 3, 5000)
        self.assertTrue(all('NORMAL' in p['attributes'] for p in parts))   # its normal map was baked against these
        spans = [doc['accessors'][p['attributes']['POSITION']] for p in parts]
        top, bottom = max(s['max'][1] for s in spans), min(s['min'][1] for s in spans)
        # The socket's frame: the hand at the origin, the blade along +Y, the orb behind the fist.
        self.assertAlmostEqual(top - bottom, 0.57, places=3)
        self.assertGreater(top, 0.35)
        self.assertLess(bottom, -0.1)
        self.assertTrue(all(k not in doc['nodes'][i] for i in (root, *doc['nodes'][root]['children'])
                            for k in ('translation', 'rotation', 'scale', 'matrix')))

    def test_staff_keeps_only_complete_weapon_hierarchy_and_preserves_source(self):
        path = ROOT / 'assets/Aetherthorn.glb'
        source = path.read_bytes()
        original, binary = document(source)
        result = prepare.staff_glb(source)
        game, game_binary = document(result)
        self.assertEqual(len(result), struct.unpack_from('<I', result, 8)[0])
        self.assertEqual(binary, game_binary)
        self.assertEqual(game['materials'], original['materials'])
        self.assertEqual(game['scenes'][0]['nodes'], [0])
        self.assertEqual(game['nodes'][0]['name'], 'Crystal Staff')
        children = game['nodes'][0]['children']
        self.assertEqual(children, list(range(1, len(game['nodes']))))
        names = {node['name'] for node in game['nodes']}
        self.assertTrue({'Glow.Primary six sided power crystal', 'Gold pointed ferrule', 'Long wrapped handgrip'} <= names)
        self.assertFalse({'Cube', 'Display plinth', 'Plinth gold rim'} & names)
        self.assertTrue(all('mesh' in game['nodes'][i] for i in children))
        self.assertEqual(source, path.read_bytes())

    def test_staff_rejects_missing_root_and_presentation_geometry(self):
        source = (ROOT / 'assets/Aetherthorn.glb').read_bytes()
        original, _ = document(source)
        for replacement in ['Unrelated', 'Display plinth']:
            data = json.loads(json.dumps(original))
            node = next(n for n in data['nodes'] if n['name'] == ('Crystal Staff' if replacement == 'Unrelated' else 'Tapered lacquer shaft'))
            node['name'] = replacement
            payload = json.dumps(data).encode()
            payload += b' ' * (-len(payload) % 4)
            wrong = struct.pack('<IIIII', 0x46546C67, 2, 20 + len(payload), len(payload), 0x4E4F534A) + payload
            with self.assertRaises(ValueError):
                prepare.staff_glb(wrong)

    def test_actual_export_keeps_weapon_materials_and_binary_but_no_studio(self):
        source = (ROOT / prepare.SOURCE).read_bytes()
        original, binary = document(source)
        result = prepare.weapon_glb(source)
        game, game_binary = document(result)
        self.assertEqual(binary, game_binary)
        self.assertEqual(len(result), struct.unpack_from('<I', result, 8)[0])
        self.assertEqual(len(game['scenes']), 1)
        self.assertEqual(game['scene'], 0)
        self.assertEqual(game['scenes'][0]['nodes'], list(range(len(game['nodes']))))
        names = {node['name'] for node in game['nodes']}
        self.assertTrue({'Central handgrip', 'Glow.Dawn swept blade', 'Glow.Dusk swept blade'} <= names)
        self.assertFalse({'Cube', 'Backdrop', 'Hero camera'} & names)
        self.assertTrue(all('mesh' in n and 'camera' not in n and 'children' not in n for n in game['nodes']))
        self.assertEqual(game['materials'], original['materials'])
        self.assertEqual(game['extensionsUsed'], original['extensionsUsed'])
        bounds = [game['accessors'][p['attributes']['POSITION']] for n in game['nodes'] for p in game['meshes'][n['mesh']]['primitives']]
        self.assertAlmostEqual(max(a['max'][0] for a in bounds) - min(a['min'][0] for a in bounds), 9.3, places=5)
        self.assertEqual(source, (ROOT / prepare.SOURCE).read_bytes())

    def test_invalid_export_is_rejected_instead_of_shipping_the_wrong_scene(self):
        with self.assertRaises(ValueError):
            prepare.weapon_glb(struct.pack('<III', 0, 2, 12))
        source = (ROOT / prepare.SOURCE).read_bytes()
        original, _ = document(source)
        for scene in original['scenes']:
            scene['name'] = 'Unrelated scene'
        payload = json.dumps(original).encode()
        payload += b' ' * (-len(payload) % 4)
        wrong = struct.pack('<IIIII', 0x46546C67, 2, 20 + len(payload), len(payload), 0x4E4F534A) + payload
        with self.assertRaisesRegex(ValueError, 'named Verdant Eclipse scene'):
            prepare.weapon_glb(wrong)
