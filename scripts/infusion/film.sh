#!/usr/bin/env bash
# A film of an infusion, 30 pictures a second, taken live: with a stepped clock
# the shaders read a speed of zero. Two scenes side by side, and a contact strip
# to look at yourself. Keep the card free of other work meanwhile.
#   PORT=8031 GLOW=glow-thunder-vein scripts/infusion/film.sh OUT.mp4 [SCENE ...]
# SCENE is LABEL:WEAPON:MOTION:BACKGROUND:VIEW:RENDERER. Without any: the dagger
# still and running, then both weapons swinging. FRAMES (75). Writes OUT.mp4 and
# OUT-strip.jpg (a row a scene).
[[ "${INFUSION_ON_CARD:-}" == 1 ]] || { source "$(dirname "$0")/lab.sh"; rm -rf "$work"; trap - EXIT; INFUSION_ON_CARD=1 on_card "$0" "$@"; exit; }
source "$(dirname "$0")/lab.sh"
out="$(realpath -m "${1:?OUT.mp4}")"; shift
[[ $# -gt 0 ]] || set -- "Held still:D:still:dark:0.0,0.05,0.75" "Running:D:run" "Dagger, swinging:D:swing" "Greatsword, swinging:G:swing:::webgl2"
list="$(python3 -I -c '
import json, sys
keys = ["label", "weapon", "motion", "background", "view", "renderer"]
print(json.dumps({"frames": int(sys.argv[1]), "scenes": [{k: v for k, v in zip(keys, s.split(":")) if v} for s in sys.argv[2:]]}))' "${FRAMES:-75}" "$@")"
drive film.mjs 280 "$list"
mkdir -p "$(dirname "$out")"
py "pillow imageio-ffmpeg" "$here/film_join.py" "$work" "$out"
