"""The spell sound skill's three tools: what they measure, lay and refuse.
Needs NumPy and soundfile, as check.sh runs it through uv; made sounds only."""
import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
READY = all(importlib.util.find_spec(m) for m in ('numpy', 'soundfile'))
if READY:
    import numpy as np
    import soundfile
    sys.path[:0] = [str(ROOT / 'scripts/audio'), str(ROOT / '.claude/skills/pvp-spell-sfx/scripts')]
    import analyze_sfx as sfx
    import compose_sounds
    import enter_compositions
    import index_sonniss
    import mix_spell


def sound(hz, seconds=1.0, lead=0.0, decay=6.0, noise=0.0):
    t = np.arange(int(seconds * 44100)) / 44100
    x = (np.sin(2 * np.pi * hz * t) + noise * np.random.default_rng(1).standard_normal(len(t))) * np.exp(-t * decay)
    return np.repeat(np.r_[np.zeros(int(lead * 44100)), x][:, None], 2, axis=1) * 0.5


@unittest.skipUnless(READY, 'needs numpy and soundfile')
class PvpSpellSfx(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        (self.folder / 'g').mkdir()
        for name, x in (('knock', sound(400, decay=80)), ('low', sound(70)), ('high', sound(5000, noise=3.0) / 4)):
            soundfile.write(self.folder / f'g/{name}.wav', x, 44100)
        for name in ('TAKES', 'LIBRARY'):
            patch = mock.patch.object(compose_sounds, name, self.folder)
            patch.start()
            self.addCleanup(patch.stop)

    def recipe(self, **more):
        return {'spell': 'test', 'target_lufs': -14.0, 'length_ms': 900, 'layers': [
            {'slot': 'transient', 'path': 'generated/g/knock.wav', 'offset_ms': 0, 'gain_db': -3},
            {'slot': 'sub', 'path': 'sonniss/g/low.wav', 'offset_ms': 0, 'gain_db': -6},
            {'slot': 'tail', 'path': 'generated/g/high.wav', 'offset_ms': 200, 'gain_db': -10}]} | more

    def test_a_reference_tone_has_its_known_loudness(self):
        t = np.arange(44100 * 3) / 44100
        x = np.repeat((np.sin(2 * np.pi * 997 * t) * 10 ** (-23 / 20))[:, None], 2, axis=1)
        self.assertAlmostEqual(sfx.lufs(x), -23.0, delta=0.1)

    def test_silence_and_attack_are_told_apart(self):
        told = sfx.analyze(sound(400, lead=0.1))
        self.assertAlmostEqual(told['leading_silence_ms'], 100, delta=2)
        self.assertGreater(told['onset_strength'], 0.65)
        slow = sound(400, decay=0) * np.linspace(0, 1, 44100)[:, None]
        self.assertIn('onset_strength', sfx.layer_gates(sfx.analyze(slow), 'transient'))

    def test_a_brighter_or_fluttering_sound_is_the_more_abrasive(self):
        dull, bright = sfx.abrasion(sound(400)), sfx.abrasion(sound(400, noise=0.5))
        self.assertGreater(bright['presence_db'], dull['presence_db'] + 10)
        self.assertGreater(bright['sharpness'], dull['sharpness'])
        flutter = 1 + np.sin(2 * np.pi * 70 * np.arange(44100) / 44100)[:, None]
        steady = sound(2500, decay=1)
        self.assertGreater(sfx.abrasion(steady * flutter)['roughness'], sfx.abrasion(steady)['roughness'] + 0.2)
        self.assertEqual(sfx.abrasion(sound(400) * 0.1), sfx.abrasion(sound(400)))

    def test_a_mix_meets_its_gates_and_is_the_same_again(self):
        x, told, missed, alone = mix_spell.mix(self.recipe())
        self.assertEqual([m for m in missed if m[0] == 'mix'], [])
        self.assertLessEqual(sfx.true_peaks(x).max(), 10 ** (-0.8 / 20))
        self.assertEqual((len(x), len(alone)), (39690, 3))
        np.testing.assert_array_equal(x, mix_spell.mix(self.recipe())[0])

    def test_gates_name_what_misses_and_a_waiver_says_why(self):
        layers = self.recipe()['layers']
        layers[2] = layers[2] | {'path': 'generated/g/knock.wav', 'waive': {'spectral_centroid_hz': 'dark'}}
        _, _, missed, _ = mix_spell.mix(self.recipe(layers=layers, length_ms=2500))
        self.assertIn(('2 tail', 'spectral_centroid_hz', 'dark'), missed)
        self.assertIn(('mix', 'duration_ms', None), missed)
        _, _, missed, _ = mix_spell.mix(self.recipe(layers=layers, length_ms=2500, kind='cast'))
        self.assertNotIn(('mix', 'duration_ms', None), missed)

    def test_two_bodies_of_one_colour_are_mud_unless_pitched_apart(self):
        body = {'slot': 'body', 'path': 'generated/g/knock.wav'}
        muddy = mix_spell.mix(self.recipe(layers=[body, body]))[2]
        apart = mix_spell.mix(self.recipe(layers=[body, body | {'pitch_semitones': 5}]))[2]
        self.assertIn('mud', [gate for _, gate, _ in muddy])
        self.assertNotIn('mud', [gate for _, gate, _ in apart])

    def test_a_flute_is_told_from_a_knock_and_from_air(self):
        t = np.arange(44100) / 44100
        flute = sum(np.sin(2 * np.pi * 440 * h * t) / h ** 2 for h in (1, 2, 3)) * np.minimum(1, t * 10)
        air = np.random.default_rng(2).standard_normal(44100)
        both = [np.repeat(x[:, None], 2, axis=1) * 0.2 for x in (flute + air * 0.05, air)]
        self.assertGreater(sfx.held_tone(both[0])['ms'], 500)
        self.assertTrue(sfx.windy(sfx.analyze(both[0])))
        self.assertIn('held_tone', sfx.mix_gates(sfx.analyze(both[0])))
        self.assertFalse(sfx.windy(sfx.analyze(both[1])))
        self.assertFalse(sfx.windy(sfx.analyze(sound(500, 0.4, decay=60, noise=0.2))))

    def test_variants_take_turns_in_one_cue_equally_loud(self):
        turns = {f'x/bolt.hit-{n}': {'game_level_db': -27.0, 'weight': 'small'} for n in (1, 2)}
        heard = {'x/bolt.hit-1': sound(400), 'x/bolt.hit-2': sound(400) * 0.5}
        recipes, sounds, cue = enter_compositions.cue_lines('bolt', 'hit', turns, lambda name: (heard[name],))
        self.assertEqual(len(sounds), 2)
        self.assertIn('level = 0.500', recipes[0])
        self.assertIn('level = 1.000', recipes[1])
        self.assertIn('"bolt/hit-layers-1"', cue)
        self.assertIn('[spells.bolt.hit]', cue)

    def test_an_unknown_field_and_an_output_in_the_repository_are_refused(self):
        with self.assertRaises(SystemExit):
            mix_spell.mix(self.recipe(loudness=3))
        path = self.folder / 'r.json'
        path.write_text(json.dumps(self.recipe()))
        with mock.patch.object(sys, 'argv', ['mix_spell', str(path), str(ROOT / 'x.wav')]), self.assertRaises(SystemExit):
            mix_spell.main()

    def test_the_index_finds_each_recording_once_with_its_moments(self):
        soundfile.write(self.folder / 'g/two.wav', np.r_[sound(300, 0.8, decay=20), sound(900, 0.8, decay=20)], 48000)
        with mock.patch.object(index_sonniss, 'INDEX', self.folder / 'index.json'), \
                mock.patch.object(sys, 'argv', ['index', str(self.folder), str(self.folder)]), \
                contextlib.redirect_stdout(io.StringIO()):
            index_sonniss.main()
        rows = {Path(r['path']).stem: r for r in json.loads((self.folder / 'index.json').read_text())}
        self.assertEqual(set(rows), {'knock', 'low', 'high', 'two'})
        self.assertEqual(len(rows['two']['moments']), 2)
        self.assertGreater(rows['low']['low_pct'], 0.9)


if __name__ == '__main__':
    unittest.main()
