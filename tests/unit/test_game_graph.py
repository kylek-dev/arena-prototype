"""The game graph (scripts/game_graph, ADR 0131) on a small synthetic checkout.

Parsers, the read-only guard and the freshness check need only the standard
library. The LadybugDB tests run when `ladybug` imports; the MCP smoke test
runs the real `scripts/kg mcp` over stdio with this interpreter if it has
`ladybug`, else through `uv` (which installs it from the script header), and
skips when neither is available.
"""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest

SCRIPTS = Path(__file__).resolve().parents[2] / 'scripts'
sys.path.insert(0, str(SCRIPTS))
sys.dont_write_bytecode = True

from game_graph import parse, sources  # noqa: E402
from game_graph.guard import WriteRefused, check_read_only  # noqa: E402

HAVE_LADYBUG = importlib.util.find_spec('ladybug') is not None

FILES = {
    'crates/arena-sim/Cargo.toml': '[package]\nname = "arena-sim"\ndescription = "rules"\n',
    'crates/arena-sim/src/data.rs': 'const A: &str = include_str!("../../../assets/data/classes/alpha.toml");\n',
    'crates/arena-client/Cargo.toml': '[package]\nname = "arena-client"\n',
    'crates/arena-client/src/vfx.rs': 'pub const PATH: &str = "assets/data/visuals";\n',
    'assets/data/combat.toml': '''
        melee_reach_mm = 5_000
        [[schools]]
        id = "Fire"
        [[schools]]
        id = "Weapon"
        physical = true
        [[shared_abilities]]
        id = "break_free"
        name = "Break Free"
        icon_id = "break-free"
        target_type = "Self"
        resource = "None"
        resource_cost = 0
        cast_time_ms = 0
        cooldown_ms = 90_000
        gcd = "Off"
        range_mm = 0
        cast_while_moving = true
        school = "Weapon"
        effects = [{ type = "RemoveControls" }]
    ''',
    'assets/data/classes/alpha.toml': '''
        id = "alpha"
        name = "Alpha"
        role = "caster"
        colour = "ember-1"
        emblem = "alpha-emblem"
        health_pool = 30_000
        attack = { spell = "firebolt" }
        summary = "A test class."
        [guide]
        checked = true

        [[resources]]
        id = "Heat"
        max = 100
        start = 0

        [[passives]]
        id = "kindling_passive"
        name = "Kindling"
        icon_id = "kindling"
        effects = [{ type = "Proc", ability = "kindling" }]

        [[units]]
        id = "imp"
        name = "Imp"
        school = "Fire"

        [[abilities]]
        id = "firebolt"
        name = "Firebolt"
        icon_id = "firebolt"
        vfx_id = "firebolt"
        target_type = "Enemy"
        resource = "Heat"
        resource_cost = 20
        cast_time_ms = 1_500
        cooldown_ms = 0
        gcd = "Normal"
        range_mm = 40_000
        cast_while_moving = false
        school = "Fire"
        effects = [{ type = "Damage", amount = 3_000, categories = ["Fire"] }, { type = "Damage", amount = 500 }]

        [[abilities]]
        id = "call_imp"
        name = "Call Imp"
        icon_id = "call-imp"
        target_type = "Self"
        resource = "None"
        resource_cost = 0
        cast_time_ms = 0
        cooldown_ms = 30_000
        gcd = "Normal"
        range_mm = "melee"
        cast_while_moving = true
        school = "Fire"
        effects = [{ type = "Summon", unit = "imp" }]

        [[abilities]]
        id = "kindling"
        name = "Kindling"
        passive = true
        target_type = "Self"
        resource = "None"
        resource_cost = 0
        cast_time_ms = 0
        cooldown_ms = 0
        gcd = "Off"
        range_mm = 0
        cast_while_moving = true
        school = "Fire"
        vfx_id = "no-such-look"
        effects = [{ type = "ModifyAbilities", abilities = ["firebolt"], duration_ms = 5_000 }]
    ''',
    'assets/data/bots/alpha.toml': '''
        class = "alpha"
        [[rules]]
        ability = "break_free"
        when = [{ type = "LostControlFor", at_least_ms = 667 }]
        [[rules]]
        ability = "firebolt"
        when = [{ type = "TargetHasAura", ability = "kindling", own = true }]
    ''',
    'assets/data/visuals/shared.toml': '''
        [schools]
        Fire = { core = "ember-1", glow = "ember-2", fallback = "bolt" }
        [classes.alpha]
        swing = "bolt"
        [units.imp]
        body = "imp-eyes"
        [emitters.fire-glow]
        kind = "sprite"
        sprite = "glow"
    ''',
    'assets/data/visuals/warlock/alpha.toml': '''
        [vfx.bolt]
        impact = { shards = 3 }
        [vfx.imp-eyes]
        aura = { motes = 2 }
        [fx.firebolt]
        tint = { core = "ember-2", glow = "ember-1" }
        cast = { emit = ["fire-glow"] }
    ''',
    'assets/icons/manifest.json': json.dumps({'icons': [
        {'icon': 'firebolt', 'class': 'alpha', 'kind': 'ability', 'id': 'firebolt', 'name': 'Firebolt'},
        {'icon': 'call-imp', 'class': 'alpha', 'kind': 'ability', 'id': 'call_imp', 'name': 'Call Imp'},
    ]}, indent=1),
    'assets/icons/spells/firebolt-128.webp': '',
    'assets/icons/spells/firebolt-256.webp': '',
    'assets/icons/spells/call-imp-128.webp': '',
    'assets/icons/spells/alpha-emblem-128.webp': '',
    'assets/icons/spells/alpha-emblem-256.webp': '',
    'assets/characters/kits/k1/kit.json': json.dumps({
        'id': 'k1', 'ancestry': 'human', 'body': 'female', 'path': 'characters/kits/k1.glb', 'top': 1.7,
        'license': 'LicenseRef-Test', 'regions': ['Body_Head', 'Body_Hands'],
        'groups': {'hair': [{'id': 'none', 'label': 'None', 'nodes': []},
                            {'id': 'Hair_Bob', 'label': 'Bob', 'nodes': ['Hair_Bob']}]},
        'sockets': {'socket_head': {'joint': 'Head', 'position': [0, 1.7, 0]}},
        'slots': {'armor': ['head', 'boots'], 'weapons': ['mainHand']},
    }, indent=1),
    'assets/characters/kits/k1/k1.glb': '',
    'docs/palette.json': json.dumps({'families': [{'name': 'ember', 'swatches': [
        {'id': 'ember-1', 'hex': '#ff0000', 'use': 'fire'}, {'id': 'ember-2', 'hex': '#ff8800', 'use': 'glow'}]}]}),
    'docs/classes/alpha.md': '# Alpha\n',
    'docs/decisions/0001-first.md': '''
        # ADR 0001: First things

        Date: 2026-11-01. **Status: accepted** for the test.

        ## Decision

        The rules live in `assets/data/combat.toml`.
    ''',
    'docs/decisions/0002-visuals.md': '''
        # ADR 0002: Visuals

        Date: 2026-12-01. **Status: proposed (implemented on `auto/x`).** Supersedes [ADR 0001](0001-first.md) for looks; keeps [ADR 0001](0001-first.md) otherwise.

        ## Decision

        Looks live in `assets/data/visuals/shared.toml`, read by arena-client. The Alpha uses them.
    ''',
    'assets/README.md': '''
        # Asset provenance

        ## Alpha icons (2026-12-16)

        `assets/icons/spells/{firebolt,call-imp}-{128,256}.webp`: made with
        Meshy's image-to-image, not with `agy` or the Gemini web app. See
        [ADR 0002](../docs/decisions/0002-visuals.md).

        - **Generated** with `nano-banana-2-1` (4 credits an image), CC0.
        - **Meshy task ids:** `firebolt` `01a28282-8967-74db-936a-670512a62216`,
          `call-imp` `01a28282-9b16-7569-975f-bba93a05469f`.
        - **Status:** pending review.

        ## Kit (2026-11-24)

        `assets/characters/kits/k1/`: the `Hair_Bob` style, Meshy (Pro plan)
        (task `01a21076-4c0e-70e4-9cfd-b76e2b93895c`), 36 credits in all.
    ''',
    'assets/provenance/sounds.md': '''
        # Asset provenance: sounds

        ## Alpha sounds (2026-12-17)

        See [the table](../../assets/data/visuals/weapons.toml), 3 credits in all.
    ''',
    'planning/backlog/2026-12-18-notes.md': '''
        # Backlog: notes

        - [ ] (Lane A) The Alpha again (ADR 0002).
    ''',
    'planning/BACKLOG.md': '''
        # Backlog

        ## Inbox

        - [ ] (Lane B) Give the Alpha its own swing look (ADR 0002),
          see `assets/data/visuals/shared.toml`.
        - [x] Done thing.
    ''',
}


