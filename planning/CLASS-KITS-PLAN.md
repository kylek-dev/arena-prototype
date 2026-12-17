# Plan: missing mechanics, then the nine class kits

Written 2026-12-12 for an autonomous run. Assumes no memory of earlier
sessions. The design is settled in [ADR 0091](../docs/decisions/0091-class-kits-and-tunable-combat-data.md)
and [docs/classes/](../docs/classes/TEMPLATE.md); this plan says how to build
it, in what order, and how each step is proven.

## Goal

Every one of the nine classes in `docs/classes/` is playable in a match:
its full kit works in the authoritative simulation, bots can play it, and
in the browser it has painted icons, spell visuals, tooltips generated
from data, and an in-game class guide that explains how the class works.
All numbers are tunable data (ADR 0091).

Done means every box in "Slices" is checked, every Lane B slice has a
`pending human review` entry in `docs/UI-REVIEW.md`, and the class files
say which parts are implemented.

## Rules for the run

- **Binding:** [AGENTS.md](../AGENTS.md) and the iteration loop
  [.agents/skills/iterate-game/SKILL.md](../.agents/skills/iterate-game/SKILL.md).
  One bounded slice per iteration, on its own `auto/<slug>` branch stacked
  on the previous slice's branch (the first starts from `main`, which has
  the design docs since PR #175). Push and open a PR per slice; never merge;
  never push to `main`. Check the current branch before every commit and
  push with an explicit branch name (`git push origin <branch>`).
- **Order:** slices run in the order below. A slice starts only when the
  slices it depends on are done. Check its box here and in
  `planning/BACKLOG.md`, and log it in `planning/ITERATION-LOG.md`.
- **Lanes:** Lane A (sim, protocol, server, bots, TS domain) is proven by
  the gates. Lane B (rendering, HUD look, icons, visual effects, feel) is
  built, gated, and recorded as `pending human review`; never claim a
  browser pass. Do not run Playwright.
- **Gates for every slice** (sequentially, one executor, each through
  `scripts/with-lock.sh`): `./scripts/check.sh`
  (needs Docker or `ARENA_TEST_DATABASE_URL`; skipped account tests are not
  a pass), `cargo run -p arena-headless --locked`, `./scripts/server-smoke.sh`,
  `npm run build`, both WASM Clippy variants and `./scripts/build-web.sh`
  ([docs/BROWSER.md](../docs/BROWSER.md)). The loop's `run-critics.sh --auto`
  runs them. Report observed counts.
- **Tunable data, always:** no new balance constants in Rust or TypeScript.
  Tests use fixture data or read values from data, so retuning never breaks
  them (ADR 0091 and the Tuning section of the template).
- **Original IP:** no names, data or art from other games. Icons and VFX are
  original; record AI asset provenance in [assets/README.md](../assets/README.md).
- **Stop and ask the user** (write the question in `planning/BACKLOG.md`
  under the Playtest Inbox, mark the slice blocked, and continue with the
  next independent slice) when a slice needs: a design change to a kit, a
  new paid service, deleting the user's work, or a choice listed under
  "Decisions the run may not make".

### How to use subagents

- **Orchestrator** (the goal session): picks the next slice, writes the
  brief, reviews results, runs the gates itself, commits, pushes, logs.
- **One implementer subagent per slice**, briefed with: the slice text
  below, the files it names, the relevant class files and the rules above.
  The implementer does not commit or push.
- **Fresh-eyes reviewer** (read-only, fresh context) before every commit,
  per the loop's review rubric.
- **At most one subagent that builds or edits code at any time.**
  Subagents running in parallel are read-only (research, review) or write
  only their own new files (one class's data file, one class's icons), and
  never run Cargo, npm, Docker, servers, Blender or other renders. Code
  slices run one at a time in the main working tree; no parallel code work
  in worktrees (separate build folders double disk and memory, and shared
  files like `arena.rs` and the protocol would conflict at merge).
- **Every heavy command runs through `scripts/with-lock.sh`**, which takes
  one machine-wide lock so a second caller waits instead of clashing:
  `./scripts/check.sh`, `cargo` builds, tests and Clippy, `npm run build`,
  `./scripts/build-web.sh`, `./scripts/server-smoke.sh`,
  `cargo run -p arena-headless`, the loop's `run-critics.sh`, headless
  Blender and any render. Example:
  `scripts/with-lock.sh -- ./scripts/check.sh`. Nested calls pass through.
- **Memory:** headless Blender, `arena-proclab` stills and other renders
  also take a memory cap and a timeout, one at a time, e.g.
  `scripts/with-lock.sh --mem 8G --timeout 900 -- blender -b ...`. WSL has
  crashed from runaway renders before.
- **Live Blender:** only the orchestrator, or one subagent it names, uses
  the live Blender connector at a time; nobody else touches it.
- **Git:** only the orchestrator stages, commits, pushes and opens PRs.
- **Paid tools:** Meshy and any other paid call need the user's approval
  first (see "Stop and ask").
- **Icons:** generated with `scripts/gen-image.sh` (Gemini through the
  Antigravity CLI, on the user's subscription; authorised for this plan).
  The script holds its own lock, so calls queue. Generate one class at a
  time; on failure, retry once, then log it and move on. The script takes
  the newest image in Antigravity's folders, so the user should not use
  Antigravity by hand while icons are being generated: say so in the log
  before a batch starts.

## What exists today (2026-12-12)

Facts the slices build on, with places to read:

- **Spells** are the abilities of the data files (the PlagueDoctor's
  4-spell kit, the effect test spells on the `test` class, the mechanic
  fixtures on `test_melee`, and since slice 1.5 the shared Break Free).
  Since slice 0.5 ([ADR 0095](../docs/decisions/0095-classes-and-per-player-kits.md))
  every fighter has a class (`Combatant.class`, on the wire and in the state
  hash) and casts only from its class's kit (`NotInKit` otherwise); the
  `test` class includes the PlagueDoctor kit by reference and is the default
  for a seat given no class. The server decides each seat's class when it
  issues tickets (`Holder.class`, signed `Claims.classes`; `/dev/match?classes=`),
  `arena-headless --classes TEAM0,TEAM1` plays two classes, and the eight
  other classes have header data only (`playable = false`). Since slice 0.2 their numbers,
  health, resources and the global rules are data in `assets/data`
  (`plaguedoctor.toml`, `test.toml`, `combat.toml`), embedded and validated by
  `crates/arena-sim/src/data.rs` (ADR 0092); `crates/arena-sim/Abilities_example.toml`
  is unused.
- **One spell list since slice 0.3** ([ADR 0093](../docs/decisions/0093-one-spell-list.md)):
  `SpellId` is a `u16` index into the data (class files in order, then their
  abilities), named in code by data id (`SpellId::named("rift_bolt")`); the
  wire sends that index (`WireSpell`) and `Welcome.data`. The page reads
  `web/src/generated/spells.js` (+ `.d.ts`), generated from the data by
  `crates/arena-sim/tests/spell_tables.rs` (stale files fail the test;
  regenerate with `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`).
  The 7 hand copies (`spells.rs`, `WireSpell`, `spell_key_str`, `casting.ts`,
  `CAST_CODES`, `catalog.ts`, `action-bars/model.ts`) are gone; tooltip
  numbers are filled into templates from the table. Still keyed on the old
  four-spell kit by name: the bots' policy and telemetry (Phase 3c), the
  client's hit/heal feedback guess (slice 0.6) and the symbols, icons and
  tooltip templates in `catalog.ts` (slices 2.1 and 2.2).
- **Limits:** no spell-count limit below `MAX_SPELLS` (1024): cooldowns are
  lists of any length on the wire and a `Vec` per fighter;
  since slice 0.4 ([ADR 0094](../docs/decisions/0094-health-at-scale.md))
  health and amounts are u32 everywhere (sim, wire varints, delta, JS
  validation), each class's `health_pool` is 30,000 (proposed, user to
  tune; read by `arena::max_health(class)`), spell amounts are scaled ×300, and
  a fighter carries every resource of its class (at most 4, `Resources`);
  data amounts are capped at 4,000,000; interrupt lockout is one global lock, no schools.
- **Wired in slice 1.1** ([ADR 0098](../docs/decisions/0098-diminishing-returns-conditions-and-passives.md),
  rules 13, protocol 20): diminishing returns per target and DR kind
  (`arena_sim::diminishing`; steps, window and the control-to-kind mapping in
  `combat.toml`; in the state hash and on the wire; `ControlResisted` when
  immune), spell conditions on real auras (`conditions` cast gates,
  `Conditional` effects with per-branch amounts, count-scaled `scale`), class
  `[[passives]]` (spell and category damage, cast while moving, GCD; the
  other passive modifiers wait for their slices), and the crit and
  resilience switches (off; deterministic rolls from `Arena::seed`, which the
  server does not set yet). `effects::apply_spell_effects` is removed.
  `arena-headless` with no arguments also runs a DR and conditional-spell
  scenario on test fixtures (`test_verdict`, `test_mercy`, `test_tend`).
