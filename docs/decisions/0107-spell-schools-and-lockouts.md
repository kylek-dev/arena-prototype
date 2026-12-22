# ADR 0107: Spell schools and per-school lockouts

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-schools`, slice 1.8 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0104](0104-immunity-break-free-and-parry.md) (`usable_while`, Break Free), [ADR 0105](0105-dispels.md) (the physical test for dispels) and [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (every number in data).

## Context

Matrix rows M23 (abilities usable while stunned, silenced or locked out), M32 (interrupt lockout by school) and M33 (school-specific lockout) had no rules: an interrupt locked its target out of **every** spell for its lockout, abilities had no school, and the loader could recognise a physical or martial ability only by `weapon = true` or `Physical` damage, so a damage-free martial shout, stance or stun had to be typed `None` by hand (ADR 0105). The template's interrupt rule is "interrupts lock out the interrupted spell's school, never every school". Kits also name damage of kinds the engine did not have (Sunwarden's radiant, the Rift's arcane, the Tidesinger's water).

## Decision

### Schools from data

- `combat.toml` lists `[[schools]]` in order: `id` (a capitalised word, not `None`, unique) and `physical` (default false); 1–16 (`MAX_SCHOOLS`, so a fighter's lockouts are a fixed array). Shipped, proposed: Martial, Blade and Weapon (physical); Umbral, Radiant, Shadow, Necromancy, Alchemy, Nature, Arcane, Rift, Beast, Blood, Tide, Song, Lifeblood (2026-12-14, below).
- Every ability names a `school` (required): one of the list, or `"None"` for a schoolless ability. Break Free is the one schoolless ability; no lockout stops it, so its `usable_while` no longer lists `Lockout`. An unknown school is refused with the list.
- Proposed schools for the existing spells: the Plague Doctor's Pulse, Rift Bolt and Quell Alchemy, Mend Nature; the test classes' weapon and `Physical` abilities Martial, their harmful spells Alchemy, their helpful and self spells Nature, with a few fixtures in Necromancy, Rift and Beast for the school tests. The engine takes a school as an index (`School(u8)`); its name and `physical` flag stay in the data.

### Per-school lockouts

- A fighter holds `Lockouts`: ticks left per school (`[u32; 16]`), replacing the single `lockout_remaining`. An interrupt that stops a cast locks **the stopped spell's school** for the interrupter's `lockout_ms` (in ticks); a cast with no school is stopped and locks nothing. Locks of different schools are independent, each counting down on its own; a second lock on a locked school keeps the longer time (a shorter interrupt never shortens it).
- A locked school refuses its spells (`Rejection::Silenced`, "Locked out", as before); spells of other schools stay castable. `usable_while = ["Lockout"]` makes an ability usable while **any** lockout of its school holds; it is refused on a schoolless ability (nothing to pass). Interrupt immunity is unchanged.
- Only timed casts can be interrupted, so a lock can only fall on a school of one of the fighter's timed spells: `Combatant::is_valid` (snapshot restore) refuses any other lock, and one longer than the longest cast time. The hash covers all sixteen timers.
- `CastInterrupted` is unchanged: its spell names the school locked and `by.lockout_ticks` the time.

### Martial for dispels

The physical-or-martial test of ADR 0105 adds a third clause: an ability whose school is `physical`. Its auras must be `None` or `Bleed`, so a damage-free martial ability is now recognised from data.

### Damage categories

`Radiant`, `Arcane` and `Water` join the closed `DamageCategory` enum (Physical, Shadow, Poison, Blood, Nature, Pet). Categories stay a closed list in the engine, not data like schools, because immunities, modifiers, cleanses and resilience name them and a category bit set must fit fixed state. The HUD has no per-category floating-text colours, so none were added.

### `usable_while` fixtures (M23)

The `test_melee` fixture gains `test_kick` (a Martial interrupt with its own lockout, for multiple-school tests) and `test_command` (a Beast self ability usable while silenced: a hound's command's shape until pets, slice 1.10). Sealed Phylactery's stun fixture (`test_seal`, Necromancy) passes a stun. Usable while moving (Sap Draught) stays in slice 1.13.

### Wire, events and HUD

- `FighterState.lockouts` replaces `lockout_remaining`: a list of (school index u8, ticks u32) in school order, only locked schools (one byte when none, the size of the old zero). Decoding refuses an unknown school, a zero time and an out-of-order or repeated school. The delta's `MASK_LOCKOUT` carries the whole list when it differs from the decay prediction. Worst case: 30,544 bytes with two-byte spell indices (was 30,357), under the 32 KiB frame.
- The client publishes each spell's `lockout` (seconds left on its school's lock that stops it). The action bar greys a locked spell under a dark veil with an arcane edge, its school's name over the time left; its status reads "<School> locked out · n s"; the tooltip names the school, and Quell's lockout comes from data. Proposed, pending human review (`docs/UI-REVIEW.md`).
- `RULES_VERSION` 22, `PROTOCOL_VERSION` 29.

## Consequences

- Kits write a school on every ability; an interrupt's effect depends on what it stops. Bot interrupt policy is unchanged (it reads whether its own attack or spell is locked).
- `arena-headless` with no arguments runs a schools scenario: Quell locks Rift Bolt's school, Pulse (same school) is refused, Mend (another) starts and a kick locks its school too, a third-school command and Break Free go through, and Pulse lands once its lock ends.
- **Not yet expressible, deferred:** hound commands as pet abilities (1.10); usable while moving (1.13). (An ability of two schools was deferred here; decided 2026-12-12 and built in slice 1.9, below.)

## Decided 2026-12-12 (built in slice 1.9, [ADR 0108](0108-resource-systems.md))

The user decided the Gladiator and Sunwarden items; each is a school flag or an effect field in data, never code by name:

- **A silence never stops Martial abilities**, like weapon blows: `silence_exempt = true` on Martial in `combat.toml`. A silence still stops every other school's spells and leaves weapon blows alone as before; a Martial lockout from an interrupt still applies.
- **Interrupts never lock out the Weapon school** (Disarm covers weapon blows): `lockable = false` on Weapon. An interrupt of a Weapon cast stops it but locks nothing; `lockable()` (the school fixtures' and the protocol's lock check) ignores such a school, and the loader refuses `usable_while = ["Lockout"]` on an ability of it (pointless).
- **Per-effect schools:** a `Damage` or `DamageOverTime` effect may name its own `school`, overriding the ability's for that effect: Crucible Blow is a Physical weapon blow, then a Radiant hit in the Radiant school. An effect with a school of its own that is not physical is not a weapon blow (a parry or disarm rule sees only the blow), and the dispel physical test reads it on its own; the cast's school (its lockout and its beat) stays the ability's. The melee fixture's `test_crucible` shows it.

## Amendment: the Sunwarden (2026-12-13)

- **`DamageTaken` may name its own `school` too**, as `Damage` and `DamageOverTime` do, so its dispel rule reads that school rather than its ability's: Crucible Blow is a Weapon blow whose debuff is Radiant and therefore Magic (the user's decision 2026-12-13: Radiant effects are Magic, weapon effects `None`). Without its own school the debuff would be a weapon technique's and never dispellable, and the loader refuses a Magic one. The effect's school changes nothing else (the debuff still raises the damage its target takes from every source). `RULES_VERSION` 39.

## Amendment: the Bloodbinder (2026-12-14, proposed)

- **Lifeblood**, the sixteenth school (the last `MAX_SCHOOLS` allows): the Bloodbinder's heals, saves, bonds, cleanse and self-heal. Its damage, control and Thinned Blood stay Blood, so an interrupt on a heal leaves its control, and the reverse (the kit's open question on one school locking the class down). A seventeenth school needs `MAX_SCHOOLS` raised (a rules and hash change). `RULES_VERSION` 46.

## Open items (for the user)

- Every school assignment above, the school list itself, and which schools are physical (Martial, Blade, Weapon).
- ~~Gladiator and Sunwarden: whether a silence should stop Martial abilities, and whether a Weapon lockout should exist at all.~~ Decided 2026-12-12: no and no (above).
- The Bloodbinder's "consider a shared lockout" for Exchanged Hearts and Opened Artery is a shared **cooldown** between two abilities, not a school rule; it is a kit question, and not expressible until shared cooldowns exist. The Tidesinger's "test a shared 1 s lockout" is likewise an undecided kit question, not part of schools.
- The lockout HUD look (palette arcane edge and school label).
