# Iteration log: December 2026, class kits and balance

## 2026-12-12 — Class kits slice 0.1: mechanics matrix
- **Branch / Commit:** `auto/class-mechanics-matrix`
- **Base / PR:** `main` (first slice of the class kits stack)
- **Lane:** A (docs and planning only)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.1 (ADR 0091).
- **Changes:** `planning/CLASS-MECHANICS.md`: 65 mechanics rows with the classes, abilities, status in code and building slice; all 180 "New mechanics" bullets across the nine kits mapped (0 unmatched). The plan gains slice 1.15 (aura rules and fear variants), a note that each Phase 1 slice builds its matrix rows, and the default "no preparation phase" (question for the user in `BACKLOG.md`).
- **Checks Observed:** `./scripts/check.sh` and `cargo run -p arena-headless --locked` through `run-critics.sh --auto --base main`: pass (737 Rust tests, 60 Python, 91 Vitest files / 653 tests; headless winner 0). Smoke, web build and WASM not applicable (no code change).
- **Fresh-Eyes Review:** Important (fixed): the matrix pointed M65 at a slice 1.16 the plan does not add (now "deferred, user decision"); a stale "copy these into the plan" note. Minor (fixed): missing M09 mappings, two class counts, Bloodbinder's school, "usable while moving" split across 1.8 and 1.13, a scope note repeating the plan.
- **Learnings:** the kits lean hardest on area shapes and caps, ground zones, DR, schools, resources, Break Free and root removal (all nine classes each); Gladiator's pilot needs 0.4, 1.1–1.9 and 1.13 but not 1.10–1.12, 1.14 or 1.15.
- **Next Recommended Slice:** 0.2, combat data files and loader (`auto/class-data-loader`).