- **Wired in slice 1.2** ([ADR 0099](../docs/decisions/0099-melee-auto-attacks.md),
  rules 14, protocol 21): melee auto attacks (`auto_attacks.rs`, arena
  phase 4): a class with a weapon swings on its own at the enemy it is
  engaged with (last cast at or swung at), else the nearest in melee reach
  and sight under no incapacitate (never breaking its team's controls by
  itself), at its data swing time and damage, granting its
  `OnSwing` resources; casting, disarms and lost control stop swings,
  silences and moving do not. The swing timer is per fighter, hashed and on
  the wire (`MASK_SWING` in deltas). Abilities are weapon blows by their
  data `weapon` tag (`haft_strike` tagged), not by Physical damage. The
  `test_melee` class (`fixture = true`: hidden from the picker and bots)
  plays them until the melee kits; bots with a weapon close to melee reach,
  and `arena-headless` with no arguments also runs a melee scenario.
- **Wired in slice 1.3a** ([ADR 0100](../docs/decisions/0100-area-shapes-caps-and-friendly-rules.md),
  rules 15, protocol 22 for a 32 KiB server frame): an ability's `area` (`arena_sim::area`;
  around the caster or the target, cone and line aimed by facing or at the
  target, chain) applies its effects to each unit picked: living units of
  the affected side meeting the area's `filters`, inside the shape and in
  sight of its centre, the target first, then nearest (or `LowestHealth`),
  ties by actor, cut at `max_targets`. Validation caps `max_targets` by
  `area_caps` for what the ability does and needs
  `area_caps.min_damage_cooldown_ms` (15 s, proposed) on area damage. The
  `FriendlyNotSelf` target type. Kits hold at most 33 abilities
  (`MAX_KIT_ABILITIES`); the server never sends a frame over the limit
  (`frames_oversized_total`). The area test spells are on the
  `test_melee` fixture class; `arena-headless` with no arguments also runs
  an area scenario. `area_radius` is gone (replaced by `area`); the
  passive `BecomeAoE` is still unused.
- **Wired in slice 1.3b** ([ADR 0101](../docs/decisions/0101-ground-point-targeting.md),
  rules 16, protocol 23): ground-point targeting. A `Ground` ability (with
  an `AtPoint` area) is cast at a point on the floor (`CastAction::CastAt`,
  `WireAction::CastAt` with a `WirePoint` in millimetres); the server checks
  range to the point, that it is open floor (`Layout::walkable`, else
  `InvalidPoint`) and sight to it, at the start and again at the end of a
  timed cast; the area picks units around the point with 1.3a's caps and
  filters. The point is in the state hash and on the wire for active and
  held casts. The client aims with a reticle the size of the area (gold or
  ember by the local check), confirms with a click or the key again and
  cancels with a right click or Escape; a setting casts at the cursor at
  once. Tooltips read "Ground target, radius X m" from the data. The
  ground test spells are on the `test_melee` fixture class;
  `arena-headless` with no arguments also runs a ground scenario.
- **Wired in slice 1.3c** ([ADR 0102](../docs/decisions/0102-telegraphs-and-ground-zones.md),
  rules 17, protocol 24): telegraphs and ground zones. An area's
  `delay_ms` makes it act that long after landing, on the units inside it
  then (`warn_ms` marks a warning phase); its `zone` makes it stay, a
  circle with `Nearest` or `FirstIn` slots (the area's cap) and rules on
  `Tick`, `Inside` (auras held inside, lingering or not), `Enter`,
  `FirstEnter`, `Leave` and `End`, each for one side. Areas are fixed where
  they land, one per spell per caster (a new cast replaces it), outlive
  their caster, and live in the caster's state (`Combatant.areas`, at most
  4, hashed, on the wire behind `MASK_AREAS`); `AreaResolved` marks a
  telegraph acting. Kits hold at most 4 telegraphed or zone abilities and
  8 effects per ability. The client draws a decal per area (ember for
  enemies, teal for allies; telegraph, warning and zone looks; pending
  human review). The zone test spells are on the `test_melee` fixture
  class; `arena-headless` with no arguments also runs a zone scenario.
- **Wired in slice 1.4** ([ADR 0103](../docs/decisions/0103-shields-and-modifiers.md),
  rules 18, protocol 25): shields and modifiers. `Shield` auras hold an
  amount (`Aura.amount`, hashed, on the wire), optionally scaled, stack
  additively to `shields.max_absorb_percent` of maximum health, drain in
  `shields.consume_order` (`Oldest`) before health with an `Absorbed` per
  shield, and fire `on_depleted` or `on_removed` triggers (to caster or
  bearer; expiry fires nothing); `RemoveShields` strips them (`Dispelled`).
  `HealingTaken` (healing reduction, not stacking), `RefreshAura`,
  `HealingDone` auras and passives scaled by missing health, and `category`
  / `except_caster` filters on damage modifiers. One documented pipeline:
  done mods → taken mods → crit/resilience → shields → health; healing done
  → healing taken; healing limits in `modifier_limits`. Health bars draw an
  absorb band and floating text says "Absorbed" (pending human review). The
  shield test spells are on the `test_melee` fixture class;
  `arena-headless` with no arguments also runs a shield scenario.
