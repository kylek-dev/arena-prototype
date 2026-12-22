#!/usr/bin/env bash
# One in-game still from arena-proclab, capped so a runaway render dies alone
# instead of exhausting WSL's memory (a single still once grew to ~30 GB):
#   scripts/hub/proclab-still.sh EX,EY,EZ,TX,TY,TZ OUT.png [MAX_MEMORY]
# Build first: cargo build --release -p arena-proclab. Run one at a time,
# never beside a Blender full build.
set -euo pipefail
cd "$(dirname "$0")/../.."
eye=$1 out=$2 cap=${3:-8G}
systemd-run --user --scope --quiet -p MemoryMax="$cap" -p MemorySwapMax=0 \
  timeout 300 ./target/release/arena-proclab --client hub --eye "$eye" --size 1280x720 --out "$out" 2>&1 \
  | grep -E "saved|could not save|ERROR|panicked" || { echo "proclab-still: no still saved (memory cap $cap or timeout)" >&2; exit 1; }
