#!/usr/bin/env bash
# Whether a pull request's run of WORKFLOW_FILE already passed on exactly the
# files of HEAD_SHA, so main need not repeat it after the merge (ADR 0211).
# Prints proved=true or proved=false; anything unclear is false, a full run.
set -euo pipefail
cd "$(dirname "$0")/.."

no() {
  echo "ci-tree-proved: $1" >&2
  echo 'proved=false'
  exit 0
}

[[ "$EVENT_NAME" == push ]] || no 'only a push to main can be proved'
[[ -n "$BASE_SHA" && ! "$BASE_SHA" =~ ^0+$ ]] || no 'no previous commit'

# Only main's runs save caches the pull requests can read, and these files
# are in their keys: main has to build once after each change to them.
git diff --quiet --no-renames "$BASE_SHA" "$HEAD_SHA" -- \
  ':(glob)**/Cargo.toml' \
  ':(glob)**/Cargo.lock' \
  ':(glob)**/rust-toolchain*' \
  ':(glob)**/.cargo/**' \
  ':(glob).github/**' || no 'the caches or the workflows changed'

tree="$(git rev-parse --verify "$HEAD_SHA^{tree}")" || no 'no such commit'
# The job `record` leaves this artifact after its workflow passed. One made
# from a fork does not count.
runs="$(gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?per_page=100&name=proved-$WORKFLOW_FILE-$tree" --jq \
  '.artifacts[] | select(.expired | not) | .workflow_run | select(.head_repository_id == .repository_id) | .id')" ||
  no 'GitHub did not answer'
for run in $runs; do
  from="$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$run" --jq '.event + " " + .path')" || continue
  if [[ "$from" == "pull_request .github/workflows/$WORKFLOW_FILE" ]]; then
    echo "ci-tree-proved: tree $tree passed in run $run" >&2
    echo 'proved=true'
    exit 0
  fi
done
no "no pull request passed on tree $tree"
