"""Synthetic glTFs exercise kit assembly helpers without downloaded assets."""
import importlib.util
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[2] / 'scripts'
sys.path.insert(0, str(SCRIPTS))
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location('character_kits', SCRIPTS / 'character_kits.py')
k = importlib.util.module_from_spec(spec)
spec.loader.exec_module(k)
q = k.q

IDENTITY = tuple(1.0 if i % 5 == 0 else 0.0 for i in range(16))
SHIFTED = IDENTITY[:12] + (0.0, -0.5, 0.0, 1.0)


def skeleton(binary, document, matrices=IDENTITY):
    """root > pelvis > (spine_03 > Head, thigh_l > calf_l > foot_l)."""
    names = ['root', 'pelvis', 'spine_03', 'Head', 'thigh_l', 'calf_l', 'foot_l']
    children = {0: [1], 1: [2, 4], 2: [3], 4: [5], 5: [6]}
    document['nodes'] = [{'name': n, 'translation': [0, 0, 0.1 * i],
                          **({'children': children[i]} if i in children else {})}
                         for i, n in enumerate(names)]
    document['nodes'].append({'name': 'Armature', 'children': [0]})
    document['scenes'] = [{'nodes': [7]}]
    data = struct.pack('<' + 'f' * 16 * len(names), *(matrices * len(names)))
    document['bufferViews'].append({'buffer': 0, 'byteOffset': len(binary),
                                    'byteLength': len(data)})
    binary.extend(data)
    document['accessors'].append({'bufferView': len(document['bufferViews']) - 1,
                                  'componentType': 5126, 'type': 'MAT4', 'count': len(names)})
    document['skins'] = [{'joints': list(range(len(names))),
                          'inverseBindMatrices': len(document['accessors']) - 1}]


def add(binary, document, values, fmt, kind, component):
    data = b''.join(struct.pack('<' + fmt, *v) for v in values)
    document['bufferViews'].append({'buffer': 0, 'byteOffset': len(binary),
                                    'byteLength': len(data)})
    binary.extend(data)
    accessor = {'bufferView': len(document['bufferViews']) - 1, 'componentType': component,
                'type': kind, 'count': len(values)}
    if kind == 'VEC3':
        accessor['min'] = [min(v[i] for v in values) for i in range(3)]
        accessor['max'] = [max(v[i] for v in values) for i in range(3)]
    document['accessors'].append(accessor)
    return len(document['accessors']) - 1


def body_document():
    """Four triangles weighted to Head, spine, calf (high and low) and foot."""
    binary, document = bytearray(), {'asset': {'version': '2.0'}, 'bufferViews': [],
                                     'accessors': [], 'meshes': [], 'materials': [
                                         {'name': 'MI_Superhero_Female'}]}
    skeleton(binary, document)
    positions, joints, indices = [], [], []
    for joint, y in [(3, 1.7), (2, 1.3), (5, 0.6), (5, 0.3), (6, 0.05)]:
        base = len(positions)
        positions += [(0, y, 0), (0.1, y, 0), (0, y + 0.01, 0)]
        joints += [(joint, 0, 0, 0)] * 3
        indices += [base, base + 1, base + 2]
    primitive = {'attributes': {
        'POSITION': add(binary, document, positions, '3f', 'VEC3', 5126),
        'JOINTS_0': add(binary, document, joints, '4B', 'VEC4', 5121),
        'WEIGHTS_0': add(binary, document, [(1, 0, 0, 0)] * len(positions), '4f', 'VEC4', 5126)},
        'indices': add(binary, document, [(i,) for i in indices], 'I', 'SCALAR', 5125),
        'material': 0}
    document['meshes'].append({'name': 'Body', 'primitives': [primitive]})
    document['nodes'].append({'name': 'Superhero_Female', 'mesh': 0, 'skin': 0})
    document['nodes'][7]['children'].append(len(document['nodes']) - 1)
    return document, [bytes(binary)]


