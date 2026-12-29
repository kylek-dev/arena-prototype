#!/usr/bin/env bash
# The game with Rust code taken while it runs (ADR 0216), for development.
#
#   scripts/live-code.sh             builds the engine for it and serves the
#                                    page at http://127.0.0.1:8000; Ctrl+C ends both
#   scripts/live-code.sh --no-page   the engine alone, for a dev server that
#                                    already runs in this checkout
#   scripts/live-code.sh --webgl2    the WebGL2 engine instead of WebGPU
#   scripts/live-code.sh --lock      writes crates/arena-live-code/extra.lock
#                                    after a change of dependencies
#
# The page needs its art: run scripts/build-quick.sh once in a new checkout.
# LIVE_CODE_NAMES=1 keeps function names, for a readable stack trace.
# LIVE_CODE_LOG=1 prints all the patch builder says. LIVE_CODE_PORT (8000).
set -euo pipefail
cd "$(dirname "$0")/.."
page=1 lock=()
export LIVE_CODE_ENGINE=webgpu
for arg in "$@"; do
  case "$arg" in
    --no-page) page=0 ;;
    --webgl2) LIVE_CODE_ENGINE=webgl2 ;;
    --lock) lock=(--lock) page=0 ;;
    *) sed -n '2,16p' "$0" >&2; exit 2 ;;
  esac
done

# dx 0.7.12, Dioxus' command line tool: MIT or Apache-2.0, the release of
# https://github.com/DioxusLabs/dioxus with its published checksum. For this
# user only, and outside every PATH.
version=0.7.12
tools="${XDG_DATA_HOME:-$HOME/.local/share}/pitborn/live-code/dx-$version"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) build=x86_64-unknown-linux-gnu sum=3b69ca89fee16282f3486a87e5f0fa6e2eb3e44f4fc72f0ac38dae5b86a20dcb ;;
  Darwin-arm64) build=aarch64-apple-darwin sum=02c02abcd10349756dac85b6413c51b19dd9835392a1a367a7ad49f4f38ba55f ;;
  *) echo "No dx is pinned for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
if [[ ! -x "$tools/dx" ]]; then
  echo "Fetching dx $version into $tools"
  mkdir -p "$tools"
  new="$(mktemp -d "$tools/.new.XXXXXX")"
  trap 'rm -rf "$new"' EXIT
  curl -fsSL --limit-rate 20M -o "$new/dx.tar.gz" \
    "https://github.com/DioxusLabs/dioxus/releases/download/v$version/dx-$build.tar.gz"
  if command -v sha256sum >/dev/null; then have="$(sha256sum "$new/dx.tar.gz")"; else have="$(shasum -a 256 "$new/dx.tar.gz")"; fi
  [[ "${have%% *}" == "$sum" ]] || { echo "dx $version does not have the expected checksum" >&2; exit 1; }
  tar -xzf "$new/dx.tar.gz" -C "$new" dx
  mv "$new/dx" "$tools/dx"
fi
# dx insists on esbuild, which it only uses to make a release's scripts small.
if [[ ! -x "$tools/esbuild" ]]; then
  printf '#!/bin/sh\necho "live-code.sh: esbuild is not installed" >&2\nexit 1\n' >"$tools/esbuild"
  chmod +x "$tools/esbuild"
fi
if [[ "$(wasm-bindgen --version)" != 'wasm-bindgen 0.2.122' ]]; then
  echo 'Install the pinned CLI: cargo install wasm-bindgen-cli --version 0.2.122 --locked' >&2
  exit 1
fi

export LIVE_CODE_DX="$tools/dx"
mkdir -p target/live-code
exec 9>target/live-code/lock
if [[ "$OSTYPE" == linux* ]] && ! flock -n 9; then
  echo "Live code already runs in this checkout" >&2
  exit 1
fi
if [[ "$page" == 0 ]]; then
  exec node scripts/live-code/daemon.mjs ${lock[@]+"${lock[@]}"}
fi
node scripts/live-code/daemon.mjs &
daemon=$!
trap 'kill "$daemon" 2>/dev/null || true; rm -rf "${new:-}"' EXIT
node_modules/.bin/vite --port "${LIVE_CODE_PORT:-8000}" --strictPort 9>&-
