import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { brotliDecompressSync, zstdDecompressSync } from "node:zlib";

const script = fileURLToPath(new URL("../../scripts/pack-build.mjs", import.meta.url));

test("packed engines and models hold their files, and one of another build is refused", async (t) => {
  const folder = await mkdtemp(join(tmpdir(), "pack-build-"));
  t.after(() => rm(folder, { recursive: true }));
  const env = { ...process.env, ARENA_TEXTURE_CACHE: join(folder, "cache") };
  const run = (...args) => promisify(execFile)(process.execPath, [script, ...args], { env });
  const engines = ["pkg/arena_client_bg.wasm", "pkg/arena_client_webgpu_bg.wasm"];
  const model = "assets/hub/models/hall.glb";
  await mkdir(join(folder, "pkg"));
  await mkdir(join(folder, "assets/hub/models"), { recursive: true });
  for (const name of [...engines, model]) await writeFile(join(folder, name), name.repeat(1000));
  const read = (name) => readFile(join(folder, name));

  await assert.rejects(run("--check", folder));
  await run(folder);
  for (const name of [...engines, model]) assert.deepEqual(zstdDecompressSync(await read(`${name}.zst`)), await read(name));
  for (const name of engines) assert.deepEqual(brotliDecompressSync(await read(`${name}.br`)), await read(name));
  await run("--check", folder);

  // A model is packed once: the second time it comes out of the cache.
  const kept = await readdir(join(folder, "cache/models"));
  assert.equal(kept.length, 1);
  await writeFile(join(folder, model), "a newer hall");
  await assert.rejects(run("--check", folder), /hall\.glb\.zst is of another build/);
  await run(folder);
  await run("--check", folder);
  assert.deepEqual(zstdDecompressSync(await read(`${model}.zst`)), await read(model));
  assert.equal((await readdir(join(folder, "cache/models"))).length, 2);

  await writeFile(join(folder, engines[1]), "a newer engine");
  await assert.rejects(run("--check", folder), /another build/);
});
