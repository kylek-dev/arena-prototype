#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# ARENA_ASSETS_ONLY=1 prepares web/public/assets and stops: what the native
# lab needs (crates/arena-proclab), without building the engine or the page.
assets_only="${ARENA_ASSETS_ONLY:-0}"
start_seconds=$SECONDS
if [[ "$assets_only" != 1 ]]; then
  ./scripts/build-engine.sh
fi
mkdir -p web/public/assets/characters
# Models are written afresh, never into the old file: a quick build's dist/ is
# hard links to these, and would hold a new model beside the old one's packed
# copy, which the web server sends in its place (ADR 0222).
find web/public/assets -name '*.glb' -delete -o -name '*.glb.zst' -delete
python3 scripts/prepare_character.py
# The bodies of summoned units (ADR 0230), with their textures beside them.
rm -rf web/public/assets/characters/units
cp -R assets/characters/units web/public/assets/characters/units
mkdir -p web/public/assets/licenses
cp assets/animations/LICENSE.txt web/public/assets/licenses/universal-strafes-MIT.txt
cp crates/arena-client/src/spell_vfx/fx/slashfx-LICENSE.txt web/public/assets/licenses/slashfx-MIT.txt
python3 scripts/prepare_weapon.py
# Armor on trial, one file a body (scripts/gear/export.py, ADR 0208); worn only with ?gear=.
rm -rf web/public/assets/gear
mkdir -p web/public/assets/gear
cp -R assets/gear/. web/public/assets/gear/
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
# The mountains round it (ADR 0224).
mkdir -p web/public/assets/hub/peaks
cp assets/hub/peaks/*.jpg assets/hub/peaks/*.png assets/hub/peaks/*.glb web/public/assets/hub/peaks/
# The arena maps' own models with their textures (scripts/arenas/), and what
# else the client reads of a map's textures: those its sets.json names are
# only what the models are built from. The scene.json is in the WASM.
python3 - <<'PY'
import json, shutil
from pathlib import Path
out = Path('web/public/assets/arenas')
shutil.rmtree(out, ignore_errors=True)
for arena in sorted(Path('assets/arenas').iterdir()):
    kept = [p for p in arena.glob('models/*.glb')] + [p for p in arena.glob('models/textures/*')]
    sets = arena / 'textures/sets.json'
    named = sets.read_text() if sets.exists() else ''
    kept += [p for p in arena.glob('textures/*') if p.suffix in ('.png', '.jpg') and f'"{p.name}"' not in named]
    for path in kept:
        to = out / path.relative_to('assets/arenas')
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, to)
PY
# Map files for the in-game editor; the WASM also embeds colosseum.json.
# Spell effects, second generation (ADR 0130): the painted sprite layers
# and the effect shapes.
rm -rf web/public/assets/vfx
mkdir -p web/public/assets/vfx
# Ossuary's wall too.
cp assets/vfx/effects.png assets/vfx/shapes.glb assets/vfx/bone-wall.glb web/public/assets/vfx/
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
# A quick build stays plain: packing the engine takes longer than building it.
if [[ "${ARENA_WEB_PROFILE:-web}" == web ]]; then
  node scripts/pack-build.mjs web/public
fi
echo "Build and bindings: $((SECONDS-start_seconds)) seconds"
npm run build
python3 scripts/check-static-assets.py
if [[ "${ARENA_WEB_PROFILE:-web}" == web ]]; then
  node scripts/pack-build.mjs --check dist
fi
echo 'Serve production: npm run serve; UI development: npm run dev'
