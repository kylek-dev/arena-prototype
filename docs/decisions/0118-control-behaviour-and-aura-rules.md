# ADR 0118: Control behaviour and aura rules

Date: 2026-12-13. **Status: proposed (implemented on `auto/mech-control`, slice 1.15 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Amends [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (diminishing returns) with the user's rule; builds on [ADR 0099](0099-melee-auto-attacks.md) (the swing pause), [ADR 0102](0102-telegraphs-and-ground-zones.md) (zones), [ADR 0104](0104-immunity-break-free-and-parry.md) (immunity), [ADR 0110](0110-summons-and-pet-ai.md) and [ADR 0111](0111-companion-relays-and-mirror.md) (pets and relays), [ADR 0112](0112-stealth.md) (hidden units' events) and [ADR 0116](0116-spreading-and-consuming-damage-over-time.md) (strains). Mechanics M63 and M64 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md).

## Context

Until now a control's category fixed everything: an incapacitate broke on any damage, a fear fled from its caster and never broke, the rest held. The kits need more: Dread Visitation's fear breaks after 15% of health in damage after 0.5 s; Bristling Howl's fear runs from the hound; Pinned Shadows and Resin Bloom are roots damage does not break. On 2026-12-12 the user decided that **a control's behaviour is separate from its DR category**: "sometimes it could keep them still and make them immune and put them on fear dr, and it cannot break on dmg, sometimes it will break on any dmg and be on fear category... the effect is not tied to the category of DR". Each control names its DR category and, separately, whether damage breaks it (never, any damage, after a threshold with a grace), what the unit does (stands still, flees from the caster or another unit, moves freely) and whether it is immune while held. Category defaults: incapacitate breaks on any damage, fear and root after a threshold, stun never. An ability may override them.

M63 also asks for an aura on one target at a time per caster (Bloodless Swoon), a control that cures the caster's own auras on landing (Slumber Phial), strains that pass by units under the caster's incapacitate (Catching Fever), and Fume Flask's zone landing Toxic Dart's Sallow Fever.

## Decision

### The model

