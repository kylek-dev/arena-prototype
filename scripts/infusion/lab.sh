# Shared by the tools beside it; sourced, not run. They drive the infusion lab
# (ADR 0206) in a hidden Chrome on Windows, on the real graphics card.
#   PORT      the lab's port (8020)
#   GLOW      e.g. glow-hoarfrost-creep; empty is plain steel
#   VERSION   which version of the lab's page (that server's own)
#   RENDERER  webgpu (as most players have) or webgl2
#   ON        an SSH host with Chrome and Node (a Mac): draws there, on its own
#             card, over a tunnel to this lab, so this card stays free
# Every run has a temporary folder of its own, so agents can work at once.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
export PORT="${PORT:-8020}" GLOW="${GLOW-glow-hoarfrost-creep}" RENDERER="${RENDERER:-webgpu}"
NODE="${WINDOWS_NODE:-/mnt/c/Program Files/nodejs/node.exe}"
setup="$(curl -sf "http://127.0.0.1:$PORT/__infusion-lab/setup")" ||
  { echo "No infusion lab on port $PORT (scripts/infusion-lab.sh, scripts/infusion/checkout.sh)" >&2; exit 1; }
VERSION="${VERSION:-$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["name"])' "$setup")}"
there_port=$((20000 + ($$ + RANDOM) % 20000))
work="$(mktemp -d /mnt/c/Windows/Temp/pb-infusion-XXXXXX)"
trap 'cd /; rm -rf "$work"' EXIT
mkdir "$work/node_modules"
cp -r "$(readlink -f "$root/node_modules/playwright-core")" "$work/node_modules/"
cp "$here"/lab.mjs "$work/"

# drive SCRIPT.mjs SECONDS JSON : runs it in $work; `job` in lab.mjs is JSON
# with the settings above.
drive() {
  cp "$here/$1" "$work/"
  local port="$PORT"
  [[ -z "${ON:-}" ]] || port="$there_port"
  python3 -I - "$port" "$GLOW" "$VERSION" "$RENDERER" "$3" "$root/web/dev/infusion-looks.ts" > "$work/job.json" <<'PY'
import json, re, sys
port, glow, version, renderer, more, looks = sys.argv[1:]
# The game's camera, a little from the side.
metres, pitch = re.search(r"GAME_VIEW = \{ distance: ([\d.]+), pitch: ([\d.]+) \}", open(looks).read()).groups()
print(json.dumps({"port": int(port), "glow": glow, "version": version, "renderer": renderer,
                  "gameView": f"0.35,{pitch},{metres}", **json.loads(more)}))
PY
  if [[ -n "${ON:-}" ]]; then drive_there "$2" "$1"; return; fi
  (cd "$work" && timeout "$2" "$NODE" "$1")
}

# The same on $ON: its Chrome sees the lab by a tunnel, on a port of this
# run's own, so several can run at once.
drive_there() {
  local there="pitborn/target/lab-shots/${work##*/}" code=0
  tar -C "$work" -cf - . | ssh "$ON" "mkdir -p '$there' && tar -C '$there' -xf -"
  timeout "$1" ssh -o ControlPath=none -o ExitOnForwardFailure=yes -R "127.0.0.1:$there_port:127.0.0.1:$PORT" "$ON" \
    "{ [ ! -f ~/pitborn/.git/mac-env.sh ] || . ~/pitborn/.git/mac-env.sh; } && cd ~/'$there' &&
     CHROME='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' node '$2'" || code=$?
  ssh "$ON" "cd '$there' && rm -rf node_modules && tar -cf - . && cd .. && rm -rf '${there##*/}'" | tar -C "$work" -xf -
  return "$code"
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
  if [[ -n "${ON:-}" ]]; then flock "${XDG_RUNTIME_DIR:-/tmp}/pitborn-lab-$ON.lock" "$@"
  elif command -v pitborn-lock >/dev/null; then pitborn-lock --gpu -- "$@"
  elif [[ -x "$HOME/.local/bin/pitborn-lock" ]]; then "$HOME/.local/bin/pitborn-lock" --gpu -- "$@"
  else "$root/scripts/with-lock.sh" -- "$@"; fi
}
