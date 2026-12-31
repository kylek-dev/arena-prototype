#!/usr/bin/env bash
# Makes the mountains round the hub (ADR 0224) from nothing but these scripts:
# the painted cube, the picture and model of the three spires, and the map of
# where the fog may drift. About 40 minutes, most of it the fog on every core.
#
#   PEAKS_WORK=DIR PYTHON=python BLENDER=blender scripts/hub/peaks/make.sh [terrain|spires|paint]
#
# From a step on; `paint` keeps the mountains and rocks as they are. PYTHON
# needs numpy, scipy, numba, opencv, scikit-image and Pillow; Blender 5.3
# renders on the graphics card. Run it through the machine's lock.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/../../../assets/hub/peaks"
export PEAKS_WORK="${PEAKS_WORK:-$HOME/pitborn-art/hub/peaks}"
python="${PYTHON:-python3}"
render() { "${BLENDER:-blender}" -b --factory-startup -P "$here/$1" -- "${@:2}"; }
from="${1:-terrain}"
work="$PEAKS_WORK/renders"
mkdir -p "$PEAKS_WORK/data" "$work"
if [[ "$from" == terrain ]]; then
  "$python" "$here/build_range.py"
fi
if [[ "$from" != paint ]]; then
  "$python" "$here/spires.py"
fi
# The mountains without the spires, then the spires alone at a finer grain.
render scene.py "$work/range" 2048 32 0145 --no-towers
render scene.py "$work/towers" 3072 48 015
"$python" "$here/fog.py" "$work/range" "$work/peaks.png" 2048 towers=0
"$python" "$here/fog.py" "$work/towers" "$work/towers.png" 3072 only=1
"$python" "$here/free.py" "$work/range" "$out/free-data.png"
"$python" "$here/spires_atlas.py" "$work/towers" "$out/spires.png" "$work/spires.json"
render spires_game.py "$work/spires.json" "$out/spires.glb" 5500
"$python" - "$work/peaks.png" "$out/peaks-cube.jpg" <<'PY'
import sys
from PIL import Image
Image.open(sys.argv[1]).convert("RGB").save(sys.argv[2], quality=95, subsampling=0, optimize=True)
PY
