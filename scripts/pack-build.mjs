// What the shipped page sends packed, once instead of on every request:
// the engines (ADR 0217) as `<engine>.wasm.zst`, and `<engine>.wasm.br` for
// browsers that do not take zstd, and every model as `<model>.glb.zst`
// (ADR 0221). The web server sends them in place of the plain file
// (`precompressed` in deploy/Caddyfile), so one that belongs to another build
// would break the game: `--check` unpacks each and compares.
//
//   node scripts/pack-build.mjs [--check] web/public
//
// Packed models are kept by content beside the compressed textures
// (ARENA_TEXTURE_CACHE), so only a changed one is packed again.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { globSync } from "node:fs";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { availableParallelism, homedir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import * as zlib from "node:zlib";

const { constants } = zlib;
const LEVEL = 19;
const args = process.argv.slice(2);
const check = args[0] === "--check";
const folder = args.at(-1);
const cache = join(process.env.ARENA_TEXTURE_CACHE || join(homedir(), ".cache/pitborn/gpu-textures"), "models");
const engines = ["pkg/arena_client_bg.wasm", "pkg/arena_client_webgpu_bg.wasm"];
const models = globSync("assets/**/*.glb", { cwd: folder }).sort();
const packings = {
  zst: {
    pack: (bytes) =>
      promisify(zlib.zstdCompress)(bytes, {
        params: { [constants.ZSTD_c_compressionLevel]: LEVEL },
        pledgedSrcSize: bytes.length,
      }),
    unpack: promisify(zlib.zstdDecompress),
  },
  br: {
    // The highest quality takes a minute an engine for a few percent more.
    pack: (bytes) =>
      promisify(zlib.brotliCompress)(bytes, {
        params: {
          [constants.BROTLI_PARAM_QUALITY]: 9,
          [constants.BROTLI_PARAM_LGWIN]: 24,
          [constants.BROTLI_PARAM_SIZE_HINT]: bytes.length,
        },
      }),
    unpack: promisify(zlib.brotliDecompress),
  },
};

/** Whole or not at all, should the build be stopped half way. */
async function write(path, bytes) {
  const part = `${path}.${process.pid}.part`;
  await writeFile(part, bytes);
  await rename(part, path);
}

/** A model packed, from the cache if it was before. */
async function packedModel(plain) {
  const name = createHash("sha256").update(plain).digest("hex");
  const kept = join(cache, `${name}-${LEVEL}.zst`);
  try {
    return await readFile(kept);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const packed = await packings.zst.pack(plain);
  await write(kept, packed);
  return packed;
}

const sums = {};
async function one(file, end) {
  const { pack, unpack } = packings[end];
  const plain = await readFile(join(folder, file));
  const path = join(folder, `${file}.${end}`);
  if (check) {
    assert(plain.equals(await unpack(await readFile(path))), `${path} is of another build`);
    return;
  }
  const model = file.endsWith(".glb");
  const packed = await (model ? packedModel(plain) : pack(plain));
  await write(path, packed);
  const sum = (sums[model ? "models" : `${file}.${end}`] ??= [0, 0]);
  sum[0] += plain.length;
  sum[1] += packed.length;
}

const start = performance.now();
if (!check) await mkdir(cache, { recursive: true });
const work = [
  ...engines.flatMap((engine) => Object.keys(packings).map((end) => [engine, end])),
  ...models.map((model) => [model, "zst"]),
];
const worker = async () => {
  for (let next; (next = work.shift()); ) await one(...next);
};
await Promise.all(Array.from({ length: Math.min(availableParallelism(), 8) }, worker));
for (const [name, sum] of Object.entries(sums)) {
  const [plain, packed] = sum.map((bytes) => (bytes / 1e6).toFixed(1));
  console.log(`${name}: ${plain} MB, ${packed} MB packed`);
}
const seconds = ((performance.now() - start) / 1000).toFixed(1);
const what = `Engines and ${models.length} models`;
console.log(check ? `${what} compared with their packed copies in ${seconds} s` : `${what} packed in ${seconds} s`);
