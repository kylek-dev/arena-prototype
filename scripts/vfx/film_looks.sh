#!/usr/bin/env bash
# Films looks in the native VFX lab, one after another under one hold of the
# heavy-job lock, then encodes each film.
#
# Usage: scripts/vfx/film_looks.sh [--assets] [--foe] LOOK[:CAM[,CAM...]]...
#   LOOK      a look's id in assets/data/visuals/
#   CAM       game, close, impact or around (default game,impact)
#   --assets  first prepare the textures and shapes the lab reads; needed once
#             a checkout, and after effects.png or shapes.glb changed
#   --foe     as an enemy's spell (films go to LOOK-CAM-foe)
# Writes target/vfx-review/film/LOOK-CAM/{frame_####.png,film.mp4}.
# ARENA_VISUALS=FOLDER tries the looks of another folder (a changed copy).
set -euo pipefail
cd "$(dirname "$0")/../.."
assets=0 foe=()
while [[ "${1:-}" == --* ]]; do
  case "$1" in
    --assets) assets=1 ;;
    --foe) foe=(--foe) ;;
    *) sed -n '2,14p' "$0" >&2; exit 2 ;;
  esac
  shift
done
if [[ $# -eq 0 ]]; then sed -n '2,14p' "$0" >&2; exit 2; fi
if [[ -z "${FILM_LOOKS_LOCKED:-}" ]]; then
  export FILM_LOOKS_LOCKED=1
  again=(); [[ $assets == 1 ]] && again+=(--assets)
  exec scripts/with-lock.sh --timeout 3400 -- "$0" "${again[@]}" "${foe[@]}" "$@"
fi
if [[ $assets == 1 ]]; then ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh | tail -n 1; fi
cargo build --quiet --locked -p arena-proclab
bad=0
for item in "$@"; do
  look="${item%%:*}" cams="game,impact"
  [[ "$item" == *:* ]] && cams="${item#*:}"
  for cam in ${cams//,/ }; do
    film="target/vfx-review/film/$look-$cam${foe:+-foe}"
    rm -f "$film"/frame_*.png
    mkdir -p "$film"
    if ! ./target/debug/arena-proclab --vfx-lab "$look" --film "$film" --camera "$cam" "${foe[@]}" \
        >"$film/lab.log" 2>&1 || ! compgen -G "$film/frame_*.png" >/dev/null; then
      # The graphics driver complains on every run; that is not the fault.
      echo "FAILED $look $cam:"
      grep -E -A1 "panicked|(ERROR|WARN).*arena_" "$film/lab.log" | head -n 8 | cut -c1-400
      bad=1; continue
    fi
    scripts/vfx/film_to_mp4.sh "$film" >/dev/null && echo "$film/film.mp4"
  done
done
exit $bad
