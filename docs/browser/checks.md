# Browser: checks, manual review and measuring

## Fast automated verification

Assigned action buttons use a subtle red tint for defeated targets, round completion, out-of-range targets or blocked line of sight. With no target selected, buttons stay neutral. Other unavailable states tint grey, including recharge and any future resource rejection reported by the engine; resource costs are not implemented today. Empty slots stay neutral. Keybinding labels and cooldown overlays remain visible. Human rendered review of these tints is pending.

```sh
npm test
npm run test:watch
cargo test -p arena-sim --locked
```

`npm test` runs the original Node input suite plus Vitest domain/DOM/runtime tests after `npm ci`, without a browser, server, assets, renderer or WASM build. `npm run test:input` remains Node-only with no npm install. Tests cover physical chords, alternate holds/modifier release, repeats, conflicts, capture/quick-bind isolation, typing, focus selection, atomic slots, bounds, profile operations/import, malformed/future storage, dialogs/focus, errors and settings. The original mouse/cursor and positional Rust input contract regressions remain intact. DOM tests do not implement browser layout. Rust tests validate combat and presentation contracts.

For the complete code checks and a browser build:

```sh
./scripts/check.sh
cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked -- -D warnings
CARGO_TARGET_DIR=target/webgpu cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked --no-default-features --features webgpu -- -D warnings
./scripts/build-web.sh
cargo run -p arena-headless
```

The `CI` workflow runs the Rust rules, protocol, server, bot and headless tests, lints and formatting (required check `rust`), and installs pinned npm packages to check frontend typechecking, lint, formatting, input/domain/DOM tests and a frontend production build (required check `browser`). Neither compiles Bevy/WASM or installs a browser. See [ADR 0007](../decisions/0007-react-combat-ui.md).

The separate `Full client build` workflow checks changed files on every PR and main push. Changes to Rust crates, Cargo manifests/locks, the Rust toolchain, `.cargo` configuration, assets, workflow files, the files client tests read, or scripts other than the offline tools listed in `scripts/client-build-needed.sh` trigger workspace and WASM Clippy, the client tests, and the web build, uploading `browser-build`. Other changes skip those expensive jobs; the Python tool tests always run. The required `client-build` check passes only when every part succeeds or change detection confirms the builds are not needed; detection failures block it too. It does not install or launch a browser.

After a merge, main skips what the pull request already passed on exactly the same files, and runs in full every night ([ADR 0211](../decisions/0211-side-by-side-checks.md), proposed).

Before release, or to check any branch on demand, run the complete local checks above or dispatch both `gh workflow run ci.yml --ref YOUR_BRANCH` and `gh workflow run client-build.yml --ref YOUR_BRANCH`, which always run in full. A successful `client-build` check on an unrelated change means compilation was intentionally skipped, not observed to pass. Record human review separately. See [ADR 0006](../decisions/0006-selective-client-builds.md).

## Manual E2E acceptance

E2E testing is a human review step, not an automated development or CI gate. Build, run `npm run serve`, and review these scenarios in the intended browser:

**Revised UI review status (2026-11-08): verified and approved by the user**, including all earlier pending UI revisions. Earlier failed feedback remains implementation history, not the current acceptance status. See [human review record](../UI-REVIEW.md) and [implementation verification](../../planning/REACT-UI-VERIFICATION.md). Browser/device and individual console results were not supplied.

Record browser/device, scenarios, console errors, and actual review status in the PR when known. Unit tests and a successful build do not establish DOM wiring, pointer-lock permissions, GPU rendering, ray picking, or browser compatibility. Current human UI approval is recorded above; future rendering/input changes still require human review.

## Optional Playwright diagnostics

The existing suite is retained for a person to invoke explicitly when useful; agents and CI should not run it automatically:

```sh
npm ci
npx playwright install --with-deps chromium
npm run test:browser
```

This command builds on an existing web build and starts its own static server. The default interaction viewport is 800×600 at normal density; the diagnostic scenario retains 1024×768. Use `ARENA_TEST_VIEWPORT=1024x768` for all scenarios at desktop dimensions. General control scenarios force the procedural character; character scenarios cover the optional asset separately. Artifacts and per-test timings stay in ignored `test-results/` and are not uploaded by CI. Keep one worker and tracing off for software-GPU diagnostics; use `ARENA_TRACE=1` only when a trace is useful. These runs are not hardware performance benchmarks.

