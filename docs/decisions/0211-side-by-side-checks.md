# ADR 0211: GitHub's checks side by side, and once per tree

Status: proposed (2026-12-28). Written and tested locally; no run on GitHub yet, so every "after" below is an estimate from the steps of past runs. Builds on [ADR 0005](0005-lightweight-ci.md) and [ADR 0006](0006-selective-client-builds.md); the required checks `rust`, `browser` and `client-build` keep their names.

## Why

Measured over 19 successful runs of each workflow, 2026-12-23 to 28 (median, seconds):

| Job | Total | Where it goes |
|---|---|---|
| `rust` | 492 | tests 303 (about 180 compiling, 95 running), scenario 79, server and bots 40, lint 17 |
| `browser` | 111 | tests 79 |
| `native` | 670 | cache 50, `check.sh` 582: about 255 repeat `rust`, 60 repeat `browser`, client tests 195 |
| `wasm` | 451 | cache 44, lint 30, build 282 (two engines about 180, compressing textures 88), upload 36 |
| `changes` | 21 | checkout 17, and both builds wait for it |

- **Main repeated the pull request.** The last 15 merges all had exactly the files of the pull request's head, because main requires branches to be up to date.
- **The caches were over the limit**: 13.0 GB of GitHub's 10. 5.2 GB came from pull requests, which no other branch can read; 3.5 GB was main's previous set. The cache keys always hit, and hold only third-party crates.
- **A change to Blender scripts alone** (#321) ran everything twice.

## Decision

- **Parts side by side.** `rust` becomes a gate over `rules`, `world` and `server`. `client-build` stays a gate, now over `tools`, `lint`, `native`, `engine` and `wasm`. A gate passes only if every part passed.
- **Nothing twice in one pull request.** `native` no longer runs the tests that `rust` and `browser` run on the same commit; all three are required. `scripts/test-client-build-needed.py` fails when `check.sh` has a command that no workflow runs.
- **The two engines on two machines** (`engine`, a matrix), handed to `wasm` as artifacts, which adds the assets and the page. `scripts/build-engine.sh` takes `ARENA_ENGINES` for this; unset, it builds both as before.
- **Main trusts a proof, not a guess.** When everything passed, a pull request leaves an artifact named after the tree it tested. After the merge, main skips the parts whose tree has one. It runs in full if the tree differs, if GitHub does not answer, if the artifact came from a fork, or if the push changed a cache key (Cargo files, toolchain, workflows). A pull request never skips by proof.
- **Main in full every night**, to fill the caches and to notice what changed outside the repository.
- **Only main saves caches.** The root `Cargo.toml` joins their keys: the action leaves it out, so a changed profile would have compiled every crate again in every run without ever being saved.
- **Compressed textures are cached** by content. The nightly run makes them afresh and saves one entry of about 0.8 GB; a full run of main also does when there is none ([ADR 0217](0217-the-shipped-builds-settings.md)).
- **Less debug information** in test builds on GitHub (`line-tables-only`): panics still name file and line.
- **Offline scripts skip the client build**: listed folders only, checked by the test against what the crates and build scripts read. Their Python tests run on every change. `docs/palette.json` and `tests/domain/fixtures`, which client-side tests read, now do start the build; before, a change to them alone was not tested there.

## Expected

| | Before | After (estimate) |
|---|---|---|
| CI, pull request | 8 min | 3.5 to 4.5 min |
| Full client build, pull request | 12 min | 5 to 6 min |
| Main after a merge | 8 and 12 min | 1.5 min, if proved |
| Offline scripts only: client build | 12 min | 1.5 min |

The first run is slower than today: all caches start empty. A pull request that changes `Cargo.lock` compiles every crate on each push, since it no longer saves its own cache.

## The local check

`scripts/check.sh` also runs its steps side by side, and `scripts/check-changed.sh` only those a change can affect. The steps are one list (`scripts/checks/`), and the same test compares it with the workflows. Measured on a 6-core helper: 303 s before and 89 s after with nothing changed, the latter with both WASM Clippy runs; about 19 min cold, mostly compiling. The Rust tests are the same ones as before.

- The tested crates are built in one command, so they share the union of their features. GitHub still builds them in groups.
- Doc tests run only if a doc comment has an example; none has today.
- A hanging web test is reported after 120 s, not 5.

## Not done

- **A merge queue** would test each pull request with those before it, so nobody updates branches by hand. GitHub offers it only to repositories owned by an organization; this one belongs to a personal account. It needs a (free) organization, the repository moved there, `merge_group` as a trigger in both workflows, and the setting. Each queued pull request then costs one more full run, unless the proof is extended to it.
- **Larger runners** are billed by the minute, also for public repositories. The present ones (4 cores, 16 GB) are free.
- **Our own machines as runners: no.** The repository is public. Anyone can open a pull request from a fork, and its code (tests, build scripts, npm packages) would run on that machine, inside the home network, with whatever it can reach and what it can leave behind for later runs. Approval of outside contributors is the only thing in between, and one mistaken click is enough. GitHub advises against it for public repositories.
- **More cache space** can be bought in the settings; after this it should not be needed.

## Consequences

- A pull request starts up to 10 jobs at once. Free accounts run 20 at a time, so a third simultaneous pull request may wait.
- A dispatched `client-build.yml` no longer tests the rules and server; dispatch `ci.yml` too before a release.
- Main has no `browser-build` artifact of its own after a proved merge; the pull request's holds the same files, and the nightly run makes one.
