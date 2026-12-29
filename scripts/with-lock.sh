#!/usr/bin/env bash
# Runs a heavy command (builds, the check script, the web build, the smoke
# server, headless Blender or other renders) in one of the machine's slots.
# Agents working at the same time share the memory and the processor instead
# of fighting over them: commands run beside each other while what they need
# fits the memory budget, all builds together use one set of job tokens (GNU
# make jobserver), and everything runs in one memory-capped slice, so the
# worst case is one killed command, never a crashed WSL. Nested calls pass
# straight through, so a locked script may call another locked command.
#
# Usage: scripts/with-lock.sh [--gpu | --small | --exclusive] [--need SIZE]
#                             [--mem SIZE] [--timeout SECS] -- COMMAND [ARGS...]
#        scripts/with-lock.sh --status
#   --gpu           the graphics card's lane: renders and films. One at a time
#                   (the infusion lab's pictures: three), beside the builds
#   --small         a short, light command (cargo check, one crate's tests, the
#                   interface build). Has places of its own: never waits for a
#                   big one. Plain `cargo check`, `cargo fmt`, `cargo test -p X`,
#                   npm, npx and node commands count as small without the flag
#   --exclusive     alone on the machine (deleting build output, measuring)
#   --need SIZE     memory the command is expected to use, for the budget;
#                   otherwise 8G (small: 3G), or --mem when that is less
#   --mem SIZE      memory cap for the command, e.g. 8G (systemd user scope;
#                   skipped with a warning where systemd-run is unavailable)
#   --timeout SECS  kill the command after this long (waiting does not count)
# Machine settings (environment): PITBORN_LOCK_BUDGET (default: 3/4 of the
# memory), PITBORN_LOCK_JOBS (default: the processor's threads),
# PITBORN_LOCK_BIG (4) and PITBORN_LOCK_SMALL (3), the most of each at once.
# Rust builds get scripts/rustc-wrapper.sh as RUSTC_WRAPPER (a copy beside this
# script, or ~/.local/bin/pitborn-rustc-wrapper), so new worktrees can use the
# incremental caches they start with. PITBORN_LOCK_DIR: another state folder,
# for tests.
# Every finished command adds a line to ~/.cache/pitborn/jobs.tsv: when, kind,
# seconds waited, seconds run, peak memory (MB, without file cache), exit
# status, command.
# Examples:
#   scripts/with-lock.sh -- ./scripts/check.sh
#   scripts/with-lock.sh --mem 8G --timeout 900 -- blender -b scene.blend -P build.py
set -euo pipefail
# Read as a whole before it runs, so editing this file never breaks a running one.
{

usage="usage: scripts/with-lock.sh [--gpu|--small|--exclusive] [--need SIZE] [--mem SIZE] [--timeout SECS] -- COMMAND [ARGS...]"
dir="${PITBORN_LOCK_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/pitborn}"
slots="$dir/slots"
mkdir -p "$slots"

to_mb() {
  local n="${1%[KkMmGgTt]}"
  [[ "$n" =~ ^[0-9]+$ ]] || { echo "with-lock: not a size: $1" >&2; exit 2; }
  case "$1" in
    *[Tt]) echo $((n * 1048576)) ;; *[Gg]) echo $((n * 1024)) ;; *[Mm]) echo "$n" ;;
    *[Kk]) echo $((n / 1024)) ;; *) echo $((n / 1048576)) ;;
  esac
}
meminfo_mb() { awk -v k="$1:" '$1 == k {print int($2 / 1024)}' /proc/meminfo; }

