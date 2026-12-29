# Compiler experiments: frontend, linking, profiles, hot patching

Date: 2026-12-28, main at `d5ec746a`. **Conclusions:**

1. The `quick` browser profile is better with fully optimized dependencies and
   no symbol names: client edit to finished module 5.5 to 6.0 s (was 6.6 to 7.2 s),
   and its frames are now as fast as the shipped build's instead of 18% slower.
2. Rust hot patching of the running game **works in the browser**. A changed
   system was live in about 4 to 4.5 s with no page reload and the match still
   going. It was done in a scratch copy; what the repository would need is below.
3. The shipped build's `lto = "thin"` **does nothing today**. Cargo drops it
   because `arena-client` is also an `rlib`. Real thin LTO gives 14% faster
   frames and doubles the time after an edit. That is a decision, not made here.
4. The parallel frontend saves 6 s of 32 in the shipped build and nothing in
   the quick one.

## Method

MacBook M3 Pro (11 cores, 18 GB), Rust 1.99.1, the WebGPU build of
`arena-client`, alone on the machine. "Edit" changes a value inside a function
(`client` = lib.rs, `leaf` = spell_vfx.rs, `sim` = arena-sim, `data` =
visuals.toml). Each edit was timed at least twice unless marked (1). Quick
numbers varied by about 0.2 s. "Size" is after wasm-bindgen, then gzip -6.

Frame times: Chrome with the real GPU, headless, no frame limit, 1280×720, the
offline practice arena standing still, 8 s per run, builds taking turns, median
of three runs. They compare builds with each other; they are not a player's
frame rate, and no fight was measured.

## The quick profile

Compile and link, seconds. All rows have LTO off, 256 units and incremental on.

| Dependencies / our crates | client | leaf | sim | wasm-bindgen | Frame ms |
|---|---|---|---|---|---|
| s / s, the old `quick`, plain `cargo build` | 3.8 | 3.4 | 5.5 | 3.4 | not measured |
| s / s, cdylib only | 3.6 | 3.1 | 5.3 | 3.4 | 4.84 |
| s / 1 | 3.5 | 3.1 | 5.3 | 4.0 | not measured |
| s / 0 | 3.5 | 3.1 | 4.5 | 5.2 | not measured |
| 3 / 0 | 3.2 | 2.8 | 4.2 | 5.3 | 5.43 |
| 3 / 1 | 3.2 | 2.8 | 5.0 | 4.0 | 3.94 |
| 3 / s | 3.3 | 2.8 | 5.0 | 3.7 | 3.85 |
| 3 / 3 | 3.3 | 2.9 | 5.3 | 3.8 | 3.84 |
| **new `quick`: 3 / s, `strip = "symbols"`** | **3.3** | **3.0** | **5.1** | **2.6** | **3.88** |
| shipped `web`, for comparison | 32 | 32 | 38 | 2.9 | 4.12 |

- The rows between the old and the new `quick` were built as `cargo rustc
  --crate-type cdylib`, which saves 0.1 to 0.3 s. Old, new and `web` are plain
  `cargo build`, what `scripts/build-engine.sh` runs.
- wasm-bindgen kept the names in the output for the rows from s / 1 to 3 / 3.
- `ARENA_DEBUG_SYMBOLS=1` needs `CARGO_PROFILE_QUICK_STRIP=debuginfo` with it now
  (not tried).
- A cold build costs more: 125 s against 102 s. It happens once per target folder.
- 16 units: 6.1 to 6.6 s after a client edit. 1,024 units: no change (3.7 s).
- A finished module was checked for the edited line of `visuals.toml`; it was there.

An edit in `lib.rs`, 3.6 s inside rustc: crate metadata 1.0, link 0.6, LLVM
0.55, dividing into units 0.4, macros 0.4, collecting functions 0.4, types 0.3.
Code generation is no longer the cost: the size of the crate is.

## Linking and wasm-bindgen

- wasm-ld takes 0.5 s on the 117 MB module. No linker option was tried; there is
  too little to win.
- `strip = "symbols"` halves the module (115 to 56 MB) and takes wasm-bindgen
  from 3.4 to 2.5 s. Removing names in wasm-bindgen instead saves 0.1 s.
- wasm-bindgen's time is spread over reading, walking and writing every
  function, already on several threads. There is no single slow step.
