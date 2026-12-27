#!/usr/bin/env bash
# The engine alone, for the browser: web/public/pkg. scripts/build-web.sh
# runs it first; the infusion lab needs nothing else (ADR 0206).
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(wasm-bindgen --version)" != 'wasm-bindgen 0.2.122' ]]; then
  echo 'Install the pinned CLI: cargo install wasm-bindgen-cli --version 0.2.122 --locked' >&2
  exit 1
fi
profile="${ARENA_WEB_PROFILE:-web}"
target="${CARGO_TARGET_DIR:-target}"
# Two engine builds (ADR 0067): Bevy 0.20 compiles WebGPU and WebGL2 into
# separate binaries; the page loads the WebGPU one when the browser has an
# adapter. Separate target dirs keep each build's artifacts and cache apart.
cargo build --locked -p arena-client --target wasm32-unknown-unknown --profile "$profile"
CARGO_TARGET_DIR="$target/webgpu" cargo build --locked -p arena-client --target wasm32-unknown-unknown \
  --profile "$profile" --no-default-features --features webgpu
bindgen_flags=(--remove-producers-section)
if [[ "${ARENA_DEBUG_SYMBOLS:-0}" != 1 ]]; then
  bindgen_flags+=(--remove-name-section)
fi
mkdir -p web/public
rm -rf web/public/pkg
wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir web/public/pkg --out-name arena_client "$target/wasm32-unknown-unknown/$profile/arena_client.wasm"
# Each build numbers its inline JS snippets in its own order, under the same
# folder name: the WebGPU build gets its own snippets folder so neither
# overwrites the other's (otherwise one build imports from the wrong file).
webgpu_out="$(mktemp -d)"
trap 'rm -rf "$webgpu_out"' EXIT
wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir "$webgpu_out" --out-name arena_client_webgpu "$target/webgpu/wasm32-unknown-unknown/$profile/arena_client.wasm"
if [[ -d "$webgpu_out/snippets" ]]; then
  mv "$webgpu_out/snippets" web/public/pkg/snippets-webgpu
  # Only the module paths (`from '…'` and `from "…"`): the import object's
  # keys must keep the names baked into the .wasm.
  sed -i -E "s#(from )(['\"])\./snippets/#\1\2./snippets-webgpu/#g" "$webgpu_out/arena_client_webgpu.js"
fi
mv "$webgpu_out"/* web/public/pkg/
python3 - <<'PY'
import gzip, json
from pathlib import Path
sizes = {}
for name, label in (('arena_client', 'WebGL2'), ('arena_client_webgpu', 'WebGPU')):
    p = Path(f'web/public/pkg/{name}_bg.wasm')
    sizes[p.name] = p.stat().st_size
    print(f'{label} WASM: {p.stat().st_size:,} bytes; gzip: {len(gzip.compress(p.read_bytes())):,} bytes')
# The loading bar counts the engine's bytes against these (a compressed
# response carries no usable length).
Path('web/public/pkg/sizes.json').write_text(json.dumps(sizes) + '\n')
PY