- **Wired in slice 1.5** ([ADR 0104](../docs/decisions/0104-immunity-break-free-and-parry.md),
  rules 19, protocol 26): immunity, removal, Break Free and parry.
  `Immunity` auras make their bearer immune to damage, one damage
  category, new harmful effects from enemies (debuffs, interrupts, strips),
  crowd control, or roots and slows, with optional rules: untargetable by
  enemies (casts refused `Untargetable`, areas and swings pass it,
  engagements drop), cannot cast or swing (`CannotAct`), cannot move or
  jump, damage over time paused, ended by a recast (`cancel_on_recast`) or
  by a hostile cast (`ends_on_hostile`, `AuraRemoval::Cancelled`). Refused
  crowd control is `ControlResisted(Immune)` and counts no DR; other
  refusals and blows that dealt nothing are `Immune` events; an area still
  picks an immune unit (it takes nothing) but never an untargetable one.
  `RemoveControls` and `RemovePeriodicDamage` take crowd control, slows and
  damage over time off (after the tick's auras land; `Dispelled`). An
  ability's `usable_while` lets it be cast while stunned, incapacitated,
  feared or silenced. `combat.toml` `[[shared_abilities]]` holds Break Free
  (instant, off the GCD, 120 s, removes stun, incapacitate and fear),
  indexed after every class's spells and closing every playable kit
  (`test`, `test_melee`, `plaguedoctor`): a deliberate change to default
  gameplay; bots press it after `BREAK_FREE_REACTION_TICKS`. `area::in_arc`,
  `in_front` and `behind` judge facing arcs in integers; a `Parry` aura
  takes enemy weapon abilities and swings from its arc (`Parried`). Test
  fixtures hold up to 48 abilities (`MAX_FIXTURE_KIT_ABILITIES`). The HUD
  says "Immune" and "Parry" in floating text and lists Break Free in the
  spellbook and on a new bar's fifth slot (pending human review). The
  immunity test spells are on the `test_melee` fixture class;
  `arena-headless` with no arguments also runs an immunity scenario.
- **Wired in slice 1.6** ([ADR 0105](../docs/decisions/0105-dispels.md),
  rules 20, protocol 27): dispels. Every aura has a dispel type in data
  (the ability's `dispel`, or an effect's own): debuffs `Magic`, `Poison`,
  `Curse`, `Bleed` or `None`, buffs `Magic` or `None`; the loader refuses
  physical or martial abilities (`weapon` or `Physical` damage) typed other
  than `None`/`Bleed` and healing reductions typed other than `None`
  (`Spell::dispels`, `dispel::dispel_type`). `Cleanse` takes a friend's
  debuffs by type, damage category, and roots and slows, crowd control by
  its type (or not, `include_control = false`), bleeds only when it names
  `Bleed`, newest first up to `max`, with `on_each` triggers (a heal or a
  gain per aura) and an optional transfer onto the caster at a percent of
  the time (original caster kept). `Purge` takes an enemy's buffs of its
  `types` by tier (shields, heals over time, buffs) and replaces
  `RemoveShields`. Test fixtures hold up to 56 abilities. The page gets
  each aura's type from the engine; tooltips name it, and the interface
  option "Colour buffs and debuffs by dispel type" (off by default) edges
  debuffs, and enemy buffs the player can purge, by type (pending human
  review). The dispel test spells are on the `test_melee` fixture class;
  `arena-headless` with no arguments also runs a dispel scenario.
- **Wired in slice 1.7** ([ADR 0106](../docs/decisions/0106-movement.md),
  rules 21, protocol 28): movement. `Knockback`, `Pull`, `Charge`, `Leap`
  and `Dash` are timed moves kept on the moved unit (`Combatant.motion`,
  `forced.rs`: stepped each tick in 200 mm `Layout::slide` pieces, stopped
  by walls and pillars however thin, a pace in data, hashed and on the
  wire); while one lasts the unit's own walking is ignored and it counts as
  moving. `Teleport` (point, forward, behind a target facing it, beside it
  at a wall, or beside a target), `TeleportTarget` and `Swap` land at once
  on open floor. `min_range_mm` refuses targets and points too close
  (`TooClose`); `EnemyOrFriendly` and `EnemyOrFriendlyNotSelf` target
  either side (Chainvault, Shadeslip); `ApplyCC { after_move = true }`
  times a root from the landing (Chain Haul). An enemy's knockback, pull, teleport or swap
  counts toward the `Displacement` DR (half, then none) and is refused by
  `Immunity { to = ["Displacement"] }`, crowd control or harmful immunity
  (`DisplacementResisted`); `blocked_by_root` and the `Rooted` refusal.
  The client's prediction replays the server's move, eases corrections
  during one, and snaps remote teleports (pending human review). Test
  fixtures hold up to 68 abilities. The movement test spells are on the
  `test_melee` fixture class; `arena-headless` with no arguments also runs
  a movement scenario.
- **Wire events** (since slice 0.6, protocol 19,
  [ADR 0096](../docs/decisions/0096-spell-aware-combat-events.md)): `Hit` and
  `Healed` carry a `Source` (`Spell`, `Periodic` pulse, `AutoAttack`,
  `Environment`); `CastInterrupted.by` names the interrupter, its spell and
  lockout; the rules emit `AuraApplied`/`AuraRefreshed`/`AuraRemoved`
  (`Expired`, `Broken`, `Replaced`), `ControlApplied`/`ControlBroken` and
  `Died` (killer and killing spell; the scoreboard counts it). `Absorbed`,
  `Dispelled` and `AuraRemoval::Dispelled` are sent for shields from slice
  1.4, and for removals with `Immune`, `Parried`, `AuraRemoval::Cancelled`
  and `ControlResisted(Immune)` from slice 1.5, and for every aura a
  purge or cleanse takes from slice 1.6; `Displaced` is sent from slice 1.7
  (with `DisplacementResisted`); `Summoned` and `Source::Environment` are on the wire but
  reserved: slice 1.10 emits them (`Source::AutoAttack` is sent from slice 1.2). The client names spells from the event (no
  damage-value guess) and draws the lightning only for direct hits of spells
  with `vfx = "lightning"` in the data (Pulse); floating combat text carries
  the spell id. Clients ignore aura, control and death events so far.
- **HUD (React, `web/src`):** action bars, spellbook, cast bars, aura icons,
  control alert, floating combat text and tooltips exist
  (`features/abilities/SpellDetails.tsx` hardcodes "mana"). No combat log,
  death recap or help screen.
- **Icons:** 4 painted (`assets/icons/spells/*-{128,256}.webp`), the rest are
  Unicode symbols. `scripts/prepare_icons.py` maps masters in the gitignored
  `assets/icons/source/` through a hard-coded dict. No manifest.
- **Visuals:** one spell visual (`lightning.rs`), one cast clip, no
  projectiles or particles, no per-spell registry.
- **Classes:** `classes.rs` has the nine roster classes plus `Test` (slice
  0.5); `specs.rs` (still keyed on the old six classes, healer specs not
  folded in) and `talents.rs` are unused stubs. The Gladiator greatsword is
  cosmetic.
- **Class choice** (slice 0.7, [ADR 0097](../docs/decisions/0097-class-choice.md)):
  a picker (`web/src/features/class-picker/`) in the Play window's Class tab,
  the custom lobby and the challenge cards; classes by role in their class
  colour with a `summary` from data, `playable = false` ones shown "In
  development". The choice is kept on the device (`arena.class.v1`), sent to
  the door (`set_class`, and `class` on queue, lobby and challenge requests),
  checked there (`unknown_class`, `class_unavailable`) and signed into the
  seat tickets. Bots pick a playable class from their seed. The action bars
  and spellbook show the player's own kit. Browser practice still plays the
  default class.
- **Bots:** `arena-headless/src/policy.rs` plays the 4-spell kit with
  hard-coded constants, skipping spells outside the fighter's kit;
  `arena-bot` delegates to it.

## Decisions the run may not make

Use the stated default, mark it "proposed" in data and docs, and list it
for the user; do not block on it:

- Diminishing-returns reset window: default 20 s from the last application.
- Per-class health pools: default 30,000 for every class until the user tunes.
- Resource tuning beyond the kit files: use the kit files' numbers.
- Team composition rules for 2v2/3v3 (role limits): none for now.
- Removing the effect test spells: keep them in a "test" class usable in
  custom matches until the user says otherwise.
- A pre-round preparation phase: decided 2026-12-12, built in slice 1.16.

Must ask (block the slice): changes to a kit's design, renaming a class,
anything that costs money, removing shipped features.

## Slices

Each slice lists its lane, what it delivers, and how it is proven. Write
a proposed ADR where a slice makes a significant choice.

### Phase 0: data and plumbing (Lane A unless noted)

- [x] **0.1 Mechanics matrix.** Done: [CLASS-MECHANICS.md](CLASS-MECHANICS.md),
  65 mechanics, all 180 kit bullets mapped. Read every class file's "New mechanics"
  section and write `planning/CLASS-MECHANICS.md`: one row per mechanic,
  the classes and abilities that need it, and the slice below that builds
  it. Add a slice to Phase 1 for anything not covered. Proof: every
  "New mechanics" bullet in all nine files maps to a row (list unmatched
  ones as zero).
- [x] **0.2 Combat data files and loader.** Done: `assets/data/`, `arena_sim::data`, ADR 0092. `assets/data/combat.toml`
  (global rules: GCD, melee reach, DR steps and window, area caps, cast
  buffer, crit/resilience), `assets/data/classes/<class>.toml` (health pool,
  resources with max/start/regen/decay/gains, auto attack, ability list,
  class colour from the roster in `docs/classes/TEMPLATE.md`, guide text) and abilities per class. Extend the
  [ABILITIES.md](../docs/ABILITIES.md) format; Serde with unknown fields
  rejected; validation per ABILITIES.md §9 plus area caps and resource
  rules; a data version (content hash) the match records. Move the current
  kit and test spells into data unchanged. Proof: loader unit tests (good
  file, each kind of bad value), the existing test suite passes on data
  with no behaviour change, `state_hash` replay tests unchanged.
- [x] **0.3 One spell list.** Done: `SpellId(u16)` from data, generated `web/src/generated/spells.js`, cooldown lists, protocol 16, ADR 0093. Spell ids come from data (stable string id,
  compact numeric index on the wire). Generate the TypeScript and JS spell
  tables at build time from the data (or serve them in the spells JSON) and
  delete the 7 hand copies. Replace u32 cooldown masks so the 32-spell
  limit is gone. Proof: a test that the generated tables match the data; a
  kit with more than 32 abilities encodes and decodes; protocol and rules
  version bumped with `web/src/domain/network.ts` and its golden test.
- [x] **0.4 Health and resources at scale.** Done: u32 health and amounts, up to 4 resources per fighter, 30,000 pools with amounts ×300 (proposed), protocol 17, ADR 0094. 32-bit health and resources
  in sim, wire, delta and JS validation; per-class pools and resource
  definitions from data (several resources per class, each with its own
  max, start, regen, decay). Proof: tests at 30,000 health with
  percentage-derived amounts; protocol bump; HUD numbers formatted (Lane B
  check of bars and floating text recorded for review).
- [x] **0.5 Classes and per-player kits.** Done: ten class files (eight `playable = false` until Phase 3), `includes`, per-fighter kits with `NotInKit`, signed seat classes in tickets, protocol 18, ADR 0095. All nine classes in data;
  `Class` covers them; each fighter has a class, its kit and its resources;
  casting checks the fighter's own kit. Match setup carries each seat's
  class (protocol), defaulting to the test class. Proof: a fighter cannot
  cast another class's spell (test); headless scenario with two different
  classes.
- [x] **0.6 Spell-aware combat events.** Done: `Source` on hits and heals, aura/CC/interrupt/death events emitted, absorb/dispel/displace/summon reserved, lightning by `vfx` data, protocol 19, ADR 0096. `Hit`, `Healed` and new events
  (aura applied/refreshed/removed, interrupted, CC applied/broken,
  absorbed, dispelled, displaced, summoned, died) carry spell id, source
  and target. Client uses the spell id instead of guessing from damage
  values (remove the damage-value guess and the Pulse-on-every-hit). Proof:
  event tests per kind; protocol bump.
- [x] **0.7 Class choice in the game (Lane B).** Done: picker in the Play window, lobby and challenges; saved per browser; door validates every entry point; bots pick a class; spellbook shows the player's own kit; ADR 0097; pending human review. Class picker in the play
  window, custom lobby and challenge flow, each class in its class colour; the choice is saved per player
  and sent with the queue request; the server validates it. Bots pick a
  class. Proof: server tests for invalid classes; UI pending human review.

### Phase 1: missing mechanics (Lane A; each with behaviour tests)

Each slice adds the mechanic to the simulation, its data fields and
validation, wire state or events, and a headless scenario. No class
abilities yet beyond fixtures. Each slice also builds every row that
[CLASS-MECHANICS.md](CLASS-MECHANICS.md) maps to it, including its
"Scope notes for existing slices"; read its rows before starting.

- [x] **1.1 Wire the dead code.** Done: ADR 0098 (proposed), rules 13, protocol 20; headless scenario; HUD display of DR deferred. Diminishing returns per target and kind
  (data steps and window; a Displacement kind for knockbacks and pulls),
  spell conditions (target/caster has effect, health thresholds, stunned),
  passive spell modifiers, crit and resilience only if data enables them.
- [x] **1.2 Melee auto attacks.** Done: swings from class data with an engaged target, `weapon = true` tag, `test_melee` fixture class (not offered to players), protocol 21, rules 14, ADR 0099. Melee classes only; weapon swing time,
  damage and resource per swing from class data (two-handed 3 s, one-handed
  1 s); stops while casting, under disarm and loss of control; weapon blows
  as a spell tag that Disarm blocks and Silence allows.
- [x] **1.3 Area resolution** (split in three on 2026-12-12 to keep each PR
  focused):
  - [x] **1.3a Area shapes, caps and friendly rules.** Done: `[abilities.area]` shapes in integer geometry, caps and filters, `LowestHealth`, `FriendlyNotSelf`, kit limit 33, frame limit 32 KiB, protocol 22, rules 15, ADR 0100. Shapes: around
    caster, around target or another unit, cone, line (optionally first
    target only), chain; target caps nearest first with per-unit filters;
    area CC gets its own DR per unit; lowest-health ally in a radius and
    "Friendly (not self)" (matrix M07, M08, M12).
  - [x] **1.3b Ground-point targeting.** Done: `CastAt` with a point checked for range, open floor and sight at start and finish, `AtPoint` circles, aiming reticle and "cast at cursor" setting (pending human review), protocol 23, rules 16, ADR 0101. A world point in the cast
    command with range checked to the point, ground circle shape, and
    aiming input in the client (Lane B part: the aiming reticle and its
    review entry) (M09).
  - [x] **1.3c Telegraphs and ground zones.** Done: `delay_ms`/`warn_ms` telegraphs acting on who is inside when they act, circle zones with slots and `Tick`/`Inside`/`Enter`/`FirstEnter`/`Leave`/`End` rules per side, replacement, zones outliving the caster, ground decals (pending human review), protocol 24, rules 17, ADR 0102; per-side caps, per-cast application caps and unit-anchored areas deferred. Delayed areas with a marker
    sent to clients; lasting zones with per-tick effects, inside auras,
    enter/leave and once-per-cast entry effects, ally- or enemy-only
    effects, zone-wide caps with slots, end triggers (M10, M11).
- [x] **1.4 Shields and modifiers.** Done: shields with scales, an additive cap and the data's consume order, `Absorbed`, depletion and removal triggers, `RemoveShields`, healing reduction and `RefreshAura`, healing done scaled by missing health, category and except-caster damage filters, the pipeline written down, absorb bands and "Absorbed" text (pending human review), protocol 25, rules 18, ADR 0103; spread copies (1.13), per-summon counts (1.10) and `Radiant` (1.8) deferred. Absorb shields (stacking and order
  rules), healing done, healing received and healing reduction, damage
  taken modifiers that exclude a source, shields that trigger when broken.
