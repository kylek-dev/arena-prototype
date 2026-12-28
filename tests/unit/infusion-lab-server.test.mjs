import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { existsSync } from 'node:fs';
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { visuals } from '../../scripts/live-data-server.mjs';
import {
  SOURCES,
  changed,
  infusionLabMiddleware,
  infusionLabServer,
  tracked,
  versions,
} from '../../scripts/infusion-lab-server.mjs';

const repository = path.resolve(import.meta.dirname, '../..');

test('serves the tracked weapons and pictures, and nothing beside them', () => {
  assert.equal(tracked('/assets/weapons/moonlit-voidblade.glb').file, 'assets/weapons/moonlit-voidblade/moonlit-voidblade.glb');
  assert.equal(tracked('/assets/textures/infusions/ice-data.png').file, 'assets/textures/infusions/ice-data.png');
  for (const no of ['/assets/textures/../../deploy/.env', '/assets/data/visuals/shared.toml', '/assets/textures/sky.png.ktx2', '/assets/vfx/', '/assets/weapons/%2e%2e/x.glb'])
    assert.equal(tracked(no), undefined, no);
});

test('knows which saved files the engine can take', () => {
  assert.deepEqual(changed('assets/data/visuals/infusions/ember-temper.toml'), { source: 'assets/data/visuals' });
  assert.deepEqual(changed(SOURCES[1]), { source: SOURCES[1] });
  assert.deepEqual(changed('assets/textures/infusions/ice-data.png'), { asset: 'textures/infusions/ice-data.png' });
  assert.equal(changed('crates/arena-client/src/water.wesl'), undefined);
  assert.equal(changed('assets/textures/sky.png'), undefined);
});

test('compares versions on this computer only', () => {
  assert.deepEqual(versions('Round 9=http://127.0.0.1:8021;Round 10=http://127.0.0.1:8022'), [
    { name: 'Round 9', url: 'http://127.0.0.1:8021' },
    { name: 'Round 10', url: 'http://127.0.0.1:8022' },
  ]);
  assert.deepEqual(versions(), []);
  assert.throws(() => versions('Round 9=https://example.com'));
  assert.throws(() => versions('http://127.0.0.1:8021'));
});

test('tells the page its weapons, infusions and sources', async (t) => {
  const middleware = infusionLabMiddleware(repository, 'Today', []);
  const server = http.createServer((req, res) => middleware(req, res, () => res.writeHead(404).end('next')));
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const get = (url) => fetch(`http://127.0.0.1:${server.address().port}${url}`);
  const setup = await (await get('/__infusion-lab/setup')).json();
  assert.deepEqual(setup.weapons, ['bloodbinder-needle', 'gladiator-greatsword', 'moonlit-voidblade', 'necromancer-scythe',
    'plaguedoctor-vial-cane', 'riftcaller-split-staff', 'sunwarden-hammer', 'tidesinger-bell-staff', 'wildkeeper-crook']);
  assert.equal(setup.infusions.length, 17);
  assert.deepEqual(setup.infusions.find((each) => each.id === 'glow-crimson-oath'), { id: 'glow-crimson-oath', name: 'Crimson Oath', rarity: 'epic' });
  const sources = await (await get('/__infusion-lab/sources')).json();
  assert.deepEqual(Object.keys(sources), SOURCES.filter((file) => existsSync(path.join(repository, file))));
  assert.equal(sources[SOURCES[0]], await visuals(repository));
  assert.equal(sources[SOURCES[1]], await readFile(path.join(repository, SOURCES[1]), 'utf8'));
  const weapon = await get('/assets/weapons/moonlit-voidblade.glb');
  assert.equal(weapon.headers.get('content-type'), 'model/gltf-binary');
  assert.equal((await get('/assets/textures/none.png')).status, 404);
  assert.equal(await (await get('/assets/maps/colosseum.json')).text(), 'next');
});

test('sends a saved source whole, never an emptied one, and only when asked for', async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'infusion-lab-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const file = path.join(root, SOURCES[1]);
  await mkdir(path.dirname(file), { recursive: true });
  await copyFile(path.join(repository, SOURCES[1]), file);
  const watched = [];
  const start = (env) => {
    const sent = [];
    const watcher = Object.assign(new EventEmitter(), { add: (each) => watched.push(...each) });
    const used = [];
    infusionLabServer(root, env).configureServer({
      watcher,
      middlewares: { use: (each) => used.push(each) },
      ws: { send: (message) => sent.push(message) },
    });
    return { sent, watcher, used };
  };
  const off = start({});
  assert.equal(off.used.length + off.watcher.listenerCount('change'), 0);
  const { sent, watcher } = start({ INFUSION_LAB: '1' });
  // Never a file itself: a watch on it ends when a new one takes its place.
  assert.ok(watched.length > 0 && watched.every((each) => !path.extname(each)));
  const save = async (text) => {
    await writeFile(file, text);
    watcher.emit('change', file);
    await new Promise((resolve) => setTimeout(resolve, 250));
  };
  // Written in two pieces: sent once, whole.
  await writeFile(file, 'edi');
  watcher.emit('change', file);
  await new Promise((resolve) => setTimeout(resolve, 20));
  await save('edi' + 'ted first');
  assert.deepEqual(sent.splice(0).map((each) => each.data.text), ['edited first']);
  await save('');
  assert.equal(sent.length, 0);
  await save('edited');
  assert.equal(sent.length, 1);
  assert.equal(sent[0].event, 'infusion-lab:saved');
  assert.deepEqual([sent[0].data.source, sent[0].data.text], [SOURCES[1], 'edited']);
});
