# Many builds at once: warm worktrees, memory slots, helper computers

Measured 2026-12-28 at 80d7e01f. PC: 9800X3D (8 cores, 16 threads), WSL with 36 GB, ext4. Bedroom
helper: i5-7600K (4 cores), 16 GB. Cargo 1.99.1. "Quick build" is the WebGPU browser build of
`arena-client` with the `quick` profile, compile and link only. Other people's builds ran on the PC
from time to time, so single numbers can be off by a few seconds.

## Result

| PC | before | after |
| --- | --- | --- |
| New worktree: first quick build | 99 s | **5.2 to 6.3 s** (3 takes, same bytes as a cold build) |
| New worktree: Clippy of the workspace | part of 324 s | **4.9 and 5.4 s** |
| New worktree: build all tests of check.sh | part of 324 s | **29 s** (6 + 23) |
| New worktree: `cargo check -p arena-client` | not measured | 2.5 s |
| Four worktrees, one edit each, quick build | 17.3 and 17.6 s one after another | **11.3 and 12.3 s** at once |
| Two worktrees, one edit each | about 8.7 s (half of the row above) | 4.6 and 4.8 s |
| Two cold quick builds | about 199 s (2 x 99) | 131 s (with a third small build beside them) |
| An edit build while two cold builds run | waits up to 199 s | 8.3 s |
| Disk of a new worktree after its first quick build | 1.8 GB | 0.8 GB |
| Disk after Clippy and all tests | 27 GB (the seed itself) | 11 GB |

324 s is Clippy and all tests together, cold.

## 1. Warm worktrees (`scripts/new-worktree.sh`, `scripts/rustc-wrapper.sh`)

A seed (a kept worktree of main) is built once with the commands everybody uses. A new worktree gets
hard links to its compiled dependencies and incremental caches, and copies of the small files Cargo
writes into. That takes 0.1 s for the quick build, 1 to 3 s with the native builds.

- **Are hard links safe?** I hashed every file of the seed before and after a build in a linked
  worktree. Cargo wrote into 10 of them, all `.d` files and fingerprints; those are now copied. With
  that rule: 0 changed. Libraries, metadata and incremental files are replaced, not written into.
- **Own crates are not shared.** Cargo 1.99 calls a crate fresh in another worktree even when it
  has `env!("CARGO_MANIFEST_DIR")` compiled in. Our tests find their files that way, so a shared
  test would silently read the other worktree's assets. The seed's builds of our crates and their
  fingerprints are therefore left out, and every worktree compiles its own source.
- **What makes that quick is the incremental cache**, which rustc checks entry by entry. By itself
  it is useless elsewhere: rustc drops the whole cache when the working directory differs, and
  compiles all machine code again when the output folder has another name. Copying alone gave 40 s,
  the same working directory alone 21 to 23 s, both the same 5.2 s.
- `rustc-wrapper.sh` gives rustc a private view (an unprivileged mount namespace, about 6 ms per call) in
  which the workspace always sits at `~/.cache/pitborn/workspace`. `CARGO_MANIFEST_DIR` keeps the
  real path; a warmed test program contained its own worktree's path and not the seed's. Where the
  system forbids such a view (Ubuntu's default on the two Linux helpers, macOS), rustc runs as usual.
- Flags must match: a seed built with Clippy without `-D warnings` gave 22 s instead of 5 s, and
  tests built with another choice of crates 52 s instead of 29 s.

Tried and dropped:

| Idea | Number | Why not |
| --- | --- | --- |
| sccache 0.23.0 (Apache-2.0), other worktree | 237 s against 258 to 272 s cold (bedroom) | 214 hits, 76 misses; our own crates are the larger part and stay uncached |
| One shared `CARGO_TARGET_DIR` | runs the **wrong program** | with older file times, a second worktree with different source was "fresh" and ran the first one's binary; also one lock for all |
| Cargo's `build.build-dir` | not timed | the same fingerprints and lock as a shared target folder; per worktree (`{workspace-path-hash}`) it shares nothing. The layout changes in Cargo 1.100 |
| `-Z checksum-freshness`, `-Z fine-grain-locking` | not tried | nightly only in 1.99 |
| `--remap-path-prefix` | cache still dropped | the option itself is compared, and it names the worktree |
| Copying the whole target folder | 73 s against 258 s (bedroom) | 5 crates compiled in full; no disk saved |

## 2. The lock (`scripts/with-lock.sh`)

- Commands run beside each other while their expected memory fits 3/4 of the machine's (26 GB in
  WSL): 8 GB for a big one, 3 GB for a small one, `--need` says otherwise. At most 4 big and 3 small.
  Measured peaks without file cache: quick build after an edit 1.2 GB, cold 2.5 GB, all tests of the
  workspace without caches 6.2 GB. The `web` profile was not measured.
- Everything runs in one systemd slice capped at 85 % of the memory, without swap. If the guesses
  are wrong, one process is killed, with a message, and WSL lives. `--mem` still caps one command.
- Big commands start in order. Small ones (`cargo check`, `cargo test -p X`, npm) have their own
  places. `--exclusive` is alone; `pitborn-tidy` gets it by itself, because it deletes build output.
- All builds share one set of 16 job tokens (GNU make jobserver over a named pipe), so four builds
  do not start 64 compilers. A killed build's lost tokens come back when the lock is next empty.
- `--gpu`, `--mem`, `--timeout`, nested calls and the holder message work as before. An old copy
  and a new one exclude each other, so both can be in use during the change.
- `~/.cache/pitborn/jobs.tsv` records wait, run time, peak memory and exit status of each command.
- Tested with 96 commands of mixed kinds at once: all ran, none left a ticket behind.

## 3. The dispatcher (`scripts/farm.sh`)

`farm.sh check|clippy|test|build|run WORKTREE` sends the files as they are (through a private index;
branch and index stay untouched) or `--head` to the least busy helper that can do it. Observed on the
bedroom helper: a cold build of both engines came back after 551 s; a cold full check (check.sh and both WASM Clippy runs) passed after 35 min; an uncommitted file arrived; exit
codes came back; a job killed on the helper was sent again and finished; a helper that does not answer
is skipped; with none left the exit status is 75. A helper that dies during a job (no answer for 5
minutes) uses the same path but was not tried by switching one off.

The helpers have no `uv`, so four Python test files of `check.sh` (icons, spell sounds, hub_flush,
cathedral_models) do not run there. That was also true of the older `server-check.sh`; farm.sh says so.

## 4. Disk (`scripts/sweep-target.py`)

Cargo reads a crate's fingerprint in every build that uses it, so the last read tells the last use
(ext4 notes it once a day). The sweep removes crates and incremental caches unused for N days. It
takes Cargo's own lock of each profile folder and skips folders in use or with a running program.
Without `--delete` it only reports. Nothing was deleted. What it would free, of about 305 GB:

| Unused for | all | ~/pitborn | ~/pitborn-textures |
| --- | --- | --- | --- |
| 2 days | 112 GB | 48 GB | 64 GB |
| 3 days (default) | 69 GB | 48 GB | 21 GB |
| 5 days | 49 GB | 48 GB | 1 GB |

`~/pitborn-gladiator-gear` (34 GB) was skipped: its server was running.
