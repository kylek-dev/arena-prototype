#!/usr/bin/env bash
# The whole page for trying a change on this machine, in seconds: dist/ with a
# quick engine (only what changed is compiled again, nothing is optimized
# across crates). Never shipped: scripts/build-web.sh makes the real one.
#
#   scripts/build-quick.sh          WebGPU engine, assets, page
#   scripts/build-quick.sh --both   the WebGL2 engine as well
#   scripts/build-quick.sh --ui     the page alone, with the engine there is
set -euo pipefail
cd "$(dirname "$0")/.."
export ARENA_WEB_PROFILE=quick ARENA_RENDERERS=webgpu
engine=1
for arg in "$@"; do
  case "$arg" in
    --both) ARENA_RENDERERS="webgl2 webgpu" ;;
    --ui) engine=0 ;;
    *) sed -n '2,8p' "$0" >&2; exit 2 ;;
  esac
done
start=$SECONDS
if [[ "$engine" == 1 ]]; then
  ./scripts/build-engine.sh
  echo "Engine: $((SECONDS - start)) s"
fi
ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh | tail -2
# Types are checked by `npm run typecheck`, not on every try.
npx vite build --logLevel error
# Hard links, not copies: the art is the same file in both folders.
cp -al web/public/. dist/
python3 scripts/check-static-assets.py
echo "Quick page ready in $((SECONDS - start)) s: npm run serve"
