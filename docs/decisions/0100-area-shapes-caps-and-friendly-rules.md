# ADR 0100: Area shapes, target caps and friendly target rules

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-area`, slice 1.3a of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0092](0092-combat-data-files.md) (combat data files), [ADR 0096](0096-spell-aware-combat-events.md) (spell-aware combat events), [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (diminishing returns and conditions) and [ADR 0099](0099-melee-auto-attacks.md) (the melee test fixture).

## Context

The class template decided on 2026-12-12 that area effects are limited: area damage hits at most 3 enemies, area crowd control at most 3, area heals at most 3 allies, nearest to the centre first; every area damage ability has a cooldown of at least 15 s and there is no passive cleave; each unit an area crowd control hits gets its own diminishing returns. Thirty-odd kit abilities need an area (matrix rows M07 and M08), and two kits need friendly target rules (M12): the lowest-health ally within a radius, and a "Friendly (not self)" target. The rules had a `Spell::area_radius` that nothing read and caps in `combat.toml` that nothing used. Slice 1.3 was split in three: this slice (shapes, caps, filters, friendly rules), 1.3b (ground-point targeting and ground circles) and 1.3c (telegraphs and lasting zones).

## Decision

### Data

- An area is a property of an ability: an optional `area` table (`docs/ABILITIES.md` §3.2) with a `shape`, `affects` (`Enemies`, `Allies` with the caster, or `Both`), `max_targets`, `order` (`Nearest` by default, or `LowestHealth`) and `filters` (§5 conditions read with each unit as the target). With an area, every effect applies to each unit picked, in pick order, and not to the target alone; the target still places or aims the area and is validated as before.
- Shapes: `AroundCaster { radius_mm }`, `AroundTarget { radius_mm }`, `Cone { radius_mm, angle_degrees, aim }`, `Line { length_mm, width_mm, aim }` and `Chain { jump_radius_mm }`, with `aim` `Facing` (the caster's facing as the spell resolves; the first rule to read facing) or `Target` (toward the target). A line that hits only the first unit is a line with `max_targets = 1`; no separate flag. A chain jumps `max_targets − 1` times; no separate jump count.
- **Around another unit:** the rules' `Shape::Circle` is placed at any position the arena resolves (`area::Placement::centre`); slice 1.10 adds the data shape that names a unit kind (a summon) and resolves its position, with no change to selection.
- The target type `FriendlyNotSelf`: a friend other than the caster; a cast at oneself is refused as `InvalidTarget`. The client sends it at the selected friend, or at the player when none is selected so the server's refusal names why.

### Validation (rules the data can be checked against)

- `max_targets` from 1 to the global cap of everything the ability does: `area_caps.damage` with damage or damage over time, `area_caps.crowd_control` with crowd control, an interrupt or a slow (the template counts slowing fields as area crowd control), `area_caps.heal` with heals; the roster size (44) otherwise. With `affects = "Both"` allies and enemies count together against the cap.
- An ability that can damage more than one enemy has a cooldown of at least `area_caps.min_damage_cooldown_ms` (new in `combat.toml`, 15 s, proposed). Passives and auto attacks have no area, so passive cleave cannot be written.
- With an area, its side decides what may harm or heal: harmful effects (damage, damage over time, crowd control, interrupts, and in an area also slows, less damage done and more damage taken) need `Enemies`, heals need `Allies` (a `Self` nova may stun enemies). `Both` is left for buffs, capped by the roster size alone.
- A class's kit, included classes' abilities counted, holds at most `MAX_KIT_ABILITIES` = 33 (TEMPLATE.md's category maxima: 8 + 9 + 6 + 4 + 6), so a full hub world's snapshot stays within the server's frame (below). Shapes placed on or aimed at the target are refused on `Self` abilities; a chain must start on its target's side and jump nearest first; sizes are 1–65,535 mm and cones 1–180°.
- **Not data rules:** the template's per-role counts (how many area damage or area crowd control abilities a kit has), "melee area damage is situational", "weaker than single target" and "at most one team zone" are kit-review matters; they stay in the kit reviews, not the loader.

### Selection

1. Candidates: every living unit on the affected side (actor parity in a match, slot teams in a hub world; vacant slots never) meeting every filter.
2. Inside the shape and in line of sight (the map's `line_of_sight`, as for casts) of where the area starts: a circle's centre, a cone's or line's apex at the caster, a chain's previous link. A unit is its position, as ranges are; a unit on an edge counts as inside, within rounding (a cone's half angle to about 0.005°, a line's or an aimed cone's direction to about 1/16384 of the distance across a diagonal).
3. Ordered: the target of `AroundTarget` (and a chain's first link) before all, then by `order`, then nearer to the centre, then the lower actor index; cut at `max_targets`. A chain whose target does not qualify (a filter fails) hits nothing.
4. Everything reads the state before the tick's damage, so simultaneous casts never see each other and command order never matters.

### Geometry in integers

- Positions are integer millimetres; distances are compared squared in `i128`, never rooted.
- Directions are unit vectors scaled by 2¹⁴: from the facing by a fixed-point sine (the binary angle folded to the first octant, Taylor series in Q32 to the x⁷/x⁸ terms, error below 4 × 10⁻⁷ before rounding), or toward the target by an integer square root of the squared length scaled by 2²⁸. No floating point anywhere, so every machine picks the same units (the state hash and the order-independence test cover it).
- A cone tests `v·d ≥ 0` and `(v·d)² ≥ |v|² cos²(half angle)`; the half angle is the full angle × 65536 / 720 rounded to a binary unit (about 0.0055°). A line tests the projection along the direction (0 to `length`) and twice the cross product against `width`, both scaled by the direction's length.

### Effects and events

- Each picked unit takes the effects as a target would: a `Conditional` decides per unit, scaled amounts count that unit's auras, crits roll per unit, crowd control counts toward that unit's own diminishing returns (already per fighter since ADR 0098), and each hit, heal and aura is its own `Hit`, `Healed`, `AuraApplied` or `ControlApplied` naming the spell.
- **No area event yet:** the client draws nothing for areas today; a marker or `AreaResolved` event waits for telegraphs (1.3c) or the visual registry (2.3).
- The tick's heal list is now unbounded (a `Vec`), since an area heal adds one heal per ally.

### Friendly rules (M12)

- "The lowest-health ally within a radius" is an area: `AroundCaster` with `affects = "Allies"`, `order = "LowestHealth"` and `max_targets = 1`; health fractions are compared exactly by cross-multiplying, ties to the nearer, then the lower actor. The caster counts as an ally; Sun Tithe's "self only when no other ally is in range" waits for its slice (procs, 1.4 and 1.13).

### Fixtures

- The area test spells (`test_nova`, `test_burst`, `test_cone`, `test_sweep`, `test_line`, `test_lance`, `test_chain`, `test_brand`, `test_reap`, `test_mend_ring`, `test_tithe`, `test_succor`) are on the `test_melee` fixture class, which is never offered to players or bots, so the default `test` class and every shipped match play as before. They cost nothing; their numbers are test values, not a design.
- `arena-headless` with no arguments also runs an area scenario: a burst, a nova, a chain and an area heal in a 3v3 on the colosseum, checked against the data.

### Frame size

Many spells cooling down at once are what grow a snapshot. A full hub world (44 fighters, each with 33 cooldowns at the longest time data allows, every diminishing-returns kind running, 16 auras, a cast, and 256 events) is the worst case `arena-protocol`'s tests measure against the frame limit (`the_largest_world_snapshot_fits_a_frame`), with room for data of up to `MAX_SPELLS` spells (two-byte spell indices). The server also refuses to send a frame over the limit: it logs an error, counts it (`frames_oversized`) and sends nothing, since the client would drop the connection.

### Versions

`RULES_VERSION` 15. `PROTOCOL_VERSION` 22: no message changes (picks become the existing events, and the data version names the new spells), but the server frame limit (`MAX_SERVER_FRAME`) rises from 16 to 32 KiB. With 33-ability kits the measured worst case, a full hub world, is 16,572 bytes, about 18.1 KB with data of more than 127 spells (two-byte spell indices), over 16 KiB; 32 KiB leaves room for later fields. A client of protocol 21 would refuse such frames, so the limit is part of the contract.

## Consequences

- Kits (Phase 3) write their area abilities as data. Ground circles and ground aiming (1.3b), telegraphs and zones (1.3c) and areas around summons (1.10) build on the same selection.
- **Deferred:** per-effect targeting inside an area (Twilight Reel's smaller damage on the others, Rolling Breaker's damage on the first only), a filter that exempts the main target (Millwheel), unit-kind filters (Pack Oath's hound, 1.10), an `AreaResolved` event for visuals, area shapes and caps in the page's spell table and tooltips (2.2), and body radius in area tests.

## Open items

- Proposed for the user: the 15 s area damage cooldown floor as data, a slow of enemies counting as area crowd control for the cap, units as points (no body radius) on area edges, and the caster counting as an ally of its own area heals (TEMPLATE.md says "the healer included").
