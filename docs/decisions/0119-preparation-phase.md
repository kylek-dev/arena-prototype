# ADR 0119: The preparation phase before a round

Date: 2026-12-13. **Status: proposed (implemented on `auto/mech-prep`, slice 1.16 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the phase itself was decided by the user on 2026-12-12, and what carries into the round, full health, stealth and the countdown on 2026-12-13.** Amends [ADR 0061](0061-pre-round-countdown.md) (the waiting countdown: none for a match with a phase); builds on [ADR 0044](0044-authoritative-match-server.md) and [ADR 0048](0048-server-authoritative-casting-and-resources.md) (prediction of movement only), [ADR 0108](0108-resource-systems.md) (resources), [ADR 0109](0109-owner-only-kit-state.md) (cooldowns), [ADR 0110](0110-summons-and-pet-ai.md) and [ADR 0111](0111-companion-relays-and-mirror.md) (summons, the companion), [ADR 0112](0112-stealth.md) (stealth), [ADR 0113](0113-links-and-bonds.md) (Kinbond) and [ADR 0117](0117-ground-anchors.md) (anchors). Mechanic M65 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md).

## Context

The Bloodbinder's Kinbond "can be cast before the round starts", if the game adds a preparation phase. On 2026-12-12 the user decided it does: "yes, 15 s, teams behind closed gates, friendly spells only, cooldowns and resources reset at the round start". Until now a match ran its round from its first tick; ADR 0061's countdown only holds everyone frozen while it counts, with no casting.

## Decision

### The phase is in the rules

- A match's first `preparation_ticks` ticks (`0..preparation_ticks`) are its preparation phase; the round clock (`max_round_ticks`, the time-limit draw) counts only the ticks after it. `Arena::preparing()` is `tick < preparation_ticks`, so the phase is a function of the tick and the match's length, like the round clock: no new state, nothing new in the state hash or the snapshot.
- **Length in data:** `[round] preparation_ms = 15_000` in `combat.toml` (whole ticks, at most 60 s, `MAX_PREPARATION_MS`; 0 for none). An arena has none unless set (`with_preparation`, `set_preparation`, at most `MAX_PREPARATION_TICKS`, never in a hub world). The `arena-world` binary plays the data's length, or `--preparation-seconds N` (0 to 60); `Config::new` has none, so tests and tools start at once unless they ask (as ADR 0061's countdown does). Local practice has none. The headless balance runner has none.
- **No countdown with a phase** (decided by the user, 2026-12-13): the phase replaces ADR 0061's frozen countdown. A match with a phase starts its rules as soon as every seat has joined, behind the gates, so the whole wait is the phase's 15 s; no `Countdown` message is sent. A match with no phase (`preparation_ms = 0`, `--preparation-seconds 0`) still counts down `--countdown-seconds` (default 5 s). The session decides it (`Session::advance_tick`), so the web page, bots and rejoins need no change: they already handle a match with no countdown.

### Closed gates

