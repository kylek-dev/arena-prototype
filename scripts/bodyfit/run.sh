#!/usr/bin/env bash
# One body, end to end: sculpt -> renders -> landmarks -> fit -> kit GLB -> gates.  ./run.sh BODY
# Every heavy step runs under the machine-wide lock (scripts/with-lock.sh), one at a time, niced.
# BODYFIT_PYTHON: a Python 3.12 with numpy, scipy, libigl, trimesh, pyyaml, pillow, opencv and mediapipe
# (default ~/dev/bodyfit-venv/bin/python); BLENDER (default ~/dev/blender-5.3/blender).
set -euo pipefail; cd "$(dirname "$0")"
B=$1; PY=${BODYFIT_PYTHON:-$HOME/dev/bodyfit-venv/bin/python}; BL=${BLENDER:-$HOME/dev/blender-5.3/blender}
LOCK="$(git rev-parse --show-toplevel)/scripts/with-lock.sh"; [ -x "$LOCK" ] || LOCK=$HOME/pitborn/scripts/with-lock.sh
heavy() { "$LOCK" --mem 12G -- timeout 2400 nice -n 10 "$@"; }
cfg() { $PY -c "from common import load_config; import json, sys; c = load_config('$B'); print($1)"; }
W=$(cfg "c['work']"); START=$(date +%s)
views() {   # sculpt, transform, out dir, views json
  heavy "$BL" -b --factory-startup --python-exit-code 1 -P render_views.py -- "$1" "$2" "$3" "$4" 2>&1 | grep -E "^rendered|Error|Traceback" || true
  heavy $PY detect.py "$3" 2>&1 | grep -c "found$" | sed 's/^/detections found: /'
}
$PY prep.py "$B"
views "$(cfg "c['sculpt']")" "$W/transform.json" "$W/views" "$(cfg "json.dumps(c['views'])")"
$PY landmarks.py "$B" | tail -4
HT=$(cfg "c.get('head_target') or ''")
if [ -n "$HT" ] && [ "$HT" != same ]; then          # a separate head sculpt: its own renders and landmarks
  $PY prep.py "$B" --head; HW=$(cfg "c['out'] + 'head/work'")
  views "$(cfg "c['out'] and __import__('os').path.join(__import__('common').ART, c['head_target'])")" "$HW/transform.json" "$HW/views" \
        "$(cfg "json.dumps(dict(c['views'], body=[], head_only=True))")"
  $PY landmarks.py "$B" --head | tail -3
fi
heavy $PY fit.py "$B" | grep -v "^   alpha"
heavy $PY kit.py "$B"
if [ -n "$HT" ] && [ "$HT" != same ]; then heavy $PY headpaint.py "$B"; fi
heavy $PY gates.py "$B" | tail -1
echo "$B: full run $(( $(date +%s) - START )) s"
