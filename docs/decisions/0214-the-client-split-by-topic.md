# ADR 0214: The client split by topic

Status: proposed (2026-12-28). Pure moves: no behavior, number or text changes.

## Problem

`crates/arena-client/src/lib.rs` had 7,420 lines, 3,060 of them tests, and nearly every task touched it: 135 changes and 9 merge conflicts in 30 days. Seven of those merges conflicted in `build`, where every plugin and system is listed, and three in `platform`, whose glue for the page was one line of 3,100 characters. `spell_vfx.rs`, `spell_vfx/fx.rs`, `weapon_glow.rs`, `network.rs` and `vfx_lab.rs` were much the same on a smaller scale.

## Decision

- **A module a topic**, named for what a task would call it. The map is in [ARCHITECTURE.md](../ARCHITECTURE.md#where-things-are-in-the-client).
- **`lib.rs` keeps** the module list, `run`, `build` (resources and plugins) and the names the rest of the crate takes from its root.
- **The order of the systems is one file, `systems.rs`, with a function a topic.** Most of our systems run in one long chain, so modules cannot add their own without the order being lost or spread over many files. A function returns its topic's part of the chain; the schedules came out identical.
- **`platform` is two files**, `platform/browser.rs` and `platform/native.rs`. The glue has a line a function and is the same text.
- **Tests sit in a file beside their module.** The spell looks have one a class.
- **New modules import by name**, except Bevy's prelude. Older files keep their globs.

## Limits

- `build`'s lists of resources and plugins are still shared: two tasks that add one at the same place conflict, in one line each.
- `spell_vfx/frame_build.rs` holds one function of 1,100 lines (`build_rest`). Cutting it up is a rewrite, not a move.
- A branch made before this one that changed a moved function must take its change to the new file by hand.
