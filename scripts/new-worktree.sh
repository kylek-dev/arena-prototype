#!/usr/bin/env bash
# Makes a new worktree whose first build is quick: it starts with the compiled
# dependencies and rustc's incremental caches of a seed (a kept worktree of
# main), instead of compiling ~500 crates again.
#
# Usage: scripts/new-worktree.sh NAME [BRANCH] [BASE]
#          makes ~/pitborn-NAME on the new (or existing) BRANCH from BASE
#          (default: feat/NAME from origin/main) and warms it
#        scripts/new-worktree.sh --warm DIR     warms an existing worktree
#          whose target folder is missing or empty
#        scripts/new-worktree.sh --refresh [REF]
#          builds the seed at REF (default origin/main); heavy, run it after
#          merges. PITBORN_SEED_BUILDS chooses what (default: "quick dev")
#
# How sharing stays safe: compiled dependencies are hard links (one copy on
# disk for all worktrees), which is right because Cargo and rustc replace
# those files and never write into them. Files Cargo does write into (.d
# files, fingerprints, locks) are copied. The workspace's own crates are left
# out, so every worktree compiles its own source; only rustc's incremental
# caches come along, and rustc checks each entry against the source. They
# are only of use through scripts/rustc-wrapper.sh, which with-lock.sh sets.
set -euo pipefail
# Read as a whole before it runs, so editing this file never breaks a running one.
{
here="$(cd "$(dirname "$0")" && pwd)"
seed="${PITBORN_SEED:-${XDG_CACHE_HOME:-$HOME/.cache}/pitborn/seed}"
main="$(git -C "$here" worktree list --porcelain | sed -n '1s/^worktree //p')"

# What a checkout needs beside its source: the wrapper for cargo commands run
# without with-lock.sh too (else the two take turns throwing the caches away),
# and the main checkout's node_modules while both ask for the same packages.
settle() {
  local to="$1"
  if [[ ! -e "$to/.cargo/config.toml" ]]; then
    mkdir -p "$to/.cargo"
    printf '# Made by scripts/new-worktree.sh; not tracked.\n[build]\nrustc-wrapper = "scripts/rustc-wrapper.sh"\n' >"$to/.cargo/config.toml"
  fi
  if [[ ! -e "$to/node_modules" && -d "$main/node_modules" ]] && cmp -s "$main/package-lock.json" "$to/package-lock.json"; then
    ln -s "$main/node_modules" "$to/node_modules"
  fi
}

warm() {
  local to="$1" started
  started="$(date +%s%N)"
  [[ -d "$seed/target" ]] || { echo "new-worktree: no seed yet (scripts/new-worktree.sh --refresh); the first build is cold" >&2; return 0; }
  if [[ -n "$(ls -A "$to/target" 2>/dev/null)" ]]; then
    echo "new-worktree: $to/target is not empty; leaving it alone" >&2
    return 1
  fi
  # A refresh holds this while it builds; several copies may run at once.
  exec 9>"$seed.lock"
  flock -s 9
  mkdir -p "$to/target"
  python3 - "$seed/target" "$to/target" <<'PY'
import os, shutil, sys
src, dst = sys.argv[1:]
linked = copied = 0
def own(name):  # made from the workspace's own source
    return name.startswith(('arena-', 'arena_', 'libarena_'))
def walk(rel, kind):
    global linked, copied
    os.makedirs(os.path.join(dst, rel), exist_ok=True)
    for e in os.scandir(os.path.join(src, rel)):
        r = os.path.join(rel, e.name)
        if e.is_dir(follow_symlinks=False):
            if e.name in ('examples', 'doc', 'tmp') and kind == 'top': continue
            if e.name in ('.fingerprint', 'build', 'deps', 'incremental'):
                walk(r, e.name)
            elif kind in ('.fingerprint', 'build') and own(e.name): continue
            else: walk(r, kind)
            continue
        ext = os.path.splitext(e.name)[1]
        if kind == 'deps':
            # No extension: a test program of the workspace.
            if own(e.name) or not ext: continue
            link = ext in ('.rlib', '.rmeta', '.so')
        elif kind == 'incremental':
            link = ext != '.lock'
        elif kind == 'build':
            link = e.name.startswith(('build-script-', 'build_script_')) and ext != '.d'
        elif kind == 'top':
            if e.name not in ('.rustc_info.json', 'CACHEDIR.TAG', '.cargo-lock'): continue
            link = False
        else:
            link = False
        a, b = os.path.join(src, r), os.path.join(dst, r)
        if link: os.link(a, b, follow_symlinks=False); linked += 1
        else: shutil.copy2(a, b, follow_symlinks=False); copied += e.stat(follow_symlinks=False).st_size
walk('', 'top')
print(f'new-worktree: warm: {linked} files linked, {copied / 1e6:.0f} MB copied', end='')
PY
  echo " in $((($(date +%s%N) - started) / 1000000)) ms"
  flock -u 9
}

refresh() {
  local ref
  ref="$(git -C "$here" rev-parse --verify "${1:-origin/main}^{commit}")"
  if [[ ! -e "$seed/.git" ]]; then
    git -C "$main" worktree add -q --detach "$seed" "$ref"
  fi
  # Exclusive: nobody copies a half-built seed.
  exec 9>"$seed.lock"
  flock 9
  git -C "$seed" checkout -q --detach "$ref"
  cd "$seed"
  # The seed's own crates must be built in the same view as everyone's.
  export RUSTC_WRAPPER="$here/rustc-wrapper.sh"
  local what
  for what in ${PITBORN_SEED_BUILDS:-quick dev}; do
    case "$what" in
      quick) # the browser build of scripts/build-engine.sh, WebGPU
        CARGO_TARGET_DIR=target/webgpu cargo build --locked -p arena-client --target wasm32-unknown-unknown \
          --profile quick --no-default-features --features webgpu --features live-data ;;
      webgl2)
        cargo build --locked -p arena-client --target wasm32-unknown-unknown --profile quick --features live-data ;;
      dev) # the same commands as scripts/check.sh: other flags or another
        # choice of crates would leave caches nobody can use
        cargo clippy --workspace --all-targets --locked -- -D warnings
        cargo test --no-run -p arena-sim -p arena-protocol -p arena-world -p arena-bot -p arena-headless \
          -p arena-textures -p arena-map -p arena-palette --locked
        cargo test --no-run -p arena-client --lib --locked
        cargo check -p arena-client --locked ;;
      *) echo "new-worktree: unknown seed build: $what" >&2; return 2 ;;
    esac
  done
}

case "${1:-}" in
  --warm) dir="$(cd "$2" && pwd)"; settle "$dir"; warm "$dir" ;;
  --refresh)
    if [[ "${PITBORN_HEAVY_LOCK_HELD:-}" != 1 ]]; then exec "$here/with-lock.sh" -- "$here/new-worktree.sh" "$@"; fi
    refresh "${2:-}" ;;
  ""|-*) sed -n '2,/^set -e/{/^set -e/d;s/^# \{0,1\}//;p;}' "$0"; exit 2 ;;
  *)
    name="$1"; branch="${2:-feat/$1}"; dir="$HOME/pitborn-$name"
    if git -C "$main" show-ref -q --verify "refs/heads/$branch"; then
      git -C "$main" worktree add "$dir" "$branch"
    else
      git -C "$main" worktree add --no-track -b "$branch" "$dir" "$(git -C "$here" rev-parse --verify "${3:-origin/main}^{commit}")"
    fi
    settle "$dir"
    warm "$dir" ;;
esac
exit
}
