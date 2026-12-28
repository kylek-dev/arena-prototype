#!/usr/bin/env bash
# Sends heavy work to the least busy helper computer, so agents do not queue
# for this one.
#
# Usage: scripts/farm.sh KIND WORKTREE [OPTIONS] [-- ARGS...]
#   check   scripts/check.sh and both WASM Clippy runs (every step runs, the
#           end reports them all)
#   clippy  the workspace's Clippy and both WASM ones
#   test    cargo test --locked ARGS (default: the crates check.sh tests)
#   build   scripts/build-engine.sh with ARENA_WEB_PROFILE (default quick);
#           web/public/pkg comes back into the job's folder here
#   run     ARGS as a command
# Options:
#   --head       the last commit only; otherwise the files as they are now,
#                changed and new ones too (ignored files never)
#   --host NAME  that helper and no other
#   --detach     do not wait; prints the job's id
# Later: scripts/farm.sh status | wait ID | log ID | cancel ID
#        scripts/farm.sh setup       installs the pinned wasm-bindgen on helpers
#
# Exit status: the job's own; 75 when no helper could take it (run it here
# through scripts/with-lock.sh instead).
#
# Helpers are the `Host pitborn-*` entries of ~/.ssh/config, or the lines of
# ~/.config/pitborn/farm.hosts ("NAME KIND,KIND..."; kinds optional), which
# is not in the repository. Each needs Git, Perl, Node, rustup, SSH access and
# a file that sets its tools up: ~/pitborn-env.sh or ~/pitborn/.git/mac-env.sh.
# A helper runs one job at a time, in turn (it shares ~/check.lock with
# server-check.sh), in its own ~/farm-work: a checkout that stays warm from job
# to job. A job goes on when the connection drops; when its helper is gone for
# 5 minutes, it is sent to another one.
set -euo pipefail
# Read as a whole before it runs, so editing this file never breaks a running one.
{

state="${XDG_CACHE_HOME:-$HOME/.cache}/pitborn/farm"
hosts_file="${PITBORN_FARM_HOSTS:-$HOME/.config/pitborn/farm.hosts}"
gone_after="${PITBORN_FARM_GONE_AFTER:-300}"
bindgen=0.2.122
mkdir -p "$state"
ssh_to() { local h="$1"; shift; ssh -o BatchMode=yes -o ConnectTimeout=5 "$h" "$@"; }
die() { echo "farm: $*" >&2; exit 2; }

helpers() {
  if [[ -f "$hosts_file" ]]; then
    grep -v '^[[:space:]]*\(#\|$\)' "$hosts_file"
  else
    awk 'tolower($1) == "host" {for (i = 2; i <= NF; i++) if ($i ~ /^pitborn-[a-z0-9-]+$/) print $i}' "$HOME/.ssh/config" 2>/dev/null
  fi
}

# Runs on the helper: prints "SCORE KINDS NOTE". The score is the expected
# wait and work, in jobs per processor thread: lower is better.
probe='
for f in ~/pitborn-env.sh ~/pitborn/.git/mac-env.sh; do [ -f $f ] && env=$f && break; done
[ -n "$env" ] || { echo "- - no tools file"; exit; }
( . $env ) >/dev/null 2>&1 || { echo "- - its tools file refuses (disk space?)"; exit; }
. $env >/dev/null 2>&1; export PATH=$HOME/farm-work/tools:$PATH
command -v cargo >/dev/null || { echo "- - no cargo"; exit; }
kinds=clippy,test,run
docker info >/dev/null 2>&1 && kinds=$kinds,check
[ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen BINDGEN" ] && kinds=$kinds,build
n=$(nproc 2>/dev/null || sysctl -n hw.ncpu)
free=$(df -Pk ~ | awk "NR==2{print int(\$4/1048576)}")
[ "$free" -ge 40 ] || { echo "- - only $free GB free"; exit; }
jobs=0
for d in ~/farm-work/jobs/*/; do
  [ -f $d/pid ] && [ ! -f $d/status ] && kill -0 $(cat $d/pid) 2>/dev/null && jobs=$((jobs+1))
done
if [ $jobs = 0 ] && ! perl -e "open(F,q(>>),\$ARGV[0]); exit(flock(F,6)?0:1)" ~/check.lock; then jobs=1; fi
load=$(uptime | sed "s/.*averages*: *//; s/[, ].*//")
awk -v j=$jobs -v l=$load -v n=$n -v k=$kinds -v f=$free "BEGIN{printf \"%.4f %s %d job(s), load %s of %d threads, %d GB free\n\", (j+1+l/n)/n, k, j, l, n, f}"
'
probe="${probe//BINDGEN/$bindgen}"

# One line per helper, best first: SCORE NAME KINDS NOTE
survey() {
  local dir h kinds
  dir="$(mktemp -d)"
  while read -r h kinds; do
    {
      line="$(ssh_to "$h" 'bash -s' <<<"$probe" 2>/dev/null)" || line="- - does not answer"
      read -r score can note <<<"$line"
      echo "$score $h ${kinds:-$can} $note" >"$dir/$h"
    } &
  done < <(helpers)
  wait
  cat "$dir"/* 2>/dev/null | sort -n || true
  rm -rf "$dir"
}

# The commit to build: the last one, or one more with the files as they are
# now, made through a private index so the branch and the index stay untouched.
snapshot() {
  local tree="$1" only_head="$2" index id
  if [[ "$only_head" == 1 || -z "$(git -C "$tree" status --porcelain)" ]]; then
    git -C "$tree" rev-parse HEAD
    return
  fi
  index="$(mktemp -u "${TMPDIR:-/tmp}/farm-index.XXXXXX")"
  cp "$(git -C "$tree" rev-parse --path-format=absolute --git-path index)" "$index"
  GIT_INDEX_FILE="$index" git -C "$tree" add -A
  id="$(GIT_INDEX_FILE="$index" git -C "$tree" write-tree)"
  rm -f "$index"
  git -C "$tree" -c user.name=farm -c user.email=farm@localhost commit-tree "$id" -p HEAD -m "farm: files as they are"
}

# The job's script, run on the helper in the checkout.
job_script() {
  local kind="$1"; shift
  cat <<'JOB'
note() { echo "FARM-NOTE: $*"; }
step() { local n="$1"; shift; echo "== $n"; "$@"; local s=$?; echo "FARM-STEP: $n: exit $s"; [ $s = 0 ] || [ $result != 0 ] || result=$s; }
wasm_clippy() {
  step "clippy webgl2" cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked -- -D warnings
  step "clippy webgpu" env CARGO_TARGET_DIR=target/webgpu cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked --no-default-features --features webgpu -- -D warnings
}
node_modules() {
  local want; want="$(git hash-object package-lock.json)"
  [ "$(cat node_modules/.farm 2>/dev/null)" = "$want" ] && return
  npm ci --no-audit --no-fund && echo "$want" > node_modules/.farm
}
result=0
JOB
  case "$kind" in
    check)
      cat <<'JOB'
step "npm ci" node_modules
command -v uv >/dev/null || note "no uv here: the Pillow and NumPy test files of check.sh (icons, spell sounds, hub_flush, cathedral_models) did not run"
# Every step of check.sh runs even after one failed; web tests get more time,
# since the helpers are slower.
{ sed -e 's/^npm test$/npm run test:input\nnpx vitest run --testTimeout=20000/' \
      -e 's/^set -euo pipefail$/set -Euo pipefail; r=0; trap "r=1" ERR/' \
      -e 's/^cargo test /cargo test --no-fail-fast /' scripts/check.sh; echo; echo 'exit $r'; } > scripts/check-farm.tmp.sh
step "check.sh" bash scripts/check-farm.tmp.sh
rm -f scripts/check-farm.tmp.sh
wasm_clippy
JOB
      ;;
    clippy)
      echo 'step "clippy workspace" cargo clippy --workspace --all-targets --locked -- -D warnings; wasm_clippy' ;;
    test)
      cat <<'JOB'
if [ -z "${ARENA_TEST_DATABASE_URL:-}" ] && docker info >/dev/null 2>&1; then
  pg="farm-postgres-$$"
  docker run -d --rm --name "$pg" -e POSTGRES_PASSWORD=farm -p 127.0.0.1::5432 postgres:19.0-alpine >/dev/null
  trap 'docker stop "$pg" >/dev/null 2>&1' EXIT
  for _ in $(seq 60); do docker exec "$pg" pg_isready -U postgres -h 127.0.0.1 -q && break; sleep 1; done
  export ARENA_TEST_DATABASE_URL="postgres://postgres:farm@127.0.0.1:$(docker port "$pg" 5432/tcp | head -1 | sed 's/.*://')/postgres"
elif [ -z "${ARENA_TEST_DATABASE_URL:-}" ]; then
  note "no PostgreSQL here: the account tests skipped themselves, which is not a pass"
fi
JOB
      if [[ $# -gt 0 ]]; then
        printf 'step "cargo test" cargo test --locked'; printf ' %q' "$@"; echo
      else
        cat <<'JOB'
step "cargo test" cargo test --no-fail-fast -p arena-sim -p arena-protocol -p arena-world -p arena-bot -p arena-headless -p arena-textures -p arena-map -p arena-palette --locked
step "cargo test client" cargo test --no-fail-fast -p arena-client --lib --locked
JOB
      fi ;;
    build) printf 'export ARENA_WEB_PROFILE=%q\nstep "build-engine" bash scripts/build-engine.sh\n' "${ARENA_WEB_PROFILE:-quick}" ;;
    run) printf 'step "run"'; printf ' %q' "$@"; echo ;;
  esac
  echo 'exit $result'
}

# Puts a job on a helper and starts it, detached from the connection.
submit() {
  local id="$1" host="$2" commit="$3" repo="$4"
  ssh_to "$host" 'mkdir -p ~/farm-work/jobs && cd ~/farm-work && { [ -d repo.git ] || { git init -q --bare repo.git && if [ -d ~/pitborn/.git/objects ]; then echo ~/pitborn/.git/objects > repo.git/objects/info/alternates; fi; }; }' </dev/null || return 1
  git -C "$repo" push -q -f "$host:farm-work/repo.git" "$commit:refs/farm/$id" 2>"$state/$id/push.log" || return 1
  { printf 'id=%q commit=%q\n' "$id" "$commit"
    cat <<'START'
set -e
job=~/farm-work/jobs/$id; mkdir -p $job; cat > $job/job.sh <<'FARM-JOB-END'
START
    cat "$state/$id/job.sh"
    cat <<'START'
FARM-JOB-END
cat > $job/start.sh <<OUTER
commit=$commit; job=$job
OUTER
cat >> $job/start.sh <<'INNER'
finish() { echo "$1" > $job/status.tmp; mv $job/status.tmp $job/status; exit "$1"; }
for f in ~/pitborn-env.sh ~/pitborn/.git/mac-env.sh; do [ -f $f ] && { ( . $f ) || finish 75; . $f; break; }; done
export PATH=$HOME/farm-work/tools:$PATH PYTHONDONTWRITEBYTECODE=1 CARGO_TERM_COLOR=never
unset CARGO_TARGET_DIR
cd ~/farm-work
[ -d tree/.git ] || [ -f tree/.git ] || git --git-dir=repo.git worktree add -q --detach --no-checkout tree $commit || finish 75
cd tree && git checkout -q -f --detach $commit && git clean -qfd || finish 75
echo "FARM-START: $(git log -1 --format='%h %s') on $(hostname) at $(date '+%T')"
date +%s > $job/started
bash $job/job.sh; s=$?
echo "FARM-END: exit $s after $(( $(date +%s) - $(cat $job/started) )) s"
# Old logs and commits of finished jobs do not pile up.
ls -dt ~/farm-work/jobs/*/ | tail -n +40 | while read -r d; do [ -f "$d/status" ] && rm -rf "$d" && git --git-dir=$HOME/farm-work/repo.git update-ref -d refs/farm/$(basename "$d"); done
finish $s
INNER
# In a session of its own, one job at a time: the lock is this helper's
# ~/check.lock, passed on to everything the job starts.
perl -MPOSIX -e '
  my ($job, $lock) = @ARGV; exit if fork; POSIX::setsid();
  open(P, ">$job/pid"); print P $$; close P;
  open(STDIN, "</dev/null"); open(STDOUT, ">>$job/log"); open(STDERR, ">&STDOUT");
  $^F = 255; open(L, ">>$lock"); flock(L, 2); exec("bash", "$job/start.sh");' $job ~/check.lock
START
  } | ssh_to "$host" 'bash -s' || return 1
  echo "$host" >"$state/$id/host"
}

# Picks helpers from best to worst until one takes the job.
place() {
  local id="$1" avoid="${2:-}" score host kinds note kind commit repo want
  # shellcheck disable=SC1090 # written by this script
  . "$state/$id/meta"
  while read -r score host kinds note; do
    [[ "$score" != - ]] || { echo "farm: $host: $note" >&2; continue; }
    [[ ",$kinds," == *",$kind,"* && "$host" != "$avoid" ]] || continue
    [[ -z "$want" || "$host" == "$want" ]] || continue
    if submit "$id" "$host" "$commit" "$repo"; then
      echo "farm: $id on $host ($note)" >&2
      return 0
    fi
    echo "farm: $host did not take the job" >&2
  done < <(survey)
  echo "farm: no helper can take a '$kind' job now; run it here through scripts/with-lock.sh" >&2
  return 75
}

wait_for() {
  local id="$1" dir="$state/$1" host kind seen status since
  [[ -f "$dir/meta" ]] || die "no such job: $id"
  # shellcheck disable=SC1090
  . "$dir/meta"
  since="$(date +%s)"
  local moved=0
  while :; do
    host="$(cat "$dir/host")"
    # Long polling over one connection: returns when done, or after 50 s.
    seen="$(ssh_to "$host" "j=~/farm-work/jobs/$id; for i in 1 2 3 4 5 6 7 8 9 10; do [ -f \$j/status ] && { echo done \$(cat \$j/status); exit; }; kill -0 \$(cat \$j/pid 2>/dev/null) 2>/dev/null || { sleep 1; [ -f \$j/status ] && continue; echo lost; exit; }; sleep 5; done; echo running" </dev/null 2>/dev/null)" || seen="away"
    case "$seen" in
      done*) status="${seen#done }"; break ;;
      running) since="$(date +%s)" ;;
      lost|away)
        # Lost: the helper answers but the job is gone (it was restarted).
        if [[ "$seen" == lost || $(($(date +%s) - since)) -ge $gone_after ]]; then
          echo "farm: $host lost the job ($seen); sending it again" >&2
          moved=$((moved + 1))
          [[ "$moved" -le 2 ]] || { echo "farm: lost $moved times; giving up" >&2; return 75; }
          # A helper that restarted may have it again; one that is gone not.
          if [[ "$seen" == away ]]; then place "$id" "$host" || return 75; else place "$id" || return 75; fi
          since="$(date +%s)"
        else
          sleep 10
        fi ;;
    esac
  done
  ssh_to "$host" "cat ~/farm-work/jobs/$id/log" </dev/null >"$dir/log" || true
  if [[ "$kind" == build && "$status" == 0 ]]; then
    rsync -a --delete "$host:farm-work/tree/web/public/pkg/" "$dir/pkg/" || { echo "farm: could not fetch the build" >&2; status=1; }
    echo "farm: engine in $dir/pkg"
  fi
  echo "$status" >"$dir/status"
  grep -E '^FARM-(START|NOTE|STEP|END): ' "$dir/log" | sed 's/^FARM-[A-Z]*: /farm: /' || true
  if [[ "$status" != 0 ]]; then
    grep -E "^test result: FAILED|\.\.\. FAILED|panicked|^ *FAIL |^ *Tests |stale|^error" "$dir/log" | head -30 || true
    echo "--- end of the log"
    tail -15 "$dir/log"
  fi
  echo "farm: log in $dir/log"
  return "$status"
}

