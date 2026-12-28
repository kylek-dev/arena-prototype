# ADR 0216: Rust code taken while the game runs

Status: accepted by the user 2026-12-28 ("merge the live code tool"). It changes no rule, protocol or look, and the shipped game has none of it.

## Problem

With saved data taken as it is ([ADR 0210](0210-saved-data-without-a-build.md)), Rust is what still needs a build: 11 to 14 s, then a page reload, a new match and the way back to the moment one was looking at. [An experiment](../research/2026-12-28-compiler-experiments.md#hot-patching) changed one function of the running game in 4 to 4.5 s.

## Decision

`scripts/live-code.sh` builds the game so that its code can be exchanged, and the page of Vite's dev server takes each saved change between two frames. The match goes on, and data and shaders are still taken as in ADR 0210. How to use it: [docs/browser/play.md](../browser/play.md#rust-without-a-reload).

- **A program of its own.** `crates/arena-live-code` is a small binary over `arena-client`, outside the workspace: its extra packages are pinned in its `extra.lock` and never enter the repository's `Cargo.lock`. The binary is needed because the tool cannot patch a `cdylib`.
- **dx makes the patches.** Dioxus' command line tool, 0.7.12, from [its release](https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12) (MIT or Apache-2.0), checked against a pinned checksum and kept in `~/.local/share/pitborn/live-code`, for this user and on no `PATH`. It is told to download and report nothing. Bevy's own `hotpatching` feature exchanges the systems.
- **dx sees a copy.** The script keeps a copy of the client's crates in `target/live-code/ws` and hands dx one saved state after the other. The copy leaves out `arena-proclab`, which dx fails on, and each file handed over ends in a new constant, because dx reads only the first of several files saved at once and later takes the others for unchanged.
- **Each page is told what its own memory allows.** The script reads the declarations of every client crate (`scripts/live-code/shape.mjs`) and compares them with those the page started with. What a running game cannot take is held back, and the page says which line and why.
- **A reload takes everything, without a build.** The page puts the newest patch in place before the game starts, so a new field or system comes with F5.

| Change | What happens |
|---|---|
| The body of any function, in the client or a rules crate it uses; a new function, type or constant | Taken while the game runs |
| A type's fields or variants, a trait's functions, a number a type's size hangs on | Held back until a reload. Applied anyway, old memory is read in the new shape |
| What a system asks for (`Query`, `Res`, ...) | Held back until a reload. Applied anyway, Bevy goes on with the old system and nothing shows |
| `Plugin::build` and other functions given the `App`, systems in `Startup` | Held back until a reload: they have run already |
| A `static` or `thread_local!` | Taken. Every patch brings its own copy of all statics of the crates it compiles, at their first values, so a changed one is there at once |
| Functions shared with the page (`#[wasm_bindgen]`), `Cargo.toml`, `build.rs` | The script builds the game anew by itself, then a reload |
| Code that does not compile | Nothing changes; the page shows the first error with file and line |
| Rules crates | Taken by the page, with a note that the world server needs its own build |

**Two locks keep it out of the shipped game**, as for `live-data`: the Cargo feature `live-code` of `arena-client`, which `arena-web` does not have, and a page module in `web/dev/` that only the dev server imports. `scripts/check-static-assets.py` refuses an engine or page with either.

## Measured (2026-12-28)

On the development PC with other builds running, Chrome with the graphics card, a practice match going on:

- **From save to picture:** 4.6 to 7.6 s for a client file (camera, HUD, spell drawing, animation, a helper that 51 files call), 7 to 18 s for a rules crate, because the crates above it are compiled too. Each took effect in the picture, and the match clock ran on. The patch itself goes in within one long frame.
- **Start:** 4 minutes the first time, then 45 s, and about 35 s more until the first change is as quick as the others.
- **Memory:** each patch adds about 19 MB to the page; ten in a row took the engine from 655 to 841 MB, without errors. A reload starts at 520 MB. The script and dx hold 7 to 8 GB, and `target/live-code` 5 to 7 GB of disk for each renderer.
- **Forced on purpose:** a changed query and a new system applied to a running game showed nothing at all. Two changed structs were read as whatever lay in memory; the game happened to run on. That is why the page holds them back rather than trying.
- **WebGL2:** three edits (helper, camera, HUD) in 4.9 to 5.9 s, each seen in the picture.
- **The ordinary build:** the quick WebGPU engine is as large as before, to the byte (57,740,449), its JavaScript is identical, and `Cargo.lock` is unchanged. The page's script grew by 12 bytes.


## Limits

- Each patch starts the statics of the client's crates anew. Most of them are caches that fill themselves; `weapon_glow/coat.rs` holds handles made at the start and is filled again under the feature.
- The check reads declarations, not types. A crash it does not foresee stops the game; the page says so, and a reload helps.
- Several files saved at once can take two patches, one after the other.
- A page takes one engine: WebGPU, or WebGL2 with `--webgl2`.
- Linux and Apple computers only (x86-64 and arm64). The Apple one is untested.
- `arena-live-code` is outside the workspace, so the full check neither formats nor lints it; the feature in `arena-client` is not linted there either.
- dx is a second pinned tool to raise together with Bevy: `subsecond` in Bevy and dx must understand each other.
