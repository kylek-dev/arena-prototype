#!/usr/bin/env bash
# For while you work: only the checks that your changes can affect, compared
# with `--base` (origin/main), uncommitted work included. It says what it
# skips and why; when it cannot tell, it runs more. `--list` only says it.
# Never a replacement for scripts/check.sh before a merge.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/checks/main.py" --changed "$@"