command="${1:-}"
[[ $# -gt 0 ]] && shift
case "$command" in
  check|clippy|test|build|run)
    [[ $# -gt 0 ]] || die "which worktree?"
    tree="$(git -C "$1" rev-parse --show-toplevel)" || exit 2
    shift
    head=0; want=""; detach=0
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --head) head=1; shift ;;
        --host) want="$2"; shift 2 ;;
        --detach) detach=1; shift ;;
        --) shift; break ;;
        *) die "unknown option: $1 (arguments for the command go after --)" ;;
      esac
    done
    [[ "$command" != run || $# -gt 0 ]] || die "run what?"
    id="$(basename "$tree")-$command-$(date +%m%d-%H%M%S)-$$"
    mkdir -p "$state/$id"
    commit="$(snapshot "$tree" "$head")"
    printf 'kind=%q commit=%q repo=%q want=%q\n' "$command" "$commit" "$tree" "$want" >"$state/$id/meta"
    job_script "$command" "$@" >"$state/$id/job.sh"
    place "$id" || exit $?
    if [[ "$detach" == 1 ]]; then echo "$id"; else wait_for "$id"; fi ;;
  wait) wait_for "${1:?which job?}" ;;
  log)
    host="$(cat "$state/${1:?which job?}/host")"
    ssh_to "$host" "cat ~/farm-work/jobs/$1/log" </dev/null 2>/dev/null || cat "$state/$1/log" ;;
  cancel)
    host="$(cat "$state/${1:?which job?}/host")"
    ssh_to "$host" "j=~/farm-work/jobs/$1; [ -f \$j/status ] || { kill -TERM -\$(cat \$j/pid); echo 143 > \$j/status; }" </dev/null ;;
  status)
    survey | while read -r score host kinds note; do echo "$host: $note$([[ "$score" == - ]] || echo " ($kinds)")"; done
    for d in "$state"/*/; do
      [[ -f "$d/host" && ! -f "$d/status" ]] && echo "not collected: $(basename "$d") on $(cat "$d/host")"
    done || true ;;
  setup)
    # Official release files, MIT or Apache-2.0: github.com/wasm-bindgen/wasm-bindgen
    while read -r host _; do
      ssh_to "$host" "BINDGEN=$bindgen bash -s" <<'SETUP' || echo "farm: $host: setup failed" >&2
set -e; mkdir -p ~/farm-work/tools; cd ~/farm-work/tools
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) t=x86_64-unknown-linux-musl ;;
  Darwin-arm64) t=aarch64-apple-darwin ;;
  *) echo "no wasm-bindgen for this machine"; exit 1 ;;
esac
n=wasm-bindgen-$BINDGEN-$t; u=https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN/$n.tar.gz
curl -fsSL -o $n.tar.gz $u; curl -fsSL -o $n.sum $u.sha256sum
[ "$(awk '{print $1}' $n.sum)" = "$( (sha256sum $n.tar.gz 2>/dev/null || shasum -a 256 $n.tar.gz) | awk '{print $1}')" ]
tar xzf $n.tar.gz; mv $n/wasm-bindgen .; rm -rf $n $n.tar.gz $n.sum
echo "$(hostname): $(./wasm-bindgen --version)"
SETUP
    done < <(helpers) ;;
  *) sed -n '2,/^set -e/{/^set -e/d;s/^# \{0,1\}//;p;}' "$0"; exit 2 ;;
esac
exit
}