- **Category.** Still decides the DR kind (by `diminishing_returns.kinds`) and what is stopped: stun, incapacitate and fear take control away (no acting, walking or turning), silence stops spells, root walking, disarm weapon blows. Unchanged.
- **Behaviour** (`ControlRules`): `motion` (`Still`, `Flee`, `Free`), `flee_from` (`Caster`, `Companion`), `breaks` (`Never`, `AnyDamage`, `Threshold { percent, grace }`), `immunity` (a subset of ADR 0104's: `to`, `category`, `untargetable`, `pause_periodic`) and `cure_own_periodic`.
- **Defaults in data.** `[controls.<category>]` in `combat.toml`, required for all six: `motion`, `breaks`, optional `immune`. Shipped: stun `Still`/`Never`; incapacitate `Still`/`AnyDamage`; fear `Flee`/`Threshold 15% after 500 ms`; silence `Free`/`Never`; root `Still`/`Threshold 15% after 500 ms`; disarm `Free`/`Never`. The 15% and 0.5 s are the kit's numbers for Dread Visitation, used for every fear and root (proposed); a root defaulting to a threshold is proposed (the user named it, the numbers are not set).
- **Overrides.** An `ApplyCC` may set any of `motion`, `flee_from`, `breaks`, `immune`, `cure_own_periodic`; what it leaves out is the category's. Resolved once when the data loads, into each `SpellEffect::CrowdControl`.
- **What fits.** A stun, incapacitate or fear may be `Still` or `Flee`; a root only `Still`; silence and disarm only `Free` (they take nothing from walking). `flee_from` only on `Flee`, `Companion` only on an ability with a `relay`. Threshold percent 1–100, grace in whole ticks within the longest time and, on an `ApplyCC`, shorter than its `duration_ms` (its own grace or the category's; one as long would never count a blow). An immunity must grant something, list no `to` twice and give no category alongside `Damage`.

### Breaking

- **Any damage.** Every blow that strikes the bearer breaks it, a shield absorbing it or not, damage over time included (as incapacitates did).
- **Threshold.** Blows struck after the grace (from landing; a refresh starts it over) count, from anyone, shields taking them or not, damage over time included (Dread Visitation counts Soulwither's pulses; Slumber Phial says others' strains still break it). It breaks once the count reaches `percent` of the bearer's maximum health (at least 1). Blows in the grace are not counted.
- **Per aura, hashed.** The aura's `amount` holds the state: in the grace, the tick count at which the grace ends with bit 31 set (`GRACE_MARK`); after it, the damage counted (capped at `MAX_AMOUNT`). It is in the state hash, the snapshot and `Arena::restore`'s and the decoder's checks (a mark only on a threshold with a grace, its low bits within the control's longest time; a count below the bearer's threshold, which would have broken it; any non-threshold control holds 0). No new field, so the layout is unchanged.
- **Events.** As before: `AuraRemoved` reason `Broken` and `ControlBroken`. Its `by` credits the first unit whose blow struck the bearer that tick (in the rules' blow order), for a threshold too: not the unit whose blow crossed the threshold, nor the one that dealt the most of the count (the count is one sum, not kept per striker). The wire now accepts `Broken` for any control damage may break.
- **The swing pause and pets** (ADR 0099, 0110) now read the behaviour: they leave alone a unit under a control that takes control away **and** that damage may break (an incapacitate or a fear by default). A stun never breaks and a root does not take control away, so swings and pets go on at both. **Decided by the user, 2026-12-13**: keep swinging at rooted targets; swings and pets pause only on damage-breakable controls that take the target out of the fight (incapacitate, fear). ADR 0099 is amended to match.

### Immune while held

A held unit is immune as the control's `immune` says, through the existing immunity (ADR 0104): `Immunity::union` of its holds and its immunity auras. `untargetable` refuses every enemy's targeted cast (`Untargetable`), its caster's too. No new events.

### Fleeing from another unit

`flee_from = "Companion"`: the unit runs from the companion the ability's relay resolves through (Bristling Howl's hound), found anew each tick. When that companion is gone (dead, despawned, waiting to regrow), it runs from the caster instead; when the caster has fallen too, from where the caster lies (the existing fear rule). A fleeing unit also held still by another control stands.

### M63

- **One target at a time** (`one_target = true` on the ability, Bloodless Swoon): when its aura lands, the caster's auras of that spell on any other unit end (`AuraRemoved` reason `Cancelled`, accepted on the wire for such spells).
- **Cure on landing** (`cure_own_periodic = true` on an `ApplyCC`, Slumber Phial): after the control lands, every spell of which the caster has damage over time on the target is taken off it whole (all of the caster's auras of that spell, so a strain's slow or healing cut goes with its pulses; `AuraRemoved` reason `Dispelled`, no `Dispelled` event: no one dispelled). Blows are counted before the tick's applications land, so a strain's pulse in the landing tick strikes before the control exists and does not break it.
- **Spreading skips** a unit under its caster's control that any damage breaks (an incapacitate by default, Slumber Phial): the strain would break it.

### Fume Flask

`ApplyAura { ability, effect }` lands the aura that `ability`'s effect (counted among its leaves) leaves, as if that ability had put it on: same spell, same aura, refreshing either. Only plain lasting auras: damage or healing over time (not a finisher's), a slow, a damage or healing modifier; a harmful one only toward enemies, a helpful one only toward friends; only in a ground zone's rule on `Enter` or `Tick` (not `Inside`, not among an ability's own effects or a proc's: nothing else needs it, and only so are its landings always an area's, which `reveals` relies on). A strain landed so counts toward its host cap as a direct cast. Its events on a unit hidden from the recipient are withheld as an area spell's (`SpellId::lands_from_areas`: a spell some area spell's `ApplyAura` lands is treated as an area spell by `WireEvent::reveals`).

## Kit audit

