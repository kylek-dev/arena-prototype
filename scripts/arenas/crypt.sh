#!/usr/bin/env bash
# Builds the Candle Crypt's models: scripts/arenas/crypt.sh [part ...] [--fast]
# With BLENDER unset, ~/dev/blender-5.3/blender, else a Windows Blender 5.3 from WSL.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/crypt_kit.py"
blender="${BLENDER:-$HOME/dev/blender-5.3/blender}"
if [[ ! -x "$blender" ]]; then
  blender="/mnt/c/Program Files/Blender Foundation/Blender 5.3/blender.exe"
  script="$(wslpath -w "$script")"
fi
"$here/../with-lock.sh" --gpu -- "$blender" -b --factory-startup --python-exit-code 1 --python "$script" -- "$@"
