# Shared by the tools beside it; sourced, not run. They drive the infusion lab
# (ADR 0206) in a hidden Chrome on Windows, on the real graphics card.
#   PORT      the lab's port (8020)
#   GLOW      e.g. glow-hoarfrost-creep; empty is plain steel
#   VERSION   which version of the lab's page (that server's own)
#   RENDERER  webgpu (as most players have) or webgl2
# Every run has a temporary folder of its own, so agents can work at once.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
export PORT="${PORT:-8020}" GLOW="${GLOW-glow-hoarfrost-creep}" RENDERER="${RENDERER:-webgpu}"
NODE="${WINDOWS_NODE:-/mnt/c/Program Files/nodejs/node.exe}"
setup="$(curl -sf "http://127.0.0.1:$PORT/__infusion-lab/setup")" ||
  { echo "No infusion lab on port $PORT (scripts/infusion-lab.sh, scripts/infusion/checkout.sh)" >&2; exit 1; }
VERSION="${VERSION:-$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["name"])' "$setup")}"
work="$(mktemp -d /mnt/c/Windows/Temp/pb-infusion-XXXXXX)"
trap 'cd /; rm -rf "$work"' EXIT
mkdir "$work/node_modules"
cp -r "$(readlink -f "$root/node_modules/playwright-core")" "$work/node_modules/"
cp "$here"/lab.mjs "$work/"

# drive SCRIPT.mjs SECONDS JSON : runs it in $work; `job` in lab.mjs is JSON
# with the settings above.
drive() {
  cp "$here/$1" "$work/"
  python3 -I - "$PORT" "$GLOW" "$VERSION" "$RENDERER" "$3" "$root/web/dev/infusion-looks.ts" > "$work/job.json" <<'PY'
import json, re, sys
port, glow, version, renderer, more, looks = sys.argv[1:]
# The game's camera, a little from the side.
metres, pitch = re.search(r"GAME_VIEW = \{ distance: ([\d.]+), pitch: ([\d.]+) \}", open(looks).read()).groups()
print(json.dumps({"port": int(port), "glow": glow, "version": version, "renderer": renderer,
                  "gameView": f"0.35,{pitch},{metres}", **json.loads(more)}))
PY
  (cd "$work" && timeout "$2" "$NODE" "$1")
}

# py PACKAGES SCRIPT ARGS... : an isolated Python with "a b" packages.
py() {
  local with=() each
  for each in $1; do with+=(--with "$each"); done
  shift
  uv run --quiet --no-project "${with[@]}" python -I "$@"
}

# One film or measurement at a time on the graphics card.
on_card() {
  if command -v pitborn-lock >/dev/null; then pitborn-lock --gpu -- "$@"
  elif [[ -x "$HOME/.local/bin/pitborn-lock" ]]; then "$HOME/.local/bin/pitborn-lock" --gpu -- "$@"
  else "$root/scripts/with-lock.sh" -- "$@"; fi
}