def make_checkout(root: Path) -> None:
    for rel, text in FILES.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(textwrap.dedent(text).lstrip('\n'))


class Fixture(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.root = Path(cls.tmp.name) / 'repo'
        make_checkout(cls.root)
        cls.g = parse.build(cls.root)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def edges(self, etype, src=None, dst=None):
        return [e for e in self.g.edges if e.type == etype and (src is None or e.src == src) and (dst is None or e.dst == dst)]

    def node(self, nid):
        self.assertIn(nid, self.g.nodes)
        return self.g.nodes[nid]


class ParseTests(Fixture):
    def test_class_abilities_and_numbers(self):
        c = self.node('class:alpha')
        self.assertEqual(c.label, 'Class')
        self.assertEqual(c.props['health_pool'], 30000)
        bolt = self.node('ability:alpha/firebolt')
        self.assertEqual(bolt.source, 'assets/data/classes/alpha.toml')
        text = (self.root / bolt.source).read_text().splitlines()
        self.assertEqual(text[bolt.line - 1].strip(), '[[abilities]]')
        self.assertEqual(text[bolt.line].strip(), 'id = "firebolt"')
        self.assertEqual(bolt.props['damage'], 3500)
        self.assertEqual(bolt.props['cast_time_ms'], 1500)
        self.assertEqual(self.node('ability:alpha/call_imp').props['range_mm'], 5000, 'melee resolves to the reach')
        self.assertTrue(self.edges('SPENDS', 'ability:alpha/firebolt', 'resource:alpha/heat'))
        self.assertTrue(self.edges('HAS_ABILITY', 'class:alpha', 'ability:shared/break_free'), 'shared abilities join every kit')

    def test_references_between_kit_parts(self):
        self.assertTrue(self.edges('GRANTS', 'passive:alpha/kindling_passive', 'ability:alpha/kindling'))
        self.assertTrue(self.edges('REFERS_TO', 'ability:alpha/kindling', 'ability:alpha/firebolt'))
        self.assertTrue(self.edges('SUMMONS', 'ability:alpha/call_imp', 'unit:alpha/imp'))
        self.assertTrue(self.edges('ATTACK_SPELL', 'class:alpha', 'ability:alpha/firebolt'))
        self.assertTrue(self.edges('CASTS', 'bot:alpha', 'ability:shared/break_free'))
        self.assertTrue(self.edges('WATCHES', 'bot:alpha', 'ability:alpha/kindling'))

    def test_icons_and_looks(self):
        self.assertTrue(self.node('icon:firebolt').props['painted'])
        self.assertFalse(self.node('icon:call-imp').props['painted'], 'one size only')
        self.assertTrue(self.node('icon:kindling').placeholder, 'named by data, no manifest entry or file')
        self.assertTrue(self.edges('HAS_EMBLEM', 'class:alpha', 'icon:alpha-emblem'))
        look = self.node('look:firebolt')
        self.assertEqual(look.props['generation'], 2)
        self.assertTrue(self.edges('USES_EMITTER', 'look:firebolt', 'emitter:fire-glow'))
        self.assertTrue(self.edges('TINTED', 'look:firebolt', 'swatch:ember-2'))
        self.assertTrue(self.node('look:no-such-look').placeholder)
        self.assertTrue(self.edges('FALLBACK_LOOK', 'school:fire', 'look:bolt'))
        self.assertTrue(self.edges('SWING_LOOK', 'class:alpha', 'look:bolt'))
        self.assertTrue(self.edges('UNIT_LOOK', 'unit:alpha/imp', 'look:imp-eyes'))

    def test_kit(self):
        self.assertEqual(self.node('kit:k1').props['body'], 'female')
        self.assertTrue(self.edges('HAS_OPTION', 'kit:k1', 'option:k1/hair/Hair_Bob'))
        self.assertTrue(self.edges('HAS_SLOT', 'kit:k1', 'slot:weapons/mainHand'))
        self.assertTrue(self.edges('HAS_SOCKET', 'kit:k1', 'socket:k1/socket_head'))
        self.assertTrue(self.edges('USES_MODEL', 'kit:k1', 'file:assets/characters/kits/k1/k1.glb'))
        self.assertTrue(self.edges('OF_ANCESTRY', 'kit:k1', 'ancestry:human'))

    def test_adrs(self):
        a = self.node('adr:0002')
        self.assertEqual((a.props['status'], a.props['date'], a.name), ('proposed', '2026-12-01', 'Visuals'))
        self.assertEqual(self.node('adr:0001').props['status'], 'accepted')
        self.assertTrue(self.edges('SUPERSEDES', 'adr:0002', 'adr:0001'))
        gov = self.edges('GOVERNS', 'adr:0002', 'file:assets/data/visuals/shared.toml')
        self.assertEqual(gov[0].props['section'], 'Decision')
        self.assertTrue(self.edges('GOVERNS', 'adr:0002', 'component:arena-client'))
        self.assertTrue(self.edges('MENTIONS', 'adr:0002', 'class:alpha'))

    def test_provenance(self):
        p = self.node('prov:alpha-icons-2026-12-16')
        self.assertEqual(p.props['credits'], 8)
        self.assertIn('estimate', p.props['credits_basis'])
        self.assertIn('meshy', p.props['tools'])
        self.assertNotIn('agy', p.props['tools'], 'a negated mention is not a tool used')
        self.assertIn('CC0', p.props['licences'])
        self.assertTrue(self.edges('COVERS', p.id, 'icon:call-imp'), 'brace-expanded paths')
        self.assertTrue(self.edges('PRODUCED', 'meshy-task:01a28282-9b16-7569-975f-bba93a05469f', 'icon:call-imp'))
        self.assertTrue(self.edges('CITES', p.id, 'adr:0002'))
        kit = self.node('prov:kit-2026-11-24')
        self.assertEqual((kit.props['credits'], kit.props['credits_basis']), (36, 'stated totals'))
        self.assertIn('Meshy paid plan', kit.props['licences'])
        self.assertTrue(self.edges('COVERS', kit.id, 'kit:k1'))
        self.assertTrue(self.edges('COVERS', kit.id, 'option:k1/hair/Hair_Bob'))
        task = self.node('meshy-task:01a28282-8967-74db-936a-670512a62216')
        self.assertEqual(task.line, 10)

    def test_tasks_loaders_and_docs(self):
        task = self.node('task:planning/BACKLOG.md:5')
        self.assertFalse(task.props['done'])
        self.assertTrue(self.edges('MENTIONS', task.id, 'adr:0002'))
        self.assertTrue(self.edges('MENTIONS', task.id, 'class:alpha'))
        self.assertTrue(self.edges('MENTIONS', task.id, 'file:assets/data/visuals/shared.toml'), 'continuation line')
        self.assertTrue(self.node('task:planning/BACKLOG.md:7').props['done'])
        self.assertEqual(self.node('task:planning/backlog/2026-12-18-notes.md:3').props['section'], 'Backlog: notes')
        sounds = self.node('prov:alpha-sounds-2026-12-17')
        self.assertEqual((sounds.source, sounds.props['credits']), ('assets/provenance/sounds.md', 3))
        self.assertTrue(self.edges('COVERS', sounds.id, 'file:assets/data/visuals/weapons.toml'), 'link from the topic file')
        embed = self.edges('LOADED_BY', 'file:assets/data/classes/alpha.toml', 'component:arena-sim')
        self.assertEqual(embed[0].props['how'], 'embed')
        for part in ('shared.toml', 'warlock/alpha.toml'):
            loaded = self.edges('LOADED_BY', f'file:assets/data/visuals/{part}', 'component:arena-client')
            self.assertEqual(loaded[0].props['how'], 'path')
        self.assertTrue(self.edges('DOCUMENTED_IN', 'class:alpha', 'file:docs/classes/alpha.md'))
        self.assertTrue(self.edges('DEFINED_IN', 'ability:alpha/firebolt', 'file:assets/data/classes/alpha.toml'))

    def test_helpers(self):
        self.assertEqual(parse.expand_braces('a/{b,c}-{1,2}.x'), ['a/b-1.x', 'a/b-2.x', 'a/c-1.x', 'a/c-2.x'])
        self.assertEqual(parse.normalise_status('accepted for local integration'), 'accepted')
        self.assertEqual(parse.normalise_status('proposed (implemented on `x`)'), 'proposed')
        self.assertEqual(parse.credits_of('4 credits an image, 100 credits for the 25', 25)[:2], (100, 'stated totals'))


class FreshnessTests(unittest.TestCase):
    def test_touch_is_not_a_change_but_an_edit_is(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_checkout(root)
            snap = sources.snapshot(root)
            self.assertIn('assets/data/visuals/shared.toml', snap)
            self.assertIn('assets/data/visuals/warlock/alpha.toml', snap)
            self.assertIn('assets/icons/spells/', snap, 'the icon folder listing counts')
            target = root / 'assets/data/visuals/shared.toml'
            later = time.time() + 5
            os.utime(target, (later, later))
            changed, snap2 = sources.changes(root, snap)
            self.assertEqual(changed, [])
            target.write_text(target.read_text() + '\n# edited\n')
            changed, _ = sources.changes(root, snap2)
            self.assertEqual(changed, ['assets/data/visuals/shared.toml'])
            (root / 'assets/icons/spells/new-icon-128.webp').write_text('')
            changed, _ = sources.changes(root, snap2)
            self.assertIn('assets/icons/spells/', changed)


class GuardTests(unittest.TestCase):
    def test_reads_pass(self):
        for q in ['MATCH (n:Ability) RETURN n.name LIMIT 3',
                  "MATCH (n) WHERE n.name = 'CREATE or DELETE' RETURN n",
                  'MATCH (s:Swatch) RETURN s.use',
                  'CALL show_tables() RETURN *',
                  'MATCH (a)-[e]->(b) // DELETE in a comment\nRETURN count(*)']:
            check_read_only(q)

    def test_writes_and_escapes_are_refused(self):
        for q in ['CREATE (:Class {id: "x"})', 'MATCH (n) DETACH DELETE n', 'match (n) set n.name = "x"',
                  'MERGE (n:X {id: 1})', "COPY Class FROM 'x.csv'", "LOAD FROM '/etc/passwd' RETURN *",
                  'DROP TABLE Class', 'CALL some_procedure()', 'MATCH (n) RETURN n; MATCH (m) DELETE m',
                  "INSTALL httpfs", "ATTACH 'other.lbug' AS o", '', 'MATCH (n) /* x */ REMOVE n.name']:
            with self.assertRaises(WriteRefused, msg=q):
                check_read_only(q)


@unittest.skipUnless(HAVE_LADYBUG, 'ladybug (LadybugDB) not installed; scripts/kg brings it through uv')
class StoreTests(unittest.TestCase):
    def test_build_query_and_read_only(self):
        from game_graph.store import GameGraph, ensure_fresh
        with tempfile.TemporaryDirectory() as tmp:
            root, db = Path(tmp) / 'repo', Path(tmp) / 'db'
            make_checkout(root)
            meta = ensure_fresh(root, db)
            self.assertTrue(meta['rebuilt'])
            self.assertFalse(ensure_fresh(root, db)['rebuilt'])
            with GameGraph(root, db) as g:
                res = g.query("MATCH (c:Class)-[:HAS_ABILITY]->(a:Ability) WHERE a.vfx_id IS NULL AND NOT a.shared RETURN a.name")
                self.assertEqual(res['rows'], [['Call Imp']])
                self.assertEqual(g.find('firebolt')[0]['id'], 'ability:alpha/firebolt')
                links = g.links('icon:firebolt')
                self.assertIn('HAS_ICON', {l['edge'] for l in links['in']})
                path = g.path('class:alpha', 'prov:alpha-icons-2026-12-16')
                self.assertEqual(path['hops'], 2)  # the class <-MENTIONS- ADR 0002 <-CITES- the provenance
                self.assertEqual([s.get('dir') for s in path['path'] if 'edge' in s], ['<-', '<-'])
                with self.assertRaises(Exception):  # the engine refuses too, past the guard
                    g.rows("CREATE (:Tool {id: 'tool:x', name: 'x'})")
            (root / 'assets/data/classes/alpha.toml').write_text(
                (root / 'assets/data/classes/alpha.toml').read_text().replace('name = "Firebolt"', 'name = "Fireball"'))
            with GameGraph(root, db) as g:
                self.assertTrue(g.meta['rebuilt'])
                self.assertEqual(g.node('ability:alpha/firebolt')['name'], 'Fireball')


class McpSmokeTest(unittest.TestCase):
    def command(self):
        kg = str(SCRIPTS / 'kg')
        if HAVE_LADYBUG:
            return [sys.executable, kg]
        if shutil.which('uv'):
            return ['uv', 'run', '--quiet', '--script', kg]
        self.skipTest('neither ladybug nor uv is available')

    def test_stdio_round_trip(self):
        cmd = self.command()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'repo'
            make_checkout(root)
            msgs = [
                {'jsonrpc': '2.0', 'id': 1, 'method': 'initialize',
                 'params': {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'test', 'version': '0'}}},
                {'jsonrpc': '2.0', 'method': 'notifications/initialized'},
                {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/list'},
                {'jsonrpc': '2.0', 'id': 3, 'method': 'tools/call', 'params': {'name': 'kg_find', 'arguments': {'text': 'firebolt'}}},
                {'jsonrpc': '2.0', 'id': 4, 'method': 'tools/call',
                 'params': {'name': 'kg_query', 'arguments': {'cypher': "MATCH (n) DETACH DELETE n"}}},
                {'jsonrpc': '2.0', 'id': 5, 'method': 'tools/call', 'params': {'name': 'kg_stats', 'arguments': {}}},
            ]
            proc = subprocess.run(cmd + ['--root', str(root), '--db', str(Path(tmp) / 'db'), 'mcp'],
                                  input=''.join(json.dumps(m) + '\n' for m in msgs), capture_output=True,
                                  text=True, timeout=300)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            replies = {r['id']: r for r in map(json.loads, proc.stdout.splitlines())}
            self.assertEqual(sorted(replies), [1, 2, 3, 4, 5])
            self.assertEqual(replies[1]['result']['serverInfo']['name'], 'pitborn-game-graph')
            self.assertEqual({t['name'] for t in replies[2]['result']['tools']},
                             {'kg_find', 'kg_links', 'kg_path', 'kg_query', 'kg_stats'})
            found = json.loads(replies[3]['result']['content'][0]['text'])
            self.assertEqual(found['matches'][0]['id'], 'ability:alpha/firebolt')
            self.assertTrue(replies[4]['result']['isError'])
            self.assertIn('read-only', replies[4]['result']['content'][0]['text'])
            stats = json.loads(replies[5]['result']['content'][0]['text'])
            self.assertEqual(stats['nodes']['Class'], 1)


if __name__ == '__main__':
    unittest.main()
