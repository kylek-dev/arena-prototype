import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { brotliDecompressSync, zstdDecompressSync } from "node:zlib";

const script = fileURLToPath(new URL("../../scripts/pack-engine.mjs", import.meta.url));
const run = (...args) => promisify(execFile)(process.execPath, [script, ...args]);

test("packed engines hold the engines, and one of another build is refused", async (t) => {
  const folder = await mkdtemp(join(tmpdir(), "pack-engine-"));
  t.after(() => rm(folder, { recursive: true }));
  const names = ["arena_client_bg.wasm", "arena_client_webgpu_bg.wasm"];
  for (const name of names) await writeFile(join(folder, name), name.repeat(1000));
  await assert.rejects(run("--check", folder));
  await run(folder);
  for (const name of names) {
    const read = (end) => readFile(join(folder, name + end));
    assert.deepEqual(zstdDecompressSync(await read(".zst")), await read(""));
    assert.deepEqual(brotliDecompressSync(await read(".br")), await read(""));
  }
  await run("--check", folder);
  await writeFile(join(folder, names[1]), "a newer engine");
  await assert.rejects(run("--check", folder), /another build/);
});