kind=""
mem=""
need=""
timeout_s=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --gpu) kind="gpu"; shift ;;
    --small) kind="small"; shift ;;
    --exclusive) kind="exclusive"; shift ;;
    --need) need="$(to_mb "$2")"; shift 2 ;;
    --mem) mem="$2"; shift 2 ;;
    --timeout) timeout_s="$2"; shift 2 ;;
    --status)
      for t in "$slots"/run.* "$slots"/wait.*; do
        [[ -e "$t" ]] || continue
        # A ticket nobody holds belongs to a command that is gone.
        if ! flock -n "$t" true; then printf '%-8s %s\n' "$(basename "${t%%.*}")" "$(cat "$t" 2>/dev/null)"; fi
      done
      exit 0 ;;
    -h|--help) sed -n '2,/^set -e/{/^set -e/d;s/^# \{0,1\}//;p;}' "$0"; exit 0 ;;
    --) shift; break ;;
    *) break ;;
  esac
done
if [[ $# -eq 0 ]]; then
  echo "$usage" >&2
  exit 2
fi

cmd=("$@")
if [[ -n "$timeout_s" ]]; then
  cmd=(timeout "$timeout_s" "${cmd[@]}")
fi

have_scope=0
if command -v systemd-run >/dev/null && systemd-run --user --scope --quiet true 2>/dev/null; then
  have_scope=1
elif [[ -n "$mem" ]]; then
  echo "with-lock: systemd-run unavailable; running without a memory cap" >&2
fi

# Already inside a locked command: do not wait on our own lock.
if [[ "${PITBORN_HEAVY_LOCK_HELD:-}" == 1 ]]; then
  if [[ -n "$mem" && "$have_scope" == 1 ]]; then
    cmd=(systemd-run --user --scope --quiet --slice=pitborn.slice -p "MemoryMax=$mem" -p MemorySwapMax=0 "${cmd[@]}")
  fi
  exec "${cmd[@]}"
fi

if [[ -z "$kind" ]]; then
  kind="big"
  case "$*" in
    # It deletes build output, so nothing may be building.
    *pitborn-tidy*) kind="exclusive" ;;
    "cargo check"*|"cargo fmt"*|"cargo test -p "*|"npm "*|"npx "*|"node "*)
      # `cargo test -p A -p B ...` is a whole suite, not one crate.
      [[ "$*" == *" -p "*" -p "* ]] || kind="small" ;;
  esac
fi

total="$(meminfo_mb MemTotal)"
budget="$((total * 3 / 4))"
[[ -n "${PITBORN_LOCK_BUDGET:-}" ]] && budget="$(to_mb "$PITBORN_LOCK_BUDGET")"
jobs="${PITBORN_LOCK_JOBS:-$(nproc)}"
max_big="${PITBORN_LOCK_BIG:-4}"
max_small="${PITBORN_LOCK_SMALL:-3}"
if [[ -z "$need" ]]; then
  need=8192
  [[ "$kind" == small ]] && need=3072
  if [[ -n "$mem" ]]; then
    cap="$(to_mb "$mem")"
    ((cap < need)) && need="$cap"
  fi
fi

exec 6>"$slots/mutex"
label="$(printf '%s' "$*" | tr '\n\t' '  ' | cut -c1-300)"
say_waiting() { [[ -n "${said:-}" ]] || echo "with-lock: waiting for: ${1:-another command}" >&2; said=1; }

# The graphics card first, as before: pictures and films of the infusion lab
# hardly load it, so up to three run at once; measurements and Blender renders
# have it alone. Everyone passes the gate first, and who wants it alone holds
# the gate while waiting, so a stream of pictures never keeps them out.
queued_at="$(date +%s)"
if [[ "$kind" == gpu ]]; then
  exec 8>"$dir/gpu-gate.lock"
  flock 8
  exec 7>"$dir/heavy-gpu.lock"
  if [[ "$*" == *infusion/shots.sh* || "$*" == *infusion/film.sh* ]]; then
    flock -s 7
    exec 8>&-
    while :; do
      for slot in 1 2 3; do
        exec 5>"$dir/gpu-slot-$slot.lock"
        flock -n 5 && break 2
      done
      sleep 0.5
    done
  else
    if ! flock -n 7; then
      say_waiting "$(cat "$dir/heavy-gpu.holder" 2>/dev/null)"
      flock 7
    fi
    exec 8>&-
    printf '%s (pid %s, since %s)\n' "$label" "$$" "$(date '+%H:%M:%S')" >"$dir/heavy-gpu.holder"
  fi
