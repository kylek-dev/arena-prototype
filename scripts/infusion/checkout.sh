#!/usr/bin/env bash
# A checkout of its own for one infusion, with its own lab, from this one's
# branch and engine build. No Rust is built: looks, shaders and textures load live.
#   scripts/infusion/checkout.sh NAME PORT      ~/pitborn-inf-NAME, branch inf/NAME
#   scripts/infusion/checkout.sh NAME --stop    only its lab
#   scripts/infusion/checkout.sh NAME --remove  its lab and the checkout; Git refuses
#                                               while something is uncommitted. The
#                                               branch stays.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
name="${1:?NAME}" what="${2:?PORT, --stop or --remove}"
[[ "$name" =~ ^[a-z0-9-]+$ ]] || { echo "NAME: a-z, 0-9 and -" >&2; exit 2; }
dir="$HOME/pitborn-inf-$name"
notes="${XDG_CACHE_HOME:-$HOME/.cache}/pitborn/infusion"
mkdir -p "$notes"
stop() {
  local pid
  [[ -f "$notes/$name.pid" ]] || return 0
  pid="$(cat "$notes/$name.pid")"
  # Only if that number is still this lab: it leads its own group, in its folder.
  if [[ "$(readlink "/proc/$pid/cwd" 2>/dev/null)" == "$dir" ]]; then kill -- "-$pid" 2>/dev/null || true; fi
  rm -f "$notes/$name.pid"
}
case "$what" in
  --stop) stop; exit ;;
  --remove) [[ -d "$dir" ]] || { echo "No $dir" >&2; exit 1; }; stop; sleep 1; git -C "$root" worktree remove "$dir"; git -C "$root" worktree prune; exit ;;
esac
[[ "$what" =~ ^[0-9]+$ ]] || { echo "PORT is a number" >&2; exit 2; }
for file in arena_client_bg.wasm arena_client_webgpu_bg.wasm sizes.json; do
  [[ -f "$root/web/public/pkg/$file" ]] || { echo "No whole engine in $root: scripts/build-engine.sh" >&2; exit 1; }
done
if ss -ltn | grep -q ":$what "; then echo "Port $what is taken" >&2; exit 1; fi
if [[ ! -d "$dir" ]]; then
  if git -C "$root" show-ref --verify --quiet "refs/heads/inf/$name"; then
    git -C "$root" worktree add -q "$dir" "inf/$name"
  else
    git -C "$root" worktree add -q -b "inf/$name" "$dir" HEAD
  fi
  # Hard links: nothing writes into the packages, only into these caches.
  cp -al "$(readlink -f "$root/node_modules")" "$dir/node_modules"
  rm -rf "$dir"/node_modules/{.vite,.vite-temp,.vitest-cache}
  # Real copies: the builds copy over these files in place.
  cp -r --update=none "$root/web/public/." "$dir/web/public/"
fi
stop
cd "$dir"
INFUSION_LAB_NAME="$name" INFUSION_LAB_PORT="$what" setsid ./scripts/infusion-lab.sh > "$notes/$name.log" 2>&1 < /dev/null &
echo $! > "$notes/$name.pid"
for _ in $(seq 60); do
  curl -sf "http://127.0.0.1:$what/__infusion-lab/setup" >/dev/null && { echo "$dir (inf/$name): http://127.0.0.1:$what/dev/infusions.html"; exit; }
  sleep 0.5
done
echo "The lab did not start:" >&2; tail -5 "$notes/$name.log" >&2; exit 1