def part_file(root, name, matrices=IDENTITY, node='Hair_Long'):
    binary, document = bytearray(), {'asset': {'version': '2.0'}, 'bufferViews': [],
                                     'accessors': [], 'materials': [{'name': 'MI_Hair_2'}]}
    skeleton(binary, document, matrices)
    primitive = {'attributes': {
        'POSITION': add(binary, document, [(0, 1.8, 0), (0.1, 1.8, 0), (0, 1.9, 0)],
                        '3f', 'VEC3', 5126)},
        'indices': add(binary, document, [(0,), (1,), (2,)], 'I', 'SCALAR', 5125),
        'material': 0}
    document['meshes'] = [{'name': node, 'primitives': [primitive]}]
    document['nodes'].append({'name': node, 'mesh': 0, 'skin': 0})
    document['buffers'] = [{'uri': f'{name}.bin', 'byteLength': len(binary)}]
    (root / f'{name}.bin').write_bytes(binary)
    path = root / f'{name}.gltf'
    path.write_text(json.dumps(document))
    return path


class KitTests(unittest.TestCase):
    def test_outfit_pieces_get_gender_neutral_names_and_unknown_pieces_fail(self):
        self.assertEqual(k.piece_name('Female_Ranger_Acc_Pauldrons'), 'Ranger_Pauldrons')
        self.assertEqual(k.piece_name('Male_Ranger_Acc_Pauldron'), 'Ranger_Pauldrons')
        self.assertEqual(k.piece_name('Male_Ranger_Feet_Boots'), 'Ranger_Feet')
        self.assertEqual(k.piece_name('Female_Ranger_Arms_Bracer'), 'Ranger_Bracers')
        self.assertEqual(k.piece_name('Male_Ranger_Body_Belt_1.001'), 'Ranger_Belt_1')
        self.assertEqual(k.piece_name('Female_Peasant_Legs'), 'Peasant_Legs')
        with self.assertRaises(ValueError):
            k.piece_name('Female_Ranger_Cape')

    def test_body_split_by_dominant_bone_and_calf_height(self):
        document, buffers = body_document()
        buffers = list(buffers)
        created = k.split_body(document, buffers, 'Superhero_Female')
        self.assertEqual(created, ['Body_Head', 'Body_Torso', 'Body_Calves',
                                   'Body_Shins', 'Body_Feet'])
        nodes = {n['name']: n for n in document['nodes'] if 'mesh' in n}
        self.assertNotIn('Superhero_Female', nodes)
        self.assertFalse(any(n.get('name') == 'Superhero_Female' for n in document['nodes']))
        meshes = {name: document['meshes'][n['mesh']] for name, n in nodes.items()}
        # Index-only: all regions share the body's vertex attributes and skin.
        attributes = {json.dumps(m['primitives'][0]['attributes']) for m in meshes.values()}
        self.assertEqual(len(attributes), 1)
        self.assertTrue(all(n['skin'] == 0 for n in nodes.values()))
        triangles = {name: [v[0] for v in q.mesh_values(document, buffers,
                                                          m['primitives'][0]['indices'])]
                     for name, m in meshes.items()}
        self.assertEqual(triangles['Body_Head'], [0, 1, 2])
        self.assertEqual(triangles['Body_Calves'], [6, 7, 8])
        self.assertEqual(triangles['Body_Shins'], [9, 10, 11])
        low, high = k.body_bounds(document, buffers)
        self.assertAlmostEqual(low, 0.05, places=6)
        self.assertAlmostEqual(high, 1.71, places=6)

    def test_parts_reuse_or_add_skins_by_bind_pose_and_reject_other_skeletons(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            document, buffers = body_document()
            buffers = list(buffers)
            added = k.attach(document, buffers, part_file(root, 'same'), lambda n: n)
            self.assertEqual(added, ['Hair_Long'])
            self.assertEqual(len(document['skins']), 1)
            k.attach(document, buffers, part_file(root, 'shifted', SHIFTED, 'Hair_Beard'),
                     lambda n: n)
            self.assertEqual(len(document['skins']), 2)
            self.assertEqual(document['skins'][1]['joints'], document['skins'][0]['joints'])
            beard = next(n for n in document['nodes'] if n.get('name') == 'Hair_Beard')
            self.assertEqual(beard['skin'], 1)
            self.assertEqual(q.values(document, buffers,
                                      document['skins'][1]['inverseBindMatrices'])[0], SHIFTED)
            # A second part with the same offset bind pose shares that skin.
            k.attach(document, buffers, part_file(root, 'again', SHIFTED, 'Hair_Buzzed'),
                     lambda n: n)
            self.assertEqual(len(document['skins']), 2)
            # Renaming to None skips a node entirely.
            self.assertEqual(k.attach(document, buffers, part_file(root, 'skip'),
                                      lambda n: None), [])
            # Several skins over one skeleton still retarget as one skeleton.
            self.assertEqual(set(q.joint_map(document)), {
                'root', 'pelvis', 'spine_03', 'Head', 'thigh_l', 'calf_l', 'foot_l'})
            other = json.loads((root / 'same.gltf').read_text())
            other['nodes'][3]['name'] = 'head'
            (root / 'other.gltf').write_text(json.dumps(other))
            (root / 'other.bin').write_bytes((root / 'same.bin').read_bytes())
            other['buffers'][0]['uri'] = 'other.bin'
            with self.assertRaises(ValueError):
                k.attach(document, buffers, root / 'other.gltf', lambda n: n)

    def test_rest_pose_adoption_and_material_slots(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            document, _ = body_document()
            source = json.loads(part_file(root, 'pose').read_text())
            source['nodes'][4]['translation'] = [0.2, 0.0, 0.3]
            (root / 'pose.gltf').write_text(json.dumps(source))
            k.adopt_rest_pose(document, root / 'pose.gltf')
            self.assertEqual(document['nodes'][4]['translation'], [0.2, 0.0, 0.3])
        self.assertEqual({k.MATERIALS[m] for m in ('MI_Superhero_Male', 'MI_Orc_Female')},
                         {'Skin'})
        self.assertEqual(k.MATERIALS['MI_Regular_Female'], 'Skin_Hands')
        # Outfit coverage: legs hide hips/thighs/calves, feet hide shins/feet.
        self.assertEqual(k.PIECES['Legs'], ('legs', ('Hips', 'Thighs', 'Calves')))
        self.assertEqual(k.PIECES['Feet'], ('feet', ('Shins', 'Feet')))
        self.assertEqual(k.PIECES['Belt_1'][1], ())

    def test_duplicate_materials_merge_after_rename(self):
        document = {'materials': [{'name': 'Hair_2', 'x': 1}, {'name': 'Hair_2', 'x': 1},
                                  {'name': 'Hair_2', 'x': 2}],
                    'meshes': [{'primitives': [{'material': 0}, {'material': 1},
                                               {'material': 2}]}]}
        k.deduplicate_materials(document)
        self.assertEqual(len(document['materials']), 2)
        self.assertEqual([p['material'] for p in document['meshes'][0]['primitives']], [0, 0, 1])

    def test_prebuilt_kits_ship_as_built(self):
        with tempfile.TemporaryDirectory() as temp:
            source, out = Path(temp) / 'source', Path(temp) / 'out'
            out.mkdir()
            self.assertEqual(k.prebuilt(out, source), [])
            entry = {'id': 'hero-male', 'ancestry': 'human', 'body': 'male', 'sole': 0.0, 'top': 1.8,
                     'path': 'characters/kits/hero-male.glb', 'regions': ['Body_Head'],
                     'groups': {}, 'materials': {'Skin': {'tint': 'skin'}}, 'sockets': {}}
            folder = source / 'hero-male'
            folder.mkdir(parents=True)
            (folder / 'kit.json').write_text(json.dumps(entry))
            with self.assertRaisesRegex(ValueError, 'hero-male.glb is missing'):
                k.prebuilt(out, source)
            (folder / 'hero-male.glb').write_bytes(b'glTF-bytes')
            # As written: the engine scales it to its race and sex's height (visuals.toml).
            self.assertEqual(k.prebuilt(out, source), [entry])
            self.assertEqual((out / 'hero-male.glb').read_bytes(), b'glTF-bytes')
            for bad in ({**entry, 'path': 'characters/kits/other.glb'}, {**entry, 'id': 'other'},
                        {k_: v for k_, v in entry.items() if k_ != 'regions'},
                        {k_: v for k_, v in entry.items() if k_ != 'top'}):
                (folder / 'kit.json').write_text(json.dumps(bad))
                with self.assertRaises(ValueError):
                    k.prebuilt(out, source)

    def test_a_kit_made_from_another_shares_its_clips_and_ships_its_texture_variants(self):
        with tempfile.TemporaryDirectory() as temp:
            source, out, casting = Path(temp) / 'source', Path(temp) / 'out', Path(temp) / 'casting'
            out.mkdir()
            casting.mkdir()
            entry = {'id': 'undead-male', 'ancestry': 'undead', 'body': 'male', 'sole': 0.0, 'top': 1.8,
                     'path': 'characters/kits/undead-male.glb', 'regions': [], 'groups': {},
                     'materials': {'Skin': {'variants': [
                         {'id': 'ashen', 'label': 'Ashen',
                          'texture': 'characters/kits/textures/undead-male-skin-ashen.jpg'}]}},
                     'clips': 'human-male'}
            folder = source / 'undead-male'
            (folder / 'textures').mkdir(parents=True)
            (folder / 'kit.json').write_text(json.dumps(entry))
            (folder / 'undead-male.glb').write_bytes(k.share_textures.write_glb({'asset': {'version': '2.0'}}, b''))
            (folder / 'textures' / 'undead-male-skin-ashen.jpg').write_bytes(b'ashen')
            weapons = Path(temp) / 'weapons'
            weapons.mkdir()
            libraries = ((casting, ('Cast',)), (weapons, ('Slash',)))
            (casting / 'undead-male.glb').write_bytes(b'its own, never read')
            shipped = k.prebuilt(out, source, libraries)
            self.assertEqual(shipped, [{k_: v for k_, v in entry.items() if k_ != 'clips'}])
            self.assertEqual((out / 'textures' / 'undead-male-skin-ashen.jpg').read_bytes(), b'ashen')
            # The donor's libraries are the ones looked for: one of two present is an error naming it.
            (casting / 'human-male.glb').write_bytes(b'clips')
            with self.assertRaisesRegex(ValueError, 'human-male.glb is missing'):
                k.prebuilt(out, source, libraries)

    def test_browser_kits_load_their_images_as_files_not_one_long_decode(self):
        jpeg, png = b'\xff\xd8kit colour\xff\xd9', b'\x89PNG\r\n\x1a\nkit brows'
        positions = struct.pack('<9f', 0, 0, 0, 1, 0, 0, 0, 1, 0)
        binary = bytearray(positions)
        views = [{'buffer': 0, 'byteOffset': 0, 'byteLength': len(positions)}]
        for blob in (jpeg, png):
            binary.extend(b'\0' * (-len(binary) % 4))
            views.append({'buffer': 0, 'byteOffset': len(binary), 'byteLength': len(blob)})
            binary.extend(blob)
        document = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': len(binary)}],
                    'bufferViews': views,
                    'accessors': [{'bufferView': 0, 'componentType': 5126, 'count': 3, 'type': 'VEC3'}],
                    'images': [{'name': 'Skin', 'mimeType': 'image/jpeg', 'bufferView': 1},
                               {'name': 'Brows', 'mimeType': 'image/png', 'bufferView': 2}]}
        with tempfile.TemporaryDirectory() as temp:
            source, out = Path(temp) / 'source', Path(temp) / 'out'
            out.mkdir()
            for kit in ('hero-male', 'hero-female'):
                folder = source / kit
                folder.mkdir(parents=True)
                (folder / 'kit.json').write_text(json.dumps({
                    'id': kit, 'ancestry': 'human', 'body': kit.split('-')[1], 'sole': 0.0, 'top': 1.8,
                    'path': f'characters/kits/{kit}.glb', 'regions': [], 'groups': {},
                    'materials': {}}))
                (folder / f'{kit}.glb').write_bytes(
                    k.share_textures.write_glb(json.loads(json.dumps(document)), bytes(binary)))
            stale = out / k.IMAGES / 'old.jpg'
            stale.parent.mkdir()
            stale.write_bytes(b'old')
            self.assertEqual(len(k.prebuilt(out, source)), 2)
            # The source GLBs keep their images; the shipped ones point at files beside them,
            # one per distinct image however many kits share it.
            self.assertIn(jpeg, (source / 'hero-male' / 'hero-male.glb').read_bytes())
            files = {p.name: p.read_bytes() for p in (out / k.IMAGES).iterdir()}
            self.assertEqual(sorted(files.values()), sorted([jpeg, png]))
            for kit in ('hero-male', 'hero-female'):
                shipped, data = k.share_textures.read_glb((out / f'{kit}.glb').read_bytes())
                uris = [image['uri'] for image in shipped['images']]
                self.assertEqual([files[uri.split('/')[1]] for uri in uris], [jpeg, png])
                self.assertTrue(all(uri.startswith(f'{k.IMAGES}/') for uri in uris))
                self.assertNotIn(jpeg, data)
                self.assertEqual(data[:len(positions)], positions, 'geometry survives')

    def test_the_muscle_target_and_its_manifest_entry_ship(self):
        """ADR 0181: the shipping step moves images and adds clips; every morph target (values, order, names) and
        the manifest's `build` reach the browser."""
        blob = b'\x89PNG\r\n\x1a\nkit skin'
        floats = [struct.pack('<9f', *(n + i / 8 for i in range(9))) for n in range(4)]
        binary, views = bytearray(), []
        for part in floats + [blob]:
            views.append({'buffer': 0, 'byteOffset': len(binary), 'byteLength': len(part)})
            binary.extend(part)
        vec = lambda view: {'bufferView': view, 'componentType': 5126, 'count': 3, 'type': 'VEC3'}
        chest = {'attributes': {'POSITION': 0}, 'targets': [{'POSITION': 1}, {'POSITION': 2, 'NORMAL': 3}]}
        document = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': len(binary)}], 'bufferViews': views,
                    'accessors': [vec(i) for i in range(4)],
                    'images': [{'name': 'Skin', 'mimeType': 'image/png', 'bufferView': 4}],
                    'nodes': [{'name': 'Body_Chest', 'mesh': 0}],
                    'meshes': [{'primitives': [chest, dict(chest)], 'weights': [0, 0],
                                'extras': {'targetNames': ['Broad', 'Muscle']}}]}
        entry = {'id': 'hero-female', 'ancestry': 'human', 'body': 'female', 'sole': 0.0, 'top': 1.8,
                 'path': 'characters/kits/hero-female.glb', 'regions': ['Body_Chest'], 'groups': {},
                 'materials': {'Brows_Natural': {'tint': 'brows'}},
                 'build': {'label': 'Muscle', 'nodes': {'Body_Chest': 1}}}
        with tempfile.TemporaryDirectory() as temp:
            source, out = Path(temp) / 'source', Path(temp) / 'out'
            folder = source / 'hero-female'
            folder.mkdir(parents=True)
            out.mkdir()
            (folder / 'kit.json').write_text(json.dumps(entry))
            (folder / 'hero-female.glb').write_bytes(
                k.share_textures.write_glb(json.loads(json.dumps(document)), bytes(binary)))
            self.assertEqual(k.prebuilt(out, source), [entry])
            shipped, data = k.share_textures.read_glb((out / 'hero-female.glb').read_bytes())
            self.assertIn('uri', shipped['images'][0])
            self.assertEqual(shipped['meshes'], document['meshes'])
            for accessor, values in zip(shipped['accessors'], floats):
                view = shipped['bufferViews'][accessor['bufferView']]
                start = view.get('byteOffset', 0)
                self.assertEqual(data[start:start + view['byteLength']], values)

    def test_only_finished_kits_ship_by_default(self):
        self.assertEqual(k.SHIPPED, ())
        with tempfile.TemporaryDirectory() as tmp:
            source, out = Path(tmp) / 'source', Path(tmp)
            folder = source / 'hero-male'
            folder.mkdir(parents=True)
            entry = {'id': 'hero-male', 'ancestry': 'human', 'body': 'male', 'sole': 0.0, 'top': 1.8,
                     'path': 'characters/kits/hero-male.glb', 'regions': ['Body_Head'],
                     'groups': {}, 'materials': {}}
            (folder / 'kit.json').write_text(json.dumps(entry))
            (folder / 'hero-male.glb').write_bytes(b'glTF-bytes')
            stale = out / k.DIRECTORY / 'human-female.glb'
            stale.parent.mkdir(parents=True)
            stale.write_bytes(b'old')
            # No Quaternius source is read: the iris and outfit textures are not needed.
            self.assertEqual([e['id'] for e in k.prepare(out, prebuilt_path=source)], ['hero-male'])
            self.assertFalse(stale.exists())
            self.assertEqual(sorted(p.name for p in (out / k.DIRECTORY).glob('*.glb')), ['hero-male.glb'])

    def test_installed_finished_kits_offer_hair_the_client_can_show(self):
        # featureGroups and the tint kinds in web/src/domain/appearance.ts
        features, tints = {'face', 'hair', 'brows', 'beard', 'horns'}, {'skin', 'hair', 'brows', 'facialHair', 'eyes'}
        manifests = sorted(k.PREBUILT.glob('*/kit.json'))
        self.assertTrue(manifests)
        for manifest in manifests:
            entry = json.loads(manifest.read_text())
            for name, material in entry['materials'].items():
                self.assertIn(material.get('tint', 'skin'), tints, name)
            for group in ('hair', 'beard'):
                options = entry['groups'].get(group)
                if options is None:
                    continue
                self.assertIn(group, features)
                # a look naming another kit's option falls back to this kit's default, then "none"
                self.assertEqual([o['id'] for o in options].count('none'), 1, f'{manifest}: {group}')
                for option in options:
                    for node in option['nodes']:
                        # every piece follows the face presets and has its own tinted material
                        self.assertIn(node, entry['morphNodes'], node)
                        tint = 'hair' if group == 'hair' else 'facialHair'
                        self.assertEqual(entry['materials'][node]['tint'], tint, node)
                        # ADR 0053's budget; hers may take more where a style needs it (ADR 0188)
                        most = 14_000 if entry['id'] == 'meshy-human-female' else 8000
                        self.assertLessEqual(entry['triangles'][node], most, node)

    def test_installed_finished_kits_offer_each_body_once_on_one_layout(self):
        # ADR 0053: the human male and female ship; the female is built on the male's layout
        # (scripts/finished_kit, layout_from), so outfits and gear find the same regions, sockets and slots.
        entries = [json.loads(m.read_text()) for m in sorted(k.PREBUILT.glob('*/kit.json'))]
        bodies = [(e['ancestry'], e['body']) for e in entries]
        self.assertEqual(len(bodies), len(set(bodies)), bodies)
        self.assertIn(('human', 'male'), bodies)
        self.assertIn(('human', 'female'), bodies)
        first = entries[0]
        for entry in entries[1:]:
            self.assertEqual(entry['regions'], first['regions'], entry['id'])
            self.assertEqual(sorted(entry['sockets']), sorted(first['sockets']), entry['id'])
            self.assertEqual(entry['slots'], first['slots'], entry['id'])
        for entry in entries:
            glb = k.PREBUILT / entry['id'] / f"{entry['id']}.glb"
            # arena-client's local payload budget for one prepared kit (character.rs)
            self.assertLess(glb.stat().st_size, 14_000_000, glb.name)

    def test_optional_race_kits_are_skipped_when_not_installed(self):
        missing = k.race('elf', 'female')
        missing.base = Path('/nonexistent/Elf_Female.glb')
        self.assertTrue(missing.optional)
        self.assertFalse(k.available(missing))
        with tempfile.TemporaryDirectory() as tmp:
            # No finished kits either: the test must not pick up locally installed ones.
            self.assertEqual(k.prepare(Path(tmp), texture_processor=None, iris_processor=None,
                                       kits=(missing,), prebuilt_path=Path(tmp) / 'none'), [])


if __name__ == '__main__':
    unittest.main()
