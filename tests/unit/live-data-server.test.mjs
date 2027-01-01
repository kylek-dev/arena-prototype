import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import {
  mkdir,
  mkdtemp,
  readFile,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { build } from "vite";
import {
  VISUALS,
  changed,
  liveDataMiddleware,
  liveDataServer,
  visuals,
} from "../../scripts/live-data-server.mjs";

const repository = path.resolve(import.meta.dirname, "../..");

test("tells what the engine takes from what the rules read", () => {
  for (const file of [
    "assets/data/weapon_holds.toml",
    "assets/lighting.json",
    "assets/hub/look.json",
    "assets/arenas/drowned-cathedral/scene.json",
    "crates/arena-client/src/water.wesl",
    "crates/arena-client/src/weapon_glow/crimson-oath/blade.wesl",
  ])
    assert.deepEqual(changed(file), { source: file });
  for (const file of [
    "shared.toml",
    "riftcaller/damage.toml",
    "new/spell.toml",
  ])
    assert.deepEqual(changed(`assets/data/visuals/${file}`), {
      source: VISUALS,
    });
  for (const file of [
    "assets/data/combat.toml",
    "assets/data/classes/gladiator.toml",
    "assets/hub/town.json",
    "assets/maps/colosseum.json",
  ])
    assert.deepEqual(changed(file), {
      needs: file,
      build: "the world server and the engine",
    });
  assert.equal(
    changed("crates/arena-client/src/weapon_glow/light.wesl").build,
    "the engine",
  );
  for (const file of [
    "deploy/.env",
    "assets/README.md",
    "crates/arena-client/src/lib.rs",
    "../assets/lighting.json",
  ])
    assert.equal(changed(file), undefined, file);
});

test("hands the page every file the engine takes and none of the rules", async (t) => {
  const middleware = liveDataMiddleware(repository);
  const server = http.createServer((req, res) =>
    middleware(req, res, () => res.writeHead(404).end()),
  );
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => server.close());
  const files = await (
    await fetch(`http://127.0.0.1:${server.address().port}/__live-data/files`)
  ).json();
  // The looks as one text, each file whole under its path.
  assert.equal(files[VISUALS], await visuals(repository));
  const parts = files[VISUALS].split(/^#@ (.+)\n/m).slice(1);
  assert.ok(parts.length > 80);
  for (let k = 0; k < parts.length; k += 2)
    assert.equal(
      parts[k + 1],
      `${await readFile(path.join(repository, parts[k]), "utf8")}\n`,
      parts[k],
    );
  assert.ok(Object.keys(files).length > 60);
  assert.ok(
    Object.keys(files).every(
      (file) => file === VISUALS || changed(file).source === file,
    ),
  );
});

test("sends a saved file whole and once, and only names one of the rules", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "live-data-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(path.join(root, "assets/data"), { recursive: true });
  const at = (name) => path.join(root, "assets/data", name);
  for (const name of ["sounds.toml", "combat.toml"])
    await writeFile(at(name), "a = 1");
  const sent = [];
  const watched = [];
  const watcher = Object.assign(new EventEmitter(), {
    add: (each) => watched.push(...each),
  });
  liveDataServer(root).configureServer({
    watcher,
    middlewares: { use() {} },
    ws: { send: (message) => sent.push(message) },
  });
  assert.deepEqual(
    watched,
    [path.join(root, "assets/data")],
    "the folder, not the files",
  );
  // Files saved together are told in any order, so one at a time here; and
  // some time more, for what should not have been sent.
  const settled = async (count) => {
    for (let tries = 0; sent.length < count && tries < 200; tries += 1)
      await new Promise((resolve) => setTimeout(resolve, 25));
    await new Promise((resolve) => setTimeout(resolve, 150));
  };
  await writeFile(at("sounds.toml"), "a =");
  watcher.emit("change", at("sounds.toml"));
  await new Promise((resolve) => setTimeout(resolve, 20));
  await writeFile(at("sounds.toml"), "a = 2");
  watcher.emit("change", at("sounds.toml"));
  await settled(1);
  // As Git and many editors save: another file in its place.
  await writeFile(at("new"), "a = 3");
  await rename(at("new"), at("sounds.toml"));
  watcher.emit("add", at("sounds.toml"));
  await settled(2);
  watcher.emit("change", at("combat.toml"));
  await settled(3);
  assert.deepEqual(
    sent.map(({ event, data: { ago, ...data } }) => ({ event, ...data })),
    [
      {
        event: "live-data:saved",
        source: "assets/data/sounds.toml",
        text: "a = 2",
      },
      {
        event: "live-data:saved",
        source: "assets/data/sounds.toml",
        text: "a = 3",
      },
      {
        event: "live-data:saved",
        needs: "assets/data/combat.toml",
        build: "the world server and the engine",
      },
    ],
  );
});

