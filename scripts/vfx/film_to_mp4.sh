#!/usr/bin/env bash
# Turns a film of the VFX lab (the frame_####.png files that `--film DIR`
# wrote) into an H.264 video with the ffmpeg inside Blender, so no system
# package is needed.
#
# Usage: scripts/vfx/film_to_mp4.sh DIR [FPS] [OUT.mp4] [LOOPS] [SOUND.wav]
#   FPS    the film's --fps (default 30); a lower one plays it slowed
#   OUT    default DIR/film.mp4
#   LOOPS  how many times the loop plays (default 1)
#   SOUND  a WAV to play under it, from its first frame (default silent)
# BLENDER names the Blender 5.3 binary (default ~/dev/blender-5.3/blender).
set -euo pipefail
if [[ $# -lt 1 || ! -d "$1" ]]; then
  sed -n '2,13p' "$0" >&2
  exit 2
fi
blender="${BLENDER:-$HOME/dev/blender-5.3/blender}"
dir="$(cd "$1" && pwd)"
out="$(realpath -m "${3:-$dir/film.mp4}")"
"$blender" -b --factory-startup --python-exit-code 1 \
  -P "$(dirname "$0")/film_to_mp4.py" -- "$dir" "${2:-30}" "$out" "${4:-1}" ${5:+"$(realpath "$5")"} >"$dir/film_to_mp4.log" 2>&1 || {
  tail -n 20 "$dir/film_to_mp4.log" >&2
  exit 1
}
rm -f "$dir/film_to_mp4.log"
ls -l "$out"