- [x] **1.5 Immunity and control removal.** Done: `Immunity` auras (damage, a category, harmful effects, crowd control, roots and slows; untargetable, cannot act or move, paused DoTs, recast and hostile-action ends), refused CC without DR, `RemoveControls` and `RemovePeriodicDamage`, `usable_while`, the shared Break Free in every playable kit (bots use it), facing arcs and the frontal parry, "Immune"/"Parry" text (pending human review), protocol 26, rules 19, ADR 0104; Break Free usable while silenced and locked out (proposed); pets (1.10) and displacement immunity (1.7) deferred. Damage immunity, CC immunity,
  untargetable, root and slow removal with immunity, the shared Break Free
  (instant, off GCD, 120 s, removes stun, incapacitate and fear).
- [x] **1.6 Dispels.** Done: dispel types on every lasting aura (Magic, Poison, Curse, Bleed, None; buffs Magic or None) under the user's rules (physical and martial never, bleeds only by abilities naming Bleed, magic crowd control dispellable, healing reduction never), cleanses by type and category (newest first, counts, per-removal triggers), purges in priority order (replacing `RemoveShields`), transfer at a share of remaining time, the "Colour buffs and debuffs by dispel type" option with purgeable-buff marking (pending human review), protocol 27, rules 20, ADR 0105; kit conflicts listed in the backlog. Dispel types on auras (magic, poison, curse, bleed,
  and others the matrix finds), ally cleanse, enemy purge, debuff transfer,
  limits on how many effects one cast removes.
- [x] **1.7 Movement.** Done: timed forced moves (knockback, pulls, charge, leap, dash) walked in 200 mm pieces that slide along walls and never pass through them, instant teleports and swaps landing only where walkable, shared Displacement DR and displacement immunity, roots refusing voluntary moves, `min_range_mm`, two-sided targets, roots timed from the landing, client prediction of moves and teleport snaps (pending human review), protocol 28, rules 21, ADR 0106; companion moves (1.10), Threadwalk's partner (1.12), Tears (1.14) and Flux per unit moved (1.9) deferred. Knockback, pull (to caster, to a point), charge,
  leap, dash, teleport (self, behind target, enemy to point, swap places),
  each validated against the map and its walls, with Displacement DR.
- [x] **1.8 Interrupt schools.** Done: 15 schools from data (Martial, Blade and Weapon physical, which also marks effects martial for dispels), a required school on every ability (Break Free none), per-school lockouts with the interrupter's length (the longer lock wins), `usable_while` stunned and silenced fixtures, Radiant, Arcane and Water damage, school lockouts on the action bar (pending human review), protocol 29, rules 22, ADR 0107; Shoulder the Wound (renamed from Draw the Taint) may move healing reduction; usable while moving (1.13) and hound commands (1.10) deferred. Spell schools from data; lockout per
  school; abilities usable while silenced or stunned where a kit says so.
- [x] **1.9 Resource systems.** Done: gain rules on resources and passives read from each tick's events (weapon effects, swings dealt and taken, parries, controls, interrupts, damage taken by self or a nearby ally, damage-over-time pulses with `every_pulse`, zone ticks, purges, units hit or moved, health lost, spells completed, beats), decay waits (no gain, no damage, no spell, out of combat) with pause auras, spend-all finishers with linear and stepped scaling, health costs that cannot kill, threshold passives, rate modifiers, beat tracking, and the user's school rules (Martial ignores silence, Weapon never locked, per-effect schools); protocol 30, rules 23, ADR 0108; the 5 Zeal a second cap (1.13), Exchanged Hearts' cap (1.12), pet and strain triggers (1.10, 1.13) deferred. Gain triggers (on hit, on swing, on damage
  taken, on nearby ally damaged, on DoT tick, on unit moved), decay after
  idle, spend-all finishers that scale, health costs that cannot kill,
  thresholds that change abilities, out-of-combat drain.
