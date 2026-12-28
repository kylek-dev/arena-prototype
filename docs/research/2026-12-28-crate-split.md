# Splitting the crates: what it would win

Date: 2026-12-28. Dependency picture and splits measured on main `d5ec746a`
plus the `quick` profile (`80d7e01f`); `arena-web` on `feat/fast-builds`
(`8c04f6aa`). **Conclusions:**

1. Splitting `arena-client`, `arena-sim` or `arena-world` for build time is not
   worth it now. After an edit the compiler already redoes only what changed,
   and the pilot, which took 5,000 lines out of the client, won 0 to 3 s of 100.
2. The client can hardly be split as it is: 92,500 of its 102,000 lines
   depend on each other in one circle.
3. One split is in: `arena-web`, the browser's module over a library client. It
   is for hot patching and honest link-time settings. An edit costs the same or
   less.
4. The setting that helped most is not a split: `lto = "off"` for dev builds
   (already on `feat/fast-builds`).

## Method

The first helper (i7-4930K, 6 cores, 12 threads, 32 GB), Rust 1.99.1, one job at a
time under `~/check.lock`. The MacBook of the other reports is about twice as
fast. An "edit" puts a changed value inside a function (`build_rest` in
spell_vfx.rs, `publish` in lib.rs, `Arena::advance`, one test). The first take
also moves the lines below it; the second changes only the value. Module edges
are `crate::` paths outside test code, found by a script, not by the compiler:
good for the picture, not exact.

## Where the time goes

Cold, everything from nothing, seconds:

| Command | Total | Our crates in it |
|---|---|---|
| shipped WebGPU engine (`web`) | 266 | client 70, after 195 of Bevy |
| Clippy, workspace, all targets | 186 | client 18.5, client with tests 26.6 |
| tests of all but the client, compile only | 271 | sim 86, sim with tests 130, world 104, world with tests 103 |
| client tests, compile only | 506 | client 101, after 405 of Bevy and the rules |

After an edit, seconds, take 1 / take 2:

| Command | client `spell_vfx.rs` | client `lib.rs` | client test | rules | rules test |
|---|---|---|---|---|---|
| client tests, compile | 53.5 / 42.5 | 45.6 / 8.7 | 45.0 / 23.4 | 24.2 / 23.5 | – |
| the same with dev `lto = "off"` | 19.4 / 10.2 | – | – | – | – |
| rules tests, compile | – | – | – | 24.7 / 24.9 | 54.2 / 18.0 |
| tests of all but the client, compile | – | – | – | 36.1 / 36.4 | 41.8 / 36.4 |
| Clippy, workspace | 8.0 / 8.1 | – | 7.7 / 7.6 | 13.6 / 13.7 | 5.6 / 5.8 |

In the third row the rules' own tests were built just before, so it holds only
the rest. The second row is from the later base.

One client test build from nothing (81 s with `lto = "off"`, steps overlap):
type checking 11, borrow checking 9, collecting functions 12, writing LLVM IR
37, LLVM 41, link 1.6. Nothing in it stands out as one slow function or type.
After a value edit (9.8 s) LLVM takes 1.4, the link 1.6, macro expansion 1.1 and
writing the incremental cache about 3.

The longest functions are `Arena::advance`, `build_rest` in spell_vfx.rs and
`validate_effect` in data.rs. No tool that counts generated code per function
was run, so their share is not known.

## The dependency picture

**arena-client**, 102,000 lines, 27,000 of them tests. Outside the circle:

| Module | Lines | Needs |
|---|---|---|
| scenery | 4,403 | builder, palette; used only by the lab |
| combat_log | 1,175 | nothing |
| loading, builder, camera | 638, 631, 607 | nothing (camera: prism) |
| 11 small ones | 90 to 380 each | nothing (hover: prism) |

Everything else is one circle through lib.rs: `Practice`, `FighterVisual`,
`MAX_ACTORS`, `platform`, `world` and `ground` are defined there and used
everywhere. Moving those to a core crate is not enough: 44 modules with 73,000
lines still form a circle, held together by `spell_vfx`, `hub`,
`character_animation`, `held_weapon` and `appearance`. Only `proving` (5,500),
`infusion_lab` (1,600), `humanoid` and `masked_moves` would come free.

**arena-sim**, 89,000 lines in `src`, most of them tests. The rules, 41,800
lines with the tests written beside them, are one circle (arena, data, spells,
auras and the rest). Free: `hub_plan`, `classes`, `specs`, `effects`, and the
separate test files, which use private parts.

