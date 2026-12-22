# ADR 0098: Diminishing returns, spell conditions and passives in matches

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-dr-conditions`, slice 1.1 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0092](0092-combat-data-files.md) (combat data files), [ADR 0094](0094-health-at-scale.md) (health at scale), [ADR 0095](0095-classes-and-per-player-kits.md) (classes and kits) and [ADR 0096](0096-spell-aware-combat-events.md) (spell-aware combat events).

## Context

The rules had diminishing returns, spell conditions, passive spell modifiers, critical strikes and resilience written and validated, but never called: every stun lasted its full duration however often it landed, `SpellCondition` read an empty list, and passives had no data. The kits of Phase 3 need all of them (Decapitate's gate, Mercy Dose's count scaling, Heartwood Mend's branch, every class's crowd control). Slice 1.1 wires them, adds their data format and validation, puts the new state on the wire and adds no class ability.

## Decision

### Diminishing returns

- **Per target and DR kind.** Each fighter keeps, for each of seven **DR kinds** (`Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm`, `Displacement`), how many applications landed within the current window and the ticks left in it (`arena_sim::diminishing`). Units hit by an area effect each keep their own state.
- **Which control belongs to which kind is data**: `[diminishing_returns.kinds]` in `combat.toml` names a kind for each of the six controls (`stun = "Stun"`, ... today, one kind each; two controls mapped to one kind share a counter). No control may map to `Displacement`, which is reserved for knockbacks, pulls and enemy teleports (slice 1.7 applies it; the state, hash and wire carry it now).
- **Steps and window from data.** The `n`th application within the window lasts `steps_percent[n]` of its full duration (`[100, 50, 0]`: full, half, immune; later ones use the last step). The window is `reset_window_ms` (20 s) **from the last application that landed**, not from the effect's expiry.
  - Why from the last landing: it needs no tracking of when each control ends (breaks, dispels and cleanses would all have to restart it), and it is the simpler rule to read in a tooltip. Proposed; the user may prefer from expiry.
- **A refresh never shortens a control.** When a caster reapplies its own control (same spell effect) at a diminished duration, the aura keeps the longer of what is left and the new duration; the reapplication still counts toward diminishing returns, and its events report the duration kept.
- **Immune applications do nothing**: they apply no aura, do not count and do not extend the window, and the rules emit `ControlResisted { reason: Diminished }`. An application whose step rounds its duration to 0 ticks is resisted the same way.
- **Same-tick order**: applications landing on one tick count in the rules' application order (completed timed casts, then new instant casts, each by actor index), so the outcome never depends on the order commands arrived in.
- **Death clears** a fighter's diminishing returns. The state is in `Arena::hash_state` (a count, then kind, applications, ticks left per running kind) and `Arena::restore` refuses states the rules could not hold (more applications than landing steps, a window with no applications or the reverse, a window longer than the reset window, any state on a fallen fighter).

- **Behaviour is not the DR kind (decided by the user, 2026-12-12; amended by [ADR 0118](0118-control-behaviour-and-aura-rules.md)).** A control's category gives its DR kind (by the mapping above) and what it stops; how it behaves is separate: whether damage breaks it (never, any damage, or past a threshold of health after a grace), what the held unit does (stands still, flees from the caster or another unit, moves freely) and whether it is immune while held. Each category gives defaults in data (incapacitate breaks on any damage, fear and root past a threshold, stun never) that an ability may override: a Fear-category effect may hold a unit still, make it immune and never break, and still count toward Fear diminishing returns. The user's words: "the effect is not tied to the category of DR".

### Conditions

- **Cast gates**: an ability's optional `conditions` list must all hold for the cast to start and complete; a failure refuses the cast (`InvalidTarget` on the wire, no new rejection). Kinds: `TargetHealthAbove` / `TargetHealthBelow { percent }` (exclusive, 1–99), `TargetHasAura` / `TargetLacksAura { ability, own }` (`own` = cast by the caster), `CasterHasAura { ability }`, `TargetStunned`, `TargetLostControl` (stunned, incapacitated or feared), and `Any` / `All { conditions }` (non-empty; at most three levels of `Any`/`All`, with plain conditions at the fourth). Conditions read the real auras on the fighters.
- **Per-branch effects**: `{ type = "Conditional", condition, then = [...], else = [...] }` resolves when the spell lands, against the state before that tick's combat. Branches hold no `Conditional` and no `Interrupt`. The effect limit of 4 counts the effects of both branches; an aura's effect index is its place in the spell's **leaves** (the effects with each `Conditional` flattened in place, `then` before `else`), so aura indices are stable whichever branch ran.
- **Count-scaled amounts**: `Damage` and `Heal` take an optional `scale = { per_aura, auras = [...], max }`: `amount` plus `per_aura` for each listed aura the caster has on the target, at most `max`.
- Every ability named by a condition or a scale must exist and leave an aura.

### Passives

Classes may list `[[passives]]` (`id`, `name`, one to four `effects`): `SpellDamage { ability, percent }`, `CategoryDamage { category, percent }`, `CastWhileMoving { ability }`, `GlobalCooldown { percent }` (50–200, not 100; at most one per kit). They apply to the class's kit (includes first) through the existing `SpellEffect` modifiers. Damage bonuses (spell and category, summed) join the caster's damage-done auras as one modifier, and the total is clamped to `modifier_limits`, so passives and auras together never pass `max_damage_percent`. The other passive modifiers in the code (summons, health restrictions, damage over time, area conversion) wait for their slices.

### Critical strikes and resilience

`[crit]` and `[resilience]` gain `enabled = false` and `crit.chance_percent`. With both off (shipped), matches are unchanged. When enabled, each direct damage effect rolls from a deterministic hash of the match seed, tick, caster, target, spell and effect (`Arena::seed`, 0 unless set; not in the state hash, like the layout). The server does not set a seed yet, and no crit flag is on the wire.

### Versions

`RULES_VERSION` 13 (diminishing returns, conditions, passives, the crit switch). `PROTOCOL_VERSION` 20: `FighterState.diminishing` after `auras` (a list of `(kind, applications, ticks left)` for each running kind, in kind order; out of order, repeated, unknown or empty entries refused), the delta mask becomes a `u32` with `MASK_DR = 1 << 16` (its varint is byte for byte the old `u16` below that bit; higher bits are refused), and `WireEvent::ControlResisted { actor, target, spell, control, reason }` after `Died` (`reason`: `Diminished`, `Immune` reserved). The state travels because the client checks each snapshot's hash against the fighters it decodes.

## Consequences

- Kits can now use gates, branches, count scaling and passives in data, and every crowd control in a match diminishes.
- Test fixtures only: `test_verdict` (Decapitate's shape), `test_mercy` (count scaling), `test_tend` (branch on an own aura) and the passive `test_keen_verdict` live in the test class. `arena-headless` with no arguments runs a scenario that stuns three times (full, half, resisted) and casts `test_verdict` until its gate refuses it.
- **Deferred:** the HUD does not show diminishing returns or resisted controls yet (slice 2.x); conditional interrupts are refused; `Displacement` waits for slice 1.7's movement effects.

## Open items

- **A dedicated cast-gate rejection.** A failed condition travels as `InvalidTarget`, so the HUD cannot say why (for example "target must be above 80% or below 20% health"). A `ConditionNotMet` rejection (a wire change) is wanted with the HUD work.
- **The match seed must travel before crits are enabled.** `Arena::seed` is not in snapshots, `Arena::restore` or the state hash, and the server does not set it. Before `crit.enabled` or `resilience.enabled` is turned on, the seed must be set per match and carried in snapshots and restore, so client prediction, replays and rejoins roll the same.
- Proposed for the user: the steps and window (`[100, 50, 0]`, 20 s), the window counting from the last landing, the one-kind-per-control mapping, crit chance 24%.

## Amendment: the Sunwarden (2026-12-13)

- **`TargetSlowedOrRooted`**, a new condition: the target bears a root or a slow (a negative movement speed aura; a stealth's own slower walk is no slow). Chainsweep's `Conditional` reads it for its larger Zeal. It reads the target, like the other target conditions, and joins the generated tables (`spells.js`, `spells.d.ts`). `RULES_VERSION` 39 (with the Sunwarden's kit).

## Amendment: the PlagueDoctor (2026-12-14, proposed)

- **`TargetAurasDamage`**, a new passive effect (`auras`, `percent`, optional `category`): the dealer's damage (of that category, if given) is raised by `percent` against a unit bearing the dealer's own auras of every listed ability (each in its kit and leaving an aura; not empty, not repeated; `percent` 1 to the largest damage modifier). It joins the dealer's damage bonuses like `CategoryDamage`, read against the target as the tick began, and applies to pulses of damage over time too (Virulent Load: +10% Poison damage against a target carrying both Sallow Fever and Wasting Ague, its ticks included; the user's proposed decision 4, to confirm). `RULES_VERSION` 44.

## Amendment: a passive with no modifier (2026-12-14, proposed)

The Wildkeeper's Through the Hound is a kit rule, not a modifier: its four single-target heals carry a `relay` through the hound (ADR 0111). A passive marked `kit_rule = true` lists no effects, so the class guide still shows it with its icon; any other passive still lists one to four, so one that lost its effects by mistake fails to load, and a `kit_rule` with effects is refused. `RULES_VERSION` 48 (46 on its first branch, renumbered when it joined the Tidesinger's line).