- [x] **1.10 Summons and companions.** Unit registry in data, pet AI
  (follow, attack, guard), lifetime and caps, pet commands, a persistent
  companion that regrows (Wildkeeper hound), heals and range checks relayed
  through a companion, consuming own summons, damage transfer to pets.
  `MAX_FIGHTERS` and the wire must carry units that are not players.
  Companion moves from 1.7: hound leaps, teleport to the companion and
  swap with it. **First, the frame budget:** after 1.7 the worst-case world
  snapshot is about 30.4 of 32 KiB, so before adding units, send kit
  cooldowns and the buffered cast only to their owner (or choose another
  frame strategy, recorded in an ADR) and re-measure.
  Split into three stacked slices (like 1.3):
  - [x] **1.10a Frame room.** Done: world snapshots are per viewer; others get a concealed copy (only the attack spell's cooldown, no buffered cast), spectators see everyone concealed, the snapshot hash covers the concealed state; worst case 20,597 of 32,768 bytes (was 32,291); protocol 31, ADR 0109. Kit cooldowns and the buffered cast go only
    to their owner in world snapshots (others get what the HUD shows of
    them, if anything); client prediction adjusted; re-measure; ADR.
  - [x] **1.10b Summons and pet AI.** Done: summons are fighters after the players (team-parity places, 18 per team, proposed), `[[units]]` in class data, lifetime, die with the owner, never decide a round, credited to the owner; deterministic pet AI that never breaks controls damage would break; Attack and Guard orders; spending and requiring summons (`NoSummons`), per-unit Soul cost, `SummonWithin` and `CasterSummons` conditions, self auras shared with summons, pet triggers; placeholder bodies in the client; protocol 32, rules 24, ADR 0110; summon targeting and HUD, Carrion Bloom and the grappling Ghoul (1.10c), damage transfer to pets (1.12), Hollow Brand refresh (1.13) deferred. Unit registry in data, non-player
    units in the sim and on the wire (`MAX_FIGHTERS` or a unit list),
    lifetime, dies with owner, caps (oldest replaced) and cap modifiers,
    count per enemy hit, pet AI (follow the owner's target, avoid feared
    enemies, nearest enemy, return), commands (attack, attack speed,
    guard), consuming own summons with count scaling, pet hit and pet
    death resource triggers (M41, M43, M46); damage transfer to pets is
    M50 (1.12). The
    snapshot rule from 1.10a ("at most one fighter sent in full") becomes
    "only units owned by the viewing player", so a player's pets carry
    their cooldowns and commands.
  - [x] **1.10c Companion, relays and mirror.** Done: a persistent companion raised at round start that regrows after death (Heel, Harry, Guard, Hold, 40 m leash), relayed abilities (`Always`/`Fallback`, `NoCompanion`, a placeholder relay thread), companion leap, teleport to and swap with it, the untargetable mirror, areas around a summon (Carrion Bloom spends it; Pack Oath's ring falls back to the caster), and summons in the HUD (click and Tab targeting, nameplates, a pet frame, combat text; pending human review); protocol 33, rules 25, ADR 0111; Harry's bite, aura-end effects and the hound-down heal bonus (1.13), damage transfer (1.12) and Bristling Howl's fear (1.15) deferred. The persistent Wildkeeper
    hound (full pool, area reduction, regrows after 25 s, Heel / Guard /
    Harry, 40 m leash), abilities relayed through it (position, sight,
    usable while silenced, heal thread), hound leaps, teleport to and swap
    with it, the Umbral Double mirror (M42, M44, M45), Gnaw Away, areas
    centred on a unit (around the hound; Carrion Bloom's burst around each
    consumed Ghoul), a grappling Ghoul that does not claw (Clutching Dead).
    **Lane B part: summons and companions in the HUD:**
    click and Tab targeting of units, their nameplates, a pet frame for the
    owner, and combat text, so enemy summons can be answered (needed
    before the Phase 3 Necromancer and Wildkeeper).
  - [x] **1.10d Rule changes from the user's review (2026-12-12).** Done: healing-taken modifiers summed, random cleanse and purge picks from the match seed (data may still set `Newest`/`Oldest`), roots refuse every knockback and pull (friendly ones too, the user's decision) with a `Rooted` resist, swings pause on damage-breakable controls (via `breaks_on_damage`), differing health pools tested; protocol 34, rules 26.
    Healing-taken increases and reductions all stack (summed, within the
    healing limits), like damage taken; a cleanse that cannot take every
    matching effect picks at random (the sim's seeded random, so
    deterministic); roots stop knockbacks and pulls (not enemy teleports
    or swaps); auto-attack swings pause on a target under a
    damage-breakable control from anyone (a spell can still break it on
    purpose); health per class in class data (values set per class in
    Phase 3a, the reference pool stays 30,000 for percentages).
- [x] **1.11 Stealth.** Done: a `Stealth` aura with a detection radius, break rules (hostile ability unless `keeps_stealth`, damage dealt except over time, damage taken after a grace), an in-combat cap and combat cooldown, the Veil dropping every enemy's target and failing casts aimed at the bearer, `instant_in_stealth` and `CasterStealthed`, ambush bonus and `OnAmbush`, `CasterBehind` and `OnSpellFromBehind`, enemies outside detection receiving a hidden form with revealing events withheld, a viewer-independent hash, HUD placeholders (pending human review); protocol 35, rules 27, ADR 0112. Enter and break rules, detection range, dropping
  enemy targets, abilities usable only from stealth, ambush bonuses, the
  behind-the-target check.
- [x] **1.12 Links and bonds.** Done: link auras (one bond per caster, recast moves it, 40 m leash with a 3 s break), redirects before or after reductions to the caster, companion or summons (guard shares within 10 m, proposed), even sharing, heal echoes and overheal across a bond, health swap, leech, Threadwalk's `BondPartner` (`NoBond`), the per-source Blood cap, a placeholder tether hidden with its ends (pending human review), moved damage never moving again and credited to its dealer, 80% redirect cap; protocol 36, rules 28, ADR 0113. Damage share, redirect and transfer,
  health swap, leech, heal echo, overheal transfer. Movement that targets
  the bond partner (Threadwalk, from 1.7). Exchanged Hearts' per-source cap on
  Blood gained (from 1.9).
- [x] **1.13 Procs, channels and modifiers.** Auras that modify other
  abilities, cooldown resets and refunds, charges, channels (including
  while moving), casting while moving, spreading damage over time, consuming
  a damage over time for its remaining damage. Interruptible channels must
  count as lockable for school lockouts (`arena.rs` `lockable` counts only
  timed casts since 1.8), and a shared cooldown between two abilities
  (Bloodbinder's Exchanged Hearts and Opened Artery), and a per-second cap
  on resource gains (Sunwarden: at most 5 Zeal a second, from 1.9; it needs
  a per-fighter counter on the wire, so after 1.10's frame work), and auras
  refreshed by a summon's hits (Necromancer's Hollow Brand refreshed by
  Ghoul claws, from 1.10b). From 1.10c: a pet swing that applies an aura
  (Harry's slowing bite), an effect when an aura ends (Sink to the Roots'
  teleport), and a passive modifier conditional on the companion being
  down (heals 10% stronger while the hound is dead).
  Split into three stacked slices:
  - [x] **1.13a Procs and modifiers.** Done: `Proc` effects on seven events with filters by hit, internal cooldowns and once-per-unit limits (one level deep, no damage), `ModifyAbilities` by name or tag (instant, amount, cost, cooldown, splash, cost paid in a resource) with `Empowered`, charges, shared cooldowns, `ReduceCooldown`, free casts, kill refunds, a hashed per-fighter ledger, and the seven carried-over items (per-second gain cap, Hollow Brand refresh, Harry's slow, aura-end effects with a range, companion-down heals, Shadeslip, Champion's Challenge); charge counts and a modified rim on the bar (pending human review); rules 29, ADR 0114. Event triggers (M55: hit taken,
    parry including Champion's Guard's Momentum, CC landed, interrupt
    landed, damage turned into a shield, hit-back once per attacker),
    auras that modify abilities (M56), cost modifiers and substitution
    (M57), cooldown changes, resets, refunds and charges (M58), the
    shared cooldown, the per-second gain cap, auras refreshed by a
    summon's hits, a pet swing applying an aura, effects when an aura
    ends, and passives conditional on the companion being down.
  - [x] **1.13b Channels and casting while moving.** Done: `channel = { pulses, move_percent, follow, on_complete }` with counted pulses, costs paid at the start, completion effects and gains only on a full run, interrupts locking the channel's school, slowed movement with prediction, fixed or following areas, the `IsCastTarget` area filter ranked first in the cap (Millwheel), one `cast_while_moving` flag, Floodtide's completion cleanse; a draining channel bar with pulse notches (pending human review); rules 30, ADR 0115. Channels with pulses
    and an on-completion effect, movement while channelling, start
    conditions, pulses following the caster (M59), interruptible channels
    lockable by school, abilities usable while moving (M23, Sap Draught).
  - [x] **1.13c Spreading and consuming damage over time.** Done: a strain's `spread` (pulse, reach, host cap, copy limit) jumping one copy per carrier per pulse to the nearest unaffected enemy in reach and sight, modifiers for a faster pulse and longer reach, `OnStrainJump` gains, `ConsumeAura` for the remaining pulses × a percent through the normal blow path, and the user's host-cap rule (a direct cast at the cap moves the strain off the last direct target, else off the copy with least time left); protocol 37, rules 31, ADR 0116. A damage over
    time that jumps to the nearest unaffected enemy (host cap, rate and
    radius modifiers) (M60), strain-jump resource triggers, and consuming
    a damage over time for its remaining damage (M61).
- [x] **1.14 Ground anchors.** Done: `[[anchors]]` kinds per class (lifetime, cap, aura-raised cap, model; at most 4 per fighter), `OpenAnchor` at a point, the caster or the target with the oldest idle anchor replaced, newest-in-reach and every-in-reach lookups with `NoAnchor`, teleports consuming the anchor only when the unit moved, `AroundAnchors` flaring areas, anchors visible to all with events that would place a hidden owner withheld, a crossed-diamond marker (pending human review); protocol 38, rules 32, ADR 0117; the kit's stale Seam Collapse cap line fixed to 3. Persistent owned ground objects (Riftcaller
  Tears) with caps, lifetimes and interactions.
- [x] **1.15 Aura rules and control behaviour.** Done: each control's behaviour (hold, flee from the caster or another unit, free; breaks never, on any damage, or past a threshold after a grace; immune while held) set apart from its DR category, category defaults in `combat.toml` with per-ability overrides, threshold progress hashed on the aura, swings and pets pausing only on breakable controls that take the target out of the fight (the user's call 2026-12-13), one-target auras, cures on landing, spreading skipping the caster's incapacitates, Fume Flask's zone landing Toxic Dart's aura; protocol 39, rules 33, ADR 0118. An aura on only one target
  per caster (a new cast ends the old one), effects that cure the caster's
  own auras on landing, spreading that skips units under the caster's
  incapacitate, and a zone applying another ability's aura (Fume Flask
  landing Toxic Dart's Sallow Fever; events about hidden units inside it
  are withheld as for area spells). **Control behaviour is separate from its DR category (the
  user's decision, 2026-12-12):** each control effect names its DR
  category and, separately, how it behaves: breaks on damage (never, any
  damage, or after a damage threshold with a grace time), what the unit
  does (stands still, flees from the caster or another unit such as a
  companion, moves freely), and whether it is immune while held. Each
  category gives defaults (incapacitate breaks on any damage, fear and
  root after a threshold, stun never) that an ability can override, so a
  fear-category effect may hold a unit still, make it immune and never
  break. Matrix rows M63, M64.
- [x] **1.16 Preparation phase (decided 2026-12-12).** Done: `[round] preparation_ms` (15 s) derived from the tick, start-room gates holding every kind of movement, friendly-only casting refused with `Preparation`, resets at round start (cooldowns, charges, GCD, lockouts, DR, swing timers, full health, starting resources), only buffs of 60 s or more and untimed ones (Kinbond, stealth) carrying over, the 5 s countdown dropped where a phase runs, a HUD countdown (pending human review); protocol 40, rules 34, ADR 0119. A 15 s phase before
  each round: teams stay in their start areas behind closed gates, only
  friendly spells (on yourself and allies) can be cast, and cooldowns and
  resources reset when the round starts. A countdown in the HUD (Lane B).
  Matrix row M65 (Bloodbinder's Kinbond).

### Phase 2: shared presentation (Lane B unless noted)

- [x] **2.1 Icon pipeline.** Done: `icon_id` in ability data (required on playable and shared abilities), `assets/icons/manifest.json` generated with the spell tables, `prepare_icons.py` reading it and failing on a missing or doubled master, the web finding icons by id with a symbol fallback, the style brief in `docs/ART-PRODUCTION.md` (role shown by the ground colour), three sample icons (Blight, Clout, Break Free) pending human review, provenance recorded; ADR 0120. Passive and class-emblem icons follow before Phase 3 step d. A manifest from data `icon_id` replaces the
  hard-coded dict in `scripts/prepare_icons.py`; one style brief for all
  icons (square, no text, the palette in `docs/palette.json` except spell
  colour, painted, readable at 40 px, a role colour cue) in
  `docs/ART-PRODUCTION.md`; `gen-image.sh` masters into
  `assets/icons/source/<class>/`, then 128/256 WebP; provenance in
  `assets/README.md`. Proof: the script fails on a missing icon; a sample of
  three icons pending human review.
- [x] **2.2 Tooltips from data.** Done: an optional ability `tooltip` template with `{name}`/`{name.N}` placeholders (25 kinds, ABILITIES.md §3.3) checked at load; the spell table carries it with each ability's `area` and each control's `dr`; the page fills it at the reading class's pool (absolute amounts as written, caster-sized amounts at the viewer's pool, target-sized ones as percentages), describes an ability without one from its effects and closes every tooltip with one facts block (cost with the resource's name, cast, cooldown and charges, range, school, area, dispel, diminishing returns); `catalog.ts` keeps only symbols, the Mana assumption is gone (a unit's bar shows its class's first resource); the PlagueDoctor's spells, Break Free and the old typed-in test spells carry templates; ADR 0121; the look pending human review. Tooltip text templates in data with
  placeholders filled from the ability's numbers (damage shown as real
  amounts at the class's pool, cooldowns, costs with the right resource
  name, area shape and cap, CC kind and DR); remove numbers typed into
  `catalog.ts` and the "mana" assumption. Lane A for the template filler
  (unit tests), Lane B for the look.
- [x] **2.3 Spell visuals registry.** Done: `vfx_id` in ability data, a client-only `assets/data/visuals.toml` (caps, school swatches and default looks, looks), parts for cast glow and instant flash, orb, shard or beam flights timed to the landing, impact bursts, aura motes, ground glyphs and movement trails, driven by hits, heals, controls, auras, interrupts and displacements, one unlit capped mesh with no lights, hidden units never drawn (lightning included), pending human review; ADR 0122. Per-spell visuals keyed by data
  `vfx_id`: cast glow, projectile, impact, aura on the unit, zone and
  telegraph markers on the ground, displacement trails. Uses the new
  events (0.6). Build from a small set of reusable parts tinted per school;
  each class gets its own look in Phase 3.
- [x] **2.4 Combat log and death recap.** Done: an `AuraCleared` event per aura a death clears (withheld only from enemies the fallen unit was hidden from), a pure log model with readable lines, filters and a 1,000-event buffer, a log panel on L drawing the newest 200 lines, a death recap on K (last 10 s, killing blow as the sim credits it, top sources, controls, auras cleared, timeline), deaths listed on the scoreboard, pending human review; protocol 41, ADR 0123. A readable log of the new events
  and a recap of the last seconds before a death; helps players learn the
  kits (GAME.md question 5).
  A death lists the auras it cleared (the user's decision, 2026-12-12).
- [x] **2.5 Class guide screen.** Done: a `[guide]` table per class (role, resource, opener, burst, defensive, reset, strengths, weaknesses, counterplay, `checked`) validated at load and carried to the page, text for all nine roster classes shortened from their docs (Phase 3 checks it and sets `checked`), a dock window with every ability's icon and tooltip at the class's pool, opened from the class picker (lobby included), the spellbook, a unit's menu (Shift+right-click on enemy frames and nameplates) and the death recap's killing blow, pending human review; ADR 0124. An in-game guide for each class, from
  data: role, resource and how it is gained and spent, how to play (opener,
  burst window, defensive trade, reset), strengths, weaknesses and how to
  beat it, every ability with its tooltip and icon. Headed in the class colour.
  Opened from the class
  picker, the spellbook and an enemy's unit frame (so a player can read
  what beat them). Source text comes from `docs/classes/<class>.md`,
  shortened for the screen.

### Phase 3: the nine kits (one class per slice group)

Order: **Gladiator first, as the pilot** (it has the finished character,
weapon and the simplest new mechanics); fix the per-class recipe from
what it teaches, then Nightblade, Sunwarden, Necromancer, PlagueDoctor,
Riftcaller, Wildkeeper, Bloodbinder, Tidesinger. Class data files and icon
generation may run in parallel for different classes; code and Lane B
slices one class at a time.

Recipe per class (each step a slice or a short stack):

- [ ] **a. Data.** (Wildkeeper done 2026-12-14 in its slice 1: the kit, the hound (15,000 health) and both passives, health 30,000; an `on_anchor` zone rule for Pack Oath, passives that are kit rules only (`kit_rule`), the hound may leap to its owner; a wire fix for a companion leaping at a unit; decisions proposed while the user slept; rules 48, 46 on its own branch.) (Tidesinger done 2026-12-14 in its slice 1: 22 abilities and Call and Response, health 30,000; no new school; decisions proposed while the user slept; rules 47.) (Bloodbinder done 2026-12-14 in its slice 1: 23 abilities and Break Free, Lifeprice and Bled Thin, health 30,000; Lifeblood the 16th and last school (heal and damage split); health-cost heals never land on their caster and their zones give it no place; decisions proposed while the user slept; rules 46.) (Riftcaller done 2026-12-14 in its slice 1: 22 abilities, Restless Space and Brimming, health 30,000; zones cap each side (`per_side`), a damage bonus can skip one ability (`except_ability`); a unit's own damage never breaks its controls and gets no damage bonus; decisions proposed while the user slept; rules 45.) (PlagueDoctor done 2026-12-14 in its slice 1: 21 abilities, both passives, health 30,000, the shared test kit moved into `test.toml`, a `TargetAurasDamage` passive for Virulent Load; decisions proposed while the user slept; rules 44.) (Necromancer done 2026-12-14 in its slice 1: 21 abilities plus Break Free, both passives, the Ghoul, health 30,000, the user's four decisions; Grave Wardens marks the guarded ally so a purge ends the guard; rules 43.) (Sunwarden done 2026-12-13 in its slice 1: 22 abilities plus Break Free, Sun Tithe and White Heat, health 30,000, the user's eight decisions, a slowed-or-rooted condition, an effect's own school on damage taken; rules 39.) (Nightblade done 2026-12-13: 22 abilities plus Break Free and From the Dark, health 27,000 proposed, the user's seven decisions, abilities applying another ability's aura, a main-target condition in areas, Shadow shade copies; rules 38.) (Gladiator done 2026-12-13: 19 abilities plus Break Free, Spectacle and the weapon; health 33,000 proposed; Momentum rules; every lasting effect undispellable; Guardbreaker's `BreakShields`; random draws keyed on stable spell ids; still not playable.) The class file in `assets/data/classes/`: every ability
  and passive from the kit file, amounts converted from percentages at the
  reference pool (30,000), the class's own health pool (classes differ:
  health is a balance lever, the user's decision 2026-12-12; proposed per
  class), category tags from the template, area shapes and
  caps, schools, dispel types (template "Dispels": physical and martial
  never, bleeds only by abilities naming them, magic crowd control
  dispellable, healing reduction never; add a **Dispel:** line to each
  harmful ability in the kit file), icon and vfx ids, guide text.
  Validation passes.
- [ ] **b. Behaviour tests.** (Wildkeeper done 2026-12-14 in its slice 1: 26 behaviour tests, a wire test and a scripted headless scenario.) (Tidesinger done 2026-12-14 in its slice 1: 32 behaviour tests and a scripted headless scenario.) (Bloodbinder done 2026-12-14 in its slice 1: 31 behaviour tests and a scripted headless scenario.) (Riftcaller done 2026-12-14 in its slice 1: 34 behaviour tests and a scripted headless scenario.) (PlagueDoctor done 2026-12-14 in its slice 1: 25 behaviour tests and a scripted headless scenario.) (Necromancer done 2026-12-14 in its slice 1: 28 behaviour tests and a scripted headless scenario using every ability.) (Sunwarden done 2026-12-13 in its slice 1: 33 behaviour tests and a scripted headless scenario using all 22 abilities.) (Nightblade done 2026-12-13: 35 behaviour tests covering every ability and the user's seven decisions, and a scripted headless scenario using all 22 abilities that Dusk Verdict ends.) (Gladiator done 2026-12-13: per-class `attack` (weapon engagement or a basic spell, ADR 0125), 24 behaviour tests and a scripted headless scenario.) (Gladiator pilot, first: the attack input starts auto-attack for a class with a weapon and casters keep a per-class basic spell, replacing the fixed `pulse` (the user's decision 2026-12-13); then the class can turn playable in step c.) At least one test per ability proving its
  main effect, plus the kit's signature interaction (for example Catching
  Fever spreading, Tears collapsing, bonds sharing damage). A headless
  scenario per class vs a fixed opponent.