On Linux, Playwright may require system libraries and sudo for `--with-deps`. Browser installation is optional for the normal unit-test loop. To opt into Firefox diagnostics, install its browser/runtime dependencies, then use `ARENA_TEST_FIREFOX=1 npm run test:browser -- --project=firefox`.

## Inspect and measure

**Frame-pacing correction (human review pending):** the overlay distinguishes **browser FPS** from **engine Hz**, with engine P99/Max and a cyan graph (browser intervals remain gold). The previous browser-only counter could show 240 FPS while the game actually updated around 60–100 Hz. The WASM client now keeps continuous Winit updates across ordinary canvas/HUD focus changes; native defaults, 30 Hz simulation, keyboard ownership and blur/hidden-tab input cancellation are unchanged. Engine Hz counts published engine frames, not GPU presentations. Reset samples clears both histories. Rebuild the complete client and compare movement/targeting in the production build. See [ADR 0027](../decisions/0027-browser-focus-frame-pacing.md) for observed evidence and limits.

With `?debug=1`, the default diagnostics panel is now a compact **FPS/frame-time overlay**, not the large JSON dump. It displays FPS averaged over the last second, P50/P95/**P99**, **Max**, and the number of intervals **over 33.3 ms** within the last 3600 samples. **Reset samples** starts a fresh measurement without resetting combat. The six-second graph preserves peaks in 50 ms buckets, with guides at 16.7/33.3 ms and a fixed 100 ms ceiling (larger spikes remain visible in Max). At very high FPS the sample capacity can retain less than six seconds. Overlay statistics refresh at most four times per second; hidden-tab gaps and startup frames are excluded. **Show engine snapshot** explicitly expands the old JSON view; leave it collapsed when investigating stutters. Admin panel → Zone → Diagnostics hides/shows the panel, with or without `?debug`. Browser intervals cannot identify CPU/GPU/simulation causes on their own; human rendered/performance review is pending. See [ADR 0026](../decisions/0026-frame-timing-overlay.md). The overlay also shows the renderer actually loaded (WebGPU or WebGL2; it always said WebGL2 before) and an **Entities · meshes · materials · images** row: if the frame rate falls over a session and a refresh restores it, compare that row at the start and once it is slow. The count that grows is what piles up (pending).

Open `/?debug=1` for the diagnostics panel and read-only `window.arenaDebug.state` and `.metrics`; toggle it through Admin panel → Zone → Diagnostics. State includes rules tick, integer positions, selection, cooldown, feedback and camera. `firstStateMs` measures initialization to the first snapshot, **not** the first GPU frame or a network benchmark. Frame percentiles are requestAnimationFrame intervals after warmup, not isolated GPU time. Optional diagnostics save browser version and transfer sizes.

The JavaScript shell-to-engine adapter exists to support this practice scene. No debug command injection or remote control endpoint is exposed. Remove or gate the bridge when designing public competitive sessions.

For an incremental build timing, change a small client detail and rerun the build script; it prints wall time and module size. Record the profile, machine, dependency cache, and what changed. Fresh dependency compilation, warmed no-change builds and real incremental edits are different measurements. Shipping bindings strip WASM debug names; use `ARENA_DEBUG_SYMBOLS=1 ./scripts/build-web.sh` to retain them for readable crash stacks at the cost of download size.

The mouse adapter tracks `mousedown`/`mouseup` because `pointerdown` fires only on the first button press in a chord ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Element/mousedown_event)). Cursor capture uses the [Pointer Lock API](https://developer.mozilla.org/en-US/docs/Web/API/Pointer_Lock_API); zero-button recentering events are ignored instead of being treated as drags.

## Historical browser test timing

The previous E2E runtime investigation and rejected optimization experiments are recorded in [browser-test-runtime.md](../research/browser-test-runtime.md). Those rendered timings predate the unit-first policy and do not describe the current CI gates.

## Model-focus approval — 2026-11-08

The user approved the completed model right-click focus change, including shared model-click picking. This supersedes pending model-focus review statements above. See [review record](../ui-review/2026-11.md#subsequent-changes); browser/device and individual console results were not supplied.
