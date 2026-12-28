#!/usr/bin/env bash
# The engine alone, for the browser: web/public/pkg. scripts/build-web.sh
# runs it first; the infusion lab needs nothing else (ADR 0206).
#
# For trying a change: ARENA_WEB_PROFILE=quick compiles only what changed, and
# ARENA_RENDERERS=webgpu (or webgl2) builds one renderer and leaves the other's
# files as they are. scripts/build-quick.sh sets both. A quick build is marked
# by pkg/QUICK, and scripts/check-static-assets.py refuses to ship it.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(wasm-bindgen --version)" != 'wasm-bindgen 0.2.122' ]]; then
  echo 'Install the pinned CLI: cargo install wasm-bindgen-cli --version 0.2.122 --locked' >&2
  exit 1
fi
profile="${ARENA_WEB_PROFILE:-web}"
target="${CARGO_TARGET_DIR:-target}"
renderers=" ${ARENA_RENDERERS:-webgl2 webgpu} "
for renderer in $renderers; do
  case "$renderer" in webgl2 | webgpu) ;; *) echo "ARENA_RENDERERS: unknown renderer $renderer" >&2; exit 1 ;; esac
done
builds() { [[ "$renderers" == *" $1 "* ]]; }
if [[ "$profile" == web ]] && ! { builds webgl2 && builds webgpu; }; then
  echo 'The shipped profile (web) builds both renderers; use ARENA_WEB_PROFILE=quick for one' >&2
  exit 1
fi
# Two engine builds (ADR 0067): Bevy 0.20 compiles WebGPU and WebGL2 into
# separate binaries; the page loads the WebGPU one when the browser has an
# adapter. Separate target dirs keep each build's artifacts and cache apart.
if builds webgl2; then
  cargo build --locked -p arena-client --target wasm32-unknown-unknown --profile "$profile"
fi
if builds webgpu; then
  CARGO_TARGET_DIR="$target/webgpu" cargo build --locked -p arena-client --target wasm32-unknown-unknown \
    --profile "$profile" --no-default-features --features webgpu
fi
bindgen_flags=(--remove-producers-section)
if [[ "${ARENA_DEBUG_SYMBOLS:-0}" != 1 ]]; then
  bindgen_flags+=(--remove-name-section)
fi
mkdir -p web/public
if builds webgl2 && builds webgpu; then
  rm -rf web/public/pkg
fi
mkdir -p web/public/pkg
if [[ "$profile" == web ]]; then rm -f web/public/pkg/QUICK; else echo "$profile" >web/public/pkg/QUICK; fi
if builds webgl2; then
  rm -rf web/public/pkg/snippets
  wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir web/public/pkg --out-name arena_client "$target/wasm32-unknown-unknown/$profile/arena_client.wasm"
fi
if builds webgpu; then
# Each build numbers its inline JS snippets in its own order, under the same
# folder name: the WebGPU build gets its own snippets folder so neither
# overwrites the other's (otherwise one build imports from the wrong file).
rm -rf web/public/pkg/snippets-webgpu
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
fi
python3 - <<'PY'
import gzip, json
from pathlib import Path
sizes = {}
quick = Path('web/public/pkg/QUICK').exists()
for name, label in (('arena_client', 'WebGL2'), ('arena_client_webgpu', 'WebGPU')):
    p = Path(f'web/public/pkg/{name}_bg.wasm')
    if not p.exists():
        continue
    sizes[p.name] = p.stat().st_size
    print(f'{label} WASM: {p.stat().st_size:,} bytes' + ('' if quick else f'; gzip: {len(gzip.compress(p.read_bytes())):,} bytes'))
# The loading bar counts the engine's bytes against these (a compressed
# response carries no usable length).
Path('web/public/pkg/sizes.json').write_text(json.dumps(sizes) + '\n')
PY