- [ ] **c. Bot play.** (Wildkeeper done 2026-12-14 in its slice 1: `CompanionOrder`, `CompanionOrderNot`, `NoFreeEnemyWithin`; relayed abilities measure range from the hound; proof against the Necromancer alone.) (Tidesinger done 2026-12-14 in its slice 1: `OnBeat` and `TargetDrAllows` conditions; the Rill and Saltlash beat weave; proof against the Necromancer alone.) (Bloodbinder done 2026-12-14 in its slice 1: `HasBond`, `LacksBond`, `PartnerBeyond`; a rule may `close_in` to its ability's range; a health cost that would kill makes an ability unusable; proof against the Necromancer alone.) (Riftcaller done 2026-12-14 in its slice 1: four Tear conditions; timed spenders wait for a control or distance; the proof uses the Sunwarden and the default class, because Fold Shut never fires in 2v2 against the Sunwarden alone.) (PlagueDoctor done 2026-12-14 in its slice 1: a proof against the Necromancer; caster bot policy fixed for every class: stand still for timed basic casts, keep their own spell's range, walk round pillars to regain sight, no presses under loss of control, `TargetNotImmune`, rules skip hidden targets by the server's own sight rule.) (Necromancer done 2026-12-14 in its slice 1: bot conditions for Ghoul count, a Ghoul near the target and a purgeable target; a proof against the Sunwarden in 1v1 and 2v2; the class playable.) (Sunwarden done 2026-12-13 in its slice 1: its bot list, a proof against the Nightblade in 1v1 and 2v2, the class playable.) (Nightblade done 2026-12-13: a 36-rule bot list with holds, ally targets and combat conditions, bots walking to the map centre when they see no enemy, a per-format seed-swept proof, the class playable.) (Gladiator done 2026-12-13: data-driven bot lists in `assets/data/bots/` (ADR 0126), a seed-swept proof using every ability, the class playable.) A data-driven priority list per class so bots use
  the kit sensibly (builders, spenders, interrupts, defensives at low
  health, Break Free on long control, attacking enemy summons and
  companions when sensible, from 1.10c). Proof: a bot-vs-bot headless run per
  class finishes with every active ability used at least once.
- [ ] **d. Icons.** (Riftcaller done 2026-12-17: all 25 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references, all first takes.) (PlagueDoctor done 2026-12-16: all 24 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references; Lye Wash remade once, the emblem retouched.) (Necromancer done 2026-12-16: all 24 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references.) (Sunwarden done 2026-12-16: all 26 icons, 13 with agy and 13 by the user in the Gemini web app.) (Nightblade done 2026-12-13: all 25 icons made by the user in the Gemini web app from prompts written for the set, matched to their abilities by content.) (Gladiator done 2026-12-13: passive and emblem icon ids and their display; all 22 icons painted, 15 with agy and the last 7 by the user in the Gemini web app.) One per ability and passive, plus a class emblem, from
- [ ] **d. Icons.** (Wildkeeper done 2026-12-17: all 24 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references; Trade Ground and Stand Over remade once.) (PlagueDoctor done 2026-12-16: all 24 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references; Lye Wash remade once, the emblem retouched.) (Necromancer done 2026-12-16: all 24 icons made with Meshy's image-to-image (nano-banana-2-1) from prompts written to the style brief and the same three style references.) (Sunwarden done 2026-12-16: all 26 icons, 13 with agy and 13 by the user in the Gemini web app.) (Nightblade done 2026-12-13: all 25 icons made by the user in the Gemini web app from prompts written for the set, matched to their abilities by content.) (Gladiator done 2026-12-13: passive and emblem icon ids and their display; all 22 icons painted, 15 with agy and the last 7 by the user in the Gemini web app.) One per ability and passive, plus a class emblem, from
  the style brief; pending human review.
- [ ] **e. Visuals and animation.** (Wildkeeper done 2026-12-15 in its slice 3: looks for all 21 abilities and Harry's bite in lichen, pollen gold and heartwood over moss, amber sap and black bark; a hound `units` look (bite, regrowth, eyes, Guard and Harry signs above the hound for everyone, as the kit's counterplay says); an instant zone's first pulse gestures, later pulses only burst (every class); Essence bar in leaf-6; no hound model (Meshy, ask), clips open.) (Tidesinger done 2026-12-14 in its slice 3: looks for all 22 abilities in cerulean, slate and abyss under foam and pearl; cast-time ground markers for timed area casts, for any class (Brimwater's ring, Rolling Breaker's strip); a beat ring everyone sees; Cadence bar in cerulean with a notch at 10; empty-handed, clips open.) (Bloodbinder done 2026-12-14 in its slice 3: looks for all 23 abilities in crimson, garnet and bone-white; a pulse along links when health moves; a `[costs]` table draws a small self-bleed for any class's health-cost spell; Blood bar in garnet with a notch at 10; no held item, clips open.) (Riftcaller done 2026-12-14 in its slice 3: looks for all 22 abilities and Brimming in cold white-blue and ember; an `[anchors]` look table for Tears (side-coloured edge, sparks, Seam Collapse's glyph); streaks for teleports and swaps, ribbons for knockbacks and pulls; Flux on the second-resource bar with a notch at 80 (and the Sunwarden's Zeal at 60); no Tear model, clips open.) (PlagueDoctor done 2026-12-14 in its slice 3: looks for all 21 abilities in poison green, bile yellow and amber; a Catching Fever thread; zone, proc and jumped-copy auras flare on the bearer only, for every class; a `procs` look table; Toxicity on the second-resource bar; empty-handed, clips open.) (Necromancer done 2026-12-14 in its slice 3: looks for all 21 abilities, Shadow bone over violet and Necromancy teal, a `units` look table for the Ghoul's claw, rise and eyes on the placeholder body; empty-handed; Ghoul model open.) (Sunwarden done 2026-12-13 in its slice 3: looks for all 22 abilities, both passives and the swings, strike and cast clips, empty-handed; a passive that names a look draws it.) (Nightblade done 2026-12-13: 23 looks with a returning `crescent` projectile, empty-handed until paired blades exist, placeholder clips; ADR 0127.) (Gladiator done 2026-12-13: 20 looks with a `swing` part, per-look tints and clips, the greatsword from data with other classes empty-handed, placeholder clips; the two-handed swing clip is the first to make; ADR 0127.) The class's spell looks in the
  registry, its weapon in hand where it has one, cast and attack clips
  mapped. Pending human review.
- [ ] **f. Tooltips and guide.** (Wildkeeper done 2026-12-15 in its slice 3: three new placeholders, relayed areas named by the hound, a tooltip snapshot, the guide rewritten and checked.) (Tidesinger done 2026-12-14 in its slice 3: seven new placeholders, a tooltip snapshot, the guide rewritten and checked.) (Bloodbinder done 2026-12-14 in its slice 3: nine new placeholders, health costs shown first, a tooltip snapshot, the guide rewritten and checked.) (Riftcaller done 2026-12-14 in its slice 3: 11 new placeholders, a tooltip snapshot, the guide rewritten from data and checked; anchor-only ground spells hide their area line.) (PlagueDoctor done 2026-12-14 in its slice 3: seven new placeholders, 21 tooltips snapshotted, the guide checked against data.) (Necromancer done 2026-12-14 in its slice 3: nine new placeholders, a tooltip snapshot, the guide checked against data.) (Sunwarden done 2026-12-13 in its slice 3: five new placeholders, a tooltip snapshot, the guide checked against data.) (Nightblade done 2026-12-13: 12 new placeholders, every tooltip's numbers from data with a snapshot, the guide checked with a guide-vs-data test.) (Gladiator done 2026-12-13: 9 new placeholders including `{move}`, `{purge}` and thresholds, every tooltip's numbers from data with a snapshot test, the guide checked with a guide-vs-data test.) The class's tooltip templates and guide
  text checked against its data. Pending human review.
- [ ] **g. Docs.** (Wildkeeper done 2026-12-15 in its slice 3: status, numbers pointer, Open questions; ADRs 0108, 0111, 0121, 0127; UI-REVIEW.) (Tidesinger done 2026-12-14 in its slice 3: status, numbers pointer, Open questions; ADRs 0102, 0108, 0121, 0127; UI-REVIEW.) (Bloodbinder done 2026-12-14 in its slice 3: status, numbers pointer, Open questions; ADRs 0108, 0113, 0121, 0127; UI-REVIEW.) (Riftcaller done 2026-12-14 in its slice 3: status, numbers pointer, Open questions; ADRs 0108, 0117, 0121 and 0127; UI-REVIEW.) (PlagueDoctor done 2026-12-14 in its slice 3: status, numbers pointer, Open questions; ADRs 0121 and 0127; UI-REVIEW.) (Necromancer done 2026-12-14 in its slice 3: status, numbers pointer, Open questions; ADRs 0121 and 0127.) (Sunwarden done 2026-12-13 in its slice 3: status, numbers pointer, Open questions; ADRs 0121 and 0127.) (Nightblade done 2026-12-13: header status, Status section, numbers pointer, Open questions with decided items struck.) (Gladiator done 2026-12-13: Status section, numbers pointing at the data file, Open questions updated.) The class file's Status says what is implemented; its
  numbers point at the data file as the source; differences found while
  building are listed under Open questions for the user.

Recipe changes from the Gladiator pilot (2026-12-13), for every later class:

- **Before a:** read the kit file against the engine and put every unclear
  rule to the user in one round of questions first (the Gladiator needed
  five decisions in step a). Proposed numbers go to BACKLOG as usual.
- **a:** write tooltips with the placeholders from the start (ADR 0121 and
  its amendment, ABILITIES §3.3); give passives an `icon_id` and the class
  an `emblem` id; set `attack` (`{ weapon = true }` or a basic spell, ADR
  0125); random draws key on stable spell ids.
- **b:** behaviour tests in `crates/arena-sim/src/arena_<class>_tests.rs`
  and a headless scenario module, as for the Gladiator.
- **c:** the bot list in `assets/data/bots/<class>.toml` (ADR 0126), a
  seed-swept proof that every active ability is used; the class turns
  playable here.
- **d:** agy's image quota is about 8 images per window, separate from the
  Gemini web app. Run a class's icons as resumable batches (skip existing
  masters) across windows, and let them run in parallel with the next
  steps; a class's box waits for its last icon. `scripts/icon_contact_sheet.py`
  makes the review sheet.
- **e:** looks, tints and clips in `assets/data/visuals.toml`, a held model
  under `[held]`/`[classes]` only where the class has a weapon (others are
  empty-handed, the user's decision); list missing clips (the two-handed
  swing is first in the queue).
- **f and g:** one slice. A Vitest snapshot of every filled tooltip (as
  `tests/domain/gladiator-tooltips.test.ts`), a guide-vs-data test, then
  `checked = true` and the class file's Status and Open questions.

Faster recipe from Sunwarden on (the user's decision 2026-12-13, to speed
the remaining classes up):

- **Three slices per class.** Slice 1: steps a, b and c (data, behaviour
  tests, the bot list and the class turning playable). Slice 2: step d,
  icons, in parallel whenever images are available. Slice 3: steps e, f
  and g (visuals, tooltips and guide, docs).
- **Bots stay per class and play the kit well,** but the proof only shows
  every active ability fires (1v1 and 2v2 against one fixed opponent);
  no sweep against every other class per slice. Cross-class balance is
  measured in Phase 4.2.
- **Two classes at once.** The next class's slice 1 may run in its own
  worktree while the current class finishes; rebase onto the stack and
  regenerate generated files before committing.
- **Lighter review on Lane B.** Visual and text slices get one reviewer
  pass; the implementer reruns gates after fixes only if code changed. The
  orchestrator still runs every gate fresh before each commit.

Per-class boxes (check when a–g are done):

- [x] Gladiator (pilot) (done 2026-12-13: steps a–g, PRs #212–#217, #219 and this one; every look, icon, clip and text pending human review)
- [x] Nightblade (done 2026-12-13: steps a–g, PRs #221–#226; looks, icons, clips and text pending human review; empty-handed until its blades exist)
- [x] Sunwarden (done 2026-12-16: steps a–g, PRs #228, #229, #232 and this one; looks, icons, clips and text pending human review; empty-handed until its hammer and chain exist)
- [x] Necromancer (done 2026-12-16: steps a–g, PRs #241, #242 and this one; looks, icons, clips and text pending human review; empty-handed; Ghoul model open)
- [x] PlagueDoctor (done 2026-12-16: steps a–g, PRs #243, #246 and this one; looks, icons, clips and text pending human review; empty-handed)
- [x] Riftcaller (done 2026-12-17: steps a–g, its slices 1 and 3 and this one; looks, icons, clips and text pending human review; empty-handed; Tear model open)
- [ ] Wildkeeper
- [x] Bloodbinder (done 2026-12-17: steps a–g, PRs #249, #250 and this one; looks, icons and text pending human review; empty-handed, its own clips open)
- [ ] Riftcaller
- [x] Wildkeeper (done 2026-12-17: steps a–g, its slices 1 and 3 and this one; looks, icons, clips and text pending human review; empty-handed; hound model open)
- [ ] Bloodbinder
- [ ] Tidesinger
- [ ] Bloodbinder
- [x] Tidesinger (done 2026-12-17: steps a–g, PRs #251, #252 and this one; looks, icons and text pending human review; empty-handed, its own clips open)

### Phase 4: wrap-up

- [x] **4.1 Retire the shared test kit** (done 2026-12-14: a `custom_only` class flag; the offered classes come from data; the door refuses the test kit in queues, challenges and parties, and seats the Gladiator as a backstop; the hub refuses a class it does not offer (`ClassNotOffered`); the page offers the test kit only in custom lobbies; the Gladiator is the default for players, bots and link matches (proposed); no code reads `ARENA_CLASS`; protocol 44) from normal matches (keep the test
  class for custom matches) and remove the old `ARENA_CLASS` paths.
- [x] **4.2 Balance pass tooling (Lane A).** (Done 2026-12-15: all nine classes, every cross-class pair from both sides, per-class summaries and 1v1/2v2 win matrices with draws, `--out` Markdown and `--csv`, deterministic parallel runs (seeds 1–8 in about 30 s); the first full report is docs/balance/2026-12-15-all-classes.md with notes beside it.) (Started 2026-12-13 in the balance slice: `cargo run -p arena-headless --locked -- balance`, docs/BALANCE.md; it still needs every class.) A headless batch that plays
  every class pair bot vs bot and reports win rates, match length and
  damage per class, so the user can tune data. No balance changes without
  the user.
- [x] **4.3 Summary for the user.** (Done 2026-12-15: the last entry of planning/ITERATION-LOG.md.) A short report in
  `planning/ITERATION-LOG.md`: what shipped, every pending human review item,
  every proposed default, and the open questions collected from the class
  files.

## Paste-ready goal

> Work through `planning/CLASS-KITS-PLAN.md` slice by slice, in order, using
> the iterate-game loop for each slice: an implementer subagent per slice, a
> fresh-eyes reviewer before each commit, all gates green, one stacked
> `auto/*` branch and PR per slice, and the plan and backlog checked off.
> Follow the plan's rules on lanes, tunable data, subagents, icons and when
> to stop and ask. Finish with slice 4.3's summary.
