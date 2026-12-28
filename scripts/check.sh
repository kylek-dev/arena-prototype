#!/usr/bin/env bash
# The full check: format, Clippy, every Rust, Python, Node and web test, and
# the generated files. Steps run side by side (scripts/checks/main.py lists
# them); each writes target/check/<step>.log, and any that fails is printed
# whole and fails this script. `--wasm` adds the browser client's Clippy.
#
# Account tests need PostgreSQL (ADR 0055): ARENA_TEST_DATABASE_URL, or a
# throwaway container started here and removed on exit.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/checks/main.py" "$@"
