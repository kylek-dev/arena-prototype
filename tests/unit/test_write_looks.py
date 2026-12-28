"""The look writer (scripts/vfx/write_looks.py, ADR 0130)."""
import importlib.util
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('write_looks', ROOT / 'scripts/vfx/write_looks.py')
writer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(writer)

FILE = '''[vfx.old-cut]
brightness = 1.0

# Twin Cut: the old one.
[vfx.twin-cut]
brightness = 2.0

[vfx.other]
brightness = 3.0

[emitters.kept]
kind = "sprite"
'''


class WriteLooks(unittest.TestCase):
    def setUp(self):
        sprite, mesh = writer.helper('sprite'), writer.helper('mesh')
        self.looks = {'twin-cut': writer.look(
            'Twin Cut: two thin cuts.', 'damage', ('night-12', 'arcane-2'), clip='attack',
            moments={'impact': {'duration_ms': 400}},
            parts=[('cast.flash', 'The hand.', {'tw-hand': sprite('flash', size=[0.5])}),
                   ('impact', 'The cut.', {'tw-cut': sprite('rift-cut', size=[1.0, 2.0], pin=True)}),
                   ('impact', 'Its glass.', {'tw-glass': mesh('splinters', 'rough-glass')})])}

    def test_a_look_takes_the_old_ones_place_and_leaves_the_others(self):
        text = writer.merge(FILE, 'Blades', self.looks)
        data = tomllib.loads(text)
        self.assertEqual(sorted(data['vfx']), ['old-cut', 'other'])
        self.assertNotIn('the old one', text)
        look = data['fx']['twin-cut']
        self.assertEqual(look['cast'], {'flash': ['tw-hand']})
        self.assertEqual(look['impact'], {'emit': ['tw-cut', 'tw-glass'], 'duration_ms': 400})
        self.assertEqual(data['emitters']['tw-glass'],
                         {'kind': 'mesh', 'mesh': 'splinters', 'sprite': 'rough-glass'})
        self.assertTrue(data['emitters']['tw-cut']['pin'])

    def test_a_look_may_say_how_its_decal_and_tether_are_drawn(self):
        made = dict(self.looks['twin-cut'])
        made['decal'], made['tether'] = 'outline', 'blood'
        look = tomllib.loads(writer.merge(FILE, 'Blades', {'twin-cut': made}))['fx']['twin-cut']
        self.assertEqual((look['decal'], look['tether']), ('outline', 'blood'))
        plain = tomllib.loads(writer.merge(FILE, 'Blades', self.looks))['fx']['twin-cut']
        self.assertNotIn('decal', plain)
        self.assertNotIn('tether', plain)
        self.assertEqual(writer.look('c', 'damage', ('a', 'b'), [], tether='hidden')['tether'], 'hidden')

    def test_a_looks_other_fields_are_written_as_given(self):
        sprite = writer.helper('sprite')
        looks = {'crust': writer.look(
            'Crust: blood set on the body.', 'defensive', ('ember-3', 'ember-1'),
            parts=[('aura', None, {'cr-drip': sprite('fleck', size=[0.1])})],
            skin={'regions': ['chest', 'arms'], 'pattern': 'veins', 'pulse': [0.5, 1.0]})}
        look = tomllib.loads(writer.merge(FILE, 'Crust', looks))['fx']['crust']
        self.assertEqual(look['aura'], {'emit': ['cr-drip']})
        self.assertEqual(look['skin'], {'regions': ['chest', 'arms'], 'pattern': 'veins',
                                        'pulse': [0.5, 1.0]})

    def test_a_particle_emitter_keeps_its_own_shape(self):
        made = writer.helper('particles')('spark', shape='sphere')
        self.assertEqual(made, {'kind': 'particles', 'sprite': 'spark', 'shape': 'sphere'})

    def test_writing_it_again_changes_nothing(self):
        once = writer.merge(FILE, 'Blades', self.looks)
        self.assertEqual(writer.merge(once, 'Blades', self.looks), once)

    def test_a_group_goes_to_its_file_and_its_old_looks_leave_the_others(self):
        texts = {'a.toml': FILE, 'b.toml': '[vfx.more]\nbrightness = 1.0\n'}
        made = writer.merge_files(texts, 'Blades', self.looks, 'class/new.toml')
        self.assertEqual(sorted(made), ['a.toml', 'class/new.toml'])
        self.assertNotIn('twin-cut', made['a.toml'])
        self.assertTrue(made['class/new.toml'].startswith('# >>> Blades\n'))
        # Known from then on; the same again changes no file.
        self.assertEqual(writer.merge_files(texts | made, 'Blades', self.looks), {})
        with self.assertRaisesRegex(SystemExit, 'in no file yet'):
            writer.merge_files(texts, 'Blades', self.looks)
        twice = {name: '# >>> Blades\n# <<< Blades\n' for name in ('a.toml', 'b.toml')}
        with self.assertRaisesRegex(SystemExit, 'a.toml, b.toml'):
            writer.merge_files(twice, 'Blades', self.looks)

    def test_the_shipped_files_keep_every_emitter_in_use(self):
        data = writer.visual_files.load()
        self.assertEqual(set(data['emitters']) - writer.users(data), set())


if __name__ == '__main__':
    unittest.main()
