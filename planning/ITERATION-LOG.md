# Autonomous Iteration Log

Append-only record of iterations run via `.agents/skills/iterate-game/SKILL.md`.
Each fresh agent session reads `## Codebase Patterns` and the latest entries here
before editing code so context compounds on disk instead of decaying in long chats.

## Codebase Patterns

Reusable repo invariants, canonical helpers, and CI traps promoted across iterations:

- **The world server (renamed 2026-11-28):** the match and hub server is `crates/arena-world` (`-p arena-world`, library `arena_world`, binaries `arena-world` and `arena-door`); older entries below say `arena-server`.
- **Protocol bumps reach the page:** the page encodes `Hello` itself (`PROTOCOL_VERSION` in `web/src/domain/network.ts`, golden bytes in `tests/domain/network.test.ts`); bump it with `arena_protocol::PROTOCOL_VERSION` and its pinned frames (`the_wire_layout_is_pinned`), or every browser join is refused as a version mismatch while all Rust tests pass. A new `ServerMessage` variant also needs the exhaustive fuzz match in `crates/arena-protocol/src/tests.rs` and the bots' match arms.
- **Combat data (ADR 0092):** every combat number lives in `assets/data/` (`combat.toml`, `classes/<class>.toml`), parsed and validated by `arena_sim::data` and embedded with `include_str!`; read values from `CombatData`, never add literals. Tests of rules load the frozen fixture in `crates/arena-sim/tests/fixtures/`, never the shipped files, so retuning never breaks a test.
- **Spell tables are generated (ADR 0093):** `web/src/generated/spells.{js,d.ts}` come from `assets/data` via `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`; the same test fails in `check.sh` when they are stale. After any change to `assets/data`, regenerate. Spell indices follow class order then ability order, so reordering changes the data version and the client refuses a server with other data (`Welcome.data`).
- **Frame budget (ADR 0100):** the worst-case hub snapshot (44 fighters × 33-ability kits, all DR kinds, 256 events) is about 16.6 KB, so `MAX_SERVER_FRAME` is 32 KiB and the server drops and counts (`frames_oversized_total`) any frame over it; `the_largest_world_snapshot_fits_a_frame` must keep passing when per-fighter state grows.
- **Simulation purity:** `arena-sim` must stay pure, fixed-tick, integer-based, and deterministic (no graphics, OS clocks, network I/O, or runtime LLM calls).
- **Focus-policy tests:** widgets that close on blur inside windows that do not own the keyboard must be tested with `installInput` and `userEvent` (real focus); `fireEvent` never moves focus, so the focus policy handing keys back to the game goes unseen.
- **Radix trigger stacking:** `Tooltip.Trigger asChild` overrides its child's `data-state`; put tooltips inside tab/toggle triggers, never around them, or the active style disappears (tests on `aria-selected` still pass, so assert `data-state` too).
- **No transforms on overlay containers:** a `transform` on an ancestor becomes the containing block of `position: fixed` descendants (menus, popovers), which then open off screen; center overlays with flexbox, and pin it with a stylesheet test since jsdom has no layout.
- **Static web pages:** `web/public/` is generated and gitignored (`scripts/build-web.sh`); add tracked pages such as `web/privacy.html` as Vite `rollupOptions.input` entries. `vite.config.ts` is type-checked without Node types, so it cannot import `node:*`.
- **CI `browser` vs `scripts/check.sh`:** `./scripts/check.sh` checks `typecheck`, `lint`, `format:check`, and `npm test`, while `.github/workflows/ci.yml`'s `browser` job also runs `npm run build`. Run `.agents/skills/iterate-game/scripts/run-critics.sh --auto` (or `--web-build`) whenever `web/` changes.
- **CI `client-build` trigger:** `.github/workflows/client-build.yml` runs full native + WASM builds only when `crates/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain*`, `.cargo/**`, `assets/**`, `scripts/**`, or `.github/workflows/**` change; doc/skill/planning-only PRs skip them cleanly.
- **Python unit tests in `check.sh`:** `./scripts/check.sh` automatically runs `python3 -m unittest discover -s tests/unit -p 'test_*.py'`, so Python harness/hook tests belong in `tests/unit/test_*.py`.
- **Closed color palette:** Non-VFX colors must come from `docs/palette.json` and pass `node scripts/palette.mjs --check`. The literal check flags `#` plus 3–8 hex digits anywhere in `web/src`, comments included, so write handles as `Name#number`, not `Name#1234`.
- **Canonical state hashing:** Always reuse `Arena::hash_state` instead of duplicating state-hash logic in `arena-client`.
- **Canonical fighter validation & prediction boundaries:** Reuse `Combatant::is_valid(roster_len)` across `Arena::restore` and `ServerMessage::decode`, and strip non-predicted combat state (`active_cast`) inside `Predictor::reconcile` so local movement replay never triggers phantom cast completions, kills, or movement freezes.
- **Wire & snapshot boundaries:** Validate protocol limits at decode time (for example, `Welcome.round_ticks` in `1..=MAX_ROUND_TICKS`, `Welcome` team/seat/tick-rate bounds, `Snapshot` even `2..=MAX_FIGHTERS` roster and event actor/result bounds), use saturating tick/cooldown math near `u64::MAX`, and validate JS bridge integers with `Number.isSafeInteger` in `adaptSnapshot`.
- **WebSocket control-frame rate limiting:** Count WebSocket control `Ping`/`Pong` frames against `RateWindow` both before and after `Hello` on `/play` and `/api/queue` so control-frame floods cannot bypass ingress rate limits.
- **Shared bot policy & combat telemetry:** Reuse `arena_headless::policy::{Rng, decide}` and `arena_headless::telemetry::{OutcomeSummary, DurationSummary, CombatMetrics}` across `arena-headless` and `arena-bot`, record server running-tick compute time 1-to-1 with `arena_ticks_total` via `Metrics::record_running_tick` (keeping `tick_max_us` cache-line isolated), and track per-tick public event recording separately from hash presence so empty-events reconnect `attach()` snapshots never drop combat events.
- **Netcode measurement accuracy (`arena-bot` & `arena-protocol`):** Compute steady-state active-combat snapshot bitrates against active stream player-seconds (`snapshots_30hz / tick_rate`) rather than wall-clock `players * seconds` (which includes waiting/linger/reconnect idle gaps), and account for `arena-sim::casting`'s validation order (`resolve_target` → `Cooldown`/`GlobalCooldown` → `check_target_geometry`) and post-Phase-4c `Hit` events so in-flight cooldown spam never dilutes targeting-fairness denominators and killing blows never register as target-dead disagreements.
- **Bounded lag-comp & adaptive interp boundaries:** Keep `Arena`'s inline `PositionHistory` (`MAX_LAG_COMP_TICKS = 6`) outside `Arena::state_hash` and `PartialEq` (preserving `Arena::restore == original`), require simultaneous range+LoS at the same historical tick on cast starts only (keeping target liveness and Phase 4a completions strictly present-tick), enforce server-side monotonic `max_view_tick` clamped to `<= post_tick`, and gate `InterpDelay::observe_underrun` and `last_view_tick` updates on `Phase::Playing` + tick-rewind resets.
- **End-of-match scoreboard & rematch clearing:** Place seat-independent final totals (`Snapshot.scoreboard`, excluded from `Arena::state_hash`) between `fighters` and `events` so `EncodedSnapshotBody` encodes it once per tick; credit killing blows from pre-tick health against ordered `Hit` events (1 KB per death), preserve per-seat scores across disconnects/reconnects, and clear `arena-client`'s snapshot buffer on any `Welcome` arriving after `newest.result.is_some()` so finished scoreboards never bleed across same-seat rematches.
- **Top-center HUD stacking & exclusive UI suppression:** Coordinate centered top overlays across three non-overlapping tiers (`RoundClock` at `12px`, `CombatErrors` at `max(50px, 7%)`, mutually exclusive `MatchStatus` / `.round-result` at `max(84px, 12%)`) with shared `isQueueBarVisible` `below-queue` offsets (`108px` / `146px` / `180px`) so 800×600 viewports and 3-line `"requeued"` `QueueBar` states never collide; suppress non-modal combat HUD widgets during exclusive modes (`layout`, `quick`, `capture`, `menu`, `settings`, fatal `error`) and gate `MatchStatus` outcome retention on `status.phase` (`!= null && != "connecting"`) so fast rematches never leak prior outcomes.
- **Post-match scoreboard modal & fast-rematch lifecycle (`web/src/state/scoreboard.ts`):** Centralize capture/clear/dismiss logic in `syncPostMatchScoreboard(snapshot, linkState)` (used by both `start.ts` and `<Scoreboard />`), clearing on `connecting`/`waiting`/`playing` and only capturing when `status.phase === "finished"` or `MatchOver` so stale Match 1 finished snapshots never pop back up during Match 2's `waiting` window; close transient combat modals/editors (`setPanel(null)`, `pendingBinding`, `customizing`) whenever the scoreboard opens or `returnToHome()` runs.
- **Per-fighter kits & appearance relay (`PROTOCOL_VERSION = 6`):** Share kit GLBs and `AnimationGraph`s via `character::KitCache` and deduplicate overridden `StandardMaterial`s per `(KitInstance, GltfMaterialName)` storing the original base material alongside the handle; protect both `Welcome` (variant 0) and `Appearances` (variant 4) from `MAX_QUEUED` eviction in `web/src/runtime/network.ts` and clear `remoteAppearances` synchronously on `end()` and new socket generations.
- **Private custom lobbies & top-bar coordination:** Keep custom lobby state inside `Matchmaker` (`matchmaker_custom.rs`) sharing `/api/queue`'s `OpenPerAddress` + `RateWindow` and enforcing `door.creations` per-address rate limiting on `start_lobby`; coordinate top-center `.below-queue` spacing across `QueueBar`, `RoundClock`, `MatchStatus`, `CombatErrors`, and `Scoreboard` through the single canonical `useQueueBarVisible()` hook (suppressing the minimized lobby pill behind `Scoreboard` and active matches).
- **Live spectating & anti-ghosting boundaries (`PROTOCOL_VERSION = 7`, ADR 0050):** Separate player and watch-only credentials structurally via signed `ticket::Role::{Player { seat }, Spectator}` (`allow_spectators` enforced in both front door and match server); always drain `spectator_queue` in both `tick()` and `tick_encoded()` even when temporarily empty (and flush due frames before `Phase::Finished` close so `linger == 0` never drops the final scoreboard); refuse `Phase::Finished` spectator attachments unless a queued or finished snapshot exists; share one serialized `Arc<[u8]>` (`Bytes::from_owner`) across all spectators per tick; clear incompatible combat UI modes (`spellbook`/`layout`/`quick`) when entering spectating and hold `result[14]` while `Space` is active in free-cam without changing seated-player edge-triggered jumping.
- **Server/door logs & metrics (ADR 0054):** Log with `tracing` events carrying explicit `match_id = %logging::MatchId(id)`, `seat`, `conn_id`, `error_code` fields (never wrap the 30 Hz match task in a span), never log tickets/links/keys (`tests/logging.rs` captures a door-issued match with `--debug-json` and fails on any leak; wire payloads go under `payload`, not `message`, which collides with the event text in JSON), and add latency distributions with the lock-free `metrics::Histogram<N>` (`&'static` bounds, inclusive `le`) instead of new max/total pairs.
- **Control-plane traces (ADR 0054 Phase 2):** Create spans only with `crate::control_span!` (records `trace_id`/`span_id` for log↔trace links) on control-plane steps; give long-lived spans (`match`, `queue.search`) an explicit `parent: None`, use them only as parents (never `enter()` them across ticks or `.await`s), end every per-connection span on all exit paths (including `Closed::Replaced`, which sends no `Gone`), report anomalies through `anomaly::SharedThrottle` statics, and keep `logging::init` before the Tokio runtime (the OTLP HTTP client blocks).

## Entry Template

See [.agents/skills/iterate-game/references/pr-and-log-templates.md](../.agents/skills/iterate-game/references/pr-and-log-templates.md).

---

## 2026-11-21 — Autonomous iteration skill & safety harness
- **Branch / Commit:** `auto/iterate-game-skill`
- **Base / PR:** `main` (base of stacked PR with `auto/round-clock`)
- **Lane:** A (machine-verified tooling / harness)
- **Task:** Established and hardened `.agents/skills/iterate-game/` (progressive-disclosure `SKILL.md`, `references/review-rubric.md`, `references/pr-and-log-templates.md`, `scripts/orient.sh`, `scripts/run-critics.sh`), `.agents/hooks/` (`guard-commands.py`, `stop-check.py`), `tests/unit/test_agent_hooks.py`, `planning/BACKLOG.md`, `planning/ITERATION-LOG.md`, and `docs/research/autonomous-iteration-skills.md` based on proven public GitHub agent skills.
- **Checks Observed:**
  - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, Rust workspace tests + 147 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests including 13 hook test methods, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 32 Vitest files / 242 tests).
  - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
  - `python3 scripts/test-client-build-needed.py`: pass (5 tests).
  - `.agents/skills/iterate-game/scripts/orient.sh` & `bash -n`: pass.
- **Fresh-Eyes Review:** Addressed all Critical and Important findings from read-only two-stage review: replaced regex-based `git push`/`reset`/`clean` guards in `guard-commands.py` with full shell/token parsing (blocking global `-C`/`-c`, subshells, comments with quotes, `/usr/bin/git`, `-S -n`/`-u -n`, `gh pr -R ... merge --admin=true`, and URL-remote pushes on `main`, while eliminating false positives on `auto/main-menu` and commit messages); updated `stop-check.py` to resolve repo root via `git rev-parse --show-toplevel` and use `-uall -z` NUL records for subdirs/spaces/untracked dirs; aligned `run-critics.sh --auto` path triggers with `ci.yml` and `scripts/client-build-needed.sh` with strict `--base` validation and SIGPIPE-safe here-strings; expanded `tests/unit/test_agent_hooks.py` regression coverage.
- **Learnings:** Putting literal merge-conflict markers inside a unit-test file trips `stop-check.py`; construct test fixtures programmatically and match conflict markers at line starts (`^<{7} |^>{7} `) to avoid false positives on Setext markdown headings.
- **Next Recommended Slice:** Pick the top Lane A item in `planning/BACKLOG.md` (**Round clock & time-limit result**) or run a Critic Audit pass.

## 2026-11-21 — Authoritative round clock & time-limit draw result (Lane A)
- **Branch / Commit:** `auto/round-clock` (`c6ddc7a`)
- **Base / PR:** `auto/iterate-game-skill` (stacked PR on top of `auto/iterate-game-skill`)
- **Lane:** A (machine-verified)
- **Task:** [round-clock](issues/round-clock.md) — Lane A slice from [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-sim`: added `RoundResult::TimeLimitDraw` + `is_draw()`, explicit per-round tick limits (`with_round_limit` / `set_round_limit` bounded to `1..=MAX_ROUND_TICKS`), `max_round_ticks()` / `remaining_ticks()`, distinct `state_hash` encoding (`[2, 1]`), and saturating tick/cooldown arithmetic near `u64::MAX`.
  - `arena-protocol` (bumped to `PROTOCOL_VERSION = 2`, `RULES_VERSION = 3`): added `Welcome.round_ticks` (decode-validated to `1..=MAX_ROUND_TICKS`), `WireResult::TimeLimitDraw`, `Predictor::set_round_limit`, and updated `docs/PROTOCOL.md` + Rust/TS golden frames.
  - `arena-server` & `arena-bot`: added `Config.round_ticks` (validated at `start()`), CLI `--round-seconds` (`1..=1200`), `arena_matches_finished_total{result=...}` Prometheus metrics, session + live WebSocket time-limit draw tests, and strict `arena-bot::bot::result_matches` verification across wins, mutual-KO draws, and time-limit draws.
  - `arena-client` & `web`: removed duplicate `snapshot_state_hash` in favor of `Arena::hash_state`, translated `View.result` into local team parity, exposed `maxRoundTicks` / `tickRate` / `roundResult` on engine snapshots with `adaptSnapshot` validation, and added pure TS helpers in `web/src/domain/round-clock.ts` (`remainingRoundSeconds`, `formatRoundClock`, `isRoundClockWarning`, `roundResultLabel`).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/iterate-game-skill` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, all workspace Rust tests + 147 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 33 Vitest files / 247 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1143 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, clean SIGTERM drain).
    - `npm run build`: pass (358 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched).
- **Fresh-Eyes Review:** Addressed all 7 findings (3 moderate, 4 minor) from read-only review: preserved `TimeLimitDraw` feedback across subsequent local practice ticks, wired `Predictor::set_round_limit` across custom round limits with a boundary test, moved `round_ticks` off `session::Limits` onto `Config` with startup validation, saturated attack cooldown addition at `u64::MAX`, tightened `adaptSnapshot` to `Number.isSafeInteger` + `needsImmediateDelivery` on `maxRoundTicks`, updated `OverLimit` docs, and added client `Session::receive` negative tests for invalid `Welcome.round_ticks`.
- **Learnings:** Promoted `Arena::hash_state` reuse and protocol/bridge boundary validation patterns into `## Codebase Patterns`.
- **Next Recommended Slice:** Either the Lane B follow-up (**Round clock HUD timer & time-limit result banner**) or the next Lane A item (**Server-authoritative casting, cooldowns, resources & interrupts**).

## 2026-11-21 — Server-authoritative casting, cooldowns, resources & interrupts (Lane A)
- **Branch / Commit:** `auto/server-casting-resources`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** [server-casting-resources](issues/server-casting-resources.md) — Lane A slice from [planning/BACKLOG.md](BACKLOG.md), documented in [ADR 0048](../docs/decisions/0048-server-authoritative-casting-and-resources.md)
- **Changes:**
  - `arena-sim`: compiled and unit-tested `casting`, `combat_state`, `talents`, `spells`, `classes`, and `specs`; removed the duplicate `TICKS_PER_SECOND` from `spells.rs`; replaced `HashMap` with deterministic `BTreeMap` in `combat_state.rs` and `casting.rs`; defined a 4-spell kit (`Pulse`, `RiftBolt`, `Quell`, `Mend`) with `MAX_RESOURCE = 100` and deterministic passive regen (`+1` every 3 ticks); integrated casting, starter-haste GCD (29 ticks via `formulas::calculate_gcd_ticks`), per-spell cooldowns, off-GCD interrupts + 60-tick lockout, movement/cancel fake-casting, healing (`effects::apply_heal`), and completion-tick range/LoS/target-life re-checks into `Arena::advance`'s order-independent phased resolution; expanded `Combatant` (kept `Copy` with canonical `Combatant::is_valid`) and `Arena::hash_state`.
  - `arena-protocol` (bumped to `PROTOCOL_VERSION = 3`, `RULES_VERSION = 4`): replaced `InputFrame.attack` with `WireAction` (`None` / `Cast` / `CancelCast`), extended `FighterState` with resource/GCD/lockout/cooldowns/active_cast, added `CastStarted` / `CastCompleted` / `CastInterrupted` / `Healed` events and new rejections, enforced strict decode validation via `Combatant::is_valid`, stripped `active_cast` in `Predictor::reconcile` so casts are never client-predicted, and updated `docs/PROTOCOL.md` + Rust/TS golden frames.
  - `arena-server` & `arena-bot`: updated session snapshot encoding and added session unit + live WebSocket E2E tests for timed casts, movement cancels, off-GCD interrupts, cast lockout, per-seat `Silenced` rejections, and reconnect preservation; upgraded `arena-bot` AI to cast `RiftBolt` and interrupt casting enemies with `Quell`.
  - `arena-client` & `web`: translated cast/interrupt/heal events and local cast targets in `network.rs`, kept combat fields server-owned when merging movement prediction in `network_receive`, updated `character_animation.rs` to detect Pulse cooldown edges, published authoritative `maxResource`, `resource`, `gcdRemaining`, `lockoutRemaining`, and `cast` on engine snapshots with strict `adaptSnapshot` validation, and added pure TS helpers in `web/src/domain/casting.ts`; queued HUD cast bars and real resource meters in `planning/BACKLOG.md` under Lane B.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 168 workspace Rust tests + 148 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 34 Vitest files / 250 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1143 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 498 ticks, 0 overruns, slowest tick 50 µs, clean drain).
    - `npm run build`: pass (359 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched).
- **Fresh-Eyes Review:** Addressed all 3 Important and 4 Minor findings from read-only two-stage review: stripped `active_cast` inside `Predictor::reconcile` (with regression test) so local movement prediction can never trigger phantom cast completions/kills/movement freezes; extracted shared `Combatant::is_valid` across `arena-sim` and `arena-protocol` and restricted `CastStarted` / `isValidActiveCast` to timed spells; deferred Phase 4a completion effect queuing until `still_casting_after_4a` is finalized; added 4 combat boundary tests (lethal damage + simultaneous heal, target death mid-cast, same-tick cast start + Quell whiff, zero-vector move vs jump/airborne cast rules); fixed `arena-bot` comment and `i64` coordinate widening; updated `docs/PROTOCOL.md` wording; queued Lane B HUD follow-up in `planning/BACKLOG.md`.
- **Learnings:** Promoted canonical `Combatant::is_valid` reuse and stripping non-predicted `active_cast` state in `Predictor::reconcile` into `## Codebase Patterns`.
- **Playtest Follow-Up (2026-11-21 — Combat Readability & Bot Pacing on `auto/server-casting-resources`):**
  - Diagnosed user-reported perceived freeze/burst in 2v2 bot matches using live `/metrics` (`0` tick overruns, `133 µs` max tick, `0` dropped frames, `29.8–30.0` ticks/s pacing): the cause was zero visual feedback for timed casts/lockouts combined with all 3 bots freezing in lockstep at `12 m` to cast 1.5 s `RiftBolt`, freezing at `< 4.8 m` during cooldowns/2 s lockouts, and single-bolt `Practice.zap` overwriting concurrent hits.
  - Updated `crates/arena-bot/src/bot.rs` to stagger `RiftBolt` starts (`rng.unit() < 0.08`), strafe/orbit at close range instead of standing frozen during GCDs/cooldowns/lockouts, and keep moving while interrupting with off-GCD `Quell`.
  - Added raised-arms procedural channeling pose in `crates/arena-client/src/animation.rs`, authored `Clip::Cast` channeling playback in `crates/arena-client/src/character_animation.rs`, bounded multi-bolt lightning rendering (`MAX_ZAPS = 12`) in `crates/arena-client/src/lightning.rs`, and accurate damage-aware hit feedback in `crates/arena-client/src/lib.rs`.
  - Wired live authoritative resources, unit-frame cast bars + `"Locked out"` badges (`UnitFrame.tsx`), overhead nameplate cast bars + `"Locked"` tags (`Nameplates.tsx`), and immediate HUD delivery on target/roster cast & lockout transitions (`snapshot.ts`); appended `pending human review` entry to `docs/UI-REVIEW.md`.
  - Wired all 4 arena spells (`1` Pulse, `2` Rift Bolt, `3` Quell, `4` Mend) end-to-end through `web/input.js`, `arena-client` (`lib.rs`, `network.rs` `input_action`, per-spell snapshot cooldowns/statuses, auto-self-cast Mend), the default action bar + Spellbook + per-spell cooldown animations, and additive profile migration in `schema.ts`.
  - Fixed bot in-flight cast self-cancels (`pending_cast_ack`) and added a 14-tick `Quell` reaction delay so cast bars and mid-cast interrupts are clearly legible in combat.
  - Fresh verification: `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (all Rust/Python/palette/Biome/tsc checks, 34 Vitest files / 252 tests, `arena-headless`, `server-smoke.sh` 1142 hash checks / 0 mismatches / 42 µs max tick, `npm run build`, `wasm32` clippy `-D warnings`) + `./scripts/build-web.sh` (55 static resources; no browser launched).
- **Next Recommended Slice:** Either the next Lane A item (**Netcode stress & exploit hardening**) or one of the queued Lane B HUD slices (**Round clock HUD timer** / **Multi-spell player action bar & keybinds**).

## 2026-11-21 — Netcode stress & exploit hardening (Lane A)
- **Branch / Commit:** `auto/netcode-hardening`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** [netcode-hardening](issues/netcode-hardening.md) — top Lane A slice from [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-protocol`: tightened `ServerMessage::decode` validation (`valid_welcome`, `valid_result`, `valid_snapshot`) to enforce `team_size` in `1..=MAX_TEAM`, `actor < 2 * team_size`, `tick_rate > 0`, even `2..=MAX_FIGHTERS` rosters, `WireResult::Won { team <= 1 }`, event actor indices `< count`, and timed-spell-only `CastInterrupted`, without changing the wire layout (`PROTOCOL_VERSION = 3`, `RULES_VERSION = 4`); added `MAX_FIGHTERS == MAX_TEAM * 2` compile-time guard, adversarial postcard varint/huge-length/discriminant tests, and a 24,000-round seeded dual client/server mutation fuzzer verifying canonical round-trip, `peek_hello_protocol`, `EncodedSnapshotBody`, JSON debug dump, and structural invariants.
  - `arena-server`: closed pre- and post-hello WebSocket control `Ping`/`Pong` rate-limit bypasses on both `/play` (`crates/arena-server/src/lib.rs`) and `/api/queue` (`crates/arena-server/src/door/queue.rs`), made `RateWindow::allow` saturating with edge-case unit tests, updated `docs/PROTOCOL.md`, and added live WebSocket tests for control-ping floods (on both `/play` and `/api/queue`), mid-match malformed-frame/invalid-intent/stale-seq isolation, and rapid double-reconnect seat takeovers with rejected old-socket inputs.
  - `arena-bot`: extended `Link` / `delay_line` with simulated TCP head-of-line packet-loss retransmit stalls (`--loss-pct`, `with_loss`) and relay clumping (`--clump-ms`, `with_clump`) while strictly preserving TCP order; wired browser-parity `Pacer` + `TickRate::observe_frame` batch handling into `bot::session` (with `--unpaced` opt-out); added `inputs_folded_total` / `inputs_starved_total` parsing and reporting; and expanded `tests/bot.rs` with 3v3 high-jitter, 2v2 TCP loss + relay clumping, and 2v2 aggressive reconnect + jitter + loss matrix tests.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 180 workspace Rust tests + 150 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 34 Vitest files / 254 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1141 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 496 ticks, 0 overruns, slowest tick 152 µs, 0 dropped frames, 0 overflows, 0 folded, clean drain).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
- **Fresh-Eyes Review:** Addressed all 3 Important and 4 Minor findings from read-only two-stage review: fixed `arena-bot` missed-tick pacing schedule to `now + step` so >1-tick stalls never double-fire back-to-back inputs; strengthened `rapid_double_reconnect_and_takeover_preserves_seat_and_rejects_old_socket_inputs` to actually send conflicting backward inputs from replaced sockets and assert `ack == 0` / unchanged `z`; strengthened `malformed_frames_and_invalid_intents_mid_match_isolate_offender_without_disrupting_peer` to assert `InvalidTarget`, peer rejection isolation, `inputs_stale >= 2`, and unchanged spawn position; added `RateWindow` saturating edge-case unit tests; replaced boolean `FirstError` in `door/queue.rs`; added saturating duration math + `--clump-ms <= 10000` validation; added `MAX_FIGHTERS` static assertion and full `Snapshot` invariant checks inside the fuzzer.
- **Learnings:** Promoted WebSocket control-frame (`Ping`/`Pong`) rate-limiting before and after `Hello` into `## Codebase Patterns`; queued the remaining measurement-gated candidates from `planning/issues/netcode-hardening.md` in `planning/BACKLOG.md`.
- **Next Recommended Slice:** **Headless combat telemetry** (next Lane A item in `planning/BACKLOG.md`) or **Round clock HUD timer & time-limit result banner** (top Lane B item).

## 2026-11-21 — Headless combat telemetry (Lane A)
- **Branch / Commit:** `auto/headless-combat-telemetry`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** Headless combat telemetry — top Lane A item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-headless`: added library crate modules (`policy`, `telemetry`, `runner`) with deterministic `xorshift64*` `Rng` and canonical bot combat `decide`, serde-serializable `HeadlessReport` (`schema_version = 1`, `OutcomeSummary`, `DurationSummary`, `CombatMetrics`, `TickComputeSummary` with nanosecond sampling and unclamped `max_ns`, and optional `MatchRecord` entries), and zero-network `run_matches` timing `Arena::advance` directly while folding deterministic `combined_state_hash`; extended `arena-headless` CLI with `--simulate`, `--matches`, `--team-size`, `--round-seconds` / `--round-ticks`, `--seed`, `--map`, `--per-match`, and `--json` while preserving exact backwards-compatible scripted 1D `Duel` behavior with no arguments.
  - `arena-server`: added `Metrics::tick_total_us` (`arena_tick_microseconds_total`) co-located on `_pad_ticks` (keeping read-mostly `tick_max_us` isolated) and `Metrics::record_running_tick`, wired in `crates/arena-server/src/lib.rs` so cumulative tick compute time matches `arena_ticks_total` (`Phase::Running`) 1-to-1 without inflating from `Waiting`/`Finished` ticks.
  - `arena-bot`: delegated `bot::decide` and `link::Rng` to canonical `arena_headless::policy::{decide, Rng}`; extended `Shared` to deduplicate public combat events and finished-match outcomes/durations per `match_id` (tracking `public_events_recorded` independently of hash presence so reconnect `attach()` snapshots never drop tick events, and ignoring evicted ticks); added reconnect-safe per-seat `WireEvent::Rejected` recording (`record_seat_rejections`); extended `Report` with `outcomes`, `round_duration`, and `combat`, and extended `ServerMetrics` / `parse_metrics` with `tick_microseconds_total`, `tick_mean_microseconds`, and `matches_finished_{won,draw,time_limit_draw}`; documented CLI telemetry flags in `docs/DEVELOPMENT.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 198 workspace Rust tests + 150 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 34 Vitest files / 254 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1141 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 495 ticks, 0 overruns, mean tick 12.7 µs, slowest tick 46 µs, 0 dropped frames, 0 overflows, 0 folded, clean drain).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
- **Fresh-Eyes Review:** Addressed all 3 Important and 4 Minor findings from read-only two-stage review: gated `arena_tick_microseconds_total` on `Phase::Running` via `Metrics::record_running_tick` and moved `tick_total_us` onto `_pad_ticks` to preserve `_pad_max_us` cache-line isolation; tracked `public_events_recorded` separately from hash presence in `arena-bot::Shared` so empty-events reconnect `attach()` snapshots never drop a tick's public events (with regression test + evicted-tick test); extracted and unit-tested `record_seat_rejections` and `load_map` + expanded CLI negative tests (`--map`, `--round-ticks > MAX_ROUND_TICKS`, reverse flag conflicts, non-numeric values); added unclamped `max_ns` in `TickTimings`, `min_s` in `DurationSummary`, overflow-safe `f64::from` subtraction in `policy::decide`, clearer `Display` formatting for `Report` and `HeadlessReport`, and `arena-bot --json` documentation.
- **Learnings:** Promoted shared `arena_headless` policy/telemetry reuse, 1-to-1 running-tick server timing, and reconnect-safe `attach()` event deduplication into `## Codebase Patterns`.
- **Next Recommended Slice:** **Netcode measurement follow-ups** (next Lane A item in `planning/BACKLOG.md`) or **Round clock HUD timer & time-limit result banner** (top Lane B item).

## 2026-11-21 — Netcode measurement follow-ups (Lane A)
- **Branch / Commit:** `auto/netcode-measurements`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** Netcode measurement follow-ups ([netcode-hardening](issues/netcode-hardening.md)) — top Lane A item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-protocol`: added offline/diagnostic lossless `delta` module (`SnapshotDelta`, `FieldChangeCounts`, `DeltaSize`, `full_snapshot_encoded_len`) with field-mask + timer/cast countdown-decay prediction and full `valid_snapshot` decode validation without changing `PROTOCOL_VERSION = 3` or `RULES_VERSION = 4`.
  - `arena-bot`: added browser-parity `ViewBuffer` + `--interp-delay-ms` (default 100 ms = 3 ticks) and `FairnessTracker` (`fairness.rs`) correlating targeted casts 1-to-1 with `Snapshot.ack` to measure un-diluted `OutOfRange` / `LineOfSight` / `InvalidTarget` disagreements and distance errors; added O(1)-memory online `BandwidthTracker` (`bandwidth.rs`) comparing steady-state active-combat 30 Hz full snapshots against lossless 30 Hz deltas (with/without `hash`) and event-preserving 20 Hz / 15 Hz decimation; upgraded `--server-pid` Linux `/proc` + `/metrics` profiling into `ServerProfile` (user/kernel/match-tick/non-tick-user CPU cores, peak RSS, threads, per-thread context switches, and µs/snapshot); added unit and live integration tests.
  - `docs` & `planning`: ran 17 release measurement scenarios (`taskset -c 0-7` server vs `8-15` bots) and published exact observed findings and decisions in [docs/research/netcode-measurements-2026-11-21.md](../docs/research/netcode-measurements-2026-11-21.md); cross-linked [docs/research/match-server-load.md](../docs/research/match-server-load.md), updated [docs/PROTOCOL.md](../docs/PROTOCOL.md), [docs/DEVELOPMENT.md](../docs/DEVELOPMENT.md), [planning/issues/netcode-hardening.md](issues/netcode-hardening.md), and [planning/BACKLOG.md](BACKLOG.md) (queuing **Bounded targeting lag compensation / adaptive interpolation delay**).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 209 workspace Rust tests + 150 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 34 Vitest files / 254 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,142 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 492 ticks, 0 overruns, mean tick 14.1 µs, slowest tick 116 µs, 0 dropped frames, 0 overflows, 0 folded, clean drain).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
- **Fresh-Eyes Review:** Addressed all 4 Important and 3 Minor findings from read-only two-stage review: switched `BandwidthStats::summarize` to active stream player-seconds (`snapshots_30hz / tick_rate`) so steady-state `kbit/s` matches `mean_bytes * 30 * 8 / 1000` exactly (and re-ran the three 25 s release bandwidth measurements to update docs with freshly observed figures); fixed `server_target_was_alive` to recognize killing-blow `Hit` events on post-Phase-4c snapshots (with regression test); deduplicated `percentiles` into `crate::percentiles`; enforced `2..=MAX_FIGHTERS` even roster bounds in `SnapshotDelta::from_pair` and added full negative decode tests + cast-completion decay test; fixed `had_pending` carried-event detection, strict 2-tick 15 Hz stride, `metrics_start.zip(server_metrics)` delta guard, and doc wording polish.
- **Learnings:** Promoted active-stream bitrate denominator and `arena-sim::casting` validation-order / post-Phase-4c `Hit` fairness accounting into `## Codebase Patterns`.
- **Next Recommended Slice:** **Bounded targeting lag compensation / adaptive interpolation delay** (top Lane A item in `planning/BACKLOG.md`) or **Round clock HUD timer & time-limit result banner** (top Lane B item).

## 2026-11-21 — Bounded targeting lag compensation & adaptive interpolation delay (Lane A)
- **Branch / Commit:** `auto/targeting-lag-comp`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** Bounded targeting lag compensation / adaptive interpolation delay ([netcode-hardening](issues/netcode-hardening.md), [ADR 0049](../docs/decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)) — top Lane A item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `docs/decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md`: authored Proposed ADR 0049 detailing both mechanisms, anti-exploit boundaries, and exact observed release matrix results; updated `docs/PROTOCOL.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, `docs/research/netcode-measurements-2026-11-21.md`, `planning/issues/netcode-hardening.md`, and `planning/BACKLOG.md`.
  - `arena-sim`: added zero-allocation inline `PositionHistory` (`MAX_LAG_COMP_TICKS = 6` = 200 ms, cleared on `restore`/`restore_in_place`/`relayout`, excluded from `PartialEq`/`state_hash`), `ActorInput.rewind_ticks: u8`, and Phase 4b `target_context_with_lag_comp` checking present tick first then `[clamped, clamped - 1]` with simultaneous range+LoS from the caster's present authoritative position (zero range creep on stationary targets, strict present-tick target liveness and Phase 4a timed cast completions); added behavioral, pillar-LoS, anti-mix-and-match, and replay determinism tests.
  - `arena-protocol` & `web`: added clock-skew-invariant `InterpDelay` (`1.25–5.0` ticks, backlog-immune, per-tick deduplicated underruns, finiteness guards) to `arena_protocol::prediction`; bumped `PROTOCOL_VERSION = 4` (Rust + `web/src/domain/network.ts` + golden frames) and `RULES_VERSION = 5`, adding `InputFrame.view_tick: u64`.
  - `arena-server`: added per-seat monotonic `max_view_tick` clamped to `<= post_tick` (retained across reconnects, fold-safe across `MAX_BACKLOG` folding, `view_tick == 0` = no rewind without mutating `max_view_tick`), plus session unit tests and a live WebSocket test.
  - `arena-client` & `arena-bot`: wired `InterpDelay` and monotonic `last_view_tick` into `arena-client::network::Session` (with waiting-phase and same-seat rematch regression tests) and `arena-bot` (`--adaptive-interp`, `DecisionView.remote_tick`, `casts_saved_by_lag_comp`, `effective_interp_delay_ms`, and live adaptive-interp integration test); verified on the 12-case 20×2v2 release matrix (cutting `OutOfRange` disagreements from 7.94–9.26% to 0.18–0.57% across 0–100 ms RTT and from 15.46–18.40% to 6.42–8.12% at 200 ms RTT / 2% TCP loss + 40 ms clumping, with 0 hash mismatches, 0 tick overruns, and 2.2–3.3 µs mean tick).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 219 workspace Rust tests + 152 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 34 Vitest files / 254 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,141 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 496 ticks, 0 overruns, mean tick 12.1 µs, slowest tick 72 µs, 0 dropped frames, 0 overflows, 0 folded, clean drain).
    - `npm run build`: pass (359 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched).
- **Fresh-Eyes Review:** Addressed both Important and all 4 Minor findings from read-only two-stage review: gated `InterpDelay::observe_underrun` on `Phase::Playing && newest_u64 > 0` (plus `newest_tick == 0` guard in `InterpDelay`) so `Phase::Waiting` frames never bump delay above 3.0 ticks; cleared `snapshots`/`view_tick`/`last_view_tick` on `Welcome` tick rewinds and `Snapshot` rewinds and gated `last_view_tick` updates on `Phase::Playing` (with regression tests for waiting frames and same-seat rematches); passed `def.range` directly into `target_context_with_lag_comp` to avoid duplicate `spell.definition()` allocation; added `session/tests.rs` coverage for `view_tick == 0`, `> MAX_LAG_COMP_TICKS`, and `MAX_BACKLOG` folding; added finiteness guards in `InterpDelay::observe_frame`; updated `docs/PROTOCOL.md` v4 input byte note and `docs/ARCHITECTURE.md`.
- **Learnings:** Promoted `PositionHistory` equality/hash boundary, simultaneous same-tick range+LoS rewind, server-clamped monotonic `max_view_tick`, and `Phase::Playing`-gated `observe_underrun`/`last_view_tick` invariants into `## Codebase Patterns`.
- **Next Recommended Slice:** **Server-authoritative end-of-match scoreboard statistics (Lane A)** (`planning/issues/scoreboard.md`) or **Round clock HUD timer & time-limit result banner (Lane B)** (`planning/issues/round-clock.md`).

## 2026-11-22 — Server-authoritative end-of-match scoreboard statistics (Lane A)
- **Branch / Commit:** `auto/scoreboard-stats`
- **Base / PR:** `main` (standalone PR)
- **Lane:** A (machine-verified)
- **Task:** Server-authoritative end-of-match scoreboard statistics ([scoreboard](issues/scoreboard.md)) — top Lane A item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-protocol` (`PROTOCOL_VERSION = 5`, `RULES_VERSION = 5` unchanged): added `FighterScore` (`damage_done`, `damage_taken`, `healing_done`, `healing_received`, `killing_blows`) and `Snapshot.scoreboard: Option<Vec<FighterScore>>` (`None` = 1 byte while running; `Some(scores)` on finished snapshots, excluded from `Arena::state_hash`); updated `EncodedSnapshotBody` to encode `scoreboard` once per tick in `tail` and `SnapshotDelta` to stay lossless across finished ticks; added strict decode invariants (`scoreboard.is_some()` requires `result.is_some()` and `scores.len() == fighters.len()`), golden suffix bytes, adversarial OOM/tag tests, and fuzz checks; updated `docs/PROTOCOL.md` (including the 5 s finish-linger timing rationale).
  - `arena-server` & `arena-bot`: accumulated authoritative per-seat `damage_done`, `damage_taken`, effective `healing_done`/`healing_received` (overheal excluded), and single-per-death `killing_blows` in `Session::record_tick_scores` (preserved across disconnects/reconnects and emitted identically by `tick()` and `tick_encoded()`); added unit tests covering self/teammate heals, simultaneous team kills, overkill, mutual draws, time-limit draws, reconnects, and `tick_encoded` parity plus a live WebSocket E2E test; extended `arena-bot` to verify scoreboard presence and cross-seat equality on finished matches.
  - `arena-client` & `web`: renumbered `scoreboard` into local actor order via `self.order` in `arena-client::network::Session`, cleared buffered snapshots on `Welcome` after any finished snapshot (`newest.result.is_some()`), and serialized `"scoreboard"` in `publish()` JSON; bumped `PROTOCOL_VERSION = 5` in `web/src/domain/network.ts`, added strict `adaptSnapshot` validation and `needsImmediateDelivery` edge in `web/src/bridge/snapshot.ts`, and added pure TS domain helpers in `web/src/domain/scoreboard.ts` (`buildMatchScoreboard`, `sortScoreboardRows`, `toggleScoreboardSort`, `sumTeamTotals`, `formatMatchDuration`, `isValidScoreboardEntry`, `expectedActorTag`) with unit tests in `tests/domain/scoreboard.test.ts` and `tests/domain/bridge.test.ts`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 224 workspace Rust tests + 154 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 35 Vitest files / 260 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,141 cross-seat hash checks, 0 mismatches, 0 wrong round results, 17/17 rejoins, 496 ticks, 0 overruns, mean tick 12.5 µs, slowest tick 151 µs, 0 dropped frames, 0 overflows, 0 folded, clean drain).
    - `npm run build`: pass (361 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched).
- **Fresh-Eyes Review:** Addressed both Important and both Minor findings from read-only two-stage review: tightened the live WebSocket scoreboard test guard in `crates/arena-server/tests/server.rs` to require both opening hits (`fighters[0].health < 100 && fighters[1].health < 100 && fighters[1].gcd_remaining == 0`) before Mend and `snap.ack >= last_attack_seq` between Pulses; updated `arena-client::network::Session` `Welcome` buffer clearing to also clear whenever `newest.result.is_some()` (with a rematch regression test where `welcome.tick >= prev_finish_tick`); added a 2v2 teammate-healing (`actor != target`) scoreboard test in `crates/arena-server/src/session/tests.rs`; exported and reused `isNonNegativeSafeInt` from `web/src/domain/scoreboard.ts` in `web/src/bridge/snapshot.ts`.
- **Learnings:** Promoted `Snapshot.scoreboard` wire placement, single-per-death killing-blow accounting, and `newest.result.is_some()` rematch buffer clearing into `## Codebase Patterns`.
- **Next Recommended Slice:** Run a Critic Audit pass to populate the next Lane A queue item (e.g., custom matches or spectating backend), or pick up a Lane B UI slice (**Round clock HUD timer & time-limit result banner** or **End-of-match scoreboard** modal).

## 2026-11-22 — Round clock HUD timer & time-limit result banner (Lane B)
- **Branch / Commit:** `auto/round-clock-hud`
- **Base / PR:** `main` (standalone PR)
- **Lane:** B (pending human browser/UI review)
- **Task:** Round clock HUD timer & time-limit result banner ([round-clock](issues/round-clock.md)) — top Lane B item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `web/src/domain/round-clock.ts` & `web/src/bridge/snapshot.ts`: added `snapshotRemainingSeconds`, `roundClockFromSeconds`, `roundClockView`, and `roundResultBanner` (handling missing metadata, warning minute while active, non-expired last-tick eliminations, and practice vs networked result copy); updated `needsImmediateDelivery` to deliver whole-second countdown transitions and `tickRate` changes immediately without 80 ms HUD-throttle jitter.
  - `web/src/features/round-clock/{RoundClock.tsx,round-clock.css}`, `web/src/app/App.tsx`, `web/src/styles/global.css`: added centered authoritative `MM:SS` countdown (`role="timer"`, `aria-live="off"`, tabular numerals, final-minute warning and expired palette styles) and outcome banner (`"Time's up · draw"`, `"Victory"`, `"Defeat"`, `"Draw"`, plus local **Reset practice** button); suppressed during exclusive modes (`layout`, `quick`, `capture`, `menu`, `settings`, fatal `error`, `customizer`, `StartScreen`) while staying visible with the non-modal Spellbook; yielded `.round-result` to `MatchStatus` whenever a match banner is active.
  - `web/src/domain/{matchmaking,network}.ts`, `web/src/features/{queue/QueueBar.tsx,combat-errors,match-status}`: shared `isQueueBarVisible` across `QueueBar`, `RoundClock`, `CombatErrors`, and `MatchStatus` for collision-free 3-tier top-center stacking (`12px` / `max(50px, 7%)` / `max(84px, 12%)`, shifting to `108px` / `146px` / `180px` under `QueueBar`); retained the final networked `roundResult` in `MatchStatus` across `MatchOver` (`"Time's up · draw · The match is over."`) including batched/reconnecting closes while preventing stale outcome leakage across fast rematches.
  - Tests & docs: added `tests/ui/round-clock.test.tsx`, expanded `tests/domain/{round-clock,bridge,network,matchmaking}.test.ts` and `tests/ui/network-match.test.tsx`, updated `docs/FRONTEND.md`, `planning/BACKLOG.md`, and `planning/ROADMAP.md`, and appended a `pending human review` entry to `docs/UI-REVIEW.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=false web_build=true wasm=false`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 224 workspace Rust tests + 154 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 36 Vitest files / 274 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `npm run build`: pass (362 modules transformed).
  - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched; human browser review pending in `docs/UI-REVIEW.md`).
- **Fresh-Eyes Review:** Addressed all 4 Important and 3 Minor findings from read-only two-stage review: decoupled `.round-result` from `.round-clock` into a 3-tier top-center stack with explicit `z-index` (`6`/`7`/`8`) and coordinated `below-queue` offsets (`108px`/`146px`/`180px`) across `RoundClock`, `CombatErrors`, and `MatchStatus`; suppressed `.round-result` whenever `MatchStatus` is active to eliminate duplicate/contradictory `MatchOver` banners; hardened `MatchStatus` outcome retention against batched/reconnecting closes and fast-rematch stale leaks (with regression tests); suppressed `RoundClock` during exclusive UI modes (`layout`, `quick`, `capture`, `menu`, `settings`) and fatal engine errors; prevented last-tick eliminations from styling the clock as `expired`; simplified `needsImmediateDelivery` via `snapshotRemainingSeconds`; added explicit `pointer-events: auto` on `.round-result button`, updated `docs/FRONTEND.md`, and recorded `pending human review` in `docs/UI-REVIEW.md`.
- **Learnings:** Promoted 3-tier top-center HUD stacking, `below-queue` coordination, exclusive-mode suppression, and `status.phase`-gated `MatchStatus` outcome retention into `## Codebase Patterns`.
- **Next Recommended Slice:** Either the next Lane B UI item (**End-of-match scoreboard** modal or **Networked character appearance**) or a Critic Audit pass to queue the next Lane A backend slice.

## 2026-11-22 — End-of-match scoreboard modal (Lane B)
- **Branch / Commit:** `auto/scoreboard-ui`
- **Base / PR:** `main` (PR #1 of Lane B stack)
- **Lane:** B (pending human browser/UI review)
- **Task:** End-of-match scoreboard ([scoreboard](issues/scoreboard.md)) — Lane B item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `web/src/domain/{round-clock,scoreboard}.ts`: exported shared `roundResultTone` and added `scoreboardQueueMode` / `scoreboardTone`.
  - `web/src/state/{scoreboard,session,appearance}.ts` & `web/src/runtime/{start,input-router,network}.ts`: added `postMatchScoreboard` / `scoreboardVisible` with canonical `syncPostMatchScoreboard(snapshot, linkState)` (deduplicating 80 ms linger ticks, preventing stale Match 1 scoreboard leaks across fast rematch `connecting`/`waiting`/`playing` transitions, closing transient modals/editors on open and `returnToHome()`, and forgetting finished match tickets in `link.leave()`); added `scoreboardVisible` to `blocksGameplay()` and `installInput`.
  - `web/src/features/scoreboard/{Scoreboard.tsx,scoreboard.css}`, `RoundClock.tsx`, `MatchStatus.tsx`, `App.tsx`, `global.css`: rendered the sortable team-grouped scoreboard dialog (local-player `"You"` highlight, `"Disconnected"` badges, per-team totals, `aria-sort`, responsive narrow columns, `below-queue` spacing under `QueueBar`, **Leave** to home screen, and **Queue again** using the finished match's mode with party-leader/size checks, double-click guard, and refusal notices); replaced `"match closing shortly"` and `MatchOver` banners and retained the modal after `MatchOver`.
  - Tests & docs: added `tests/ui/scoreboard.test.tsx`, expanded `tests/domain/scoreboard.test.ts` and `tests/ui/network-match.test.tsx`, updated `docs/FRONTEND.md`, `planning/BACKLOG.md`, and `planning/ROADMAP.md`, and appended a `pending human review` entry to `docs/UI-REVIEW.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=false web_build=true wasm=false`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, Rust workspace & `arena-client` tests, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 37 Vitest files / 282 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `npm run build`: pass (364 modules transformed).
  - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched; human browser review pending in `docs/UI-REVIEW.md`).
- **Fresh-Eyes Review:** Addressed all 1 Critical, 5 Important, and 2 Minor findings from read-only two-stage review: centralized `syncPostMatchScoreboard` in `state/scoreboard.ts` gating capture on `finished`/`MatchOver` and clearing on `connecting`/`waiting`/`playing` to prevent Match 1 scoreboard leaks during fast rematches and eliminate redundant 80 ms linger re-renders; preferred `scoreboardQueueMode(board) ?? queueState.mode` over stale queue modes; closed transient modals/editors (`setPanel(null)`, `pendingBinding`, `customizing`) on scoreboard open and `returnToHome()`; added in-flight double-click protection and refusal notice display on **Queue again**; shared `roundResultTone`; recorded `pending human review` in `docs/UI-REVIEW.md`; expanded negative/regression tests.
- **Learnings:** Promoted `syncPostMatchScoreboard` fast-rematch `waiting`-window guard and transient-modal cleanup into `## Codebase Patterns`.
- **Next Recommended Slice:** **Networked character appearance** ([networked-appearance](issues/networked-appearance.md)) on `auto/networked-appearance` stacked on `auto/scoreboard-ui`.

## 2026-11-22 — Networked character appearance & per-fighter kits (Lane B)
- **Branch / Commit:** `auto/networked-appearance`
- **Base / PR:** `auto/scoreboard-ui` (stacked PR #2 of Lane B stack)
- **Lane:** B (pending human browser/UI review)
- **Task:** Networked character appearance ([networked-appearance](issues/networked-appearance.md)) — Lane B item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-protocol` (bumped to `PROTOCOL_VERSION = 6`, `RULES_VERSION = 5` unchanged): added bounded ASCII-identifier `WireAppearance` (`MAX_APPEARANCE_ID = 32`, `MAX_APPEARANCE_GROUPS = 10`, `MAX_APPEARANCE_VARIANTS = 8`, `build <= 100`, unique keys, no path chars) on `ClientMessage::Hello` and per-seat `ServerMessage::Appearances` (variant 4, keeping `Error` at variant 3) with golden-frame, malformed, path-traversal, duplicate-key, invalid-UTF-8, and oversized tests.
  - `arena-server` & `arena-bot`: validated `Hello.appearance`, locked each seat's first-join look (including `None`) across disconnects/reconnects in `Session::attach_with_appearance`, and broadcast `ServerMessage::Appearances` on join and new-seat lock with unit and live WebSocket E2E tests.
  - `arena-client`: added `KitCache` (deduplicating GLBs & `AnimationGraph`s across fighters), per-fighter `FighterBody`/`FallbackActor`/`KitInstance` with per-fighter material slot deduplication and `CharacterModel` A→B→A recovery, per-fighter `character_animation::Controller`, `Session` local-order `Appearances` renumbering + JSON bridge (`onAppearances`), and measured 3v3 budgets against ADR 0035 (typical 3v3: 2 cached GLBs / 25.57 MB, 72 visible draw calls, ≤ 36 material instances).
  - `web/`: updated `PROTOCOL_VERSION = 6` and `encodeHello` (byte-pinned against Rust, locking look on join across reconnects), protected `Appearances` alongside `Welcome` during `MAX_QUEUED` background-tab eviction, cleared `remoteAppearances` synchronously on link reset, added deterministic `practiceAppearances` and catalog-validated `resolveRosterSpecs` with default fallback, skipped `StartScreen` on active join-link/reload matches, hid `Customize character` in `GameMenu` during matches, and appended a `pending human review` entry to `docs/UI-REVIEW.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/scoreboard-ui` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, Rust workspace & `arena-client` tests, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 37 Vitest files / 284 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,142 cross-seat hash checks, 0 mismatches, 17/17 rejoins, mean tick 6.0 µs, slowest tick 62 µs, clean drain).
    - `npm run build`: pass (364 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched; human browser review pending in `docs/UI-REVIEW.md`).
- **Fresh-Eyes Review:** Addressed all 3 Important and 5 Minor findings from read-only two-stage review: protected `ServerMessage::Appearances` (variant 4) from `MAX_QUEUED` overflow eviction (replacing older queued copies in place); restored `CharacterModel` ready state when actor 0 reverts A→B→A before Kit B finishes and stored base `StandardMaterial` inside `KitInstance::slot_materials`; added synchronous `onReset` clearing of `remoteAppearances` on link end, cleared `Session.appearances` on new socket generations, closed `StartScreen`/`Customizer` on direct join links and skipped `prematch` on active join-link reloads; aligned relayed `null` fallback on seat 0 with peer rendering; added `check_loading` warning for failed remote kits and expanded negative/regression tests.
- **Learnings:** Promoted `KitCache`, per-fighter `(base, handle)` material slot deduplication, and `isAppearances` queue-overflow protection into `## Codebase Patterns`.
- **Next Recommended Slice:** **Private custom matches** ([custom-matches](issues/custom-matches.md)) on `auto/custom-matches` stacked on `auto/networked-appearance`.

## 2026-11-22 — Private custom matches (Lane B)
- **Branch / Commit:** `auto/custom-matches`
- **Base / PR:** `auto/networked-appearance` (stacked PR #3 of Lane B stack)
- **Lane:** B (pending human browser/UI review)
- **Task:** Private custom matches ([custom-matches](issues/custom-matches.md)) — Lane B item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-server::ticket` & `arena-server::App`: added versioned, allowlisted `MatchSettings` (`version = 1`, `MapId::Colosseum`, `300/600/900/1200 s` round limits) to signed `Claims` (`issue_custom_match`, validated in `Claims::is_playable()`), enforced by `App::match_for` when starting a custom match.
  - `arena-server::matchmaker` (`crates/arena-server/src/matchmaker_custom.rs`) & `door/queue.rs`: added private custom lobby state machine sharing `/api/queue`'s per-address connection/rate limits plus `door.creations` per-address rate limiting on `start_lobby` and `arena_door_custom_matches_total` metric; collision-free 6-char invite codes (never seat credentials), Team A / Team B / 4 Spectator slots, self-move, host move/swap across full teams, kick, host transfer, size changes with spectator overflow, versioned settings validation, full-lobby start guard, mutual exclusion with parties/queues, and persistent lobby membership for instant rematches without new invites; added unit + live WebSocket E2E tests in `matchmaker_custom.rs`, `door/queue.rs`, `tests/door.rs`, and `tests/server.rs`.
  - `web/`: added `CustomLobby` modal (`web/src/features/custom-lobby/{CustomLobby.tsx,custom-lobby.css}`), `#custom=CODE` fragment invite links, custom lobby requests/parsers/notices in `domain/matchmaking.ts` & `runtime/matchmaking.ts`, `PlayOnline` entry, shared `useQueueBarVisible()` minimized lobby pill across top-center HUD overlays, `blocksGameplay()` / Escape integration, and **Return to lobby** rematch action on `Scoreboard`; updated `docs/PROTOCOL.md`, `docs/FRONTEND.md`, `planning/BACKLOG.md`, `planning/ROADMAP.md`, and appended a `pending human review` entry to `docs/UI-REVIEW.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/networked-appearance` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, Rust workspace & `arena-client` tests including 55 `arena-server` unit + 8 door E2E + 19 server E2E, 52 Python unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 38 Vitest files / 289 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,142 cross-seat hash checks, 0 mismatches, 17/17 rejoins, mean tick 18.7 µs, slowest tick 48 µs, clean drain).
    - `npm run build`: pass (365 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM + Vite production build, 55 static resources; no browser launched; human browser review pending in `docs/UI-REVIEW.md`).
- **Fresh-Eyes Review:** Addressed all 3 Critical, 4 Important, and 3 Minor findings from read-only two-stage review: unified top-center visibility via `useQueueBarVisible()` and suppressed minimized lobby `QueueBar` behind `Scoreboard`; gated `CustomLobby` auto-open on `!inMatch && !scoreboardOpen` and cleared `customLobbyVisible` in `closeTransientModes()` and `returnToHome()`; added per-address `door.creations` rate limiting on `start_lobby` plus client pending double-click guard; fixed Escape precedence above `Customizer` and stopped eager `GameMenu` close on `Host custom match`; updated `docs/PROTOCOL.md` & `door/queue.rs` docs; avoided broadcasting idempotent re-joins; keyed `LobbyInvite` by code; disabled full non-swappable host move buttons; added negative/edge tests across Rust and Vitest.
- **Learnings:** Promoted `Matchmaker` custom-lobby `door.creations` rate limiting and shared `useQueueBarVisible()` top-bar coordination into `## Codebase Patterns`.
- **Next Recommended Slice:** **Spectating** ([spectating](issues/spectating.md)) on `auto/spectating` stacked on `auto/custom-matches`.

## 2026-11-22 — Live spectating, anti-ghosting delay & spectator HUD (Lane B)
- **Branch / Commit:** `auto/spectating`
- **Base / PR:** `auto/custom-matches` (stacked PR #4 of Lane B stack)
- **Lane:** B (pending human browser/UI review)
- **Task:** Spectating ([spectating](issues/spectating.md), [ADR 0050](../docs/decisions/0050-spectating-and-anti-ghosting-delay.md)) — final Lane B item in [planning/BACKLOG.md](BACKLOG.md)
- **Changes:**
  - `arena-protocol` (bumped to `PROTOCOL_VERSION = 7`, `RULES_VERSION = 5` unchanged): added `Welcome.spectator: bool` (enforcing `actor == 0` when `spectator` in `valid_welcome`), `Welcome::seat()`, and `WireEvent::for_spectator` (unconditionally stripping private `ArenaEvent::Rejected` events), with updated golden wire layout and spectator privacy/welcome tests.
  - `arena-server`: replaced `Claims.seat` with signed `ticket::Role::{Player { seat }, Spectator}` and added `allow_spectators: bool` (default `true`) to versioned `MatchSettings`; implemented 5 s (`150` ticks) anti-ghosting delay queue, zero-leak mid-match reconnects, `Phase::Finished` delayed drain (up to `spectator_delay + linger`), `DEFAULT_MAX_SPECTATORS = 4` cap (`MatchFull` on distinct overflow, `Replaced` on same-id reconnect), strict server drop of all `ClientMessage::Input` from spectators (preserving `RateWindow` and `Ping`/`Pong`), `arena_spectators_open` metric, zero-copy `Arc<[u8]>` (`Bytes::from_owner`) broadcast fanout, `--spectator-delay-seconds` / `--max-spectators` CLI flags, and `--dev` `POST /dev/match?spectators=M`; updated `Matchmaker` (`matchmaker_custom.rs`) & `door/queue.rs` to enforce `allow_spectators` (`spectators_disabled` / `spectators_occupied`) and issue live signed `ToClient::Match { spectator: true, ... }` tickets on `start_lobby`.
  - `arena-bot` & measurements: added watch-only `bot::Spectator` runner, `--spectators N` CLI flag, privacy check (`spectator_private_events == 0`), and integration test; measured isolated release `25 × 3v3` (150 bots + `0`/`25`/`50`/`100` spectators) in [docs/research/spectator-cost-2026-11-22.md](../docs/research/spectator-cost-2026-11-22.md) (`+0.04` cores for `+100` spectators ≈ `+0.4` millicores/spectator, `+13.5 MiB` RSS ≈ `138 KiB`/spectator, `~37.5 kbit/s` steady-state 3v3 outbound payload, `0` overruns, `0` private events across `29,924` snapshots, `0` hash mismatches across `72,630` checks).
  - `arena-client` & `web/`: added `SpectatorCamera` (clamped free-camera flight + follow-a-player orbit), watch-only `network::Session` (no `Input` emission, server actor order, actor-0 nameplate projection, `spectating` / `spectatorFollow` snapshot fields), `web/input.js` index 20 `spectatorCmd`, `SpectatorHud` (`web/src/features/spectator/{SpectatorHud.tsx,spectator.css}` with Team A / Team B unit frames showing health/resource/cast bars/lockout/disconnected and camera toolbar), blocked combat/targeting/spellbook/layout/quick-bind commands while spectating, host **Allow spectators** toggle in `CustomLobby`, neutral `Team A` / `Team B` labels in `RoundClock` & `Scoreboard` (with **Return to lobby** / **Leave**), and spectator-specific `GameMenu` & `MatchStatus` copy; authored [ADR 0050](../docs/decisions/0050-spectating-and-anti-ghosting-delay.md), updated `docs/PROTOCOL.md`, `docs/FRONTEND.md`, `planning/BACKLOG.md`, `planning/ROADMAP.md`, and appended a `pending human review` entry to `docs/UI-REVIEW.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/custom-matches` (`smoke=true web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (fmt, clippy `-D warnings`, 235 workspace Rust tests including 57 `arena-server` unit + 8 door E2E + 20 server E2E + 10 `arena-bot` integration tests + 161 `arena-client --lib` tests with 1 pre-existing ignored, 52 Python unit tests, 42 Node unit tests, `node --check web/input.js`, `scripts/palette.mjs --check`, `tsc --noEmit`, Biome lint/format, 39 Vitest files / 292 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)` at tick 90).
    - `cargo build -p arena-server -p arena-bot --locked && ./scripts/server-smoke.sh`: pass (4×2v2 = 16 bots, 1,141 cross-seat hash checks, 0 mismatches, 17/17 rejoins, mean tick 15.0 µs, slowest tick 81 µs, clean drain).
    - `npm run build`: pass (366 modules transformed).
    - `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`: pass.
  - `./scripts/build-web.sh`: pass (WASM `34,527,354` B / `7,434,762` B gzip + Vite production build, 55 static resources; no browser launched; human browser review pending in `docs/UI-REVIEW.md`).
- **Fresh-Eyes Review:** Addressed all 5 Important and 6 Minor findings from read-only two-stage review: kept `tick_encoded()` draining `spectator_queue` when temporarily empty; refused `Phase::Finished` spectator attachments with only a stale non-finished `last_spectator_snapshot`; flushed due spectator snapshots before `Phase::Finished` close so `linger == 0` never drops the final scoreboard; kept `Space` rise held continuously in spectator free-camera (`input-router.ts`) while preserving edge-triggered player jumping; cleared incompatible combat UI modes (`spellbook`/`layout`/`quick`) on queue match join and entering spectating; added `LinkState.spectator` for spectator-accurate `Replaced` and `MatchFull` banners; guarded `pacer.observe` for spectators; synchronized `docs/PROTOCOL.md` `Welcome` field order, `door/queue.rs` docs, `SpectatorHud` hint copy, and live WS seat-0 stillness + waiting-tick synchronization.
- **Learnings:** Promoted spectator `tick_encoded` draining, `Phase::Finished` zero-linger flush, and `spectating` UI-mode clearing into `## Codebase Patterns`.
- **Next Recommended Slice:** All 4 Lane B items in `planning/BACKLOG.md` are now complete and queued as stacked PRs awaiting human browser review!
- **Playtest Follow-Up (2026-11-22 on `auto/spectating`):** User verified all 4 stacked features locally ("all worked") and requested two tweaks: removed the scoreboard's horizontal scrollbar (fixed on `auto/scoreboard-ui`: `940px` modal, wrapping stat headers, `880px` compact breakpoint; merged up the stack), and changed `DEFAULT_SPECTATOR_DELAY` to `0` (live/real-time by default, delivering live snapshots immediately on mid-match joins while preserving optional `--spectator-delay-seconds 0..=60` anti-ghosting support, and removing `"5s delay"` HUD/lobby labels).

## 2026-11-22 — Charge cast costs on completion (Lane A, playtest inbox)
- **Branch / Commit:** `auto/cast-cost-on-completion`
- **Base / PR:** `main` — https://github.com/kylek-dev/arena-prototype/pull/82 (base of the 2026-11-22 playtest-inbox stack)
- **Lane:** A (machine-verified)
- **Task:** Playtest Inbox — "Spend the resource when a cast finishes, not when it starts" ([ADR 0048 amendment](../docs/decisions/0048-server-authoritative-casting-and-resources.md))
- **Changes:**
  - `arena-sim`: extracted `check_costs` / `pay_costs` in `casting.rs`; `try_cast` checks costs at start and charges only instants; `CastingState::tick` (now `&mut CasterContext`) re-checks costs on the completion tick and charges them only when the cast resolves; `Arena::advance` 4a writes the charged health/resource back. Health costs follow the same rule.
  - `arena-protocol`: `RULES_VERSION` 5 → 6 (golden Welcome frame updated; wire layout unchanged, `PROTOCOL_VERSION` stays 7).
  - Tests: casting unit tests (no spend at start, single charge at completion, resource/health completion re-check failures spend nothing), arena tests (range/LoS loss, Quell interrupt, cancel/move jukes, Mend) and a restored mid-cast fighter paying exactly once; session test with a part-spent pool; WebSocket test asserts cancelled Mend and interrupted Rift Bolt spent nothing.
  - Docs: ADR 0048 amendment (with balance consequences), `docs/PROTOCOL.md`, `docs/ABILITIES.md` open-decision list.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (399 Rust tests passed, 1 pre-existing ignored; 52 Python; 42 Node; 39 Vitest files / 292 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)`).
    - `./scripts/server-smoke.sh`: pass (1,141 cross-seat hash checks, 0 mismatches, 17/17 rejoins, 0 overruns).
    - WASM clippy: pass. `npm run build` / `./scripts/build-web.sh`: not applicable (no `web/` or `arena-client` changes).
- **Fresh-Eyes Review:** No Critical or Important findings. Addressed Minors: refuse a completing cast without a cost re-check before `combat.tick()` starts its cooldown, extra health-failure assertions, restored mid-cast test, ADR balance consequences and wording, `ABILITIES.md` decided items.
- **Learnings:** The practice client, HUD `spell_status` and predictor all route through `arena-sim`, so rule changes need no separate client parity code; the golden Welcome frame pins the `RULES_VERSION` byte.
- **Next Recommended Slice:** Playtest inbox — practice-mode regeneration while the tab is hidden.

## 2026-11-22 — Practice catches up on ticks missed in a hidden tab (Lane A investigation + client fix)
- **Branch / Commit:** `auto/practice-hidden-tab-regen`
- **Base / PR:** `auto/cast-cost-on-completion` — https://github.com/kylek-dev/arena-prototype/pull/83 (stacked on PR #82)
- **Lane:** A investigation with a client fix (pending human browser check in `docs/UI-REVIEW.md`)
- **Task:** Playtest Inbox — "Resource regeneration stops while the tab is hidden" ([ADR 0051](../docs/decisions/0051-practice-catches-up-hidden-tab-ticks.md))
- **Changes:**
  - Confirmed online keeps regenerating: new `idle_seats_keep_regenerating_on_the_servers_clock` session test (90 ticks, no input).
  - Root cause in practice: `FixedUpdate` is fed by `Time<Virtual>`, which Bevy 0.20.1 clamps to 250 ms per frame, so withheld browser frames pause the practice sim.
  - Decision (ADR 0051, proposed): practice catches up, capped at 60 s (1,800 ticks), with an idle local player. `practice_catch_up` (chained before `network_receive`) skips network sessions and frames behind the startup overlay; `CatchUp::take_ticks` keeps the sub-tick remainder; `apply_practice_events` and `fighter_positions` are shared with `simulate`.
  - Tests: `CatchUp` arithmetic/cap/guards, and a Bevy `TimeUpdateStrategy::ManualDuration` app test (10 s gap → ~300 ticks and a refilled pool; no catch-up behind the overlay or in a session). Manual scenario 11 added to `docs/BROWSER.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/cast-cost-on-completion` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (402 Rust tests, 1 pre-existing ignored; 52 Python; 42 Node; 39 Vitest files / 292 tests).
    - `cargo run -p arena-headless --locked`: pass (`winner=Some(0)`).
    - `./scripts/server-smoke.sh`: pass (1,142 cross-seat hash checks, 0 mismatches, 17/17 rejoins, 0 overruns).
    - WASM clippy: pass.
  - `./scripts/build-web.sh`: pass (55 static resources; no browser launched).
- **Fresh-Eyes Review:** No Critical or Important findings. Addressed Minors: moved catch-up before `network_receive` so a match ending in a hidden tab never ages the fresh practice round, gated catch-up on the startup overlay, deduplicated position collection, and tightened ADR wording (any >250 ms frame triggers it, test length, cited perf figure, browser behaviour stated as expected rather than observed).
- **Learnings:** In `bevy_time` 0.20.1 `Time<Virtual>::effective_speed` already includes the `max_delta` clamp; compare `Time<Real>` × `relative_speed` with the virtual delta to measure lost time.
- **Next Recommended Slice:** Playtest inbox — smooth cast bars.

## 2026-11-22 — Smooth cast bars (Lane B, playtest inbox)
- **Branch / Commit:** `auto/smooth-cast-bars`
- **Base / PR:** `auto/practice-hidden-tab-regen` — https://github.com/kylek-dev/arena-prototype/pull/84 (stacked on PR #83)
- **Lane:** B (pending human browser review in `docs/UI-REVIEW.md`)
- **Task:** Playtest Inbox — "Make cast bars smooth"
- **Changes:**
  - `web/src/domain/cast-bar.ts`: pure `CastTimeline` (snap on new spell/duration/remaining going up, pull forward to fresh samples, resync on >0.2 s lag, stop 0.25 s past a stalled sample and report `settled`).
  - `web/src/runtime/cast-bar-animation.ts`: one shared rAF loop that sleeps when every bar is settled and wakes on new samples.
  - `web/src/features/cast-bar/CastBar.tsx`: frame and nameplate variants writing only fill width and time text; `UnitFrame` (player/target/focus/team/opponents/spectator) and `Nameplates` use it; keyed by unit id so a target switch snaps. Removed the now-unused `castRemainingSeconds`.
  - Tests: `tests/domain/cast-bar.test.ts` (timeline + animator), `tests/ui/cast-bar.test.tsx` (per-frame fill without React re-renders, no backwards step, unit switch, new cast, nameplates). Docs: `docs/FRONTEND.md` "Cast bar presentation".
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/practice-hidden-tab-regen` (`smoke=false web_build=true wasm=false`): pass
    - `./scripts/check.sh`: pass (402 Rust tests, 1 pre-existing ignored; 52 Python; 42 Node; 41 Vitest files / 304 tests).
    - `cargo run -p arena-headless --locked`: pass. `npm run build`: pass (369 modules).
    - Server smoke / WASM clippy: not applicable (no crate changes).
  - `./scripts/build-web.sh`: pass (55 static resources; no browser launched).
- **Fresh-Eyes Review:** No Critical or Important findings. Addressed Minors: key `CastBar` by unit id, sleep the loop when settled, pull forward to samples ahead of the bar, removed unused export, required `label` for the frame variant, docs, loop and unit-switch tests. Not done (optional): sharing the `FrameClock` type with the cooldown animator, `transform`-based fill.
- **Learnings:** `combatEdgesDiffer` in `web/src/bridge/snapshot.ts` already delivers cast start/end without the 80 ms HUD throttle, so presentation only has to animate between edges.
- **Next Recommended Slice:** Playtest inbox — "Stop casting" keybind and Esc stops casting.

## 2026-11-22 — Stop casting keybind and Esc stops casting (Lane B, playtest inbox)
- **Branch / Commit:** `auto/stop-casting`
- **Base / PR:** `auto/smooth-cast-bars` — https://github.com/kylek-dev/arena-prototype/pull/85 (stacked on PR #84)
- **Lane:** B (pending human browser review in `docs/UI-REVIEW.md`)
- **Task:** Playtest Inbox — "Add a 'Stop casting' keybind, and make Esc stop casting"
- **Changes:**
  - Found that no client path produced `CastAction::Cancel`. `web/input.js` appends ABI field 21 (`requestStopCast`, drained once, cleared by `cancel()`); `arena-client` decodes it (older shells read as no stop), keeps it through the character close-up, and `take_stop_cast` turns it into `CastAction::Cancel` for practice and network ticks (a same-tick spell press wins).
  - Web: rebindable `stopCasting` action (unbound, "Stop casting", movement group); `isCasting`/`stopCasting`/`stopRecentlyRequested` in `runtime/commands.ts`; the input router intercepts plain Escape while casting (after binding capture/text entry, before panels/menu) via `escapeStopsCast`, with a 500 ms grace so a fast second Escape continues to the panel/menu.
  - Tests: `tests/unit/escape-order.test.mjs` (Esc order + ABI field 21), `tests/ui/menu.test.tsx` (real router: stop before menu, double Escape, settings open mid-cast, idle order, bound key), Rust `stop_casting_cancels_the_active_cast_and_is_harmless_when_idle`; updated two tests that pin the ABI length. Docs: `docs/BROWSER.md` controls + scenario 12, `docs/FRONTEND.md` defaults.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/smooth-cast-bars` (`smoke=false web_build=true wasm=true`): pass
    - `./scripts/check.sh`: pass (403 Rust tests, 1 pre-existing ignored; 52 Python; 46 Node; 41 Vitest files / 306 tests).
    - `cargo run -p arena-headless --locked`: pass. `npm run build`: pass (370 modules). WASM clippy: pass.
    - Server smoke: not applicable (only `arena-client` among crates changed).
  - `./scripts/build-web.sh`: pass (55 static resources; no browser launched).
- **Fresh-Eyes Review:** No Critical or Important findings. Addressed Minors: stop survives the customizer close-up, narrowed the pure helper to `escapeStopsCast` (the full close/open order is exercised by the UI test), double-Escape grace, binding group, docs (rebuild WASM and frontend together).
- **Learnings:** Node 24 (CI and local) imports erasable-syntax `.ts` modules from `tests/unit/*.mjs` directly, so pure web helpers without imports can be unit-tested there. Input ABI changes break `tests/unit/input.test.mjs` and `tests/ui/team-frames.test.tsx`, which pin the array.
- **Next Recommended Slice:** Playtest inbox — the player's cast bar as its own movable frame.

## 2026-11-22 — Player cast bar as its own movable frame (Lane B, playtest inbox)
- **Branch / Commit:** `auto/player-cast-bar`
- **Base / PR:** `auto/stop-casting` — https://github.com/kylek-dev/arena-prototype/pull/86 (stacked on PR #85)
- **Lane:** B (pending human browser review in `docs/UI-REVIEW.md`)
- **Task:** Playtest Inbox — "Make the player's cast bar its own movable frame"
- **Changes:**
  - `web/src/domain/preferences/schema.ts`: `castBar` frame role (default `layout(0.5, 0.78)`) and `castBarAttached` (default `false`), both defaulted for older/imported profiles.
  - `web/src/features/cast-bar/PlayerCastBar.tsx` + `cast-bar.css`: a `Placed` frame shown only while casting, with a layout-editor sample (move/scale/hide/lock/reset through the existing editor); the live bar is pointer-transparent. `UnitFrame` gains `showCast`; `Frames` shows the player's bar only when attached and previews it there in the editor; the **Attach player cast bar to the player frame** checkbox in layout settings clears a stale `castBar` selection. Target/focus/nameplate bars unchanged.
  - Tests: `tests/ui/combat-hud.test.tsx` (default separate frame, attach/detach, idle, editor sample, legacy profiles, live vs editing class, attached preview + selection), `tests/unit/hud-css.test.mjs` (pointer-events rule). Docs: `docs/FRONTEND.md`, `docs/BROWSER.md` scenario 13.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/stop-casting` (`smoke=false web_build=true wasm=false`): pass
    - `./scripts/check.sh`: pass (403 Rust tests, 1 pre-existing ignored; 52 Python; 47 Node; 41 Vitest files / 311 tests).
    - `cargo run -p arena-headless --locked`: pass. `npm run build`: pass (371 modules).
    - Server smoke / WASM clippy: not applicable (no crate changes).
  - `./scripts/build-web.sh`: pass (55 static resources; no browser launched).
- **Fresh-Eyes Review:** One Important finding fixed: the live bar's `Placed` wrapper swallowed pointer input over the arena; it is now pointer-transparent outside layout editing (as the live unit tooltip is). Minors addressed: documented the default gap growing with screen height (computed ~10/22/73 px at 800×600/1280×720/1920×1080), stale selection on attach, attached preview, import order. Not done: friendly labels for raw layout ids ("castBar", "unitTooltip", "bar-1") — existing pattern, queue if wanted.
- **Learnings:** Vitest stubs CSS (`?raw` CSS is empty), so stylesheet rules are asserted from `tests/unit/*.mjs` with `node:fs`. Any new `Placed` HUD element over the arena needs `pointer-events: none` when not editing, since game mouse input listens on the canvas only.
- **Next Recommended Slice:** Playtest inbox — overlapping and non-clickable buttons (custom lobby first).
- **Playtest Follow-Up (2026-11-22 on `auto/player-cast-bar`):** User saw the player cast bar flash in a different spot before appearing at its final location on each cast. Root cause: `web/src/ui/useMovable.ts` measured frame size in a passive `useEffect` (after paint) from a 260×110 placeholder, so a frame that mounts mid-game was first painted ~67 px higher (1024×768). Fixed by measuring in `useLayoutEffect`; added a `flushSync` first-paint regression test in `tests/ui/combat-hud.test.tsx` (verified to fail without the fix). Merged up into `auto/button-styles`.

## 2026-11-22 — Overlapping and non-clickable buttons (Lane B, playtest inbox)
- **Branch / Commit:** `auto/button-styles`
- **Base / PR:** `auto/player-cast-bar` (stacked on PR #86)
- **Lane:** B (pending human browser review in `docs/UI-REVIEW.md`)
- **Task:** Playtest Inbox — "Fix overlapping buttons and buttons that don't look clickable" (last inbox item; the 2026-11-22 Playtest Inbox is now empty)
- **Changes:**
  - Root cause (verified in Radix Themes 3.3.0 CSS): `variant="ghost"` buttons have no border/fill and negative margins (−8 px/−4 px at size 1), so the lobby's slot actions overlapped by ~12 px at a 4 px gap and read as text.
  - Shared `.action-button` in `web/src/styles/base.css` (28×28 px minimum hit size, no label wrapping) used with Radix `surface` for every custom-lobby slot action (rows wrap with a 6 px gap) and for the small rows elsewhere (play-online Join/Cancel, map editor Create/Cancel and Open/Keep editing, customizer Randomize/Reset). Map editor Reload file and menu Toggle diagnostics moved from ghost to surface.
  - Audit of play online/party, scoreboard, settings, keybindings, customizer, map editor and spectator HUD: plain buttons already get border/fill/hover/focus from `base.css`; added a zero-specificity pressed fill for them and a hover colour for customizer tabs; sort headers, segmented controls and framed unit entries were already fine. Only × close/back icon buttons remain ghost.
  - Tests: `tests/unit/buttons.test.mjs` (ghost reserved for close/back, robust to arrow-function props and quoting; hit size; pressed rule can't override component backgrounds), lobby slot-action class/variant assertions in `tests/ui/custom-lobby.test.tsx`. Docs: `docs/FRONTEND.md` "Buttons".
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/player-cast-bar` (`smoke=false web_build=true wasm=false`): pass
    - `./scripts/check.sh`: pass (403 Rust tests, 1 pre-existing ignored; 52 Python; 50 Node; 41 Vitest files / 311 tests).
    - `cargo run -p arena-headless --locked`: pass. `npm run build`: pass (371 modules).
    - Server smoke / WASM clippy: not applicable (no crate changes).
  - `./scripts/build-web.sh`: pass (55 static resources; no browser launched).
- **Fresh-Eyes Review:** One Important finding fixed: the first pressed rule (`button:not(.rt-Button):active…`, specificity 0,3,1) would have greyed action-bar slots and unit entries while pressed; it is now wrapped in `:where()`. Minors addressed: guard-test bypasses, mixed 24/28 px heights within rows, dead tab-hover border, UI-REVIEW note that host rows wrap to two lines. Not built: a per-slot overflow menu (wrapping satisfies "wrap or collapse").
- **Learnings:** `base.css` element rules with `:not()`/pseudo-classes reach (0,3,1) specificity and beat feature classes; new global button states belong in `:where()`. Vitest cannot see CSS, so style invariants are guarded with node source scans in `tests/unit`.
- **Next Recommended Slice:** Playtest Inbox is empty — human browser review of the six stacked PRs (#82–#87), then the Lane A observability queue.

## 2026-11-25 — Observability Phase 1: structured logs, tick histograms, door metrics, local LGTM
- **Branch / Commit:** `auto/observability-logging`
- **Base / PR:** `feat/finished-human-male-kit` (stacked on PR #89) — PR #90
- **Lane:** A (machine-verified)
- **Task:** [observability-telemetry](issues/observability-telemetry.md) Phase 1 (first Lane A backlog item); [ADR 0054](../docs/decisions/0054-observability-logs-metrics-and-local-lgtm.md)
- **Changes:**
  - `arena-server`/`arena-door` log through `tracing` (`logging.rs`: `ARENA_LOG_FORMAT=pretty|json`, `RUST_LOG`, warnings for bad values, ANSI only on a terminal) with shared structured fields; `--debug-json` wire lines under `payload`, repeated-`Hello` tickets redacted; `tests/logging.rs` proves no ticket/key/link leaks (mutation-checked twice).
  - `metrics::Histogram<N>` → `arena_tick_duration_microseconds` (`_count`/`_sum` = `arena_ticks_total`/`arena_tick_microseconds_total`); door: queued by mode, queue connections, parties, lobbies, searches by party size, tickets, ready checks started/completed/failed, accepts, declines, `arena_door_queue_wait_milliseconds` (matchmaker `Stats` + bounded found-wait buffer); `process_*` RSS/CPU/FDs and `arena_draining`.
  - `deploy/compose.yaml` `obs` profile (`grafana/otel-lgtm:0.41.1`, loopback ports, 1 GiB cap), `deploy/observability/{prometheus.yaml,dashboards.yaml,dashboards/*.json}`; JSON logs in Docker; `docs/DEPLOYMENT.md` "Observability" + dated trial.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base feat/finished-human-male-kit` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (417 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 41 Vitest files / 320 tests).
    - `cargo run -p arena-headless --locked`: pass (scripted duel, winner 0 at tick 90).
    - `./scripts/server-smoke.sh`: pass (494 ticks, 0 overruns, mean 11.7 µs, drained cleanly).
    - WASM clippy: pass. `npm run build` / `build-web.sh`: not applicable (no `web/` changes).
  - Docker `--profile obs` (twice): both targets `up`, histogram count = ticks, all 28 dashboard panel queries returned data; `lgtm` 550 MiB.
  - Release A/B, 60×3v3 bot matches × 20 s, seed 7: mean tick 8.28/8.80 µs base vs 8.43/8.22 µs branch, 0 overruns.
- **Fresh-Eyes Review:** No Critical. Important fixed: tick buckets started at 50 µs while ticks take ~8 µs (added 1–20 µs buckets); wire log `message` field collided with the event text in JSON (renamed `payload`, test parses it); party-size metric and recorded trial evidence were missing (added `arena_door_searches_total{party_size}` + panel, dated trial in `docs/DEPLOYMENT.md`). Minors fixed: buffer comment, accept/decline HELP wording (counters cannot decrement), `RUST_LOG` parse warning, ANSI only on a TTY, redacted `Hello` keeps `appearance`, shared `write_metric`, histogram bounds out of the counter cache lines.
- **Learnings:** `grafana/otel-lgtm`'s bundled Prometheus has no scrape jobs (OTLP push only): mount a full `/otel-lgtm/prometheus.yaml`. Prometheus 3 normalizes `le` labels to floats (`le="20.0"`). `arena-bot` cannot use door-issued `wss://` links, so local obs checks need a loopback override and a small WebSocket script.
- **Next Recommended Slice:** Observability Phase 2 — opt-in OTLP traces, `trace_id` in JSON logs, log shipping and alert rules.

## 2026-11-25 — Observability Phase 2: OTLP traces, log↔trace ids, shipping and alerts
- **Branch / Commit:** `auto/observability-tracing`
- **Base / PR:** `auto/observability-logging` (stacked on PR #90) — PR #91
- **Lane:** A (machine-verified)
- **Task:** [observability-telemetry](issues/observability-telemetry.md) Phase 2; [ADR 0054](../docs/decisions/0054-observability-logs-metrics-and-local-lgtm.md) amended
- **Changes:**
  - `logging::init(service)` → `Telemetry`: OTLP/HTTP span exporter only when `OTEL_EXPORTER_OTLP_ENDPOINT` is non-blank, started before and flushed after the Tokio runtime (blocking client); `control_span!` records `trace_id`/`span_id`; JSON lines carry the current span.
  - Spans: `http.request` (tower-http, matched route or `unmatched`, never the query, probes/scrapes skipped, failures at debug), `party.create`/`party.join`, per-player `queue.search` + `queue.step`s (ends on matched/stopped/left/replaced; debug-asserted bound), `lobby.start`, `ws.hello`, one `match` span with seat/spectator children (never entered while ticking), `server.drain`. Throttled process-wide anomaly warnings (`anomaly.rs`). Tokio runtime gauges.
  - `deploy/`: Alloy (`alloy.alloy`): scrape + remote-write, Docker-socket logs for this project's server/door/caddy to Loki's push API (`service_name`, lowercase `level`, `trace_id` structured metadata), OTLP trace forwarding; destinations from env. Eight alert rules + webhook contact point; Prometheus 7-day retention; `OTEL_EXPORTER_OTLP_TIMEOUT=3000`. Production topology in `docs/DEPLOYMENT.md`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/observability-logging` (`smoke=true web_build=false wasm=true`): pass
    - `./scripts/check.sh`: pass (423 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 41 Vitest files / 320 tests).
    - `cargo run -p arena-headless --locked`: pass. `./scripts/server-smoke.sh`: pass (492 ticks, 0 overruns, mean 7.4 µs, drained cleanly). WASM clippy: pass.
  - Docker `--profile obs` with `OTEL_EXPORTER_OTLP_ENDPOINT=http://alloy:4318` (final run on a fresh rebuild): metrics via Alloy remote write (`up`=1 both), Loki `service_name` server/door with `trace_id` structured metadata whose id opened its `match` trace in Tempo, door and server traces present, 8 rules healthy, retention `1w`, and a firing "Front door not scraped" alert delivered to a webhook catcher 3 min 33 s after stopping the door. Details in `docs/DEPLOYMENT.md` "Observability trial".
- **Fresh-Eyes Review:** No Critical. Important fixed: a reconnecting guest leaked its `queue.search` span forever (now ended as `replaced`, test + mutation check + debug assert); an unobserved "delivered alert" claim; party create/join spans and door-side refusal warnings were missing (added; exemplars explicitly deferred in the ADR); the log→trace link needed `trace_id` as Loki structured metadata (added in Alloy). Minors fixed: tower-http failure events at debug, per-code and process-wide throttles, `suppressed_reports` naming, matched-route paths, Alloy project filter and lowercase levels, per-job "not scraped" rules, query/unknown-path/invite-code leak checks, export timeout.
- **Also found live:** a queue client closing normally was answered as `bad_request` (now a Close frame just ends the connection; logging test + mutation check).
- **Learnings:** Loki's OTLP intake replaces a Loki `service_name` label with the resource's service name: push Docker logs through `loki.write` instead. Grafana's alert notification log persists on its data volume, so recreating the container does not resend an already-notified group. The `opentelemetry-otlp` blocking HTTP client must not be built or shut down inside an async context: start telemetry before the runtime.
- **Next Recommended Slice:** Observability Phase 3 — scrubbed browser telemetry and opt-in profiling.

## 2026-11-25 — Observability Phase 3: scrubbed browser reports and opt-in profiling
- **Branch / Commit:** `auto/observability-rum`
- **Base / PR:** `auto/observability-tracing` (stacked on PR #91) — PR #92
- **Lane:** A (machine-verified; a real-browser beacon check is pending and recorded as such)
- **Task:** [observability-telemetry](issues/observability-telemetry.md) Phase 3; [ADR 0054](../docs/decisions/0054-observability-logs-metrics-and-local-lgtm.md) amended (status: all three phases implemented)
- **Changes:**
  - Door `POST /api/telemetry` (`door/browser.rs`): origin and rate checks before parsing, closed `kind`-tagged schema, 2 KB limit, bounded numbers, server-side scrub, `info` log lines (`arena_door::browser`), `arena_door_browser_reports_total{kind}` / `_refused_total{reason}` / `_rejected_total`.
  - `web/src/domain/telemetry.ts` (scrub page/text incl. URL passwords, separate error and summary budgets, DNT/GPC/remembered `?telemetry=off`, WASM panic classification, reservoir-sampled `MatchSummaryCollector`) and `web/src/runtime/telemetry.ts` (uncaught + caught failures via `start.ts`, WebGL context loss, startup time since navigation, one summary per finished match, `sendBeacon`); shared `tests/fixtures/scrub-cases.json` run by both scrubbers.
  - `profiling` feature (`pyroscope` 2.1.5 pprof, no TLS) started by `ARENA_PYROSCOPE_URL`, bounded 11 s stop, `log` bridged into `tracing` with the agent at `warn`; image built with it; `check.sh` clippies it; `stop_grace_period` 1230 s; Front Door "Browser reports" panel.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/observability-tracing` (`smoke=true web_build=true wasm=true`): pass (`./scripts/check.sh`: 430 Rust tests, 1 pre-existing ignored, incl. `--features profiling` clippy; 58 Python; 50 Node; 42 Vitest files / 334 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 13.6 µs, drained cleanly; `npm run build` 373 modules; WASM clippy pass).
  - `./scripts/build-web.sh`: pass (28 static resources; no browser launched).
  - Docker: reports scrubbed in door logs/Loki with no ticket, 422/403 refusals, Pyroscope listing `arena-server` under load, bounded profiler stop (5.7 s).
- **Fresh-Eyes Review:** No Critical. Important fixed: failures caught by `start.ts` (engine load, `onState`) never reached telemetry, and the startup timer polled forever; match summaries shared the 20-report budget. Minors fixed: scrubbers aligned on whitespace and URL passwords with shared fixtures; parse after origin/rate checks; separate refusal counters; client reports at `info`; reservoir sampling; lazy frame-time read; startup measured from navigation; remembered opt-out; compose `ARENA_PYROSCOPE_HZ`; bounded profiler stop; `log` bridge; profiling clippy in `check.sh`; counters sized by kinds; new runtime tests. Documented rather than changed: `frame_ms` is the median of recent engine frames, and a rejoin after the link ended starts a new summary.
- **Learnings:** `pyroscope` 2.x bundles its pprof backend (the separate `pyroscope_pprofrs` crate is the old API) and with default features pulls rustls/aws-lc; `default-features = false` keeps it plain HTTP. Its `stop()` waits for the current 10 s cycle. With no CPU load it uploads nothing, so Pyroscope lists no service until there is traffic.
- **Next Recommended Slice:** Accounts research & login decision (social-identity step 1).

## 2026-11-25 — Accounts research and login decision
- **Branch / Commit:** `auto/accounts-decision`
- **Base / PR:** `auto/observability-rum` (stacked on PR #92) — PR #93
- **Lane:** A (documentation only)
- **Task:** [social-identity](issues/social-identity.md) step 1
- **Changes:**
  - `docs/research/accounts-2026-11-25.md`: own OAuth/OIDC vs WorkOS, Clerk, Supabase Auth, Auth0, Ory Kratos, Keycloak and own passwords, on price at playtest and modest scale, lock-in, stored data, deletion and single-host load, with sources (third-party 2026 pricing summaries and vendor docs; vendor pages not opened directly, said so).
  - `docs/decisions/0055-accounts-oauth-login-in-arena-door.md` (Proposed): Discord/Google/GitHub via OAuth code + PKCE in an identity module beside `arena-door`; no passwords; minimal SQLite store (account id, provider subject, handle, timestamps, admin flag); own signed session cookie keyed by `ARENA_SESSION_KEY`; account id in tickets; guests first-class; deletion removes our rows; WorkOS AuthKit as the hosted fallback.
- **Checks Observed:** `./scripts/check.sh`: pass (430 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 42 Vitest files / 334 tests). `cargo run -p arena-headless --locked`: pass (winner 0). Server smoke, web build and WASM: not applicable (docs only).
- **Fresh-Eyes Review:** No Critical. Important fixed in the ADR and the note: the door was not stateless and had no volume (a `door-data` volume, online backups and doc follow-ups are now consequences); a deleted account could keep using its cookie (sessions are checked against the database with a generation counter; ticket, backup and log retention are stated); the CSRF design was underspecified (`__Host-` cookies, required `Origin` on cookie POSTs and the queue handshake, cookie auth off under `--any-origin`, state and PKCE in a signed short-lived cookie, fixed redirects); identity keys and linking were not decided (permanent numeric ids, no auto-merge, linking out of scope, the WorkOS migration caveat); privacy and provider limits were understated (a privacy notice, Google's 100-test-user Testing mode). Minors: admin from config only, minimal scopes, sources for Google and GitHub, community-report labels, wording.
- **Learnings:** At our scale every hosted option is free, so the choice turns on lock-in, privacy and what runs next to the match loop. Supabase free projects pause after a week idle, which would lock players out between playtests.
- **Next Recommended Slice:** Identity service & signed account ids (social-identity step 2).

## 2026-11-25 — Identity service and signed account ids
- **Branch / Commit:** `auto/identity-service`
- **Base / PR:** `auto/accounts-decision` (stacked on PR #93) — PR #94
- **Lane:** A (machine-verified; the login UI is queued as Lane B)
- **Task:** [social-identity](issues/social-identity.md) step 2; [ADR 0055](../docs/decisions/0055-accounts-oauth-login-in-arena-door.md)
- **Changes:**
  - `crates/arena-server/src/identity/`: SQLite `Store` (one account per provider + permanent subject, random non-zero ids, session generation, delete), `cookie` (domain-separated HMAC session and login cookies, `__Host-` names, PKCE S256, base64url), `provider` (Discord `identify`, Google `openid`, GitHub no scope; Discord id / Google `sub` / GitHub numeric id; HTTPS via rustls + `ring`), `Identity` (store checks on every session use, `Origin` rules, admins from `ARENA_ADMIN_ACCOUNTS`).
  - `door/auth.rs`: `/api/auth/me`, `<provider>/login`, `<provider>/callback`, `logout`, `logout_everywhere`, `delete`; per-address limit; fixed redirect to the game page; login/failure/deletion metrics.
  - `ticket::Claims.account` and `ticket::issue_seats`; the queue resolves the session at the WebSocket handshake (allowed `Origin` required) and signs each seat's or spectator's account into their ticket.
  - `arena-door --identity-db`, `ARENA_SESSION_KEY`, `ARENA_OAUTH_*`; Dockerfile CA certificates and `/var/lib/arena`; Compose `door-data` volume and variables; PROTOCOL "Accounts", DEPLOYMENT "Accounts" (setup, privacy notice, backups), ARCHITECTURE.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/accounts-decision` (`smoke=true web_build=false wasm=true`): pass (`./scripts/check.sh`: 445 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 42 Vitest files / 334 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 14.2 µs, drained cleanly; WASM clippy pass).
  - `tests/identity.rs` against a fake provider; the forged-state case was mutation-checked (it first passed for the wrong reason, because the fake's PKCE check refused it; the test now lets only the state check stop it).
  - Docker image: accounts on with a key (SQLite on the volume as `arena`, Discord redirect with the right callback), guest-only without a key despite `--identity-db`, CA bundle present, the WAL folded into the file after `docker stop`.
- **Fresh-Eyes Review:** No Critical. Important fixed:
  - Open queue connections kept signing a deleted or logged-out-everywhere account into new tickets. They now get `Command::Revoke`, with an integration test and a mutation check.
  - Backups copied only the main file of a WAL-mode database. They now copy every `identity.sqlite3*` file; the clean-stop fold was checked live.

  Minors fixed: negative tests (no `Origin` on the queue handshake, a login replayed at another provider's callback, delete without `Origin`, the login rate limit, `issue_seats` and account 0); the upgrade note for the ticket format; a Caddy log filter dropping `code` and `state` (validated with `caddy validate` and a live request); SQLite subject conflicts now error instead of looping; a session key equal to the ticket key is refused; every `Cookie` header is read; the account lookup moved after the connection limit. Not done: capping provider response bodies (fixed, trusted endpoints with a 10 s timeout).
- **Learnings:** A forged-state test can pass for the wrong reason when a later check (here the fake provider's PKCE check) also refuses; make only the check under test able to stop it, then mutation-check. A clean `docker stop` closes SQLite and folds its WAL. Caddy's `format filter` can delete query keys from `request>uri` and still writes JSON.
- **Next Recommended Slice:** `Name#1234` display names (social-identity step 3).

## 2026-11-25 — `Name#1234` display names
- **Branch / Commit:** `auto/display-names`
- **Base / PR:** `auto/identity-service` (stacked on PR #94) — PR #95
- **Lane:** A (machine-verified; HUD display and the name picker queued as Lane B)
- **Task:** [social-identity](issues/social-identity.md) step 3
- **Changes:**
  - `arena_protocol::Handle` (fixed 16-byte zero-padded name, 3–16 ASCII letters/digits starting with a letter, number 1–9999, `Name#0042` display) and `ServerMessage::Handles` (variant 5, even 2–6 seats, validated at decode); `PROTOCOL_VERSION = 9` in Rust and web, golden frames and fuzz seeds updated.
  - Tickets: `Claims.handle`, `ticket::Holder`; door naming policy (`identity/names.rs` + `blocked-names.txt`, digit-swap folding, `ARENA_BLOCKED_NAMES`), store handles (case-insensitive unique index per number, random free number with a lowest-free fallback, one rename per 7 days, free first pick and case changes, migration adding columns to older stores), `POST /api/auth/handle`, `handle`/`rename_at` in `/api/auth/me`.
  - Queue `Holder`s: account handle or a temporary `Guest#NNNN`; `Command::Rename` and `Revoke` update open searches. Match server locks a seat's handle from its first naming ticket and relays `Handles` to players and spectators. `arena-client` keeps them in local order and publishes `onHandles` → `remoteHandles` (web), with strict parsing; bot ignores them; the web queue protects variant 5 from eviction.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/identity-service` (`smoke=true web_build=true wasm=true`): pass (`./scripts/check.sh`: 457 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 43 Vitest files / 337 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 15.0 µs, drained cleanly; `npm run build` 374 modules; WASM clippy pass). `./scripts/build-web.sh`: pass (28 static resources; no browser launched).
  - Found on the way: the "tampered session" test I wrote in the identity slice was flaky (replacing a final `0` with `0`), now always changes the digit; the palette guard reads `#1234` in comments as a colour, so web comments say `Name#number`.
- **Fresh-Eyes Review:** No Critical. Important fixed: `arena-client` never cleared relayed handles on a new connection or match, so a rejoin or a lobby-link match could show stale or no handles; they are now cleared on every new generation and Welcome for another match (unconditionally, not only when looks were relayed), with a test. Minors fixed: misplaced doc comment; docs now say the first pick starts the 7-day clock, that `None` also means "not joined yet", and that guest handles repeat; `1` is folded as both `i` and `l`; tests document the substring trade-off (`Badminton`, `Quarterstaff`, `Scunthorpe` are refused); handle endpoint tests for a missing `Origin` (403) and malformed bodies (422). Noted for the admin step: no way yet to clear a stored handle that a later blocklist covers.
- **Learnings:** The palette guard (`tests/unit/palette.test.mjs`) treats any `#` followed by 3, 4, 6 or 8 hex digits in web sources as a colour, comments included. Clear per-match client state outside "only if non-empty" guards that belong to a sibling field.
- **Next Recommended Slice:** Friends & friend invites (social-identity step 4).

## 2026-11-25 — Friends and friend invites
- **Branch / Commit:** `auto/friends`
- **Base / PR:** `auto/display-names` (stacked on PR #95) — PR #96
- **Lane:** A (machine-verified; friends UI queued as Lane B)
- **Task:** [social-identity](issues/social-identity.md) step 4
- **Changes:**
  - `identity/friends.rs`: `friends` (unordered pair, requester, accepted) and `blocks` tables beside the accounts; request (crossed requests become friendships), accept, remove (decline/withdraw/unfriend), block (ends the edge), unblock, `friends_of` with handles; caps of 50 waiting requests and 200 friends; blocks look like missing players; account deletion forgets everything. `Store::find_handle` (exactly `Name#NNNN`, case-insensitive).
  - `door/friends.rs`: `GET /api/friends` (relations, presence for friends, blocked handles) and `POST /api/friends/<action>`; `Origin` and login rules as for accounts; `pick_a_name_first`; `friends_changed` pushes (a block tells only the blocker).
  - Queue: `invite` checked in the connection task (logged in, per-account limit, friendship in the store) then delivered by the matchmaker task with the inviter's lobby or party code (`Matchmaker::invite_code`, creating a party for a solo player), `invite_sent`, `offline`/`no_such_friend` refusals; presence computed from holders, searches, lobbies and recent match tickets; `ingress::RateLimit<K>` with `RatePerAccount`; `DoorConfig::auth_burst`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/display-names` (`smoke=true web_build=false wasm=true`): pass (`./scripts/check.sh`: 463 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 43 Vitest files / 337 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 16.5 µs, drained cleanly; WASM clippy pass).
  - End-to-end test: request, `friends_changed` push, accept, presence online/offline/searching, one-click invite and join by code, offline/stranger/self refusals, nameless requester, blocks, request and invite spam limits, login and Origin rules.
- **Fresh-Eyes Review:** No Critical. Important fixed:
  - A blocked player could detect the block by comparing `request` (404) with `unblock`/`accept` (409) answers. Every action now answers unknown handles exactly as it would a blocker, and an unblock notifies nobody (tested pairwise).
  - A connection logged out everywhere could still invite friends from its stale copy of the account. `Command::Invite` now carries the account and the matchmaker task refuses `not_logged_in` unless the connection still holds it (test, mutation-checked).
  - Polling `GET /api/friends` could flood the single matchmaker task with O(friends × connections) scans. It now has a per-account read limit, and the task keeps an account → connections index.

  Minors fixed: the friend cap is counted for both sides; friend actions have their own per-account limit; unreadable bodies answer `bad_request`; the presence comment; spectators of lobbies that forbid them no longer count as in a match; plain-logout behaviour documented; the rate limiter comment. Tests added: a stranger never receives the code, requests carry no presence, a block sends nothing. Not done: `in_lobby`/`in_match` presence and lobby invites end to end (covered by the presence ordering code but not by a test), blocks of accounts without a handle cannot be listed or undone by handle.
- **Learnings:** "Indistinguishable" privacy claims have to hold across every endpoint that takes the same input, not just the obvious one. A connection task's copy of the account goes stale; authority belongs to the task that sees `Revoke`.
- **Next Recommended Slice:** Admin role & tag (social-identity step 5).

## 2026-11-25 — Admin role and tag
- **Branch / Commit:** `auto/admin-role`
- **Base / PR:** `auto/friends` (stacked on PR #96) — PR #97
- **Lane:** A (machine-verified; the tag display and the editor's server save queued as Lane B)
- **Task:** [social-identity](issues/social-identity.md) step 5
- **Changes:**
  - Role from `ARENA_ADMIN_ACCOUNTS` (identity step), now carried as `Claims.admin` / `Holder.admin` (never without an account; cleared on revoke) and relayed by the match server as `ServerMessage::Tags` (variant 6) with the seat's handle; `PROTOCOL_VERSION = 10` in Rust and web, golden frames, fuzz seeds, decode limits; `arena-client` keeps tags in local order, clears them per match and publishes `onTags` → `remoteTags` (strict `parseTags`); the web queue protects variant 6 from eviction.
  - `door/admin.rs`: shared `require_admin` (accounts on, allowed `Origin` for writes, logged in, admin from config) and the first tools: `GET /api/admin/maps`, `GET`/`PUT /api/admin/maps/<id>.json` (id allowlist, 256 KiB, `arena_map::parse`, canonical JSON, atomic write into `maps/` beside the account store) and `POST /api/admin/handles/clear` (`Store::clear_handle`, open searches renamed to a guest handle).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/friends` (`smoke=true web_build=true wasm=true`): pass (`./scripts/check.sh`: 469 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 43 Vitest files / 338 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 14.2 µs, drained cleanly; `npm run build` 374 modules; WASM clippy pass). `./scripts/build-web.sh`: pass (no browser launched).
  - Door test with two door processes over one file store (accounts first, then the operator names an admin): `/me` admin flag, maps GET/PUT for admin vs non-admin vs guest vs missing `Origin`, invalid map problems, bad id, the file on disk, clearing a handle and picking again, `admin` in the admin's queue ticket only. Server test: `Tags` follows `Handles`. Client test: tags in local order.
- **Fresh-Eyes Review:** No Critical or Important findings (server gate complete, tag unforgeable, revocation clears it). Minors fixed:
  - Two saves of one map shared a temporary file and could leave corrupt JSON; each save now uses its own synced temporary file.
  - One unreadable or special file no longer fails or hangs the map list.
  - The docs say tickets already issued keep their tag until they expire, and that the tools are off under `--any-origin`.
  - Tests added: a signed admin claim without an account is refused, traversal attempts over HTTP are refused, oversize bodies get 413, and `Tags` reaches later players and spectators.

  Not done: reading PUT bodies only after the admin check (other routes allow similar sizes), and an audit trail of which admin acted (needs a store table; noted for when there are several admins).
- **Learnings:** `#[serde(default)]` is no help for postcard tickets; new claims change the format, which ships with the door and server together. Box a `Response` error once a handler returns `Result<_, Response>` (Clippy `result_large_err`).
- **Next Recommended Slice:** Chat server (the last Lane A item).

## 2026-11-25 — Chat server
- **Branch / Commit:** `auto/chat-server`
- **Base / PR:** `auto/admin-role` (stacked on PR #97) — PR #98
- **Lane:** A (machine-verified; chat box, system messages and slash commands queued as Lane B)
- **Task:** [chat](issues/chat.md), server side — the last Lane A backlog item
- **Changes:**
  - Chat over the queue WebSocket: client `chat {channel, text}`, `whisper {to, text}`, `ignore`/`unignore {handle}`; door `chat {channel, from, to?, admin, text}` with the sender and tag set by the door.
  - Routing in the matchmaker task (`door/queue.rs` `Chat`, `ChatState`): `public` (logged-in posters); `match` and `team` from the tickets the door issued (team falls back to the custom lobby, then the party); `spectator` for spectators only, who may post or whisper nowhere else; whispers to friends (checked like invites, re-checked against the connection's account). Anti-ghosting invariant: a player in a live match hears only `match` and `team` from players of that match, so second tabs, second accounts and lobby-mates cannot feed them.
  - Rules (`door/chat.rs`): cleaning and a 200-character cap, a per-connection budget (5, then one a second), abuse words masked (the word list now separates `[reserved]` names from `[abuse]`), per-connection ignore (200), account blocks loaded at hello and updated live, admin mutes (`POST /api/admin/mute`). `system` and sender fields cannot be posted.
  - Review fixes: spectator whispers and second-tab/lobby ghosting closed by the invariant; ignores and mutes keyed on account or guest id (mutes survive logout); chat keeps 8 outbox slots free for tickets; per-account public budget; 4 KiB queue frames so 200 characters fit in any script; invisible, bidi and line-separator characters stripped and combining marks capped; blocks read after hello (no lost block); seats indexed per match.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/admin-role` (`smoke=true web_build=false wasm=true`): pass (`./scripts/check.sh`: 480 Rust tests, 1 pre-existing ignored; 58 Python; 50 Node; 43 Vitest files / 338 tests; headless pass; server smoke 496 ticks, 0 overruns, mean 15.3 µs, drained cleanly; WASM clippy pass).
  - `tests/chat.rs` (guests): door-set sender, masking, oversized/empty/`system`/guest-`public` refusals, 200 CJK and emoji characters, spoofed sender closes the connection, flood limit, ignore/unignore and unknown-handle refusals, party and lobby team chat, match/team/spectator isolation, a mid-match lobby joiner never reaching players, 2v2 team chat. `tests/identity.rs`: whispers, stranger and guest refusals, admin mute and unmute, a block silencing chat live, a spectating friend's whisper refused, a second tab's public chat and whispers never reaching live players. Spectator confinement, spectator whispers, the public filter and the lobby filter each mutation-checked.

## 2026-11-25 — Accounts on WorkOS and PostgreSQL
- **Branch / Commit:** `auto/accounts-workos`
- **Base / PR:** `auto/chat-server` (stacked on PR #98)
- **Lane:** A (machine-verified; requested by the user after the Lane A queue emptied)
- **Task:** revise [ADR 0055](../docs/decisions/0055-accounts-oauth-login-in-arena-door.md): login without a social account, PostgreSQL in its own database
- **Changes:**
  - `identity/workos.rs` replaces the three direct OAuth providers:
    - AuthKit authorize link with state and PKCE (and `?sign_up`);
    - code exchange at `/user_management/authenticate`;
    - logout link from the access token's `sid`;
    - user deletion.
  - Routes are now `/api/auth/login` and `/api/auth/callback`. `me` reports `login` instead of `providers`.
  - `identity/store.rs` and `friends.rs` moved from SQLite to PostgreSQL:
    - `tokio-postgres` with a `deadpool-postgres` pool, and numbered migrations under an advisory lock;
    - friends and blocks are deleted with their account (`ON DELETE CASCADE`);
    - picking a handle takes a per-name advisory lock, and friend actions lock both accounts' rows;
    - `rusqlite` is gone, and blocking store calls became plain `await`s.
  - The session cookie (v2) carries the WorkOS session id. Logout answers `{"logout_url"}`, and deletion removes the WorkOS user first (502 and no change if WorkOS cannot be reached).
  - Compose:
    - new `identity-db` container (PostgreSQL 18.7, private network, 256 MB, health check) that the door waits for;
    - `ARENA_DATABASE_URL`, `ARENA_WORKOS_*` and `ARENA_IDENTITY_DB_PASSWORD`;
    - admin maps move to `--maps-dir`.
  - `check.sh` starts a throwaway PostgreSQL when `ARENA_TEST_DATABASE_URL` is unset, and CI gains a PostgreSQL service.
  - Docs: ADR 0055 rewritten, research addendum (WorkOS pricing and API, read 2026-11-25), PROTOCOL, DEPLOYMENT (setup, `pg_dump` backups), ARCHITECTURE and AGENTS.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/chat-server` with `ARENA_TEST_DATABASE_URL` unset (`smoke=true web_build=false wasm=true`): pass. `check.sh` started and removed its own `postgres:18.7-alpine`, and no test reported skipping. Results:
    - 482 Rust tests, 1 pre-existing ignored;
    - 58 Python, 50 Node, 43 Vitest files / 338 tests;
    - headless pass;
    - server smoke: 495 ticks, 0 overruns, mean 19.4 µs, drained cleanly;
    - WASM clippy pass.
  - Account tests against PostgreSQL: 25 identity unit tests (including 8 players racing for one handle) and 7 end-to-end tests with a fake WorkOS, which cover:
    - PKCE and the API key at code exchange;
    - forged, unstarted and WorkOS-refused callbacks;
    - logout links carrying the session id;
    - deletion at WorkOS first, with a 502 and no change when WorkOS refuses;
    - restarts sharing one database.
  - Live Docker Compose check (rebuilt image; `identity-db`, `server`, `door`, `caddy`; placeholder WorkOS ids):
    - `identity-db` healthy, and the door logged "accounts are on (WorkOS login, PostgreSQL store)";
    - `GET https://localhost:8443/api/auth/me` answered `{"account":null,"admin":false,"login":true,...}`;
    - `/api/auth/login` answered 303 to `api.workos.com/user_management/authorize` with `provider=authkit`, the callback `https://localhost:8443/api/auth/callback` and S256 PKCE, and set a `__Host-arena_oauth` cookie (`Max-Age=600; HttpOnly; Secure; SameSite=Lax`);
    - `psql` listed `accounts`, `blocks`, `friends` and `schema_migrations` (version 1).

    Then `docker compose down`.
  - Real WorkOS login, reported by the user on 2026-11-25. They set up a WorkOS staging application, put its client id and API key in `deploy/.env`, and logged in through the local Compose stack at `https://localhost:8443`. Before that, the door's login link got a 302 from WorkOS to the application's hosted AuthKit page. The user approved the slice. A Grafana login (anonymous access is admin, on loopback only) was discussed and deferred.


## 2026-11-25 — Account login in Play online
- **Branch / Commit:** `auto/account-ui`
- **Base / PR:** `main` (base of the Lane B social/chat stack)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "Log in and account status in Play online" ([social-identity](issues/social-identity.md), [ADR 0055](../docs/decisions/0055-accounts-oauth-login-in-arena-door.md))
- **Changes:**
  - `domain/account.ts` (strict `/api/auth/me` parsing; a guest is never admin or named; `logoutTarget` opens only https, or http from an http page; refusal wording), `runtime/account.ts` (fetch-injected service: refresh, logout, logout everywhere, delete; 404 re-checks login; re-check on tab visible and back/forward restore), `state/account.ts`, started in `runtime/start.ts`.
  - `features/account/AccountPanel.tsx` at the top of Play online: Log in / Sign up links, handle or "no name yet", Log out, Log out everywhere, Delete account… with in-panel confirmation and the 502 `unavailable` retry text, Privacy notice link.
  - `web/privacy.html` as a second Vite input (WorkOS holds email and login methods; the game stores the WorkOS id, name, account/login/rename times, friends and blocks; access logs and opt-out browser reports; how to delete). DEPLOYMENT tells operators to add their contact details.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base main` (`smoke=false web_build=true wasm=false`): pass — 482 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 45 Vitest files / 356 tests, headless pass, `npm run build` pass (emits `dist/privacy.html`).
  - Server smoke and WASM: not applicable (no crate, script or asset change).
- **Fresh-Eyes Review:** no Critical. Important: privacy notice omitted access logs, browser reports and the account/rename times (fixed); missing UI-REVIEW entry (added). Minor fixes taken: bare 502 no longer says "nothing was deleted", 404 re-checks login, http logout links only from http pages, panel kept when a follow-up refresh fails, back/forward restore and tab focus re-check, confirmation stays open after a refusal, six more negative tests.
- **Learnings:** `web/public/` is generated and gitignored (build-web.sh), so static pages go in `web/` as Vite inputs. `#` followed by 3–8 hex digits anywhere in `web/src` (even `Name#1234` in a comment) fails the palette literal test; write `Name#number`. `vite.config.ts` is type-checked without Node types, so it cannot import `node:*`.
- **Next Recommended Slice:** `Name#number` handles in the HUD and "Choose your name" (stacked on this branch).

## 2026-11-25 — `Name#number` handles everywhere
- **Branch / Commit:** `auto/handles-ui`
- **Base / PR:** `auto/account-ui` (stacked on PR #100)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "Show `Name#1234` handles everywhere" ([social-identity](issues/social-identity.md) step 3 display)
- **Changes:**
  - Web: `withHandles` (`domain/handles.ts`) names network fighters from `remoteHandles` in `runtime/start.ts` `onState`, so frames, tooltip, scoreboard and spectator HUD show the full handle and nameplates `shortName` (via `handleName`); seats without one keep their role name. Unit-frame names ellipsize.
  - Door: `LobbyMemberView` gains `handle` (filled from the queue's holders at send; a `#[serde(skip)] conn` carries the connection) and `Matchmaker::announce_lobbies_of` re-sends lobby views on `Rename` and `Revoke`; the web parses it and names lobby members (`memberName`, `memberLabel` for repeated guest names).
  - "Choose your name" / "Change name" in the account panel (`chooseName` posts `/api/auth/handle`; `invalid_name`, `blocked_name`, `name_full`, `too_soon` with the wait; 401/404 refresh).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/account-ui` (`smoke=true web_build=true wasm=true`): pass — 483 Rust tests (1 pre-existing ignored; account tests ran against `check.sh`'s throwaway PostgreSQL), 58 Python, 50 Node, 45 Vitest files / 366 tests, headless pass, server smoke 496 ticks / 0 overruns / drained cleanly, `npm run build` pass, WASM clippy pass.
  - `./scripts/build-web.sh`: pass (28 static resources, WASM MIME correct, no browser).
- **Fresh-Eyes Review:** no Critical. Important: renames and revokes did not reach open lobby views (fixed with re-announce and an end-to-end test); long handles overflowed unit frames (ellipsis + title). Minor taken: `handleName` reuse, role names instead of per-viewer `Player N`, unique lobby button labels, name-form edge cases, `conn` never serialized (unit test), spectator naming test.
- **Learnings:** the matchmaker knows no names; the door's `holders` do, so name-bearing views are completed at the `Out` send site in `door/queue.rs`, and anything that changes a holder must re-announce views that show it.
- **Next Recommended Slice:** friends list and invite prompts (stacked on this branch).

## 2026-11-25 — Friends list and invite prompts
- **Branch / Commit:** `auto/friends-ui`
- **Base / PR:** `auto/handles-ui` (stacked on PR #101)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "Friends list and invite prompts" ([social-identity](issues/social-identity.md) step 4 UI)
- **Changes:**
  - `domain/friends.ts` (strict list parsing, grouping, presence words, refusal words), `runtime/friends.ts` (list reads spaced 3 s apart with folding and a 429 retry; request/accept/decline/remove/block/unblock), `features/friends/Friends.tsx` in Play online (Add by `Name#number`, Accept/Decline, Withdraw, Remove/Block on a second click, Unblock, Invite per friend who is on, 30 s presence poll while shown).
  - Queue: `invite`, `invite_sent`, `friends_changed` parsed; `connect()` opens a listening connection that ends quietly; `invite` (one at a time), `acceptInvite` (refusals shown at the prompt), `declineInvite`; `InvitePrompt` (right edge, non-modal, three at most, newest per friend).
  - `runtime/social.ts`: one tab (Web Lock) listens while logged in, reconnects with a backoff (2 s … 60 s) but never after `replaced`, and the friends list follows login and pushes.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/handles-ui` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 47 Vitest files / 382 tests, headless pass, `npm run build` pass.
  - Server smoke and WASM: not applicable (web only).
- **Fresh-Eyes Review:** no Critical. Important (all fixed): opening a second tab replaced the first tab's connection (one listening tab via a Web Lock, quiet background ends); dropped listening connections never came back (backoff reconnect, visibility retry, not after `replaced`); failed invite joins were silent (shown at the prompt); `rate_limited`/`unavailable` invite refusals had no words; presence is not pushed (30 s poll, scenario reworded). Minor taken: read spacing and 429 retry, Invite pending state, dismissible "invite sent", prompt placement and roles, PROTOCOL `refused` codes for invites.
- **Learnings:** the door keeps one queue connection per guest id and every tab shares it, so anything that connects without a player action must elect a single tab and must not show its end as an error.
- **Next Recommended Slice:** admin tag and server-backed map editor (stacked on this branch).

## 2026-11-25 — Admin tag and server-backed map editor
- **Branch / Commit:** `auto/admin-ui`
- **Base / PR:** `auto/friends-ui` (stacked on PR #102)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "Admin tag and server-backed map editor" ([social-identity](issues/social-identity.md) step 5 UI)
- **Changes:**
  - `withTags` (`domain/handles.ts`) marks network fighters from `remoteTags`; `ui/AdminTag.tsx` shows a gold **Admin** badge in unit frames (so the spectator HUD), on nameplates (compact, "(admin)" in the label) and on scoreboard rows (`ScoreboardRow.admin`, compared in `rowsEqual`).
  - Map editor, admins only (per `/api/auth/me`): **Save … to server** (asks before replacing a server map this one did not come from; lists `invalid_map` problems; worded 401/403/404/413/429), **Open from server…**, **Reload from server**. `mapSource` and `serverSavedText` keep server copies apart from map files, so the local **Save as …json** keeps working and the discard prompts count either save. Shared `parseMapList` and `DiscardPrompt`.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/friends-ui` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 47 Vitest files / 386 tests, headless pass, `npm run build` pass.
  - Server smoke and WASM: not applicable (web only).
- **Fresh-Eyes Review:** no Critical. Important (fixed): a server-opened map was treated as a map file (Reload and Open map fetched `assets/maps/<id>.json` and failed silently, or loaded a bundled copy); one `mapSavedText` meant both saves, disabling the local save after a server open. Minor taken: empty-problem 422, 413 and origin-403 wording, non-JSON list, replace confirmation, shared parsers, scoreboard `rowsEqual`, merged imports, tests.
- **Learnings:** the map editor's `mapId` names a file under `assets/maps`; any other source needs its own source marker and saved-text, or reload, open and dirty tracking quietly assume a file.
- **Next Recommended Slice:** the chat box (stacked on this branch).

## 2026-11-25 — Chat box
- **Branch / Commit:** `auto/chat-box`
- **Base / PR:** `auto/admin-ui` (stacked on PR #103)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "Chat box" ([chat](issues/chat.md))
- **Changes:**
  - `domain/chat.ts` (strict `chat` lines, tabs, character counting, unread/whisper/ignore helpers, refusal words and routing sets); queue requests `chat`, `whisper`, `ignore`/`unignore`.
  - Queue runtime: a separate `chat` store (200 lines); refusals go to chat for chat-only codes, or shared codes right after a chat request; a refused ignore is undone; the newest five ignores are re-sent quietly on each new connection.
  - `features/chat/ChatBox.tsx`: a `chat` layout frame (left side, above the action bars); Enter (unmodified, not repeated) opens it through the input router, releasing held keys; Enter sends, Escape leaves keeping the draft; tabs with unread counts that follow seated/spectating; whisper and ignore from a name (not one's own); admin tag on senders.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/admin-ui` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 49 Vitest files / 399 tests, headless pass, `npm run build` pass.
  - Server smoke and WASM: not applicable (web only).
- **Fresh-Eyes Review:** no Critical. Important (fixed): a remounted box took focus after any earlier Enter; re-sending every ignore on reconnect could trip the door's 10/s limit, showed false `no_such_player` errors and could undo the wrong name; the default position covered the action bars below ~1500 px. Minor taken: scroll pinning by newest id, Team tab when seated, whisper target hint, no menu on own lines, narrower shared-code routing, IME and Enter-repeat guards, PROTOCOL's 4 KiB message size, more negative tests.
- **Learnings:** the door answers queue requests from two places (socket-task chat checks, matchmaker-outbox refusals) and successful ignores get no reply, so a refusal can only be matched to a request by its code plus what was asked last; anything replayed on reconnect must stay inside the 10 messages/s budget.
- **Next Recommended Slice:** system messages and slash commands (stacked on this branch).

## 2026-11-25 — Slash commands and system messages
- **Branch / Commit:** `auto/chat-commands`
- **Base / PR:** `auto/chat-box` (stacked on PR #104); last of the Lane B stack
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Lane B "System messages & slash commands" ([chat](issues/chat.md))
- **Changes:**
  - `domain/commands.ts` (parse, lookup, help from the registry) and `runtime/chat-commands.ts` (the registry: every panel, chat commands, admin-only `/mute`, `/unmute`, `/clearname` through the door's admin routes); `/queue` and `/lobby` apply the buttons' guards; `/scoreboard` reopens the last match's board (`reopenPostMatchScoreboard`).
  - A page-only `system` chat kind (never parsed from the wire), gold italic in every tab; `domain/system-events.ts` + `runtime/system-events.ts` for match found/joining, lobby and party changes, friends online/requests/accepts, disconnects/reconnects, round start and result (quiet across dropped connections and rejoins).
  - `/` (by character or numpad, when unbound) opens chat with a slash, keeping a draft; `//` sends a literal slash; a bare `/` sends nothing.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/chat-box` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 52 Vitest files / 415 tests, headless pass, `npm run build` pass.
  - Server smoke and WASM: not applicable (web only).
- **Fresh-Eyes Review:** no Critical. Important (fixed): `/lobby` opened over a live match and beside the customizer; `/queue <mode>` skipped `queueBlocked` and the phase check. Minor taken: no false lobby/party lines on a dropped connection, no repeated round start on reconnect, draft kept on `/`, bare `/`, layout-independent `/`, the menu's in-match/spectating definitions, admin errors worded from the body, party-leave lines, doc notes. Open for the user: `/mapeditor` is not admin-only (the menu's editor is open to all).
- **Learnings:** commands must reuse the guards of the buttons they stand for (`queueBlocked`, the menu's in-match test), or they open windows the UI never allows together.
- **Next Recommended Slice:** human browser review of the six Lane B entries (scenarios 14–19), or a critic audit to refill Lane A.

## 2026-11-25 — Resizable chat box (playtest)
- **Branch / Commit:** `auto/chat-resize`
- **Base / PR:** `auto/chat-commands` (stacked on PR #105)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox "Chat box needs to be resizable with a minimum size"
- **Changes:**
  - `chatSize` in each profile (`CHAT_SIZE` 260×150 … 960×720, `clampChatSize`, old profiles get 360×210); `anchorAt` keeps a resized frame's top-left corner.
  - Chat box: a bottom-right grip (drag, or arrow keys) with a draft that never outgrows the screen at the frame's scale, cancels on lost capture and when layout editing starts; the log fills the height and gives way first. Width/Height sliders in the layout editor.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/chat-commands` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 53 Vitest files / 421 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): on small windows the CSS width cap, the saved size and the effective scale disagreed, so drags slipped off the pointer. Minor taken: lost-capture cancel, draft cleared on layout editing, clipping at the minimum height, grip clear of the field.
- **Learnings:** frames are positioned by fractions of their free travel, so anything that changes a frame's size must re-anchor its layout, or it grows in both directions.
- **Next Recommended Slice:** the in-game P/F/S/C launcher and the simpler game menu (stacked on this branch).

## 2026-11-25 — In-game launcher and a simpler game menu (playtest)
- **Branch / Commit:** `auto/game-launcher`
- **Base / PR:** `auto/chat-resize` (stacked on PR #106)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: launcher P/F/S/C, remove lighting tweaks, no invite/join-party section and no account management in game
- **Changes:**
  - `features/launcher`: a movable `launcher` frame (P Play, F Friends, S Spells, C Customize; full tooltips, disabled states with reasons), a movable Play window (queues, custom games, practice mode and reset) and Friends window; `state/windows.ts`; Escape closes them before the menu; full-screen overlays close them.
  - Game menu: Resume, Leave/Rejoin, Home screen (outside a match), Settings, Map editor, Edit layout, Quick binding, debug diagnostics. `PlayOnline inGame` hides account, friends and party invite/join (a formed party shows with Leave party). `/queue` (`/play`) and `/friends` open the windows.
  - Lighting tweaks removed (window, menu/Graphics entries, `/lighting`, `lightingVisible`); the preset still feeds the renderer; ADR 0020 superseded; docs updated.
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/chat-resize` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 50 Node, 54 Vitest files / 429 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): practice had no way back to the home screen (account, name, party) — Home screen in the menu; a party member had no Leave party in game — read-only party line; Play/Friends windows stayed hidden under overlays and swallowed Escape — overlays close them and Escape skips them there. Minor taken: default positions, Friends loading state, stale docs and comments, assets/README on the preset.
- **Learnings:** moving controls out of a menu means auditing every flow that reached them through it (home screen, party leave, Escape order) — the menu was also the only route back to some places.
- **Next Recommended Slice:** human review of scenarios 14–20; decide whether friends' Invite buttons stay in game.

## 2026-11-25 — Window dock, Friends list, Play tabs and formal copy (playtest)
- **Branch / Commit:** `auto/window-dock`
- **Base / PR:** `auto/game-launcher` (stacked on PR #107)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox (user mockup): one window place and size, Friends list with Add, formal copy, Play tabs; then full-width bracket buttons and no top highlight on tabs
- **Changes:**
  - `ui/DockWindow.tsx` + `ui/dock.css`, `features/launcher/WindowDock.tsx`: Spells, Friends and Play in one dock at the left middle (320 × up to 460 each, side by side in that order, shrinking to fit, above the home screen); the spellbook left its Radix dialog (no keyboard ownership, see-through while dragging); Escape closes Spells, then Friends and Play.
  - Play window: bottom tab bar (Practice, Queue, Host; selected tab filled and bold), full-width bracket buttons, `/practice`, `/queue`, `/host` open a tab.
  - Friends: one list of rows with a ⋮ menu (fixed layer, focus and Escape handled, confirmations), Add prompt with the Name#0000 example, invite refusals shown there.
  - Formal copy across queue/friends/account/invite notices, launcher and tab tooltips, command messages, match-ready window, game menu and dialogs; helper paragraphs replaced by tooltips. The palette test's literal pattern ignores a `#` after a letter or digit (never a color).
- **Checks Observed:**
  - `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/game-launcher` (`smoke=false web_build=true wasm=false`): pass — 483 Rust tests (1 pre-existing ignored), 58 Python, 53 Node, 54 Vitest files / 433 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): the Spells window owned the keyboard; the dock sat under the home screen; Escape on a ⋮ menu closed the window; refused invitations were silent; copy remained informal in places; the first `palette-ignore` marker was broader than needed (replaced by a precise pattern). Minor taken: Escape order, tab hints, menu clipping, dead CSS.
- **Learnings:** the input router listens on `window` in the capture phase, so a widget that wants its own Escape must be marked (`data-escape-owner`) for the router to step aside; `data-keyboard-owner` on a window blocks gameplay keys for anything focused inside it.
- **Next Recommended Slice:** human review of scenarios 18–21.

## 2026-11-25 — Friends ⋮ menu fix and blocking (playtest)
- **Branch / Commit:** `auto/window-dock` (follow-up commit on PR #108)
- **Lane:** B (pending human review)
- **Task:** user report: the ⋮ menu does nothing; how to block someone
- **Root cause:** `.window-dock` was centered with `transform: translateY(-50%)`; a transformed ancestor becomes the containing block of `position: fixed` descendants, so the menu's viewport coordinates placed it off screen. jsdom does no layout, so the UI tests passed.
- **Changes:** dock centered with flexbox (`top: 0; bottom: 0; align-items: center`), a CSS test forbidding transforms on the dock and its windows; the menu opens below its button or above it near the bottom edge; **Block player** in the Add prompt for any `Name#number`; Block in the ⋮ menu of incoming and sent requests.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/game-launcher`: pass — 483 Rust (1 pre-existing ignored), 58 Python, 53 Node, 54 Vitest files / 435 tests, headless pass, `npm run build` pass.
- **Learnings:** never center an overlay container with a transform if anything inside uses `position: fixed`; DOM tests cannot see layout, so pin such CSS invariants with a stylesheet test.

## 2026-11-25 — Center panel, hidden party codes and Radix tabs (playtest)
- **Branch / Commit:** `auto/center-panel`
- **Base / PR:** `auto/window-dock` (stacked on PR #108)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: one central anchor for popups and queue news outside a match; never show party codes; Radix Tabs in the Play window; tabs must show the selection and not take the keyboard
- **Changes:**
  - `features/center/CenterPanel.tsx` (`useInMatch`, `useCenterFree`): a flexbox-centered, click-through stack for the match-ready card (backdrop removed), the queue card and invitation cards when the center is free; in a match or with a centered window open, the queue keeps the top bar (and `below-queue` offsets) and invitations the right edge.
  - Party codes never show; invite link, join-by-code and "Invite friends" removed (friend invitations form parties); "This party no longer exists."; system line "You joined a party."
  - Play window: Radix `Tabs` under the title with the tooltip inside the trigger (a wrapper overwrote `data-state`, so no tab looked selected), a soft highlight on the active tab; Play and Friends windows no longer own the keyboard.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/window-dock`: pass — 483 Rust (1 pre-existing ignored), 58 Python, 54 Node, 55 Vitest files / 439 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): the tooltip wrapper replaced the tab's `data-state`, so the active style never showed (matching the user's report); centered cards covered centered modals. Minor taken: shared hooks, panel role, wording, test phase, docs.
- **Learnings:** Radix `Tooltip.Trigger asChild` passes its own `data-state` to the child and overrides the child's; never wrap a Radix trigger whose style keys on `data-state` (tabs, toggles) in a tooltip trigger — put the tooltip inside it.

## 2026-11-25 — Party members as teammates (playtest)
- **Branch / Commit:** `auto/party-frames`
- **Base / PR:** `auto/center-panel` (stacked on PR #109)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: see party members as teammates, greyed when not in the same match
- **Changes:** door: `Matchmaker::party_mates` and `announce_parties_of`; the `party` message carries `mates` (other members' handles, leader first) filled from the queue's holders at send; Rename/Revoke re-announce parties. Web: `Party.mates` parsed strictly; party members missing from the match on screen are greyed entries ("Not in this match") at the end of the team frames.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/center-panel` (`smoke=true web_build=true wasm=true`): pass — 484 Rust (1 pre-existing ignored), 58 Python, 55 Node, 55 Vitest files / 441 tests, headless pass, server smoke 495 ticks / 0 overruns / drained cleanly, WASM clippy pass; `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** no Critical or Important. Minor taken: unique keys and labels, shared greyed opacity, memoized matching, test cleanup; handle-matching limits documented.

## 2026-11-25 — Launcher bottom-left, chat attached beside it (playtest)
- **Branch / Commit:** `auto/hud-defaults`
- **Base / PR:** `auto/party-frames` (stacked on PR #110)
- **Lane:** B (pending human review)
- **Task:** user screenshot: the launcher in the bottom-left corner and the chat right next to it filling the space
- **Changes:** launcher default `layout(0, 1)`; `chatAttached` (default) places the chat by measuring the launcher and the action bars on screen (`besideLauncher`, watched with ResizeObserver/MutationObserver), bottoms aligned and as wide as the space to a level bar unless `chatSizeCustom`; no room keeps its own place; moving detaches (keeping the shown width); layout settings gain **Attach chat to the launcher** and Reset reattaches; profiles with both frames at earlier defaults migrate.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/party-frames`: pass — 484 Rust (1 pre-existing ignored), 58 Python, 55 Node, 55 Vitest files / 445 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): resize measured the launcher before it moved; detaching reverted the width; small screens covered the action bar; bars at any height limited the width; old profiles could attach to a moved launcher. Minor taken: height-only resize keeps the fill, render order, migrated chat position, comments.
- **Learnings:** frames are placed by fractions of their free travel, so "beside another frame" can only be measured in the DOM; watch the other frame's size and style (MutationObserver on `style`) to follow it.

## 2026-11-25 — Chat: All tab, conversations and /w (playtest)
- **Branch / Commit:** `auto/chat-all`
- **Base / PR:** `auto/hud-defaults` (stacked on PR #111)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: `/w Name#number` with a purple whisper field instead of a To box; Whisper buttons enter that mode; All as the default tab; a tab per whisper partner instead of one Whispers tab
- **Changes:** `ChatTab` (`all`, channels, `w:<handle>`); `whisperDraft`; `defaultChannel` for All (Team seated, Spectators watching, else Public); conversation tabs (six at most, never evicting the one shown, case-insensitive, closable) with unread counts shared with All; the chat box's To field removed, the field turns purple ("Whispering to …") for a typed `/w Name#number ` or in a conversation tab (where `//text` stays a whisper and real commands still run); Whisper in Friends and on chat names pre-fills `/w Name#number ` ahead of any draft; ignoring closes the conversation.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/hud-defaults`: pass — 484 Rust (1 pre-existing ignored), 58 Python, 55 Node, 55 Vitest files / 448 tests, headless pass, `npm run build` pass.
- **Fresh-Eyes Review:** no Critical. Important (fixed): `//` lines in a conversation tab went to the open channel; the conversation cap could close the tab being typed in. Minor taken: All's unread follows the other tabs (including evicted conversations), field label, draft kept on Whisper, ignore ends the conversation, docs and `/r` text. Open: spectators see whisper tabs the door refuses to answer from, and close buttons sit inside the tablist.

## 2026-11-25 — Friends menu regression and whisper autocomplete (playtest)
- **Branches:** fix on `auto/center-panel` (PR #109), merged forward into `auto/party-frames`, `auto/hud-defaults`, `auto/chat-all`; autocomplete on `auto/chat-all` (PR #112)
- **Lane:** B (pending human review)
- **Root cause (menu):** PR #109 made the dock windows stop owning the keyboard; the focus policy then returned focus to the game after the ⋮ click, and the menu closed on blur. Unit tests used synthetic clicks without the input router, so focus never moved. Fixed by `data-keyboard-owner` on the menu, with a test that clicks with real focus and the router installed (verified failing without the fix).
- **Changes (autocomplete):** `whisperQuery` and `whisperSuggestions`; a listbox above the chat field (friends online first, then conversation partners); Tab/Enter complete to `/w Name#number `, arrows choose, click completes.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/hud-defaults`: pass — 484 Rust (1 pre-existing ignored), 58 Python, 55 Node, 55 Vitest files / 451 tests, headless pass, `npm run build` pass. The fix's own run on `auto/center-panel` also passed (440 Vitest).
- **Learnings:** any change to keyboard ownership must be tested with the input router installed and real focus (`userEvent`), not `fireEvent`, or focus-driven closes go unseen.

## 2026-11-26 — Players leave the in-match state when the match ends (playtest)
- **Branch / Commit:** `auto/match-ended`
- **Base / PR:** `auto/chat-all` (stacked on PR #112)
- **Lane:** A
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: a friend still showed "In a match" after a finished 1v1, and whispers to them were refused (`in_match`). Root cause: the door never heard when a match ended and kept seats for a fixed 21 minutes.
- **Changes:** the match server answers `GET /matches/{id}` (`live`, `ended`, 404 unknown, 400 bad id; private network only, untraced); a match closed by a server stop is not reported `ended`, and ends stay known at least 10 minutes. The door (`--match-status`, set in `deploy/compose.yaml` and `scripts/dev-door.sh`) asks every 5 s about matches with a fresh seat (16 at a time), clears an ended match's seats and presence, forgets seats past the 21-minute window, and warns at most once a minute when the server does not answer. Unknown and live matches keep their seats (anti-ghosting fail-safe).
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/chat-all`: see PR. New tests: door end-to-end against a fake match server (unknown and live keep seats, ended clears; fails with clearing disabled), server endpoint, registry and seat unit tests.
- **Fresh-Eyes Review:** no Critical. Important (fixed): a forced server stop reported live matches `ended`, which could unseat players whose match then restarted on the next process; `scripts/dev-door.sh` lacked the flag. Minor (fixed): stale ids polled forever, unbounded concurrency, silent failures, ends lost with short tickets, tracing spam, doc drift, test gaps, signed hex ids.

## 2026-11-26 — Plan: launcher page, social hub and three UI decisions
- **Branch:** `auto/plan-launcher-hub` (planning only, no code)
- **Decisions recorded (user, 2026-11-26):** `/mapeditor` and the menu's Map editor become admin-only; the in-game Friends window loses its Invite buttons; Settings stays out of the launcher dock.
- **Added:** BACKLOG Playtest Inbox items for the two UI changes; two epics with issue definitions, [launcher-page](issues/launcher-page.md) (ROADMAP order 5) and [social-hub](issues/social-hub.md) (order 6, ADR first), with open questions for the user.

## 2026-11-26 — Map editor for admins only (playtest decision)
- **Branch / Commit:** `auto/admin-map-editor`
- **Base / PR:** `auto/plan-launcher-hub` (stacked on PR #114)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: `/mapeditor` and the game menu's **Map editor** are admin-only; the command is unknown to others and missing from `/help`.
- **Changes:** `mapeditor` is an admin command (listed under **Admin commands**); `features/map-editor/access.ts` (`useAdmin`, `useMapEditorAllowed`) gates the menu button and the editor, which closes when access is lost; `mapEditorAllowed` in `state/map-editor.ts` also allows the local authoring server (`__map-editor/status` writable, `npm run dev`/`serve` only) so maps can be authored without a door, while the command stays admin-only everywhere.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/plan-launcher-hub`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): docs still presented the editor as open to everyone (README, BROWSER scenarios 19/20, the new scenario's test host). Minor (fixed): the editor stayed "visible" behind the render guard after logout; added guest/unprobed and real-logout tests and a test that `/mapeditor` stays unknown on the dev server.

## 2026-11-26 — No party invitations in the in-game Friends window (playtest decision)
- **Branch / Commit:** `auto/friends-no-invite`
- **Base / PR:** `auto/admin-map-editor` (stacked on PR #115)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) Playtest Inbox: remove the friend Invite action from the in-game Friends window; the ⋮ menu keeps Whisper, Remove and Block.
- **Changes:** `Friends({ invites })` (default on); `FriendsWindow` passes `invites={false}`; tests for the in-game menu items and the dock's Escape/refusal test now starting on Whisper.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/admin-map-editor`: see PR.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): a stale comment on refused invitations, scenario 16 now says to invite from the home screen, a `PlayOnline` test pins the home list's Invite to group.

## 2026-11-26 — Stable guest names (launcher page, Lane A slice)
- **Branch / Commit:** `auto/guest-names`
- **Base / PR:** `auto/friends-no-invite` (stacked on PR #116)
- **Lane:** A
- **Task:** [launcher-page](issues/launcher-page.md): "Play as a guest, with the guest's temporary `Guest#` name shown". The door drew a random `Guest#NNNN` per queue connection, so the page could not know it, and it changed on every reconnect.
- **Changes:** `door::auth::guest_handle_for(guest)` (`guest % 9999 + 1`) applied at hello for a holder without a handle (guests, and accounts without a name) and on logout revocation; the browser computes the same name with `guestHandle(id)` (`domain/matchmaking.ts`). Golden vectors shared by a Rust unit test and a Vitest test; the chat and identity tests now expect exact guest names. An admin clearing a name (`Command::Rename { handle: None }`) gives each open connection its browser's guest name too. Groundwork only: the launcher page slice shows the name (the `launcher-page` item stays open).
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/friends-no-invite`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (by design, next slice): `guestHandle` has no UI caller yet. Minor (fixed): the admin clear-name path drew a random guest name; PROTOCOL.md notes the cross-session linkability.

## 2026-11-26 — Launcher page (epic, Lane B slice)
- **Branch / Commit:** `auto/launcher-page`
- **Base / PR:** `auto/guest-names` (stacked on PR #117)
- **Lane:** B (pending human review)
- **Task:** [launcher-page](issues/launcher-page.md), ROADMAP order 5.
- **Changes:** `features/launcher-page/{LauncherPage,PartyStatus}.tsx` and styles; `AccountPanel` takes the guest name and leaves the privacy link to the page; `startRuntime` raises the page unless a join link or reload is joining a match (the loader no longer does, so entering early cannot be undone by the asset config arriving); `returnToHome` became `returnToLauncher` and works without character kits (the close-up behind the page needs a kit); game menu **Launcher page**; `arenaReady` shared with the loading screen; removed `StartScreen`, the customizer's pre-match branch and `PlayOnline` (its tests now drive the Play window).
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/guest-names`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): party refusals (`no_such_party`, `party_full`, `party_busy`, `rate_limited`) had lost their only display with `PlayOnline`; `PartyStatus` shows them (also to guests) with a test. Minor (fixed): a reload rejoin that ends before opening now shows the page; the page is a `section` (no nested `main`) and focuses **Enter the arena**; stale comments, an unused class and docs scenarios 14–27 and DEPLOYMENT now say launcher page.

## 2026-11-26 — Social hub: ADR and rules (epic slice 1)
- **Branch / Commit:** `auto/hub-rules`
- **Base / PR:** `auto/launcher-page` (stacked on PR #118)
- **Lane:** A
- **Task:** [social-hub](issues/social-hub.md) "Design first (ADR)".
- **Changes:** Proposed [ADR 0056](../docs/decisions/0056-social-hub.md): hub instances in the door beside the queue (identity, friends, blocks and chat are there), 40 players each, intent-only movement integrated by the door at 10 Hz, 40 m interest with enter/state/exit messages, blocks hide both ways, a `hub` chat channel, leaving for matches and rejoining after, a graybox plaza, and the JSON message contract. `arena_sim::hub`: `step`/`settle` (arena speed, plaza edge, a fountain and four columns), `spawn_point`, `in_interest`, `Intent::is_valid`, with tests.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/launcher-page`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed in the ADR): the move budget now amends ADR 0046 explicitly (separate 20/s budget, excess dropped); one `hub_state` per tick carries view changes and the door records them only when the outbox accepted it (a full-instance join no longer overflows the 32-message outbox); following is for friends and party-mates (`not_friends`). Minor (fixed): rename updates, block/unblock behaviour, refusal codes, door-side last instance, a note on the interest radius; `step` settles first (no overflow at `i32` extremes, tested), const asserts for column spacing, edge and tick ratio, one spawn place per player of a full instance.

## 2026-11-26 — Social hub: the door's hub service (epic slice 2)
- **Branch / Commit:** `auto/hub-door`
- **Base / PR:** `auto/hub-rules` (stacked on PR #119)
- **Lane:** A
- **Task:** [social-hub](issues/social-hub.md): server side and tests (joining, leaving, instance limits, interest filtering, handoff to a match and back, blocked players hidden, a full-instance load test).
- **Changes:** `door/hub.rs` (`Hubs`: instances of 40, placement by followed friend or party-mate, party, last instance, fullest with room; intents; one `hub_state` per tick with `enter`/`exit`, recorded only when the outbox took it; renames; blocks hide both ways); queue messages `hub_join`/`hub_move`/`hub_leave` and `hub`/`hub_state`/`hub_left`; a separate 20/s move budget (excess dropped); friends looked up in the store for following; seat and spectator tickets take players out of the hub; `hub` chat channel (logged-in only); `/metrics` gauges and tick time; `arena-bot --hub` load test; `--dev` doors allow 64 queue connections per address.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/hub-rules`: see PR. Load test (`a_full_hub_instance_stays_within_its_budget`, 41 bots, 3 s): 41 joined, 2 instances, about 11.4 KB/s per bot (max about 12 KB/s), 9.7 states/s, largest view 39, largest message 8.8 KB.
- **Fresh-Eyes Review:** no Critical. Important (fixed): hub states could fill the outbox and push out tickets, ready checks and chat (now they leave 12 slots); the view diff compared connections, so a rejoin under a new id between two states left a ghost (now by id and version, tested); renames were lost when a viewer's state was dropped (versioned, tested); hub chat honoured blocks one way only (both now, tested). Minor (fixed): a move flood past 80/s closes the connection; following checks the account still logged in and shares the invite budget; an offline friend gets `not_in_hub`; ids skip live ones after wrapping; docs say guests cannot be hidden, and ADR axes read ±1000. Not done: refusing a hub join while seated in a match (the in-match window can outlast the match by 21 minutes without `--match-status`, which would keep players out of the hub after a match).

## 2026-11-26 — Social hub: the page (epic slice 3)
- **Branch / Commit:** `auto/hub-web`
- **Base / PR:** `auto/hub-door` (stacked on PR #120)
- **Lane:** B (pending human review)
- **Task:** [social-hub](issues/social-hub.md): entering from the launcher page, interacting (chat, player menu), queues from the hub, returning after a match.
- **Changes:** `domain/hub.ts` (strict parsing of `hub`/`hub_state`/`hub_left`, the view kept by id with names and looks from `enter`, `wireAppearance` now shared with the match `Hello` encoder, `appearanceFromWire`, intents clamped, refusal words); the queue runtime's `hub` store, `joinHub` (quiet when no door), `leaveHub`, `moveHub` (newest intent, at most 10 a second, unchanged ones not resent); `runtime/hub.ts` (`enterHub`, `returnToHub`, `leaveHub`); launcher page Enter joins the hub; scoreboard/spectator Leave return to it; H window (`features/hub/HubWindow.tsx`); `hub` chat channel and tab; Play → Practice switches between hub and arena; the game menu's Launcher page leaves the hub.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/hub-door`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed, tested): a join refused with `no_name`, `rate_limited` or `bad_request` stayed "joining" (the join is now its own request kind, and any refusal while it was last asked ends it); moves overwrote whose refusal arrives next (they now go straight to the open socket); the H window offered Enter during a match (it now says the player returns after the match). Minor (fixed): a trailing timer sends a held intent, the hub fast path falls back to the queue parser, `enter`/`exit` are checked as arrays before use and duplicate ids are refused, words for `lost`, `no_name` and the rate limit, "Invite to group" as in Friends, docs say Enter the game.

## 2026-11-26 — Social hub: the rendered plaza (epic slice 4)
- **Branch / Commit:** `auto/hub-render`
- **Base / PR:** `auto/hub-web` (stacked on PR #121)
- **Lane:** B (pending human review)
- **Task:** [social-hub](issues/social-hub.md): seeing each other (look, nameplate, smooth movement), the graybox map.
- **Changes:** `arena-client/src/hub.rs` (page bridge `readHub`/`onHubIntent`/`onHubScreen`, strict view parsing, `Walk` prediction with `arena_sim::hub` and correction, plaza spawn and venue hiding, avatars with kits or a stand-in, interpolation, screen anchors); `appearance::Desired` hub specs; `character_animation` drives hub avatars as standing fighters; `present` draws the local player at its predicted hub place; page `state/hub-render.ts` (view JSON with render specs cached per look), `HubNameplates`, the combat HUD hidden in the hub.
- **Checks Observed:** `.agents/skills/iterate-game/scripts/run-critics.sh --auto --base auto/hub-web` and `./scripts/build-web.sh`: see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed, tested): a stopping player was pulled back to the door's lagging place (the page now says when the door has applied every intent sent, `settled`, and only then does a standing player settle); the hidden arena's walls and pillars still blocked the camera (the plaza now has its own camera obstacles, the only ones used in the hub); arrivals and departures in one state could share a kit actor (departures are freed first, and no slot means no avatar). Minor (fixed): a stand-in body shows until the kit is ready and then goes, an old kit goes when a look changes, legacy builds use stand-ins only, the spec cache resets with the kits, arena selection is cleared in the hub, the camera boom restarts on entering and leaving, a venue rebuilt in the hub stays hidden, a nameplate click waits for the player's row. Not done: turning is not interpolated, and the view JSON repeats each player's spec at 10 Hz (fine at 39 players).

## 2026-11-26 — Backlog cleared
- All outstanding BACKLOG items are implemented as a stack of PRs: #115 (map editor admin-only), #116 (no in-game invites), #117 and #118 (launcher page), #119 to #122 (social hub: ADR and rules, door service, page, renderer). Every Lane B change is pending human browser review in `docs/UI-REVIEW.md`; ADR 0056 is proposed, with the open questions answered provisionally.

## 2026-11-26 — Hub rubber-banding (playtest)
- **Branch / Commit:** `auto/hub-render` (PR #122; touches the door's hub too)
- **Lane:** A + B
- **Task:** the user saw rubber-banding walking in the hub.
- **Root cause:** the door applied the newest intent every tick while the page merged intents to 10 a second and the client predicted on its own clock, so the two started, stopped and turned on different ticks; the client only corrected past 3 m or when standing, so the drift showed as snaps (at every stop, and on curves).
- **Fix:** moves are numbered steps. The client sends one per hub tick while walking or turning; the door queues them (8 at most) and applies each once in order, acknowledging the last; the client starts each state from the door's place, replays the moves after the acknowledged one (exactly the door's arithmetic) and fades any small difference over about 150 ms. The page passes moves through unchanged; `arena-bot --hub` sends one per tick. ADR 0056 and PROTOCOL amended.

## 2026-11-26 — Client failed to start after a rebuild (playtest)
- **Branch / Commit:** `auto/hub-render` (PR #122)
- **Symptom:** "WebAssembly.instantiate(): Import #8 … `__wbg_arena_hub_intent_…`: function import requires a callable" on Enter the game.
- **Root cause:** not the code: `dist/pkg/arena_client.js` and `arena_client_bg.wasm` on disk matched, but Caddy's `file_server` sent no `Cache-Control`, so the browser reused the previous build's JS glue (heuristic freshness) with the new WASM, whose import names changed with the hub intent's new signature.
- **Fix:** `deploy/Caddyfile` sends `Cache-Control: no-cache` for the static files (revalidation; 304 when unchanged), verified on the running stack with `curl` (header present, `If-None-Match` → 304). `docs/DEPLOYMENT.md` notes it.

## 2026-11-26 — Hub chat lines broken apart (playtest)
- **Branch / Commit:** `auto/hub-render` (PR #122)
- **Symptom:** a hub chat line showed `[Hub] Name#0000` on one row (bold, centred for others' lines) and `: text` on the next.
- **Root cause:** chat lines carry their channel as a class (`chat-line hub`), and the H window's stylesheet styled a bare `.hub` (`display: grid`), which caught every hub chat line.
- **Fix:** the window's class is `hub-panel`; hub chat lines get their own colour (`--pal-leaf-5`); `tests/unit/hud-css.test.mjs` fails on any stylesheet styling a bare channel class (checked to catch the old rule and allow `.chat-line.hub`).
- **Checks Observed:** typecheck, Biome lint and format, palette check, `npm test` (56 Node, 58 Vitest files / 473 tests), `npm run build`.

## 2026-11-26 — Jumping in the hub (playtest)
- **Branch / Commit:** `auto/hub-render` (PR #122; rules, door, page and client)
- **Task:** the user could not jump in the hub: the first hub rules only walked, and the client dropped the jump key there.
- **Changes:** `arena_sim::hub::{Body, step_body}` (the arena's jump: ground only, `JUMP_SPEED`/`GRAVITY` run three times per hub tick, take-off step kept as momentum, no air steering; tested: 8 hub ticks, apex 1.32 m as in the arena); the door keeps a body per player, `hub_move` gains `jump`, `hub_state` gains this player's `y`, `vy`, `mx`, `mz` and each player's height; the page parses and forwards them; the client predicts and replays bodies (sending a move every airborne tick), draws heights, and plays the jump animations for the local player and others. ADR 0056 and PROTOCOL amended.

## 2026-11-26 — One jump for the arena and the hub (playtest)
- **Branch / Commit:** `auto/hub-render` (PR #122; sim, door, page, client)
- **Task:** the user found the hub jump unlike the match's, glitchy and slow-motion, and asked why they were not the same.
- **Root cause:** the hub re-derived the arena's motion at 10 Hz: bodies changed every 100 ms and were drawn as straight segments between, the jump animation read an upward speed changing in thirds held 100 ms, and others' heights came as 10 Hz samples.
- **Fix:** `arena_sim::motion::Motion` (carry, walk, jump, fall) is now the arena's own per-tick movement; the arena calls it (a seeded 50-match 3v3 headless run is byte-identical before and after) and the hub runs it at 30 Hz with the plaza's walls (`hub::step_body`, tested tick for tick against an arena fighter: 23 ticks, 1.32 m). The door moves everyone every tick and sends states every third (10 a second); moves are one per tick (budget 40/s, flood 160/s, 24 waiting). The client steps the local body in `FixedUpdate` and draws it with the fixed overstep like a match fighter; others' heights fall with the same gravity from the door's height and upward speed (added to each player's entry). ADR 0056 and PROTOCOL amended.

## 2026-11-26 — Launcher page: top bar, news, no friends list (user request)
- **Branch / Commit:** `auto/launcher-news`
- **Base / PR:** `auto/hub-render` (stacked on PR #122)
- **Lane:** A (news API) + B (page; pending human review)
- **Changes:** door `news.rs` (`GET /api/news`, admin `POST`/`DELETE /api/admin/news`, plain bounded cleaned text, newest first, 50 kept, atomic `news.json` in `--news-dir`, memory without; compose passes `/var/lib/arena/news`); page `domain/news.ts`, `state/news.ts`, `features/launcher-page/{News,AccountBar}.tsx` and a new layout (top bar with the account, the way in beside the news, footer); `AccountPanel` replaced by `AccountBar` (menu and dialogs); the friends list removed from the page.
- **Checks Observed:** see PR. Tests: news unit tests (cleaning, bounds, order, cap, restart, broken file), admin end to end in `tests/identity.rs` (public read, 401/403/422, post, author, delete 204/404), account bar tests (every former account-panel behaviour through the menu and dialogs), launcher-page tests (top bar, no friends list, party, news as plain text, empty and unavailable, admin post with refusal and delete with confirmation), news domain tests.
- **Fresh-Eyes Review:** no Critical. Important (raised with the user): with the friends list gone from the page and Invite off in the F window, friends can be invited only from the hub. Minor (fixed): news readers take a snapshot and never wait for a write's sync; `news.json` re-checked, sorted and capped on load, an unreadable file set aside and logged; the folder synced after the rename; titles turn line breaks into spaces; U+061C, U+2028 and U+2029 dropped; long words wrap in cards and notices; the menu takes focus, arrows move, Escape returns to the name, tabbing or clicking away closes it; a failed reload keeps the news shown; Cancel clears a news error; tests for those, the no-name dialog reopening, a 403 post, `long_body` and an over-limit body (400). Scenario 28 marked superseded.


## 2026-11-26 — Unit menus, chat size, and the hub decision (user request)
- **Branch / Commit:** `auto/frame-menus`
- **Base / PR:** `auto/launcher-news` (stacked on PR #123)
- **Lane:** B (pending human review); the hub rebuild decided in ADR 0057 and queued
- **Changes:** `state/unit-menu.ts` and `features/unit-frames/UnitMenu.tsx` (right-click menu on player, target, focus and team frames and friendly nameplates; enemy frames and nameplates keep focus); chat default 432 px with migration and launcher-height matching (`chatHeightCustom`); ADR 0057 (hub on the world server, accepted), ADR 0056 marked partly superseded; backlog: the hub epic in six slices, Inspect, Duel, the world-server rename.
- **Why the hub had no HUD:** ADR 0056 ran the hub in the door with no combat, so no fighter state existed to drive frames, bars or casting, and the HUD was hidden on purpose; ADR 0057 replaces that design.
- **Checks Observed:** see PR. Tests: `tests/ui/unit-menu.test.tsx` (items for a friend, a stranger, a bot and the player; reasons; invite sent; Edit layout picks the frame; Escape and outside click close; enemy frames focus), updated frame focus tests, chat size migration and launcher-height tests.
- **Fresh-Eyes Review:** two Critical, fixed: the menu never kept the keyboard (the focus policy returned it to the game, so Escape opened the game menu and arrows moved the character; now `data-keyboard-owner`, closing on blur, with a real-focus test that fails without it); and the menu followed the slot, not the unit, and its request outlived a match (now pinned to the unit's id and closed when the slot shows someone else, the match ends, spectating or layout editing starts). Important, fixed: placement measured and kept 8 px inside the screen; the height flag for older profiles comes from their saved height (a height of their own stays); the friends list is read when the menu opens, and guests, blocked players, pending requests and a waiting invitation are explained. Minor, fixed: unavailable items use `aria-disabled` and stay reachable; a few pixels of drift on a sideways grip drag do not set a height. Minor, left: Escape during a cast stops the cast first (as for the Friends menu); the layout sliders show the saved size rather than the attached size.

## 2026-11-26 — Approvals; Invite in the Friends window; menus keep the game's keys (user request)
- **Branch / Commit:** `auto/frame-menus` (added to PR #124)
- **Lane:** B (pending human review)
- **Changes:** every pending UI review through PR #124 recorded as approved by the user (`docs/UI-REVIEW.md`), except the in-game Friends window without Invite, which the user reversed; **Invite to group** back in the **F** window's ⋮ menu (`Friends` lost its `invites` option); the ⋮ menus and the unit menu no longer take keyboard focus (no `data-keyboard-owner`, no first-item focus, no close on blur), the game keeps moving and casting, items are clicked, and Escape closes the open menu first (`state/popup-menu.ts`, read by the input router before the windows and game menu); BROWSER scenarios 32–33 in the numbered list, 27 superseded.
- **Checks Observed:** see PR. Tests: Invite in the F window sends an invitation; with the input router installed, the canvas keeps focus while a ⋮ or unit menu is open, Escape on the canvas closes only the menu (window and game menu unchanged), Tab users' Escape still returns to the ⋮ button, a clicked Focus item works.
- **Fresh-Eyes Review:** no Critical. Important (fixed): a Tab user's Escape would have closed the ⋮ menu through the router without returning focus to its button in a real browser (the test passed only because jsdom batches the update); the router's close now refocuses the button when focus was inside the menu. Minor (fixed): the menu's Escape now comes before the custom lobby's; a stale `FriendsWindow` comment; the approval section no longer claims pending statements in ADR 0056, and BROWSER scenarios 21–32 now read approved. Minor (left): Escape during a cast or a key capture, or while typing, leaves the menu open (a second Escape closes it); an unrendered unit menu holds Escape until its effect clears it.

## 2026-11-26 — Party members' frames get the unit menu (user request)
- **Branch / Commit:** `auto/frame-menus` (added to PR #124)
- **Lane:** B (pending human review)
- **Changes:** `UnitMenuRequest` gains a party form (`{kind: "party", handle}`) for party members with no unit in this match; `PartyMate` frames open it; the menu closes when they leave the party; Invite greys "already in your party" for any party member; Focus greys "not in this match"; **Leave party** on one's own frame while in a party.
- **Checks Observed:** see PR. Test: the party-member menu's items and reasons, Whisper prefill, closing when they leave the party, Leave party sends `leave_party`.
- **Fresh-Eyes Review:** no Critical. Important (fixed): **Leave party** ignored the queue state, so leaving mid-search or in a ready check would have stopped the search for the whole party; it is now greyed while searching (and not offered in a custom lobby), as on the launcher, with a test. Minor (fixed): a party member's menu also closes when they join this match. Minor (left): the greyed party frame opens its menu by right-click only (not keyboard reachable); Whisper stays reachable from the Friends window.

## 2026-11-27 — Hub worlds: the arena's rules with a dynamic roster (ADR 0057 slice 1)
- **Branch / Commit:** `auto/hub-world-rules`
- **Base / PR:** `main` (base of the ADR 0057 stack)
- **Lane:** A (machine-verified)
- **Task:** BACKLOG epic "the hub has all the same UI and functionality as a match", slice 1 of [ADR 0057](../docs/decisions/0057-hub-on-the-world-server.md).
- **Changes:** `arena_sim::arena`: `Rules::{Match, Hub}`, `Occupant`, `Slot` (stable fighter id never reused, home, respawn tick), `MAX_ROSTER = 16`, `HUB_PLAYER_CAP = 12`, `HUB_RESPAWN_TICKS` (5 s); `Arena::hub()` with a training enemy per `hub::TRAINING_POSTS`; `join`/`leave` (leaving interrupts casts aimed at the leaver and drops held ones; arriving and standing up reset the slot's lag-compensation history); teams per slot (players friendly to each other, training enemies the only enemies); inputs for training enemies and vacant slots refused; no round end or clock; the fallen stand up at home; `restore_hub` with the shared `valid_hub_roster` check; the hub digest covers slots and the next id. `arena_sim::hub::plaza()`: the plaza as a `Layout` (regular hexagonal pillars inside the columns). Scratch arrays sized `MAX_ROSTER`.
- **Checks Observed:** see PR. Seeded `arena-headless --simulate --matches 50 --team-size 3 --seed 7 --per-match --json` identical to `main` except timing fields (same `combined_state_hash`). 16 tests in `crates/arena-sim/tests/hub_world.rs`; the reused-slot lag-compensation test was checked to fail without the history reset.
- **Fresh-Eyes Review:** no Critical. Important (fixed): `restore_hub` accepted training enemies with casts, held spells or a jump, which the rules would have carried out (now refused, tested). Minor (fixed): a failed `join` out of ids changed the world; `next_id == 0` accepted; vacant placeholders not pinned to the rules' own; plaza pillars poked outside the round columns (now regular hexagons, tested); `can_cast` agreed to non-players; `remaining_ticks` counted down and `relayout` was allowed in a hub; tests for held casts on leave, a full roster through `Arena::step`, id exhaustion and more restore refusals.
- **Next Recommended Slice:** ADR 0057 slice 2 (variable-roster snapshots, member join/leave relay) stacked on this branch.


## 2026-11-27 — Hub worlds on the wire (ADR 0057 slice 2)
- **Branch / Commit:** `auto/hub-world-protocol`
- **Base / PR:** `auto/hub-world-rules` (stacked on PR #129)
- **Lane:** A (machine-verified)
- **Changes:** `PROTOCOL_VERSION` 12 (Rust and `web/src/domain/network.ts`). `Welcome.hub`; `Snapshot.roster` (`WireRoster`, `WireSlot`, `WireOccupant`) between `scoreboard` and `events`, validated with the sim's `valid_hub_roster`, so any decoded world restores (`Snapshot::hub_arena`); `MAX_WORLD_FIGHTERS` = 16; `ServerMessage::Member(Box<Member>)` (variant 7) and `MemberLeft` (8), keyed by fighter id; `EncodedSnapshotBody::new` takes the roster; `Predictor::reconcile_hub` (movement only: casts and held spells stripped); deltas refuse worlds; event actor bound 16 (matches still refuse actors past their roster at decode). The match client skips roster snapshots and closes on a hub `Welcome` until slice 5.
- **Checks Observed:** see PR. Tests: 10 in `crates/arena-protocol/tests/hub_world.rs` (round trip and rebuild, size budget, refusals, welcomes, members, deltas, prediction with and without corrections), golden frames for variants 7 and 8, the roster layout and suffix, hub seeds in the fuzz test (asserting worlds were exercised and always rebuild), hub cases in the byte-equality test.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): hub byte-equality and worst-case events in `busy_world`; held spells stripped in hub prediction; client guard; negative tests (empty world, bad member handle and look, match event actor 6, a counted correction); docs on training enemies and version rules. Minor (queued): match prediction keeps held spells (backlog); slice 3 must rewrite blocked views; slice 5 must keep members out of the page's outbox eviction (ADR progress notes).

## 2026-11-27 — Hub worlds on the world server (ADR 0057 slice 3)
- **Branch / Commit:** `auto/hub-world-server`
- **Base / PR:** `auto/hub-world-protocol` (stacked on PR #130)
- **Lane:** A (machine-verified)
- **Changes:** `ticket::Role::Hub` and `issue_hub` (instance in `match_id`, team size 0); `TicketKey::sign`/`verify_signed` (label-separated HMAC); `world::World` (pure: attach into a free slot or back into one's own, 10 s grace, one input per tick with the match's folding through the shared `session::apply_frame`, `Member`/`MemberLeft`, blocks hiding players both ways with per-view hashes, idle end after a minute); `worlds.rs` (registry, `run_world`, `POST /worlds/report` signed, fresh and monotonic, with a body limit, applying blocks and answering reports with a draining flag; member frames a slow connection cannot take close it); `connection()` routes through a `Link` enum; `Arena::drop_aims` ends casts between a newly blocked pair; metrics `worlds_active`, `world_players`.
- **Checks Observed:** see PR. Tests: 13 world unit tests, 2 ticket tests, 6 WebSocket/HTTP tests in `crates/arena-server/tests/worlds.rs`, 1 sim test.
- **Fresh-Eyes Review:** no Critical. Important (fixed): a new world began with no blocks until the next report (the server now keeps the last list and starts worlds with it; tested end to end). Minor (fixed): casts at hidden slots refused like empty ones; casts between a newly blocked pair end; axum body limit on the route; one shared block set; `draining` in the reply; lost member frames close the connection; the map digest hashes the plaza layout; docs on presence hints, member resets, `connected`, ticket expiry and the door's duties. Minor (left): replay of a captured request within a minute of a server restart (accepted: it only restores an older block list until the next report).

## 2026-11-27 — The door places players in hub worlds (ADR 0057 slice 4)
- **Branch / Commit:** `auto/hub-world-door`
- **Base / PR:** `auto/hub-world-server` (stacked on PR #131)
- **Lane:** A (machine-verified)
- **Changes:** `door/worlds.rs` (pure placement: followed friend, party-mate, last world, fullest with room, new; 12 a world counting players the world still holds; confirmation by the directory within 20 s; block pairs per world; a ticket player id per queue connection); queue socket `world_join {friend?}` / `world_leave {}` and `world {instance, server, ticket, expires}`; `DirectoryState` (one signed exchange at a time, at most every 200 ms and every second while anyone is placed, a rising clock, tickets released only by an answer to an exchange started after them, expiry with `hub_unavailable`, one more exchange after the last player leaves); the request lists placed players, and the world server (`World::set_allowed`) refuses or removes anyone else; renames and logouts leave the world; `hub` chat by world (confirmed placements only); the old door hub and worlds refuse each other's joins; `followed_conns` shared with the old join.
- **Also fixed on `auto/hub-world-server` (PR #131):** world output delivered member frames ahead of the `Welcome` (found by this slice's end-to-end test).
- **Checks Observed:** see PR. Tests: 7 placement unit tests, 2 directory-state unit tests, 1 world allowed-list test, 5 door↔world-server WebSocket tests (`tests/hub_worlds.rs`: placement together, departure noticed, leave removes from the world and voids the ticket, following a stranger refused, no status means immediate tickets).
- **Fresh-Eyes Review:** no Critical. Important (fixed): draining could stick (exchanges now continue while draining); failed exchanges released tickets and never expired placements; a ticket outlived the door's placement, defeating blocks, leaving and renames (the placed-player list); replaced connections were never cleaned out of worlds; tests for the hold/release logic. Minor (fixed): unconfirmed placements heard hub chat; both hubs at once; under-counting players moved between worlds; stale reports after idle; back-to-back exchanges; the timing-sensitive test; the muddled placement test; indentation.

## 2026-11-27 — The hub is a network session with the full HUD (ADR 0057 slice 5)
- **Branch / Commit:** `auto/hub-world-client`
- **Base / PR:** `auto/hub-world-door` (stacked on PR #132)
- **Lane:** B (client and page; pending human review) with Lane A removals
- **Changes:** client `network::Session` (hub `Welcome`, `world_order`, `Received.world`, member relay per slot, `reconcile_hub`, world hash check, snapping reused slots), `lib.rs` (`MAX_ACTORS` = 16 visuals, hub arena restore, `unit_tags` by team, vacant slots hidden and left out of the published roster, `hub` flag, open picking on the plaza), `hub.rs` reduced to the venue swap; page: `world_join`/`world`/`hub_left` in the queue, world tickets joined like matches (never stored for resume), the whole HUD in a world without the round clock, team frames only for the party, hub roster validation (`worldRoster`), relays by engine actor (`withHandles`/`withTags`), up to 16 looks, member relays kept from eviction, the **H** window from the world's roster, hub banner texts; removed the door's hub (`door/hub.rs` down to `Left`, queue commands, movement loop, rate limits, metrics), the page's hub mode (`state/hub-render.ts`, `HubNameplates`), the renderer bridge (`readHub`, `onHubIntent`, `onHubScreen`) and the sim's door-only walking; `arena-bot --hub` ported to hub worlds.
- **Checks Observed:** see PR. New or rewritten tests: 3 client session tests, `tests/domain/hub.test.ts`, `tests/ui/hub.test.tsx`, door tests for worlds and retired messages, the identity test (accounts, follows, hub chat by world, a block hiding players inside the world end to end), the bot's world load test (13 bots, 2 worlds, ~14 KB/s per bot, 563 B largest frame).
- **Fresh-Eyes Review:** two Critical, fixed: the page treated a hub world as a match everywhere (no queueing, practice, customizer or launcher page in the hub; `inMatch` in `domain/network.ts` now excludes worlds, and the game menu has a hub branch with **Leave the hub**); hovering a 4th training enemy or 3rd player failed the engine boundary and showed the fatal error (hub tags now validated as such). Important, fixed: players at local index 6 and up could not be targeted from the page (`select_actor` bound now 16); Mend picked friends by parity (now by team); hub team frames used positional tags (now each unit's own). Minor, fixed: the plaza digest shared from `arena_sim::hub` so the hub's map check is right; a match after a hub clears the world's buffers; a target whose slot changed hands is dropped; the link outbox never evicts a protected frame; the idle banner offers a remembered match after the hub; dead hub focus code; comments; scenarios 29–30 retired. Minor, left: clicks on the plaza pick through the columns (the server still checks line of sight); a dropped door connection leaves the world link until the world server removes the player.

## 2026-11-27 — Hub worlds of 40: interest and deltas (ADR 0057 slice 6)
- **Branch / Commit:** `auto/hub-world-scale`
- **Base / PR:** `auto/hub-world-client` (stacked on PR #133)
- **Lane:** A (machine-verified), with the client's 44-fighter limit for human review
- **Changes:** `delta::SnapshotDelta` carries the roster (`roster_changed`) and world-sized rosters; `ServerMessage::WorldDelta { base, body }` (variant 9, protocol 13) with `WorldDelta::apply`; `World` sends per player the others within 40 m (kept to 44 m) and all training enemies (`unseen_by`), deltas against the last snapshot sent (`framed`), a full one every `WorldLimits::keyframe_every` (30) ticks, after `resend_full` (the world task calls it for a dropped frame) and when the roster's length changes; metrics `arena_world_deltas_total`, world ticks counted in `arena_tick_microseconds_total`; the client applies deltas to its last world snapshot (`skipped_deltas` when the base is missing); `HUB_PLAYER_CAP` 40, `MAX_ROSTER` 44, client `MAX_ACTORS` 44, page limits 44; `arena-bot --hub` applies deltas and reports their saving.
- **Checks Observed:** see PR. Measured: 41 bots, two worlds, ~6.4 KB/s per bot (33 KB/s in full), largest frame 1,495 B, 0 hash mismatches, 0 unapplied deltas; world ticks 202 µs mean over both worlds, 924 µs max, 0 overruns.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): a dropped arrival snapshot now forces a full one (the command path ignored drops); the client keeps a base for deltas only when its hash checked out; interest keeps who is seen by fighter id (a newcomer in a reused slot starts unseen); a compile-time check that a full world's arrivals each have a place; docs (tick mean over both worlds, why `RULES_VERSION` stays, the plaza notes); a world test of a delta chain while a player walks out of view and back. Minor (left): `frames_dropped` also counts frames for closing connections; 44 fighter visuals are built at startup even for a 1v1 (human review); member frames on a backed-up connection close it (a burst of 40 at an arrival is within the 64-frame queue).

## 2026-11-28 — Match prediction strips held spells
- **Branch / Commit:** `auto/predict-strip-held`
- **Base / PR:** `feat/hud-art-and-combat-feedback` (stacked on PR #137)
- **Lane:** A (machine-verified)
- **Task:** [BACKLOG](BACKLOG.md) — `Predictor::reconcile` kept `buffered_cast` (found in the ADR 0057 slice 2 review).
- **Changes:** `Predictor::reconcile` clears `buffered_cast` with `active_cast` before replaying, as `reconcile_hub` does; test `prediction_never_fires_held_spells` (Pulse held while walking, Rift Bolt held while standing), each case first shown to fire when replayed unstripped and observed failing without the fix; ADR 0058 notes what prediction strips.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): the test's "unstripped" precondition passed for the wrong reason (`walk()` presses Pulse itself, so it fired with or without the held spell); the replay now sends movement only, as `apply` does, and asserts the specific spend and GCD. Minor (fixed): a cast-time case; ADR 0058 line.
- **Learnings:** the test helper `walk()` carries `action: pulse(1)`; replays that bypass `Predictor::apply` must clear the action or they cast on their own. A cast-time spell held while moving is refused anyway, so its replay risk is standing still.
- **Next Recommended Slice:** the 1v1 challenge from the unit menu (door first, then the page).

## 2026-11-28 — 1v1 challenges: the door (ADR 0060, Lane A)
- **Branch / Commit:** `auto/challenge-door`
- **Base / PR:** `auto/predict-strip-held` (stacked on PR #138)
- **Lane:** A (machine-verified)
- **Task:** [BACKLOG](BACKLOG.md) — Challenge to a 1v1 from the unit menu (door half).
- **Changes:** `matchmaker_challenge.rs` (one open challenge each, 3 held, 30 s, a 2 s turn per attempt, busy rules, closing on decline, expiry, leaving, matching and separation); `Out::{Challenged, ChallengeSent, ChallengeEnded, StartChallenge}`; refusals `no_such_player`, `challenge_busy`, `challenge_gone`; queue socket `challenge {handle}` / `answer_challenge {from, accept}` and `challenged` / `challenge_sent` / `challenge_ended`; the door finds the target among confirmed placements in the challenger's world (not blocked, a unique name), prunes pairs no longer sharing a world on its tick, and issues the 1v1 through `start_match` (`Formed::Challenge`, `arena_door_challenge_matches_total`, dashboard panel); ADR 0060; PROTOCOL.md.
- **Checks Observed:** see PR. Tests: 7 matchmaker unit tests, strict parsing of the new messages, an end-to-end door↔world-server test (`an_accepted_challenge_takes_both_players_into_a_1v1`).
- **Fresh-Eyes Review:** no Critical. Important (fixed): two challengers sharing a (guest) name could both wait on one player, and an answer by name then picked one at random; the second is now refused `challenge_busy`. Minor (fixed): a block made after sending now ends the challenge (tick and acceptance check `together`, with `hidden`); a challenge the other way between the two ends quietly with the match; `withdraw_challenge`; PROTOCOL.md reasons and the general refusal list; an end-to-end decline. Minor (left): no per-pair cooldown after a decline (the 2 s turn and 3-held cap bound it); when both players are still in the hub but in different worlds the prune cannot tell who moved.
- **Learnings:** `Worlds::members` walks every placement, so anything a client can trigger on it needs a turn spent first; `until()` in the door tests skips other messages, so assert in the order the door sends (`match` before `hub_left`); the door loop's `now` is read before it waits, so it can be up to a 250 ms tick stale: tests of door time limits need that margin.
- **Next Recommended Slice:** the page's part (Lane B): the unit menu item, the cards and the notices.

## 2026-11-28 — 1v1 challenges: the page (ADR 0060, Lane B)
- **Branch / Commit:** `auto/challenge-ui`
- **Base / PR:** `auto/challenge-door` (stacked on PR #139)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) — Challenge to a 1v1 from the unit menu (page half).
- **Changes:** `domain/matchmaking.ts` (`challenged` / `challenge_sent` / `challenge_ended` parsed strictly, requests, `QueueState.challenges` / `challenging` / `challengeNotice`, `challengeText`); `runtime/matchmaking.ts` (challenge refusals attributed through `lastAsked = "challenge"` before the hub's `not_in_hub` swallow; a refused new challenge restores the one it would have replaced; `match` clears the accepted card); `UnitMenu` **Challenge to a 1v1** with reasons; `InvitePrompt` cards; BROWSER.md scenario 36; UI-REVIEW entry.
- **Checks Observed:** see PR. Tests: `tests/ui/challenge.test.tsx` (5), `tests/domain/challenge.test.ts` (3), unit menu tests updated for the new label.
- **Fresh-Eyes Review:** no Critical. Important (fixed): cards outlived the door's closing of a player's challenges (it tells only the other player): `match`, `hub_left` and `leaveHub` now forget them all; challenges both ways were misread (`challenge_ended` now follows which side each reason reaches, and `expired` picks the challenge due first by deadline); refusal attribution (replayed ignores' refusals checked first, challenge-only codes attributed even after another request, the pending request reset when the connection ends, and a challenge still on its way no longer greys the item for good). Minor (fixed): copy for one's own refused challenge, a clearer notice label. Minor (left): no countdown on the cards.
- **Next Recommended Slice:** rename the match server to the world server.

## 2026-11-28 — The match server is the world server (rename)
- **Branch / Commit:** `auto/world-server-rename`
- **Base / PR:** `auto/challenge-ui` (stacked on PR #140)
- **Lane:** B (deploy files to run on the user's stack; no rendered change)
- **Task:** [BACKLOG](BACKLOG.md) — rename the match server to the world server, as ADR 0057 names it.
- **Changes:** `crates/arena-server` → `crates/arena-world` (package, library and server binary `arena-world`; `arena-door` unchanged); `DoorConfig::{world_server, world_status}` and `--world-server` / `--world-status` (`--match-*` still accepted); Compose service `world`, image `arena-world:local`, Caddy and Alloy upstreams, scrape job and alerts `arena-world`, `world-server-health.json`; CI, `scripts/`, the iteration skill, AGENTS.md and the living docs; ADR 0057 records the rename, DEPLOYMENT.md the one-time `--remove-orphans`. Metric names unchanged.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): Grafana keeps a provisioned alert rule that leaves the file, so the old `arena-server-down` rule would have fired forever on an existing stack; `alerts.yaml` now deletes it (`deleteRules`). Minor (fixed): a doubled "world server" in ARCHITECTURE.md; the migration note drains the old container first (`stop -t 1230 server`); the roadmap's current row and `issues.json` title. Minor (left): the `--match-*` aliases have no unit test (observed: `arena-door --match-server … --match-status … --help` exits 0, an unknown flag fails); dated issue specs keep the old name.
- **Learnings:** a case-insensitive "match server" sweep also hits Rust `match server.…` expressions; review code lines (not comments) after any prose sed over source files.
- **Next Recommended Slice:** Inspect from the unit menu (left out of this run at the user's request), or a critic audit.

## 2026-11-28 — Challenge to a 1v1 in the Friends list
- **Branch / Commit:** `auto/friends-challenge` (with `docs/approve-challenges`: the user's approval of PRs #137–#141 and their notes)
- **Base / PR:** `auto/world-server-rename` (stacked on PR #141)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) — playtest note 2026-11-28: Challenge to a 1v1 in the Friends list.
- **Changes:** `Friends.tsx` `friendActions` takes `challengeable` (the friend's handle in the engine's hub roster, this page placed in a world, idle, no lobby, not already waiting on them); test in `tests/ui/challenge.test.tsx`; ADR 0060, UI-REVIEW.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the list subscribed to every HUD snapshot (now a string of the world's handles, so it renders only when they change); disconnected players are not offered; a test of the searching gate; merged imports.
- **Next Recommended Slice:** the HUD notes (cast bar inset, wider unit-frame cast bars, blurry training-dummy frames).

## 2026-11-28 — HUD notes: cast bar inset, wider frame cast bars, sharp glows
- **Branch / Commit:** `auto/hud-cast-bars`
- **Base / PR:** `auto/friends-challenge` (stacked on PR #142)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) — playtest notes 2026-11-28 (blurry dummy frames on hover, cast bar not inset, wider frame cast bars).
- **Changes:** `unit-frames.css`: the glow layer `.unit-frame::after` (a copy of the art at `z-index: -1`, lit by opacity and filtered alone; mirrored and bare variants), `--cast-trough-inset` padding on every cast track, `--cast-x`/`--cast-w` for frame cast bars; `spectator.css` glows moved to `::after`; ADR 0059 note; `tests/unit/hud-css.test.mjs` (2 tests, observed failing on the old stylesheets).
- **Checks Observed:** see PR. A static harness of the real stylesheets rendered in Windows headless Chrome (isolated profile) showed the fill inside the rim, the wider bar and the glow; not the game.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the glow faded in but vanished at once (the copy's filter now transitions too); spectator team lists gain room below each frame for the hanging cast bar; the nameplate's cast bar widens by the inset so its fill still lines up with the health bar; tighter test patterns. Minor (left): greyed frames (disconnected, party members away) still `grayscale` the whole frame, so they may blur when scaled the same way; a partly transparent edge in the art could let the lit copy show through (not seen in the render).
- **Learnings:** Playwright's own Chromium lacks system libraries in this WSL (needs sudo); Windows `chrome.exe --headless=new --screenshot` with `--user-data-dir` in the scratchpad, `--virtual-time-budget` (or images are missing) and `file://wsl.localhost/...` stylesheet URLs renders page CSS for a look.
- **Next Recommended Slice:** the practice flash before the hub.

## 2026-11-28 — No practice arena before the hub
- **Branch / Commit:** `auto/hub-cover`
- **Base / PR:** `auto/hud-cast-bars` (stacked on PR #143)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) — playtest note 2026-11-28: practice shows before the hub after a match or on entering.
- **Changes:** `enteringHub(hub status, link)` in `domain/hub.ts` (joining; or placed and the world link starting, connecting, or open without its first status); `features/hub/HubCover.tsx` (z-index 8, over the HUD, under loading, the launcher page and the center panel) mounted in `App.tsx`; tests in `tests/domain/hub-cover.test.ts` and `tests/ui/hub.test.tsx`.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): the cover lifted at the world's `Welcome` (status `waiting`), before any world snapshot was drawn, so practice could still flash; it now lifts only when the HUD snapshot's `hub` flag shows the world drawn. Minor (fixed): a branch covering a placed page with an idle link could have stuck forever (removed). Minor (left): a world server that opens the socket and never welcomes keeps the cover until the door's `hub_left`; the game menu (Shift+Tab) stays reachable above it.
- **Next Recommended Slice:** the pre-round countdown (rules and server first, then the HUD).

## 2026-11-28 — Pre-round countdown: server, protocol, client (ADR 0061, Lane A)
- **Branch / Commit:** `auto/round-countdown`
- **Base / PR:** `auto/hub-cover` (stacked on PR #144)
- **Lane:** A (machine-verified)
- **Task:** [BACKLOG](BACKLOG.md) — playtest note 2026-11-28: no countdown before matches.
- **Changes:** `Limits::countdown` (default 0) and `Session.starts_at`: the waiting phase holds a full match that many ticks; `ServerMessage::Countdown { ticks }` (variant 10, `MAX_COUNTDOWN_TICKS` a minute, protocol 14) to everyone at the start and to seats or spectators attaching during it (both tick paths); `arena-world --countdown-seconds` (0–60, default 5); the client's `countdown_ends` and `countdownMs` in its status; `parseStatus` validates it; bots ignore it; the smoke runs with 0; ADR 0061, PROTOCOL.md.
- **Checks Observed:** see PR. Tests: 2 session, 1 WebSocket, 1 protocol, 1 client.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the rules first moved one tick after the countdown announced (the phase turns on a waiting tick), now exactly on it; spectators' countdown adds their snapshot delay; the page's frame queue keeps a `Countdown` frame when it overflows (`isCountdown`); backlog wording. Found by the gates: the page's own `PROTOCOL_VERSION` (it encodes `Hello`) and the pinned golden frames also needed 14. Minor (left, for the display): `countdownMs` comes four times a second, so the page should count down locally from each value.
- **Learnings:** the match's waiting phase already holds everyone without touching the rules (snapshots at tick 0, inputs acknowledged and dropped, nothing predicted), so a countdown there needs no `RULES_VERSION` change.
- **Next Recommended Slice:** the page's countdown display (Lane B).

## 2026-11-28 — Pre-round countdown: the page (ADR 0061, Lane B)
- **Branch / Commit:** `auto/countdown-hud`
- **Base / PR:** `auto/round-countdown` (stacked on PR #145)
- **Lane:** B (pending human review)
- **Task:** [BACKLOG](BACKLOG.md) — playtest note 2026-11-28: no countdown before matches (display half).
- **Changes:** `countdownDeadline` (re-anchors only past half a second, so the count never steps back up) and `countdownSeconds` in `domain/network.ts`; the waiting banner during a countdown; `features/round-clock/MatchCountdown.tsx` (z-index 7, no pointer, 100 ms local tick) mounted beside the round clock; BROWSER.md scenario 37; tests in `tests/domain/countdown.test.ts` and `tests/ui/countdown.test.tsx`.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): spectators' banner still said "waiting for every player to join" under the countdown. Minor (fixed): the local tick stops at the deadline; the number hides at once when the countdown ends; hidden in the same exclusive modes as the round clock; `aria-live="off"`; the UI test steps a fake clock through 5…1, the no-step-back rule and the run-out.
- **Next Recommended Slice:** Inspect from the unit menu (the only open playtest item), or a critic audit.

## 2026-11-28 — Floating combat numbers do not overlap
- **Branch / Commit:** `auto/combat-text-stack`
- **Base / PR:** `auto/countdown-hud` (stacked on PR #146)
- **Lane:** B (pending human review)
- **Task:** the user's request of 2026-11-28: numbers that happen at the same time must not overlap.
- **Changes:** `assignLanes(entries, lanes, view)` (a new number's lowest lane, up to `MAX_LANES` = 6, whose screen box clears every number on screen; else the least covered; kept per id) and `laneOffset` in `domain/units/combat-text.ts`; `CombatText.tsx` keeps lanes in a ref (reset when no text shows) and sets `--lane-x`/`--lane-y`; `combat-text.css` translates by them and sizes the text by `--ui-scale`; tests in `tests/domain/combat-text-lanes.test.ts` and `tests/ui/combat-text.test.tsx`.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): lanes were first chosen by timing alone, so a number could land on one an earlier hit had already lifted, and on-screen rise depends on camera distance; lanes are now chosen by screen boxes against every number on screen; the text now scales with the interface scale like its lane spacing. Minor (fixed): a lane cap; lanes reset when no text shows.
- **Next Recommended Slice:** Inspect from the unit menu, or a critic audit.

## 2026-11-28 — The user approves PRs #142–#147
- **Branch / Commit:** `auto/combat-text-stack` (PR #147)
- **Lane:** docs
- **Task:** record the user's approval after their local playtest ("perfect all that checks out and passes").
- **Changes:** `docs/UI-REVIEW.md` approval entry; scenario 37 in `docs/BROWSER.md` marked approved.
- **Next Recommended Slice:** Inspect from the unit menu (the only open playtest item), or a critic audit.

## 2026-11-29 — Dark stone unit frames, sharp in game
- **Branch / Commit:** `feat/stone-unit-frames` (from the local trial branch `test/stone-unit-frame`)
- **Base / PR:** `main`
- **Lane:** B (approved by the user)
- **Task:** the user's new unit frame art, tried locally and approved.
- **Changes:** `prepare_ui_art.py` (hand-measured part boxes; a bare frame on its own canvas scaled to the portrait frame's trough height; `CRACK` closing so dark edge cracks stay opaque; a pre-shrunk sharpened ladder in `assets/ui/frame/`); `useFrameArt` and `pickFrameArt` (per-frame art by drawn device pixels, measured at most twice a second and on resize); `--frame-art` in the frame CSS; a drop shadow from the art's copy behind the frame (`--frame-shadow`), spectator glows keeping it; the portrait's side colour blended normally; provenance in `assets/README.md`.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** Critical (fixed): the user's scratch `test.html` had been staged by a broad `git add`; unstaged, left on disk. Important (fixed): the crack closing applied to every master, so rerunning the script would have filled gaps in the cast bar's and window frame's ornaments; it is now the unit frames' option only, and a full rerun reproduces every committed asset byte for byte. Minor (fixed): a measurement skipped by the throttle runs at the end of its window; a screen-density change is watched directly. Minor (left): no preload of a newly picked size (a frame may show its default art for a moment on the first switch).
- **Learnings:** browsers shrink large CSS background art with a fast filter that blurs fine detail (840 px drawn about 272 px); pre-shrinking with Lanczos and a light unsharp mask to about the drawn size is visibly sharper. A flood from the border of a dark master leaks into cracks that reach its edge; close the silhouette first. Windows `chrome.exe --headless=new --screenshot` renders the real stylesheets for a look from WSL.
- **Next Recommended Slice:** the same pre-shrunk ladder for the cast bar and window art, if the user wants them matched; Inspect.

## 2026-11-29 — Tab targeting in a cone in front of the camera
- **Branch / Commit:** `auto/tab-cone-targeting`
- **Base / PR:** `feat/stone-unit-frames` (PR #148); first of a stack of eight for the user's notes of 2026-11-29
- **Lane:** A + B (pending human review)
- **Task:** the user's note: Tab must look in a cone in front of the camera, Tab/Shift+Tab step forward/back (both bindable), a held Tab follows the camera onto a unit. All ten notes of 2026-11-29 were added to the Playtest Inbox.
- **Changes:** `x`/`z` (mm) on every roster entry of the engine's snapshot JSON (`arena-client/src/lib.rs`), validated in `bridge/snapshot.ts`; pure `inCone`/`stepTarget`/`centredTarget` in `domain/units/tab-targeting.ts`; `runtime/tab-targeting.ts` (`tabTarget`, `holdTab`, `stopTabHold`) wired from `dispatch` and `input-router.ts`; `previousTarget` action (default Shift+Tab, no longer reserved; spectating steps the camera back); [ADR 0062](../docs/decisions/0062-tab-targeting-cone.md) with update notes on ADRs 0007/0008 and the docs.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): a default Shift+Tab binding removed the keyboard's guaranteed way out of the canvas (ADRs 0007/0008) — Shift+Tab now still leaves when unbound, while the menu key is unbound or while loading, recorded in ADR 0062 with the docs updated; a slow Tab press retargeted to the centred enemy without any camera turn — the hold now needs a 3° turn. Minor (fixed): the hold ends at once on input cancel; tests added for dead enemies, the fallback without positions, blur, and the unbound-menu route. Minor (kept): `runtime/commands.ts` and `runtime/tab-targeting.ts` import each other (only inside functions).
- **Learnings:** the camera's ground forward is (−sin yaw, −cos yaw), the same convention as character facing (`spawn_facings`); the page's engine store updates at most every 80 ms, so a hold is re-evaluated at about 12 Hz.
- **Next Recommended Slice:** the cast bar gradient and smaller bar sparks (stacked).

## 2026-11-29 — Cast bar gradient, trough-centred fill, smaller sparks
- **Branch / Commit:** `auto/bar-sparks-cast-gradient`
- **Base / PR:** `auto/tab-cone-targeting` (PR #149), stacked
- **Lane:** B (pending human review)
- **Task:** the user's notes: cast bars need a gradient and are not inset exactly in the trough; smaller sparks on every status bar.
- **Changes:** `unit-frames.css` (per-side `--cast-trough-*` insets; a 90° amber→gold gradient under the shared light/shade on `.cast-fill` and `.nameplate-cast-fill`; smaller `.bar-spark`), `nameplates.css` (smaller nameplate sparks; the nameplate cast bar's ends from the per-side insets); `tests/unit/hud-css.test.mjs` pins all three.
- **Checks Observed:** see PR.
- **Learnings:** the cast bar art's 9-slice edge (from `prepare_ui_art.py`'s trough flood) is not the trough's visible dark edge: a lit lip sits inside the slice on the lit sides only, so an even inset reads as off centre. Measure the art's luminance across the trough before choosing insets.
- **Next Recommended Slice:** the settings redesign (stacked).

## 2026-11-29 — Settings redesign
- **Branch / Commit:** `auto/settings-redesign`
- **Base / PR:** `auto/bar-sparks-cast-gradient` (PR #150), stacked
- **Lane:** B (pending human review)
- **Task:** the user's note: redesign every settings section, the Keybindings layout above all; places for the new interface settings; the panel scrolls outside its border frame.
- **Changes:** `Settings.tsx` (grouped vertical tabs, section heading, scrolling body, the last section remembered), `controls.tsx` (`Group`, `Row`, `Check`), `InterfaceSettings.tsx` (Interface → General: interface scale, the home for the settings that follow), every section rebuilt on them, `BindingsEditor.tsx` rebuilt as a grouped table, `settings.css`; `Modal` and `MovableWindow` scroll an inner body; the old `.binding-list` styles removed.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): the new scrolling bodies clipped focus rings at their edges (the game menu's full-width buttons above all); the bodies now keep a 4 px inner margin. Minor (fixed): the map editor's own scroll inside the window body; base button hover rules beating the keycap and segmented hover styles; the bindings table's group titles as column headers (now a cell with a heading) and the empty message inside the table; the clear buttons unreachable on touch and under 24 px; four one-tab tablists (now plain navigation buttons with `aria-current`); every group a labelled region; slider values announced live; hard-coded V/Shift+V; the removed bar named by id; the lost bar limits; dead `.tabs`/`.layout-settings`.
- **Learnings:** a box drawn with a `::before` frame at `inset: 0` must never be the scroll container: the pseudo-element scrolls away with the content. Scroll an inner body instead. Radix `Dialog.Portal` reads its container at render, so a dialog rendered in the same pass as its `Theme` portals outside the theme (only matters for previews; the app opens dialogs later).
- **Next Recommended Slice:** health/resource text styles (stacked).

## 2026-11-29 — Health and resource text: actual, percentage, or on mouseover
- **Branch / Commit:** `auto/bar-text-style`
- **Base / PR:** `auto/settings-redesign`, stacked
- **Lane:** B (pending human review)
- **Task:** the user's note: two text styles for health and resource bars and a hover-only option, one setting for every frame, in Interface settings.
- **Changes:** `domain/units/bar-text.ts` (`barText`, preferences type and default); `Config.barText` with its validation; `UnitFrame` writes both bars with it and marks the frame `bar-text-hover`; CSS hides the values until the frame (or its entry button) is hovered or focused; Interface → General → Unit frames.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the unit tooltip now writes health and resource in the chosen style; the meters' value text matches what is shown; touch screens (no hover) keep the values.
- **Next Recommended Slice:** low health and low resource alerts as settings (stacked).

## 2026-11-29 — Low health and low resource alerts as settings
- **Branch / Commit:** `auto/low-alerts`
- **Base / PR:** `auto/bar-text-style`, stacked
- **Lane:** B (pending human review)
- **Task:** the user's notes: the low health alert as a setting in Interface settings; a similar, configurable low resource alert.
- **Changes:** `domain/units/alerts.ts` (`isLowHealth`/`isLowResource` with an `Alert` of enabled + threshold; moved from `health-effects.tsx`, whose fixed `LOW_HEALTH` is gone); `Config.alerts` with validation (thresholds clamped to 5–50, snapped to 5); `UnitFrame` and `Nameplates` read it; `.unit-frame.low-resource` pulse; Interface → General → Alerts.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): with reduced motion the low resource pulse stopped and left no cue; it now keeps a steady blue edge. Minor (fixed): the frame-effects test reads the default threshold from its source.
- **Next Recommended Slice:** nameplate settings (stacked).

## 2026-11-29 — Nameplate settings: scale, stacking, colours, target highlight
- **Branch / Commit:** `auto/nameplate-settings`
- **Base / PR:** `auto/low-alerts`, stacked
- **Lane:** B (pending human review)
- **Task:** the user's note: a Nameplates section in Interface settings with options such as scale, overlap behaviour/stacking, colours and the target highlight.
- **Changes:** `domain/units/nameplate-style.ts` (`NameplateStyle`, palette colour choices, pure `stackPlates`); `Config.nameplateStyle` with validation (kept apart from `nameplates`, whose visibility toggles keep held movement); `Nameplates.tsx` sets the layer's CSS variables, classes and `data-highlight`, and lifts stacked plates; `nameplates.css` scale, colour, highlight, enlarge and fade rules; Settings → Nameplates groups.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical. Important (fixed): stacking sized every plate as its bar and name only, so a pushed-up plate's cast bar covered the plate below (each plate now has its own box, with what hangs under it); plates at about the same depth traded places every frame (the order now carries over between frames, changing only past an 8 px dead band). Minor (fixed): only the target's box grows when enlarged; the fade check reused each plate's own `pressed` (free camera faded everything); plates never pushed past the top; the steady glow moved to the light's own layer so the low health pulse cannot override it; the scale slider's value text. Minor (kept): nameplates still hide while Settings is open, so their changes show once it closes.
- **Learnings:** jsdom normalises `calc(49.9% + -37px)` to `calc(49.9% - 37px)` when read back from `style.top`.
- **Next Recommended Slice:** cooldown number settings (stacked).

## 2026-11-29 — Cooldown numbers on or off
- **Branch / Commit:** `auto/cooldown-numbers`
- **Base / PR:** `auto/nameplate-settings`, stacked
- **Lane:** B (pending human review)
- **Task:** the user's note: cooldown numbers configurable in interface settings, on/off and a threshold (show the number if it is more than X seconds).
- **Changes:** `CooldownVisual.duration`; `cooldownNumber` and `CooldownNumbers` in `domain/abilities/cooldown-presentation.ts`; `Config.cooldownNumbers` with validation (0–30 s, half-second steps); `Cooldown.tsx` reads it through a ref so the per-frame paint never resubscribes; Interface → General → Cooldowns.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical or Important; the cooldown-length reading of the threshold was judged reasonable (it also hides numbers on the global cooldown at or above its length). Minor (fixed): the hint says the length is judged, not the time left; a stale comment.
- **Next Recommended Slice:** the layout editor's grid and snapping (stacked).
- **Update (same day):** the user asked to remove the threshold; cooldown numbers are on/off only (`CooldownNumbers = { enabled }`, `CooldownVisual.duration` dropped, a saved `minSeconds` is ignored).

## 2026-11-29 — Layout editor grid and snapping
- **Branch / Commit:** `auto/layout-grid`
- **Base / PR:** `auto/cooldown-numbers`, stacked (last of the stack of eight)
- **Lane:** B (pending human review)
- **Task:** the user's note: Edit layout mode needs a grid and a toggle for snapping into alignment.
- **Changes:** `LayoutGrid`/`GRID_SIZE`/`snapPoint` in `domain/layout/model.ts`; `useMovable(…, snap)` snaps drags and arrow steps (grid px; the editor window passes none); `Placed` passes the profile's grid; `LayoutGrid.tsx` and its `placement.css` rules; the Grid group in `LayoutSettings`; `Config.layoutGrid` with validation.
- **Checks Observed:** see PR.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): grid lines now start 12 px in (where frames stop), so a frame pushed to an edge sits on a line; frames centre on the screen's horizontal centre line too, which the grid draws; the snap hint says snapping works with the grid hidden.
- **Next Recommended Slice:** the user's review of the stack (#149 onward); follow-ups noted in the backlog (tab targeting line of sight; a live nameplate preview while Settings is open).

## 2026-11-29 — Nameplate inner corners, cast labels over the fill
- **Branch / Commit:** `auto/plate-cast-polish`
- **Base / PR:** `auto/layout-grid` (#156), stacked
- **Lane:** B (pending human review)
- **Task:** the user's notes while testing the stack: nameplate corners overlap; cast bar text on unit frames touches the top of the bar and does not fit.
- **Changes:** `nameplates.css` (`--plate-radius` 3 px outside, `--plate-inner-radius` 1 px for the fill, its shading and the hit trail's end, the target ring 4 px; a first square version was undone at the user's request; the cast label no longer sets its own inset or size); `unit-frames.css` (one rule puts `.cast-label` and `.nameplate-cast-label` over the fill's box using the per-side trough insets, `font-size: max(8px, 0.34 × bar height)`, line height 1); a CSS test pins both.
- **Checks Observed:** see PR.
- **Learnings:** an absolutely positioned child is placed against its parent's padding box, so a label with `inset: 0` in a padded cast trough ignores the padding that places the fill; give it the same insets as the padding.


## 2026-11-30 — Effects, buffs and debuffs in the rules and on the wire
- **Branch / Commit:** `auto/effects-rules`
- **Base / PR:** `main` (base of the `auto/effects-*` stack)
- **Lane:** A (machine-verified)
- **Task:** the user's request of 2026-11-30 (effects, buffs, debuffs, test spells); [ADR 0064](../docs/decisions/0064-effects-buffs-and-debuffs.md), proposed.
- **Changes:** `arena_sim::auras` (`Aura`, `Auras` fixed 16-slot set on `Combatant`, `aura_spec` table, `Controls`, speed and damage modifiers); crowd control gates in `Arena::advance` (stun, incapacitate, fear with `flee`/`binary_atan2`, silence, root, disarm), damage and healing over time pulses, modifiers, incapacitate breaks, auras cleared on death, removed with a hub leaver or a block; 14 test spells (`SpellId` 4–17); `Rejection`/`InterruptReason` `Stunned` and `Disarmed`; protocol 15 (`FighterState.auras` as `WireAuras`, `WireSpell` test spells, `u32` cooldown mask, `MASK_AURAS` in deltas), rules 9; prediction keeps only control and movement auras; world views hide auras cast by hidden players and cap events at `MAX_EVENTS`; client renumbers aura casters.
- **Checks Observed:** `./scripts/check.sh` pass (628 Rust tests, 58 Python, 80 Vitest files / 596 tests, PostgreSQL started by the script); `cargo run -p arena-headless --locked` winner 0; server smoke pass; `npm run build` pass; WASM clippy and `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** Important (fixed): a fear overrode a stun or root; prediction replayed damage over time (could predict a kill); hidden players' auras showed through a block. Minor (fixed): fear read positions mid-phase (now after the carry), `flee` overflow, worst-case hub frame now covers 16 auras per player, hub events capped at `MAX_EVENTS`, zero-damage pulses dropped, weapon check table, `MAX_ROSTER <= 256` assert, docs.
- **Learnings:** `Combatant` must stay `Copy` (clients copy fighters by value): keep per-fighter collections in fixed arrays. The delta codec's per-fighter cooldown mask was a `u8`, capping the kit at 8 spells.
- **Next Recommended Slice:** the test spells on the page (stacked `auto/effects-test-spells`).

## 2026-11-30 — Effect test spells on the page
- **Branch / Commit:** `auto/effects-test-spells`
- **Base / PR:** `auto/effects-rules` (#159), stacked
- **Lane:** B (pending human review)
- **Task:** the user's request of 2026-11-30: test spells for each new kind of effect (ADR 0064), usable in game.
- **Changes:** `write_spells_json` and `spell_power` over every `SpellId`; cast codes are `SpellId` order from 1 (`read_input`, `CAST_CODES`); `SPELL_KEY_LIST`, `KIT_ABILITIES`/`EFFECT_TEST_ABILITIES`/`CROWD_CONTROL_TEST_ABILITIES`, catalog entries; `offerAbilities` and `Config.offeredSpells` (new spells placed once per profile); tooltips without zero damage, Self range and Recharge None.
- **Checks Observed:** `./scripts/check.sh` pass (629 Rust, 58 Python, 80 Vitest files / 598 tests); headless winner 0; `npm run build`, WASM clippy and `./scripts/build-web.sh` pass; server smoke not applicable (no sim, protocol, server or bot change).
- **Fresh-Eyes Review:** Important (fixed): a 12-slot crowd control bar at the right edge overlapped the first bar below about 2470 px; it is now six slots in two rows. Minor (fixed): the legacy single-spell fill now runs only for profiles without `offeredSpells`; new bar ids checked against every slot; Recharge None; text variation selectors on symbols; a cross-language cast code test.
- **Learnings:** an empty action slot still takes its space when hidden, so a bar's width is its slot count, not its spells.
- **Next Recommended Slice:** the engine publishes each unit's auras to the page (`auto/effects-bridge`).

## 2026-11-30 — Each unit's buffs and debuffs reach the page
- **Branch / Commit:** `auto/effects-bridge`
- **Base / PR:** `auto/effects-test-spells` (#160), stacked
- **Lane:** A (machine-verified; no visible UI yet)
- **Task:** the user's request of 2026-11-30 (ADR 0064): the data the buff and debuff sections show.
- **Changes:** `write_auras_json` in the engine's snapshot JSON (roster, player, target); `domain/units/auras.ts` (validation, split and order, priority crowd control, time and sweep helpers, `aurasDiffer`); `validateCombatFields` and `combatEdgesDiffer` in `bridge/snapshot.ts`; `Entity.auras`.
- **Checks Observed:** `./scripts/check.sh` pass (630 Rust, 58 Python, 81 Vitest files / 603 tests); headless winner 0; `npm run build`, WASM clippy and `./scripts/build-web.sh` pass; server smoke not applicable.
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): refreshed auras deliver at once; tests for an expiring aura with no caster and a control aura without its control. Left for later: the page cannot tell a modifier's direction or size (tooltips use the spell's description).
- **Next Recommended Slice:** movable player buff and debuff sections (`auto/effects-player-auras`).

## 2026-11-30 — Movable player buff and debuff sections
- **Branch / Commit:** `auto/effects-player-auras`
- **Base / PR:** `auto/effects-bridge` (#161), stacked
- **Lane:** B (pending human review)
- **Task:** the user's request of 2026-11-30 (ADR 0064): movable player buff and debuff sections.
- **Changes:** `features/auras` (`AuraIcon`, `AuraRow`, `SAMPLE_AURAS`, `auras.css`); `PlayerAuras` with frames `playerBuffs` and `playerDebuffs` (top right, buffs above debuffs); `FrameRole`, defaults, validation and layout editor names.
- **Checks Observed:** `./scripts/check.sh` pass (630 Rust, 58 Python, 82 Vitest files / 605 tests); headless winner 0; `npm run build` and `./scripts/build-web.sh` pass; WASM clippy and server smoke not applicable (no Rust change).
- **Fresh-Eyes Review:** Important (fixed): the time text used the darkest sand swatch (dark brown); a section's empty width blocked arena clicks (now `pointer-events: none` outside the editor, icons opt in, pinned in `hud-css.test.mjs`). Minor (fixed): the icon image's size inside its edge, keys without the list index (an expiring aura no longer remounts the rest), debuffs default lower so two rows of buffs clear them, a spectating test.
- **Learnings:** `.placed` turns pointer events on for its whole box; HUD frames that are mostly empty space must turn them off outside the editor (the cast bar and unit tooltip do too).
- **Next Recommended Slice:** buff and debuff rows on target, focus, party and enemy frames with crowd control on portraits (`auto/effects-frame-auras`).

## 2026-11-30 — Buff and debuff rows on unit frames, crowd control in portraits
- **Branch / Commit:** `auto/effects-frame-auras`
- **Base / PR:** `auto/effects-player-auras` (#162), stacked
- **Lane:** B (pending human review)
- **Task:** the user's request of 2026-11-30 (ADR 0064): target, focus, party and enemy frames need buff and debuff sections; highlight crowd control in portraits.
- **Changes:** `UnitAuras` (debuffs then buffs, out of the frame's box: under the cast room on target and focus, beside list frames); `priorityControl` in every `UnitFrame` socket (`.crowd-controlled`, arcane glow, symbol, label, time; the name plaque without a portrait); the frame button's label names the crowd control; `AuraIcon` tooltips off for layout samples.
- **Checks Observed:** `./scripts/check.sh` pass (630 Rust, 58 Python, 83 Vitest files / 609 tests); headless winner 0; `npm run build` and `./scripts/build-web.sh` pass; WASM clippy and server smoke not applicable (no Rust change).
- **Fresh-Eyes Review:** Important (fixed): the target's cast bar covered the rows; rows in flow changed the measured frame size, so frames moved as auras came and went. Minor (fixed): crowd control outranks the low health socket pulse explicitly, a long "Incapacitated" wraps, screen readers hear the crowd control on the frame's button, spectator note, tests (disconnected units, button label, rows out of flow).
- **Learnings:** anything added to a `Placed` frame's flow changes its measured size and with it its position (placement is a fraction of the free space); hang extras outside the box as the cast bar does.
- **Next Recommended Slice:** the crowd control alert on the player's HUD (`auto/effects-cc-alert`).

## 2026-11-30 — Crowd control alert on the player's HUD
- **Branch / Commit:** `auto/effects-cc-alert`
- **Base / PR:** `auto/effects-frame-auras` (#163), stacked (last of the `auto/effects-*` stack of six)
- **Lane:** B (pending human review)
- **Task:** the user's request of 2026-11-30 (ADR 0064): a crowd control alert for the player UI.
- **Changes:** `ControlAlert` (movable frame `controlAlert`, centred at y 0.36; symbol, label, time, draining bar; arcane for losing control, ember otherwise; one always-mounted assertive live region); `alertControl`, `ControlAlertPreferences` and `Config.controlAlert` (on/off, any or losing control only) in Interface → General → Alerts.
- **Checks Observed:** `./scripts/check.sh` pass (630 Rust, 58 Python, 84 Vitest files / 613 tests); headless winner 0; `npm run build` and `./scripts/build-web.sh` pass; WASM clippy and server smoke not applicable (no Rust change).
- **Fresh-Eyes Review:** Important (fixed): a live region mounted already filled is often not read, so the first stun could go unannounced; the region now stays mounted and only its text changes (a plain `aria-live` span, since the chat's refusals already use `role="alert"`). Minor (fixed): default lowered to clear the top-centre messages at 800×600, `losesControl` reused.
- **Learnings:** a page-wide test querying `getByRole("alert")` breaks when another always-mounted alert region exists; prefer `aria-live` without a role for regions that stay mounted.
- **Next Recommended Slice:** the user's browser review of the stack (scenarios 47–50); follow-ups in the backlog (diminishing returns, dispels, immunities, icons for the test spells).

## 2026-12-12 — Class kits slice 0.1: mechanics matrix
- **Branch / Commit:** `auto/class-mechanics-matrix`
- **Base / PR:** `main` (first slice of the class kits stack)
- **Lane:** A (docs and planning only)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.1 (ADR 0091).
- **Changes:** `planning/CLASS-MECHANICS.md`: 65 mechanics rows with the classes, abilities, status in code and building slice; all 180 "New mechanics" bullets across the nine kits mapped (0 unmatched). The plan gains slice 1.15 (aura rules and fear variants), a note that each Phase 1 slice builds its matrix rows, and the default "no preparation phase" (question for the user in `BACKLOG.md`).
- **Checks Observed:** `./scripts/check.sh` and `cargo run -p arena-headless --locked` through `run-critics.sh --auto --base main`: pass (737 Rust tests, 60 Python, 91 Vitest files / 653 tests; headless winner 0). Smoke, web build and WASM not applicable (no code change).
- **Fresh-Eyes Review:** Important (fixed): the matrix pointed M65 at a slice 1.16 the plan does not add (now "deferred, user decision"); a stale "copy these into the plan" note. Minor (fixed): missing M09 mappings, two class counts, Bloodbinder's school, "usable while moving" split across 1.8 and 1.13, a scope note repeating the plan.
- **Learnings:** the kits lean hardest on area shapes and caps, ground zones, DR, schools, resources, Break Free and root removal (all nine classes each); Gladiator's pilot needs 0.4, 1.1–1.9 and 1.13 but not 1.10–1.12, 1.14 or 1.15.
- **Next Recommended Slice:** 0.2, combat data files and loader (`auto/class-data-loader`).

## 2026-12-12 — Class kits slice 0.2: combat data files and loader
- **Branch / Commit:** `auto/class-data-loader`
- **Base / PR:** `auto/class-mechanics-matrix` (#177), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.2 (ADR 0091, ADR 0092 proposed).
- **Changes:** `assets/data/combat.toml` (global rules, DR steps and proposed 20 s window, area caps, modifier limits, haste step) and `assets/data/classes/{plaguedoctor,test}.toml` (health, resources, colour, guide placeholder, every spell's numbers); `arena_sim::data` parses them (serde, unknown fields rejected), validates them and hashes them (FNV-1a data version, logged per match by arena-world and printed by arena-headless); `spells.rs` and the old constants read from data with identical values.
- **Checks Observed:** `run-critics.sh --auto` pass (755 Rust, 60 Python, 91 Vitest files / 653 tests; headless winner 0; server smoke; WASM clippy); `./scripts/build-web.sh` pass (315 static resources). `npm run build` not applicable (`web/` unchanged).
- **Fresh-Eyes Review:** Important (fixed): more than 4 effects validated then panicked in the aura table (now rejected); tests compared the shipped files to the old numbers, so a retune would break them (now a frozen fixture in `crates/arena-sim/tests/fixtures/combat-data-0.2/`). Minor (fixed): negative tests for every validated rule, runtime clamps and haste step moved into data, Mana-only costs until 0.5, saturating sums, `.gitattributes` LF for data, startup validation in arena-world.
- **Learnings:** tests about rules load a frozen fixture, never `assets/data`, so tuning never breaks them; sim state hashes (3v3 seed 7 `f9cd9e0039bf1b94`) are a quick no-behaviour-change proof against `main`.
- **Next Recommended Slice:** 0.3, one spell list (`auto/class-spell-list`).

## 2026-12-12 — Class kits slice 0.3: one spell list
- **Branch / Commit:** `auto/class-spell-list`
- **Base / PR:** `auto/class-data-loader` (#178), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.3 (ADR 0093 proposed).
- **Changes:** `SpellId` is a `u16` index into the data (class order, then ability order; today's 18 keep their numbers); the 7 hand copies are gone and the page reads `web/src/generated/spells.js` (written by a Rust test, stale check in `check.sh`), tooltip numbers filled from data; cooldowns travel as a varint list of (gap, ticks) for spells cooling down, so the 32-spell limit is gone (`MAX_SPELLS` 1024); `Welcome.data` carries the combat data version and clients and bots refuse a mismatch; protocol 15→16, rules 9→10.
- **Checks Observed:** `run-critics.sh --auto` pass (768 Rust, 60 Python, 72 node, 92 Vitest files / 660 tests; headless winner 0; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): allocation-free cooldown encoding, `checked_sub` on unsorted entries, `ARENA_WRITE_GENERATED` must be `1` and is refused under CI, test payloads built with postcard (valid past 127 spells), cached attack id, bots count a data mismatch, a test for the full-snapshot fallback.
- **Learnings:** `Combatant` is no longer `Copy` (cooldowns are a `Vec`); a 3v3 `--simulate` hash comparison against the parent commit proves index assignment kept behaviour.
- **Next Recommended Slice:** 0.4, health and resources at scale (`auto/class-health-scale`).

## 2026-12-12 — Class kits slice 0.4: health and resources at scale
- **Branch / Commit:** `auto/class-health-scale`
- **Base / PR:** `auto/class-spell-list` (#179), stacked
- **Lane:** A, with a Lane B part (HUD number formatting, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.4 (ADR 0094 proposed).
- **Changes:** health, amounts and costs are `u32` in sim, wire (varints), client and page (amounts capped at 4,000,000 by the loader, maths in `u64`); each fighter carries up to 4 resources from its class file, each with its own regen and decay (Plague Doctor gains Toxicity); health 30,000 with amounts ×300 (proposed); `web/src/domain/numbers.ts` formats exact values with separators and floating text short from 10k; protocol 16→17, rules 10→11.
- **Checks Observed:** `run-critics.sh --auto` pass (775 Rust, 60 Python, 72 node, 93 Vitest files / 668 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings (the smoke's lack of hits is spawn distance, ~94 m, versus a 4 s run, not a regression). Minor (fixed): scaling marked proposed, ADR wording, delta tests for resource slot 1 and health over 65,535, combat text bounded, a Blight test no longer pinned to tuning, no `Vec` in `Resources::start()`, plan text.
- **Learnings:** a delta checks values against the fighter's pool, so tests of big pools go through the rules' `from_sources` data, not the shipped files.
- **Next Recommended Slice:** 0.5, classes and per-player kits (`auto/class-kits-per-player`).

## 2026-12-12 — Class kits slice 0.5: classes and per-player kits
- **Branch / Commit:** `auto/class-kits-per-player`
- **Base / PR:** `auto/class-health-scale` (#180), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.5 (ADR 0095 proposed).
- **Changes:** class files for all nine roster classes plus `test` (eight `playable = false` with no abilities until Phase 3; health, resources, colours and melee swings from the kit files); `includes` shares abilities by reference (`test` includes `plaguedoctor`); each fighter has a class and casts only from its kit (`NotInKit`, checked on cast, hold, restore and in prediction); the door signs every seat's class into tickets (unknown or unplayable refused), defaulting to `test`; the page validates and sizes each unit by its own class; protocol 17→18, rules 11→12.
- **Checks Observed:** `run-critics.sh --auto` pass (790 Rust, 60 Python, 72 node, 93 Vitest files / 670 tests; headless winner 0; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): the page checked every unit against the player's class (would throw once classes differ), proposed markings, signed-ticket and restore tests for classes outside the kit, deploy note (door and world ship together).
- **Learnings:** default matches reproduce the parent build's telemetry field for field across 20-match batches at team sizes 1 to 3, a stronger no-behaviour-change proof than state hashes once the hash gains new fields.
- **Next Recommended Slice:** 0.6, spell-aware combat events (`auto/class-spell-events`).

## 2026-12-12 — Class kits slice 0.6: spell-aware combat events
- **Branch / Commit:** `auto/class-spell-events`
- **Base / PR:** `auto/class-kits-per-player` (#181), stacked
- **Lane:** A, with a Lane B part (lightning only for its spell, feedback line text; pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.6 (ADR 0096 proposed).
- **Changes:** `Hit` and `Healed` carry a `Source` (spell, periodic, auto attack, environment); new events for aura applied/refreshed/removed, crowd control applied/broken, interrupts naming the interrupter, and deaths naming killer and spell (the scoreboard credits killing blows from `Died`); absorbed, dispelled, displaced and summoned are reserved on the wire; the client's damage-value guess is gone and the lightning fires only for spells with `vfx = "lightning"`; `fit_events` keeps snapshots within 256 events; protocol 18→19.
- **Checks Observed:** `run-critics.sh --auto` pass (808 Rust, 60 Python, 72 node, 93 Vitest files / 671 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): event cap on match ticks, stricter decode for interrupts, broken auras and spell sources, practice feedback note, ADR notes on `vfx` changing the data version and on health costs keeping killing blows.
- **Learnings:** the HUD reads auras from snapshots, so clearing auras without removal events (death, hub leave) leaves no stale icons; events are for logs and effects, not state.
- **Next Recommended Slice:** 0.7, class choice in the game (`auto/class-choice-ui`, Lane B).

## 2026-12-12 — Class kits slice 0.7: class choice in the game
- **Branch / Commit:** `auto/class-choice-ui`
- **Base / PR:** `auto/class-spell-events` (#182), stacked
- **Lane:** B (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 0.7 (ADR 0097 proposed).
- **Changes:** class picker (Melee / Caster / Healer, then Test kit; names in class colour, chosen entry with a full tinted border; classes in development shown but not choosable; ARIA radio keys) in the Play window's Class tab, the Queue and Host tabs, the custom lobby and both challenge cards; choice saved in local storage (`arena.class.v1`) and sent with `set_class` and on queue, lobby and challenge messages; the door refuses unknown or unplayable classes (`unknown_class`, `class_unavailable`) and signs the holder's class into tickets; bots pick a playable class from their seed; the spellbook and bars show only the player's kit; class files gain `summary`.
- **Checks Observed:** `run-critics.sh --auto` pass (813 Rust, 60 Python, 73 node, 95 Vitest files / 691 tests; headless winner 0; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): offline-queued requests resent an old class, focus return after a mouse pick and on the challenge list, ARIA radio arrow keys, a challenger's later class change pinned by a test, Test kit summary, self-contained CSS, `aria-controls`.
- **Learnings:** the door keeps one class per connection (`holder.class`), set only by the checked `set_class`, and reads it at ticket time, so every flow (requeue, lobby start, rematch, challenge) picks up the latest valid choice without its own check.
- **Next Recommended Slice:** 1.1, wire the written-but-unused code: diminishing returns and conditions (`auto/mech-dr-conditions`).

## 2026-12-12 — Class kits slice 1.1: diminishing returns, conditions, passives
- **Branch / Commit:** `auto/mech-dr-conditions`
- **Base / PR:** `auto/class-choice-ui` (#183), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.1, matrix rows M02–M04 (ADR 0098 proposed).
- **Changes:** diminishing returns per fighter for seven kinds (control → kind map, steps and proposed 20 s window in `combat.toml`; immune applications emit `ControlResisted` and don't count; same-tick order by actor; refreshes keep the longer time); cast conditions and `Conditional` effect branches with per-aura scaled amounts; class `[[passives]]` merged with damage-done auras and clamped to `modifier_limits`; crit and resilience behind `enabled = false`; test-class fixtures and a headless mechanics scenario; protocol 19→20 (DR on the wire for hash checks), rules 12→13.
- **Checks Observed:** `run-critics.sh --auto` pass (837 Rust, 60 Python, 73 node, 95 Vitest files / 691 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): refresh shortening a running control, tests pinning shipped DR steps, uncapped passive totals, rejection tests for nesting depth and limits, ADR wording and open items (cast-gate refusal, seed in snapshots before crits), spell power helpers counting branches.
- **Learnings:** DR is recorded when a control lands (so early breaks still count) and resisted controls still deal their damage. A re-run of `check.sh` after the bookkeeping edits failed once on an unrelated flaky test (`tests/ui/account.test.tsx` expected "2 minutes ago" for a match ended exactly 120 s earlier; a wall-clock step under WSL made it "1 minute"); the fixture now ends 150 s earlier, and `check.sh` passed again (837 Rust, 691 Vitest, 73 node, 60 Python).
- **Next Recommended Slice:** 1.2, melee auto attacks (`auto/mech-auto-attacks`).

## 2026-12-12 — Class kits slice 1.2: melee auto attacks
- **Branch / Commit:** `auto/mech-auto-attacks`
- **Base / PR:** `auto/mech-dr-conditions` (#184), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.2, matrix rows M05, M06 (ADR 0099 proposed).
- **Changes:** fighters whose class has a weapon swing on a timer from class data (damage and `OnSwing` resource gains from data, no cleave, no crit), stopped by timed casts, disarm, stun, incapacitate and fear but not silence, root or movement; an engaged target per fighter (a cast at an enemy, or the last swing) with auto-pick of the nearest enemy in reach that is not incapacitated, and casting an incapacitate clears the engagement; `weapon = true` replaces the "any Physical damage" heuristic (same spells); `Source::AutoAttack` hits, decode only from armed fighters; hub has auto attacks off; `test_melee` fixture class (`fixture = true`, never offered to players by the door); protocol 20→21, rules 13→14.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (861 Rust, 60 Python, 73 node, 95 Vitest files / 692 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** two rounds. Important (fixed): players could choose the `test_melee` fixture in public queues (door now uses `offered_class`); swings broke a teammate's incapacitate on the nearest enemy (engaged target); then a fighter's own incapacitate cast was broken by its next swing (casting one clears the engagement). Minor (fixed): dead attackers, fresh rounds, hub off, stealth TODO, ADR notes.
- **Learnings:** with no selected target on the wire, automatic melee must avoid damage-breakable controls; a selected target in `InputFrame` is the later fix (ADR 0099).
- **Next Recommended Slice:** 1.3, area resolution (`auto/mech-area`).

## 2026-12-12 — Class kits slice 1.3a: area shapes, caps and friendly rules
- **Branch / Commit:** `auto/mech-area`
- **Base / PR:** `auto/mech-auto-attacks` (#185), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.3a (1.3 split into a/b/c), matrix rows M07, M08, M12 (ADR 0100 proposed).
- **Changes:** `[abilities.area]` with shapes around caster, around target, cone, line and chain in integer geometry (fixed-point trig, `i128` distances); sides, caps, nearest or lowest-health order and per-unit condition filters; caps validated against `combat.toml` (interrupts and slows count as CC; harmful modifiers reach enemies only; area damage needs a 15 s cooldown, proposed); `FriendlyNotSelf`; 12 area fixtures on `test_melee`; kit limit 33 abilities; frame limit 16 → 32 KiB with a server-side guard; protocol 21→22, rules 14→15.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (893 Rust, 60 Python, 73 node, 95 Vitest files / 692 tests; headless winner 0 and area scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): hub snapshots could pass the 16 KB frame limit with full-size kits and only the client checked it. Minor (fixed): TEMPLATE wording, interrupts and slows in area caps, harmful modifiers enemies only, a misleading `contains` arm, "within rounding" edges.
- **Learnings:** per-fighter wire state multiplies by 44 in the hub; check the frame budget whenever a slice adds per-fighter state.
- **Next Recommended Slice:** 1.3b, ground-point targeting (`auto/mech-ground-target`).

## 2026-12-12 — Class kits slice 1.3b: ground-point targeting
- **Branch / Commit:** `auto/mech-ground-target`
- **Base / PR:** `auto/mech-area` (#186), stacked
- **Lane:** A, with a Lane B part (aiming reticle, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.3b, matrix row M09 (ADR 0101 proposed).
- **Changes:** `WireAction::CastAt { spell, point }` in floor millimetres; `Ground` target type with an `AtPoint` area circle; the server checks range, open floor and line of sight at cast start and again at completion, refusing with `OutOfRange`, `InvalidPoint` or `LineOfSight`; held and active casts carry the point (hashed); aiming reticle in the client (gold placeable, ember not), confirm by click or the key again, cancel by right-click or Escape, optional "cast ground spells at the cursor" setting; ground fixtures on `test_melee`; protocol 22→23, rules 15→16.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (919 Rust, 60 Python, 74 node, 95 Vitest files / 695 tests; headless winner 0 and ground scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): "Aim at the ground" never reached the page, because refusals arriving while aiming were skipped and the baseline moved on. Minor (fixed): aiming now ends with the round and the preview, an Escape right after confirming no longer cancels the new cast, one refusal string, a test comment.
- **Learnings:** `observeCastResult` compares consecutive snapshots, so any state that makes it return early must still surface refusals.
- **Next Recommended Slice:** 1.3c, telegraphs and ground zones (`auto/mech-zones`).

## 2026-12-12 — Class kits slice 1.3c: telegraphs and ground zones
- **Branch / Commit:** `auto/mech-zones`
- **Base / PR:** `auto/mech-ground-target` (#187), stacked
- **Lane:** A, with a Lane B part (ground decals, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.3c, matrix rows M10, M11 (ADR 0102 proposed).
- **Changes:** areas take `delay_ms`/`warn_ms` (telegraph markers on the wire, resolved exactly at the delay on whoever is inside) and an optional `zone` with duration, interval, `Nearest`/`FirstIn` slots and rules `Tick`, `Inside`, `Enter`, `FirstEnter`, `Leave`, `End` per side; areas stay where they land and outlive the caster; a recast replaces the old area; one team zone per kit; up to 8 effects per ability; `AreaResolved` event; `fit_events` drops aura events, then periodic hits; client draws ember (enemy) and teal (ally) ground decals; protocol 23→24, rules 16→17; worst-case frame 20,009 bytes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (941 Rust, 60 Python, 74 node, 95 Vitest files / 695 tests; headless winner 0 and zone scenario; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): Enter and Leave rules never ran at runtime. Minor (fixed): one team zone per kit enforced, recasts and hub respawns no longer leave inside auras behind, take-off ignores side changes, replacement asserted, inside auras refresh at half time instead of every tick.
- **Learnings:** zone holders are recomputed from who is inside each tick, so slots free on leave and death without bookkeeping.
- **Next Recommended Slice:** 1.4, shields and modifiers (`auto/mech-shields`).

## 2026-12-12 — Class kits slice 1.4: shields and modifiers
- **Branch / Commit:** `auto/mech-shields`
- **Base / PR:** `auto/mech-zones` (#188), stacked
- **Lane:** A, with a Lane B part (absorb band, tooltip, "Absorbed" text; pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.4, matrix rows M13–M17 (ADR 0103 proposed).
- **Changes:** one pipeline for damage (base → filtered damage done incl. passives → filtered damage taken → crit/resilience → shields → health) and healing (base → healing done with a missing-health bonus → strongest healing-taken increase and reduction); absorb shields with `Oldest` order, a 50% unit cap, `stack = Replace|Add` and per-shield caps, a per-summon percent scale (count 0 until 1.10), `on_depleted` and `on_removed` triggers, a remove-shields effect; `Absorbed` and `Dispelled` emitted; aura amounts on the wire; protocol 24→25, rules 17→18; largest frame 24,250 of 32,768 bytes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (965 Rust, 60 Python, 74 node, 96 Vitest files / 701 tests; headless winner 0 and shield scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): Sun Tithe's adding shields and Ossuary Mantle's per-Ghoul scaling could not be written (now `stack = "Add"`, `max_percent`, `PerSummon { percent_per, max_percent }`). Minor (fixed): strip events before hits, refreshed shields move to the end, periodic absorbs drop with their hits, combat text clamped, `Bearer` resource gains refused, no trigger when the bearer dies, open items listed.
- **Learnings:** check each mechanic against the kits' exact wording before calling a matrix row done; the reviewer caught two kits the first design could not express.
- **Next Recommended Slice:** 1.5, immunity and control removal (`auto/mech-immunity`).

## 2026-12-12 — Class kits slice 1.5: immunity and control removal
- **Branch / Commit:** `auto/mech-immunity`
- **Base / PR:** `auto/mech-shields` (#189), stacked
- **Lane:** A, with a Lane B part ("Immune"/"Parry" text, immunity icons, Break Free in the spellbook; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.5, matrix rows M18–M22 (ADR 0104 proposed).
- **Changes:** `Immunity` auras (damage, one category, harmful effects, control, roots and slows; untargetable, cannot cast or move, paused damage over time, cancel on recast, ends on hostile action); refused hits send `Immune`, refused controls `ControlResisted(Immune)` without DR; `RemoveControls`, `RemovePeriodicDamage`; Break Free as a shared ability in every playable kit (`[[shared_abilities]]`, `usable_while` stun, incapacitate, fear, silence, lockout) and used by bots; integer facing arcs and a frontal `Parry` (`Parried`); untargetable units skipped by casts, areas, chains and engagements but keep zone slots; protocol 25→26, rules 18→19.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (993 Rust, 60 Python, 74 node, 97 Vitest files / 705 tests; headless winner 0 and immunity scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); `./scripts/check.sh` exit 0 again after the planning edits.
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): Champion's Guard Momentum on parry listed for 1.13, bots time Break Free from when control began, untargetable units keep zone slots, Break Free usable through silence and lockout (proposed), parry rule as an open item, profile migration keeps slot 5, extra tests, one shared arc function.
- **Learnings:** this slice changes default play on purpose (Break Free in every kit); shared abilities take indices after all classes, and saved bars store ability names, so index shifts are harmless.
- **Next Recommended Slice:** 1.6, dispels (`auto/mech-dispels`).

## 2026-12-12 — Class kits slice 1.6: dispels
- **Branch / Commit:** `auto/mech-dispels`
- **Base / PR:** `auto/mech-immunity` (#190), stacked
- **Lane:** A, with a Lane B part (dispel type in tooltips, the "Colour buffs and debuffs by dispel type" option and purgeable-buff marking; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.6, matrix rows M24–M26 (ADR 0105 proposed), plus the user's dispel rules decided mid-slice (template "Dispels").
- **Changes:** dispel types on every lasting aura with loader rules (physical/martial None or Bleed, healing reduction None, buffs Magic or None); cleanse by type, category, roots and slows, newest first, counts, `on_each` triggers, crowd control by type unless `include_control = false`; purge by type in priority order (shields, heals over time, other buffs) replacing `RemoveShields`; transfer at a data share of remaining time keeping the source; `RemovePeriodicDamage` optional category; preference `auraDispelColours` (off by default) with type-coloured edges and purge marking from the local kit; protocol 26→27 (decode validity), rules 19→20.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1013 Rust, 60 Python, 75 node, 99 Vitest files / 714 tests; headless winner 0 and dispel scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): transfers refuse crowd control, stale comments, the ADR's event bound, a dispel-specific error, the purge-before-damage open item, hand-typing martial abilities until 1.8, formatting churn reverted, the antidote fixture limited to its category. Kit conflicts with the new rules (Draw the Taint, Gloomscar, Draw Out the Venom, Burn Clean, Mithridate) listed in the backlog for the user.
- **Learnings:** user rules arriving mid-slice were folded in by messaging the running implementer; the template is the place they live, and the reviewer checks kits against it.
- **Next Recommended Slice:** 1.7, movement (`auto/mech-movement`).

## 2026-12-12 — Class kits slice 1.7: movement
- **Branch / Commit:** `auto/mech-movement`
- **Base / PR:** `auto/mech-dispels` (#191), stacked
- **Lane:** A, with a Lane B part (rendered forced moves, teleport snaps, the too-close reticle; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.7, matrix rows M03 and M27–M31 (ADR 0106 proposed); plus the user's Mithridate decision (all damage over time, bleeds included).
- **Changes:** timed motion state per fighter for knockbacks, pulls, charges, leaps and dashes, walked in ≤200 mm pieces that slide along walls; instant teleports (point, forward, behind target, enemy to point, swap, to ally) landing only on walkable ground; Displacement DR and displacement immunity with `DisplacementResisted`; roots refuse voluntary moves; `min_range_mm` with `TooClose`; `EnemyOrFriendly` target types; `ApplyCC { after_move }`; client replay of moves and snaps on teleports; protocol 27→28, rules 20→21.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1053 Rust, 60 Python, 75 node, 99 Vitest files / 716 tests; headless winner 0 and movement scenario requiring its knockback; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** round 1: Critical (fixed) timed moves tunnelled through thin walls and pillars (one slide per tick of up to 4 m); Important (fixed) minimum range, two-sided targets and landing-timed roots built here rather than left unowned; five Minor fixed. Round 2: Important (fixed) the piecewise walk stopped glancing moves after half a metre; two Minor fixed. The circuit breaker's two rounds are used.
- **Learnings:** any per-tick move longer than the thinnest obstacle plus the body radius must be walked in pieces; the frame now has ~2.4 KB headroom, so 1.10 starts by sending cooldowns to their owner only (plan updated).
- **Next Recommended Slice:** 1.8, interrupt schools (`auto/mech-schools`).

## 2026-12-12 — Class kits slice 1.8: interrupt schools
- **Branch / Commit:** `auto/mech-schools`
- **Base / PR:** `auto/mech-movement` (#192), stacked
- **Lane:** A, with a Lane B part (school lockouts on the action bar, unit frames and nameplates; school in tooltips; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.8, matrix rows M23 (stunned, silenced), M32, M33 (ADR 0107 proposed); plus the user's decisions: Draw the Taint renamed Shoulder the Wound, and a transfer may move healing reduction.
- **Changes:** `[[schools]]` (15, three physical) and a required `school` per ability; per-school lockout timers replacing the global lock (longer lock wins; schoolless casts lock nothing); physical schools mark effects martial for dispels; Radiant, Arcane, Water categories; `usable_while` stunned/silenced fixtures; `include_healing_reduction` on transfers; HUD lockout display by school; protocol 28→29 (lock list, 1 byte when empty), rules 21→22.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1071 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and schools scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): Crucible Blow's two schools listed as not expressible, the Bloodbinder item reworded as a shared cooldown (added to 1.13), stale Break Free and backlog wording, a longer lock re-rendering at once, frames naming the locked school. Interruptible channels must become lockable in 1.13 (plan updated).
- **Learnings:** check what a kit's wording actually means before modelling it (the "shared lockout" was a shared cooldown).
- **Next Recommended Slice:** 1.9, resource systems (`auto/mech-resources`).

## 2026-12-12 — Class kits slice 1.9: resource systems
- **Branch / Commit:** `auto/mech-resources`
- **Base / PR:** `auto/mech-schools` (#193), stacked
- **Lane:** A (no visual change; resource-bar decay dimming deferred)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.9, matrix rows M34–M40 (ADR 0108 proposed); plus the user's school rules (silence never stops Martial, interrupts never lock Weapon, per-effect schools).
- **Changes:** `resources.rs` earns gains after each tick from its events; decay waits per resource with pause auras and an out-of-combat state; `spend_all` finishers (linear and `per_spent_steps`); health costs; threshold passives; `ResourceRates` modifiers; beat tracking; `OnSwingTaken`; school flags `silence_exempt` and `lockable`, per-effect `school`; resource timing on the wire (two bytes idle); protocol 29→30, rules 22→23.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1099 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and resources scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): Hiltfall's stepped stun and Gravetide's every-tick Soul had no owning slice, so built here; the Zeal per-second cap and Exchanged Hearts' cap assigned to 1.13 and 1.12 in the plan. Minor (fixed): swings no longer double-count as weapon blows (with a new `OnSwingTaken` so Gladiator's Momentum from enemy swings stays expressible), extended auras' pulse index, ADR wording, the beat window's last tick.
- **Learnings:** the frame has 477 bytes left with two-byte spell indices; fixes extended existing fixtures instead of adding abilities. 1.10 must start with owner-only cooldowns.
- **Next Recommended Slice:** 1.10, summons and companions (`auto/mech-summons`), first commit the frame work.

## 2026-12-12 — Class kits slice 1.10a: frame room
- **Branch / Commit:** `auto/mech-frame-room`
- **Base / PR:** `auto/mech-resources` (#194), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.10a (ADR 0109 proposed): make room in the world snapshot before summons put more units on the wire.
- **Changes:** per-viewer world snapshots and deltas: each fighter's kit cooldowns and buffered cast go only to its owner; others get a concealed copy keeping the attack spell's cooldown (cast animations of instant casts); spectators see all concealed; `Snapshot.hash` is the concealed state's hash (same on every seat); decode refuses more than one full fighter; hub worlds conceal once per tick and swap in each player's fighter; protocol 30→31 (layout unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1105 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings; no leak on any send path. Minor (fixed): ADR lists the deliberately public timers, the `pulse` cue and the 1.10b owner rule; hub conceals once per tick; delta tests based on viewer views.
- **Learnings:** worst case 32,291 → 20,597 bytes (12,171 free).
- **Next Recommended Slice:** 1.10b, summons and pet AI (`auto/mech-summons`).

## 2026-12-12 — Class kits slice 1.10b: summons and pet AI
- **Branch / Commit:** `auto/mech-summons`
- **Base / PR:** `auto/mech-frame-room` (#195), stacked
- **Lane:** A, with a Lane B part (placeholder summon bodies; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.10b, matrix rows M41, M43, M46 (ADR 0110 proposed).
- **Changes:** `summons.rs`; summons as fighters after the players with team-parity places; `[[units]]`; summon effect with caps, oldest replaced, per enemy hit, per-unit cost and `min_total`; pet AI; `CommandSummons` (Attack, Guard); `summons` require/spend on abilities with `NoSummons`; `PerSummon` shields wired; `SummonWithin`, `CasterSummons`, `summons.share`; pet hit and death triggers; `Summoned`/`Despawned` events; client placeholder bodies and team-2 renumbering (fixing engagement renumbering too); `Session::new` counts one seat per player; protocol 31→32, rules 23→24.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1137 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and summons scenario; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): pets broke their owner's and teammates' controls (orders and automatic targets now respect them); four Necromancer rules owned by this slice built (pet near, rises if none, Funeral March to pets, Soul per Ghoul); a session test with summons found and fixed seats counted from summons; summon targeting and HUD moved to 1.10c's Lane B part (no slice owned it). Minor (fixed): same-tick place reuse, the PerSummon same-tick note, kit open questions marked proposed, ADR list completed, a client renumbering test.
- **Learnings:** a session-level test caught a real bug the sim tests could not (seats from summons).
- **Next Recommended Slice:** 1.10c, companion, relays and mirror (`auto/mech-companion`).

## 2026-12-12 — Class kits slice 1.10c: companion, relays and mirror
- **Branch / Commit:** `auto/mech-companion`
- **Base / PR:** `auto/mech-summons` (#196), stacked
- **Lane:** A, with a Lane B part (summon targeting, nameplates, pet frame, relay thread; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.10c, matrix rows M42, M44, M45 (ADR 0111 proposed).
- **Changes:** companion units (`companion = { regrow_ms, area_taken_percent }`, a `Companion` passive, `Regrown`); orders Heel/Harry/Guard/Hold; `relay` on abilities; companion moves; the mirror shade; `AroundSummon` areas; summons tagged and listed in the HUD with click/Tab targeting, nameplates, `PetFrames`; casts at summons mapped to server numbers; protocol 32→33, rules 24→25.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1165 Rust, 60 Python, 75 node, 102 Vitest files / 729 tests; headless winner 0 and companion scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** round 1: Critical (fixed) casts at a selected summon sent nothing to the server; Important (fixed) Carrion Bloom now follows the kit (range applies to the Ghoul), relayed spells keep lag compensation unless the relay is used, round-start raising tested; three unowned kit rules assigned to 1.13 and bots versus summons to Phase 3c in the plan; seven Minor fixed. Round 2: no Critical or Important; a one-sided roster wire test added.
- **Learnings:** a HUD that can select something must be tested all the way to the server message (selection worked, casting did not).
- **Next Recommended Slice:** 1.10d, rule changes from the user's review (`auto/rule-review`).

## 2026-12-12 — Class kits slice 1.10d: rule changes from the user's review
- **Branch / Commit:** `auto/rule-review`
- **Base / PR:** `auto/mech-companion` (#197), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.10d: the user's changes to the proposed defaults (healing stacking, random cleanses, roots and pulls, swings on controlled targets, health per class).
- **Changes:** healing-taken summed and clamped (ADR 0103); cleanse, transfer and in-tier purge picks at random from the stateless match-seed roll (ADR 0105); a unit rooted at the tick's start refuses knockbacks and pulls from anyone, `Rooted` resist, no DR (ADR 0106); swings and ordered pets pause on `breaks_on_damage` controls and resume after (ADRs 0099, 0110); two classes with different pools in one match tested (ADR 0094); kit texts for Pare Away, Scour, the hound's strip and Burn Clean say random; protocol 33→34, rules 25→26.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1170 Rust, 60 Python, 75 node, 102 Vitest files / 729 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): ordered pets now pause on a partner's control, so ADR 0110 and the code comment were amended and a test added. Asked the user: friendly rescue pulls on a rooted ally (decided: refused) and the four newest-first kit texts (decided: random). Minor (fixed): ADR 0105 wording, the generated `order` type.
- **Learnings:** random picks reuse the stateless per-event roll, so they never shift other rolls and need no stored state.
- **Next Recommended Slice:** 1.11, stealth (`auto/mech-stealth`).

## 2026-12-13 — Class kits slice 1.11: stealth
- **Branch / Commit:** `auto/mech-stealth`
- **Base / PR:** `auto/rule-review` (#198), stacked
- **Lane:** A, with a Lane B part (stealth vignette, shimmer, "Unseen" frame; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.11, matrix rows M47, M48 and the rear arc (ADR 0112 proposed).
- **Changes:** `stealth.rs`; the `Stealth` aura and break rules; a hashed in-combat timer per player (damage or crowd control given or taken); `keeps_stealth`, `instant_in_stealth`, `CasterStealthed`, `AmbushDamage`/`OnAmbush`, `CasterBehind`/`OnSpellFromBehind`; per-viewer hidden form (position, casts and auras zeroed; zone bits and revealing events, including area and zone events on the unit, withheld); viewer-independent hash; the Veil fails every enemy cast aimed at the bearer and clears selections; client shimmer and vignette; protocol 34→35, rules 26→27.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1194 Rust, 60 Python, 75 node, 103 Vitest files / 732 tests; headless winner 0 and stealth scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the Veil now drops every enemy's target and fails their casts at any distance, as the kit says; area and zone events on a hidden unit no longer reveal it. Minor (fixed): ADR notes on own zones and team-shared engagement and additive ambush, crowd control counting as combat, friendly damage not breaking stealth, the bridge accepting any hidden enemy.
- **Learnings:** a per-viewer hidden state needs every event path audited, not only snapshot fields.
- **Next Recommended Slice:** 1.12, links and bonds (`auto/mech-links`).

## 2026-12-13 — Class kits slice 1.12: links and bonds
- **Branch / Commit:** `auto/mech-links`
- **Base / PR:** `auto/mech-stealth` (#199), stacked
- **Lane:** A, with a Lane B part (bond tether, "Linked" buff; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.12, matrix rows M49–M54 (ADR 0113 proposed).
- **Changes:** `links.rs`; link auras and bonds; redirects (before or after reductions) and guard shares; even sharing; heal echo and overheal; health swap; leech; `BondPartner` target and `NoBond`; per-source Blood cap; `Transferred` event; links of hidden casters withheld per viewer; tether placeholder; protocol 35→36, rules 27→28.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1220 Rust, 60 Python, 75 node, 103 Vitest files / 734 tests; headless winner 0 and links scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): echoes applied the struck ally's healing-taken twice. Minor (fixed): link events of hidden casters withheld, never-lethal pulses protect receivers and self-damage is not moved, guard range (10 m, proposed), no timer on unbroken bonds, moved hits counted apart in telemetry.
- **Learnings:** moved damage and healing must never re-enter the pipeline; pushing them as final events keeps bonds loop-free.
- **Next Recommended Slice:** 1.13, procs, channels and modifiers (`auto/mech-procs`).

## 2026-12-13 — Class kits slice 1.13a: procs and modifiers
- **Branch / Commit:** `auto/mech-procs`
- **Base / PR:** `auto/mech-links` (#200), stacked
- **Lane:** A, with a Lane B part (charge counts, modified-ability rim, tooltip lines; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.13a, matrix rows M55–M58 and the items earlier slices assigned to 1.13 (ADR 0114 proposed).
- **Changes:** `procs.rs`, `arena_procs.rs`; `Proc` effects; `ModifyAbilities` and `Empowered`; charges, shared cooldowns, `ReduceCooldown`, free casts, kill refunds; per-second gain cap; aura-end effects; companion-down passives; the unwired `spells.rs` passive modifiers removed; a hashed per-fighter ledger (not sent); bar charge count and gold rim; rules 28→29 (wire unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1245 Rust, 60 Python, 75 node, 103 Vitest files / 735 tests; headless winner 0 and procs scenario; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; none of the implementer's not-expressible items is needed by a kit. Important (fixed): Sink to the Roots' 40 m rule, proc category filters per hit (Crucible Blow), cooldown modifiers no longer touch charged abilities; the Ghoul refresh tested. Minor (fixed): aura-end effects and damage-over-time procs refused where unsupported, a full ledger refusing free casts, Lifeprice reading the modified cost, rim priority, tooltips for the new fields.
- **Learnings:** check "not expressible" lists against the kits before building more engine; most were not needed.
- **Next Recommended Slice:** 1.13b, channels and casting while moving (`auto/mech-channels`).

## 2026-12-13 — Class kits slice 1.13b: channels and casting while moving
- **Branch / Commit:** `auto/mech-channels`
- **Base / PR:** `auto/mech-procs` (#201), stacked
- **Lane:** A, with a Lane B part (channel bar and pulse notches; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.13b, matrix rows M59 and M23's moving part (ADR 0115 proposed).
- **Changes:** channels with counted pulses and completion effects; per-tick caster checks; interrupts lock the channel's school; slowed movement while channelling with client prediction; fixed or following areas; `IsCastTarget` area filter; `cast_while_moving` unified; channel bar; protocol tests made independent of one-byte spell indices; rules 29→30 (wire unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1263 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and channels scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): Millwheel's "current target plus marked enemies" filter built here (`IsCastTarget`, target ranked first). Minor (fixed): presses refused by the lag-compensated path no longer end a channel, channel endings start drained with a teal flash, off-GCD presses recorded as a proposed default, tests for a target dying or stealthing mid-channel, ADR 0105's deferral struck.
- **Learnings:** the spell count passed 127, so tests must not assume one-byte varint spell indices.
- **Next Recommended Slice:** 1.13c, spreading and consuming damage over time (`auto/mech-dot-spread`).

## 2026-12-13 — Class kits slice 1.13c: spreading and consuming damage over time
- **Branch / Commit:** `auto/mech-dot-spread`
- **Base / PR:** `auto/mech-channels` (#202), stacked
- **Lane:** A (no visual change)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.13c, matrix rows M60, M61 and Strain's jump gains (ADR 0116 proposed).
- **Changes:** `arena_spread.rs`; `spread` on a strain; jumps on match-clock pulses; host cap; modifier pulse and reach; `OnStrainJump`; `ConsumeAura`; the user's host-cap rule with the last direct target in the caster's ledger (hashed, not sent); `Spread` event and `Consumed`/`Replaced` removals; protocol 36→37, rules 30→31.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1281 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and spread scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the decoder finds consumes inside branches, an immune target keeps its strain, a consume removes only the auras it counted, burst tests for modifiers, shields and other casters, the Plague Bell example, and Fume Flask's zone-applied aura assigned to 1.15. The user decided the host-cap rule for direct casts mid-slice.
- **Learnings:** fix carriers at the start of a pulse and mark new hosts at once, so spreading can never chain or overshoot its cap within a tick.
- **Next Recommended Slice:** 1.14, ground anchors (`auto/mech-anchors`).

## 2026-12-13 — Class kits slice 1.14: ground anchors
- **Branch / Commit:** `auto/mech-anchors`
- **Base / PR:** `auto/mech-dot-spread` (#203), stacked
- **Lane:** A, with a Lane B part (Tear markers; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.14, matrix row M62 (ADR 0117 proposed).
- **Changes:** `anchors.rs`, `arena_anchors.rs`; anchor kinds per class; `OpenAnchor`; lookups and `NoAnchor`; teleports to anchors; `AroundAnchors`; per-tick taken marks; snapshots, deltas and the `Anchor` event; crossed-diamond markers; protocol 37→38, rules 31→32; the kit's summary line for Seam Collapse and Repulse Seam caps fixed to 3.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1303 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and anchors scenario; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): anchor events that would place a hidden owner withheld, found anchors taken for the tick, flaring Tears never replaced, an aura landing that tick raising the cap, stricter restore checks, `Dropped` on hub leave, a Misplace-on-a-rooted-target test, the stale kit cap line.
- **Learnings:** worst-case frame tests with every cap full keep new snapshot state honest (24,412 B hub).
- **Next Recommended Slice:** 1.15, aura rules and control behaviour (`auto/mech-control`).

## 2026-12-13 — Class kits slice 1.15: aura rules and control behaviour
- **Branch / Commit:** `auto/mech-control`
- **Base / PR:** `auto/mech-anchors` (#204), stacked
- **Lane:** A (tooltip wording only)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.15, matrix rows M63, M64, the user's control-behaviour rule and Fume Flask (ADR 0118 proposed, ADRs 0098 and 0099 amended).
- **Changes:** control behaviour apart from DR category; category defaults with overrides; threshold breaks with grace; immune holds; fear from another unit; one-target auras; cures on landing; spreading skips incapacitated units; zone-applied auras; swing pause narrowed; protocol 38→39 (layout unchanged, control auras now carry progress), rules 32→33.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1319 Rust, 60 Python, 75 node, 103 Vitest files / 740 tests; headless winner 0 and controls scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important: the swing pause departed from the user's earlier wording for roots; asked, and the user chose to keep swinging at roots. Minor (fixed): stale docs, stricter restore checks, grace shorter than the control, threshold credit noted, five tests (absorbed blows, separate counts, refresh, Break Free, swings at rooted and feared units), ApplyAura limited to zones, tooltip wording.
- **Learnings:** a reviewer quoting the user's exact decision text catches quiet narrowings early.
- **Next Recommended Slice:** 1.16, preparation phase (`auto/mech-prep`).

## 2026-12-13 — Class kits slice 1.16: preparation phase
- **Branch / Commit:** `auto/mech-prep`
- **Base / PR:** `auto/mech-control` (#205), stacked
- **Lane:** A, with a Lane B part (preparation countdown; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 1.16, matrix row M65 (ADR 0119 proposed, ADR 0061 amended).
- **Changes:** a tick-derived preparation phase; start-room gates (walking, jumps, teleports, pets, prediction); `Spell::friendly_only` and the `Preparation` rejection; round-start resets and carry-over by duration; `Welcome.preparation_ticks`; durations exclude the phase; countdown dropped where a phase runs; HUD countdown; bots self-buff; protocol 39→40, rules 33→34.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1341 Rust, 60 Python, 75 node, 104 Vitest files / 745 tests; headless winner 0 and preparation scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; no way found to harm an enemy during the phase. Minor (fixed): teleports held at the gate after expiry procs, tests independent of shipped phase length, durations exclude the phase, countdown hidden while reconnecting and scaled, doc comments, five tests. The user decided four questions mid-slice (carry-over, health, stealth, countdown).
- **Learnings:** clamp confinement after every movement source, procs included, or a late teleport escapes.
- **Next Recommended Slice:** Phase 2, shared presentation (icons, tooltips, visuals, combat log, class guide).

## 2026-12-13 — Class kits slice 2.1: icon pipeline
- **Branch / Commit:** `auto/icon-pipeline`
- **Base / PR:** `auto/mech-prep` (#206), stacked
- **Lane:** B (three sample icons and the brief pending human review), with Lane A for the manifest and script
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 2.1 (ADR 0120 proposed).
- **Changes:** `icon_id` slugs validated in data; the spell table's `icon`; a generated icon manifest checked for staleness; `prepare_icons.py` driven by the manifest; `catalog.ts` icon lookup by id (hard-coded imports removed); style brief and prompt template; three icons made with `gen-image.sh` (one Break Free retry); icon tests under uv with Pillow in `check.sh`. The log noted no hand use of Antigravity during the batch.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1343 Rust, 69 Python plus 9 under uv, 75 node, 104 Vitest files / 747 tests; headless winner 0; smoke 1137 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): a web test required every named icon to be painted, which would block Phase 3 step a. Minor (fixed): master extensions aligned, passives and emblems noted as a follow-up, the icon pixel test run under uv.
- **Learnings:** gates must allow named-but-unpainted icons so data can lead art.
- **Next Recommended Slice:** 2.2, tooltips from data (`auto/tooltips`).

## 2026-12-13 — Class kits slice 2.2: tooltips from data
- **Branch / Commit:** `auto/tooltips`
- **Base / PR:** `auto/icon-pipeline` (#207), stacked
- **Lane:** A for the template filler and loader checks (unit tests), B for the look (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 2.2 (ADR 0121 proposed).
- **Changes:** `tooltip.rs` template checks; the spell table's `tooltip`, `area` and control `dr`; the page's filler and facts block; descriptions built from effects when no template; `catalog.ts` reduced to symbols; the Mana assumption removed (frame bars show a class's first resource); templates for the PlagueDoctor, Break Free and test spells.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1345 Rust, 69 Python plus 9 under uv, 75 node, 106 Vitest files / 766 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important: the implementer ticked the plan box itself (kept, as the text matched the orchestrator's form; briefs now forbid it again); the facts block missed auras inside branches (fixed with `leaves()`). Minor (fixed): `{total}` refused when damage and healing mix, page and loader aligned on `{percent}` and stray braces, client doc comments, catalog pool documented.
- **Learnings:** amounts in data are absolute and applied as written; only shields scale by health, so only they need the viewer's pool.
- **Next Recommended Slice:** 2.3, spell visuals registry (`auto/spell-visuals`).

## 2026-12-13 — Class kits slice 2.3: spell visuals registry
- **Branch / Commit:** `auto/spell-visuals`
- **Base / PR:** `auto/tooltips` (#208), stacked
- **Lane:** B (all looks pending human review), with Lane A for data checks and client systems tests
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 2.3 (ADR 0122 proposed).
- **Changes:** `vfx_id` (old `vfx` key refused); `assets/data/visuals.toml` embedded in the client, outside the combat hash; `spell_vfx` registry and geometry; `Shown::Displaced` and `Shown::Applied`; lightning folded in; one additive unlit mesh with capped, reused buffers.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1368 Rust, 69 Python plus 9 under uv, 75 node, 106 Vitest files / 766 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): controls, buffs and interrupts drew almost nothing; they now fly and burst, and instant casts flash. Minor (fixed): lightning on screen stops when an end hides, glyphs gated like rings, arrivals sized from the projectile cap, two brown school glows replaced, the number-before-burst gap noted for review.
- **Learnings:** drive visuals from every landing event, not only blows, or most of a kit looks inert.
- **Next Recommended Slice:** 2.4, combat log and death recap (`auto/combat-log`).

## 2026-12-13 — Class kits slice 2.4: combat log and death recap
- **Branch / Commit:** `auto/combat-log`
- **Base / PR:** `auto/spell-visuals` (#209), stacked
- **Lane:** A for the log model, recap maths and wire (unit and protocol tests), B for the panels (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 2.4 and the user's death-auras decision (ADR 0123 proposed, ADR 0096 noted).
- **Changes:** `AuraCleared` after `Died` with per-seat withholding; the death carries the fallen's health at tick start; the session's `logged` queue; `combat-log.ts` model and runtime; log and recap panels with keys L and K; scoreboard deaths; protocol 40→41 (`network.ts` and the golden test updated).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1380 Rust, 69 Python plus 9 under uv, 75 node, 108 Vitest files / 790 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; the log only shows the server's per-viewer events. Important (fixed): the log re-rendered up to 1,000 lines per event. Minor (fixed): cleared auras hidden only from enemies who could not see the fallen unit, the killing blow walked forward as the sim credits it, summon names with owners, preparation excluded from death times, log cleared on restart and session change, panels hidden in exclusive modes, a queue test, the recap window noted.
- **Learnings:** a UI that consumes every event must memoize and bound what it draws; the WASM game shares the main thread.
- **Next Recommended Slice:** 2.5, class guide screen (`auto/class-guide`).

## 2026-12-13 — Class kits slice 2.5: class guide screen
- **Branch / Commit:** `auto/class-guide`
- **Base / PR:** `auto/combat-log` (#210), stacked
- **Lane:** A for the guide data and its checks, B for the screen (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 2.5 (ADR 0124 proposed).
- **Changes:** `[guide]` tables replacing the old guide string; guide text for the nine roster classes and the test classes; `ClassRow.guide`; the Class guide dock window; entry points in the class picker, spellbook, unit menu, Shift+right-click on enemy frames and nameplates, and the death recap.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1384 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 808 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; three guides checked line by line against their docs, all faithful. Important (fixed): the guide opened behind the custom lobby; the enemy path was hidden and gone after death (now Shift+right-click and the death recap's killing blow). Minor (fixed): a shorter in-development notice, dark class colours flagged for a readability check.
- **Learnings:** a new window opened from inside a modal must draw above it and close with it.
- **Next Recommended Slice:** Phase 3, the nine kits, starting with the Gladiator (3a).

## 2026-12-13 — Class kits Phase 3, Gladiator step a: data
- **Branch / Commit:** `auto/gladiator-data`
- **Base / PR:** `auto/class-guide` (#211), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step a for the Gladiator pilot.
- **Changes:** `gladiator.toml` complete (19 abilities, Break Free, Spectacle, the weapon, Momentum rules, health 33,000 proposed, icon and vfx ids, tooltips); **Dispel:** lines in the kit file; the user's decisions applied to the kit text; `BreakShields` effect; empower-only modifier validation fixed; seeded draws keyed on stable spell ids; an instant self-strike keeps its impact; rules 34→36.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1388 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 808 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; every ability checked against the kit. Important (fixed): purges had gone back to "newest first" against the user's random rule. Minor (fixed): a doc comment, a self-strike visual test, tooltip wording. The user decided Guardbreaker, Broadside, Vaulting Strike and the attack input mid-slice.
- **Learnings:** loading kits before fixtures shifted every spell index and seeded draw; stable ids keep seeded tests still as kits arrive.
- **Next Recommended Slice:** Gladiator step b: the attack input (auto-attack for weapon classes), then behaviour tests (`auto/gladiator-tests`).

## 2026-12-13 — Class kits Phase 3, Gladiator step b: attack input and behaviour tests
- **Branch / Commit:** `auto/gladiator-tests`
- **Base / PR:** `auto/gladiator-data` (#212), stacked
- **Lane:** A, with a Lane B part (the weapon's attack slot; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step b for the Gladiator, with the user's attack-input decision (ADR 0125 proposed).
- **Changes:** per-class `attack` (`weapon = true` engages the target; `spell = ...` casts a basic spell), `ATTACK_SPELL` removed, `Attack { target }` action and `NoSwings` rejection, the bar's attack slot, bots engaging, `Arena::trial` for scenarios; 24 Gladiator behaviour tests and 9 attack tests; a scripted Gladiator headless scenario; protocol 41→42, rules 36→37.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1422 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 814 tests; headless winner 0 and the Gladiator scenario; smoke 1136 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): hub block filter for attacks, refusal tests for hidden, untargetable and hub targets, held spells no longer delayed a tick, engaging while controlled recorded as proposed, Decapitate thresholds read from data, an icon id for the attack slot, PROTOCOL.md placement, `Arena::trial` marked test-only.
- **Learnings:** class behaviour tests read the embedded kit like the other arena tests; hard-coded design numbers must still come from the data.
- **Next Recommended Slice:** Gladiator step c, bot play, and turning the class playable (`auto/gladiator-bots`).

## 2026-12-13 — Class kits Phase 3, Gladiator step c: bot play
- **Branch / Commit:** `auto/gladiator-bots`
- **Base / PR:** `auto/gladiator-tests` (#213), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step c for the Gladiator, and turning it playable (ADR 0126 proposed).
- **Changes:** per-class bot lists in `assets/data/bots/` with a shared condition vocabulary (`docs/BOTS.md`), validated at load; the test classes play the PlagueDoctor list; online bots see summons; the Gladiator's list; a bot-vs-bot proof over seeds 1–4 requiring every active ability; the Gladiator playable; an underflow in the snapshot delta helpers fixed (debug builds only).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1433 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 814 tests; headless winner 0, the Gladiator scenario and the bot proof; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; bots read only what their seat sees. Minor (fixed): Break Free's draw order restored, uses counted per team, the binary checks finished matches, a seed sweep (lowest count Vaulting Strike 8), anchor and flare regression tests, a test comment.
- **Learnings:** a proof that every ability is used needs a seed sweep, or one retune drops a rare ability to zero.
- **Next Recommended Slice:** Gladiator step d, icons (`auto/gladiator-icons`).

## 2026-12-13 — Class kits Phase 3, Gladiator step d: icons (partial)
- **Branch / Commit:** `auto/gladiator-icons`
- **Base / PR:** `auto/gladiator-bots` (#214), stacked
- **Lane:** B (icons pending human review), with Lane A for the data and pipeline changes
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator (ADR 0120 amended, ADR 0124 noted).
- **Changes:** passive `icon_id` and class `emblem`, one icon-id namespace across kinds, manifest entries with `kind`; passive icons in the guide and the emblem in the picker and guide header with fallbacks; 8 Gladiator icons painted with `gen-image.sh` (Two-Handed Arc, Sweeping Cut, Crowd-Pleaser, Roar of the Stands, Millwheel, Decapitate, Pommel Crack, Fistful of Sand); `scripts/icon_contact_sheet.py`. The log noted the batch; the user was asked not to use Antigravity during it.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1434 Rust, 70 Python plus 10 under uv, 75 node, 110 Vitest files / 821 tests; headless winner 0; smoke 1137 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): provenance updated for the rerun's icon and counts. Minor (fixed): masters prepared before checks, Two-Handed Arc's place stated, a temporary path removed, passives in the spellbook deferred, sword proportions flagged for review.
- **Learnings:** Gemini's image quota ran out after about eight icons; split a class's icons across quota windows and keep the batch resumable (it skips existing masters).
- **Next Recommended Slice:** Gladiator step e, visuals and animation (`auto/gladiator-visuals`); the 14 remaining icons once the quota resets.

## 2026-12-13 — Class kits Phase 3, Gladiator step e: visuals and animation
- **Branch / Commit:** `auto/gladiator-visuals`
- **Base / PR:** `auto/gladiator-icons` (#215), stacked
- **Lane:** B (every look and clip pending human review), with Lane A for registry checks and client tests
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step e for the Gladiator (ADR 0127 proposed; ADRs 0053 and 0122 noted).
- **Changes:** 20 Gladiator looks in `visuals.toml`; a `swing` part (one-off arcs and Millwheel's turning arc); per-look `tint` and `clip`; parry glints; knockbacks, charges and leaps flash their caster for every class; held weapons from `[held]`/`[classes]` (Gladiator: greatsword; others empty-handed); placeholder clips (Attack, Cast, run).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1447 Rust, 70 Python plus 10 under uv, 75 node, 110 Vitest files / 821 tests; headless winner 0; smoke skipped by `--auto` for client-only Rust changes, last run clean in this slice at 1140 hash checks, 0 mismatches; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; hiding holds for every new part. Minor (fixed): turning arcs counted against the swing cap, a held weapon swaps when its class's model differs, clip requests cleared with the world. The user decided empty hands for weaponless classes and the two-handed swing as the first clip.
- **Learnings:** presentation fields (tints, clips, held models) belong in the client-only visuals file so balance data and its hash stay untouched.
- **Next Recommended Slice:** Gladiator steps f and g, tooltips, guide and docs (`auto/gladiator-docs`).

## 2026-12-13 — Class kits Phase 3, Gladiator steps f and g: tooltips, guide and docs
- **Branch / Commit:** `auto/gladiator-docs`
- **Base / PR:** `auto/gladiator-visuals` (#216), stacked
- **Lane:** A for placeholders and checks, B for the tooltip and guide text (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe steps f and g for the Gladiator (ADR 0121 amended).
- **Changes:** placeholders `{gain}`, `{rate}`, `{purge}`, `{then}`, `{else}`, `{above}`, `{below}`, `{aura_gain}`, `{move}` on both the loader and the page; `ResourceRow.auraGains`; Gladiator tooltips stating their numbers from data; a snapshot of every Gladiator tooltip; the guide's Resource line completed and `checked = true`, with a guide-vs-data test; `gladiator.md` Status, a numbers pointer and Open questions.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 825 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; every snapshot number matches the data and the kit. Minor (fixed): `{category}` recursion on both sides, both aura-gain fields carried, `{purge}` wording from data, `{move}` for Millwheel, the guide's missing gains with a consistency test, a test shape the loader refuses.
- **Learnings:** typed numbers in guide text need a test against the data or a retune silently leaves them wrong.
- **Next Recommended Slice:** the 14 remaining Gladiator icons once agy's image quota resets; then the Gladiator box and the recipe review, then the Nightblade (`auto/nightblade-data`).

## 2026-12-13 — Class kits Phase 3: recipe changes from the Gladiator pilot
- **Branch / Commit:** `auto/class-recipe`
- **Base / PR:** `auto/gladiator-docs` (#217), stacked
- **Lane:** A (plan text only)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3, "fix the per-class recipe from what it teaches".
- **Changes:** a "Recipe changes from the Gladiator pilot" block: ask the kit's open rules before step a, write tooltips with placeholders and icon/emblem/attack ids in step a, file locations for tests and bot lists, icon batches split across agy quota windows and run in parallel, held models only for weapon classes, steps f and g merged with snapshot and guide-vs-data tests.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0); smoke, web build and WASM skipped by `--auto` for a plan-only change.
- **Fresh-Eyes Review:** plan text only; the orchestrator checked each line against the Gladiator slices' logs and ADRs 0120–0127.
- **Learnings:** recorded in the block itself.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`), after one round of kit questions to the user; the Gladiator's 14 icons when the quota resets (about 16:05 local).

## 2026-12-13 — Class kits Phase 3, Gladiator step d continued: seven more icons
- **Branch / Commit:** `auto/gladiator-icons-more`
- **Base / PR:** `auto/class-recipe` (#218), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator, continued after agy's image quota reset.
- **Changes:** the step d batch rerun painted 8 masters; 7 accepted (Skull Ringer, Heel Cutter, Broadside, Grit, Victor's Draught, Headlong, Unchained), Champion's Guard rejected as a copy of Two-Handed Arc's silhouette; WebPs, provenance and counts (15 painted, 7 pending) updated.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical. Important (fixed): BACKLOG and the plan still gave the old counts. Minor (fixed): provenance cross-references, the UI-REVIEW title and sword count. Headlong and Broadside, and Heel Cutter's blade, are flagged for the human review.
- **Learnings:** the quota allowed 8 images again; the user offered to make the last 7 in the Gemini web app, where the subscription has more room.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`) with the user's seven kit decisions; the last 7 Gladiator icons when the user saves them.

## 2026-12-13 — Class kits Phase 3, Gladiator step d finished: the last seven icons
- **Branch / Commit:** `auto/gladiator-icons-web` (built in a separate worktree while Nightblade step a ran in the main one)
- **Base / PR:** `auto/gladiator-icons-more` (#219), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator, finished; the Gladiator's per-class box is ticked (steps a–g done).
- **Changes:** the user made Vaulting Strike, Serrated Draw, Guardbreaker, Champion's Challenge, Spectacle, the emblem and a reworked Champion's Guard in the Gemini web app from prompts the orchestrator wrote; three mislabelled files were renamed by content; WebPs prepared (2048 px masters crop the same way); provenance part 3; counts 22 of 22; `prepare_icons.py --check` passes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the plan's step d note still said 15 of 22. Minor (fixed): this log entry, Champion's Guard width note. Hashes match the user's originals under the renames.
- **Learnings:** the Gemini web app has more image room than agy on the same account; writing prompts for the user to run is a quick fallback. Name-check web-made files by content: three of seven came back under swapped names.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`), already running, restacked on this branch.

## 2026-12-13 — Class kits Phase 3, Nightblade step a: data
- **Branch / Commit:** `auto/nightblade-data`
- **Base / PR:** `auto/gladiator-icons-web` (#220), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step a for the Nightblade, after one round of kit questions (the user's seven decisions in BACKLOG).
- **Changes:** `nightblade.toml` with 22 abilities, Break Free, From the Dark and Paired Blades (`attack = { weapon = true }`, icon `paired-blades`); health 27,000 proposed; every Blade ability a weapon blow; no purgeable buff; engine: an ability can apply another ability's aura (`ApplyAura`, Hollow Rend → Gloomscar), `IsCastTarget` as a conditional's condition in areas, mirror copies carry their own categories (Shadow) and immunity refuses them, the ambush scales direct damage and damage over time; placeholders `{per_spent}` and `{steps}`; rules version 38; Dispel lines in the kit file.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1457 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the ambush missed Hollow Rend's damage over time (decision 1); proposed defaults added to BACKLOG. Minor (fixed): the shade copies only on the cast's target, an immune-copy test, the weapon attack's icon id; the shade rises beside its target (proposed). Tooltip gaps listed for step f.
- **Learnings:** one round of questions before step a settled every kit ambiguity up front; the review still caught a decision applied to direct damage only, so test each decision against every effect kind it touches.
- **Next Recommended Slice:** Nightblade step b, behaviour tests (`auto/nightblade-tests`).

## 2026-12-13 — Class kits Phase 3, Nightblade step b: behaviour tests
- **Branch / Commit:** `auto/nightblade-tests`
- **Base / PR:** `auto/nightblade-data` (#221), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step b for the Nightblade.
- **Changes:** `arena_nightblade_tests.rs` with 35 tests (each ability's main effect, Paired Blades, Energy, Dread decay; the ambush incl. damage over time and its Dread only for builders and Dusk Verdict, the opener into a stepped Hiltfall, per-Dread finishers, rear Dread, Moonless Hour with and without an ambush, one Gloomscar, the shade's Shadow copies, Disarm vs Silence, no purgeable buff, Veil rules); `arena-headless` scenario `nightblade.rs` vs the test class, deterministic, all 22 abilities, Dusk Verdict's kill. No data or engine bugs found.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1493 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0 and the Nightblade scenario; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the Pinned Shadows test passed vacuously (its blow fell inside the default root's grace and under the threshold); it now beats both and shows a default root breaking. Minor (fixed): exact rejections and counts, Severed Word's per-school lockout, Hollow Rend's full pulses, an ambush under Moonless Hour, step checks, data-level dispel assertions, the scenario's Dusk Verdict kill.
- **Learnings:** a control test must push past the default break rules (grace and threshold) or it proves nothing about "never breaks".
- **Next Recommended Slice:** Nightblade step c, bot play (`auto/nightblade-bots`).

## 2026-12-13 — Class kits Phase 3, Nightblade step c: bot play
- **Branch / Commit:** `auto/nightblade-bots`
- **Base / PR:** `auto/nightblade-tests` (#222), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step c for the Nightblade (ADR 0126 amended).
- **Changes:** `assets/data/bots/nightblade.toml` (36 rules: Break Free, interrupts, defensives with holds, ally support, the Veil opener, cooldowns in stuns, finishers, control, builders, summons); bot engine: `hold` rules, `on = "Ally"`/`"Self"`, `InCombat`/`OutOfCombat`, least spend counts as affordable, a bot that sees no enemy walks to the map's centre (stop distance in data, centre from the layout); the proof counts each format separately and the Gladiator's now runs 1v1 too; the Nightblade is playable.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1502 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0, the scenarios and the bot proof; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the search stop distance and centre were in code. Minor (fixed): the Become the Dark hold's order and comment, per-format proof counts, balance notes in both class files. Per-format counting caught Dusk Verdict and Shroud the Eyes unused in 1v1; the 1v1 minimums of 1 are thin.
- **Learnings:** count a proof per format: team abilities hide gaps in the other format. The test class's old scaled numbers outdamage the new kits; judge balance class against class.
- **Next Recommended Slice:** Nightblade step d, its 25 icons (made by the user in the Gemini web app), then e and f/g.

## 2026-12-13 — Class kits Phase 3, Nightblade step d: icons
- **Branch / Commit:** `auto/nightblade-icons`
- **Base / PR:** `auto/nightblade-bots` (#223), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Nightblade.
- **Changes:** 25 icons (22 abilities, From the Dark, Paired Blades, the emblem) made by the user in the Gemini web app from prompts written for the set (7 blades, distinct silhouettes); Gemini's auto-named files matched to prompts by content; 50 WebPs, provenance with hashes, ADR 0120 counts, a UI-REVIEW entry and a Status section in `nightblade.md`.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1502 Rust, 70 Python plus 10 under uv, 75 node, 826 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical; each WebP shows its own prompt's subject, hashes match three ways. Important (fixed): the plan's step d note and this entry. Minor: Hiltfall's tan top edge and Pinned Shadows' cross flagged for the human review; the kit file's header status waits for step g.
- **Learnings:** the Gemini web app allowed about 30–35 images in an evening; writing a class's prompts up front with a blade budget gave a more varied set than the Gladiator's.
- **Next Recommended Slice:** Nightblade step e, visuals and animation (`auto/nightblade-visuals`).

## 2026-12-13 — Class kits Phase 3, Nightblade step e: visuals and animation
- **Branch / Commit:** `auto/nightblade-visuals`
- **Base / PR:** `auto/nightblade-icons` (#224), stacked
- **Lane:** B (looks and clips pending human review), with Lane A for registry checks and client tests
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe step e for the Nightblade (ADR 0127 extended). Also carries the orchestrator's plan edit for the user's faster recipe (three slices per class, two classes at once, one review pass on Lane B) and the balance decision in BACKLOG.
- **Changes:** 23 Nightblade looks (Blade steel, Umbral violet-black and moonlight); a `crescent` projectile part with `returns = true`; the class file's `vfx_id`s; empty-handed (no paired-blade model); clips Attack, Cast or none; hiding tests for every new look, the shade and the returning crescent.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1509 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (client-only Rust), clean in the implementer's run (0 mismatches).
- **Fresh-Eyes Review:** no Critical or Important; Pall of Night's visible circle is not a client leak and ADR 0112 already accepts the hint. Minor (fixed by the orchestrator under the one-pass rule): a clip label, the ADR's data-version line, a colour word.
- **Learnings:** check the asset library for a class's weapon before step e; a missing model is a user decision (paid generation).
- **Next Recommended Slice:** Nightblade steps f and g (`auto/nightblade-docs`), then the balance slice the user approved.

## 2026-12-13 — Class kits Phase 3, Nightblade steps f and g: tooltips, guide and docs
- **Branch / Commit:** `auto/nightblade-docs`
- **Base / PR:** `auto/nightblade-visuals` (#225), stacked
- **Lane:** A for placeholders and checks, B for the tooltip and guide text (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 recipe steps f and g for the Nightblade; the Nightblade's per-class box is ticked (steps a–g done).
- **Changes:** placeholders `{regen}`, `{offset}`, `{redirect}`, `{detection}`, `{grace}`, `{combat_duration}`, `{combat_cooldown}`, `{lifetime}`, `{mirror}`, `{leash}`, `{zone}`, `{zone_percent}` on both sides (ADR 0121 amended); every Nightblade tooltip's numbers from data with a snapshot; the guide's Resource line complete and `checked = true` with a guide-vs-data test; `nightblade.md` header status, Status and Open questions.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1511 Rust, 70 Python plus 10 under uv, 75 node, 112 Vitest files / 829 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; all 23 snapshot entries match the data. Minor: the bot search distance added to Open questions (fixed); left for the human review: "builder ambush +40" leaves out Dusk Verdict, a comma in Draw the Veil's tooltip, the guide 2 characters under its limit, three placeholders used by one ability only.
- **Learnings:** the guide-vs-data test pins the guide to the numbers, so the approved balance slice must edit the guide with the Energy change.
- **Next Recommended Slice:** the balance slice the user approved (`auto/balance-pass-1`); the Sunwarden's slice 1 is running in its own worktree.

## 2026-12-13 — Balance slice: the user's approved changes and the balance tool
- **Branch / Commit:** `auto/balance-pass-1`
- **Base / PR:** `auto/nightblade-docs` (#226), stacked
- **Lane:** A (the numbers are the user's decision)
- **Task:** the user's balance decision after the Nightblade measurement (BACKLOG), and the start of [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 4.2.
- **Changes:** Pulse 7,500 → 1,500; Nightblade Energy 14 a second and health 30,000; Decapitate's execute 5,000; the Nightblade bot spends Dread from 50 and uses its burst cooldowns in reach; the Gladiator bot's Vaulting Strike closes a 6–8 m gap (proposed); a fixture-only `test_strike` keeps the shield tests' 7,500 blow; every text with a changed number; `arena-headless balance` (per-class wins, time to kill, DPS by ability, healing, mitigation, control, starvation) with docs/BALANCE.md; `.dockerignore` now admits `assets/data/` (container builds had been broken since slice 0.2's data files).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1514 Rust, 70 Python plus 10 under uv, 75 node, 112 Vitest files / 829 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); the local container build of world and door succeeded after the `.dockerignore` fix.
- **Fresh-Eyes Review:** no Critical; only the approved numbers changed in combat data, and no test was weakened. Important (fixed): a stale Decapitate number in UI-REVIEW, and the tool's default sweep included the fixture class (now only offered classes). Minor (fixed): BACKLOG and the plan's 4.2 note.
- **Learnings:** measure before tuning: the guess (Haft Strike) was wrong, the measurement found Pulse. Container builds are not in the gates, so a missing data path went unnoticed for weeks.
- **Next Recommended Slice:** the Sunwarden's slice 1 (running in its own worktree), then its slice 3 and icons.

## 2026-12-13 — Class kits Phase 3, Sunwarden slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/sunwarden-core` (built in the worktree `/home/kskel/pitborn-sunwarden` while the Nightblade finished, then moved onto the balance slice)
- **Base / PR:** `auto/balance-pass-1` (#227), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Sunwarden, the first class on the faster recipe, after one round of kit questions (the user's eight decisions).
- **Changes:** `sunwarden.toml` (22 abilities, Break Free, Sun Tithe, White Heat, health 30,000, tooltips with placeholders, guide unchecked, dispel types per decision); engine: `TargetSlowedOrRooted`, `DamageTaken` with its own school, bot conditions `TargetSnared`, `Afflicted` (reads the cleanse's own rule) and `TargetAfflicted`, the proof skips passives' hidden abilities, hidden abilities show their passive's icon; 33 behaviour tests and a headless scenario; `assets/data/bots/sunwarden.toml` and a proof against the Nightblade; the class playable; rules version 39.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1553 Rust, 70 Python plus 10 under uv, 75 node, 112 Vitest files / 829 tests; headless winner 0, the scenarios and the bot proofs; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; all 22 abilities match the kit at 300 per 1%. Minor (fixed): a comment, the cleanse condition, the hold's order, a Chain Haul rule, two tests, hidden-ability icons; Sun Tithe on summons listed as open. The 16–0 balance results come from the kit's design (self-tithe in 1v1, Shackle Wrap, stuns), raised to the user.
- **Learnings:** building the next class in a worktree saved about an hour; moving it onto the newest branch cost three conflicts (main.rs, the golden hash, generated tables), resolved by regenerating rather than merging by hand.
- **Next Recommended Slice:** the user's instant class swap (running in its own worktree), then the Sunwarden's slice 3 and its icons.

## 2026-12-13 — Sunwarden balance: the user's first two changes
- **Branch / Commit:** `auto/sunwarden-balance`
- **Base / PR:** `auto/sunwarden-core` (#228), stacked
- **Lane:** A (the numbers are the user's decision)
- **Task:** the user's Sunwarden balance decision (BACKLOG).
- **Changes:** Sun Tithe 40% → 20% and 60% → 30% under Molten Vigil; Shackle Wrap's disarm 4 s → 2.5 s; the kit file, ABILITIES example and generated tables.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1553 Rust, 829 Vitest, Python and node; headless winner 0; WASM clippy; smoke skipped by `--auto` for a data-only change); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** data-only change by the user's decision; the orchestrator checked the diff (two numbers, comments, regenerated tables).
- **Learnings:** the balance tool showed the change was not enough (still 16–0): measure the drivers before the next guess.
- **Next Recommended Slice:** the Sunwarden's slice 3 and icons; the user's instant class swap; a crash report on Hollow Rend in the client.

## 2026-12-13 — Class kits Phase 3, Sunwarden slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/sunwarden-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/sunwarden-balance` (#229), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Sunwarden (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 22 abilities, both passives and the swings, clip mapping, empty-handed; a passive naming its own look draws it (Sun Tithe's gold thread, White Heat's hammer glow); five tooltip placeholders and a tooltip snapshot; a proc's shield counts for the Dispel fact; the guide checked against data; kit file status, numbers pointer and Open questions; ADRs 0121 and 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW entries; Slagskin and Molten Vigil, Chainbite and Shackle Wrap made distinct.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1559 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 831 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important; 12 numbers spot-checked against data. Minor (fixed): two misplaced doc comments, a UI-REVIEW quote, White Heat's threshold tested, Sun Tithe's Dispel fact, two look pairs made distinct.
- **Learnings:** the mote registry caps a look at 12 motes; the gates caught 14.
- **Next Recommended Slice:** the user's Sunwarden balance round 2, the Sunwarden's icons, the user's bug reports.

## 2026-12-14 — Balance pass 2: the user's Sunwarden and Nightblade changes
- **Branch / Commit:** `auto/balance-pass-2` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/sunwarden-visuals` (#232), stacked
- **Lane:** A
- **Task:** the user's seven balance decisions after the measured drivers (BACKLOG).
- **Changes:** Searbrand 3,900 → 2,925; Sun Tithe's recipient `LowestHealthAllyNotSelf` (nothing in a duel); Anvilfall 3 s; Slagskin −25%; Nightblade damage +10% on every damaging ability; Energy 17 a second; From the Dark's `AmbushUnparried`; rules version 40; texts, snapshots, kit files, ADRs 0112 and 0114.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1560 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 831 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; all seven changes as decided. Minor: Hollow Rend +8.3% by rounding (raised to the user); the loosened scenario check still checks Dusk Verdict exactly; an untested proc-cooldown claim with no use today.
- **Learnings:** a per-match breakdown (damage by ability, absorbs, control time, healing, parries) turned two rounds of guessing into one round of decisions.
- **Next Recommended Slice:** the user's bug fixes, a second-resource bar (Dread, Zeal), the Sunwarden's icons.

## 2026-12-14 — The user's melee reach (5 m), finisher Energy refund and Gladiator healing
- **Branch / Commit:** `auto/melee-reach` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/balance-pass-2` (#233), stacked
- **Lane:** A
- **Task:** the user: "melee range is too small, can we extend it to 5m"; "nightblade finishers should restore energy depending on how much dread was used"; Gladiator healing −30%; Millwheel and Broadside to 6 m; summons at melee reach.
- **Changes:** `melee_reach_mm` 5,000; `range_mm = "melee"` and a unit's `reach_mm = "melee"` resolved at load, with clear errors; 30 abilities and every summon follow it; bot rules that meant "in melee" read an ability's range (`range_of`, also on `EnemiesWithin`); Millwheel and Broadside 6 m; `spend_all.refund` (1 Energy per 4 Dread) on the four finishers; Victor's Draught −30%; rules version 41; texts, guides, snapshots, ABILITIES, TEMPLATE, BOTS, PROTOCOL, ADRs 0099 and 0108.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1564 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 832 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** two passes, no Critical or Important. Minor (fixed): the guide's decay wording, unit `"melee"` documented, `range_of` for area rules, Shadeslip's bot distance, the Necromancer doc's Ghoul reach, range error messages.
- **Learnings:** 16 games per pairing swing by several wins between runs (Nightblade vs Gladiator 1v1 went 8–8 then 1–15 with only the Gladiator's healing cut between); more seeds are needed before acting on one run.
- **Next Recommended Slice:** join this stack with the UI stack for one playtest line; the Necromancer.
## 2026-12-13 — Hotfix: Hollow Rend ended the session (aura contract)
- **Branch / Commit:** `auto/fix-aura-amount`
- **Base / PR:** `auto/balance-pass-1` (#227), stacked beside the Sunwarden's PRs
- **Lane:** A
- **Task:** the user's report: pressing Hollow Rend as the Nightblade "crashes the game".
- **Changes:** the client's `write_auras_json` publishes `amount` only for shields (a scaled or ambush damage over time, a leashed link, a threshold control's grace mark kept other values there, which the page's strict `isValidAura` refused, ending the session); an aura lengthened past its data duration publishes its time left as its duration; a shared fixture checked by a Rust test and a Vitest test; ADR 0064 note.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1515 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 831 tests; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; every other `isValidAura` and snapshot check traced to a rules bound. Minor (left): stealth not in the fixture; a lengthened control's sweep stays full until its time falls to the data duration; a scaled DoT's real pulse is not shown.
- **Learnings:** the bridge contract had no test from the rules' side, only from the page's; a shared fixture now ties both, and a new class's first real play found what bots in headless runs could not.
- **Next Recommended Slice:** the class swap fixes, then the Sunwarden's icons and slice 3.

## 2026-12-13 — The user's request: class choice applies at once outside matches
- **Branch / Commit:** `auto/class-swap` (built in the worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/fix-aura-amount` (#230), stacked
- **Lane:** A
- **Task:** the user: "even in the hub it should immediately swap to the class I pick so I can set up my bars/UI/keybinds".
- **Changes:** protocol 43 (`SetClass`, `Hello.class`); the world swaps a hub player's unit at once (full reset; at most one a second, from server limits); a fallen hub player rises as their class; matches ignore it; rules 39; practice plays the chosen class; per-class action bars and slot keys with migration; Class tab text, BROWSER scenario, UI-REVIEW entry, ADR 0128.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1526 Rust, 70 Python plus 10 under uv, 76 node, 114 Vitest files / 839 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): no server limit on swaps; a Test flash and bars flip on every hub entry (now joins as the chosen class). Minor (fixed or recorded in the ADR): a delta test, anchors and zones on a swap, preferences version kept at 1 with reasons.
- **Learnings:** a client-side debounce is no limit; the hub's first snapshot is sent before any later message is read, so anything the first frame needs belongs in `Hello`.
- **Next Recommended Slice:** the Sunwarden's slice 3 and icons.

## 2026-12-14 — The user's bug reports: class picker overlap, slow rewards, Shadeslip facing
- **Branch / Commit:** `auto/user-bugs-1` (worktree `/home/kskel/pitborn-classswap`, which the user's local stack runs from)
- **Base / PR:** `auto/class-swap` (#231), stacked
- **Lane:** A
- **Task:** three bugs the user found playing the Nightblade and the Gladiator.
- **Changes:** `dock.css` and `PlayWindow.tsx` (the tab row keeps its height; only the panel shrinks and scrolls); the world reports a match result from the deciding tick, the door asks every second (`DoorConfig::match_check_every`), ADR 0088 and DEPLOYMENT amended; the client adopts the rules' heading after a teleport that turns the caster (online and practice), ADR 0106 notes the brief flip opponents may see.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1528 Rust, 70 Python plus 10 under uv, 77 node, 114 Vitest files / 839 tests; headless winner 0; smoke 1136 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important (rewards cannot be paid twice or for a wrong result; the heading is adopted only on the facing teleport). Minor (fixed): ADR 0088 wording, the DEPLOYMENT row, a doc comment, a stronger network test; the flip documented.
- **Learnings:** the client sends its own heading with every input, so any rules-side facing change must be adopted by the client or it is undone a tick later.
- **Next Recommended Slice:** a second-resource bar on unit frames (Dread, Zeal).

## 2026-12-14 — The user's request: a second-resource bar (Dread, Zeal) and the portrait icon fix
- **Branch / Commit:** `auto/second-resource-bar` (worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/user-bugs-1` (#234), stacked
- **Lane:** B
- **Task:** the user: "when playing nightblade there was no way in the UI to track dread"; and a screenshot of the crowd-control icon drawn as a square over the portrait socket.
- **Changes:** default frame positions (team list, target, focus) so none overlap at common sizes; unit frames draw a second resource in its own stone trough (colour by resource, a notch at the finishers' smallest minimum spend from data, the bar-text setting); frames with one grow and what sits under them moves; the portrait's crowd-control icon is clipped to the socket's opening under the rim; ADR 0094 amended; UI-REVIEW entry; BROWSER scenario 79.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1528 Rust, 70 Python plus 10 under uv, 83 node, 115 Vitest files / 847 tests; headless winner 0; `npm run build`; smoke and WASM clippy skipped by `--auto` for a page-only change, WASM clippy run by the implementer); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): frames grew with a second resource, so they moved when the target changed class and the layout editor's previews could not show it (every frame now keeps the room); the default player frame and team list overlapped more (moved; the default target and focus also overlapped the player frame below 1920 wide, fixed, with a test over 1280×720, 1366×768 and 1920×1080). Minor (fixed): the trough's glow and art size, bar text computed once, the bare plaque's status.
- **Learnings:** the first version read as a loose strip at the frame's edge; a headless screenshot looked at before the user sees it caught it.
- **Next Recommended Slice:** join the class stack and this stack into one playtest line; the Necromancer.

## 2026-12-14 — Join the class stack and the UI stack into one playtest line
- **Branch / Commit:** `auto/join-stacks` (a merge of `auto/second-resource-bar` into `auto/melee-reach`)
- **Base / PR:** `auto/melee-reach` (#236); brings in #230, #231, #234 and #235
- **Lane:** A
- **Task:** the user tests one build; the class work and the UI work had grown on two stacks from #227.
- **Changes:** conflicts resolved: rules version 42 for the joined rules (39 hub class change, 40–41 class stack), Welcome golden bytes, PROTOCOL; both test modules kept; tables regenerated (no change); saved-layout migration fixed for the joined classes (`barsSetUpFor`); a hub swap test over every offered class, the Sunwarden included.
- **Checks Observed:** the merge resolver ran every gate exit 0 (1,579 Rust, 850 Vitest, headless, server build and smoke, npm build, both WASM clippy, build-web); re-run fresh by the orchestrator: `run-critics.sh --auto` exit 0 (850 Vitest; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; WASM clippy), `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** the orchestrator checked the resolution (version entries, golden bytes, both test modules); no new behaviour beyond the migration fix and its test.
- **Learnings:** two stacks from one base cost a merge with a rules-version clash; new work goes on this joined line from now on.
- **Balance (Nightblade vs Gladiator, 64 games per format, release):** 1v1 7–57, 2v2 20–43 (1 draw); the Gladiator heals 2,880 a match to 1,269 (1v1) and parries 5.3 Nightblade blows a match (9.5 in 2v2).
- **Next Recommended Slice:** the loading fix onto this line; the Necromancer.

## 2026-12-14 — Crossed Blades' cooldown 15 s (the user's decision)
- **Branch / Commit:** `auto/crossed-blades`
- **Base / PR:** `auto/join-stacks` (#237), stacked
- **Lane:** A
- **Task:** the user's decision after the 64-game Nightblade vs Gladiator measurement.
- **Changes:** `crossed_blades` cooldown 60 s → 15 s; kit file, tooltip snapshot, generated tables. Rules version unchanged (data-only, as earlier balance passes).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1579 Rust, 850 Vitest, headless winner 0, WASM clippy; smoke skipped by `--auto` for a data-only change, run by the implementer); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** data-only, one number; the orchestrator checked the diff.
- **Learnings:** a defensive with a health-threshold bot rule barely uses a shorter cooldown (1.9 uses a 1v1 match); bot rules can hide a data change.
- **Next Recommended Slice:** the loading fix onto the joined line; the Necromancer.
## 2026-12-14 — The user's report: PC audio glitches during the loading screen (spread loading out)
- **Branch / Commit:** `auto/staggered-loading` (worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/second-resource-bar` (#235), stacked
- **Lane:** A
- **Task:** the user: "fix the initial loading problem breaking my audio, maybe don't load it all in parallel". The game has no audio; the page's main thread was saturated (every hub model, about 150 MB, fetched during the arena's own load).
- **Changes:** hub models load after the arena is ready, 2 at a time (`assets/data/loading.toml`); the hub cover waits while models still finish (60 s with no progress releases it); arena and model mips share one 6 ms per-frame budget; a long-task observer and per-phase timestamps under `loading` in `?debug` and in the telemetry startup report (optional fields; the door must deploy before the page, PROTOCOL).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1534 Rust, Python, node and Vitest, headless winner 0, server build and smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): the hub cover could lift before its models were in on a slow connection, and late models' shaders were never swept. Minor (fixed): one shared mip budget, the observer stops at ready, tests for a failed load freeing its slot, PROTOCOL deploy order, the hub still's frame cap checked (217 of 1500).
- **Learnings:** headless software rendering measures the shape (peak requests 204–213 → 33, asset-phase long tasks 39 → about 10, longest 2.0 → 1.2 s), not the user's GPU; the new `loading` numbers let the user's own machine report it.
- **Next Recommended Slice:** merge into the joined line; the Necromancer.

## 2026-12-14 — Merge the loading fix into the main line
- **Branch / Commit:** `auto/join-loading` (a merge of `auto/staggered-loading` into `auto/crossed-blades`)
- **Base / PR:** `auto/crossed-blades` (#238); brings in #239
- **Lane:** A
- **Task:** keep one playtest line (as #237).
- **Changes:** no code conflicts; this log kept both sides.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1585 Rust and the rest, headless winner 0, smoke and WASM clippy as reported in the PR); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** a clean merge; the orchestrator checked it.
- **Learnings:** none new.
- **Next Recommended Slice:** the Necromancer's slice 1 (running, based on #238; it merges this line before its commit).

## 2026-12-14 — Class kits Phase 3, Necromancer slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/necromancer-core` (worktree `/home/kskel/pitborn-sunwarden`; built on #238, moved onto #240 before commit)
- **Base / PR:** `auto/join-loading` (#240), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Necromancer, after its kit scan (no engine mechanics missing) and the user's four decisions. Built overnight without questions; choices are proposed defaults in BACKLOG.
- **Changes:** `necromancer.toml` (21 abilities, Break Free, both passives, the Ghoul, health 30,000, dispel types per decision); Grave Wardens' guard mark (purging it ends the guard); bot conditions `SummonsAtLeast`, `SummonNearTarget`, `TargetPurgeable`; 28 behaviour tests, a data test, bot condition tests, a headless scenario and a proof against the Sunwarden; the class playable; rules version 43; golden hash re-pinned (the new kit moved spell indices); wire-layout tests read spell bytes as varints (the encoding was already a varint).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1621 Rust, Python, node, Vitest; headless winner 0, the scenarios and the bot proofs; server smoke; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): the guard order's Magic dispel did nothing (no aura on the ally). Minor (fixed): Phylactery usable while stunned only; Rend the Ward's bot rule needs a purgeable target (used 29 times in the 1v1 proof); Carrion Bloom's range listed. 12 abilities and the Ghoul checked against the kit at 300 per 1%.
- **Learnings:** an ability's dispel type is meaningless unless it leaves an aura; the dispel test now fails on that.
- **Next Recommended Slice:** the Necromancer's slice 3 (looks, tooltips, guide, docs) and its icons; the Sunwarden's icons.

## 2026-12-14 — Class kits Phase 3, Necromancer slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/necromancer-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/necromancer-core` (#241), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Necromancer (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 21 abilities and a `units` table (the Ghoul's claw arc, rise burst and eyes on the placeholder body, validated at load); clip mapping, empty-handed; a claw-refreshed Hollow Brand flares small; the Mantle draws eaten Ghouls flying in; nine placeholders, a tooltip snapshot; the guide checked against data; a test that a Necromancer aura look never matches another class's in colour and motion; kit file, ADRs 0121 and 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1629 Rust, 856 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B). Important (fixed): the new unit checks untested; Soulwither and Choir read like the Nightblade's Hollow Rend and Hiltfall. Minor (fixed): palette slips, two tooltip wordings, Ghoul eyes drawn after real auras. 12 numbers checked against data.
- **Learnings:** a look test across classes found older look-alike pairs; each new class should run it.
- **Next Recommended Slice:** the PlagueDoctor's slice 1 (running in `/home/kskel/pitborn-plague`); the Sunwarden's and the Necromancer's icons.

## 2026-12-14 — Class kits Phase 3, PlagueDoctor slice 1: data, behaviour tests, bot, and caster bot policy
- **Branch / Commit:** `auto/plaguedoctor-core` (worktree `/home/kskel/pitborn-plague`, in parallel with the Necromancer's slice 3)
- **Base / PR:** `auto/necromancer-core` (#241), stacked beside #242; PR #243
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the PlagueDoctor; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `plaguedoctor.toml` (21 abilities, both passives); the shared test kit moved into `test.toml` (`bots/test.toml`; `test_melee` keeps its old kit through `include_tags`); `TargetAurasDamage`; bot policy for every class: stand still for a timed basic cast, casters keep 80% of their own basic spell's range, walk round pillars to regain sight (weapon bots excepted), no basic presses under loss of control, silence, lockout, `TargetNotImmune`, rules skip a hidden target by the server's own sight rule (`sees_for`, relays and summon areas included), the afflicted check reads every part of a cleanse; 25 behaviour tests, a scenario, a proof against the Necromancer; rules version 44; golden hash re-pinned (spell order).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (Rust, 854 Vitest, headless winner 0 with every scenario and proof, smoke 1137 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** two passes. First: no data errors; Important: Mana starved the filler, the caster bots stood at 5 m, froze behind pillars and ignored the Necromancer's Pallid Bolt (its earlier balance was measured with it barely firing). Second (bot policy): Important (fixed): the sight rule skipped Carrion Bloom and relays; Minor (fixed): weapon bots' pillar walk, constant rotations, comments, tests for regaining sight, the flip and knockback immunity.
- **Learnings:** a class's balance numbers mean little until its bot plays it; a per-ability breakdown (casts landed, refused, into immunity) finds bot bugs that win rates hide. Bookkeeping anchors differ between parallel branches: this entry landed in a follow-up commit because its first anchor existed only on the other branch.
- **Next Recommended Slice:** bring this bot policy into the Riftcaller (it loses every match for the same reasons); the PlagueDoctor's slice 3.

## 2026-12-14 — Join: the PlagueDoctor's slice 1 into the Necromancer line
- **Branch / Commit:** `auto/join-necro-plague` (main worktree)
- **Base / PR:** `auto/necromancer-visuals` (#242), merging `auto/plaguedoctor-core` (#243)
- **Lane:** A (merge only)
- **Task:** one line again, so the Riftcaller and later classes get the fixed caster bot policy and the Necromancer's looks.
- **Changes:** a merge; BACKLOG and ITERATION-LOG kept both sides; `web/src/generated/spells.js` regenerated (`ARENA_WRITE_GENERATED=1`). Rules version 44 (the PlagueDoctor's; the Necromancer's slice 3 changed no rules).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1665 Rust, 856 Vitest, headless winner 0, smoke 1140 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** not needed for a merge with no new code; conflicts were in planning files and a generated table.
- **Next Recommended Slice:** the Riftcaller's slice 1 restacked on this branch.

## 2026-12-14 — Class kits Phase 3, Riftcaller slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/riftcaller-core` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/join-necro-plague` (#244), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Riftcaller; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `riftcaller.toml` (22 abilities, Restless Space, Brimming); zones `per_side` caps (checked on restore); `except_ability` on damage bonuses; a unit's own damage never breaks its controls or takes its damage bonuses (ADRs 0118, 0103); anchor kind 0 is now the Riftcaller's Tear (fixtures look up `test_tear` by name); four Tear bot conditions; `bots/riftcaller.toml` (spenders wait for a control or distance; Rift Bolt is the filler); 34 behaviour tests, a scenario, a proof against the Sunwarden and the default class; rules version 45; golden hash re-pinned (spell indices moved; the shared kit's spells now take two bytes, so protocol tests build their expected bytes from the encoder).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1704 Rust, 856 Vitest, headless winner 0 with every scenario and proof, smoke 1138 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Important (fixed): Brimming's self-damage broke controls on the Riftcaller; the bot list put Rift Bolt above every spender. Minor (fixed): the 75% stack claim (needs two Riftcallers), six missing tests, each side's cap checked, Seamrend raising Brimming's burn, a misnamed test. Then a breakdown found the bot casting beside a free melee (Chainbite, Severed Word): fixed in the bot list.
- **Learnings:** for a caster, measure completed casts against interrupts before reading a win rate; a 1.5 s cast next to a melee with an interrupt almost never lands.
- **Next Recommended Slice:** the Riftcaller's slice 3 (looks, tooltips, docs); caster-versus-melee balance for the user.

## 2026-12-14 — Class kits Phase 3, Riftcaller slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/riftcaller-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/riftcaller-core` (#245), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Riftcaller (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 22 abilities and Brimming (cold white-blue rifts, ember and amber fire); an `[anchors]` table for Tears validated at load (side-coloured edge, sparks every viewer sees, Seam Collapse's glyph); streaks and ribbons for movement; Flux notch at 80 and the Sunwarden's Zeal notch at 60; the cross-class look test covers the Riftcaller; 11 placeholders (Rust and TS), a tooltip snapshot, the guide rewritten and checked; anchor-only ground spells hide their area line; dispel facts per effect (Interstice, Slagburn); kit file, ADRs 0108, 0117, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1715 Rust, 862 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked against data; Tears leak nothing about hidden owners. Minor (fixed): Score the Air's "1 ally within 1 m", an untested Zeal notch, Interstice's merged dispel fact, a speed zone printing "slower", Pare Away's wording.
- **Learnings:** the loader's required area on ground spells leaks into tooltips; facts should follow what the ability does, not what the loader needs.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (running in `/home/kskel/pitborn-plague`); then a join of the PlagueDoctor's slice 3 into this line.

## 2026-12-14 — Class kits Phase 3, PlagueDoctor slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/plaguedoctor-visuals` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/join-necro-plague` (#244), stacked beside #245
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the PlagueDoctor (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 21 abilities (poison green, bile yellow, amber); a Catching Fever thread from carrier to host; zone, proc and jumped-copy auras flare on the bearer only for every class (no caster flash or cast clip each second); a `procs` look table validated at load; the cross-class look test covers the PlagueDoctor; Toxicity on the second-resource bar; seven new placeholders (Rust and TS), 21 tooltips snapshotted, the guide checked against data; kit file, ADRs 0121 and 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1674 Rust, 859 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 14 tooltips and the guide checked against data; the bearer-only flare checked for other classes. Minor (fixed): `{jump}` zero handling matched between Rust and TS, Censer Vault's radius wording, the cap wording; the double puff left for the visual review.
- **Learnings:** periodic auras from zones had been replaying the caster's cast clip every second for every class; the look test should cover each class's zones.
- **Next Recommended Slice:** the Wildkeeper's slice 1 in this worktree; the Riftcaller's slice 3 (running).

## 2026-12-14 — Join: the PlagueDoctor's slice 3 into the Riftcaller line
- **Branch / Commit:** `auto/join-rift-plague` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/riftcaller-visuals` (#247), merging `auto/plaguedoctor-visuals` (#246)
- **Lane:** B (merge with small resolutions)
- **Task:** one line again with every built class, for the Bloodbinder and the Wildkeeper's later restack.
- **Changes:** 17 conflicted files kept both sides; one `{zone_damage}` (both added it); the Riftcaller's `every` helper renamed `eachTime`; the cross-class look test runs per class through one shared check; the Wasting Ague snapshot line takes the per-effect dispel format; Bent Haven shows no caster flash under the bearer-only rule (test, UI-REVIEW note); `spells.js` regenerated. Rules version 45.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1726 Rust, 865 Vitest, headless winner 0, smoke 1137 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass on the resolution: no Critical or Important findings; no lost hunks or duplicates; 80 placeholders the same in Rust, TS and ABILITIES. Minor: harmless reflows; "seven new placeholders" for the PlagueDoctor is six after the merge (ADR 0121 notes it).
- **Next Recommended Slice:** the Bloodbinder's slice 1 on this branch.

## 2026-12-14 — Class kits Phase 3, Bloodbinder slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/bloodbinder-core` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/join-rift-plague` (#248), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Bloodbinder; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `bloodbinder.toml` (23 abilities, Break Free, Lifeprice, Bled Thin); Lifeblood school; a health-cost heal never lands on its caster and its zone gives the caster no place; bot conditions `HasBond`, `LacksBond`, `PartnerBeyond`; Threadwalk aims at the partner; a killing health cost makes an ability unusable to bots; `close_in` on a bot rule (the bot closes to that ability's range while it is ready; a standing cast waits meanwhile); `bots/bloodbinder.toml`; 31 behaviour tests, a scenario, a proof against the Necromancer; rules version 46; golden hash re-pinned (spell indices moved).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1763 Rust, 865 Vitest, headless winner 0 with every scenario and proof, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Engine and data right (14 amounts checked). Important (fixed): the bot spent health for Blood with no ally to heal; Vertigo Bloom broke on its own bleeds; Heartseize never reached a caster from 24 m (`close_in`). Minor (fixed): the Swoon hold starved Vein Hook, comments and protocol wording.
- **Learnings:** a caster bot's standing range must give way when a short-range control is ready; `close_in` does that per rule.
- **Next Recommended Slice:** the Bloodbinder's slice 3; the Wildkeeper's slice 1 (in review fixes).

## 2026-12-14 — Class kits Phase 3, Bloodbinder slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/bloodbinder-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/bloodbinder-core` (#249), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Bloodbinder (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 23 abilities (crimson, garnet, bone-white); a pulse along links when health moves; a `[costs]` table validated at load (a self-bleed for health-cost spells, none under Ichor Carapace); Quickened Pulse kept apart from Chain Haul; Blood bar in garnet with a notch at 10; nine placeholders (Rust, TS, ABILITIES), health costs listed first, a tooltip snapshot, the guide rewritten and checked; kit file, ADRs 0108, 0113, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1772 Rust, 870 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked against data; no hidden information leaked by the cost bleed. Minor (fixed): Vein Hook listed as a health cost, the pulse direction wording, the Blood bar matching a low health bar, an ADR overstatement; the Carapace timing edge recorded.
- **Learnings:** check a new resource bar's colours against the health bar's low state, not only against other classes.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (review fixes), then a join, the Wildkeeper's slice 3 and the Tidesinger.

## 2026-12-14 — Class kits Phase 3, Tidesinger slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/tidesinger-core` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/bloodbinder-visuals` (#250), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Tidesinger; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `tidesinger.toml` (22 abilities, Call and Response); bot conditions `OnBeat` and `TargetDrAllows` (reads diminishing returns for the rule's control; refused on an ability without control); `bots/tidesinger.toml` (beat weave, timed casts into a control or from distance, heals during its own sleep, Saltmouth only on a cast, Sink Beneath below 25%); 32 behaviour tests, a scenario, a proof against the Necromancer; rules version 47; golden hash re-pinned (spell indices moved, no rule changed).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1808 Rust, 870 Vitest, headless winner 0 with every scenario and proof, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Data right (12 numbers). Important (fixed): Shoalsleep cast into full diminishing returns (45 starts a 2v2 match, now 15); the Sink Beneath test did not prove the decay pause. Minor (fixed): heals skipped during its own sleep, Saltmouth on melee, tests at exactly 30% and Floodtide's cap.
- **Learnings:** without dampening or a tiebreak, two healers draw at the limit every time; a balance table needs a draws column.
- **Next Recommended Slice:** the Tidesinger's slice 3; then join the Wildkeeper.

## 2026-12-14 — Class kits Phase 3, Tidesinger slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/tidesinger-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/tidesinger-core` (#251), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Tidesinger (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 22 abilities (sea colours; four motions changed to pass the look-alike test); cast-time ground footprints from each timed cast's area for any class (side-coloured, hidden casters show nothing, a hidden target's strip follows the caster's facing); a beat ring everyone sees (`tempo.beat`, validated); Cadence bar in cerulean with a notch at 10; seven placeholders, a snapshot, the guide rewritten and checked; kit file, ADRs 0102, 0108, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1817 Rust, 875 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked; the footprints and the beat ring leak nothing. Minor (fixed): a hidden target's strip pointed at the origin; an ADR list missed Shoalsleep Air.
- **Learnings:** cast footprints are a cheap counterplay aid every class gets from data; check what hidden units' zeroed positions do to any aimed visual.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (review fixes), its join and slice 3; then Phase 4.

## 2026-12-14 — Class kits Phase 3, Wildkeeper slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/wildkeeper-core` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/riftcaller-core` (#245), stacked beside #247–#252
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Wildkeeper; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `wildkeeper.toml` (the kit, the hound, both passives); `on_anchor` zone rule (Pack Oath's reduction on the hound alone); `kit_rule = true` passives may have no effects (typos still fail); the hound may leap to its owner (Stand Over on the keeper); `ForcedMotion::is_valid` accepts a companion leaping at a unit (snapshots with a hound mid-leap were refused); bots measure relayed abilities' range from the hound; `CompanionOrder`, `CompanionOrderNot`, `NoFreeEnemyWithin`; `bots/wildkeeper.toml`; 26 behaviour tests, a wire test, a scenario, a proof against the Necromancer; rules version 46; golden hash re-pinned (spell indices moved).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1739 Rust, 856 Vitest, headless winner 0 with every scenario and proof, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Wire fix correct and at the shared check; data right (10 abilities). Important (fixed): Drowsing Pollen cast on enemies carrying the keeper's own Gnawing Brambles. Minor (fixed): a filter, empty passives allowed silently, hound health in docs, PROTOCOL's unit goals, Gnaw Away's wording. The first implementer stalled mid-fix with nothing running; a second finished it.
- **Learnings:** if an implementer stops changing files and runs nothing for a long time, stop it and hand the state to a fresh one with a list of what to check.
- **Next Recommended Slice:** join the Wildkeeper into the newest line, then its slice 3.

## 2026-12-14 — Join: the Wildkeeper's slice 1 into the newest line
- **Branch / Commit:** `auto/join-wildkeeper` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/tidesinger-visuals` (#252), merging `auto/wildkeeper-core` (#253)
- **Lane:** A (merge with resolutions)
- **Task:** every class on one line again, for the Wildkeeper's slice 3 and Phase 4.
- **Changes:** 16 conflicted files kept both sides (classes in wire order Wildkeeper, Bloodbinder, Tidesinger); rules version 48, golden hash re-pinned (the Wildkeeper's kit moved later spell indices); tests that used the Bloodbinder as the class nobody may play now check every class is playable; a wire fix found by the network bots: a heal from a direct-hit spell with a leech (Vein Hook) was refused (`WireSource::is_valid`, a test, PROTOCOL); generated files regenerated.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1852 Rust, 875 Vitest, headless winner 0 with all nine class proofs, smoke 1138 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass: no Critical or Important findings; no lost hunks (counts match both sides); the wire fix minimal and at the shared check. Minor: a leech on a zone tick would still be refused (no data uses it); log spacing and the doc comment fixed here.
- **Learnings:** the network bots in `check.sh` are the only gate that sends every class's events over the wire; a class line that never ran them with that class's bots can hide a wire refusal.
- **Next Recommended Slice:** the Wildkeeper's slice 3; slice 4.1 restacked on this line.

## 2026-12-14 — Class kits Phase 4.1: retire the shared test kit from normal matches
- **Branch / Commit:** `auto/retire-test-kit` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/join-wildkeeper` (#254), stacked (built on #252, restacked onto the join)
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 4.1.
- **Changes:** `custom_only` on `test.toml`; offered classes read from data (outside custom lobbies: playable, not a fixture, not custom-only); the door refuses the test kit in queue, challenge and answer requests (`class_custom_only`) and for a party member holding it (`party_class_custom_only`), and `door_seat` seats the Gladiator as a backstop; link matches seat the Gladiator; the hub refuses `Hello.class` and `SetClass` for a class it does not offer (`ClassNotOffered`, final); the page offers the test kit only in the custom lobby, turns a saved test choice into the Gladiator, and sends the held class on reconnect; bots and the balance tool use real classes only; protocol version 44; ADR 0095 amended, ADRs 0097 and 0128 noted, PROTOCOL, BOTS, ABILITIES, BALANCE, BROWSER scenario 80.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1855 Rust, 878 Vitest, headless winner 0 with all nine class proofs, smoke 1136 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass: no Critical or Important findings; no path puts the test kit into a queued, ranked or challenge match; a stale saved class cannot loop disconnects. Minor (fixed): link matches seated the test kit, the party refusal blamed the leader, three missing tests, the reconnect sent the wrong class.
- **Learnings:** keep one server-side backstop (seat a default) behind every request-time refusal, so a path nobody thought of still cannot carry a retired class into a match.
- **Next Recommended Slice:** the Wildkeeper's slice 3 (running), then 4.2 across all nine classes, then 4.3.

## 2026-12-15 — Class kits Phase 4.2: balance tooling for all nine classes
- **Branch / Commit:** `auto/balance-all-classes` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/retire-test-kit` (#257), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) slice 4.2. No balance changes.
- **Changes:** `balance` runs pairs on one thread per core with results in order (`--jobs`; identical to one thread); every cross-class pair from both sides (`--one-side` keeps the old); `balance_report.rs`: per-class summaries per format (win and draw rates, length, damage and healing per second, control dealt and taken counted once when controls overlap), 1v1 and 2v2 matrices `W-L-D (win%)`, a sides table; `--out` Markdown, `--csv`; docs/BALANCE.md, docs/DEVELOPMENT.md; the first full report `docs/balance/2026-12-15-all-classes.md` and hand-written notes `docs/balance/2026-12-15-notes.md`.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1862 Rust, 878 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass: determinism and aggregations verified by recomputation for five classes; no data or bot file changed. Important (fixed): a report claim that the melee classes lead 2v2 (the Nightblade and the Necromancer do). Minor (fixed): notes could be overwritten, the printed build profile, win% definitions, overlapping control counted twice, worker panics, a stronger report test.
- **Learnings:** a side-bias check needs many seeds: 10-21 at seeds 1–8 became 131-117 at 1–64.
- **Next Recommended Slice:** the Wildkeeper's slice 3 (fixing review findings), then 4.3.

## 2026-12-15 — Class kits Phase 3, Wildkeeper slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/wildkeeper-visuals` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/join-wildkeeper` (#254), stacked beside #257 and #258
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Wildkeeper (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 21 abilities and Harry's bite; hound commands burst on their target with no flight; ribbons for Bowl Over and Stand Over, Stand Over's link pulse; glyphs for Pack Oath and Bristling Howl; a hound `units` entry (bite, regrowth, eyes; Guard and Harry signs above the hound for every viewer, a ring on the unit for the keeper; Heel bursts only on a command); an instant zone's first pulse plays the cast gesture and later pulses only burst (Pack Oath, Crimson Font, Ashfall Breach with a new `periodic`, Fume Flask); Essence bar leaf-6; the look-alike test covers the hound's marks; three placeholders, relayed areas named by the hound, a snapshot, the guide checked; kit file, ADRs 0108, 0111, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW. The first run stopped at the usage limit and resumed after it reset.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1865 Rust, 879 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Important (fixed): the zone-pulse change took the only gesture from four instant zone spells and Ashfall Breach's hit bursts; order marks were shown to the keeper only, against the kit's counterplay (a design change the run may not make). Minor (fixed): Heel bursting when an order lapsed, the Essence bar matching the friendly frame glow, the hound's marks outside the look-alike test. 12 numbers checked.
- **Learnings:** when a kit file's counterplay names what enemies see, treat it as a requirement for the looks.
- **Next Recommended Slice:** the final join (this branch with #258), then 4.3's summary.

## 2026-12-15 — Join: the Wildkeeper's looks with Phase 4.1 and 4.2
- **Branch / Commit:** `auto/join-final` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/balance-all-classes` (#258), merging `auto/wildkeeper-visuals` (#259)
- **Lane:** A (merge only)
- **Task:** one line with every slice of the plan before 4.3's summary.
- **Changes:** BACKLOG and ITERATION-LOG kept both sides; `spells.js` regenerated. Rules 48, protocol 44.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 882 Vitest, headless winner 0 with all nine class proofs, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** none needed: conflicts only in planning files and a generated table.
- **Next Recommended Slice:** 4.3, the summary for the user.

## 2026-12-15 — Class kits 4.3: summary for the user

While you slept, the run took the defaults its kit scans recommended. Every one is marked "proposed" in data and docs. Nothing is merged. Rules version 48, protocol 44.

### 1. What shipped

All nine classes are playable: their kits are in data, bots play them, and each has looks, tooltips and a checked guide.

| Class | Done | PRs | Behaviour tests |
| --- | --- | --- | --: |
| Gladiator | a–g | #212–#217, #219, #220 | 24 |
| Nightblade | a–g | #221–#226 | 37 |
| Sunwarden | slices 1, 3 (icons 13 of 26) | #228, #229, #232 | 32 |
| Necromancer | slices 1, 3 | #241, #242 | 30 |
| PlagueDoctor | slices 1, 3 | #243, #246 | 25 |
| Riftcaller | slices 1, 3 | #245, #247 | 33 |
| Wildkeeper | slices 1, 3 | #253, #259 | 26 |
| Bloodbinder | slices 1, 3 | #249, #250 | 30 |
| Tidesinger | slices 1, 3 | #251, #252 | 31 |

Changes that affect every class:

- **Caster bot policy (#243).** Bots stand still for timed casts and keep 80% of their basic spell's range. They walk round pillars to regain sight, don't cast under loss of control, and skip hidden targets and casts into immunity. Later classes added `close_in` and `TargetDrAllows`.
- **Own damage (#245).** A unit's own damage never breaks its own controls and never takes its own damage bonuses.
- **Looks:**
  - Cast footprints for timed area casts (#252).
  - Zone, proc and jumped auras flare only on their bearer (#246).
  - Health-cost spells draw a small self-bleed (#250).
  - An instant zone's first pulse plays the cast gesture (#259).
- **Test kit retired (#257).** The Gladiator is the default class for players, bots, browser practice and link matches. The test kit is offered in custom lobbies only.
- **Balance tool (#227, #258).** It plays every pair from both sides and reports win and draw matrices.
- **Your requests:**
  - Class swap in hub and practice (#231).
  - The second-resource bar with notches (#235, #247).
  - Melee reach 5 m (#236).
  - Staggered loading (#239).
  - The Hollow Rend crash (#230).
  - Your three bug reports (#234).
  - Crossed Blades 15 s (#238).
  - Your balance changes (#227, #229, #233).

**Merge order** (bottom up; a join PR brings in its side PRs):
- #177–#183 Phase 0 → #184–#206 Phase 1 → #207–#211 Phase 2
- #212–#220 Gladiator → #221–#226 Nightblade → #227 balance tool
- #228, #229, #232, #233, #236 → #237 (joins #230, #231, #234, #235) → #238 → #240 (joins #239)
- #241, #242 → #244 (joins #243) → #245, #247 → #248 (joins #246)
- #249–#252 → #254 (joins #253) → #257 → #258 → #260 (joins #259) → this summary
- Dependabot #169, #174, #255 and #256 are separate, on `main`.

### 2. Decisions waiting for you

Each item below is a proposed default. Where the run recorded an alternative, it follows "alt".

**Every class**
- A unit's own damage never breaks or wears down its own controls, and its own damage bonuses don't raise damage it deals itself.
- Health costs are not damage. A heal paid in health never lands on its caster.
- The Gladiator is the class for anyone who hasn't chosen one. Tests, headless runs and the hub's training enemies keep the test class.
- Class swap: allowed any time in the hub, even in combat or fallen, as a full reset. At most one swap a second. Each class keeps its own bars.
- Older engine defaults from slices 1.10b–1.16 and 2.2 are listed in BACKLOG line 21. For example: fears and roots break at 15% after 0.5 s; 18 summons per team; an 80% redirect cap.

**Gladiator:** health 33,000; it may switch its weapon's target while stunned; Headlong 30 m/s; the bot's Vaulting Strike closes a 6–8 m gap; bot thresholds.

**Nightblade:** Energy starts full; only Twinfang Cut and Crescent Toss count as builders (Twilight Reel and Nightburst give their 10 Dread but no ambush, Moonless Hour or rear bonus); the shade has 10% health and rises beside its target, not behind; Shadeslip lands behind allies too; bot thresholds.

**Sunwarden:** Witness capped at 5 Zeal a second; Sun Tithe may shield a summon (alt: players only); Kiln Flash catches 3; a parry stops only damage; the chains pull up to 22 m; White Heat can't be purged; Sun Tithe's drawn thread (keep, dim or drop?).

**Necromancer:** "beside" for Clutching Dead means 5 m, not 3 m; Dread Visitation 1.8 s; Grave Wardens' 8 s purgeable mark; Ghouls fight on during Phylactery and count toward area caps; proof opponent the Sunwarden; teal souls (alt: violet).

**PlagueDoctor:** cleansing Wasting Ague leaves its healing cut; Rigor Dart 3 s (was 4); Theriac 3,000 (was 15%); Bile Needle free (alt: 3 Mana with 5 a second regen); a Toxicity notch at 40? Not applied, offered: Slumber Phial 6 s, Numbroot a 12 s cooldown, Mercy Dose capped at 5,000.

**Riftcaller:** Rift Bolt 2,100 (was 3,000); Stretched Mile a 12 s cooldown and 6 s slow; Elsewhere 4 s (was 6); Pocket Fold 3 s (was 4); Reknit −30%; Fold Shut 5,000 (was 6,000); enemies can't close Tears; Bent Haven holds 3 a side; white-blue rifts (alt: violet). **Second proof opponent:** against the Sunwarden alone, Fold Shut never fires in 2v2, so the proof also plays the default class. Confirm or replace.

**Wildkeeper:** hound 15,000; Heartwood Mend 5,880 + 840 and Sap Draught 2,520 (about 30% under the kit); Harry's slow once every 6 s; Stand Over can protect the keeper; Bowl Over 3 s; Pet effects undispellable; Lichen Mantle 4,500; Gnaw Away takes a Magic shield first; Essence bar `leaf-6` with no notch; everyone sees the order above the hound, as the kit says, and the keeper also sees a ring on the unit.

**Bloodbinder:** Blood from enemy damage 0.5 per 1%; two schools, Lifeblood for heals and bonds and Blood for damage and control; Kinbond purgeable; Exchanged Hearts and Opened Artery share a cooldown; Heartseize 3 s (was 4); Leaden Veins a 12 s cooldown; Reclaim 3,780; Vein Hook 1,800 with 50% leech; bond line in team colours (alt: crimson); Blood notch at 10 (alt: 25 or 40).

**Tidesinger:** Shoalsleep Air 6 s (was 7), 1.7 s cast; Freshet 3,000 and Breakwater Veil allies only; Saltlash's slow 2 s (was 3); Rolling Breaker damages only its target; Spindrift Ring pushes 2; cleanses never lift crowd control; Nacre Mantle can't be used mid-cast (allowing it needs an engine change); footprints in side colours (alt: foam); Cadence notch at 10 (alt: 25).

### 3. Balance

From `docs/balance/2026-12-15-all-classes.md` (seeds 1–8, 5,184 matches, a 180 s limit). Each cell is W-L-D (win %).

| Class | 1v1 | 2v2 |
| --- | --- | --- |
| Gladiator | 461-50-1 (90%) | 389-121-2 (76%) |
| Nightblade | 432-79-1 (84%) | 412-100-0 (80%) |
| Sunwarden | 387-124-1 (76%) | 350-160-2 (68%) |
| Necromancer | 206-250-56 (40%) | 407-53-52 (79%) |
| Wildkeeper | 239-208-65 (47%) | 148-250-114 (29%) |
| PlagueDoctor | 147-365-0 (29%) | 126-386-0 (25%) |
| Tidesinger | 127-197-188 (25%) | 132-196-184 (26%) |
| Riftcaller | 67-440-5 (13%) | 17-495-0 (3%) |
| Bloodbinder | 47-400-65 (9%) | 89-309-114 (17%) |

The clearest questions:
- **Casters vs melee.** The PlagueDoctor and the Riftcaller go 0-64 in 1v1 against the Gladiator and the Nightblade, and almost the same against the Sunwarden. Do casters need more range safety, protection from interrupts, or more damage?
- **Healer draws.** The Tidesinger draws 37% of its 1v1 matches and 36% of its 2v2. Its mirror and its games against the Wildkeeper and the Bloodbinder always draw. There is no dampening and no tiebreak. Options: dampening, a health tiebreak at the limit, or more healer damage.
- **Necromancer in 2v2.** It wins 40% of 1v1 matches but 79% of 2v2. Against the Gladiator it goes 20-44 in 1v1 and 57-7 in 2v2; against the Sunwarden it goes 62-2 in 2v2.
- **Riftcaller in 2v2.** It wins 3%, going 0-64 against six classes.
- There is no side bias: side 0 takes 49% of decided matches.

### 4. Human review

- **Looks, per class (UI-REVIEW).** Each class has a "spell looks" entry and a "tooltips and guide" entry. The Gladiator and the Nightblade also have icon entries. Engine looks from Phases 1 and 2 are still pending too.
- **Spots to check:**
  - The Gladiator's Two-Handed Arc and Sweeping Cut at 40 px.
  - The older cross-class look-alike pairs.
  - The PlagueDoctor's two strain marks and the double puff inside a Fume Flask cloud.
  - The Wildkeeper's Essence bar next to the health bar.
- **BROWSER scenarios.** 76 (loading), 78 (class swap and per-class bars), 79 (second-resource bar) and 80 (test kit only in custom lobbies).
- **Icons are blocked on the Gemini quota.**
  - The Sunwarden has 13 of 26. The masters are copied to the gitignored `assets/icons/source/sunwarden/` in the main worktree.
  - The Necromancer (24), PlagueDoctor (24), Riftcaller (25), Wildkeeper (24), Bloodbinder (26) and Tidesinger (24) have none, so 160 icons are missing.
  - Options: the Gemini web app, the quota reset (around 2026-12-19), or another source.
- **Meshy models to ask about (paid).** The Ghoul, a Riftcaller Tear, the hound and the Nightblade's paired blades. Free CC0 props could become held items: a potion for the PlagueDoctor, a chalice or knife for the Bloodbinder.
- **Missing animation clips.** The two-handed swing comes first. Every class file lists the rest. Until then, casters play the cast gesture and melee the 1.3× punch.

### 5. Earlier open questions

- **Hollow Rend.** 12 → 13 per Dread point is +8.3% after rounding. Keep 13, or use 13.2 for an exact +10%?
- **Class menu fix (#234).** Does it show after a hard reload (Ctrl+Shift+R)?
- **Loading change (#239).** Did it fix your audio glitch?

### Checks for this slice

`run-critics.sh --auto` exit 0 and `./scripts/build-web.sh` pass, run fresh after the final edit (counts in the PR). One fresh-eyes fact check: the balance table, PR numbers, versions and icon counts were confirmed; six behaviour-test counts, a Nightblade line and the balance PR list were corrected.

### 6. What's left in the plan

- **Step d (icons)** for seven classes. The per-class boxes from the Sunwarden to the Tidesinger and the Phase 3 step boxes stay unchecked until their icons land.
- **Still open in BACKLOG:** showing diminishing returns on unit frames (the follow-up from slice 1.1).

## 2026-12-15 — Fix: the second resource bar on units that do not use it, and its gap
- **Branch / Commit:** `auto/fix-second-bar` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/class-kits-summary` (#261)
- **Lane:** B (UI)
- **Task:** the user's report: the Dread-style bar showed on every unit (the training dummies' 0/100) and hung below the frame with a gap.
- **Changes:** a frame shows its second bar only when the class does something with the resource (an ability of its kit costs, spends, gains or reads it, a passive keys on it, or an aura, cast or heal pulse builds it). The hub's training dummies play the Test kit, which has carried an unused Toxicity since slice 0.5. Layout samples, whose class is unknown, keep the bar. The trough's stone tucks 4 px up under the frame's lower edge, behind its art and shadow, while the bar stays in front of them; the room below each frame shrinks by those 4 px plus the old 2 px gap, so frames and a two-resource frame's cast bar sit 6 px closer, with the same gaps as before. Checked in a headless screenshot of a static frame mock.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 885 Vitest, headless, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. The tucked trough first sat behind the frame's shadow and glows, so they washed over the bar's top edge; now only the stone goes behind. The log's claim of unchanged spacing corrected. Classes, `classId` and tests checked with no issue.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Every resource bar coloured
- **Branch / Commit:** `auto/resource-colours` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/fix-second-bar` (#262)
- **Lane:** B (UI)
- **Task:** the user's request: the resource bars should be coloured. Until now only Blood, Cadence and Life Essence had their own colour on the first bar; every other first bar was the same sky blue.
- **Changes:** each resource's colour is set on its track by data id, on whichever bar shows it, so its fill, spark and lit notch take it: Mana sky-4; Momentum ember-4 (spark gold-5); Energy gold-5; Dread arcane-4; Zeal gold-3; Suffering arcane-3; Souls teal-4 (was arcane-3, now apart from Suffering above it); Toxicity leaf-5 (spark ochre-1); Flux arcane-6 (spark sky-7); Blood, Cadence and Life Essence unchanged. A test checks that every offered class's resources have a colour, that a class's two bars differ, that none is health's leaf-4 and that no two resources share one. Proposed, to confirm with the user; checked in a headless screenshot of all nine classes' frames.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 885 Vitest, headless, `npm run build`); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** none: a colour change in data-keyed CSS, checked by the new test and the screenshot.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — The low resource warning only for pools spent down, in the bar's colour
- **Branch / Commit:** `auto/resource-colours` (worktree `/home/kskel/pitborn-sunwarden`), a second commit on #263
- **Lane:** B (UI)
- **Task:** the user's report: the Gladiator's empty Momentum pulsed the low resource warning, in sky blue.
- **Changes:** the warning now fires only for a first resource its class starts full and spends down (Mana, Energy). Builders that start empty or part-full (Momentum, Zeal, Flux, Suffering, Blood, Cadence, Life Essence) never warn. A class or resource the tables don't know keeps the old behaviour. The pulse glows in the bar's own spark and colour, not sky. Proposed, to confirm with the user.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** none: a small rule with a test for every class.

## 2026-12-15 — The user's two-resource frame art
- **Branch / Commit:** `auto/frame-two-troughs` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/resource-colours` (#263)
- **Lane:** B (UI art)
- **Task:** the user supplied frame art with a third trough for a class with two resources, with and without the portrait. Use it instead of the separate stone trough hung under the frame.
- **Changes:** the masters are in the gitignored `assets/ui/source/` (`unit-frame-two.png`, `unit-frame-bare-two.png`). `scripts/prepare_ui_art.py` prepares both: each is drawn as wide as its one-resource form, with its own pre-shrunk ladder and measured troughs (`.two-resources` blocks in `unit-frame-art.css`). The existing frame files come out byte-identical. A unit with a second resource wears that art, and its bar sits in the painted third trough. The trough cut from the bare art under the frame is gone. The forms are painted nearly alike in shape (2.862 against 2.851 for the portrait frame), so every frame now keeps only the fraction of a pixel between its form and the tallest of its kind, not the old 17.6 px of room. Frames and lists sit tighter, and the cast bar hangs 2 px below any frame. In a two-resource frame, the first bar's text is 8 px like the second's, since its trough is about half as tall. Checked in a headless screenshot of all four forms.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** one pass, no bugs found. It checked the removed variables, frame sizes, mirrored frames, the ladder pattern, the bare width and the measured troughs against the masters. ADR 0094, UI-REVIEW, BROWSER scenario 79 and a test comment still described the old trough; all updated.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — The thin resource bars' text fitted to their troughs
- **Branch / Commit:** `auto/frame-two-troughs` (worktree `/home/kskel/pitborn-sunwarden`), a second commit on #264
- **Lane:** B (UI)
- **Task:** the user's report: in the two-resource frame, the resource text overlapped the thin bars.
- **Changes:** each thin resource bar (both bars in a two-resource frame) is a size container. Its text is 136% of the bar's inner height, so the digits (about 0.72 em) fill the trough's inside, nudged down past the font's descender room. A tight dark outline replaces the drop shadow. The finisher notch keeps to the rims (2 px, 1 px out). At the frame's base size the digits are about 4.5 px tall, the most a 6.5 px trough holds; a larger layout scale enlarges them with the frame. Checked in headless screenshots at 1× and 3×.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** none: CSS sizing checked by screenshot and a test.

## 2026-12-15 — The thin bars' text centred whatever the font
- **Branch / Commit:** `auto/frame-two-troughs`, a third commit on #264
- **Lane:** B (UI)
- **Task:** the user's report: the first resource bar's text still sat too low, outside the bar. The fixed 0.1 em nudge suited the Linux headless font. On Windows (Inter if installed, else Segoe UI), the digits sit lower in the line, so the nudge pushed them out.
- **Changes:** the thin bars' text box is trimmed to its digits (`text-box: trim-both cap alphabetic`), so the bar centres them by their own height in any font, at 125% of the trough's inside height. Without the pulse (reduced motion), the low resource edge is now in the bar's colour, not sky. Checked in headless screenshots with the Windows Segoe UI files and with DejaVu Sans.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, 88 node unit tests, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass, with 19 font files in `dist/assets`.
- **Fresh-Eyes Review:** none: CSS centring, checked in two fonts and by a test.
- **Also in this commit, the user's request:** make the fonts the same on every OS and browser. The game now bundles its own fonts, Inter Variable for all text and JetBrains Mono Variable for codes and identifiers (`@fontsource-variable/*`, OFL-1.1, pinned; Latin and other subsets load by unicode range). They are imported before the Radix styles. `--font-sans` and `--font-mono` in `base.css` replace the system stacks (`Inter, ui-sans-serif, system-ui`; `ui-monospace, monospace` in eight places), and Radix Themes' font variables point at them. A new test checks that every `font-family` uses them. The lockfile gains only the two packages (the local npm's format churn reverted). `web/privacy.html`, a standalone page, keeps its system font.

## 2026-12-15 — Training dummies never fall
- **Branch / Commit:** `auto/dummy-never-dies` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/frame-two-troughs` (#264)
- **Lane:** A (rules)
- **Task:** the user's request: training dummies still heal to full but never go below 1 HP, so a rotation spammed on one is never cut off.
- **Changes:** in a hub world, a training enemy brought to 0 health keeps 1, once every blow of the tick has landed and before deaths are counted. It never falls, gives no kill or refund and stays a target. It heals to full at the end of the tick its combat timer runs out (6 s after the last blow, ADR 0112); before, it fell and stood up at full 5 s later. Players are unchanged. Rules version 49. ADR 0075 amended; BROWSER scenarios 35 and 61 updated. The hub test now checks that a minute of spam never fells it, that it reaches 1 health, that it stays hurt while in combat and that it is full the tick combat ends.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, smoke 1139 cross-seat hash checks with 0 mismatches and 17/17 rejoins, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, one High finding, fixed. The first version floored health only at the end of the tick, so within a tick that hit a dummy at 1 health it read 0. Auras landing with the blow, consumes and procs skipped it, and each hit's number was capped at 1. Health now stops at 1 where blows land, and hit numbers on a training enemy are their whole amount (tested). It found nothing after the floor that could leave a dummy at 0, no client divergence from the end-of-tick heal, and nothing that relies on dummies dying.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Clearer slot keys and mouse bindings
- **Branch / Commit:** `auto/mouse-binds` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/dummy-never-dies` (#265)
- **Lane:** B (UI)
- **Task:** the user's requests: "I can't really see the keybinds well on the action bar, can you make them clearer" and "I need to be able to use mouse keybinds, scroll up/down middle click".
- **Changes:**
  - **Slot keys:** each action slot's key is bold Inter, light with a dark outline, scaled with the slot (24%, at least 12 px). Before, it was the browser's 10 px monospace.
  - **Short labels:** `shortLabel` shortens the key: `SE`, `N5`, `M3`, `M4`, `M5`, `WU`, `WD`, `` ` ``. Only the first binding shows, and the tooltip names both.
  - **New binding codes:** `MouseMiddle`, `Mouse4`, `Mouse5`, `WheelUp` and `WheelDown`, plain or with Shift. Saved profiles keep them.
  - **Mouse buttons:** the input router takes the middle and side buttons as held keys, anywhere but a text field or a window. A bound button suppresses autoscroll and page back/forward.
  - **Wheel:** over the game canvas, a bound wheel turn is one press (at most one every 100 ms) instead of zoom. An unbound direction still zooms.
  - **Capture:** the bindings editor and quick binding capture mouse buttons and wheel turns. Left and right clicks never bind.
  - **Docs:** BROWSER scenario 81 is new, and the controls note and UI-REVIEW are updated.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 891 Vitest, web build); `./scripts/build-web.sh` pass (315 resources).
- **Human Review:** the user approved the clearer keys ("much better approved", 2026-12-15) after testing on the local stack.
- **Fresh-Eyes Review:** one pass found three bugs, a cosmetic issue and a palette nit, all fixed. Each fix is tested except the dead `title`, which was removed.
  - **Hover cursor:** any mouse press cleared it, so a ground spell on a mouse button lost its aim point. Now only the camera's left and right buttons clear it.
  - **Wheel limit:** it relied on held state, which an action opening a panel cancels, so one gesture could fire twice. It is now counted by time, and its timers are cleared on dispose.
  - **Menu button:** the menu's own mouse button could not close it. It now does, as its key does.
  - **Cosmetic:** the dead `title` on the key label is gone.
  - **Palette nit:** a CSS comment is reworded.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Tooltip sections and colour
- **Branch / Commit:** `auto/tooltip-sections` (worktree `/home/kskel/pitborn-tooltips`)
- **Base / PR:** `auto/mouse-binds` (#266)
- **Lane:** B (UI)
- **Task:** the user's request: "the UI for the tooltips needs to be improved, needs to show the icon and color sections of the tooltip to be very clear."
- **Changes:**
  - **`TooltipCard`:** takes an `icon`, a `school` that tints the heading, per-fact tones (a resource or a school) and a `ready` status. It now orders heading, facts, description, status, footer.
  - **`markNumbers`:** marks the description's numbers.
  - **Spell tooltips:** show the spell's icon. The cost is in its resource's colour and the school in its own.
  - **Aura tooltips:** show their icon.
  - **Styles (`tooltip.css`):** sections, school and resource tones from the palette, and the spell card fitted to the tooltip so it never scrolls sideways.
  - **Docs:** ADR 0121 amended, BROWSER scenario 82 and UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 893 Vitest, web build); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass found two bugs and four minor issues, all fixed. The first two are tested.
  - **Class guide:** it showed each icon twice, since its row already draws one. The card now takes `icon={false}` there.
  - **Number marking:** `markNumbers` coloured the comma or full stop after a number, and a digit inside a word such as "1v1". It now marks whole numbers only.
  - **Status case:** the status's uppercase spelled units as "3.2 S". It now keeps its case.
  - **Red flash:** the global cooldown and a cast of the player's own flashed red after every cast. They now show plain text with no badge.
  - **Unit tooltip:** it took the facts well. The well is now on spell cards only.
  - **Import:** a duplicate import is merged.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Shadeslip lands on the ground
- **Branch / Commit:** `auto/shadeslip-grounds` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/tooltip-sections` (#267)
- **Lane:** A (rules)
- **Task:** the user's request: "I want shadeslip to put you on the ground if you press it mid jump."
- **Changes:**
  - **Data:** a `Teleport` effect gains `grounded` (default false). With it, the caster lands on the floor at the landing point: height 0, no rise or fall, momentum cleared as before. The jump is over, so it may jump again on the next tick. Shadeslip sets it; its tooltip says "on your feet even mid-jump". No other teleport changes.
  - **Rules:** the instant move (`Moving::Teleport`) carries the flag from the effect, a proc's teleport to the companion included. A teleport without it keeps the jump as before: the caster reappears at its height and rises or falls on, landing where it appeared on the tick the jump would have.
  - **Client:** no change. Casts are never predicted, so the prediction takes the landing from the snapshot (height and vertical velocity are on the wire) and replays the inputs since from the ground.
  - **Docs:** ADR 0106 amended (the user's request, 2026-12-15), ABILITIES §4.8 and the effect table, the Nightblade's design doc, BROWSER scenario 83 (pending human review); generated spell data regenerated. Rules version 50.
  - **Tests:** Shadeslip mid running jump lands on the ground where a cast from the ground lands, stays put and jumps again the next tick; the same at a hub training enemy; an ungrounded teleport (`test_shadestep`) keeps the jump tick for tick; `grounded` parses; the prediction replays a jump after the landing from the ground.
- **Checks Observed:** `run-critics.sh --auto --base auto/tooltip-sections` exit 0 (1879 Rust, 893 Vitest, headless, smoke 1138 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass found no blocking bugs, two low findings and one doc inaccuracy, all fixed.
  - **Swallowed jump:** jump and Shadeslip pressed together from the ground lost the jump but still sent `Jumped`. A caster still on the floor now keeps its jump, and this is tested.
  - **BROWSER scenario:** it promised no bob online, but a cast is not predicted. It is reworded.
  - **ADR text:** the ADR's sentence on a same-tick jump is corrected.
  - **Checked and found fine:** flat floors everywhere (`height` is above the floor), no other airborne state, `grounded` only on `Teleport`, and the generated data matching.
- **Next Recommended Slice:** ask whether Threadwalk, Stepthrough and Sink to the Roots' teleport to the companion should land on the ground too; then Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Pets and healing dummies in the hub
- **Branch / Commit:** `auto/hub-summons` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/shadeslip-grounds`
- **Lane:** A (rules)
- **Task:** the user's bug report: "there's a bug with summons in the hub, its not summoning my umbral, i also noticed this on the other classes not summoning their pets". `Arena::raise` returned early outside a match (ADR 0110 said hub worlds raise nothing). In the same slice, the user's decisions on room (20 players a world, a roster of 64) and their request for healing dummies: "I need healing dummies, that are friendly and health acts opposite of the enemy training dummies, starts 1 and when it reaches 100 will reset back to 1 after a second. make them have a green shade on the training dummy model and add 4 of them to Hub."
- **Changes:**
  - **Pets in hub worlds:** each pet takes a slot of its own (`Occupant::Summon`, team 0, a fresh fighter id): the first vacant slot, else a new one. A player has at most `summons.max_per_team` pets. Companions rise beside a standing player at the start of a tick. Pets swing at training enemies; players still never engage in a hub. A leaver's pets go with it, as do a player's when it changes class. A fallen or gone pet's slot is freed at the next tick's start, and the pet never stands up again.
  - **Room:** `MAX_ROSTER` 44 → 64 (the `u64` bit sets' ceiling, asserted); matches keep 44 (`MAX_MATCH_ROSTER`). `HUB_PLAYER_CAP` 40 → 20. A world is 20 players, 4 training enemies, 4 healing dummies and 36 pet places. In a full world a rising pet replaces the oldest pet of the player with the most, if that player has more than the raiser would; otherwise it does not rise (proposed). An arrival never fails for pets: it takes a gone pet's slot, else the fair-share rule's pet. This can only happen when fewer than 20 players hold more than 36 pets.
  - **Healing dummies:** four friendly posts (`Occupant::HealingDummy`, `hub::HEALING_POSTS`, a second row in the training yard, facing south). Each starts at 1 health, is pinned and never falls, and has no regeneration. Full, it stays full for `hub.healing_dummy_reset_ms` (1,000, data, proposed) and then drops back to 1, its auras cleared (proposed). The client shades the wooden dummy toward the palette's `leaf-4`; the HUD names them Healing Dummy 1–4, as friends.
  - **Wire and checks:** `WireOccupant::Summon` (3) and `HealingDummy` (4); `valid_hub_roster` checks both. The world server hides a blocked player's pets and scrubs pet orders at hidden slots. The client remaps pet owners, orders and engagement to local order and lists hub pets for the page. Rules 51, protocol 45.
  - **Docs:** ADR 0110 and ADR 0075 amended (dated sections, proposed parts marked), ADR 0057 (20 players), PROTOCOL (occupants, 64, protocol 45, frame sizes), BROWSER scenarios 35 (summon your pet in the hub) and 61 (green healing dummies).
- **Checks Observed:** `run-critics.sh --auto --base auto/shadeslip-grounds` exit 0 (1894 Rust, 896 Vitest, headless, smoke 1137 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, five findings, all addressed.
  - **High:** a healing dummy's reset timer was set when it filled and never cleared, but the roster check refuses a timer on a dummy that is not full. A health swap within the wait (Exchanged Hearts with a hurt Bloodbinder) left the server in a state clients refuse. The timer is now synced as the tick's last step: set while full, cleared as soon as it is not, so it starts over the next time it is full. Tested with Exchanged Hearts; the healing dummy tests now check the roster is valid every tick.
  - **Frame budget:** the worst-world test gave the 8 posts no auras and no wait, and the pets state a unit never holds. Posts now carry everything the roster check allows but a move (full shields, every DR window, lockouts, tempo, anchors, full health and the longest wait), and pets only what a unit may hold. Worst world 28,853 bytes, 30,741 with two-byte spell indices (2,027 under the limit); worst match with summons unchanged at 20,498 / 22,206.
  - **Stale docs:** `MAX_ROSTER`'s doc said 4 training enemies and 40 pet places (now 8 posts and 36); other 40/44 leftovers fixed (`MAX_HUB_PLAYERS`' doc, a client comment). Older dated BROWSER performance notes keep their 40.
  - **Test gap:** a world-server test now checks that a blocked owner's pets are hidden with them and that another pet's order and focus at the hidden player are scrubbed.
  - **Low, documented:** a replaced pet's slot is reused within the tick, and client prediction in local order may place a predicted pet in another slot than the server. Both are noted in ADR 0110 as a pop the next snapshot corrects.
- **Next Recommended Slice:** the user's browser check of scenarios 35 and 61 (pets in the hub, healing dummies); then Phase 3 step d (icons) when a source is chosen.

## 2026-12-16 — Class kits Phase 3, Sunwarden step d: icons
- **Branch / Commit:** `auto/sunwarden-icons`
- **Base / PR:** `auto/hub-summons` (#269), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Sunwarden (slice 2 of the faster recipe), its last step.
- **Changes:** 26 icons (22 abilities, the forge hammer, White Heat, Sun Tithe, the emblem): 13 painted with `agy` on 2026-12-14 before the quota ran out, 13 made by the user in the Gemini web app on 2026-12-15 from the same prompts and references, Gemini's auto-named files matched to abilities by content, Sun Tithe regenerated once from a tightened prompt; 52 WebPs, provenance with hashes, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Sunwarden's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base auto/hub-summons` exit 0 (1894 Rust, 896 Vitest, headless, WASM clippy; smoke and web build not selected for an asset change); `./scripts/build-web.sh` pass (315 resources; the Sunwarden WebPs are in `dist/assets`).
- **Fresh-Eyes Review:** the orchestrator checked the contact sheet: all 26 icons sit on their abilities; weaker spots (Chainsweep faint at 40 px, Searbrand near a symmetric star, White Heat reading as an ingot, Chainbite's jaws closing round, Shackle Wrap's rust-red chain, Rescue Chain's gold chain, Hobbling Chain and Chain Haul busy at 40 px) are listed for the user's review, not regenerated.
- **Next Recommended Slice:** the next class's icons: the Necromancer's (24), whose masters don't exist yet.

## 2026-12-16 — Hub fixes: healing dummies, free Shadeslip, latency, status words, the yard's rows
- **Branch / Commit:** `auto/hub-fixes`
- **Base / PR:** `auto/sunwarden-icons` (#270), stacked
- **Lane:** B (frame look, nameplates and the yard pending human review)
- **Task:** the user's reports on the test server after #269: "the healing dummies say disconnected... and my shadeslip still has a cooldown after using shade pact on them - shouldn't it skip the cd? Latency to the server now shows '...' instead of a number for some reason"; then "the cooldown starts when I shadeslip the shade pacted dummy, even though the cooldown should not start"; "Disconnected frame looks ugly and I don't want any text to wrap in the portrait, lets figure out a different way to put text that doesn't wrap ugly like that"; "place the enemy dummies in opposite positions to the healing dummies so they are lined up and clean, also don't number them, they all can have the same names"; "also make the enemy dummies face the healing dummies".
- **Changes:**
  - **Latency "…":** the page's status check (`parseStatus`) refused any seat of 6 or more, a match's bound. A hub player's seat is its slot, and since #269 the first eight slots are posts, so every hub status was refused and `rttMs` never reached the page (pings and pongs were measured all along). The bound is now 64. The user's FPS of 163 ruled out frame stalls.
  - **"Disconnected" healing dummies:** the server marks every slot no socket holds unattached. The client now counts only a player as disconnected (`receive_world`), and the page never marks a healing dummy so.
  - **Free Shadeslip:** a free cast (`free_at_aura`) now applies whether or not the spell is cooling down and never starts it (ADR 0114 amended, the user's decision; rules 52). `Arena::is_free_cast` is the public query. The action bar shows Shadeslip ready, with no sweep, while the free cast is there at the target. A network client keeps its own record of the free casts it spent (no ledger on the wire) and puts it on its rebuilt fighter. The probe became a hub test (ready and cooling, at a healing dummy), with a fixture test and a client test of the bar in a network hub session. Shade Pact's tooltip and the Nightblade guide say it.
  - **Status words:** the portrait socket shows only an icon with a number (control spell icon, lock and eye glyphs); the words go on one line across the health bar ("STUNNED 3.2", "NECROMANCY LOCKED 2.1", "UNSEEN", "DISCONNECTED"). Disconnected frames keep the art at full strength with empty troughs and a dimmed name; party members away look the same. A disconnected plate's name runs on one line.
  - **The yard:** training posts at x −12, −6, 6, 12 m, z −20 m, under the healing dummies, facing north at them (ADR 0075 amended; rules 52). Posts are named "Training Dummy" and "Healing Dummy", no numbers.
  - **Docs:** ADR 0114 and 0075 amended, ABILITIES, the Nightblade guide, BROWSER 35, 61 and 83 amended and 84, 85 added, UI-REVIEW entry.
- **Checks Observed:** `run-critics.sh --auto --base auto/sunwarden-icons` exit 0 (1901 Rust, 898 Vitest, headless, smoke 1135 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, no blocking bugs; all addressed. The health meter's text now carries the status for screen readers ("Disconnected" alone for an unplugged unit); the client records a spent free cast only with the snapshot of the tick before; tests for a ready free cast recorded spent, a fresh pact freeing it again and a Welcome or new socket forgetting the record; ADR 0114's full-ledger wording; the socket's seconds on a black stone tablet below the icon, and health bar text above the fill's edge and spark with a dark outline.
- **Next Recommended Slice:** the user's browser check of scenarios 61, 83, 84 and 85 on the test server (redeploy client and world server together: rules 52); then the Necromancer's icons.

## 2026-12-16 — Class kits Phase 3, Necromancer step d: icons
- **Branch / Commit:** `auto/necromancer-icons`
- **Base / PR:** `auto/hub-fixes` (#271), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Necromancer (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Pallid Bolt, the passives Ledger of Souls and The Hollow Host, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each) through the Meshy API from prompts in the brief's template with the same three style references, at the user's request; the four test icons through the local Meshy MCP server's tool (after earlier rounds through the hosted server came back as cut-outs and were dropped) and the other 20 by a batch script; Dread Visitation (first a hooded figure) and Rend the Ward (first a cracked egg) remade once from tightened prompts; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list and a dated line for Meshy as another icon source, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Necromancer's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base origin/auto/hub-fixes` exit 0 (1901 Rust, 898 Vitest, WASM clippy; smoke not selected, no sim change); `./scripts/build-web.sh` pass (315 resources); `scripts/prepare_icons.py --check` finds all 24 Necromancer masters (it exits 1 in this worktree only for the other classes' masters, which live in the main checkout).
- **Fresh-Eyes Review:** one pass, nothing blocking; all addressed. Hashes, task ids (checked against Meshy's task list) and file counts confirmed, no secret in the diff; the four tests' several rounds and kept task ids recorded and "first takes" corrected to 18; the user's approval of the spend recorded; two look-alike pairs (Soulwither and Ossuary Mantle; Clutching Dead and Unleash the Starved) and two subject notes (Pallid Bolt's back end like a hilt; Dread Visitation like an empty hanging robe) added to UI-REVIEW.
- **Next Recommended Slice:** the next class's icons, the PlagueDoctor's first.

## 2026-12-17 — Class kits Phase 3, Tidesinger step d: icons
- **Branch / Commit:** `auto/tidesinger-icons`
- **Base / PR:** `main` (this entry sits before the PlagueDoctor's only so the four class icon PRs touch different lines)
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Tidesinger, its last step.
- **Changes:** 24 icons (22 abilities with Saltlash, the passive Call and Response, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 100 in all for 25 images) through the Meshy MCP server from prompts in the brief's template with the same three style references, at the user's request; Hollow of the Wave (first a round end-on spiral that read as a circle) remade once from a tightened prompt as a long low wave curling over to the right; none refused; 48 WebPs, provenance with hashes and task ids, a pending UI review entry, the kit file's Status, ADR 0120's class line and the Tidesinger's class box checked.
- **Checks Observed:** `prepare_icons.py --check` on the 24 Tidesinger ids: all present (the full `--check` exits 1 in this worktree only for the other classes' masters, which live in the main checkout); `test_prepare_icons.py` 10 tests OK (2 image tests skipped without Pillow, all 10 OK under uv with Pillow 12.3.0 and NumPy 2.2.6); all Python unit tests 70 OK (2 skipped); `npm test` 88 node tests and 898 Vitest tests passed. Rust tests and `build-web.sh` not run (no data, code or web change).
- **Next Recommended Slice:** the user's review of the Bloodbinder's and Tidesinger's icons.

## 2026-12-16 — Class kits Phase 3, PlagueDoctor step d: icons
- **Branch / Commit:** `auto/plaguedoctor-icons`
- **Base / PR:** `auto/necromancer-icons` (#272), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the PlagueDoctor (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Bile Needle, the passives Catching Fever and Virulent Load, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each) through the Meshy API from prompts in the brief's template with the same three style references, at the user's request, by the Necromancer's batch script; Lye Wash (first a cream and tan pane that read like cheese) remade once from a tightened prompt as a kite shield of bright gold light; the emblem's faint signature-like scribble painted out by a blur of one small box; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the PlagueDoctor's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base origin/auto/necromancer-icons` exit 0 (1901 Rust, 898 Vitest, WASM clippy; smoke not selected, no sim change); `./scripts/build-web.sh` pass (315 resources); `prepare_icons.py --check` on the 24 PlagueDoctor ids: all present.
- **Fresh-Eyes Review:** one pass, nothing blocking; all addressed. Hashes (masters and both rejected files), task ids, quoted prompts and the retouch box confirmed, the WebPs rebuilt byte-identical, no secret; Virulent Load's drain grate (a ring), Quicksilver Tonic and Quarantine Shroud's cut grip added to the review lists; ADR 0120's stale "has none yet" for the PlagueDoctor's emblem fixed; the BACKLOG names all four classes still waiting.
- **Next Recommended Slice:** the remaining four classes' icons (Riftcaller, Wildkeeper, Bloodbinder, Tidesinger), waiting on an image source (the free Gemini quota from 2026-12-19, or more Meshy credits once the user has judged a Meshy armor trial).

## 2026-12-17 — Class kits Phase 3, Riftcaller step d: icons
- **Branch / Commit:** `auto/riftcaller-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Riftcaller (slice 2 of the faster recipe), its last step.
- **Changes:** 25 icons (22 abilities with Rift Bolt, the passives Restless Space and Brimming, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 100 in all) through the Meshy MCP server from the prompts in the brief's template with the same three style references, at the user's request; all first takes, none remade; 50 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Riftcaller's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `python3 -m unittest discover -s tests/unit -p 'test_*.py'` OK (70 tests, 2 skipped without Pillow); `test_prepare_icons.py` under uv with Pillow and NumPy OK (10 tests); `npm test` pass (node unit tests and 898 Vitest); `prepare_icons.py --check` on the 25 Riftcaller ids: all present. No Rust, WASM or web build run (no code changed).
- **Next Recommended Slice:** the Wildkeeper's icons.
## 2026-12-17 — Class kits Phase 3, Bloodbinder step d: icons
- **Branch / Commit:** `auto/bloodbinder-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Bloodbinder, its last step.
- **Changes:** 26 icons (23 abilities with Vein Hook, the passives Lifeprice and Bled Thin, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 104 in all) through the Meshy MCP server from prompts in the brief's template with the same three style references, at the user's request; all first takes, none refused; 52 WebPs, provenance with hashes and task ids, a pending UI review entry, the kit file's Status, ADR 0120's class line and the Bloodbinder's class box checked.
- **Checks Observed:** `prepare_icons.py --check` on the 26 Bloodbinder ids: all present (the full `--check` exits 1 in this worktree only for the other classes' masters, which live in the main checkout); `test_prepare_icons.py` 10 tests OK (2 image tests skipped without Pillow, all 10 OK under uv with Pillow 12.3.0 and NumPy 2.2.6); all Python unit tests 70 OK (2 skipped); `npm test` 88 node tests and 898 Vitest tests passed. Rust tests and `build-web.sh` not run (no data, code or web change).
- **Next Recommended Slice:** the Tidesinger's icons.
## 2026-12-17 — Class kits Phase 3, Wildkeeper step d: icons
- **Branch / Commit:** `auto/wildkeeper-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md) Phase 3 step d for the Wildkeeper (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Briarcut, the passives The Rootbound Hound and Through the Hound, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 104 for 26 images) through the Meshy MCP server from the prompts in the brief's template with the same three style references, at the user's request; Trade Ground (first a spiral near a yin-yang) and Stand Over (first with tan legs under a gold light) remade once from tightened prompts; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Wildkeeper's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `python3 -m unittest discover -s tests/unit -p 'test_*.py'` OK (70 tests, 2 skipped without Pillow); `test_prepare_icons.py` under uv with Pillow and NumPy OK (10 tests); `npm test` pass (node unit tests and 898 Vitest); `prepare_icons.py --check` on the 24 Wildkeeper ids: all present. No Rust, WASM or web build run (no code changed).
- **Next Recommended Slice:** the Bloodbinder's and Tidesinger's icons (in progress elsewhere).

## 2026-12-18 — Weapons auto attack in the hub, at the enemy you chose
- **Branch / Commit:** `auto/hub-auto-attacks`
- **Base / PR:** `main` (base of `auto/teleports-stay-grounded`)
- **Lane:** A (rules and wire tests) + B (the hub attack slot, pending human review)
- **Task:** The user's playtest note "Autoattacks don't work in the hub?" ([BACKLOG.md](BACKLOG.md)).
- **Changes:** It was true for every class with a weapon (Gladiator, Nightblade, Sunwarden) and by ADR 0099's own rule: the attack input was refused (`NoSwings`), a cast engaged nobody, the swing step skipped players. A player's weapon now swings there at the training enemy the player chose, by the attack input or a cast, and still never picks one by itself. `RULES_VERSION` 54; ADR 0099 and 0125 amended.
- **Checks Observed:** the 4 new tests of `tests/hub_world.rs` and the wire test of `arena-world` failed before the fix (`Err(NoSwings)`, "refused: NoSwings") and pass with it; `run-critics.sh --auto --base main` exit 0 (2056 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy; web build not selected); WebGPU WASM clippy clean.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. Important: the snapshot decoder calls `valid_hub_roster`, so an older client would refuse a hub player's engagement as malformed; `PROTOCOL_VERSION` 47 (this branch had said no wire change). Stale lines that nobody swings in a hub corrected (ADR 0110, ADR 0125, ABILITIES, CLASS-MECHANICS, PROTOCOL, the `NoSwings` comment). Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2056 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Next Recommended Slice:** `auto/teleports-stay-grounded`.

## 2026-12-18 — Every teleport and swap lands on the ground
- **Branch / Commit:** `auto/teleports-stay-grounded`
- **Base / PR:** `auto/hub-auto-attacks`, stacked (base of `auto/refresh-keeps-cooldowns`)
- **Lane:** A (rules, prediction and session tests) + B (the landings, pending human review)
- **Task:** The user's playtest note "Teleports drop you mid air, you should stay on the ground, like we fixed for shadeslip" ([BACKLOG.md](BACKLOG.md)).
- **Changes:** One place in the rules (`put_down`) puts whoever a teleport or swap moves on the floor: Stepthrough, Threadwalk, Sink to the Roots' rise, Misplace's target, both units of Crossing Seam and Trade Ground. The `grounded` option is removed. The client draws the player's own teleport where it landed at once (one under 2 m eased down out of the jump). `RULES_VERSION` 55; ADR 0106 changed.
- **Checks Observed:** the 2 new rule tests failed before the fix ("misplace: unit 1 hangs in the air", height 1060) and the 2 new session tests with the client fix turned off; all pass with it. `run-critics.sh --smoke --wasm` exit 0 (2059 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy); WebGPU WASM clippy clean; the web build's commands (`tsc --noEmit`, `vite build`) pass with the output in a temporary folder, not `--auto`, because the user's running game serves this worktree's `dist`.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. A doc line of the removed `grounded` option still dangled in the generated spell types: removed. A jump pressed on the teleport's own tick had only Shadeslip's test: now one for the caster, a moved target and both units of a swap, which fails if the landing drops the jump. Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2060 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Learnings:** A test that walks every ability's effects in the data and fails for one it does not name keeps a rule like this true for later kits.
- **Next Recommended Slice:** `auto/refresh-keeps-cooldowns`.

## 2026-12-18 — A refresh mid match keeps and shows every cooldown
- **Branch / Commit:** `auto/refresh-keeps-cooldowns`
- **Base / PR:** `auto/teleports-stay-grounded`, stacked
- **Lane:** A (session, socket and action bar tests) + B (the bar after a reload, pending human review)
- **Task:** The user's playtest note "Cooldowns are reset on refresh, need to make sure this cannot be abused mid match to reset cds, hub is fine" ([BACKLOG.md](BACKLOG.md)).
- **Changes:** The match server already kept a seat's whole fighter, so nothing could be gained; tests now pin it. One display was wrong: a refreshed page forgot its spent free casts and showed a spent Shadeslip ready under a running Shade Pact. `ServerMessage::FreeCastsSpent` (variant 11, `PROTOCOL_VERSION` 48) tells a joining player its own, right after `Welcome`. ADR 0114 changed, ADR 0044 noted. The hub still starts a refreshed page afresh.
- **Checks Observed:** the bar test failed with the client ignoring the message ("shown free, held by the server"), the two server tests with the server not sending it, and the tick-for-tick test with an attach that cleared cooldowns (a guard: the server had no such bug); all pass now. `run-critics.sh --smoke --wasm` exit 0 (2065 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 937 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy); WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` pass with the output in a temporary folder, for the reason in the entry above.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. The second free Shadeslip on Shade Pact's last tick, first left in the backlog, is a mid-match way past a cooldown: fixed in a commit of its own (`free_cast` ignores an aura with no time left, `RULES_VERSION` 56; its test failed before at "0 left"). The refresh test now starts with a spent charge and a free cast in the ledger, and runs during preparation and for a fallen fighter too; an attach made to give back only the charge, only the ledger or every cooldown fails it. ADR 0044 named talents, which no message carries. The message's version became 48. Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2069 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 937 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Learnings:** State the client works out from events dies with the page; whatever the HUD shows from it must be told again on joining.
- **Next Recommended Slice:** the user's other playtest notes ([BACKLOG.md](BACKLOG.md)).

## 2026-12-18 — The Nightblade fights with a dagger in each hand
- **Branch / Commit:** `auto/nightblade-animations`
- **Base / PR:** `auto/refresh-keeps-cooldowns` (#284), stacked (base of `auto/nightblade-effects`)
- **Lane:** B (the animations, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: complete the Nightblade's kit; its animations come first (the user's order), with the dagger faults the user named: sheathed blades touching the legs at rest, and blades through the leg in a jump.
- **Changes:** A class may have a `stance` (ADR 0138): the Nightblade's own idle, gaits and jump, and nine strikes for a dagger in each hand, 17 clips a body, made by `scripts/blender/dagger_clips.py`. Strikes land by 67 ms, play waist up over moving legs, and weapon swings alternate hands. A Call gesture was added beyond the agreed list, since the shared cast drove a blade through the hip.
- **Checks Observed:** `dagger_clips.py` on both bodies: every blade clear of the body, strikes over every gait and the jump included. Films of seven abilities in the native lab, male body only; the female only in Blender strips. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one pass, no Critical; two Important fixed with tests (sheathing on the run restarted the gait; a standing strike was hidden by a fading running one), the minors fixed except that the same layered strike asked twice at once snaps. The wider blade check asked for found a real cut (the double strike on the strafe), fixed.
- **Learnings:** A gate wrapper must print the gate's own exit code: one that ended in a `grep` hid a failing Clippy. A test that expects "in 3 days" from exactly 3 days ahead fails when WSL's clock steps back: leave half an hour.
- **Next Recommended Slice:** `auto/nightblade-effects`.

## 2026-12-18 — The Nightblade's spell effects, dark and cinematic
- **Branch / Commit:** `auto/nightblade-effects`
- **Base / PR:** `auto/nightblade-animations` (#285), stacked (base of `auto/nightblade-ghost-bodies`)
- **Lane:** B (24 looks, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: complete the Nightblade's kit with new effects, without asking; better whatever falls short of earlier decisions.
- **Changes:** All 22 abilities, the weapon swings and the shade's rising are second-generation looks in two matters, cold steel and torn black ink (the class doc's new "How it looks"). Three new sprite layers (`ink`, `ribbon-ink`, `blade-cut`); five that no look named were taken out, so the sheet is smaller than before (3.08 MB, was 3.45). The drawing code can mirror the left hand's swing, roll an upright sprite (`tilt`) and take an instant cast with only a `flash`. No rule changed.
- **Checks Observed:** `cargo test -p arena-client --lib`: 561 passed, 0 failed, 3 ignored. Every look filmed in the native lab, several in the sun as well; the weapon swings not. No browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** a fresh reviewer of the films passed 8 of 22 looks and named one or two faults in 14; all 14 were changed and filmed again by the agent (the stun's crown, states that trailed behind a running body, clean white hoops, Gloomscar drawn like Hollow Rend, flat cuts at the floor). No second outside verdict. A code reviewer found no Critical and three Important, all fixed: a stun's mark was not drawn on a target already bearing three others (older than this slice; controls are drawn first now, with a test seen failing without it), Nightburst's dark fell short of its 5 m, and Pall of Night's mist was far larger than its zone. Minors fixed: a timed cast must show something, the unused `crescent` projectile shape is gone.
- **Learnings:** An old-form test that failed caught a real omission (Hiltfall had lost its chop). "Unused" needs every field that can name a layer (`bend` too), not only `sprite`. A lasting state needs `space = "local"`, or a running body leaves it behind. With `fit`, every size is multiplied by the area's radius.
- **Next Recommended Slice:** `auto/nightblade-ghost-bodies`.

## 2026-12-18 — The Veil and Umbral Double's shade are drawn as shadows of the body
- **Branch / Commit:** `auto/nightblade-ghost-bodies`
- **Base / PR:** `auto/nightblade-effects`, stacked
- **Lane:** B (two looks, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: the Nightblade's two placeholders, the glass capsule round a stealthed unit and the small teal body of Umbral Double's shade.
- **Changes:** `shade.rs` and `shade.wesl` draw any body, its hair, gear and weapons as a dark, see-through shadow: each mesh gets a twin in a shadow material while the mesh itself is hidden, so nothing of the body is changed and it comes back as it then is. The Veil uses it (ADR 0112 amended), and the shade, which is now lent its owner's look and stance at full size (ADR 0111 amended). The VFX lab follows a raised mirror with one more blow, so its repeated strike is seen. No rule changed.
- **Checks Observed:** `cargo test -p arena-client`: 570 passed, 0 failed, 3 ignored. Native lab films of both looks, close and at the game's camera. Every shadow pipeline was seen made behind the loading screen, none in the fight. No browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one reviewer, code only: no Critical. Fixed: pinholes in a solid shadow, a shadow keeping the old mesh when model detail changes, a body drawn plainly for a frame when its unit went into shadow while its mesh waited on the loading screen, and the last owner's body showing when a shade's place passes to another's. Left for the human review: how a moving shadow looks with TAA, which the native lab could not draw.
- **Learnings:** Films showed no daggers until the prepared assets were made again (`ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh`): a worktree's `web/public/assets` is ignored by Git and goes stale. The first shade of a round flashed the placeholder body while its kit spawned; only the film's single frames showed it.
- **Next Recommended Slice:** `auto/nightblade-sounds`.

## 2026-12-18 — Sounds for the whole Nightblade
- **Branch / Commit:** `auto/nightblade-sounds`
- **Base / PR:** `auto/nightblade-ghost-bodies`, stacked
- **Lane:** B (sounds, pending human review by ear)
- **Task:** [Overnight goal, 2026-12-18]: the second half of the Nightblade pilot, by the `spell-sounds` skill.
- **Changes:** 28 sounds for 22 abilities in `sounds.toml`, their recipes, the plan `scripts/audio/plans/nightblade.toml` and provenance in `assets/README.md`. The sound files stay out of Git (ADR 0135). The tool now names a take that is only bass (`thin`), records who picked (`choose --by`), and refuses a prompt over 450 characters before spending. In the client one press is heard once: what a shade repeats, and an aura another spell of the same cast lays, no longer sound beside it.
- **Checks Observed:** `cargo test -p arena-client --lib`: 572 passed, 0 failed, 3 ignored; the tool's 10 tests pass. Every chosen take is without a measured fault and above the score floor; in the mix under the films the attack of each blow falls within about 80 ms of the strike. 1,466 of the 3,000 ElevenLabs credits allowed were spent. Nobody has listened, and no browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one reviewer, code only: one Critical (the new `thin` fault broke the tool's own test) and three Important (Hollow Rend and Twinfang Cut sounding Gloomscar as well, the shade doubling its owner's sounds, Hiltfall louder than the finishers), all fixed, both doublings with a test seen failing without the fix. Minors fixed: a take lost on the way counts against the budget, a pick of the user's survives a later `choose`, an agent may pick only among the well measured.
- **Learnings:** The score loves a low hum: the first round's picks were nearly all sub-bass that small speakers drop. A correction does not outweigh a prompt that itself says "deep". The loudness meter also overrates a pure hum, so quick ones needed a few dB more.
- **Next Recommended Slice:** the user's verdicts on the Nightblade, by eye and ear; then sounds for weapon swings.

## 2026-12-18 — An auto attack on the selected enemy only, and heard
- **Branch / Commit:** `auto/swings-follow-target`
- **Base / PR:** `auto/nightblade-sounds`, stacked
- **Lane:** A + B (rules; sounds pending human review by ear)
- **Task:** the user's two notes of the evening: attack only the current target and stop on deselecting; a sound for the weapon connecting.
- **Changes:** ADR 0099 and 0135 amended: an on/off auto attack that follows `InputFrame.target` (rules 57, protocol 49), no weapon of a player's picks an enemy, `[swings.<class>.hit]` in `sounds.toml`, `[swing.hit]` in a sound plan, two variations for the Nightblade's daggers (30 credits).
- **Checks Observed:** see the commit's gates; no browser was run and nobody has listened.
- **Fresh-Eyes Review:** one reviewer, reading only: one Important (the auto attack outlived its enemy, so the next unit selected was swung at unasked), five Minor, all fixed, the rules' ones with tests.
- **Learnings:** A rule "the weapon never picks" must exempt summons: a guard's AI sends it at nobody and relied on the pick; only a headless scenario caught it. The page's own `PROTOCOL_VERSION` must follow the server's.
- **Next Recommended Slice:** the ready and idle stances (`auto/ready-stance`), then weapon sounds for the Gladiator and the Sunwarden.

## 2026-12-18 — The simpler animations back, and a dagger hit that sounds real
- **Branch / Commit:** `auto/simple-animations`
- **Base / PR:** `auto/swings-follow-target`, stacked
- **Lane:** B (at the user's word; the result pending in the game)
- **Task:** the user, after playing: the auto attack logic is good, the animations are "basically all bad", the dagger sound "not real enough"; then "go back to the simpler animations for now" and "B is the best sound".
- **Changes:** The Nightblade's own clips, their scripts and the code that played them are gone, with the left hand's mirrored swings (one shared strike, one hand). An engaged enemy still draws the weapons. The dagger hit is the stab the user picked, three takes in turn; a plan's weapon hit is asked for as a recording, not as magic.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** none: a removal, with the kept part covered by tests.
- **Learnings:** Clearance, planted feet and film strips all passed on movement no one would call human. Motion is judged moving, by a person, one clip at a time, before a library is built on it.
- **Next Recommended Slice:** the user's look at this in the game; then sounds for the Gladiator's and the Sunwarden's weapons, the same way.

## 2026-12-18 — A captured dagger slash for the Nightblade's auto attack
- **Branch / Commit:** `auto/nightblade-real-slash`
- **Base / PR:** `auto/simple-animations`, stacked
- **Lane:** B (the move approved by the user as a film: "looks good")
- **Task:** put the one slash the user picked from Meshy's library into the game as the right-hand auto attack.
- **Changes:** ADR 0139: `motion_clips.py` fits the move to both bodies; `swing_clip.rs` winds it up before the blow the rules will deal, and plays it on the upper body over a gait or a jump. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** none yet; the user judges the movement in the game.
- **Learnings:** A long strike fits an instant hit when the hits are evenly spaced: wind up for the next one. A clip without curves for the legs is a layer without any mask.
- **Next Recommended Slice:** the user's look at it in the game, then the next move of their choice.

## 2026-12-19 — The slash on a body that stands like a person, and hands that hold the daggers
- **Branch / Commit:** `auto/nightblade-real-slash`
- **Base / PR:** `auto/simple-animations`, stacked
- **Lane:** B (worked out with the user in a live Blender; accepted by them in the game)
- **Task:** the user, after playing: the body is hunched and its arms bent at weird angles; then the armpits, the shirt's edge, the grip, and a shoulder and a wrist after the cut.
- **Changes:** ADR 0140: a stance over the captured move and a straight way back to the guard; both kits mended round the shoulders, her hem; a solved grip for the daggers, put on over every clip by the client, with the hand turned so the blades clear the legs. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, frame by frame.
- **Learnings:** Films at game size hid what a turning view showed in seconds. A joint limit is a better repair than a new pose: one set of limits serves the next moves too. After a new grip, measure every clip again, not only the one on the bench.
- **Next Recommended Slice:** the next move of the user's choice; a hold for the Gladiator's greatsword the same way.

## 2026-12-19 — The female Nightblade's stances, draw and sheathe, and a face that moves
- **Branch / Commit:** `auto/nightblade-idles`
- **Base / PR:** `main`
- **Lane:** B (worked out with the user in a live Blender; accepted there, pending in the game)
- **Task:** the user: idle animations that are not stiff, from the one in the game; the unsheathing and sheathing they loved, back; eyes, brows and eyelids repaired.
- **Changes:** ADR 0141: a third clip library, for the female only; `stances.rs` picks the stance and the move between two; weapon sockets and a face that clips move; `face.py` on her kit. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; filmed in the VFX lab; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, frame by frame, in Blender.
- **Learnings:** Export what was accepted, not the recipe: the library is made from the accepted poses and measured against them. A node that one clip moves needs a curve at rest in all the others, or a blend leaves it where it was.
- **Next Recommended Slice:** the user's look at it in the game; then the male's, at their word.

## 2026-12-20 — A slash with weight for the female Nightblade
- **Branch / Commit:** `auto/power-slash` (on `auto/sound-redo`)
- **Base / PR:** `main`; no PR until the user has judged it in the game
- **Lane:** B (movement worked out with the user in a live Blender)
- **Task:** the user: the slash needs more power, fast and strong, with presence; the hip must not stand out; in the game.
- **Changes:** ADR 0142: another captured move for her, evened weights at the hips, a wake along the blade's real path, a stop on contact, a kick for the one who struck; the lab's `--fight`. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; filmed natively from the game's camera; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, in Blender.
- **Learnings:** A wake taken from the drawn weapon needs no tuning per body or gait. A blow can land before its blade arrives; a freeze must wait for it. A flat ribbon whose sides differ in length needs lanes across it, or its picture shears into blocks.
- **Next Recommended Slice:** the user's verdict in the game, then level hips in the stances on the run.

## 2026-12-20 — The left hand, and helper joints in the shoulders
- **Branch / Commit:** `auto/power-slash`
- **Base / PR:** `main`; no PR until the user has judged it in the game
- **Lane:** B (movement worked out with the user in a live Blender)
- **Task:** the user: a left-hand attack from a different angle; then "is our skeleton/rig/weights messed up?" and yes to repairing it on the real female.
- **Changes:** ADR 0143: a helper joint in each shoulder that the game turns, weights handed to it; a left cut from the side, hands in turn while blow follows blow; upper-body moves share the arms without letting the run through. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; filmed natively from the game's camera; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, in Blender.
- **Learnings:** Skin between two joints alone collapses when they turn far apart, however good its weights: measure the determinant of the blended matrix. Added joints at the end of a skin break no clip. Clips that part ways late (0.6 s) give a combo and a way home from one set of cuts.
- **Next Recommended Slice:** the user's verdict in the game; then level hips on the run.