## 2026-12-12 — Class kits slice 0.2: combat data files and loader
- **Branch / Commit:** `auto/class-data-loader`
- **Base / PR:** `auto/class-mechanics-matrix` (#177), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.2 (ADR 0091, ADR 0092 proposed).
- **Changes:** `assets/data/combat.toml` (global rules, DR steps and proposed 20 s window, area caps, modifier limits, haste step) and `assets/data/classes/{plaguedoctor,test}.toml` (health, resources, colour, guide placeholder, every spell's numbers); `arena_sim::data` parses them (serde, unknown fields rejected), validates them and hashes them (FNV-1a data version, logged per match by arena-world and printed by arena-headless); `spells.rs` and the old constants read from data with identical values.
- **Checks Observed:** `run-critics.sh --auto` pass (755 Rust, 60 Python, 91 Vitest files / 653 tests; headless winner 0; server smoke; WASM clippy); `./scripts/build-web.sh` pass (315 static resources). `npm run build` not applicable (`web/` unchanged).
- **Fresh-Eyes Review:** Important (fixed): more than 4 effects validated then panicked in the aura table (now rejected); tests compared the shipped files to the old numbers, so a retune would break them (now a frozen fixture in `crates/arena-sim/tests/fixtures/combat-data-0.2/`). Minor (fixed): negative tests for every validated rule, runtime clamps and haste step moved into data, Mana-only costs until 0.5, saturating sums, `.gitattributes` LF for data, startup validation in arena-world.
- **Learnings:** tests about rules load a frozen fixture, never `assets/data`, so tuning never breaks them; sim state hashes (3v3 seed 7 `f9cd9e0039bf1b94`) are a quick no-behaviour-change proof against `main`.
- **Next Recommended Slice:** 0.3, one spell list (`auto/class-spell-list`).

## 2026-12-12 — Class kits slice 0.3: one spell list
- **Branch / Commit:** `auto/class-spell-list`
- **Base / PR:** `auto/class-data-loader` (#178), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.3 (ADR 0093 proposed).
- **Changes:** `SpellId` is a `u16` index into the data (class order, then ability order; today's 18 keep their numbers); the 7 hand copies are gone and the page reads `web/src/generated/spells.js` (written by a Rust test, stale check in `check.sh`), tooltip numbers filled from data; cooldowns travel as a varint list of (gap, ticks) for spells cooling down, so the 32-spell limit is gone (`MAX_SPELLS` 1024); `Welcome.data` carries the combat data version and clients and bots refuse a mismatch; protocol 15→16, rules 9→10.
- **Checks Observed:** `run-critics.sh --auto` pass (768 Rust, 60 Python, 72 node, 92 Vitest files / 660 tests; headless winner 0; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): allocation-free cooldown encoding, `checked_sub` on unsorted entries, `ARENA_WRITE_GENERATED` must be `1` and is refused under CI, test payloads built with postcard (valid past 127 spells), cached attack id, bots count a data mismatch, a test for the full-snapshot fallback.
- **Learnings:** `Combatant` is no longer `Copy` (cooldowns are a `Vec`); a 3v3 `--simulate` hash comparison against the parent commit proves index assignment kept behaviour.
- **Next Recommended Slice:** 0.4, health and resources at scale (`auto/class-health-scale`).

## 2026-12-12 — Class kits slice 0.4: health and resources at scale
- **Branch / Commit:** `auto/class-health-scale`
- **Base / PR:** `auto/class-spell-list` (#179), stacked
- **Lane:** A, with a Lane B part (HUD number formatting, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.4 (ADR 0094 proposed).
- **Changes:** health, amounts and costs are `u32` in sim, wire (varints), client and page (amounts capped at 4,000,000 by the loader, maths in `u64`); each fighter carries up to 4 resources from its class file, each with its own regen and decay (Plague Doctor gains Toxicity); health 30,000 with amounts ×300 (proposed); `web/src/domain/numbers.ts` formats exact values with separators and floating text short from 10k; protocol 16→17, rules 10→11.
- **Checks Observed:** `run-critics.sh --auto` pass (775 Rust, 60 Python, 72 node, 93 Vitest files / 668 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings (the smoke's lack of hits is spawn distance, ~94 m, versus a 4 s run, not a regression). Minor (fixed): scaling marked proposed, ADR wording, delta tests for resource slot 1 and health over 65,535, combat text bounded, a Blight test no longer pinned to tuning, no `Vec` in `Resources::start()`, plan text.
- **Learnings:** a delta checks values against the fighter's pool, so tests of big pools go through the rules' `from_sources` data, not the shipped files.
- **Next Recommended Slice:** 0.5, classes and per-player kits (`auto/class-kits-per-player`).

## 2026-12-12 — Class kits slice 0.5: classes and per-player kits
- **Branch / Commit:** `auto/class-kits-per-player`
- **Base / PR:** `auto/class-health-scale` (#180), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.5 (ADR 0095 proposed).
- **Changes:** class files for all nine roster classes plus `test` (eight `playable = false` with no abilities until Phase 3; health, resources, colours and melee swings from the kit files); `includes` shares abilities by reference (`test` includes `plaguedoctor`); each fighter has a class and casts only from its kit (`NotInKit`, checked on cast, hold, restore and in prediction); the door signs every seat's class into tickets (unknown or unplayable refused), defaulting to `test`; the page validates and sizes each unit by its own class; protocol 17→18, rules 11→12.
- **Checks Observed:** `run-critics.sh --auto` pass (790 Rust, 60 Python, 72 node, 93 Vitest files / 670 tests; headless winner 0; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): the page checked every unit against the player's class (would throw once classes differ), proposed markings, signed-ticket and restore tests for classes outside the kit, deploy note (door and world ship together).
- **Learnings:** default matches reproduce the parent build's telemetry field for field across 20-match batches at team sizes 1 to 3, a stronger no-behaviour-change proof than state hashes once the hash gains new fields.
- **Next Recommended Slice:** 0.6, spell-aware combat events (`auto/class-spell-events`).

## 2026-12-12 — Class kits slice 0.6: spell-aware combat events
- **Branch / Commit:** `auto/class-spell-events`
- **Base / PR:** `auto/class-kits-per-player` (#181), stacked
- **Lane:** A, with a Lane B part (lightning only for its spell, feedback line text; pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.6 (ADR 0096 proposed).
- **Changes:** `Hit` and `Healed` carry a `Source` (spell, periodic, auto attack, environment); new events for aura applied/refreshed/removed, crowd control applied/broken, interrupts naming the interrupter, and deaths naming killer and spell (the scoreboard credits killing blows from `Died`); absorbed, dispelled, displaced and summoned are reserved on the wire; the client's damage-value guess is gone and the lightning fires only for spells with `vfx = "lightning"`; `fit_events` keeps snapshots within 256 events; protocol 18→19.
- **Checks Observed:** `run-critics.sh --auto` pass (808 Rust, 60 Python, 72 node, 93 Vitest files / 671 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): event cap on match ticks, stricter decode for interrupts, broken auras and spell sources, practice feedback note, ADR notes on `vfx` changing the data version and on health costs keeping killing blows.
- **Learnings:** the HUD reads auras from snapshots, so clearing auras without removal events (death, hub leave) leaves no stale icons; events are for logs and effects, not state.
- **Next Recommended Slice:** 0.7, class choice in the game (`auto/class-choice-ui`, Lane B).

## 2026-12-12 — Class kits slice 0.7: class choice in the game
- **Branch / Commit:** `auto/class-choice-ui`
- **Base / PR:** `auto/class-spell-events` (#182), stacked
- **Lane:** B (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 0.7 (ADR 0097 proposed).
- **Changes:** class picker (Melee / Caster / Healer, then Test kit; names in class colour, chosen entry with a full tinted border; classes in development shown but not choosable; ARIA radio keys) in the Play window's Class tab, the Queue and Host tabs, the custom lobby and both challenge cards; choice saved in local storage (`arena.class.v1`) and sent with `set_class` and on queue, lobby and challenge messages; the door refuses unknown or unplayable classes (`unknown_class`, `class_unavailable`) and signs the holder's class into tickets; bots pick a playable class from their seed; the spellbook and bars show only the player's kit; class files gain `summary`.
- **Checks Observed:** `run-critics.sh --auto` pass (813 Rust, 60 Python, 73 node, 95 Vitest files / 691 tests; headless winner 0; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): offline-queued requests resent an old class, focus return after a mouse pick and on the challenge list, ARIA radio arrow keys, a challenger's later class change pinned by a test, Test kit summary, self-contained CSS, `aria-controls`.
- **Learnings:** the door keeps one class per connection (`holder.class`), set only by the checked `set_class`, and reads it at ticket time, so every flow (requeue, lobby start, rematch, challenge) picks up the latest valid choice without its own check.
- **Next Recommended Slice:** 1.1, wire the written-but-unused code: diminishing returns and conditions (`auto/mech-dr-conditions`).

## 2026-12-12 — Class kits slice 1.1: diminishing returns, conditions, passives
- **Branch / Commit:** `auto/mech-dr-conditions`
- **Base / PR:** `auto/class-choice-ui` (#183), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.1, matrix rows M02–M04 (ADR 0098 proposed).
- **Changes:** diminishing returns per fighter for seven kinds (control → kind map, steps and proposed 20 s window in `combat.toml`; immune applications emit `ControlResisted` and don't count; same-tick order by actor; refreshes keep the longer time); cast conditions and `Conditional` effect branches with per-aura scaled amounts; class `[[passives]]` merged with damage-done auras and clamped to `modifier_limits`; crit and resilience behind `enabled = false`; test-class fixtures and a headless mechanics scenario; protocol 19→20 (DR on the wire for hash checks), rules 12→13.
- **Checks Observed:** `run-critics.sh --auto` pass (837 Rust, 60 Python, 73 node, 95 Vitest files / 691 tests; headless winner 0; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): refresh shortening a running control, tests pinning shipped DR steps, uncapped passive totals, rejection tests for nesting depth and limits, ADR wording and open items (cast-gate refusal, seed in snapshots before crits), spell power helpers counting branches.
- **Learnings:** DR is recorded when a control lands (so early breaks still count) and resisted controls still deal their damage. A re-run of `check.sh` after the bookkeeping edits failed once on an unrelated flaky test (`tests/ui/account.test.tsx` expected "2 minutes ago" for a match ended exactly 120 s earlier; a wall-clock step under WSL made it "1 minute"); the fixture now ends 150 s earlier, and `check.sh` passed again (837 Rust, 691 Vitest, 73 node, 60 Python).
- **Next Recommended Slice:** 1.2, melee auto attacks (`auto/mech-auto-attacks`).

## 2026-12-12 — Class kits slice 1.2: melee auto attacks
- **Branch / Commit:** `auto/mech-auto-attacks`
- **Base / PR:** `auto/mech-dr-conditions` (#184), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.2, matrix rows M05, M06 (ADR 0099 proposed).
- **Changes:** fighters whose class has a weapon swing on a timer from class data (damage and `OnSwing` resource gains from data, no cleave, no crit), stopped by timed casts, disarm, stun, incapacitate and fear but not silence, root or movement; an engaged target per fighter (a cast at an enemy, or the last swing) with auto-pick of the nearest enemy in reach that is not incapacitated, and casting an incapacitate clears the engagement; `weapon = true` replaces the "any Physical damage" heuristic (same spells); `Source::AutoAttack` hits, decode only from armed fighters; hub has auto attacks off; `test_melee` fixture class (`fixture = true`, never offered to players by the door); protocol 20→21, rules 13→14.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (861 Rust, 60 Python, 73 node, 95 Vitest files / 692 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** two rounds. Important (fixed): players could choose the `test_melee` fixture in public queues (door now uses `offered_class`); swings broke a teammate's incapacitate on the nearest enemy (engaged target); then a fighter's own incapacitate cast was broken by its next swing (casting one clears the engagement). Minor (fixed): dead attackers, fresh rounds, hub off, stealth TODO, ADR notes.
- **Learnings:** with no selected target on the wire, automatic melee must avoid damage-breakable controls; a selected target in `InputFrame` is the later fix (ADR 0099).
- **Next Recommended Slice:** 1.3, area resolution (`auto/mech-area`).

## 2026-12-12 — Class kits slice 1.3a: area shapes, caps and friendly rules
- **Branch / Commit:** `auto/mech-area`
- **Base / PR:** `auto/mech-auto-attacks` (#185), stacked
- **Lane:** A (machine-verified)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.3a (1.3 split into a/b/c), matrix rows M07, M08, M12 (ADR 0100 proposed).
- **Changes:** `[abilities.area]` with shapes around caster, around target, cone, line and chain in integer geometry (fixed-point trig, `i128` distances); sides, caps, nearest or lowest-health order and per-unit condition filters; caps validated against `combat.toml` (interrupts and slows count as CC; harmful modifiers reach enemies only; area damage needs a 15 s cooldown, proposed); `FriendlyNotSelf`; 12 area fixtures on `test_melee`; kit limit 33 abilities; frame limit 16 → 32 KiB with a server-side guard; protocol 21→22, rules 14→15.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (893 Rust, 60 Python, 73 node, 95 Vitest files / 692 tests; headless winner 0 and area scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): hub snapshots could pass the 16 KB frame limit with full-size kits and only the client checked it. Minor (fixed): TEMPLATE wording, interrupts and slows in area caps, harmful modifiers enemies only, a misleading `contains` arm, "within rounding" edges.
- **Learnings:** per-fighter wire state multiplies by 44 in the hub; check the frame budget whenever a slice adds per-fighter state.
- **Next Recommended Slice:** 1.3b, ground-point targeting (`auto/mech-ground-target`).

## 2026-12-12 — Class kits slice 1.3b: ground-point targeting
- **Branch / Commit:** `auto/mech-ground-target`
- **Base / PR:** `auto/mech-area` (#186), stacked
- **Lane:** A, with a Lane B part (aiming reticle, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.3b, matrix row M09 (ADR 0101 proposed).
- **Changes:** `WireAction::CastAt { spell, point }` in floor millimetres; `Ground` target type with an `AtPoint` area circle; the server checks range, open floor and line of sight at cast start and again at completion, refusing with `OutOfRange`, `InvalidPoint` or `LineOfSight`; held and active casts carry the point (hashed); aiming reticle in the client (gold placeable, ember not), confirm by click or the key again, cancel by right-click or Escape, optional "cast ground spells at the cursor" setting; ground fixtures on `test_melee`; protocol 22→23, rules 15→16.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (919 Rust, 60 Python, 74 node, 95 Vitest files / 695 tests; headless winner 0 and ground scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): "Aim at the ground" never reached the page, because refusals arriving while aiming were skipped and the baseline moved on. Minor (fixed): aiming now ends with the round and the preview, an Escape right after confirming no longer cancels the new cast, one refusal string, a test comment.
- **Learnings:** `observeCastResult` compares consecutive snapshots, so any state that makes it return early must still surface refusals.
- **Next Recommended Slice:** 1.3c, telegraphs and ground zones (`auto/mech-zones`).

## 2026-12-12 — Class kits slice 1.3c: telegraphs and ground zones
- **Branch / Commit:** `auto/mech-zones`
- **Base / PR:** `auto/mech-ground-target` (#187), stacked
- **Lane:** A, with a Lane B part (ground decals, pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.3c, matrix rows M10, M11 (ADR 0102 proposed).
- **Changes:** areas take `delay_ms`/`warn_ms` (telegraph markers on the wire, resolved exactly at the delay on whoever is inside) and an optional `zone` with duration, interval, `Nearest`/`FirstIn` slots and rules `Tick`, `Inside`, `Enter`, `FirstEnter`, `Leave`, `End` per side; areas stay where they land and outlive the caster; a recast replaces the old area; one team zone per kit; up to 8 effects per ability; `AreaResolved` event; `fit_events` drops aura events, then periodic hits; client draws ember (enemy) and teal (ally) ground decals; protocol 23→24, rules 16→17; worst-case frame 20,009 bytes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (941 Rust, 60 Python, 74 node, 95 Vitest files / 695 tests; headless winner 0 and zone scenario; smoke 1143 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): Enter and Leave rules never ran at runtime. Minor (fixed): one team zone per kit enforced, recasts and hub respawns no longer leave inside auras behind, take-off ignores side changes, replacement asserted, inside auras refresh at half time instead of every tick.
- **Learnings:** zone holders are recomputed from who is inside each tick, so slots free on leave and death without bookkeeping.
- **Next Recommended Slice:** 1.4, shields and modifiers (`auto/mech-shields`).

## 2026-12-12 — Class kits slice 1.4: shields and modifiers
- **Branch / Commit:** `auto/mech-shields`
- **Base / PR:** `auto/mech-zones` (#188), stacked
- **Lane:** A, with a Lane B part (absorb band, tooltip, "Absorbed" text; pending human review in `docs/UI-REVIEW.md`)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.4, matrix rows M13–M17 (ADR 0103 proposed).
- **Changes:** one pipeline for damage (base → filtered damage done incl. passives → filtered damage taken → crit/resilience → shields → health) and healing (base → healing done with a missing-health bonus → strongest healing-taken increase and reduction); absorb shields with `Oldest` order, a 50% unit cap, `stack = Replace|Add` and per-shield caps, a per-summon percent scale (count 0 until 1.10), `on_depleted` and `on_removed` triggers, a remove-shields effect; `Absorbed` and `Dispelled` emitted; aura amounts on the wire; protocol 24→25, rules 17→18; largest frame 24,250 of 32,768 bytes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (965 Rust, 60 Python, 74 node, 96 Vitest files / 701 tests; headless winner 0 and shield scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): Sun Tithe's adding shields and Ossuary Mantle's per-Ghoul scaling could not be written (now `stack = "Add"`, `max_percent`, `PerSummon { percent_per, max_percent }`). Minor (fixed): strip events before hits, refreshed shields move to the end, periodic absorbs drop with their hits, combat text clamped, `Bearer` resource gains refused, no trigger when the bearer dies, open items listed.
- **Learnings:** check each mechanic against the kits' exact wording before calling a matrix row done; the reviewer caught two kits the first design could not express.
- **Next Recommended Slice:** 1.5, immunity and control removal (`auto/mech-immunity`).

## 2026-12-12 — Class kits slice 1.5: immunity and control removal
- **Branch / Commit:** `auto/mech-immunity`
- **Base / PR:** `auto/mech-shields` (#189), stacked
- **Lane:** A, with a Lane B part ("Immune"/"Parry" text, immunity icons, Break Free in the spellbook; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.5, matrix rows M18–M22 (ADR 0104 proposed).
- **Changes:** `Immunity` auras (damage, one category, harmful effects, control, roots and slows; untargetable, cannot cast or move, paused damage over time, cancel on recast, ends on hostile action); refused hits send `Immune`, refused controls `ControlResisted(Immune)` without DR; `RemoveControls`, `RemovePeriodicDamage`; Break Free as a shared ability in every playable kit (`[[shared_abilities]]`, `usable_while` stun, incapacitate, fear, silence, lockout) and used by bots; integer facing arcs and a frontal `Parry` (`Parried`); untargetable units skipped by casts, areas, chains and engagements but keep zone slots; protocol 25→26, rules 18→19.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (993 Rust, 60 Python, 74 node, 97 Vitest files / 705 tests; headless winner 0 and immunity scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); `./scripts/check.sh` exit 0 again after the planning edits.
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): Champion's Guard Momentum on parry listed for 1.13, bots time Break Free from when control began, untargetable units keep zone slots, Break Free usable through silence and lockout (proposed), parry rule as an open item, profile migration keeps slot 5, extra tests, one shared arc function.
- **Learnings:** this slice changes default play on purpose (Break Free in every kit); shared abilities take indices after all classes, and saved bars store ability names, so index shifts are harmless.
- **Next Recommended Slice:** 1.6, dispels (`auto/mech-dispels`).

## 2026-12-12 — Class kits slice 1.6: dispels
- **Branch / Commit:** `auto/mech-dispels`
- **Base / PR:** `auto/mech-immunity` (#190), stacked
- **Lane:** A, with a Lane B part (dispel type in tooltips, the "Colour buffs and debuffs by dispel type" option and purgeable-buff marking; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.6, matrix rows M24–M26 (ADR 0105 proposed), plus the user's dispel rules decided mid-slice (template "Dispels").
- **Changes:** dispel types on every lasting aura with loader rules (physical/martial None or Bleed, healing reduction None, buffs Magic or None); cleanse by type, category, roots and slows, newest first, counts, `on_each` triggers, crowd control by type unless `include_control = false`; purge by type in priority order (shields, heals over time, other buffs) replacing `RemoveShields`; transfer at a data share of remaining time keeping the source; `RemovePeriodicDamage` optional category; preference `auraDispelColours` (off by default) with type-coloured edges and purge marking from the local kit; protocol 26→27 (decode validity), rules 19→20.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1013 Rust, 60 Python, 75 node, 99 Vitest files / 714 tests; headless winner 0 and dispel scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): transfers refuse crowd control, stale comments, the ADR's event bound, a dispel-specific error, the purge-before-damage open item, hand-typing martial abilities until 1.8, formatting churn reverted, the antidote fixture limited to its category. Kit conflicts with the new rules (Draw the Taint, Gloomscar, Draw Out the Venom, Burn Clean, Mithridate) listed in the backlog for the user.
- **Learnings:** user rules arriving mid-slice were folded in by messaging the running implementer; the template is the place they live, and the reviewer checks kits against it.
- **Next Recommended Slice:** 1.7, movement (`auto/mech-movement`).

## 2026-12-12 — Class kits slice 1.7: movement
- **Branch / Commit:** `auto/mech-movement`
- **Base / PR:** `auto/mech-dispels` (#191), stacked
- **Lane:** A, with a Lane B part (rendered forced moves, teleport snaps, the too-close reticle; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.7, matrix rows M03 and M27–M31 (ADR 0106 proposed); plus the user's Mithridate decision (all damage over time, bleeds included).
- **Changes:** timed motion state per fighter for knockbacks, pulls, charges, leaps and dashes, walked in ≤200 mm pieces that slide along walls; instant teleports (point, forward, behind target, enemy to point, swap, to ally) landing only on walkable ground; Displacement DR and displacement immunity with `DisplacementResisted`; roots refuse voluntary moves; `min_range_mm` with `TooClose`; `EnemyOrFriendly` target types; `ApplyCC { after_move }`; client replay of moves and snaps on teleports; protocol 27→28, rules 20→21.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1053 Rust, 60 Python, 75 node, 99 Vitest files / 716 tests; headless winner 0 and movement scenario requiring its knockback; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** round 1: Critical (fixed) timed moves tunnelled through thin walls and pillars (one slide per tick of up to 4 m); Important (fixed) minimum range, two-sided targets and landing-timed roots built here rather than left unowned; five Minor fixed. Round 2: Important (fixed) the piecewise walk stopped glancing moves after half a metre; two Minor fixed. The circuit breaker's two rounds are used.
- **Learnings:** any per-tick move longer than the thinnest obstacle plus the body radius must be walked in pieces; the frame now has ~2.4 KB headroom, so 1.10 starts by sending cooldowns to their owner only (plan updated).
- **Next Recommended Slice:** 1.8, interrupt schools (`auto/mech-schools`).

## 2026-12-12 — Class kits slice 1.8: interrupt schools
- **Branch / Commit:** `auto/mech-schools`
- **Base / PR:** `auto/mech-movement` (#192), stacked
- **Lane:** A, with a Lane B part (school lockouts on the action bar, unit frames and nameplates; school in tooltips; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.8, matrix rows M23 (stunned, silenced), M32, M33 (ADR 0107 proposed); plus the user's decisions: Draw the Taint renamed Shoulder the Wound, and a transfer may move healing reduction.
- **Changes:** `[[schools]]` (15, three physical) and a required `school` per ability; per-school lockout timers replacing the global lock (longer lock wins; schoolless casts lock nothing); physical schools mark effects martial for dispels; Radiant, Arcane, Water categories; `usable_while` stunned/silenced fixtures; `include_healing_reduction` on transfers; HUD lockout display by school; protocol 28→29 (lock list, 1 byte when empty), rules 21→22.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1071 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and schools scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings. Minor (fixed): Crucible Blow's two schools listed as not expressible, the Bloodbinder item reworded as a shared cooldown (added to 1.13), stale Break Free and backlog wording, a longer lock re-rendering at once, frames naming the locked school. Interruptible channels must become lockable in 1.13 (plan updated).
- **Learnings:** check what a kit's wording actually means before modelling it (the "shared lockout" was a shared cooldown).
- **Next Recommended Slice:** 1.9, resource systems (`auto/mech-resources`).

## 2026-12-12 — Class kits slice 1.9: resource systems
- **Branch / Commit:** `auto/mech-resources`
- **Base / PR:** `auto/mech-schools` (#193), stacked
- **Lane:** A (no visual change; resource-bar decay dimming deferred)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.9, matrix rows M34–M40 (ADR 0108 proposed); plus the user's school rules (silence never stops Martial, interrupts never lock Weapon, per-effect schools).
- **Changes:** `resources.rs` earns gains after each tick from its events; decay waits per resource with pause auras and an out-of-combat state; `spend_all` finishers (linear and `per_spent_steps`); health costs; threshold passives; `ResourceRates` modifiers; beat tracking; `OnSwingTaken`; school flags `silence_exempt` and `lockable`, per-effect `school`; resource timing on the wire (two bytes idle); protocol 29→30, rules 22→23.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1099 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and resources scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): Hiltfall's stepped stun and Gravetide's every-tick Soul had no owning slice, so built here; the Zeal per-second cap and Exchanged Hearts' cap assigned to 1.13 and 1.12 in the plan. Minor (fixed): swings no longer double-count as weapon blows (with a new `OnSwingTaken` so Gladiator's Momentum from enemy swings stays expressible), extended auras' pulse index, ADR wording, the beat window's last tick.
- **Learnings:** the frame has 477 bytes left with two-byte spell indices; fixes extended existing fixtures instead of adding abilities. 1.10 must start with owner-only cooldowns.
- **Next Recommended Slice:** 1.10, summons and companions (`auto/mech-summons`), first commit the frame work.

## 2026-12-12 — Class kits slice 1.10a: frame room
- **Branch / Commit:** `auto/mech-frame-room`
- **Base / PR:** `auto/mech-resources` (#194), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.10a (ADR 0109 proposed): make room in the world snapshot before summons put more units on the wire.
- **Changes:** per-viewer world snapshots and deltas: each fighter's kit cooldowns and buffered cast go only to its owner; others get a concealed copy keeping the attack spell's cooldown (cast animations of instant casts); spectators see all concealed; `Snapshot.hash` is the concealed state's hash (same on every seat); decode refuses more than one full fighter; hub worlds conceal once per tick and swap in each player's fighter; protocol 30→31 (layout unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1105 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important findings; no leak on any send path. Minor (fixed): ADR lists the deliberately public timers, the `pulse` cue and the 1.10b owner rule; hub conceals once per tick; delta tests based on viewer views.
- **Learnings:** worst case 32,291 → 20,597 bytes (12,171 free).
- **Next Recommended Slice:** 1.10b, summons and pet AI (`auto/mech-summons`).

## 2026-12-12 — Class kits slice 1.10b: summons and pet AI
- **Branch / Commit:** `auto/mech-summons`
- **Base / PR:** `auto/mech-frame-room` (#195), stacked
- **Lane:** A, with a Lane B part (placeholder summon bodies; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.10b, matrix rows M41, M43, M46 (ADR 0110 proposed).
- **Changes:** `summons.rs`; summons as fighters after the players with team-parity places; `[[units]]`; summon effect with caps, oldest replaced, per enemy hit, per-unit cost and `min_total`; pet AI; `CommandSummons` (Attack, Guard); `summons` require/spend on abilities with `NoSummons`; `PerSummon` shields wired; `SummonWithin`, `CasterSummons`, `summons.share`; pet hit and death triggers; `Summoned`/`Despawned` events; client placeholder bodies and team-2 renumbering (fixing engagement renumbering too); `Session::new` counts one seat per player; protocol 31→32, rules 23→24.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1137 Rust, 60 Python, 75 node, 101 Vitest files / 724 tests; headless winner 0 and summons scenario; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): pets broke their owner's and teammates' controls (orders and automatic targets now respect them); four Necromancer rules owned by this slice built (pet near, rises if none, Funeral March to pets, Soul per Ghoul); a session test with summons found and fixed seats counted from summons; summon targeting and HUD moved to 1.10c's Lane B part (no slice owned it). Minor (fixed): same-tick place reuse, the PerSummon same-tick note, kit open questions marked proposed, ADR list completed, a client renumbering test.
- **Learnings:** a session-level test caught a real bug the sim tests could not (seats from summons).
- **Next Recommended Slice:** 1.10c, companion, relays and mirror (`auto/mech-companion`).

## 2026-12-12 — Class kits slice 1.10c: companion, relays and mirror
- **Branch / Commit:** `auto/mech-companion`
- **Base / PR:** `auto/mech-summons` (#196), stacked
- **Lane:** A, with a Lane B part (summon targeting, nameplates, pet frame, relay thread; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.10c, matrix rows M42, M44, M45 (ADR 0111 proposed).
- **Changes:** companion units (`companion = { regrow_ms, area_taken_percent }`, a `Companion` passive, `Regrown`); orders Heel/Harry/Guard/Hold; `relay` on abilities; companion moves; the mirror shade; `AroundSummon` areas; summons tagged and listed in the HUD with click/Tab targeting, nameplates, `PetFrames`; casts at summons mapped to server numbers; protocol 32→33, rules 24→25.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1165 Rust, 60 Python, 75 node, 102 Vitest files / 729 tests; headless winner 0 and companion scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** round 1: Critical (fixed) casts at a selected summon sent nothing to the server; Important (fixed) Carrion Bloom now follows the kit (range applies to the Ghoul), relayed spells keep lag compensation unless the relay is used, round-start raising tested; three unowned kit rules assigned to 1.13 and bots versus summons to Phase 3c in the plan; seven Minor fixed. Round 2: no Critical or Important; a one-sided roster wire test added.
- **Learnings:** a HUD that can select something must be tested all the way to the server message (selection worked, casting did not).
- **Next Recommended Slice:** 1.10d, rule changes from the user's review (`auto/rule-review`).

## 2026-12-12 — Class kits slice 1.10d: rule changes from the user's review
- **Branch / Commit:** `auto/rule-review`
- **Base / PR:** `auto/mech-companion` (#197), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.10d: the user's changes to the proposed defaults (healing stacking, random cleanses, roots and pulls, swings on controlled targets, health per class).
- **Changes:** healing-taken summed and clamped (ADR 0103); cleanse, transfer and in-tier purge picks at random from the stateless match-seed roll (ADR 0105); a unit rooted at the tick's start refuses knockbacks and pulls from anyone, `Rooted` resist, no DR (ADR 0106); swings and ordered pets pause on `breaks_on_damage` controls and resume after (ADRs 0099, 0110); two classes with different pools in one match tested (ADR 0094); kit texts for Pare Away, Scour, the hound's strip and Burn Clean say random; protocol 33→34, rules 25→26.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1170 Rust, 60 Python, 75 node, 102 Vitest files / 729 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): ordered pets now pause on a partner's control, so ADR 0110 and the code comment were amended and a test added. Asked the user: friendly rescue pulls on a rooted ally (decided: refused) and the four newest-first kit texts (decided: random). Minor (fixed): ADR 0105 wording, the generated `order` type.
- **Learnings:** random picks reuse the stateless per-event roll, so they never shift other rolls and need no stored state.
- **Next Recommended Slice:** 1.11, stealth (`auto/mech-stealth`).

## 2026-12-13 — Class kits slice 1.11: stealth
- **Branch / Commit:** `auto/mech-stealth`
- **Base / PR:** `auto/rule-review` (#198), stacked
- **Lane:** A, with a Lane B part (stealth vignette, shimmer, "Unseen" frame; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.11, matrix rows M47, M48 and the rear arc (ADR 0112 proposed).
- **Changes:** `stealth.rs`; the `Stealth` aura and break rules; a hashed in-combat timer per player (damage or crowd control given or taken); `keeps_stealth`, `instant_in_stealth`, `CasterStealthed`, `AmbushDamage`/`OnAmbush`, `CasterBehind`/`OnSpellFromBehind`; per-viewer hidden form (position, casts and auras zeroed; zone bits and revealing events, including area and zone events on the unit, withheld); viewer-independent hash; the Veil fails every enemy cast aimed at the bearer and clears selections; client shimmer and vignette; protocol 34→35, rules 26→27.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1194 Rust, 60 Python, 75 node, 103 Vitest files / 732 tests; headless winner 0 and stealth scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the Veil now drops every enemy's target and fails their casts at any distance, as the kit says; area and zone events on a hidden unit no longer reveal it. Minor (fixed): ADR notes on own zones and team-shared engagement and additive ambush, crowd control counting as combat, friendly damage not breaking stealth, the bridge accepting any hidden enemy.
- **Learnings:** a per-viewer hidden state needs every event path audited, not only snapshot fields.
- **Next Recommended Slice:** 1.12, links and bonds (`auto/mech-links`).

## 2026-12-13 — Class kits slice 1.12: links and bonds
- **Branch / Commit:** `auto/mech-links`
- **Base / PR:** `auto/mech-stealth` (#199), stacked
- **Lane:** A, with a Lane B part (bond tether, "Linked" buff; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.12, matrix rows M49–M54 (ADR 0113 proposed).
- **Changes:** `links.rs`; link auras and bonds; redirects (before or after reductions) and guard shares; even sharing; heal echo and overheal; health swap; leech; `BondPartner` target and `NoBond`; per-source Blood cap; `Transferred` event; links of hidden casters withheld per viewer; tether placeholder; protocol 35→36, rules 27→28.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1220 Rust, 60 Python, 75 node, 103 Vitest files / 734 tests; headless winner 0 and links scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): echoes applied the struck ally's healing-taken twice. Minor (fixed): link events of hidden casters withheld, never-lethal pulses protect receivers and self-damage is not moved, guard range (10 m, proposed), no timer on unbroken bonds, moved hits counted apart in telemetry.
- **Learnings:** moved damage and healing must never re-enter the pipeline; pushing them as final events keeps bonds loop-free.
- **Next Recommended Slice:** 1.13, procs, channels and modifiers (`auto/mech-procs`).

## 2026-12-13 — Class kits slice 1.13a: procs and modifiers
- **Branch / Commit:** `auto/mech-procs`
- **Base / PR:** `auto/mech-links` (#200), stacked
- **Lane:** A, with a Lane B part (charge counts, modified-ability rim, tooltip lines; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.13a, matrix rows M55–M58 and the items earlier slices assigned to 1.13 (ADR 0114 proposed).
- **Changes:** `procs.rs`, `arena_procs.rs`; `Proc` effects; `ModifyAbilities` and `Empowered`; charges, shared cooldowns, `ReduceCooldown`, free casts, kill refunds; per-second gain cap; aura-end effects; companion-down passives; the unwired `spells.rs` passive modifiers removed; a hashed per-fighter ledger (not sent); bar charge count and gold rim; rules 28→29 (wire unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1245 Rust, 60 Python, 75 node, 103 Vitest files / 735 tests; headless winner 0 and procs scenario; smoke 1141 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; none of the implementer's not-expressible items is needed by a kit. Important (fixed): Sink to the Roots' 40 m rule, proc category filters per hit (Crucible Blow), cooldown modifiers no longer touch charged abilities; the Ghoul refresh tested. Minor (fixed): aura-end effects and damage-over-time procs refused where unsupported, a full ledger refusing free casts, Lifeprice reading the modified cost, rim priority, tooltips for the new fields.
- **Learnings:** check "not expressible" lists against the kits before building more engine; most were not needed.
- **Next Recommended Slice:** 1.13b, channels and casting while moving (`auto/mech-channels`).

## 2026-12-13 — Class kits slice 1.13b: channels and casting while moving
- **Branch / Commit:** `auto/mech-channels`
- **Base / PR:** `auto/mech-procs` (#201), stacked
- **Lane:** A, with a Lane B part (channel bar and pulse notches; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.13b, matrix rows M59 and M23's moving part (ADR 0115 proposed).
- **Changes:** channels with counted pulses and completion effects; per-tick caster checks; interrupts lock the channel's school; slowed movement while channelling with client prediction; fixed or following areas; `IsCastTarget` area filter; `cast_while_moving` unified; channel bar; protocol tests made independent of one-byte spell indices; rules 29→30 (wire unchanged).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1263 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and channels scenario; smoke 1142 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): Millwheel's "current target plus marked enemies" filter built here (`IsCastTarget`, target ranked first). Minor (fixed): presses refused by the lag-compensated path no longer end a channel, channel endings start drained with a teal flash, off-GCD presses recorded as a proposed default, tests for a target dying or stealthing mid-channel, ADR 0105's deferral struck.
- **Learnings:** the spell count passed 127, so tests must not assume one-byte varint spell indices.
- **Next Recommended Slice:** 1.13c, spreading and consuming damage over time (`auto/mech-dot-spread`).

## 2026-12-13 — Class kits slice 1.13c: spreading and consuming damage over time
- **Branch / Commit:** `auto/mech-dot-spread`
- **Base / PR:** `auto/mech-channels` (#202), stacked
- **Lane:** A (no visual change)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.13c, matrix rows M60, M61 and Strain's jump gains (ADR 0116 proposed).
- **Changes:** `arena_spread.rs`; `spread` on a strain; jumps on match-clock pulses; host cap; modifier pulse and reach; `OnStrainJump`; `ConsumeAura`; the user's host-cap rule with the last direct target in the caster's ledger (hashed, not sent); `Spread` event and `Consumed`/`Replaced` removals; protocol 36→37, rules 30→31.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1281 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and spread scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): the decoder finds consumes inside branches, an immune target keeps its strain, a consume removes only the auras it counted, burst tests for modifiers, shields and other casters, the Plague Bell example, and Fume Flask's zone-applied aura assigned to 1.15. The user decided the host-cap rule for direct casts mid-slice.
- **Learnings:** fix carriers at the start of a pulse and mark new hosts at once, so spreading can never chain or overshoot its cap within a tick.
- **Next Recommended Slice:** 1.14, ground anchors (`auto/mech-anchors`).

## 2026-12-13 — Class kits slice 1.14: ground anchors
- **Branch / Commit:** `auto/mech-anchors`
- **Base / PR:** `auto/mech-dot-spread` (#203), stacked
- **Lane:** A, with a Lane B part (Tear markers; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.14, matrix row M62 (ADR 0117 proposed).
- **Changes:** `anchors.rs`, `arena_anchors.rs`; anchor kinds per class; `OpenAnchor`; lookups and `NoAnchor`; teleports to anchors; `AroundAnchors`; per-tick taken marks; snapshots, deltas and the `Anchor` event; crossed-diamond markers; protocol 37→38, rules 31→32; the kit's summary line for Seam Collapse and Repulse Seam caps fixed to 3.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1303 Rust, 60 Python, 75 node, 103 Vitest files / 739 tests; headless winner 0 and anchors scenario; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): anchor events that would place a hidden owner withheld, found anchors taken for the tick, flaring Tears never replaced, an aura landing that tick raising the cap, stricter restore checks, `Dropped` on hub leave, a Misplace-on-a-rooted-target test, the stale kit cap line.
- **Learnings:** worst-case frame tests with every cap full keep new snapshot state honest (24,412 B hub).
- **Next Recommended Slice:** 1.15, aura rules and control behaviour (`auto/mech-control`).

## 2026-12-13 — Class kits slice 1.15: aura rules and control behaviour
- **Branch / Commit:** `auto/mech-control`
- **Base / PR:** `auto/mech-anchors` (#204), stacked
- **Lane:** A (tooltip wording only)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.15, matrix rows M63, M64, the user's control-behaviour rule and Fume Flask (ADR 0118 proposed, ADRs 0098 and 0099 amended).
- **Changes:** control behaviour apart from DR category; category defaults with overrides; threshold breaks with grace; immune holds; fear from another unit; one-target auras; cures on landing; spreading skips incapacitated units; zone-applied auras; swing pause narrowed; protocol 38→39 (layout unchanged, control auras now carry progress), rules 32→33.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1319 Rust, 60 Python, 75 node, 103 Vitest files / 740 tests; headless winner 0 and controls scenario; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important: the swing pause departed from the user's earlier wording for roots; asked, and the user chose to keep swinging at roots. Minor (fixed): stale docs, stricter restore checks, grace shorter than the control, threshold credit noted, five tests (absorbed blows, separate counts, refresh, Break Free, swings at rooted and feared units), ApplyAura limited to zones, tooltip wording.
- **Learnings:** a reviewer quoting the user's exact decision text catches quiet narrowings early.
- **Next Recommended Slice:** 1.16, preparation phase (`auto/mech-prep`).

## 2026-12-13 — Class kits slice 1.16: preparation phase
- **Branch / Commit:** `auto/mech-prep`
- **Base / PR:** `auto/mech-control` (#205), stacked
- **Lane:** A, with a Lane B part (preparation countdown; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 1.16, matrix row M65 (ADR 0119 proposed, ADR 0061 amended).
- **Changes:** a tick-derived preparation phase; start-room gates (walking, jumps, teleports, pets, prediction); `Spell::friendly_only` and the `Preparation` rejection; round-start resets and carry-over by duration; `Welcome.preparation_ticks`; durations exclude the phase; countdown dropped where a phase runs; HUD countdown; bots self-buff; protocol 39→40, rules 33→34.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1341 Rust, 60 Python, 75 node, 104 Vitest files / 745 tests; headless winner 0 and preparation scenario; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; no way found to harm an enemy during the phase. Minor (fixed): teleports held at the gate after expiry procs, tests independent of shipped phase length, durations exclude the phase, countdown hidden while reconnecting and scaled, doc comments, five tests. The user decided four questions mid-slice (carry-over, health, stealth, countdown).
- **Learnings:** clamp confinement after every movement source, procs included, or a late teleport escapes.
- **Next Recommended Slice:** Phase 2, shared presentation (icons, tooltips, visuals, combat log, class guide).

## 2026-12-13 — Class kits slice 2.1: icon pipeline
- **Branch / Commit:** `auto/icon-pipeline`
- **Base / PR:** `auto/mech-prep` (#206), stacked
- **Lane:** B (three sample icons and the brief pending human review), with Lane A for the manifest and script
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 2.1 (ADR 0120 proposed).
- **Changes:** `icon_id` slugs validated in data; the spell table's `icon`; a generated icon manifest checked for staleness; `prepare_icons.py` driven by the manifest; `catalog.ts` icon lookup by id (hard-coded imports removed); style brief and prompt template; three icons made with `gen-image.sh` (one Break Free retry); icon tests under uv with Pillow in `check.sh`. The log noted no hand use of Antigravity during the batch.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1343 Rust, 69 Python plus 9 under uv, 75 node, 104 Vitest files / 747 tests; headless winner 0; smoke 1137 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): a web test required every named icon to be painted, which would block Phase 3 step a. Minor (fixed): master extensions aligned, passives and emblems noted as a follow-up, the icon pixel test run under uv.
- **Learnings:** gates must allow named-but-unpainted icons so data can lead art.
- **Next Recommended Slice:** 2.2, tooltips from data (`auto/tooltips`).

## 2026-12-13 — Class kits slice 2.2: tooltips from data
- **Branch / Commit:** `auto/tooltips`
- **Base / PR:** `auto/icon-pipeline` (#207), stacked
- **Lane:** A for the template filler and loader checks (unit tests), B for the look (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 2.2 (ADR 0121 proposed).
- **Changes:** `tooltip.rs` template checks; the spell table's `tooltip`, `area` and control `dr`; the page's filler and facts block; descriptions built from effects when no template; `catalog.ts` reduced to symbols; the Mana assumption removed (frame bars show a class's first resource); templates for the PlagueDoctor, Break Free and test spells.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1345 Rust, 69 Python plus 9 under uv, 75 node, 106 Vitest files / 766 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important: the implementer ticked the plan box itself (kept, as the text matched the orchestrator's form; briefs now forbid it again); the facts block missed auras inside branches (fixed with `leaves()`). Minor (fixed): `{total}` refused when damage and healing mix, page and loader aligned on `{percent}` and stray braces, client doc comments, catalog pool documented.
- **Learnings:** amounts in data are absolute and applied as written; only shields scale by health, so only they need the viewer's pool.
- **Next Recommended Slice:** 2.3, spell visuals registry (`auto/spell-visuals`).

## 2026-12-13 — Class kits slice 2.3: spell visuals registry
- **Branch / Commit:** `auto/spell-visuals`
- **Base / PR:** `auto/tooltips` (#208), stacked
- **Lane:** B (all looks pending human review), with Lane A for data checks and client systems tests
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 2.3 (ADR 0122 proposed).
- **Changes:** `vfx_id` (old `vfx` key refused); `assets/data/visuals.toml` embedded in the client, outside the combat hash; `spell_vfx` registry and geometry; `Shown::Displaced` and `Shown::Applied`; lightning folded in; one additive unlit mesh with capped, reused buffers.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1368 Rust, 69 Python plus 9 under uv, 75 node, 106 Vitest files / 766 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): controls, buffs and interrupts drew almost nothing; they now fly and burst, and instant casts flash. Minor (fixed): lightning on screen stops when an end hides, glyphs gated like rings, arrivals sized from the projectile cap, two brown school glows replaced, the number-before-burst gap noted for review.
- **Learnings:** drive visuals from every landing event, not only blows, or most of a kit looks inert.
- **Next Recommended Slice:** 2.4, combat log and death recap (`auto/combat-log`).

## 2026-12-13 — Class kits slice 2.4: combat log and death recap
- **Branch / Commit:** `auto/combat-log`
- **Base / PR:** `auto/spell-visuals` (#209), stacked
- **Lane:** A for the log model, recap maths and wire (unit and protocol tests), B for the panels (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 2.4 and the user's death-auras decision (ADR 0123 proposed, ADR 0096 noted).
- **Changes:** `AuraCleared` after `Died` with per-seat withholding; the death carries the fallen's health at tick start; the session's `logged` queue; `combat-log.ts` model and runtime; log and recap panels with keys L and K; scoreboard deaths; protocol 40→41 (`network.ts` and the golden test updated).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1380 Rust, 69 Python plus 9 under uv, 75 node, 108 Vitest files / 790 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; the log only shows the server's per-viewer events. Important (fixed): the log re-rendered up to 1,000 lines per event. Minor (fixed): cleared auras hidden only from enemies who could not see the fallen unit, the killing blow walked forward as the sim credits it, summon names with owners, preparation excluded from death times, log cleared on restart and session change, panels hidden in exclusive modes, a queue test, the recap window noted.
- **Learnings:** a UI that consumes every event must memoize and bound what it draws; the WASM game shares the main thread.
- **Next Recommended Slice:** 2.5, class guide screen (`auto/class-guide`).

## 2026-12-13 — Class kits slice 2.5: class guide screen
- **Branch / Commit:** `auto/class-guide`
- **Base / PR:** `auto/combat-log` (#210), stacked
- **Lane:** A for the guide data and its checks, B for the screen (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 2.5 (ADR 0124 proposed).
- **Changes:** `[guide]` tables replacing the old guide string; guide text for the nine roster classes and the test classes; `ClassRow.guide`; the Class guide dock window; entry points in the class picker, spellbook, unit menu, Shift+right-click on enemy frames and nameplates, and the death recap.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1384 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 808 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; three guides checked line by line against their docs, all faithful. Important (fixed): the guide opened behind the custom lobby; the enemy path was hidden and gone after death (now Shift+right-click and the death recap's killing blow). Minor (fixed): a shorter in-development notice, dark class colours flagged for a readability check.
- **Learnings:** a new window opened from inside a modal must draw above it and close with it.
- **Next Recommended Slice:** Phase 3, the nine kits, starting with the Gladiator (3a).

## 2026-12-13 — Class kits Phase 3, Gladiator step a: data
- **Branch / Commit:** `auto/gladiator-data`
- **Base / PR:** `auto/class-guide` (#211), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step a for the Gladiator pilot.
- **Changes:** `gladiator.toml` complete (19 abilities, Break Free, Spectacle, the weapon, Momentum rules, health 33,000 proposed, icon and vfx ids, tooltips); **Dispel:** lines in the kit file; the user's decisions applied to the kit text; `BreakShields` effect; empower-only modifier validation fixed; seeded draws keyed on stable spell ids; an instant self-strike keeps its impact; rules 34→36.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1388 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 808 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical; every ability checked against the kit. Important (fixed): purges had gone back to "newest first" against the user's random rule. Minor (fixed): a doc comment, a self-strike visual test, tooltip wording. The user decided Guardbreaker, Broadside, Vaulting Strike and the attack input mid-slice.
- **Learnings:** loading kits before fixtures shifted every spell index and seeded draw; stable ids keep seeded tests still as kits arrive.
- **Next Recommended Slice:** Gladiator step b: the attack input (auto-attack for weapon classes), then behaviour tests (`auto/gladiator-tests`).

## 2026-12-13 — Class kits Phase 3, Gladiator step b: attack input and behaviour tests
- **Branch / Commit:** `auto/gladiator-tests`
- **Base / PR:** `auto/gladiator-data` (#212), stacked
- **Lane:** A, with a Lane B part (the weapon's attack slot; pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step b for the Gladiator, with the user's attack-input decision (ADR 0125 proposed).
- **Changes:** per-class `attack` (`weapon = true` engages the target; `spell = ...` casts a basic spell), `ATTACK_SPELL` removed, `Attack { target }` action and `NoSwings` rejection, the bar's attack slot, bots engaging, `Arena::trial` for scenarios; 24 Gladiator behaviour tests and 9 attack tests; a scripted Gladiator headless scenario; protocol 41→42, rules 36→37.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1422 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 814 tests; headless winner 0 and the Gladiator scenario; smoke 1136 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important. Minor (fixed): hub block filter for attacks, refusal tests for hidden, untargetable and hub targets, held spells no longer delayed a tick, engaging while controlled recorded as proposed, Decapitate thresholds read from data, an icon id for the attack slot, PROTOCOL.md placement, `Arena::trial` marked test-only.
- **Learnings:** class behaviour tests read the embedded kit like the other arena tests; hard-coded design numbers must still come from the data.
- **Next Recommended Slice:** Gladiator step c, bot play, and turning the class playable (`auto/gladiator-bots`).

## 2026-12-13 — Class kits Phase 3, Gladiator step c: bot play
- **Branch / Commit:** `auto/gladiator-bots`
- **Base / PR:** `auto/gladiator-tests` (#213), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step c for the Gladiator, and turning it playable (ADR 0126 proposed).
- **Changes:** per-class bot lists in `assets/data/bots/` with a shared condition vocabulary (`docs/BOTS.md`), validated at load; the test classes play the PlagueDoctor list; online bots see summons; the Gladiator's list; a bot-vs-bot proof over seeds 1–4 requiring every active ability; the Gladiator playable; an underflow in the snapshot delta helpers fixed (debug builds only).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1433 Rust, 69 Python plus 9 under uv, 75 node, 109 Vitest files / 814 tests; headless winner 0, the Gladiator scenario and the bot proof; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; bots read only what their seat sees. Minor (fixed): Break Free's draw order restored, uses counted per team, the binary checks finished matches, a seed sweep (lowest count Vaulting Strike 8), anchor and flare regression tests, a test comment.
- **Learnings:** a proof that every ability is used needs a seed sweep, or one retune drops a rare ability to zero.
- **Next Recommended Slice:** Gladiator step d, icons (`auto/gladiator-icons`).

## 2026-12-13 — Class kits Phase 3, Gladiator step d: icons (partial)
- **Branch / Commit:** `auto/gladiator-icons`
- **Base / PR:** `auto/gladiator-bots` (#214), stacked
- **Lane:** B (icons pending human review), with Lane A for the data and pipeline changes
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator (ADR 0120 amended, ADR 0124 noted).
- **Changes:** passive `icon_id` and class `emblem`, one icon-id namespace across kinds, manifest entries with `kind`; passive icons in the guide and the emblem in the picker and guide header with fallbacks; 8 Gladiator icons painted with `gen-image.sh` (Two-Handed Arc, Sweeping Cut, Crowd-Pleaser, Roar of the Stands, Millwheel, Decapitate, Pommel Crack, Fistful of Sand); `scripts/icon_contact_sheet.py`. The log noted the batch; the user was asked not to use Antigravity during it.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1434 Rust, 70 Python plus 10 under uv, 75 node, 110 Vitest files / 821 tests; headless winner 0; smoke 1137 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): provenance updated for the rerun's icon and counts. Minor (fixed): masters prepared before checks, Two-Handed Arc's place stated, a temporary path removed, passives in the spellbook deferred, sword proportions flagged for review.
- **Learnings:** Gemini's image quota ran out after about eight icons; split a class's icons across quota windows and keep the batch resumable (it skips existing masters).
- **Next Recommended Slice:** Gladiator step e, visuals and animation (`auto/gladiator-visuals`); the 14 remaining icons once the quota resets.

## 2026-12-13 — Class kits Phase 3, Gladiator step e: visuals and animation
- **Branch / Commit:** `auto/gladiator-visuals`
- **Base / PR:** `auto/gladiator-icons` (#215), stacked
- **Lane:** B (every look and clip pending human review), with Lane A for registry checks and client tests
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step e for the Gladiator (ADR 0127 proposed; ADRs 0053 and 0122 noted).
- **Changes:** 20 Gladiator looks in `visuals.toml`; a `swing` part (one-off arcs and Millwheel's turning arc); per-look `tint` and `clip`; parry glints; knockbacks, charges and leaps flash their caster for every class; held weapons from `[held]`/`[classes]` (Gladiator: greatsword; others empty-handed); placeholder clips (Attack, Cast, run).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1447 Rust, 70 Python plus 10 under uv, 75 node, 110 Vitest files / 821 tests; headless winner 0; smoke skipped by `--auto` for client-only Rust changes, last run clean in this slice at 1140 hash checks, 0 mismatches; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; hiding holds for every new part. Minor (fixed): turning arcs counted against the swing cap, a held weapon swaps when its class's model differs, clip requests cleared with the world. The user decided empty hands for weaponless classes and the two-handed swing as the first clip.
- **Learnings:** presentation fields (tints, clips, held models) belong in the client-only visuals file so balance data and its hash stay untouched.
- **Next Recommended Slice:** Gladiator steps f and g, tooltips, guide and docs (`auto/gladiator-docs`).

## 2026-12-13 — Class kits Phase 3, Gladiator steps f and g: tooltips, guide and docs
- **Branch / Commit:** `auto/gladiator-docs`
- **Base / PR:** `auto/gladiator-visuals` (#216), stacked
- **Lane:** A for placeholders and checks, B for the tooltip and guide text (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe steps f and g for the Gladiator (ADR 0121 amended).
- **Changes:** placeholders `{gain}`, `{rate}`, `{purge}`, `{then}`, `{else}`, `{above}`, `{below}`, `{aura_gain}`, `{move}` on both the loader and the page; `ResourceRow.auraGains`; Gladiator tooltips stating their numbers from data; a snapshot of every Gladiator tooltip; the guide's Resource line completed and `checked = true`, with a guide-vs-data test; `gladiator.md` Status, a numbers pointer and Open questions.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 825 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; every snapshot number matches the data and the kit. Minor (fixed): `{category}` recursion on both sides, both aura-gain fields carried, `{purge}` wording from data, `{move}` for Millwheel, the guide's missing gains with a consistency test, a test shape the loader refuses.
- **Learnings:** typed numbers in guide text need a test against the data or a retune silently leaves them wrong.
- **Next Recommended Slice:** the 14 remaining Gladiator icons once agy's image quota resets; then the Gladiator box and the recipe review, then the Nightblade (`auto/nightblade-data`).

## 2026-12-13 — Class kits Phase 3: recipe changes from the Gladiator pilot
- **Branch / Commit:** `auto/class-recipe`
- **Base / PR:** `auto/gladiator-docs` (#217), stacked
- **Lane:** A (plan text only)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3, "fix the per-class recipe from what it teaches".
- **Changes:** a "Recipe changes from the Gladiator pilot" block: ask the kit's open rules before step a, write tooltips with placeholders and icon/emblem/attack ids in step a, file locations for tests and bot lists, icon batches split across agy quota windows and run in parallel, held models only for weapon classes, steps f and g merged with snapshot and guide-vs-data tests.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0); smoke, web build and WASM skipped by `--auto` for a plan-only change.
- **Fresh-Eyes Review:** plan text only; the orchestrator checked each line against the Gladiator slices' logs and ADRs 0120–0127.
- **Learnings:** recorded in the block itself.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`), after one round of kit questions to the user; the Gladiator's 14 icons when the quota resets (about 16:05 local).

## 2026-12-13 — Class kits Phase 3, Gladiator step d continued: seven more icons
- **Branch / Commit:** `auto/gladiator-icons-more`
- **Base / PR:** `auto/class-recipe` (#218), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator, continued after agy's image quota reset.
- **Changes:** the step d batch rerun painted 8 masters; 7 accepted (Skull Ringer, Heel Cutter, Broadside, Grit, Victor's Draught, Headlong, Unchained), Champion's Guard rejected as a copy of Two-Handed Arc's silhouette; WebPs, provenance and counts (15 painted, 7 pending) updated.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical. Important (fixed): BACKLOG and the plan still gave the old counts. Minor (fixed): provenance cross-references, the UI-REVIEW title and sword count. Headlong and Broadside, and Heel Cutter's blade, are flagged for the human review.
- **Learnings:** the quota allowed 8 images again; the user offered to make the last 7 in the Gemini web app, where the subscription has more room.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`) with the user's seven kit decisions; the last 7 Gladiator icons when the user saves them.

## 2026-12-13 — Class kits Phase 3, Gladiator step d finished: the last seven icons
- **Branch / Commit:** `auto/gladiator-icons-web` (built in a separate worktree while Nightblade step a ran in the main one)
- **Base / PR:** `auto/gladiator-icons-more` (#219), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Gladiator, finished; the Gladiator's per-class box is ticked (steps a–g done).
- **Changes:** the user made Vaulting Strike, Serrated Draw, Guardbreaker, Champion's Challenge, Spectacle, the emblem and a reworked Champion's Guard in the Gemini web app from prompts the orchestrator wrote; three mislabelled files were renamed by content; WebPs prepared (2048 px masters crop the same way); provenance part 3; counts 22 of 22; `prepare_icons.py --check` passes.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1449 Rust, 70 Python plus 10 under uv, 75 node, 825 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the plan's step d note still said 15 of 22. Minor (fixed): this log entry, Champion's Guard width note. Hashes match the user's originals under the renames.
- **Learnings:** the Gemini web app has more image room than agy on the same account; writing prompts for the user to run is a quick fallback. Name-check web-made files by content: three of seven came back under swapped names.
- **Next Recommended Slice:** Nightblade step a (`auto/nightblade-data`), already running, restacked on this branch.

## 2026-12-13 — Class kits Phase 3, Nightblade step a: data
- **Branch / Commit:** `auto/nightblade-data`
- **Base / PR:** `auto/gladiator-icons-web` (#220), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step a for the Nightblade, after one round of kit questions (the user's seven decisions in BACKLOG).
- **Changes:** `nightblade.toml` with 22 abilities, Break Free, From the Dark and Paired Blades (`attack = { weapon = true }`, icon `paired-blades`); health 27,000 proposed; every Blade ability a weapon blow; no purgeable buff; engine: an ability can apply another ability's aura (`ApplyAura`, Hollow Rend → Gloomscar), `IsCastTarget` as a conditional's condition in areas, mirror copies carry their own categories (Shadow) and immunity refuses them, the ambush scales direct damage and damage over time; placeholders `{per_spent}` and `{steps}`; rules version 38; Dispel lines in the kit file.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1457 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the ambush missed Hollow Rend's damage over time (decision 1); proposed defaults added to BACKLOG. Minor (fixed): the shade copies only on the cast's target, an immune-copy test, the weapon attack's icon id; the shade rises beside its target (proposed). Tooltip gaps listed for step f.
- **Learnings:** one round of questions before step a settled every kit ambiguity up front; the review still caught a decision applied to direct damage only, so test each decision against every effect kind it touches.
- **Next Recommended Slice:** Nightblade step b, behaviour tests (`auto/nightblade-tests`).

## 2026-12-13 — Class kits Phase 3, Nightblade step b: behaviour tests
- **Branch / Commit:** `auto/nightblade-tests`
- **Base / PR:** `auto/nightblade-data` (#221), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step b for the Nightblade.
- **Changes:** `arena_nightblade_tests.rs` with 35 tests (each ability's main effect, Paired Blades, Energy, Dread decay; the ambush incl. damage over time and its Dread only for builders and Dusk Verdict, the opener into a stepped Hiltfall, per-Dread finishers, rear Dread, Moonless Hour with and without an ambush, one Gloomscar, the shade's Shadow copies, Disarm vs Silence, no purgeable buff, Veil rules); `arena-headless` scenario `nightblade.rs` vs the test class, deterministic, all 22 abilities, Dusk Verdict's kill. No data or engine bugs found.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1493 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0 and the Nightblade scenario; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the Pinned Shadows test passed vacuously (its blow fell inside the default root's grace and under the threshold); it now beats both and shows a default root breaking. Minor (fixed): exact rejections and counts, Severed Word's per-school lockout, Hollow Rend's full pulses, an ambush under Moonless Hour, step checks, data-level dispel assertions, the scenario's Dusk Verdict kill.
- **Learnings:** a control test must push past the default break rules (grace and threshold) or it proves nothing about "never breaks".
- **Next Recommended Slice:** Nightblade step c, bot play (`auto/nightblade-bots`).

## 2026-12-13 — Class kits Phase 3, Nightblade step c: bot play
- **Branch / Commit:** `auto/nightblade-bots`
- **Base / PR:** `auto/nightblade-tests` (#222), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step c for the Nightblade (ADR 0126 amended).
- **Changes:** `assets/data/bots/nightblade.toml` (36 rules: Break Free, interrupts, defensives with holds, ally support, the Veil opener, cooldowns in stuns, finishers, control, builders, summons); bot engine: `hold` rules, `on = "Ally"`/`"Self"`, `InCombat`/`OutOfCombat`, least spend counts as affordable, a bot that sees no enemy walks to the map's centre (stop distance in data, centre from the layout); the proof counts each format separately and the Gladiator's now runs 1v1 too; the Nightblade is playable.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1502 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0, the scenarios and the bot proof; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical. Important (fixed): the search stop distance and centre were in code. Minor (fixed): the Become the Dark hold's order and comment, per-format proof counts, balance notes in both class files. Per-format counting caught Dusk Verdict and Shroud the Eyes unused in 1v1; the 1v1 minimums of 1 are thin.
- **Learnings:** count a proof per format: team abilities hide gaps in the other format. The test class's old scaled numbers outdamage the new kits; judge balance class against class.
- **Next Recommended Slice:** Nightblade step d, its 25 icons (made by the user in the Gemini web app), then e and f/g.

## 2026-12-13 — Class kits Phase 3, Nightblade step d: icons
- **Branch / Commit:** `auto/nightblade-icons`
- **Base / PR:** `auto/nightblade-bots` (#223), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step d for the Nightblade.
- **Changes:** 25 icons (22 abilities, From the Dark, Paired Blades, the emblem) made by the user in the Gemini web app from prompts written for the set (7 blades, distinct silhouettes); Gemini's auto-named files matched to prompts by content; 50 WebPs, provenance with hashes, ADR 0120 counts, a UI-REVIEW entry and a Status section in `nightblade.md`.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1502 Rust, 70 Python plus 10 under uv, 75 node, 826 Vitest; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (no server change).
- **Fresh-Eyes Review:** no Critical; each WebP shows its own prompt's subject, hashes match three ways. Important (fixed): the plan's step d note and this entry. Minor: Hiltfall's tan top edge and Pinned Shadows' cross flagged for the human review; the kit file's header status waits for step g.
- **Learnings:** the Gemini web app allowed about 30–35 images in an evening; writing a class's prompts up front with a blade budget gave a more varied set than the Gladiator's.
- **Next Recommended Slice:** Nightblade step e, visuals and animation (`auto/nightblade-visuals`).

## 2026-12-13 — Class kits Phase 3, Nightblade step e: visuals and animation
- **Branch / Commit:** `auto/nightblade-visuals`
- **Base / PR:** `auto/nightblade-icons` (#224), stacked
- **Lane:** B (looks and clips pending human review), with Lane A for registry checks and client tests
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe step e for the Nightblade (ADR 0127 extended). Also carries the orchestrator's plan edit for the user's faster recipe (three slices per class, two classes at once, one review pass on Lane B) and the balance decision in BACKLOG.
- **Changes:** 23 Nightblade looks (Blade steel, Umbral violet-black and moonlight); a `crescent` projectile part with `returns = true`; the class file's `vfx_id`s; empty-handed (no paired-blade model); clips Attack, Cast or none; hiding tests for every new look, the shade and the returning crescent.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1509 Rust, 70 Python plus 10 under uv, 75 node, 111 Vitest files / 826 tests; headless winner 0; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); smoke skipped by `--auto` (client-only Rust), clean in the implementer's run (0 mismatches).
- **Fresh-Eyes Review:** no Critical or Important; Pall of Night's visible circle is not a client leak and ADR 0112 already accepts the hint. Minor (fixed by the orchestrator under the one-pass rule): a clip label, the ADR's data-version line, a colour word.
- **Learnings:** check the asset library for a class's weapon before step e; a missing model is a user decision (paid generation).
- **Next Recommended Slice:** Nightblade steps f and g (`auto/nightblade-docs`), then the balance slice the user approved.

## 2026-12-13 — Class kits Phase 3, Nightblade steps f and g: tooltips, guide and docs
- **Branch / Commit:** `auto/nightblade-docs`
- **Base / PR:** `auto/nightblade-visuals` (#225), stacked
- **Lane:** A for placeholders and checks, B for the tooltip and guide text (pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 recipe steps f and g for the Nightblade; the Nightblade's per-class box is ticked (steps a–g done).
- **Changes:** placeholders `{regen}`, `{offset}`, `{redirect}`, `{detection}`, `{grace}`, `{combat_duration}`, `{combat_cooldown}`, `{lifetime}`, `{mirror}`, `{leash}`, `{zone}`, `{zone_percent}` on both sides (ADR 0121 amended); every Nightblade tooltip's numbers from data with a snapshot; the guide's Resource line complete and `checked = true` with a guide-vs-data test; `nightblade.md` header status, Status and Open questions.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1511 Rust, 70 Python plus 10 under uv, 75 node, 112 Vitest files / 829 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; all 23 snapshot entries match the data. Minor: the bot search distance added to Open questions (fixed); left for the human review: "builder ambush +40" leaves out Dusk Verdict, a comma in Draw the Veil's tooltip, the guide 2 characters under its limit, three placeholders used by one ability only.
- **Learnings:** the guide-vs-data test pins the guide to the numbers, so the approved balance slice must edit the guide with the Energy change.
- **Next Recommended Slice:** the balance slice the user approved (`auto/balance-pass-1`); the Sunwarden's slice 1 is running in its own worktree.

## 2026-12-13 — Balance slice: the user's approved changes and the balance tool
- **Branch / Commit:** `auto/balance-pass-1`
- **Base / PR:** `auto/nightblade-docs` (#226), stacked
- **Lane:** A (the numbers are the user's decision)
- **Task:** the user's balance decision after the Nightblade measurement (BACKLOG), and the start of [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 4.2.
- **Changes:** Pulse 7,500 → 1,500; Nightblade Energy 14 a second and health 30,000; Decapitate's execute 5,000; the Nightblade bot spends Dread from 50 and uses its burst cooldowns in reach; the Gladiator bot's Vaulting Strike closes a 6–8 m gap (proposed); a fixture-only `test_strike` keeps the shield tests' 7,500 blow; every text with a changed number; `arena-headless balance` (per-class wins, time to kill, DPS by ability, healing, mitigation, control, starvation) with docs/BALANCE.md; `.dockerignore` now admits `assets/data/` (container builds had been broken since slice 0.2's data files).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1514 Rust, 70 Python plus 10 under uv, 75 node, 112 Vitest files / 829 tests; headless winner 0; smoke 1138 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources); the local container build of world and door succeeded after the `.dockerignore` fix.
- **Fresh-Eyes Review:** no Critical; only the approved numbers changed in combat data, and no test was weakened. Important (fixed): a stale Decapitate number in UI-REVIEW, and the tool's default sweep included the fixture class (now only offered classes). Minor (fixed): BACKLOG and the plan's 4.2 note.
- **Learnings:** measure before tuning: the guess (Haft Strike) was wrong, the measurement found Pulse. Container builds are not in the gates, so a missing data path went unnoticed for weeks.
- **Next Recommended Slice:** the Sunwarden's slice 1 (running in its own worktree), then its slice 3 and icons.

## 2026-12-13 — Class kits Phase 3, Sunwarden slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/sunwarden-core` (built in the worktree `/home/kskel/pitborn-sunwarden` while the Nightblade finished, then moved onto the balance slice)
- **Base / PR:** `auto/balance-pass-1` (#227), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Sunwarden, the first class on the faster recipe, after one round of kit questions (the user's eight decisions).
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
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Sunwarden (faster recipe: one slice).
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

## 2026-12-14 — Class kits Phase 3, Necromancer slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/necromancer-core` (worktree `/home/kskel/pitborn-sunwarden`; built on #238, moved onto #240 before commit)
- **Base / PR:** `auto/join-loading` (#240), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Necromancer, after its kit scan (no engine mechanics missing) and the user's four decisions. Built overnight without questions; choices are proposed defaults in BACKLOG.
- **Changes:** `necromancer.toml` (21 abilities, Break Free, both passives, the Ghoul, health 30,000, dispel types per decision); Grave Wardens' guard mark (purging it ends the guard); bot conditions `SummonsAtLeast`, `SummonNearTarget`, `TargetPurgeable`; 28 behaviour tests, a data test, bot condition tests, a headless scenario and a proof against the Sunwarden; the class playable; rules version 43; golden hash re-pinned (the new kit moved spell indices); wire-layout tests read spell bytes as varints (the encoding was already a varint).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1621 Rust, Python, node, Vitest; headless winner 0, the scenarios and the bot proofs; server smoke; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): the guard order's Magic dispel did nothing (no aura on the ally). Minor (fixed): Phylactery usable while stunned only; Rend the Ward's bot rule needs a purgeable target (used 29 times in the 1v1 proof); Carrion Bloom's range listed. 12 abilities and the Ghoul checked against the kit at 300 per 1%.
- **Learnings:** an ability's dispel type is meaningless unless it leaves an aura; the dispel test now fails on that.
- **Next Recommended Slice:** the Necromancer's slice 3 (looks, tooltips, guide, docs) and its icons; the Sunwarden's icons.

## 2026-12-14 — Class kits Phase 3, Necromancer slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/necromancer-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/necromancer-core` (#241), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Necromancer (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 21 abilities and a `units` table (the Ghoul's claw arc, rise burst and eyes on the placeholder body, validated at load); clip mapping, empty-handed; a claw-refreshed Hollow Brand flares small; the Mantle draws eaten Ghouls flying in; nine placeholders, a tooltip snapshot; the guide checked against data; a test that a Necromancer aura look never matches another class's in colour and motion; kit file, ADRs 0121 and 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1629 Rust, 856 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B). Important (fixed): the new unit checks untested; Soulwither and Choir read like the Nightblade's Hollow Rend and Hiltfall. Minor (fixed): palette slips, two tooltip wordings, Ghoul eyes drawn after real auras. 12 numbers checked against data.
- **Learnings:** a look test across classes found older look-alike pairs; each new class should run it.
- **Next Recommended Slice:** the PlagueDoctor's slice 1 (running in `/home/kskel/pitborn-plague`); the Sunwarden's and the Necromancer's icons.

## 2026-12-14 — Class kits Phase 3, PlagueDoctor slice 1: data, behaviour tests, bot, and caster bot policy
- **Branch / Commit:** `auto/plaguedoctor-core` (worktree `/home/kskel/pitborn-plague`, in parallel with the Necromancer's slice 3)
- **Base / PR:** `auto/necromancer-core` (#241), stacked beside #242; PR #243
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the PlagueDoctor; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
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
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Riftcaller; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `riftcaller.toml` (22 abilities, Restless Space, Brimming); zones `per_side` caps (checked on restore); `except_ability` on damage bonuses; a unit's own damage never breaks its controls or takes its damage bonuses (ADRs 0118, 0103); anchor kind 0 is now the Riftcaller's Tear (fixtures look up `test_tear` by name); four Tear bot conditions; `bots/riftcaller.toml` (spenders wait for a control or distance; Rift Bolt is the filler); 34 behaviour tests, a scenario, a proof against the Sunwarden and the default class; rules version 45; golden hash re-pinned (spell indices moved; the shared kit's spells now take two bytes, so protocol tests build their expected bytes from the encoder).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1704 Rust, 856 Vitest, headless winner 0 with every scenario and proof, smoke 1138 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Important (fixed): Brimming's self-damage broke controls on the Riftcaller; the bot list put Rift Bolt above every spender. Minor (fixed): the 75% stack claim (needs two Riftcallers), six missing tests, each side's cap checked, Seamrend raising Brimming's burn, a misnamed test. Then a breakdown found the bot casting beside a free melee (Chainbite, Severed Word): fixed in the bot list.
- **Learnings:** for a caster, measure completed casts against interrupts before reading a win rate; a 1.5 s cast next to a melee with an interrupt almost never lands.
- **Next Recommended Slice:** the Riftcaller's slice 3 (looks, tooltips, docs); caster-versus-melee balance for the user.

## 2026-12-14 — Class kits Phase 3, Riftcaller slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/riftcaller-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/riftcaller-core` (#245), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Riftcaller (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 22 abilities and Brimming (cold white-blue rifts, ember and amber fire); an `[anchors]` table for Tears validated at load (side-coloured edge, sparks every viewer sees, Seam Collapse's glyph); streaks and ribbons for movement; Flux notch at 80 and the Sunwarden's Zeal notch at 60; the cross-class look test covers the Riftcaller; 11 placeholders (Rust and TS), a tooltip snapshot, the guide rewritten and checked; anchor-only ground spells hide their area line; dispel facts per effect (Interstice, Slagburn); kit file, ADRs 0108, 0117, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1715 Rust, 862 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked against data; Tears leak nothing about hidden owners. Minor (fixed): Score the Air's "1 ally within 1 m", an untested Zeal notch, Interstice's merged dispel fact, a speed zone printing "slower", Pare Away's wording.
- **Learnings:** the loader's required area on ground spells leaks into tooltips; facts should follow what the ability does, not what the loader needs.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (running in `/home/kskel/pitborn-plague`); then a join of the PlagueDoctor's slice 3 into this line.

## 2026-12-14 — Class kits Phase 3, PlagueDoctor slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/plaguedoctor-visuals` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/join-necro-plague` (#244), stacked beside #245
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the PlagueDoctor (faster recipe: one slice).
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
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Bloodbinder; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `bloodbinder.toml` (23 abilities, Break Free, Lifeprice, Bled Thin); Lifeblood school; a health-cost heal never lands on its caster and its zone gives the caster no place; bot conditions `HasBond`, `LacksBond`, `PartnerBeyond`; Threadwalk aims at the partner; a killing health cost makes an ability unusable to bots; `close_in` on a bot rule (the bot closes to that ability's range while it is ready; a standing cast waits meanwhile); `bots/bloodbinder.toml`; 31 behaviour tests, a scenario, a proof against the Necromancer; rules version 46; golden hash re-pinned (spell indices moved).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1763 Rust, 865 Vitest, headless winner 0 with every scenario and proof, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Engine and data right (14 amounts checked). Important (fixed): the bot spent health for Blood with no ally to heal; Vertigo Bloom broke on its own bleeds; Heartseize never reached a caster from 24 m (`close_in`). Minor (fixed): the Swoon hold starved Vein Hook, comments and protocol wording.
- **Learnings:** a caster bot's standing range must give way when a short-range control is ready; `close_in` does that per rule.
- **Next Recommended Slice:** the Bloodbinder's slice 3; the Wildkeeper's slice 1 (in review fixes).

## 2026-12-14 — Class kits Phase 3, Bloodbinder slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/bloodbinder-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/bloodbinder-core` (#249), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Bloodbinder (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 23 abilities (crimson, garnet, bone-white); a pulse along links when health moves; a `[costs]` table validated at load (a self-bleed for health-cost spells, none under Ichor Carapace); Quickened Pulse kept apart from Chain Haul; Blood bar in garnet with a notch at 10; nine placeholders (Rust, TS, ABILITIES), health costs listed first, a tooltip snapshot, the guide rewritten and checked; kit file, ADRs 0108, 0113, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1772 Rust, 870 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked against data; no hidden information leaked by the cost bleed. Minor (fixed): Vein Hook listed as a health cost, the pulse direction wording, the Blood bar matching a low health bar, an ADR overstatement; the Carapace timing edge recorded.
- **Learnings:** check a new resource bar's colours against the health bar's low state, not only against other classes.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (review fixes), then a join, the Wildkeeper's slice 3 and the Tidesinger.

## 2026-12-14 — Class kits Phase 3, Tidesinger slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/tidesinger-core` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/bloodbinder-visuals` (#250), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Tidesinger; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
- **Changes:** `tidesinger.toml` (22 abilities, Call and Response); bot conditions `OnBeat` and `TargetDrAllows` (reads diminishing returns for the rule's control; refused on an ability without control); `bots/tidesinger.toml` (beat weave, timed casts into a control or from distance, heals during its own sleep, Saltmouth only on a cast, Sink Beneath below 25%); 32 behaviour tests, a scenario, a proof against the Necromancer; rules version 47; golden hash re-pinned (spell indices moved, no rule changed).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1808 Rust, 870 Vitest, headless winner 0 with every scenario and proof, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. Data right (12 numbers). Important (fixed): Shoalsleep cast into full diminishing returns (45 starts a 2v2 match, now 15); the Sink Beneath test did not prove the decay pause. Minor (fixed): heals skipped during its own sleep, Saltmouth on melee, tests at exactly 30% and Floodtide's cap.
- **Learnings:** without dampening or a tiebreak, two healers draw at the limit every time; a balance table needs a draws column.
- **Next Recommended Slice:** the Tidesinger's slice 3; then join the Wildkeeper.

## 2026-12-14 — Class kits Phase 3, Tidesinger slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/tidesinger-visuals` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/tidesinger-core` (#251), stacked
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Tidesinger (faster recipe: one slice).
- **Changes:** `visuals.toml` looks for 22 abilities (sea colours; four motions changed to pass the look-alike test); cast-time ground footprints from each timed cast's area for any class (side-coloured, hidden casters show nothing, a hidden target's strip follows the caster's facing); a beat ring everyone sees (`tempo.beat`, validated); Cadence bar in cerulean with a notch at 10; seven placeholders, a snapshot, the guide rewritten and checked; kit file, ADRs 0102, 0108, 0121, 0127, ABILITIES, ART-PRODUCTION, UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1817 Rust, 875 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass (Lane B): no Critical or Important findings; 12 numbers checked; the footprints and the beat ring leak nothing. Minor (fixed): a hidden target's strip pointed at the origin; an ADR list missed Shoalsleep Air.
- **Learnings:** cast footprints are a cheap counterplay aid every class gets from data; check what hidden units' zeroed positions do to any aimed visual.
- **Next Recommended Slice:** the Wildkeeper's slice 1 (review fixes), its join and slice 3; then Phase 4.

## 2026-12-14 — Class kits Phase 3, Wildkeeper slice 1: data, behaviour tests and bot
- **Branch / Commit:** `auto/wildkeeper-core` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/riftcaller-core` (#245), stacked beside #247–#252
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps a–c for the Wildkeeper; its kit questions answered with the scan's recommendations while the user slept (BACKLOG).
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
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 4.1.
- **Changes:** `custom_only` on `test.toml`; offered classes read from data (outside custom lobbies: playable, not a fixture, not custom-only); the door refuses the test kit in queue, challenge and answer requests (`class_custom_only`) and for a party member holding it (`party_class_custom_only`), and `door_seat` seats the Gladiator as a backstop; link matches seat the Gladiator; the hub refuses `Hello.class` and `SetClass` for a class it does not offer (`ClassNotOffered`, final); the page offers the test kit only in the custom lobby, turns a saved test choice into the Gladiator, and sends the held class on reconnect; bots and the balance tool use real classes only; protocol version 44; ADR 0095 amended, ADRs 0097 and 0128 noted, PROTOCOL, BOTS, ABILITIES, BALANCE, BROWSER scenario 80.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1855 Rust, 878 Vitest, headless winner 0 with all nine class proofs, smoke 1136 hash checks, 0 mismatches, 17/17 rejoins, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass: no Critical or Important findings; no path puts the test kit into a queued, ranked or challenge match; a stale saved class cannot loop disconnects. Minor (fixed): link matches seated the test kit, the party refusal blamed the leader, three missing tests, the reconnect sent the wrong class.
- **Learnings:** keep one server-side backstop (seat a default) behind every request-time refusal, so a path nobody thought of still cannot carry a retired class into a match.
- **Next Recommended Slice:** the Wildkeeper's slice 3 (running), then 4.2 across all nine classes, then 4.3.

## 2026-12-15 — Class kits Phase 4.2: balance tooling for all nine classes
- **Branch / Commit:** `auto/balance-all-classes` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/retire-test-kit` (#257), stacked
- **Lane:** A
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) slice 4.2. No balance changes.
- **Changes:** `balance` runs pairs on one thread per core with results in order (`--jobs`; identical to one thread); every cross-class pair from both sides (`--one-side` keeps the old); `balance_report.rs`: per-class summaries per format (win and draw rates, length, damage and healing per second, control dealt and taken counted once when controls overlap), 1v1 and 2v2 matrices `W-L-D (win%)`, a sides table; `--out` Markdown, `--csv`; docs/BALANCE.md, docs/DEVELOPMENT.md; the first full report `docs/balance/2026-12-15-all-classes.md` and hand-written notes `docs/balance/2026-12-15-notes.md`.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1862 Rust, 878 Vitest, headless winner 0, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass: determinism and aggregations verified by recomputation for five classes; no data or bot file changed. Important (fixed): a report claim that the melee classes lead 2v2 (the Nightblade and the Necromancer do). Minor (fixed): notes could be overwritten, the printed build profile, win% definitions, overlapping control counted twice, worker panics, a stronger report test.
- **Learnings:** a side-bias check needs many seeds: 10-21 at seeds 1–8 became 131-117 at 1–64.
- **Next Recommended Slice:** the Wildkeeper's slice 3 (fixing review findings), then 4.3.

## 2026-12-15 — Class kits Phase 3, Wildkeeper slice 3: looks, tooltips, guide and docs
- **Branch / Commit:** `auto/wildkeeper-visuals` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/join-wildkeeper` (#254), stacked beside #257 and #258
- **Lane:** B
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 steps e, f and g for the Wildkeeper (faster recipe: one slice).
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

## 2026-12-16 — Class kits Phase 3, Sunwarden step d: icons
- **Branch / Commit:** `auto/sunwarden-icons`
- **Base / PR:** `auto/hub-summons` (#269), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Sunwarden (slice 2 of the faster recipe), its last step.
- **Changes:** 26 icons (22 abilities, the forge hammer, White Heat, Sun Tithe, the emblem): 13 painted with `agy` on 2026-12-14 before the quota ran out, 13 made by the user in the Gemini web app on 2026-12-15 from the same prompts and references, Gemini's auto-named files matched to abilities by content, Sun Tithe regenerated once from a tightened prompt; 52 WebPs, provenance with hashes, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Sunwarden's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base auto/hub-summons` exit 0 (1894 Rust, 896 Vitest, headless, WASM clippy; smoke and web build not selected for an asset change); `./scripts/build-web.sh` pass (315 resources; the Sunwarden WebPs are in `dist/assets`).
- **Fresh-Eyes Review:** the orchestrator checked the contact sheet: all 26 icons sit on their abilities; weaker spots (Chainsweep faint at 40 px, Searbrand near a symmetric star, White Heat reading as an ingot, Chainbite's jaws closing round, Shackle Wrap's rust-red chain, Rescue Chain's gold chain, Hobbling Chain and Chain Haul busy at 40 px) are listed for the user's review, not regenerated.
- **Next Recommended Slice:** the next class's icons: the Necromancer's (24), whose masters don't exist yet.

## 2026-12-16 — Class kits Phase 3, Necromancer step d: icons
- **Branch / Commit:** `auto/necromancer-icons`
- **Base / PR:** `auto/hub-fixes` (#271), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Necromancer (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Pallid Bolt, the passives Ledger of Souls and The Hollow Host, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each) through the Meshy API from prompts in the brief's template with the same three style references, at the user's request; the four test icons through the local Meshy MCP server's tool (after earlier rounds through the hosted server came back as cut-outs and were dropped) and the other 20 by a batch script; Dread Visitation (first a hooded figure) and Rend the Ward (first a cracked egg) remade once from tightened prompts; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list and a dated line for Meshy as another icon source, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Necromancer's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base origin/auto/hub-fixes` exit 0 (1901 Rust, 898 Vitest, WASM clippy; smoke not selected, no sim change); `./scripts/build-web.sh` pass (315 resources); `scripts/prepare_icons.py --check` finds all 24 Necromancer masters (it exits 1 in this worktree only for the other classes' masters, which live in the main checkout).
- **Fresh-Eyes Review:** one pass, nothing blocking; all addressed. Hashes, task ids (checked against Meshy's task list) and file counts confirmed, no secret in the diff; the four tests' several rounds and kept task ids recorded and "first takes" corrected to 18; the user's approval of the spend recorded; two look-alike pairs (Soulwither and Ossuary Mantle; Clutching Dead and Unleash the Starved) and two subject notes (Pallid Bolt's back end like a hilt; Dread Visitation like an empty hanging robe) added to UI-REVIEW.
- **Next Recommended Slice:** the next class's icons, the PlagueDoctor's first.

## 2026-12-17 — Class kits Phase 3, Tidesinger step d: icons
- **Branch / Commit:** `auto/tidesinger-icons`
- **Base / PR:** `main` (this entry sits before the PlagueDoctor's only so the four class icon PRs touch different lines)
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Tidesinger, its last step.
- **Changes:** 24 icons (22 abilities with Saltlash, the passive Call and Response, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 100 in all for 25 images) through the Meshy MCP server from prompts in the brief's template with the same three style references, at the user's request; Hollow of the Wave (first a round end-on spiral that read as a circle) remade once from a tightened prompt as a long low wave curling over to the right; none refused; 48 WebPs, provenance with hashes and task ids, a pending UI review entry, the kit file's Status, ADR 0120's class line and the Tidesinger's class box checked.
- **Checks Observed:** `prepare_icons.py --check` on the 24 Tidesinger ids: all present (the full `--check` exits 1 in this worktree only for the other classes' masters, which live in the main checkout); `test_prepare_icons.py` 10 tests OK (2 image tests skipped without Pillow, all 10 OK under uv with Pillow 12.3.0 and NumPy 2.2.6); all Python unit tests 70 OK (2 skipped); `npm test` 88 node tests and 898 Vitest tests passed. Rust tests and `build-web.sh` not run (no data, code or web change).
- **Next Recommended Slice:** the user's review of the Bloodbinder's and Tidesinger's icons.

## 2026-12-16 — Class kits Phase 3, PlagueDoctor step d: icons
- **Branch / Commit:** `auto/plaguedoctor-icons`
- **Base / PR:** `auto/necromancer-icons` (#272), stacked
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the PlagueDoctor (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Bile Needle, the passives Catching Fever and Virulent Load, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each) through the Meshy API from prompts in the brief's template with the same three style references, at the user's request, by the Necromancer's batch script; Lye Wash (first a cream and tan pane that read like cheese) remade once from a tightened prompt as a kite shield of bright gold light; the emblem's faint signature-like scribble painted out by a blur of one small box; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the PlagueDoctor's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `run-critics.sh --auto --base origin/auto/necromancer-icons` exit 0 (1901 Rust, 898 Vitest, WASM clippy; smoke not selected, no sim change); `./scripts/build-web.sh` pass (315 resources); `prepare_icons.py --check` on the 24 PlagueDoctor ids: all present.
- **Fresh-Eyes Review:** one pass, nothing blocking; all addressed. Hashes (masters and both rejected files), task ids, quoted prompts and the retouch box confirmed, the WebPs rebuilt byte-identical, no secret; Virulent Load's drain grate (a ring), Quicksilver Tonic and Quarantine Shroud's cut grip added to the review lists; ADR 0120's stale "has none yet" for the PlagueDoctor's emblem fixed; the BACKLOG names all four classes still waiting.
- **Next Recommended Slice:** the remaining four classes' icons (Riftcaller, Wildkeeper, Bloodbinder, Tidesinger), waiting on an image source (the free Gemini quota from 2026-12-19, or more Meshy credits once the user has judged a Meshy armor trial).

## 2026-12-17 — Class kits Phase 3, Riftcaller step d: icons
- **Branch / Commit:** `auto/riftcaller-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Riftcaller (slice 2 of the faster recipe), its last step.
- **Changes:** 25 icons (22 abilities with Rift Bolt, the passives Restless Space and Brimming, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 100 in all) through the Meshy MCP server from the prompts in the brief's template with the same three style references, at the user's request; all first takes, none remade; 50 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Riftcaller's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `python3 -m unittest discover -s tests/unit -p 'test_*.py'` OK (70 tests, 2 skipped without Pillow); `test_prepare_icons.py` under uv with Pillow and NumPy OK (10 tests); `npm test` pass (node unit tests and 898 Vitest); `prepare_icons.py --check` on the 25 Riftcaller ids: all present. No Rust, WASM or web build run (no code changed).
- **Next Recommended Slice:** the Wildkeeper's icons.

## 2026-12-17 — Class kits Phase 3, Bloodbinder step d: icons
- **Branch / Commit:** `auto/bloodbinder-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Bloodbinder, its last step.
- **Changes:** 26 icons (23 abilities with Vein Hook, the passives Lifeprice and Bled Thin, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 104 in all) through the Meshy MCP server from prompts in the brief's template with the same three style references, at the user's request; all first takes, none refused; 52 WebPs, provenance with hashes and task ids, a pending UI review entry, the kit file's Status, ADR 0120's class line and the Bloodbinder's class box checked.
- **Checks Observed:** `prepare_icons.py --check` on the 26 Bloodbinder ids: all present (the full `--check` exits 1 in this worktree only for the other classes' masters, which live in the main checkout); `test_prepare_icons.py` 10 tests OK (2 image tests skipped without Pillow, all 10 OK under uv with Pillow 12.3.0 and NumPy 2.2.6); all Python unit tests 70 OK (2 skipped); `npm test` 88 node tests and 898 Vitest tests passed. Rust tests and `build-web.sh` not run (no data, code or web change).
- **Next Recommended Slice:** the Tidesinger's icons.

## 2026-12-17 — Class kits Phase 3, Wildkeeper step d: icons
- **Branch / Commit:** `auto/wildkeeper-icons`
- **Base / PR:** `main`
- **Lane:** B (icons pending human review)
- **Task:** [CLASS-KITS-PLAN.md](../CLASS-KITS-PLAN.md) Phase 3 step d for the Wildkeeper (slice 2 of the faster recipe), its last step.
- **Changes:** 24 icons (21 abilities with Briarcut, the passives The Rootbound Hound and Through the Hound, the emblem), all made with Meshy's image-to-image (`nano-banana-2-1`, 4 credits each, 104 for 26 images) through the Meshy MCP server from the prompts in the brief's template with the same three style references, at the user's request; Trade Ground (first a spiral near a yin-yang) and Stand Over (first with tan legs under a gold light) remade once from tightened prompts; 48 WebPs, provenance with hashes and Meshy task ids, ADR 0120's class list, a UI-REVIEW entry, the kit file's Status and header, the plan's step d note and the Wildkeeper's per-class box ticked (a–g done), the BACKLOG icon note.
- **Checks Observed:** `python3 -m unittest discover -s tests/unit -p 'test_*.py'` OK (70 tests, 2 skipped without Pillow); `test_prepare_icons.py` under uv with Pillow and NumPy OK (10 tests); `npm test` pass (node unit tests and 898 Vitest); `prepare_icons.py --check` on the 24 Wildkeeper ids: all present. No Rust, WASM or web build run (no code changed).
- **Next Recommended Slice:** the Bloodbinder's and Tidesinger's icons (in progress elsewhere).
