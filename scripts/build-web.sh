#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# ARENA_ASSETS_ONLY=1 prepares web/public/assets and stops: what the native
# lab needs (crates/arena-proclab), without building the engine or the page.
assets_only="${ARENA_ASSETS_ONLY:-0}"
if [[ "$assets_only" != 1 && "$(wasm-bindgen --version)" != 'wasm-bindgen 0.2.122' ]]; then
  echo 'Install the pinned CLI: cargo install wasm-bindgen-cli --version 0.2.122 --locked' >&2
  exit 1
fi
profile="${ARENA_WEB_PROFILE:-web}"
start_seconds=$SECONDS
# Two engine builds (ADR 0067): Bevy 0.20 compiles WebGPU and WebGL2 into
# separate binaries; the page loads the WebGPU one when the browser has an
# adapter. Separate target dirs keep each build's artifacts and cache apart.
if [[ "$assets_only" != 1 ]]; then
  cargo build --locked -p arena-client --target wasm32-unknown-unknown --profile "$profile"
  CARGO_TARGET_DIR=target/webgpu cargo build --locked -p arena-client --target wasm32-unknown-unknown \
    --profile "$profile" --no-default-features --features webgpu
fi
mkdir -p web/public/pkg web/public/assets/characters
python3 scripts/prepare_character.py
mkdir -p web/public/assets/licenses
cp assets/animations/LICENSE.txt web/public/assets/licenses/universal-strafes-MIT.txt
cp crates/arena-client/src/spell_vfx/fx/slashfx-LICENSE.txt web/public/assets/licenses/slashfx-MIT.txt
python3 scripts/prepare_weapon.py
# Prepared CC0 textures are tracked; regenerate them with scripts/fetch_textures.py.
rm -rf web/public/assets/textures
mkdir -p web/public/assets/textures
cp assets/textures/*.png web/public/assets/textures/
# Painted sets for procedural scenery (scripts/scenery/prepare_textures.py).
mkdir -p web/public/assets/textures/scenery
cp assets/textures/scenery/*.jpg web/public/assets/textures/scenery/
# What infusions are made of (scripts/vfx/pack_infusions.py).
mkdir -p web/public/assets/textures/infusions
cp assets/textures/infusions/*.png web/public/assets/textures/infusions/
# The hub's finished models (built offline by scripts/hub/).
rm -rf web/public/assets/hub
mkdir -p web/public/assets/hub/models/textures
cp assets/hub/models/*.glb web/public/assets/hub/models/
# Their shared textures (scripts/hub/share_textures.py), one file each.
cp assets/hub/models/textures/* web/public/assets/hub/models/textures/
# Map files for the in-game editor; the WASM also embeds colosseum.json.
# Spell effects, second generation (ADR 0130): the painted sprite layers
# and the effect shapes.
rm -rf web/public/assets/vfx
mkdir -p web/public/assets/vfx
cp assets/vfx/effects.png assets/vfx/shapes.glb web/public/assets/vfx/
# The flipbook sheets, once there are any.
if [[ -f assets/vfx/sheets.png ]]; then
  cp assets/vfx/sheets.png web/public/assets/vfx/
fi
rm -rf web/public/assets/maps
mkdir -p web/public/assets/maps
cp assets/maps/*.json web/public/assets/maps/
# Static builds have no listing endpoint; the editor's Open list reads this.
python3 - <<'PY'
import json
from pathlib import Path
maps = []
for path in sorted(Path('assets/maps').glob('*.json')):
    maps.append({'id': path.stem, 'name': json.loads(path.read_text()).get('name', path.stem)})
Path('web/public/assets/maps/index.json').write_text(json.dumps({'maps': maps}, indent=2) + '\n')
PY
# CC0 Quaternius props for map placement, with shared shrunken textures.
python3 scripts/prepare_props.py
# The game sounds, from the private folder beside the repository (ADR 0135);
# without it the game is silent.
python3 scripts/audio/pack_sounds.py
# A block-compressed copy beside every texture, for graphics cards that read
# one (ADR 0176), last: it needs the finished models to know what each holds.
cargo run --quiet --locked --release -p arena-textures --bin gpu-textures -- \
  web/public/assets "${ARENA_TEXTURE_CACHE:-$HOME/.cache/pitborn/gpu-textures}"
if [[ "$assets_only" == 1 ]]; then
  echo "Prepared web/public/assets only"
  exit 0
fi
bindgen_flags=(--remove-producers-section)
if [[ "${ARENA_DEBUG_SYMBOLS:-0}" != 1 ]]; then
  bindgen_flags+=(--remove-name-section)
fi
rm -rf web/public/pkg
wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir web/public/pkg --out-name arena_client "target/wasm32-unknown-unknown/$profile/arena_client.wasm"
# Each build numbers its inline JS snippets in its own order, under the same
# folder name: the WebGPU build gets its own snippets folder so neither
# overwrites the other's (otherwise one build imports from the wrong file).
webgpu_out="$(mktemp -d)"
trap 'rm -rf "$webgpu_out"' EXIT
wasm-bindgen --target web "${bindgen_flags[@]}" --out-dir "$webgpu_out" --out-name arena_client_webgpu "target/webgpu/wasm32-unknown-unknown/$profile/arena_client.wasm"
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
echo "Build and bindings: $((SECONDS-start_seconds)) seconds"
npm run build
python3 scripts/check-static-assets.py
echo 'Serve production: npm run serve; UI development: npm run dev'
