import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { build } from 'vite';
import { changed, liveDataMiddleware, liveDataServer } from '../../scripts/live-data-server.mjs';

const repository = path.resolve(import.meta.dirname, '../..');

test('tells what the engine takes from what the rules read', () => {
  for (const file of [
    'assets/data/visuals.toml',
    'assets/data/weapon_holds.toml',
    'assets/lighting.json',
    'assets/hub/look.json',
    'assets/arenas/drowned-cathedral/scene.json',
    'crates/arena-client/src/water.wesl',
    'crates/arena-client/src/weapon_glow/crimson-oath/blade.wesl',
  ])
    assert.deepEqual(changed(file), { source: file });
  for (const file of ['assets/data/combat.toml', 'assets/data/classes/gladiator.toml', 'assets/hub/town.json', 'assets/maps/colosseum.json'])
    assert.deepEqual(changed(file), { needs: file, build: 'the world server and the engine' });
  assert.equal(changed('crates/arena-client/src/weapon_glow/light.wesl').build, 'the engine');
  for (const file of ['deploy/.env', 'assets/README.md', 'crates/arena-client/src/lib.rs', '../assets/lighting.json'])
    assert.equal(changed(file), undefined, file);
});

test('hands the page every file the engine takes and none of the rules', async (t) => {
  const middleware = liveDataMiddleware(repository);
  const server = http.createServer((req, res) => middleware(req, res, () => res.writeHead(404).end()));
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const files = await (await fetch(`http://127.0.0.1:${server.address().port}/__live-data/files`)).json();
  assert.equal(files['assets/data/visuals.toml'], await readFile(path.join(repository, 'assets/data/visuals.toml'), 'utf8'));
  assert.ok(Object.keys(files).length > 60);
  assert.ok(Object.keys(files).every((file) => changed(file).source));
});

test('sends a saved file whole and once, and only names one of the rules', async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'live-data-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(path.join(root, 'assets/data'), { recursive: true });
  const at = (name) => path.join(root, 'assets/data', name);
  for (const name of ['visuals.toml', 'combat.toml']) await writeFile(at(name), 'a = 1');
  const sent = [];
  const watched = [];
  const watcher = Object.assign(new EventEmitter(), { add: (each) => watched.push(...each) });
  liveDataServer(root).configureServer({
    watcher,
    middlewares: { use() {} },
    ws: { send: (message) => sent.push(message) },
  });
  assert.deepEqual(watched, [path.join(root, 'assets/data')], 'the folder, not the files');
  // Files saved together are told in any order, so one at a time here; and
  // some time more, for what should not have been sent.
  const settled = async (count) => {
    for (let tries = 0; sent.length < count && tries < 200; tries += 1) await new Promise((resolve) => setTimeout(resolve, 25));
    await new Promise((resolve) => setTimeout(resolve, 150));
  };
  await writeFile(at('visuals.toml'), 'a =');
  watcher.emit('change', at('visuals.toml'));
  await new Promise((resolve) => setTimeout(resolve, 20));
  await writeFile(at('visuals.toml'), 'a = 2');
  watcher.emit('change', at('visuals.toml'));
  await settled(1);
  // As Git and many editors save: another file in its place.
  await writeFile(at('new'), 'a = 3');
  await rename(at('new'), at('visuals.toml'));
  watcher.emit('add', at('visuals.toml'));
  await settled(2);
  watcher.emit('change', at('combat.toml'));
  await settled(3);
  assert.deepEqual(sent.map(({ event, data: { ago, ...data } }) => ({ event, ...data })), [
    { event: 'live-data:saved', source: 'assets/data/visuals.toml', text: 'a = 2' },
    { event: 'live-data:saved', source: 'assets/data/visuals.toml', text: 'a = 3' },
    { event: 'live-data:saved', needs: 'assets/data/combat.toml', build: 'the world server and the engine' },
  ]);
});

test('the shipped page has none of it', async () => {
  const { output } = await build({
    root: path.join(repository, 'web'),
    configFile: path.join(repository, 'vite.config.ts'),
    logLevel: 'silent',
    build: { write: false, rollupOptions: { input: path.join(repository, 'web/index.html') } },
  });
  const code = output.map((file) => file.code ?? '').join('\n');
  assert.match(code, /assets\/character\.json/, 'the loader is there');
  assert.doesNotMatch(code, /live-data|liveData/);
});

test('the shipped engine is built without it', async () => {
  const manifest = await readFile(path.join(repository, 'crates/arena-client/Cargo.toml'), 'utf8');
  assert.match(manifest, /^default = \["webgl2"\]$/m);
  assert.match(manifest, /^live-data = \[\]$/m);
  // Nothing turns it on by the way.
  assert.equal(manifest.match(/"live-data"/g), null);
  // Nor the module over it, which only passes it on.
  const module = await readFile(path.join(repository, 'crates/arena-web/Cargo.toml'), 'utf8');
  assert.match(module, /^default = \["webgl2"\]$/m);
  assert.match(module, /^live-data = \["arena-client\/live-data"\]$/m);
  assert.equal(module.match(/live-data"/g).length, 1);
});
