#!/usr/bin/env bash
# The engine alone, for the browser: web/public/pkg. scripts/build-web.sh
# runs it first; the infusion lab needs nothing else (ADR 0206).
set -euo pipefail
cd "$(dirname "$0")/.."
# ARENA_ENGINES: which engines to build, `webgl2 webgpu` unless set. GitHub
# builds each on a machine of its own (ADR 0211) and then runs this with none,
# which takes the two already in web/public/pkg and only checks and lists them.
# ARENA_WEB_PROFILE=quick compiles only what changed (scripts/build-quick.sh);
# one engine then leaves the other's files as they are. A quick build is marked
# by pkg/QUICK, and scripts/check-static-assets.py refuses to ship it.
read -ra engines <<< "${ARENA_ENGINES-webgl2 webgpu}"
webgl2=0 webgpu=0
for engine in ${engines[@]+"${engines[@]}"}; do
  case "$engine" in
    webgl2) webgl2=1 ;;
    webgpu) webgpu=1 ;;
    *) echo "ARENA_ENGINES: no engine is called $engine" >&2; exit 1 ;;
  esac
done
if [[ "$webgl2$webgpu" != 00 && "$(wasm-bindgen --version)" != 'wasm-bindgen 0.2.122' ]]; then
  echo 'Install the pinned CLI: cargo install wasm-bindgen-cli --version 0.2.122 --locked' >&2
  exit 1
fi
profile="${ARENA_WEB_PROFILE:-web}"
target="${CARGO_TARGET_DIR:-target}"
# A quick engine takes edited data from the dev server (`npm run dev`, ADR
# 0210). The shipped one never can: check-static-assets.py looks for it.
live=()
if [[ "$profile" == quick ]]; then
  live=(--features live-data)
  # The quick profile drops names; keep them when a readable stack is wanted.
  if [[ "${ARENA_DEBUG_SYMBOLS:-0}" == 1 ]]; then
    export CARGO_PROFILE_QUICK_STRIP=debuginfo
  fi
fi
# Two engine builds (ADR 0067): Bevy 0.20 compiles WebGPU and WebGL2 into
# separate binaries; the page loads the WebGPU one when the browser has an
# adapter. Separate target dirs keep each build's artifacts and cache apart.
if [[ "$webgl2" == 1 ]]; then
  cargo build --locked -p arena-web --target wasm32-unknown-unknown --profile "$profile" ${live[@]+"${live[@]}"}
fi
if [[ "$webgpu" == 1 ]]; then
  CARGO_TARGET_DIR="$target/webgpu" cargo build --locked -p arena-web --target wasm32-unknown-unknown \
    --profile "$profile" --no-default-features --features webgpu ${live[@]+"${live[@]}"}
fi
bindgen_flags=(--remove-producers-section)
if [[ "${ARENA_DEBUG_SYMBOLS:-0}" != 1 ]]; then
  bindgen_flags+=(--remove-name-section)
fi
mkdir -p web/public
if [[ "$webgl2$webgpu" == 11 || ("$webgl2$webgpu" != 00 && "$profile" == web) ]]; then
  rm -rf web/public/pkg
fi
mkdir -p web/public/pkg
# Packed copies (scripts/pack-engine.mjs) are of the engines before this; the
# web server would go on sending them.
rm -f web/public/pkg/*.wasm.zst web/public/pkg/*.wasm.br
if [[ "$profile" != web ]]; then
  echo "$profile" >web/public/pkg/QUICK
fi
if [[ "$webgl2" == 1 ]]; then
  rm -rf web/public/pkg/snippets
  wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir web/public/pkg --out-name arena_client "$target/wasm32-unknown-unknown/$profile/arena_web.wasm"
fi
# Each build numbers its inline JS snippets in its own order, under the same
# folder name: the WebGPU build gets its own snippets folder so neither
# overwrites the other's (otherwise one build imports from the wrong file).
if [[ "$webgpu" == 1 ]]; then
  rm -rf web/public/pkg/snippets-webgpu
  webgpu_out="$(mktemp -d)"
  trap 'rm -rf "$webgpu_out"' EXIT
  wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir "$webgpu_out" --out-name arena_client_webgpu "$target/webgpu/wasm32-unknown-unknown/$profile/arena_web.wasm"
  if [[ -d "$webgpu_out/snippets" ]]; then
    mv "$webgpu_out/snippets" web/public/pkg/snippets-webgpu
    # Only the module paths (`from '…'` and `from "…"`): the import object's
    # keys must keep the names baked into the .wasm.
    sed -i -E "s#(from )(['\"])\./snippets/#\1\2./snippets-webgpu/#g" "$webgpu_out/arena_client_webgpu.js"
  fi
  mv "$webgpu_out"/* web/public/pkg/
fi
python3 - ${engines[@]+"${engines[@]}"} <<'PY'
import gzip, json, sys
from pathlib import Path
made = sys.argv[1:]  # None: both have to be there already.
sizes = {}
quick = Path('web/public/pkg/QUICK').exists()
for name, label in (('arena_client', 'WebGL2'), ('arena_client_webgpu', 'WebGPU')):
    p = Path(f'web/public/pkg/{name}_bg.wasm')
    if made and label.lower() not in made and not (quick and p.exists()):
        continue
    sizes[p.name] = p.stat().st_size
    print(f'{label} WASM: {p.stat().st_size:,} bytes' + ('' if quick else f'; gzip: {len(gzip.compress(p.read_bytes())):,} bytes'))
# The loading bar counts the engine's bytes against these (a compressed
# response carries no usable length).
Path('web/public/pkg/sizes.json').write_text(json.dumps(sizes) + '\n')
PY