- Chrome compiles the modules in 0.13 to 0.5 s from local disk, up to 206 MB.
  The bigger quick module costs nothing noticeable.

## The shipped build

Measured further, in the hub and in fights, and decided in [ADR 0217](../decisions/0217-the-shipped-builds-settings.md) (proposed).

| Option | cold | after an edit | Size MB | gzip MB | Frame ms |
|---|---|---|---|---|---|
| `web` today | 116 | 32 | 46.7 | 10.3 | 4.13 |
| `lto = false` (1) | 117 | 32 | 46.7 | 10.3 | same build in effect |
| `-Zthreads=8` | 111 | 26 | 46.7 | 10.3 | not measured |
| opt-level 2 | 126 | 35 | 57.3 | 12.6 | not measured |
| opt-level 3 | 125 | 34 | 56.6 | 12.6 | 3.26 |
| dependencies 3, ours s | not measured | 30 | 55.3 | 12.3 | not measured |
| `codegen-units = 1` | 210 | 103 | 37.4 | 8.7 | 3.90 |
| real thin LTO (cdylib only) | 130 | 65 | 48.4 | 10.5 | 3.54 |

"After an edit" is one client and one leaf edit, except for `web` and real thin
LTO, which have more takes.

**Why LTO is off.** `crate-type = ["cdylib", "rlib"]` makes Cargo leave out
`-C lto`: `cargo build -v` shows none for `arena-client`, and `lto = false`
gives the same time and size. Building with `cargo rustc --crate-type cdylib`,
or from a thin cdylib crate over an rlib client, turns it on.

**Where 32 s go** (`-Ztime-passes`; steps overlap): checking 5, collecting
functions 4.7, metadata about 1.3, writing LLVM IR 4.4 on one thread, LLVM and
its thin LTO inside the crate 13, link 0.7.

**wasm-opt** 134 on today's `web` output, frame time not measured:

| Level | Time s | Size MB | gzip MB |
|---|---|---|---|
| none | 0 | 46.7 | 10.3 |
| -O1 | 7.5 | 41.8 | 10.0 |
| -Os | 25 | 39.9 | 10.7 |
| -O2 | 21 | 40.5 | 10.8 |
| -O3 | 30 | 40.4 | 10.8 |

The higher levels make the download larger, not smaller.

## Parallel frontend

`RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zthreads=N` on 1.99.1.

| | 1 thread | 4 | 8 |
|---|---|---|---|
| quick, cold | 102 | 96 | 95 |
| quick, client / leaf / sim edit | 3.8 / 3.4 / 5.5 | 3.8 / 3.3 / 5.4 | 3.9 / 3.3 / 5.4 |
| shipped, after an edit | 32 | not measured | 26 |
| `cargo check`, cold | 57.5 | not measured | 49.0 |
| `cargo check`, client / sim edit | 1.5 / 2.3 | not measured | 1.6 / 2.2 |
| Clippy, our crates only, cold | 9.4 | not measured | 4.3 |
| Clippy, client / sim edit | 1.9 / 2.9 | not measured | 1.9 / 2.8 |