- Every map's start rooms are its start areas (`Room`, one team each; validation already gives every team its spawns in rooms). A room's **gate** is its opening at the floor edge. While a gate is closed a body's centre stays in the room's **gated region** (`Layout::gated_region`): the room's walkable region cut at a body's radius behind the opening, as its walls do.
- **Who:** each unit (player, summon, companion) standing in a start room as a phase tick begins (`Layout::room_holding`, the room's walkable region, which reaches a step into the floor) stays in that room through the tick: walking and airborne carry slide into the gate as into a wall, and whatever else moved the unit (a teleport, a charge, a summon's steering, an expiring proc's teleport to the companion) is held at the gate at the end of the tick; that tick's `Displaced` events name where it was held, not where the move aimed. A unit outside every room (none in a real match) is not held. The client's prediction applies the same rule (`Welcome.preparation_ticks`), so walking into a gate is never mispredicted.
- Gates are invisible: the arena has no gate model yet (Lane B, deferred).

### Friendly spells only

`Spell::friendly_only` (judged from the data, once per spell) allows a spell in the phase unless:

- it targets an enemy (`Enemy`), its area reaches enemies (`Enemies` or `Both`), a zone rule it leaves reaches enemies, or its debuffs spread;
- any effect it resolves harms a unit: `Damage`, `DamageOverTime`, `CrowdControl`, `Interrupt`, `Purge`, `ReduceResource`, `Knockback`, `Pull`, or an aura that is a debuff (an `ApplyAura` judged as the aura it lands). The effects judged are its own, a conditional's both branches, its zone's, a dispel's per-removal triggers and a channel's completion. A **heal with a harmful rider** is refused, even a rider on the target only, and so is a spell that damages its own caster (`test_brimming`). A debuff on the caster alone is allowed when the spell can land on no one else (`Self` with no area: `test_interstice`'s own slow). A proc's and a shield's triggers are not judged: they answer blows and events of the round.

At cast time (`Rejection::Preparation`, wire variant 27, also from the read-only `can_cast`): a spell that is not friendly-only; a two-sided spell (ADR 0106) at an enemy (it is allowed at a friend); a ground spell aimed outside the start room the caster stands in (`room_rect`), so no zone or anchor is laid out on the floor before the gates open. Nothing refused is held by the cast buffer for the round. Attacks (Pulse) are enemy spells: refused. **Auto attacks** do not swing in the phase (players' and pets').

Allowed, proposed: **Kinbond** and other links on allies; area and ground heals; shields; **summons** (raised in the room, held behind the gate like their owners, kept into the round); **stealth** (drawn in the phase, kept into the round, its "until broken" outlasting the phase; decided by the user, 2026-12-13); self buffs, self moves (held at the gate); anchors inside the room.

### The round starts

As the last phase tick ends (`start_round`), for every unit: all cooldowns ready (charges full), the GCD, school lockouts, diminishing returns and the swing timer reset. For every player: health to full, resources and resource timing (`Tempo`) to its class's start (ADR 0108). Health returns to full (decided by the user, 2026-12-13).

**Only long buffs carry** (decided by the user, 2026-12-13): an aura carries into the round, its time running on through the phase, when its full duration is at least `[round] preparation_carry_min_ms` (60 s, proposed) or it is untimed (bonds such as Kinbond, stealth: "until broken"). Shields and heals over time never carry, however long; every other aura (short buffs and defensives, a self-only slow) ends as the gates open: `AuraRemoved` reason `Expired` (no wire change), its `OnExpire` procs not fired (the phase took it, not its time). The rule reads each aura's spec (`carries_into_the_round`). No kit needs an aura-level override yet; one would be an ability field when a kit does. Kept as well: the proc ledger, summons and companions, ground areas and anchors, casts in progress (a timed cast completing after the reset pays then). Nothing harmful can land in the phase, so no debuff, control or threshold count exists to clear. "Until broken" links and stealth last `MAX_ROUND_TICKS + MAX_PREPARATION_TICKS`, so one cast at the phase's start outlasts the longest round.

### Wire, rejoin and the hub

- **Protocol 40:** `Welcome.preparation_ticks` after `round_ticks` (at most `MAX_PREPARATION_TICKS`; must be 0 for a hub world) and the `Preparation` rejection. Every `Welcome` carries it, so a seat rejoining mid-phase (or a spectator) learns it with the tick; the snapshot's tick tells where the phase stands. No snapshot field.
- **Rules 34.**
- **Durations** count the round only: a match report's `ticks`, the scoreboard's duration and the bots' time-limit check subtract the phase.
- A hub world has no rounds: no phase, ever (`set_preparation` refuses it, the decoder refuses a hub `Welcome` with one).
- Late joiners: a match starts only once every seat has joined (ADR 0061), so the phase never starts without them; a seat lost mid-phase rejoins as any rejoin.

### Presentation (Lane B, pending human review)

The page gets `preparationTicks` with each engine snapshot. The round clock shows its whole limit through the phase and runs after it. A **preparation countdown** under the round clock, in the round result's tier (`PreparationCountdown`): "Preparation", the whole seconds until the gates open in gold, and "Friendly spells only until the gates open", in a black stone border with no background of its own, sans-serif, palette colours only, its text following the UI scale; shown only while the match link is open, so no stale seconds while it reconnects. A refused cast says "After the gates open" on the action bar and "Only friendly spells until the gates open" as feedback.

### Bots

The shared policy (`arena_headless::policy`) learns the phase's length through `Memory::preparation_ticks` (bots from `Welcome`): until it ends a bot stands still and casts on itself the first spell of its kit that the phase allows, leaves a buff it does not already bear from itself, needs no ground point, summons, bond or companion and is ready; it tries nothing harmful. The headless preparation scenario checks it; the smoke test runs a 1 s phase so bots play both the phase and the round.

## Decided and proposed

Decided by the user: 15 s, from the data (2026-12-12); no frozen countdown before a phase, full health at the round start, stealth allowed and kept, only long buffs carry (2026-12-13).

Proposed (user to confirm):

- The carry minimum: 60 s (`preparation_carry_min_ms`).
- Summons and companions allowed in the phase and kept; anchors and zones only inside the caster's room.
- A debuff on the caster alone allowed; any damage, even to the caster, refused.
- Carried auras keep their time running (no pause, no refresh at the round start).

## Kit audit

Kinbond (Bloodbinder, M65) is a `FriendlyNotSelf` link: allowed. Kits are not built yet; when they are, any friendly spell carrying a harmful effect (a heal that also damages, a buff that slows its target) is refused in the phase by this rule, and any kit text promising otherwise needs the user. Nightblade stealth, companions (Wildkeeper's hound, raised at the round's creation) and Necromancer summons are allowed and kept.

## Consequences

- Fixtures: none new; the melee fixture's link, heal, area, ground, zone, movement and stealth spells are the subjects. The arena tests cover the length and the round clock, gates under walking, jumping and teleports, every casting rule above, no swings, the resets and what is kept, restore and the hash mid-phase, the hub; the carry rule (shield, heal over time and a short buff end; Kinbond and stealth stay; the minimum's edge), the countdown skipped with a phase; the protocol tests the `Welcome` layout and bounds and the rejection; the predictor test the gate predicted with no corrections; the session test a rejoin mid-phase.
- `Arena::restore` sets no phase; whoever restores a match sets it from its `Welcome` (the client's predictor and presented arena do).

## Alternatives considered

- **A server-side phase like ADR 0061's countdown.** No casting is possible while the arena does not tick, and Kinbond is the reason for the phase.
- **Phase state in the snapshot.** Redundant: the tick and the length tell it.
- **Confinement by spawn radius.** Every map has start rooms; their openings are the natural gates.