fi

# A ticket is a file its command keeps locked (fd 9, inherited by everything
# the command starts), so it counts exactly as long as something of it lives,
# also after a crash or kill -9. Tickets are only read and changed under the
# mutex (fd 6).
line="need=${need}M kind=$kind pid=$$ since $(date '+%H:%M:%S'): $label"
flock 6
seq="$(($(cat "$slots/seq" 2>/dev/null || echo 0) + 1))"
echo "$seq" >"$slots/seq"
me="$(printf '%s.%012d' "$kind" "$seq")"
exec 9>"$slots/wait.$me"
flock 9
echo "$line" >&9
flock -u 6
trap 'rm -f "$slots/wait.$me" "$slots/run.$me"' EXIT

# Whether this command may start now; prints what it waits for when not.
admit() {
  local t name needs used=0 big=0 small=0 other=0 blocker="" ahead=""
  for t in "$slots"/run.* "$slots"/wait.*; do
    [[ -e "$t" && "$t" != "$slots/wait.$me" ]] || continue
    if flock -n "$t" true; then rm -f "$t"; continue; fi
    name="${t##*/}"
    case "$name" in
      run.exclusive.*) blocker="$t"; break ;;
      run.*)
        other=$((other + 1)); blocker="$t"
        # A command that ends right now takes its ticket away meanwhile.
        needs="$(sed -n 's/^need=\([0-9]*\)M.*/\1/p' "$t" 2>/dev/null || true)"
        used=$((used + ${needs:-0}))
        case "$name" in run.big.*) big=$((big + 1)) ;; run.small.*) small=$((small + 1)) ;; esac ;;
      # First come, first served among the big ones, so a stream of lesser
      # jobs never keeps out one that needs much memory.
      wait.big.*|wait.exclusive.*)
        # One that wants the machine alone outranks a big one also ahead: the
        # card's jobs and small ones wait for that one only.
        if [[ "${name##*.}" < "${me##*.}" ]] &&
          [[ -z "$ahead" || "$name" == wait.exclusive.* ]]; then ahead="$t"; fi ;;
    esac
  done
  case "$blocker" in */run.exclusive.*) cat "$blocker" 2>/dev/null; return 1 ;; esac
  case "$kind" in
    # The card's lane already chose who is next; its memory only counts.
    gpu) [[ "$ahead" != */wait.exclusive.* ]] && return 0; cat "$ahead" 2>/dev/null; return 1 ;;
    exclusive) ((other == 0)) && [[ -z "$ahead" ]] && return 0 ;;
    small)
      if [[ "$ahead" == */wait.exclusive.* ]]; then cat "$ahead" 2>/dev/null; return 1; fi
      ((small == 0)) && return 0
      ((small < max_small && $(meminfo_mb MemAvailable) > need)) && return 0 ;;
    big)
      if [[ -n "$ahead" ]]; then cat "${blocker:-$ahead}" 2>/dev/null; return 1; fi
      ((big == 0)) && return 0
      ((big < max_big && used + need <= budget && $(meminfo_mb MemAvailable) > need)) && return 0 ;;
  esac
  cat "${blocker:-${ahead:-/dev/null}}" 2>/dev/null
  return 1
}

# Copies of this script from before the slots take heavy.lock for themselves
# alone; sharing it here keeps the two kinds from running at the same time.
exec 4>"$dir/heavy.lock"
while :; do
  flock 6
  if why="$(admit)"; then
    if [[ "$kind" == gpu ]] || flock -n -s 4; then break; fi
    why="$(cat "$dir/heavy.holder" 2>/dev/null || true)"
  fi
  flock -u 6
  say_waiting "$why"
  sleep 0.3
