#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Dispatch and a new branch without a prior commit always get full coverage.
if [[ "$EVENT_NAME" == workflow_dispatch || -z "$BASE_SHA" || "$BASE_SHA" =~ ^0+$ ]]; then
  echo 'build=true'
  exit 0
fi

base="$BASE_SHA"
if [[ "$EVENT_NAME" == pull_request ]]; then
  base="$(git merge-base "$BASE_SHA" "$HEAD_SHA")"
fi

# Git's glob pathspecs include root Cargo files and all nested crates. Diff
# failures must fail the job rather than masquerade as an unrelated change.
changed() {
  local status=0
  git diff --quiet --no-renames "$base" "$HEAD_SHA" -- "$@" || status=$?
  if [[ "$status" -gt 1 ]]; then
    exit "$status"
  fi
  [[ "$status" == 1 ]]
}

# Offline tools (Blender, painting, renders): neither the native tests
# nor the web build reads these. Their own tests run on every change,
# in the job `tools`. scripts/test-client-build-needed.py checks this list
# against the crates and the build scripts; a new folder builds until listed.
offline=(arenas blender bodyfit finished_kit game_graph gear hub infusion \
  optix-wsl.sh proclab scenery undead vfx weapons)

if changed \
  ':(glob)crates/**' \
  ':(glob)**/Cargo.toml' \
  ':(glob)**/Cargo.lock' \
  ':(glob)rust-toolchain*' \
  ':(glob).cargo/**' \
  ':(glob)assets/**' \
  ':(glob).github/workflows/**' \
  ':(glob)docs/palette.json' \
  ':(glob)tests/domain/fixtures/**' \
  ':(glob)scripts/vfx/make_effect_textures.py' ||
  changed ':(glob)scripts/**' "${offline[@]/#/:(exclude)scripts/}"; then
  echo 'build=true'
else
  echo 'build=false'
fi
