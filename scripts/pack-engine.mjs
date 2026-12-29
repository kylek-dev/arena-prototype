// The shipped engines packed for the way, once instead of on every request
// (ADR 0217): `<engine>.wasm.zst`, and `<engine>.wasm.br` for browsers that do
// not take zstd. The web server sends them in place of the plain file
// (`precompressed` in deploy/Caddyfile), so one that belongs to another build
// would break the game: `--check` unpacks each and compares.
//
//   node scripts/pack-engine.mjs [--check] web/public/pkg
import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { promisify } from "node:util";
import * as zlib from "node:zlib";

const { constants } = zlib;
const args = process.argv.slice(2);
const check = args[0] === "--check";
const folder = args.at(-1);
const engines = ["arena_client_bg.wasm", "arena_client_webgpu_bg.wasm"];
const packings = {
  zst: {
    pack: (bytes) =>
      promisify(zlib.zstdCompress)(bytes, {
        params: { [constants.ZSTD_c_compressionLevel]: 19 },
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

const start = performance.now();
await Promise.all(
  engines.flatMap((engine) =>
    Object.entries(packings).map(async ([end, { pack, unpack }]) => {
      const plain = await readFile(join(folder, engine));
      const path = join(folder, `${engine}.${end}`);
      if (check) {
        assert(plain.equals(await unpack(await readFile(path))), `${path} is of another build`);
        return;
      }
      const packed = await pack(plain);
      await writeFile(path, packed);
      console.log(`${engine}.${end}: ${packed.length.toLocaleString("en-US")} bytes`);
    }),
  ),
);
const seconds = ((performance.now() - start) / 1000).toFixed(1);
console.log(`Engines ${check ? "compared with their packed copies" : "packed"} in ${seconds} s`);
