#!/usr/bin/env bash
# Full rebuild: fit (4096 masters) -> skin paint -> regions -> textures -> faces, brows, ear fold -> kit GLB + manifest.
# KIT_BODY picks the body (bodies.py; default human-male). The prep stages (README) run once before this.
set -euo pipefail; cd "$(dirname "$0")"
PY=${KIT_PYTHON:-$HOME/dev/warrior/.venv/bin/python}
./run_fit.sh 4096
$PY textures.py | tail -2
$PY faces.py | tail -3
$PY brows.py | tail -1
$PY ear_fold.py | tail -1
$PY textures.py > /dev/null
$PY build_kit.py | tail -3