test("sends all the looks when one of their files is saved, new or gone", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "live-data-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const at = (name) => path.join(root, VISUALS, name);
  await mkdir(at("monk"), { recursive: true });
  await writeFile(at("shared.toml"), "[a]\n");
  await writeFile(at("monk/fists.toml"), "[b]");
  await writeFile(at(".#shared.toml"), "an editor");
  const sent = [];
  const watcher = Object.assign(new EventEmitter(), { add() {} });
  liveDataServer(root).configureServer({
    watcher,
    middlewares: { use() {} },
    ws: { send: (message) => sent.push(message.data) },
  });
  const next = async () => {
    for (let tries = 0; !sent.length && tries < 200; tries += 1)
      await new Promise((resolve) => setTimeout(resolve, 25));
    const [{ source, text }] = sent.splice(0);
    assert.equal(source, VISUALS);
    return text;
  };
  const part = (name, text) => `#@ ${VISUALS}/${name}\n${text}\n`;
  await writeFile(at("shared.toml"), "[a]\nk = 1\n");
  watcher.emit("change", at("shared.toml"));
  assert.equal(
    await next(),
    part("monk/fists.toml", "[b]") + part("shared.toml", "[a]\nk = 1\n"),
  );
  await writeFile(at("monk/kicks.toml"), "[c]");
  watcher.emit("add", at("monk/kicks.toml"));
  assert.equal(
    await next(),
    part("monk/fists.toml", "[b]") +
      part("monk/kicks.toml", "[c]") +
      part("shared.toml", "[a]\nk = 1\n"),
  );
  await rm(at("monk/fists.toml"));
  watcher.emit("unlink", at("monk/fists.toml"));
  assert.equal(
    await next(),
    part("monk/kicks.toml", "[c]") + part("shared.toml", "[a]\nk = 1\n"),
  );
});

test("the shipped page has none of it", async () => {
  const { output } = await build({
    root: path.join(repository, "web"),
    configFile: path.join(repository, "vite.config.ts"),
    logLevel: "silent",
    build: {
      write: false,
      rollupOptions: { input: path.join(repository, "web/index.html") },
    },
  });
  const code = output.map((file) => file.code ?? "").join("\n");
  assert.match(code, /assets\/character\.json/, "the loader is there");
  assert.doesNotMatch(code, /live-data|liveData|live-code|liveCode/);
});

test("the shipped engine is built without it", async () => {
  const manifest = await readFile(
    path.join(repository, "crates/arena-client/Cargo.toml"),
    "utf8",
  );
  assert.match(manifest, /^default = \["webgl2"\]$/m);
  assert.match(manifest, /^live-data = \[\]$/m);
  // Nothing turns it on by the way but the engine that takes changed code,
  // which is a program of its own (ADR 0216).
  assert.match(manifest, /^live-code = \["live-data"\]$/m);
  assert.equal(manifest.match(/"live-data"/g).length, 1);
  assert.equal(manifest.match(/"live-code"/g), null);
  // Nor the module over it, which only passes it on.
  const module = await readFile(
    path.join(repository, "crates/arena-web/Cargo.toml"),
    "utf8",
  );
  assert.match(module, /^default = \["webgl2"\]$/m);
  assert.match(module, /^live-data = \["arena-client\/live-data"\]$/m);
  assert.equal(module.match(/live-data"/g).length, 1);
  assert.doesNotMatch(module, /live-code/);
  const workspace = await readFile(path.join(repository, "Cargo.toml"), "utf8");
  assert.match(workspace, /^exclude = \["crates\/arena-live-code"\]$/m);
});

test("every shader the engine has built in is named as in need of a build", async () => {
  // Sent to the engine instead, it raises an error on every page load.
  const reload = await readFile(
    path.join(repository, "crates/arena-client/src/infusion_lab/reload.rs"),
    "utf8",
  );
  const list = reload.match(/const BUILT_IN: \[&str; \d+\] = \[([^\]]+)\]/)[1];
  const names = [...list.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.ok(names.length > 3);
  for (const name of names) {
    assert.equal(
      changed(`crates/arena-client/src/${name}`).build,
      "the engine",
      name,
    );
  }
});