Nightly uses two threads by default since 2026-11-14; stable does not
([Rust blog](https://blog.rust-lang.org/2026/11/16/enabling-parallel-frontend-on-nightly/)).
The post names the known problems: messages in changing order, now and then a
binary that cannot be reproduced, more memory. `RUSTC_BOOTSTRAP` also opens
every unstable feature on a stable compiler. **Not recommended now**: the quick
loop gains nothing. It could halve a cold Clippy run.

## Native tests

`cargo test -p arena-client --lib --no-run`, seconds.

| | client edit | sim edit |
|---|---|---|
| today | 3.5 | 6.8 |
| `profile.dev` `lto = "off"` | 3.5 to 4.0 | 5.9 |
| the same, our crates at opt-level 0 | 3.7 | 4.8 |
| `lto = "off"` + `bevy/dynamic_linking` | 3.2 | 5.4 |
| nightly 2026-12-26, `lto = "off"` | 3.2 | 5.5 |
| the same + Cranelift for the client and arena-sim | 3.6 | 4.4 |

- `lto = "off"` in `[profile.dev]` is worth taking: 0.9 s per simulation edit.
  Without it, every crate runs thin LTO over its own units.
- Cranelift only matches opt-level 0 and needs nightly. Bevy's
  [setup page](https://bevy.org/learn/quick-start/getting-started/setup/) says it
  does not work for wasm. Dropped.
- Dynamic linking saves 0.3 to 0.5 s. Only building was timed; the tests were not run.
- Linux linkers, from sources only: Rust uses lld by default on x86-64 Linux
  [since 1.90](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable).
  [mold's own figures](https://raw.githubusercontent.com/rui314/mold/v3.0.0/README.md)
  put it at 4.9 times lld and 1.9 times wild;
  [wild](https://raw.githubusercontent.com/wild-linker/wild/main/README.md) has no
  incremental linking yet. None of them links wasm.

## Hot patching

Made a tool since: [ADR 0216](../decisions/0216-rust-code-taken-while-the-game-runs.md).

Bevy 0.20.1 has a `hotpatching` feature built on Dioxus's `subsecond`. From the
sources:

- `bevy_app` 0.20.1 `src/hotpatch.rs`: systems and observers call through a jump
  table and refresh when a patch arrives. Only the *connection* to the tool is
  left out on wasm (`#[cfg(not(target_family = "wasm"))] connect_subsecond()`).
- `subsecond` 0.7.10 has a full wasm path: fetch the patch, grow memory and the
  function table, instantiate, switch over.
- `dioxus-cli` (`dx`) recompiles the changed workspace crates and links only
  those into a side module.

**Small proof** (two crates, Bevy without rendering): a changed function in the
library crate was live in 1.3 s the first time and 0.45 s the second. The
resource counting frames kept counting.

**The real client**: `follow_setting` in `field_of_view.rs` was edited three
times while the practice match ran. Pictures showed the camera change each time
and the match clock running on. With dx 0.7.12 the two edits timed cleanly took
4.1 and 4.5 s: about 3.4 s is rustc on the client, 0.4 the tip crate, 0.15 the
link. The first patch after a start takes about 38 s, because patches are
position-independent code with their own incremental cache.

What the scratch copy needed:

1. `arena-client` as `rlib` only, and a small binary crate whose `main` calls
   `connect()` and `run()`. dx files a crate that is also a `cdylib` under the
   wrong name and then cannot patch it.
2. That binary in a workspace without `arena-proclab`. dx tries to rebuild every
   crate that depends on the client, and fails on one it never built.
3. A feature that turns on `bevy/hotpatching` and leaves out
   `wasm_bindgen(start)`.
4. About 20 lines for the connection Bevy leaves out: open
   `ws://<host>/_dioxus?build_id=0`, read `DevserverMsg::HotReload`, call
   `subsecond::apply_patch`. It needs one `unsafe` call, which our lints forbid.
5. A profile inheriting `dev` with `opt-level = "s"`, `lto = "off"` and
   `debug = false`, dependencies at 3 without debug assertions, and
   `debug-assertions = true` for `subsecond`, which does nothing without them.
   With opt-level 1 and the default LTO the client step took 10 s instead of 3.
6. In the page, before the engine loads, a stand-in for functions the patch
   imports but the game no longer has (`wbg_cast … breaks_if_inlined`):

   ```js
   const real = WebAssembly.instantiate;
   WebAssembly.instantiate = (m, i) => {
     if (m instanceof WebAssembly.Module && i?.env)
       for (const x of WebAssembly.Module.imports(m))
         if (x.kind === "function" && !(x.name in (i[x.module] ??= {})))
           i[x.module][x.name] = () => { throw Error(`not in the running game: ${x.name}`); };
     return real(m, i);
   };
   ```

7. Our page served from dx's output folder, its engine module replaced by one
   that imports dx's script and waits for `__dx_mainWasm`.

Use dx 0.7.12 (MIT or Apache-2.0, checksum published with the release), not
0.7.10: the older one does not know Rust's new symbol names and reserves too
little of the function table, and both had to be worked around. dx looks for
esbuild 0.27.3 and sends telemetry unless told not to
(`dx config set disable-telemetry true`).

**Limits.** By the documentation, a changed struct layout can crash the running
game, a new static starts at its first value, and thread-locals in the binary
crate reset. Setup that already ran is not run again. Each patch of the real
client added about 20 MB of memory. Only one system was edited: spells,
`arena-sim`, observers, long sessions and the WebGL2 build are untested.

## Not done

- The effect of the new profile on the PC and the helper machines.
- Frame times in a fight, in the hub, or under WebGL2.
- `opt-level = "z"`, fat LTO, and wasm-ld options.
