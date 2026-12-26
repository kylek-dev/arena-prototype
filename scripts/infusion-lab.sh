#!/usr/bin/env bash
# The infusion lab (ADR 0206): a weapon and its infusion alone, close up.
#   scripts/infusion-lab.sh                     this checkout
#   scripts/infusion-lab.sh "Round 9=DIR" ...   beside other checkouts of it
# Then open http://127.0.0.1:8020/dev/infusions.html. Saved looks
# (assets/data/visuals.toml), shaders (weapon_glow.wesl, fx.wesl) and
# assets/textures/infusions/ show without a build; Rust changes need
# scripts/build-engine.sh in that checkout. Development only.
# INFUSION_LAB_PORT (8020), INFUSION_LAB_NAME ("Today").
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
port="${INFUSION_LAB_PORT:-8020}"
names=() dirs=() list=""
for each in "$@"; do
  name="${each%%=*}" dir="${each#*=}"
  if [[ "$name" == "$each" || ! -f "$dir/web/dev/infusion-view.html" ]]; then
    echo "\"$each\" is not NAME=DIRECTORY of a checkout with the infusion lab" >&2
    exit 1
  fi
  names+=("$name") dirs+=("$dir")
  list+="$name=http://127.0.0.1:$((port + ${#names[@]}));"
done
for dir in "$root" "${dirs[@]}"; do
  if [[ ! -f "$dir/web/public/pkg/arena_client_bg.wasm" ]]; then
    echo "No engine in $dir: run scripts/build-engine.sh there first" >&2
    exit 1
  fi
done
export INFUSION_LAB=1
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
for k in "${!dirs[@]}"; do
  (cd "${dirs[$k]}" && INFUSION_LAB_NAME="${names[$k]}" exec node_modules/.bin/vite --port $((port + k + 1)) --strictPort --logLevel warn) &
done
echo "Infusion lab: http://127.0.0.1:$port/dev/infusions.html"
cd "$root"
INFUSION_LAB_NAME="${INFUSION_LAB_NAME:-Today}" INFUSION_LAB_VERSIONS="$list" \
  node_modules/.bin/vite --port "$port" --strictPort --logLevel warn
