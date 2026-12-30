// What the shipped page sends packed, once instead of on every request:
// the engines (ADR 0217) as `<engine>.wasm.zst`, and `<engine>.wasm.br` for
// browsers that do not take zstd, and every model as `<model>.glb.zst`
// (ADR 0222). The web server sends them in place of the plain file
// (`precompressed` in deploy/Caddyfile), so one that belongs to another build
// would break the game: `--check` unpacks each and compares.
//
//   node scripts/pack-build.mjs [--check] web/public
//
// The textures come packed from an earlier step (`gpu-textures`); `--check`
// compares those as well, and that a texture in two parts (ADR 0223) has the
// second one its first one names.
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
const textures = check ? globSync("assets/**/*.{ktx2,ktx2.top}", { cwd: folder }).sort() : [];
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

/** What a texture's first part says of its second: 24 bytes, or nothing. */
function secondPart(ktx2) {
  const at = 80 + 24 * ktx2.readUInt32LE(40);
  const mark = ktx2.subarray(at, at + 24);
  return mark.toString("latin1", 0, 8) === "PITBTOP1" ? mark : null;
}

/** One texture's file against its packed copy, and against its other part. */
async function texture(file) {
  const path = join(folder, file);
  const plain = await readFile(path);
  assert(plain.equals(await packings.zst.unpack(await readFile(`${path}.zst`))), `${path}.zst is of another build`);
  if (file.endsWith(".top")) return;
  const wanted = secondPart(plain);
  const top = await readFile(`${path}.top`).catch(() => null);
  const belongs = wanted ? top?.subarray(0, 24).equals(wanted) : top === null;
  assert(belongs, `${path}.top is ${top ? "of another build" : "missing"}`);
}

const start = performance.now();
if (!check) await mkdir(cache, { recursive: true });
const work = [
  ...engines.flatMap((engine) => Object.keys(packings).map((end) => [engine, end])),
  ...models.map((model) => [model, "zst"]),
  ...textures.map((file) => [file]),
];
const worker = async () => {
  for (let next; (next = work.shift()); ) await (next.length === 1 ? texture(...next) : one(...next));
};
await Promise.all(Array.from({ length: Math.min(availableParallelism(), 8) }, worker));
for (const [name, sum] of Object.entries(sums)) {
  const [plain, packed] = sum.map((bytes) => (bytes / 1e6).toFixed(1));
  console.log(`${name}: ${plain} MB, ${packed} MB packed`);
}
const seconds = ((performance.now() - start) / 1000).toFixed(1);
const what = `Engines, ${models.length} models${check ? ` and ${textures.length} textures` : ""}`;
console.log(check ? `${what} compared with their packed copies in ${seconds} s` : `${what} packed in ${seconds} s`);
