"""The spell sound tool (ADR 0135): its budget, its choice and its entries.
Needs NumPy and soundfile, as check.sh runs it through uv; never the service."""
import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
READY = all(importlib.util.find_spec(m) for m in ('numpy', 'soundfile'))
if READY:
    import numpy as np
    import soundfile
    sys.path.insert(0, str(ROOT / 'scripts/audio'))
    import prepare_sounds
    import sound_taste
    import spell_sounds


def tone(hz, seconds=1.0, lead=0.0):
    t = np.arange(int(seconds * 44100)) / 44100
    x = np.sin(2 * np.pi * hz * t) * np.exp(-t * 5)
    if hz < 250:  # a hum with the breath every good one has above its bass
        x += 0.03 * np.sin(2 * np.pi * 700 * t) * np.exp(-t * 5)
    x = np.r_[np.zeros(int(lead * 44100)), x]
    return np.repeat(x[:, None], 2, axis=1) * 0.5


@unittest.skipUnless(READY, 'needs numpy and soundfile')
class SpellSounds(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.takes = Path(folder.name)
        patch = mock.patch.object(spell_sounds, 'TAKES', self.takes)
        patch.start()
        self.addCleanup(patch.stop)
        self.plan = spell_sounds.Plan.__new__(spell_sounds.Plan)
        self.plan.name, self.plan.budget = 'riftcaller', 100
        self.plan.kit = {'unthread': {}}
        self.plan.spells = {'unthread': {'hit': {
            'weight': 'medium', 'seconds': 1.0, 'frame': 20, 'prompts': ['one', 'two', 'three']}}}

    def quiet(self, run, *args, **kwargs):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(*args, **kwargs)

    def test_takes_are_made_once_and_logged_with_their_cost(self):
        asked = []

        def fake(_key, text, seconds):
            asked.append(text)
            return b'sound', 12 if 'two' in text else 0
        self.quiet(spell_sounds.generate, self.plan, [], call=fake)
        self.assertEqual(len(asked), 3)
        self.assertTrue(all(text.endswith(spell_sounds.MAGIC) for text in asked))
        # A cost the service does not name counts as the most it could be.
        self.assertEqual(self.plan.spent(), 12 + 13 + 13)
        self.quiet(spell_sounds.generate, self.plan, [], call=fake)
        self.assertEqual(len(asked), 3)

    def test_a_round_the_budget_cannot_hold_is_never_started(self):
        self.plan.budget = 38

        def fake(*_):
            self.fail('asked the service')
        with self.assertRaises(SystemExit):
            self.quiet(spell_sounds.generate, self.plan, [], call=fake)

    def test_a_text_too_long_for_the_service_is_never_sent(self):
        self.plan.spells['unthread']['hit']['prompts'][1] = 'soft ' * 90

        def fake(*_):
            self.fail('asked the service')
        with self.assertRaisesRegex(SystemExit, 'unthread/hit-2'):
            self.quiet(spell_sounds.generate, self.plan, [], call=fake)
        self.assertEqual(self.plan.spent(), 0)

    def test_a_take_lost_on_the_way_counts_and_a_refused_one_does_not(self):
        def fake(_key, text, _seconds):
            raise TimeoutError if 'two' in text else spell_sounds.Refused('422')
        self.quiet(spell_sounds.generate, self.plan, [], call=fake)
        self.assertEqual(self.plan.spent(), 13)

    def test_a_retake_sets_the_take_aside_and_says_what_was_wrong(self):
        path = spell_sounds.take('unthread', 'hit', 2)
        path.parent.mkdir(parents=True)
        path.write_bytes(b'old')
        spell_sounds.retake(self.plan, ['unthread/hit-2:harsh'])
        self.assertFalse(path.exists())
        self.assertEqual([p.read_bytes() for p in (path.parent / 'rejected').iterdir()], [b'old'])
        self.assertIn(spell_sounds.REASONS['harsh'], spell_sounds.prompt(self.plan, 'unthread', 'hit', 2))
        with self.assertRaises(SystemExit):
            spell_sounds.retake(self.plan, ['unthread/hit-2:because'])

    def test_a_broken_version_is_not_chosen_and_the_user_overrules(self):
        sounds = {1: tone(120, lead=0.6), 2: tone(110), 3: np.random.default_rng(1).normal(0, 0.2, (44100, 2))}
        for version in sounds:
            path = spell_sounds.take('unthread', 'hit', version)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
        with mock.patch.object(spell_sounds, 'load', lambda p: sounds[int(p.stem[-1])]):
            self.quiet(spell_sounds.choose, self.plan, [])
            self.assertEqual(self.plan.state()['choices']['unthread']['version'], 2)
            self.quiet(spell_sounds.choose, self.plan, ['unthread=3'])
            self.assertEqual(self.plan.state()['choices']['unthread']['by'], 'user')
            # A later round of measuring leaves it; a broken one is no agent's to pick.
            self.quiet(spell_sounds.choose, self.plan, [])
            self.assertEqual(self.plan.state()['choices']['unthread']['version'], 3)
            with self.assertRaises(SystemExit):
                self.quiet(spell_sounds.choose, self.plan, ['unthread=1'], by='agent')

    def test_entries_replace_their_own_and_leave_the_rest(self):
        recipes = (ROOT / 'scripts/audio/recipes.toml').read_text()
        data = (ROOT / 'assets/data/sounds.toml').read_text()
        lines = (['\n# unthread: version 2, x.', '[sounds."unthread/hit-2"]\ntake = "unthread/hit-2.mp3"\n'],
                 ['"unthread/hit-2" = { length_ms = 900 }'],
                 ['\n# unthread, version 2 (x).', '[spells.unthread.hit]\nnear = 10\nfar = 55\npriority = 35\n'
                  'voices = 3\nlayers = [\n  { sounds = ["unthread/hit-2"], gain = 0.50 },\n]\n'])
        once = spell_sounds.enter(recipes, data, 'unthread', lines)
        self.assertEqual(spell_sounds.enter(*once, 'unthread', lines), once)
        before, after = tomllib.loads(data), tomllib.loads(once[1])
        self.assertEqual(list(after['spells'].pop('unthread')), ['hit'])
        before['spells'].pop('unthread', None)
        self.assertEqual(after['spells'], before['spells'])
        self.assertEqual([s for s in after['sounds'] if s.startswith('unthread/')], ['unthread/hit-2'])
        self.assertEqual(after['anchors'], before['anchors'])

    def test_a_weapon_takes_turns_with_every_whole_version_made_equally_loud(self):
        swing = self.plan.swing
        self.plan.kit[swing] = {'passive': True}
        self.plan.spells[swing] = {'hit': {**self.plan.spells['unthread']['hit'], 'weight': 'small'}}
        # A real blow is asked for as a recording, a spell as magic.
        asked = [spell_sounds.prompt(self.plan, spell, 'hit', 1) for spell in (swing, 'unthread')]
        self.assertEqual([spell_sounds.REAL in a for a in asked], [True, False])
        self.assertEqual([spell_sounds.MAGIC in a for a in asked], [False, True])
        # 440 Hz of which the meter hears more, 110, and one that comes late.
        sounds = {1: tone(110), 2: tone(440) * 0.2 + tone(110) * 0.8, 3: tone(120, lead=0.6)}
        for version in sounds:
            path = spell_sounds.take(swing, 'hit', version)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
        with mock.patch.object(spell_sounds, 'load', lambda p: sounds[int(p.stem[-1])]), \
                mock.patch.object(spell_sounds, 'make', lambda p, _: sounds[int(p.stem[-1])]), \
                mock.patch.object(sound_taste, 'FLOOR', 99):  # learned from spells, so not asked here
            self.plan.spells.pop('unthread')
            self.quiet(spell_sounds.choose, self.plan, [])
            chosen = self.plan.state()['choices'][swing]
            self.assertEqual(chosen['turns'], [1, 2])
            lines = spell_sounds.swing_entries(self.plan, chosen['turns'], 'user')
        recipes = (ROOT / 'scripts/audio/recipes.toml').read_text()
        data = (ROOT / 'assets/data/sounds.toml').read_text()
        once = spell_sounds.enter(recipes, data, swing, lines)
        self.assertEqual(spell_sounds.enter(*once, swing, lines), once)
        layer, = tomllib.loads(once[1])['swings']['riftcaller']['hit']['layers']
        self.assertEqual(layer['sounds'], ['riftcaller-swing/hit-1', 'riftcaller-swing/hit-2'])
        made = tomllib.loads(once[0])['sounds']
        loud = [sound_taste.loudness(sounds[v] * made[f'riftcaller-swing/hit-{v}']['level']) for v in (1, 2)]
        self.assertAlmostEqual(*loud, delta=0.1)

    def test_each_part_is_asked_for_in_its_own_style(self):
        part = self.plan.spells['unthread']['hit']
        self.plan.spells['unthread'] |= {'charge': part, 'arrive': {**part, 'physical': True}}
        ends = {cue: spell_sounds.prompt(self.plan, 'unthread', cue, 1).removeprefix('one')
                for cue in ('hit', 'charge', 'arrive')}
        self.assertEqual(ends, {'hit': spell_sounds.MAGIC, 'charge': spell_sounds.SWELL,
                                'arrive': spell_sounds.PHYSICAL})
        self.assertEqual(self.plan.wrong(), [])
        self.plan.spells['unthread']['arrive']['physical'] = 'yes'
        self.assertEqual(self.plan.wrong(), ['unthread.arrive: physical is true or false'])

    def test_a_physical_part_is_not_held_to_the_spells_score(self):
        for physical in (False, True):
            self.plan.spells['unthread']['hit']['physical'] = physical
            for version in spell_sounds.VERSIONS:
                path = spell_sounds.take('unthread', 'hit', version)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.touch()
            with mock.patch.object(spell_sounds, 'load', lambda _: tone(110)), \
                    mock.patch.object(sound_taste, 'FLOOR', 99):
                self.quiet(spell_sounds.choose, self.plan, [])
            self.assertEqual(self.plan.state()['choices']['unthread']['good'], physical)

    def test_a_blend_lays_its_takes_strike_on_strike(self):
        for name, lead in (('early', 100), ('late', 400)):
            click = np.zeros((44100, 2))
            click[lead * 44100 // 1000] = 0.5
            soundfile.write(self.takes / f'{name}.wav', click, 44100)
        whole = prepare_sounds.blend(self.takes, [
            {'take': 'early.wav', 'lead_ms': 20, 'gain': 1.0},
            {'take': 'late.wav', 'lead_ms': 20, 'at_ms': 70, 'gain': 0.5}])
        heard = np.flatnonzero(whole[:, 0] > 0.1) / 44.1
        np.testing.assert_allclose(heard, [20, 90], atol=0.1)
        np.testing.assert_allclose(whole[whole > 0.1], [1, 1, 0.5, 0.5], atol=1e-3)

    def test_every_plan_in_the_repository_is_whole(self):
        for path in (ROOT / 'scripts/audio/plans').glob('*.toml'):
            spell_sounds.Plan(path.stem)


@unittest.skipUnless(READY, 'needs numpy and soundfile')
class Taste(unittest.TestCase):
    def test_what_was_picked_outscores_what_was_rejected_in_unseen_spells(self):
        takes = json.loads(sound_taste.TASTE.read_text())['takes']
        scores = sound_taste.held_out(takes)
        by = {v: [scores[t['take']] for t in takes if t['verdict'] == v] for v in ('picked', 'rejected')}
        self.assertGreater(np.mean([a > b for a in by['picked'] for b in by['rejected']]), 0.8)

    def test_plain_faults_are_found(self):
        self.assertEqual(sound_taste.faults(tone(110)), [])
        self.assertEqual(sound_taste.faults(tone(110) * 0.01), ['silent'])
        self.assertIn('late', sound_taste.faults(tone(110, lead=0.6)))
        self.assertNotIn('late', sound_taste.faults(tone(110, lead=0.6), soft=True))
        self.assertIn('rings', sound_taste.faults(tone(1200)))
        bare = np.sin(2 * np.pi * 60 * np.arange(44100) / 44100) * np.exp(-np.arange(44100) / 9000)
        self.assertIn('thin', sound_taste.faults(np.repeat(bare[:, None], 2, axis=1) * 0.5))
        self.assertIn('clips', sound_taste.faults(np.clip(tone(110) * 9, -1, 1)))


if __name__ == '__main__':
    unittest.main()
