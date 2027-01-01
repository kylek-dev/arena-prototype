# ADR 0105: Dispels

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-dispels`, slice 1.6 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0104](0104-immunity-break-free-and-parry.md) (removal of crowd control and damage over time, harmful immunity), [ADR 0103](0103-shields-and-modifiers.md) (shields, `RemoveShields`, `Dispelled`, shield triggers) and [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (every number in data). The kit rules the user decided on 2026-12-12 are in `docs/classes/TEMPLATE.md` ("Dispels").

## Context

Matrix rows M24 (enemy purge), M25 (dispel types and ally cleanse) and M26 (debuff transfer) had no rules. Ten kit abilities need them: Guardbreaker (every shield and the most recent buff), Scour, Rend the Ward, Lye Wash and Pare Away (purges by priority: shields, heals over time, other buffs), Burn Clean, Purging Salts and Draw Out the Venom (cleanses by damage category, roots and slows), Clearwater Rinse (any type plus roots and slows, a heal and a resource per effect), Clearing Refrain and Floodtide Canticle (one effect per ally of an area), and Shoulder the Wound (named Draw the Taint when this was written: two non-control effects moved to the caster at half time). Auras carried no dispel type; slice 1.4's `RemoveShields` stripped only shields.

The user decided (TEMPLATE "Dispels"): every harmful effect has a type (Magic, Poison, Curse, Bleed, None); physical and martial effects are never dispellable, except bleeds, which only abilities naming Bleed remove; Magic crowd control can be dispelled (crowd control follows its type), though a cleanse may leave crowd control; healing reduction is never dispellable; buffs are Magic or None and purges take them by type; the loader refuses a physical or martial effect typed other than None or Bleed and a healing reduction typed other than None; type colours on the HUD are an interface option, off by default.

## Decision

### Dispel types (M25)

- Every aura has a type: `Magic`, `Poison`, `Curse`, `Bleed`, or `None` (Rust `DispelType::Undispellable`). The ability names it (`dispel`) for all its auras; an effect that leaves an aura may name its own `dispel`, over the ability's (needed for Slagburn: a Radiant damage over time with a healing reduction). Each spell keeps the effective type per leaf (`Spell::dispels`), so an aura's type is static data and reaches the page without a wire change.
- A debuff may be any type; a buff only `Magic` or `None`. The loader refuses an aura without one.
- **Physical or martial** (from data): an ability with `weapon = true`, `Physical` damage, direct or over time, or (since slice 1.8, [ADR 0107](0107-spell-schools-and-lockouts.md)) a school marked `physical = true` in `combat.toml` (Martial, Blade, Weapon). Its auras are `None` or `Bleed`. A damage-free martial ability (a shout, a stance, a stun) is recognised by its school.
- ~~**Healing reduction** (a negative `HealingTaken`) is `None`: the loader refuses another type, and the rules treat every healing reduction as `None` whatever the data says.~~ Changed 2026-12-31, below: it has a type like any effect.
- **Proposed types for the existing spells** (for the user): `blight` Poison; `mark_of_ruin` Curse; `slumber`, `dread`, `hush` and `thornbind` Magic; `clout`, `wrench` and `hobble` None (physical); buffs `wellspring`, `quicken`, `fervor` and `bulwark` Magic. On the `test_melee` fixture: `test_venom` Poison; `test_hex`, `test_brand`, `test_nova` and the area, ground and immunity test debuffs Magic; `test_gash` Bleed with its healing reduction `None`; `test_sear` (a healing reduction) None; `test_melee_sap`, `test_sweep`, `test_challenge`, `test_bash` and `test_interstice` None; shields, heals over time and `test_bled_thin` Magic; immunities (`test_vanish`, `test_seal`, `test_antidote`, `test_unchain`) and the parry stance `test_guard` None. The frozen 0.2 fixture carries the same. The PlagueDoctor's four spells and Break Free leave no aura.

### Cleanse (M25)

- `Cleanse { types, categories, roots_and_slows, include_control, max, order, transfer_percent, on_each }` is helpful (allies, untargetable allies included). It takes a debuff of a type other than `None` when its type is in `types`, it is damage over time of one of `categories`, or, with `roots_and_slows`, it is a root or a slow (whatever its type).
- A bleed only when `types` names `Bleed`: a cleanse of the other three types, or of the `Blood` category, leaves it.
- Crowd control (stun, incapacitate, fear, silence, root, disarm) follows its type, so a Magic stun is cleansed and a physical stun never is. `include_control = false` (default true) leaves crowd control, for kits whose text says "not crowd control"; a root still goes to `roots_and_slows`. This replaces the first draft's "never loss of control or silence".
- Order: at most `max` (1–16, all without); a cleanse that cannot take every match picks at random (changed by the user 2026-12-12, below), or newest or oldest first by landing order when the data says `order = "Newest"` or `"Oldest"` (a refresh keeps its place). It acts after the tick's auras land (with `RemoveControls`), so a debuff landing in the same tick goes too.
- Each aura taken sends `AuraRemoved` (`Dispelled`) then `Dispelled`, and fires `on_each` once: `{ to = "Bearer" | "Caster", effects }` holding a `Heal` without `scale` (by the healing pipeline, as the state was when the tick began) or a `GainResource` (to the `Caster`, with the tick's other gains). Clearwater Rinse's 3% heal and 5 Cadence per effect are this, once Cadence exists (1.9).
- Burn Clean is `categories`; Purging Salts is two cleanses (`categories = ["Poison", "Nature"]`, then `roots_and_slows = true, max = 1`); Draw Out the Venom `categories = ["Poison", "Blood"], roots_and_slows = true` (its Blood category takes no bleed unless it also names `Bleed`).

### Transfer (M26)

- `transfer_percent` (1–100, a `FriendlyNotSelf` ability without an area, with `include_control = false` and no `roots_and_slows`) moves each aura taken onto the caster with that percent of its remaining time, rounded down (0: it just ends). The moved aura keeps its spell, effect and **original caster**, who stays its source (its damage, events and kill credit). If the caster already holds that caster's same aura it is refreshed, keeping the longer time.
- Events: the removal (`AuraRemoved` `Dispelled`, `Dispelled`) on the friend, then `AuraApplied` or `AuraRefreshed` on the caster with the original caster as actor.
- Nothing moves onto a fallen caster, and an aura the caster's immunity would refuse is not taken (it stays on the friend). Shoulder the Wound is `types` (all four), `include_control = false`, `max = 2`, `transfer_percent = 50`, `include_healing_reduction = true`.
- **Healing reduction in a transfer (decided by the user 2026-12-12):** a transfer whose data says `include_healing_reduction = true` moves healing reductions too, like any other effect it takes (~~newest first~~ picked with the rest, at random when `max` leaves some behind since 2026-12-12, within `max`). It is a transfer, not a dispel: a healing reduction stays typed `None`, and no plain cleanse or purge takes it; the loader refuses the flag on a cleanse without `transfer_percent`.

### Purge (M24)

- `Purge { types, priority, max, order, on_each }` is harmful (`Enemy`). `types` names the buff types it takes; since buffs are `Magic` or `None`, only `Magic` is accepted. `priority` lists tiers once each: `Shields`, `HealsOverTime`, `Buffs` (every buff). It takes from the first tier, then the next, ~~newest first within a tier~~ at random within a tier it cannot take in full (since 2026-12-12, below), at most `max` in all. `None` buffs and debuffs are never taken.
- It acts where `RemoveShields` did, before the tick's blows, so a stripped shield absorbs nothing; a stripped shield fires its `on_removed`. `on_each` goes to the `Caster` only (Rend the Ward's Soul, once souls exist in 1.9).
- An enemy under `Harmful` immunity refuses it (`Immune` with the spell as source).
- **"All absorbs plus one buff"** is two purges: `{ types = ["Magic"], priority = ["Shields"] }` then `{ types = ["Magic"], priority = ["Buffs"], max = 1 }` (Guardbreaker). Lye Wash and Scour are `["Shields", "HealsOverTime", "Buffs"]`, Pare Away `["Shields", "Buffs"], max = 1`.
- `RemoveShields` is removed; `test_guardbreak` is migrated (it now also takes the newest other buff, matching the kit).
- Cleanses and purges are not allowed in a `Conditional` branch or a zone rule.

### Wire (`PROTOCOL_VERSION` 27)

- No byte layout changes. `Dispelled` and `AuraRemoved` (`Dispelled`) are now sent for any buff a purge took and any debuff a cleanse took; decoding accepts a `Dispelled` whose spell purges and whose aura's spell leaves a buff, or whose spell cleanses and whose aura's spell leaves a debuff (plus the removals of protocol 26), and an `AuraRemoved` `Dispelled` of any aura. The version is bumped because decoding accepts what it refused.
- Events per aura taken: `AuraRemoved` (`Dispelled`) and `Dispelled`; plus a `Healed` per `on_each` heal; plus, for a transfer, the move's landing on the caster (`AuraApplied` or `AuraRefreshed`, preceded by an `AuraRemoved` (`Replaced`) when the caster's sixteen slots are full and the aura with the least time left gives way; a `ControlApplied` would follow a moved crowd control, which a transfer never takes). A cast takes at most `MAX_AURAS` (16) auras from one unit, so one dispel adds at most 16 × (2 + its `on_each` heals + 2) events (the last 2 for a transfer only). Ticks with many dispels are bounded by the existing event limit (`MAX_EVENTS`): `fit_events` trims aura bookkeeping first, so the frame stays within its size limit; that trimming is unchanged.
- The largest server frame is measured with a fixture kit of up to 56 abilities (`MAX_FIXTURE_KIT_ABILITIES`, was 48): 26,093 bytes, 27,837 with two-byte spell indices; the 32 KiB limit holds.

### Client (pending human review)

- The engine reports each aura's type to the page (`dispel` in the aura JSON, from the data; no wire change). The generated spell tables carry purge `types`, cleanse `includeControl` and effects' own `dispel`.
- Tooltips always name the type, in its colour: a debuff "Magic", "Poison", "Curse", "Bleed" or "Cannot be dispelled"; an enemy's buff "Magic: you can purge this" (the player's kit, from the generated tables, has a purge of that type), "Magic", or "Cannot be purged". The player's and allies' buffs say nothing. Each icon's accessible name includes the same words.
- The interface option "Colour buffs and debuffs by dispel type" (`auraDispelColours`, off by default): on, a debuff's whole inner line takes its type's colour (Magic `--pal-sky-5`, Poison `--pal-leaf-5`, Curse `--pal-arcane-5`, Bleed `--pal-ember-3`, None `--pal-night-9`) instead of ember or arcane, and an enemy's buff the player can purge takes Magic's. Off: edges exactly as before. The layout editor's sample debuffs show one of each type.

### Fixtures

On `test_melee` only (a fixture may hold 56 abilities): `test_hex` (Magic Shadow damage over time), `test_gash` (a Bleed: Blood damage over time, and a healing cut typed `None`), `test_renew` (a heal over time), `test_rinse` (two Magic effects, crowd control included, a heal and Energy per effect), `test_salts` (Poison and Nature damage over time, then one root or slow), `test_lye` (shield, then heal over time, then buff, one), `test_pare` (a shield, else the newest buff) and `test_shoulder` (once `test_draw_taint`: two non-control effects of any type, healing reductions included, to the caster at 50%). Test values. `arena-headless` with no arguments also runs a dispel scenario.

### Versions

`RULES_VERSION` 20. `PROTOCOL_VERSION` 27.

## Consequences

- Kits write cleanses, purges and transfers as data; ABILITIES §4.7 describes the fields. Every aura must say how it is dispelled.
- **Not yet expressible, deferred:** Rend the Ward's Soul and Clearwater Rinse's Cadence (resources of slice 1.9; `GainResource` works for existing class resources); Gnaw Away (a hound's command, 1.10); ~~Floodtide Canticle's cleanse on channel completion (1.13).~~ Done in 1.13b ([ADR 0115](0115-channels-and-casting-while-moving.md)): a channel's `on_complete`; Clearing Refrain's one effect per ally works as `Cleanse { max = 1 }` with the ability's area. Pets in cleanses (1.10). ~~The martial school in the physical test (1.8).~~ Done in 1.8 (ADR 0107): physical schools.
- **Kit text in conflict with the decided rules (for the user):** ~~Draw the Taint lists "healing reduction" among what it moves; healing reduction is never dispellable, so the transfer leaves it.~~ **Decided by the user (2026-12-12):** renamed Shoulder the Wound; the transfer may move healing reduction (`include_healing_reduction`, above). Draw Out the Venom's "Blood damage over time" takes no bleed unless the kit names Bleed.

## Open items

- Proposed for the user to confirm: every type above (immunities and the parry stance `None`, other buffs `Magic`); the physical test (`weapon` or `Physical` damage); roots and slows by `roots_and_slows` whatever their type; a transfer leaving on the friend what the caster's immunity refuses; a moved aura refreshing the caster's own copy to the longer time; `include_control` defaulting to true.
- **Purge before damage (for the user):** purges act before the tick's blows (where `RemoveShields` did), so in an ability that damages and then purges (Scour, Lye Wash: "damage, then removes"), the damage lands after the shield is gone and reaches health, not the shield. If the kits mean the blow to hit the shield first, the purge would need to move after damage; kept as is for now.
- A transfer needs `include_control = false` and no `roots_and_slows` (the loader checks it), so it never moves crowd control.
- ~~Mithridate's fixture (`test_antidote`) removes only Poison damage over time (M19: "its category's"); the kit text says "removes all damage-over-time effects ... strongest against bleed-heavy melee", which conflicts with "physical effects and bleeds are never dispelled except by abilities naming Bleed".~~ **Decided by the user (2026-12-12):** a self-defensive whose kit text says it removes all damage over time removes all of it, bleeds included (`RemovePeriodicDamage` with no `category`; it is a removal, not a dispel, so the Bleed rule does not apply). `test_antidote` now takes every damage over time; the optional `category` stays for kits that name one.
- For human review in the browser (`docs/UI-REVIEW.md`): the type colours (Poison's green sits near the jade buff line), the tooltip words and the option.

## Changed by the user, 2026-12-12

- **A removal that cannot take everything picks at random.** A cleanse (and a transfer, Shoulder the Wound) whose `max` leaves some of its matches behind picks which to take at random; one that can take every match takes them all, newest first in event order. `RemovalOrder::Random` is the new default; `order = "Newest"` and `"Oldest"` remain for a kit that names an order.
- **Purges keep their tiers and are random within one (decided here to match).** A purge still empties its first tier before the next; within the tier it cannot take in full it picks at random. The same reasoning holds: when not everything goes, a random pick is better than a fixed one an opponent can play around. Kit texts that say "newest first" for a purge or a cleanse (Pare Away, Scour, the Wildkeeper hound's strip, Burn Clean) read as random under this rule unless the user keeps their order; their data may then say `order = "Newest"`.
- **The draw is the match's seeded random**, the same one critical strikes and resilience roll from (ADR 0098): an FNV hash of the match seed, the tick, the caster, the target, the spell, the effect's leaf, a salt of its own and the draw's number. Picks are a partial Fisher-Yates shuffle of the matches in landing order, so the same seed and inputs take the same auras on the server, every client and in replays, independent of command order. Draws run on across a purge's tiers.
- `RULES_VERSION` 26; no wire change (`Dispelled` and `AuraRemoved` already name what went). The headless dispel scenario checks the draws of its seed (0).

## Changed by the user, 2026-12-13

- **Breaking shields is not a dispel.** Guardbreaker breaks every absorb shield on its target, whatever the shield's dispel type (a `None` shield too), then purges one Magic buff at random. A new effect, `BreakShields` (ABILITIES §4.7), takes every shield; a `Purge` still takes only buffs of its `types`, so dispel-type rules do not apply to the break. Harmful immunity still refuses it ([ADR 0104](0104-immunity-break-free-and-parry.md)). Each shield ends `Broken` (no `Dispelled`) and fires its `on_removed`; the break acts with the purges, in the order queued, before the tick's blows. Fixtures: `test_iron_ward` (a `None` shield) and `test_shatter` (Guardbreaker's shape); `MAX_FIXTURE_KIT_ABILITIES` rises from 125 to 128 for them. `RULES_VERSION` 36; no wire change (`AuraRemoved` already carries `Broken` for a shield).

## Changed by the user, 2026-12-31

From the class redesign ([ADR 0231](0231-nine-classes-nine-ways-to-fight.md)): one spell leaves one buff or debuff, and a dispel removes all of it.

- **A healing reduction has a dispel type like any effect.** The loader no longer refuses one typed other than `None`, and the rules no longer force it. One typed `None` still stays. Slagburn's is now `Magic`, as its burn is. The class kits not yet redesigned keep `None` in their data.
- **What one spell of one caster left on a unit goes as one.** A cleanse or purge that takes one of these auras takes the others of the same dispel type with it, also where its rule would not match them alone (Burn Clean takes damage over time, and Slagburn's healing reduction goes too). It is a single removal: one of its `max`, one random draw, one `Dispelled` and one `on_each`; each aura still sends its own `AuraRemoved`. Auras of another type stay (a bleed's `None` healing reduction), another caster's too, and crowd control stays when the cleanse says `include_control = false`.
- **Transfers are unchanged**: they move auras one by one, and a healing reduction only with `include_healing_reduction = true`, then whatever its type.
- **Not dispels, unchanged:** `RemovePeriodicDamage`, `RemoveControls` and `BreakShields`.
- No wire change. The rules changed, so `RULES_VERSION` rises with the class redesign.
