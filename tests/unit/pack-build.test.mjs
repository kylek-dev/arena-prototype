import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { brotliDecompressSync, zstdCompressSync, zstdDecompressSync } from "node:zlib";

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

test("a texture of another build, or without its other part, is refused", async (t) => {
  const folder = await mkdtemp(join(tmpdir(), "pack-textures-"));
  t.after(() => rm(folder, { recursive: true }));
  const env = { ...process.env, ARENA_TEXTURE_CACHE: join(folder, "cache") };
  const run = (...args) => promisify(execFile)(process.execPath, [script, ...args], { env });
  await mkdir(join(folder, "pkg"));
  await mkdir(join(folder, "assets/hub"), { recursive: true });
  for (const name of ["arena_client_bg.wasm", "arena_client_webgpu_bg.wasm"]) await writeFile(join(folder, "pkg", name), name);
  await run(folder);
  const wall = join(folder, "assets/hub/wall.jpg.ktx2");
  const put = async (path, bytes) => {
    await writeFile(path, bytes);
    await writeFile(`${path}.zst`, zstdCompressSync(bytes));
  };
  // One level, then the 24 bytes that name the other part.
  const mark = (number) => Buffer.concat([Buffer.from("PITBTOP1"), Buffer.alloc(16, number)]);
  const half = Buffer.concat([Buffer.alloc(104), mark(1)]);
  half.writeUInt32LE(1, 40);
  await put(wall, half);
  await assert.rejects(run("--check", folder), /wall\.jpg\.ktx2\.top is missing/);
  await put(`${wall}.top`, Buffer.concat([mark(2), Buffer.alloc(16)]));
  await assert.rejects(run("--check", folder), /top is of another build/);
  await put(`${wall}.top`, Buffer.concat([mark(1), Buffer.alloc(16)]));
  await run("--check", folder);
  await writeFile(wall, Buffer.concat([half, Buffer.alloc(1)]));
  await assert.rejects(run("--check", folder), /wall\.jpg\.ktx2\.zst is of another build/);
});
