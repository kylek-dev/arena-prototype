"""Icon pipeline (ADR 0120): the manifest from the data's icon ids, masters by
class folder, and a clear failure for a missing master."""

import contextlib
import importlib.util
import io
import json
from pathlib import Path
import shutil
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('prepare_icons', ROOT / 'scripts/prepare_icons.py')
icons = importlib.util.module_from_spec(spec)
spec.loader.exec_module(icons)

try:
    import numpy
    from PIL import Image
except ImportError:  # check.sh's python3 has neither; the image test runs under uv
    Image = None


def entry(icon, klass='plaguedoctor', kind='ability'):
    return {'icon': icon, 'class': klass, 'kind': kind, 'id': icon.replace('-', '_'),
            'name': icon.title()}


class IconPipelineTests(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.source = self.dir / 'source'
        self.out = self.dir / 'out'
        self.manifest = self.dir / 'manifest.json'

    def write_manifest(self, *entries):
        self.manifest.write_text(json.dumps({'generated': 'test', 'icons': list(entries)}))

    def master(self, klass, name, data=b'x'):
        path = self.source / klass / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def run_main(self, *args):
        err, out = io.StringIO(), io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
            code = icons.main([*args, '--manifest', str(self.manifest), '--source', str(self.source),
                               '--out', str(self.out)])
        return code, out.getvalue(), err.getvalue()

    def test_tracked_manifest_names_well_formed_unique_icons(self):
        listed = icons.load_manifest()
        self.assertTrue(listed)
        for item in listed:
            self.assertRegex(item['icon'], r'^[a-z][a-z0-9]*(-[a-z0-9]+)*$')
            self.assertTrue(item['class'] and item['id'] and item['name'])
            self.assertIn(item['kind'], ('ability', 'attack', 'passive', 'emblem'))
        self.assertIn('break-free', [item['icon'] for item in listed])
        # Passives, weapon attacks and emblems are listed beside abilities
        # (ADR 0120, amended): the Gladiator's, in its class folder.
        gladiator = {item['kind']: item['icon'] for item in listed if item['class'] == 'gladiator'}
        self.assertEqual(gladiator.get('emblem'), 'gladiator-emblem')
        self.assertEqual(gladiator.get('attack'), 'two-handed-arc')
        self.assertEqual(gladiator.get('passive'), 'spectacle')
        # Every hand framing names an icon of the data.
        self.assertLessEqual(set(icons.FRAMING), {item['icon'] for item in listed})

    def test_master_is_found_by_class_folder_and_either_format(self):
        png = self.master('plaguedoctor', 'pulse.png')
        jpg = self.master('shared', 'break-free.jpg')
        self.assertEqual(icons.master_path(entry('pulse'), self.source), png)
        self.assertEqual(icons.master_path(entry('break-free', 'shared'), self.source), jpg)
        # gen-image.sh's kept original beside a converted master is not a master.
        self.master('shared', 'break-free.source.png')
        self.assertEqual(icons.master_path(entry('break-free', 'shared'), self.source), jpg)

    def test_two_masters_for_one_icon_are_refused(self):
        self.master('plaguedoctor', 'pulse.png')
        self.master('plaguedoctor', 'pulse.jpg')
        with self.assertRaisesRegex(icons.IconError, 'several masters'):
            icons.master_path(entry('pulse'), self.source)

    def test_a_missing_master_fails_and_names_the_file_to_make(self):
        self.write_manifest(entry('pulse'), entry('mend'))
        self.master('plaguedoctor', 'pulse.jpg')
        code, _, err = self.run_main('--check')
        self.assertEqual(code, 1)
        self.assertIn('1 of 2 icons cannot be prepared', err)
        self.assertIn(str(self.source / 'plaguedoctor' / 'mend') + '.png or .jpg', err)
        self.assertIn('ability `mend`', err)
        # Preparing fails the same way and writes nothing.
        code, _, err = self.run_main()
        self.assertEqual(code, 1)
        self.assertFalse(self.out.exists())
        # A master elsewhere (another class's folder) does not count.
        self.master('test', 'mend.jpg')
        self.assertEqual(self.run_main('--check')[0], 1)
        self.master('plaguedoctor', 'mend.png')
        code, out, _ = self.run_main('--check')
        self.assertEqual(code, 0)
        self.assertIn('all 2 icon masters are present', out)

    def test_passive_and_emblem_masters_are_found_like_abilities(self):
        self.write_manifest(entry('spectacle', 'gladiator', 'passive'),
                            entry('gladiator-emblem', 'gladiator', 'emblem'))
        self.master('gladiator', 'spectacle.jpg')
        code, _, err = self.run_main('--check')
        self.assertEqual(code, 1)
        # The missing one is named with what it paints.
        self.assertIn('emblem `gladiator_emblem`', err)
        self.assertIn(str(self.source / 'gladiator' / 'gladiator-emblem') + '.png or .jpg', err)
        self.master('gladiator', 'gladiator-emblem.png')
        self.assertEqual(self.run_main('--check')[0], 0)

    def test_icons_can_be_picked_by_id_and_unknown_ids_are_refused(self):
        self.write_manifest(entry('pulse'), entry('mend'))
        self.master('plaguedoctor', 'pulse.jpg')
        # Only the named icon's master is needed.
        self.assertEqual(self.run_main('--check', 'pulse')[0], 0)
        code, _, err = self.run_main('--check', 'nova')
        self.assertEqual(code, 1)
        self.assertIn('not an icon of the manifest: nova', err)

    def test_a_bad_manifest_says_how_to_regenerate_it(self):
        self.manifest.write_text('{}')
        code, _, err = self.run_main('--check')
        self.assertEqual(code, 1)
        self.assertIn('ARENA_WRITE_GENERATED=1', err)
        self.write_manifest(entry('pulse'), entry('pulse'))
        self.assertIn('listed twice', self.run_main('--check')[2])

    def test_prepared_files_of_no_icon_are_reported(self):
        self.out.mkdir()
        for name in ('pulse-128.webp', 'pulse-256.webp', 'nova-128.webp'):
            (self.out / name).write_bytes(b'')
        self.assertEqual(icons.orphans([entry('pulse')], self.out), [self.out / 'nova-128.webp'])

    @unittest.skipIf(Image is None, 'needs Pillow and NumPy (uv run --with pillow --with numpy)')
    def test_a_master_becomes_two_square_webp_tiles_with_a_night_floor(self):
        # A wide master: "full" framing keeps its centred square.
        Image.new('RGB', (300, 200), (0, 0, 0)).save(self.master('plaguedoctor', 'nova.png'))
        self.write_manifest(entry('nova'))
        code, _, err = self.run_main()
        self.assertEqual(code, 0, err)
        for size in icons.SIZES:
            tile = Image.open(self.out / f'nova-{size}.webp')
            self.assertEqual(tile.size, (size, size))
            # Black is lifted to night-1, never darker.
            darkest = min(tile.convert('RGB').getdata())
            self.assertTrue(all(abs(a - b) <= 2 for a, b in zip(darkest, icons.NIGHT_1)), darkest)

    @unittest.skipIf(Image is None, 'needs Pillow and NumPy (uv run --with pillow --with numpy)')
    def test_tracked_icons_are_what_their_masters_make(self):
        # Masters are not in Git: this runs only where they are (the icon
        # maker's machine), and checks every icon whose master is there.
        listed = icons.load_manifest()
        present = [item for item in listed if (icons.SOURCE / item['class']).is_dir()]
        self.out.mkdir()
        checked = 0
        for item in present:
            try:
                master = icons.master_path(item)
            except icons.IconError:
                continue
            with contextlib.redirect_stdout(io.StringIO()):
                icons.prepare(item['icon'], master, self.out)
            for size in icons.SIZES:
                name = f"{item['icon']}-{size}.webp"
                ours = numpy.asarray(Image.open(self.out / name).convert('RGB'), dtype=int)
                tracked = numpy.asarray(Image.open(icons.OUT / name).convert('RGB'), dtype=int)
                self.assertEqual(ours.shape, tracked.shape, name)
                self.assertLessEqual(int(numpy.abs(ours - tracked).max()), 1, name)
            checked += 1
        if not checked:
            self.skipTest('no icon masters on this machine (assets/icons/source/ is not in Git)')


if __name__ == '__main__':
    unittest.main()


infusion_spec = importlib.util.spec_from_file_location(
    'prepare_infusion_icons', ROOT / 'scripts/prepare_infusion_icons.py')
infusion_icons = importlib.util.module_from_spec(infusion_spec)
infusion_spec.loader.exec_module(infusion_icons)


class InfusionIconTests(unittest.TestCase):
    """Infusions (weapon glows, ADR 0150): one icon per catalogue glow, named by its id."""

    def test_every_catalogue_glow_names_its_icon_by_id_and_a_stray_name_is_refused(self):
        ids = infusion_icons.infusions()
        self.assertGreaterEqual(len(ids), 16)
        self.assertTrue(all(id.startswith('glow-') for id in ids))
        with tempfile.TemporaryDirectory() as dir:
            catalogue = Path(dir) / 'catalogue.json'
            catalogue.write_text(json.dumps({'items': [
                {'id': 'glow-x', 'kind': 'weapon_glow', 'icon': 'spells/glow-x'},
            ]}))
            with self.assertRaisesRegex(infusion_icons.prepare_icons.IconError, 'glow-x.*infusions/glow-x'):
                infusion_icons.infusions(catalogue)

    def test_every_prepared_icon_is_in_the_repository(self):
        for id in infusion_icons.infusions():
            for size in icons.SIZES:
                self.assertTrue((infusion_icons.OUT / f'{id}-{size}.webp').is_file(), id)