**arena-world**, 32,000 lines in `src`. Free: `ticket`, `matchmaker_custom`,
`metrics`, `matchmaker_challenge`, `ingress`, `logging`, `anomaly`,
`profiling`. The other 26,700 are one circle.

## The pilot: scenery out of the client

`scenery`, `scenery/buildings` and `builder`, 5,000 lines, moved to a crate that
only `arena-proclab` uses. The game has drawn none of it since ADR 0071. This was
the cheapest split there is, and it removes the code from the client's build
altogether, so it is an upper limit for a split of that size. Client alone from
nothing, two takes each:

| | before | after |
|---|---|---|
| shipped WebGPU engine | 71.1, 72.0 | 71.5, 71.1 |
| Clippy | 17.6, 17.5 | 20.3, 20.1 |
| Clippy with tests | 25.1, 25.1 | 24.6, 24.6 |
| tests, compile | 102.0, 100.4 | 99.2, 99.5 |
| raw module, bytes | 96,993,642 | 97,641,387 |

Why Clippy got slower and the module larger was not looked into. All tests
passed (853 in the client, 16 moved with the code). **Not taken**; the commit is
on the local branch `build/split-pilot`.

## What was taken: arena-web

`crates/arena-web` is a `cdylib` with one function that calls
`arena_client::run()`; the client is a plain library. The files in
`web/public/pkg` keep their names.

| WebGPU, compile and link, take 1 / take 2 | before | after |
|---|---|---|
| `quick`, client `lib.rs` | 18.0 / 18.2 | 18.0 / 8.0 |
| `quick`, client `spell_vfx.rs` | 11.1 / 10.9 | 11.2 / 7.7 |
| `quick`, rules | 13.3 / 12.8 | 11.7 / 11.4 |
| `web`, client `lib.rs` | 73.0 / 71.9 | 70.8 / 72.1 |

Each edit was found in the finished module. After wasm-bindgen the shipped
WebGPU module is 47.65 MB, before 47.66.

**The profile says `lto = false`, not `"off"`.** Cargo used to drop `thin`
because the client was also a `cdylib`, which leaves each crate optimizing across
its own units. That is what `false` means; `"off"` would switch that off too.
`cargo build -v` shows no `-C lto` for our crates before or after. The first
`web` build after this change compiles all dependencies again (250 s here).

## Other splits, ranked

None is recommended for build time alone. Gains are estimates from the numbers
above, except where they say measured.

| | Split | Gain | Cost and risk |
|---|---|---|---|
| 1 | Spell visuals data (`registry`, `fx_data`, `glows`, `weapon_tint`, 5,800 lines) into a crate that needs only Bevy's math | Checking `visuals.toml` in a fresh checkout without the 506 s client test build; after an edit, little | Medium: `BackPose` and `Stance` move first, `weapon_glow` and `blades` limits are used from it, and its tests are mixed with drawing tests |
| 2 | `scenery` and `builder` | 0 to 3 s from nothing, Clippy 3 s slower (measured) | Done on `build/split-pilot`; the crate must be added to the test commands |
| 3 | `combat_log`, `loading`, `camera` and the small free modules, 5,000 lines | about 0, as in 2 | Low, but more crates to list in scripts |
| 4 | `proving` and `infusion_lab`, 7,100 lines | 1 to 3 s from nothing | High: a core crate out of lib.rs comes first, and touches nearly every module |
| 5 | arena-world `ticket`, `metrics` and other free modules | a few seconds of 104 | Low |
| 6 | arena-sim data apart from rules | none after an edit: everything depends on both | High: data and rules use each other's types |
| 7 | arena-sim test files into `tests/` | up to part of the 130 s from nothing | High: private rules would become public; each test file links alone |

**Order, if they are ever done:** 1 when nobody edits `spell_vfx`; then 4, whose
first step (the core crate) must be alone in the client. 5 can go beside
either. One agent per crate, and `Cargo.toml`, `Cargo.lock` and the crate lists in
the scripts change in one commit.

## Worth more than a split

- Dev builds with `lto = "off"`: client test build after an edit 42.5 to 10.2 s
  here. In `feat/fast-builds`.
- Warm caches for new worktrees: 195 of the 266 s of a cold engine, and most of
  the 506 s of cold client tests, are not our code
  ([parallel builds](2026-12-28-parallel-builds.md)).
- Tests at opt-level 0 for the rules would cut their compile time, but the tests
  would run slower. Not measured.

## Not checked

The new module was not loaded in a browser. Only the WebGPU engine was timed.
Clippy was run for both.
