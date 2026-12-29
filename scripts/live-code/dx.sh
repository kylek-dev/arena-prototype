#!/usr/bin/env bash
# Runs dx (ADR 0216). Under WSL it looks at every file each second or two
# instead of being told of changes, because it reads "microsoft" in the
# kernel's name. The files here are Linux's own and need no such thing, so it
# gets a view in which the kernel has another name.
set -euo pipefail
if grep -qi microsoft /proc/version 2>/dev/null; then
  name="$(mktemp)"
  echo "Linux" >"$name"
  # shellcheck disable=SC2016 # expanded inside the view
  if unshare --user --map-current-user --mount --keep-caps mount --bind "$name" /proc/version 2>/dev/null; then
    LIVE_CODE_KERNEL="$name" exec unshare --user --map-current-user --mount --keep-caps bash -c '
      mount --bind "$LIVE_CODE_KERNEL" /proc/version && mount --bind "$LIVE_CODE_KERNEL" /proc/sys/kernel/osrelease
      exec "$@"' dx "$@"
  fi
  set -- "$@" --wsl-file-poll-interval 1
fi
exec "$@"
