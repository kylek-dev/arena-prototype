#!/usr/bin/env bash
# Rust compiler wrapper (RUSTC_WRAPPER) that lets worktrees share rustc's
# incremental caches. rustc throws its whole cache away when the working
# directory differs from last time, so a cache copied from another worktree
# would be worthless. This runs rustc for the workspace's own crates in a
# private view of the file system in which the workspace is always mounted at
# the same place, and gives it the output folders by their place in that view
# (rustc compiles all machine code again when the output folder has another
# name). CARGO_MANIFEST_DIR keeps its real path, so tests read the files of
# their own worktree.
# Where such a view is not possible (macOS, a kernel that forbids it), rustc
# simply runs as usual.
#
# Cargo calls: rustc-wrapper.sh RUSTC ARGS...
view="${XDG_CACHE_HOME:-$HOME/.cache}/pitborn/workspace"
if [[ "$OSTYPE" == linux* && "$*" == *" -C incremental="* && -f Cargo.lock && -d crates ]] &&
  mkdir -p "$view" 2>/dev/null; then
  real=("$@")
  set -- "${@//"$PWD/"/"$view/"}"
  # shellcheck disable=SC2016 # expanded inside the view
  unshare --user --map-current-user --mount --keep-caps mount --bind "$PWD" "$view" 2>/dev/null &&
    PITBORN_VIEW="$view" PITBORN_WORKSPACE="$PWD" exec unshare --user --map-current-user --mount --keep-caps -- bash -c '
      mount --bind "$PITBORN_WORKSPACE" "$PITBORN_VIEW" && cd "$PITBORN_VIEW" || exit 1
      unset PITBORN_WORKSPACE PITBORN_VIEW
      exec "$@"' rustc-wrapper "$@"
  set -- "${real[@]}"
fi
exec "$@"
