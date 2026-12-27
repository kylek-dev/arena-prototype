"""The sound bundle's packing (ADR 0135): no audio files needed or tracked."""
import contextlib
import importlib.util
import io
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('pack_sounds', ROOT / 'scripts/audio/pack_sounds.py')
packer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packer)

SOUNDS = '[sounds]\n"spell/one" = { length_ms = 1000 }\n"spell/two" = { length_ms = 500 }\n'


def ogg(seconds, rate=44100, filler=b''):
    """The parts of an Ogg Vorbis file its length is read from."""
    head = b'OggS' + bytes(24) + b'\x01vorbis' + bytes(4) + b'\x02' + rate.to_bytes(4, 'little')
    last = b'OggS\0\x04' + int(seconds * rate).to_bytes(8, 'little') + bytes(14)
    return head + filler + last


class PackSounds(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name) / 'repo'
        (self.root / 'assets/data').mkdir(parents=True)
        (self.root / 'assets/data/sounds.toml').write_text(SOUNDS)
        self.private = Path(folder.name) / 'pitborn-assets/audio/spell'
        self.out = self.root / 'web/public/assets/audio'

    def run_main(self, **environ):
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            packer.main(environ, self.root)
        return said.getvalue().splitlines(), json.loads((self.out / 'index.json').read_text())

    def add(self, **sounds):
        self.private.mkdir(parents=True, exist_ok=True)
        for name, data in sounds.items():
            (self.private / f'{name}.ogg').write_bytes(data)

    def test_without_the_folder_one_line_says_so_and_the_index_has_no_bundle(self):
        said, index = self.run_main()
        self.assertEqual(len(said), 1)
        self.assertIn('no private folder', said[0])
        self.assertIsNone(index['bundle'])
        self.assertEqual([p.name for p in self.out.iterdir()], ['index.json'])

    def test_a_ci_runner_never_packs_them(self):
        self.add(one=ogg(1), two=ogg(0.5))
        for runner in ({'CI': 'true'}, {'GITHUB_ACTIONS': 'true'}):
            said, index = self.run_main(**runner)
            self.assertEqual(len(said), 1)
            self.assertIsNone(index['bundle'])
            self.assertEqual(list(self.out.glob('*.bin')), [])

    def test_packs_every_sound_end_to_end_and_replaces_the_last_bundle(self):
        one, two = ogg(1, filler=b'one'), ogg(0.5, filler=b'twotwo')
        self.add(one=one, two=two)
        said, index = self.run_main()
        self.assertEqual(len(said), 1, said)
        data = (self.out / index['bundle']).read_bytes()
        for name, wanted in (('spell/one', one), ('spell/two', two)):
            offset, length = index['sounds'][name]
            self.assertEqual(data[offset:offset + length], wanted)
        self.add(one=ogg(1, filler=b'new'))
        _, again = self.run_main()
        self.assertNotEqual(again['bundle'], index['bundle'])
        self.assertEqual([p.name for p in self.out.glob('*.bin')], [again['bundle']])

    def test_says_what_is_missing_or_of_another_length_and_still_packs_the_rest(self):
        self.add(one=ogg(1.2))
        said, index = self.run_main()
        self.assertTrue(any('spell/one is 1200 ms long' in line for line in said), said)
        self.assertTrue(any('two.ogg is missing' in line for line in said), said)
        self.assertEqual(list(index['sounds']), ['spell/one'])

    def test_the_interface_has_a_bundle_of_its_own(self):
        (self.root / 'assets/data/ui-sounds.json').write_text(
            json.dumps({'sounds': {'tab': {'length_ms': 200}, 'press': {'length_ms': 100}}}))
        self.add(one=ogg(1), two=ogg(0.5))
        (self.private.parent / 'ui').mkdir()
        (self.private.parent / 'ui/tab.ogg').write_bytes(ogg(0.2))
        said, index = self.run_main()
        self.assertTrue(any('press.ogg is missing' in line for line in said), said)
        self.assertEqual(sorted(index['sounds']), ['spell/one', 'spell/two'])
        interface = json.loads((self.out / 'ui/index.json').read_text())
        self.assertEqual(list(interface['sounds']), ['ui/tab'])
        self.assertTrue((self.out / 'ui' / interface['bundle']).is_file())

    def test_the_hub_has_a_bundle_of_its_own(self):
        (self.root / 'assets/data/ambience.toml').write_text(
            '[sounds]\n"ambience/wind" = { length_ms = 200, loop = true }\n')
        self.add(one=ogg(1), two=ogg(0.5))
        (self.private.parent / 'ambience').mkdir()
        (self.private.parent / 'ambience/wind.ogg').write_bytes(ogg(0.2))
        _, index = self.run_main()
        self.assertEqual(sorted(index['sounds']), ['spell/one', 'spell/two'])
        ambience = json.loads((self.out / 'ambience/index.json').read_text())
        self.assertEqual(list(ambience['sounds']), ['ambience/wind'])

    def test_the_recipes_make_exactly_the_ambience(self):
        import tomllib
        game = tomllib.loads((ROOT / 'assets/data/ambience.toml').read_text())
        recipes = tomllib.loads((ROOT / 'scripts/audio/ambience-recipes.toml').read_text())
        made = {f'ambience/{name}': round(recipe['seconds'] * 1000 + 2 * game['loop_pad_ms'])
                for name, recipe in recipes['loops'].items()}
        made |= {f'ambience/{name}': recipe['seconds'] * 1000
                 for name, recipe in recipes['shots'].items()}
        for name, recipe in recipes['steps'].items():
            made |= {f'ambience/{name}-{i + 1}': 350 for i in range(recipe['count'])}
        self.assertEqual({name: sound['length_ms'] for name, sound in game['sounds'].items()}, made)

    def test_the_environment_names_another_folder(self):
        self.add(one=ogg(1), two=ogg(0.5))
        moved = self.private.parents[1].rename(self.root.parent / 'elsewhere')
        _, index = self.run_main(PITBORN_PRIVATE_ASSETS=str(moved))
        self.assertEqual(len(index['sounds']), 2)

    def test_the_recipes_make_exactly_the_games_sounds(self):
        import tomllib
        game = tomllib.loads((ROOT / 'assets/data/sounds.toml').read_text())['sounds']
        recipes = tomllib.loads((ROOT / 'scripts/audio/recipes.toml').read_text())['sounds']
        self.assertEqual(set(game), set(recipes))
        for name in game:
            self.assertTrue(packer.NAME.fullmatch(name), name)

    def test_no_sound_file_is_tracked(self):
        """Their terms forbid publishing them, and this repository is public."""
        tracked = subprocess.run(['git', 'ls-files', '-z'], cwd=ROOT, capture_output=True)
        if tracked.returncode:
            self.skipTest('not a Git checkout')
        names = tracked.stdout.decode().split('\0')
        audio = ('.ogg', '.oga', '.opus', '.mp3', '.wav', '.flac', '.m4a', '.aac', '.webm')
        self.assertEqual([n for n in names if n.lower().endswith(audio)], [])
        self.assertEqual([n for n in names if Path(n).name.startswith('sounds-')], [])


if __name__ == '__main__':
    unittest.main()
