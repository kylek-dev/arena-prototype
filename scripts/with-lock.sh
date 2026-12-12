#!/usr/bin/env bash
# Runs a heavy command (builds, the check script, the web build, the smoke
# server, headless Blender or other renders) under one machine-wide lock, so
# agents working at the same time queue instead of fighting over Cargo's
# target folder, Docker, ports and memory. Nested calls pass straight
# through, so a locked script may call another locked command.
#
# Usage: scripts/with-lock.sh [--mem SIZE] [--timeout SECS] -- COMMAND [ARGS...]
#   --mem SIZE      memory cap for the command, e.g. 8G (systemd user scope;
#                   skipped with a warning where systemd-run is unavailable)
#   --timeout SECS  kill the command after this long
# Examples:
#   scripts/with-lock.sh -- ./scripts/check.sh
#   scripts/with-lock.sh --mem 8G --timeout 900 -- blender -b scene.blend -P build.py
set -euo pipefail

mem=""
timeout_s=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --mem) mem="$2"; shift 2 ;;
    --timeout) timeout_s="$2"; shift 2 ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    --) shift; break ;;
    *) break ;;
  esac
done
if [[ $# -eq 0 ]]; then
  echo "usage: scripts/with-lock.sh [--mem SIZE] [--timeout SECS] -- COMMAND [ARGS...]" >&2
  exit 2
fi

cmd=("$@")
if [[ -n "$timeout_s" ]]; then
  cmd=(timeout "$timeout_s" "${cmd[@]}")
fi
if [[ -n "$mem" ]]; then
  if command -v systemd-run >/dev/null && systemd-run --user --scope --quiet true 2>/dev/null; then
    cmd=(systemd-run --user --scope --quiet -p "MemoryMax=$mem" -p MemorySwapMax=0 "${cmd[@]}")
  else
    echo "with-lock: systemd-run unavailable; running without a memory cap" >&2
  fi
fi

# Already inside a locked command: do not wait on our own lock.
if [[ "${PITBORN_HEAVY_LOCK_HELD:-}" == 1 ]]; then
  exec "${cmd[@]}"
fi

dir="${XDG_CACHE_HOME:-$HOME/.cache}/pitborn"
mkdir -p "$dir"
lock="$dir/heavy.lock"
holder="$dir/heavy.holder"

exec 9>"$lock"
if ! flock -n 9; then
  echo "with-lock: waiting for: $(cat "$holder" 2>/dev/null || echo 'another command')" >&2
  flock 9
fi
printf '%s (pid %s, since %s)\n' "$*" "$$" "$(date '+%H:%M:%S')" >"$holder"
export PITBORN_HEAVY_LOCK_HELD=1
status=0
"${cmd[@]}" || status=$?
: >"$holder"
exit "$status"