done
mv "$slots/wait.$me" "$slots/run.$me"

# One set of job tokens for all builds: Cargo, rustc and make take a token for
# every process beyond their first. The pipe lives as long as somebody has it
# open; the first command in fills it afresh, which also brings back tokens a
# killed build never returned.
fifo="$slots/tokens"
others=0
for t in "$slots"/run.*; do [[ "$t" == "$slots/run.$me" ]] || others=1; done
if [[ "$others" == 0 || ! -p "$fifo" ]]; then
  rm -f "$fifo"
  mkfifo "$fifo"
  exec 3<>"$fifo"
  printf '%*s' "$((jobs - 1))" '' | tr ' ' '+' >&3
else
  exec 3<>"$fifo"
fi
export CARGO_MAKEFLAGS="-j$jobs --jobserver-auth=fifo:$fifo"
export MAKEFLAGS="$CARGO_MAKEFLAGS"
[[ "$kind" == gpu ]] || printf '%s (pid %s, since %s)\n' "$label" "$$" "$(date '+%H:%M:%S')" >"$dir/heavy.holder"
flock -u 6
exec 6>&-

if [[ -z "${RUSTC_WRAPPER+set}" ]]; then
  for wrapper in "$(cd "$(dirname "$0")" && pwd)/rustc-wrapper.sh" "$HOME/.local/bin/pitborn-rustc-wrapper"; do
    [[ -x "$wrapper" ]] && { export RUSTC_WRAPPER="$wrapper"; break; }
  done
fi
export PITBORN_HEAVY_LOCK_HELD=1
peak="$slots/peak.$$"
for t in "$slots"/peak.*; do [[ -e "$t" ]] && ! kill -0 "${t##*.}" 2>/dev/null && rm -f "$t"; done
if [[ "$have_scope" == 1 ]]; then
  systemctl --user set-property --runtime pitborn.slice "MemoryMax=$((total * 85 / 100))M" MemorySwapMax=0 2>/dev/null || true
  scope=(systemd-run --user --scope --quiet --slice=pitborn.slice -p OOMPolicy=continue)
  [[ -n "$mem" ]] && scope+=(-p "MemoryMax=$mem" -p MemorySwapMax=0)
  # shellcheck disable=SC2016 # expanded inside the scope
  cmd=(env "CAP=$mem" "${scope[@]}" bash -c '
    out=$1; shift
    group="/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)"
    ( exec 3>&- 4>&- 5>&- 7>&- 9>&-; high=0
      while kill -0 $$ 2>/dev/null; do
        now=$(awk "\$1 == \"anon\" || \$1 == \"shmem\" {s += \$2} END {print int(s / 1048576)}" "$group/memory.stat" 2>/dev/null) || break
        [ "${now:-0}" -gt "$high" ] && { high=$now; echo "$high" >"$out"; }
        sleep 0.5
      done ) >/dev/null 2>&1 &
    sampler=$!
    "$@"; status=$?
    kill "$sampler" 2>/dev/null
    grep -q "^oom_kill [1-9]" "$group/memory.events" 2>/dev/null &&
      echo "with-lock: out of memory, a process was killed (cap of this command: ${CAP:-none})" >&2
    exit "$status"' with-lock "$peak" "${cmd[@]}")
fi
started="$(date +%s)"
status=0
"${cmd[@]}" || status=$?
ended="$(date +%s)"
printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date '+%F %T')" "$kind" "$((started - queued_at))" \
  "$((ended - started))" "$(cat "$peak" 2>/dev/null || echo '?')" "$status" "$label" >>"$dir/jobs.tsv"
rm -f "$peak"
holder="$dir/heavy.holder"
[[ "$kind" == gpu ]] && holder="$dir/heavy-gpu.holder"
# Another command may have written its own line since.
if grep -qF "(pid $$," "$holder" 2>/dev/null; then : >"$holder"; fi
exit "$status"
}
