#!/bin/bash
# make.sh PIECE [preview|full] : builds, bakes, paints and films one piece of the Gladiator's set.
# preview: 1024 bake, few samples, pictures of 512 px. full: 2048 bake, pictures of 900 px. Result: $ROOT/r/PIECE-$TAG.png
set -e
P=$1; MODE=${2:-preview}; TAG=${3:-$MODE}
G=$(cd "$(dirname "$0")/.." && pwd); ROOT=${ROOT:-$HOME/pitborn-art/gear/gladiator-set/work}; W=$ROOT/$P
PY="systemd-run --user --scope -q -p MemoryMax=6G $HOME/dev/bodyfit-venv/bin/python"; BL="$HOME/dev/blender-5.3/blender -b --factory-startup -P"
[ $MODE = full ] && { SIZE=2048; AO=96; } || { SIZE=1024; AO=24; }
cd $G; date +%T
[ -n "$NOBUILD" ] || $PY gladiator/build.py $ROOT $P --size $SIZE
$HOME/.local/bin/pitborn-lock --gpu --mem 10G --timeout 600 -- $BL $G/bake.py -- $W --ao-samples $AO 2>&1 | grep -E "missed|Error|error|Trace" | grep -v HIP || true
$PY paint.py $W $W/maps --sizes 1280,1024 | tail -1
$HOME/dev/bodyfit-venv/bin/python $G/gladiator/views.py $ROOT $P $MODE $TAG
$HOME/.local/bin/pitborn-lock --gpu --mem 10G --timeout 600 -- $BL $G/shoot.py -- $W/shots-$TAG.json 2>&1 | grep -E "Error|Trace" | grep -v HIP || true
$HOME/dev/bodyfit-venv/bin/python $G/gladiator/views.py $ROOT $P $MODE $TAG --tile; date +%T