38 enemy controls across 9 kits, all expressible. Overrides needed when those kits are built: Pinned Shadows (Nightblade) and Resin Bloom (Plague Doctor) are roots that say "Damage does not break it": `breaks = { type = "Never" }`. Roots that say nothing (Congealing Pool, Gravemire, Misplace, Chain Haul, Heaving Roots) and fears that give no number (Nightburst, Bristling Howl, Choir's "same 15% rule") take the defaults. Bristling Howl flees the hound, though TEMPLATE.md says a fear "runs from the caster" (this ADR overrides that line per ability). No kit holds still or grants immunity while held today. Pocket Fold's "can still take damage" fits a stun that never breaks. Fume Flask's own damage would break Slumber Phial; the kit names no exception. Cap wordings that differ from the area caps (Spindrift Ring's "2 nearest", Resin Bloom's "at most two", Choir and Heaving Roots' "a third is never caught", Congealing Pool's "fewer than 2") are not this slice's.

## Versions

`RULES_VERSION` 33, `PROTOCOL_VERSION` 39 (the byte layout unchanged: `amount` on control auras, `Broken` and `Cancelled` accepted more widely, `reveals` widened). The worst frames, every aura's amount at its widest: a hub world 25,056 bytes, a match with summons 20,813, with two-byte spell indices, within 32 KiB.

## Consequences

- Fixtures on `test_melee` (kit 125, the limit raised from 120): `test_hold` (a Fear-category hold, still, immune and untargetable, never broken), `test_startle` (a fear any damage breaks), `test_swoon` (one target, cures the caster's strains), `test_howl` (flees the hound) and `test_flask` (a zone landing `test_fever`'s strain). The headless controls scenario runs the hold, the cure, the swoon moving, a startle broken by a blow and the flask's landings.
- The spell table carries each control's `breaks`; the HUD's `{breaks}` tooltip placeholder says when damage breaks it (test spells' tooltips use it).
- The test Thornbind root now breaks past 15%, so a world session's busiest tick changed (blight pulses break it).

## Open items

- For the user: the 15% / 0.5 s numbers for every fear and root, and roots defaulting to a threshold at all.
- The HUD does not show a threshold's progress.

## Amendment (2026-12-13, Phase 3a Nightblade)

`ApplyAura` may also be one of an ability's own effects (a `Conditional`'s branches included), not only a ground zone's rule: Hollow Rend puts on the Nightblade's real Gloomscar, so a Gloomscar cast, a Hollow Rend and Twinfang Cut's refresh all start the one aura over and two never stack (the user's decision 3). The same checks hold (an ability and an effect that exist, a plain lasting effect, harmful toward enemies only), plus: never in a proc's or trigger's effects, and not on an ability at either side (`EnemyOrFriendly`) without an area. Harmful immunity refuses it as it refuses the named ability's aura. `RULES_VERSION` 38.

## Amendment: a unit's own damage (2026-12-14, proposed)

The Riftcaller's Brimming burns its bearer every second, and every blow on a unit counted: a burn broke the incapacitate on it and added to a fear's or root's threshold. Now a blow a unit deals itself never breaks the controls on it and does not count toward a threshold, for every class; blows from anyone else, an ally included, count as before. Nothing new is stored. `RULES_VERSION` 45.

## Amended 2026-12-21: damage over time breaks a control past its own share

The user: "all damage over time effects should break anything that's not a stun ... it should default to where all the damage over time effects just naturally break any CC that's not a stun". Asked how, they answered: "incap / fear -> should have a small threshold that would break the cc but shouldnt be immediately broken. also the roots should have a bigger threshold to break than the incap / fear but not too much". **Status: proposed** (built on `feat/tank-dummy`, the shares to tune).

- **`periodic_percent`.** A category in `[controls]` may name the share of its bearer's maximum health that damage over time (a `Periodic` pulse) must strike to break it. With `AnyDamage`, a direct blow still breaks it at once, and pulses are counted in the aura's `amount` until they reach the share. With a `Threshold`, a pulse counts toward that threshold `percent / periodic_percent` times over, so pulses alone break it at their share and blows at theirs, mixed in proportion. A grace still holds both off. 0, the default, keeps a pulse counting as a blow. A control that `Never` breaks ignores it.
- **The defaults.** Incapacitate 5%, fear 5% (its blows still 15%), root 8% (its blows still 15%). Stuns, silences and disarms never break. So an incapacitate is no longer broken by a single pulse: Bloodless Swoon, Kiln Flash and Drowsing Pollen now hold through a bleed's first ticks (Slagburn's alone no longer breaks Kiln Flash within its time). `cure_own_periodic` (Slumber Phial) is unchanged.
- **Tooltips.** `{breaks}` names the share: "any direct hit breaks it, and so does damage over time worth 5% of maximum health"; for a threshold, "(8% from damage over time alone)" (wording of 2026-12-25). The Bloodbinder's tooltips no longer say that its bleeds break Bloodless Swoon.
- Rules version 61.
