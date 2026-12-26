#!/usr/bin/env bash
# Stills from the infusion lab, both weapons close and from the game's distance
# or the ones asked for.
#   PORT=8031 GLOW=glow-thunder-vein scripts/infusion/shots.sh OUTDIR [SHOT ...]
# SHOT is NAME:WEAPON:BACKGROUND:VIEW:MOTION:RENDERER; WEAPON D (dagger) or G
# (greatsword); BACKGROUND dark, gray, pale, stone or sand; VIEW yaw,pitch,metres,
# `far` (the game's camera) or empty; later parts can be left out.
# WAIT (16 s): the flipbook sheets come about ten seconds after the blade.
source "$(dirname "$0")/lab.sh"
out="${1:?OUTDIR}"; shift
mkdir -p "$out"
[[ $# -gt 0 ]] || set -- close:D:dark:0.0,0.05,0.6 dagger:D:stone:0.35,0.15,0.9 sword:G:stone:0.35,0.15,1.9::webgl2 far:D:stone:far
list="$(python3 -I -c '
import json, sys
keys = ["name", "weapon", "background", "view", "motion", "renderer"]
shots = []
for text in sys.argv[2:]:
    shot = {k: v for k, v in zip(keys, text.split(":")) if v}
    if shot.get("view") == "far": del shot["view"]; shot["far"] = True
    shots.append(shot)
print(json.dumps({"wait": float(sys.argv[1]) * 1000, "shots": shots}))' "${WAIT:-16}" "$@")"
drive shots.mjs 170 "$list"
cp "$work"/*.png "$out/"
