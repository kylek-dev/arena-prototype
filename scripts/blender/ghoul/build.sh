#!/usr/bin/env bash
# Makes the Necromancer's Ghoul (ADR 0230) from its art folder, which is not in
# Git: ghoul-meshy.glb, and in work/ the rigged copy (rigged.glb) and the
# captured motions (mv_*.glb). assets/provenance/characters.md names them.
#
#   GHOUL_ART=FOLDER scripts/blender/ghoul/build.sh [--clips | --export] [SIZE]
#
# --clips begins at the motions, --export at the file; SIZE is the textures'.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${GHOUL_ART:?set it to the folder with the art}"
export GHOUL_ART PYTHONDONTWRITEBYTECODE=1
from=all
case ${1:-} in --clips | --export) from=${1#--}; shift ;; esac
size=${1:-1024}
blender=${BLENDER:-$HOME/dev/blender-5.3/blender}
run() { "$blender" -b --factory-startup --python-exit-code 1 -P "$here/$1" -- "${@:2}"; }
if [ "$from" = all ]; then
  run high.py
  run low.py
  run uv.py
  run bake.py
fi
[ "$from" = export ] || run clips.py
uv run --no-project --with pillow==12.3.0 --with numpy==2.2.6 python "$here/maps.py" "$size"
run export.py "$size" "$GHOUL_ART/work/ghoul.glb"
python3 "$here/place.py" "$GHOUL_ART/work/ghoul.glb"
