# ADR 0102: Telegraphs and ground zones

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-zones`, slice 1.3c of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0101](0101-ground-point-targeting.md) (ground points), [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (area shapes, caps and filters), [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (diminishing returns) and [ADR 0096](0096-spell-aware-combat-events.md) (the event vocabulary).

## Context

Matrix rows M10 (telegraphs: an area that acts after a visible delay) and M11 (ground zones: an area that lasts, with effects while units stand in it) had no rules. Every area acted on the tick its cast landed and then was gone. Kits need both: a delayed blast to dodge, a heal or damage circle that pulses, a slowing mire, a field whose first units are rooted once.

## Decision

### Data (all in the ability's `area`)

- `delay_ms` (default 0): the area acts this long after the cast lands, whole ticks, at most 10 s. `warn_ms` (default 0, at most `delay_ms`): the last part of the delay drawn as a warning. A `Chain` cannot be delayed (it has no fixed place).
- `zone = { duration_ms, interval_ms, slots, rules }`: after acting (at once, or after the delay) the area stays for `duration_ms` (1 ms to 60 s, whole ticks). Zones are circles. `slots` is `Nearest` (default: each tick the area's cap goes to the eligible units nearest the centre) or `FirstIn` (holders keep their slot while they stay eligible; a free slot goes to the next unit in area order). The area's `max_targets` is the zone's slot count.
- `rules`: each `{ when, affects, linger, effects }`. `when` is `Tick` (every `interval_ms`, required with a `Tick` rule, and the duration must be a whole number of intervals; the last pulse is on the final tick), `Inside` (auras held while inside), `Enter`, `FirstEnter` (once per cast per unit), `Leave` or `End` (on the holders when the zone ends). `affects` narrows a `Both` area to one side; it defaults to the area's side and may not widen it. `linger` (only on `Inside`) keeps the aura its own `duration_ms` after leaving; otherwise an `Inside` aura is taken off on leaving or when the zone ends, and its `duration_ms` is only the refresh length while inside.
- `Inside` rules hold only modifier auras (movement speed, damage done, damage taken). Crowd control goes in `Enter`, `FirstEnter`, `Tick` or `End` and diminishes per unit as any control does. Rules hold no `Conditional` or `Interrupt`.
- An ability with a zone may have no `effects` of its own. Its rules' effects count as the ability's: toward the 1.3a caps (a zone's slow is area crowd control, capped so), the area damage cooldown, the harmful and helpful side checks per rule side, and the effect limit, which rises from 4 to 8 (`MAX_SPELL_EFFECTS`); each rule's effects are numbered after the ability's own.
- A kit holds at most `MAX_FIGHTER_AREAS` = 4 telegraphed or zone abilities (counting `includes`), and at most one team zone (TEMPLATE.md): a zone with a rule reaching allies (`Allies`, or a `Both` area's default) that holds a negative `DamageTaken`. The loader refuses more of either. A heal zone is not a team zone.

### Rules

- **Fixed in place.** An area's centre is fixed when it lands: the point, or the caster's or target's position at that moment. A delayed cone or line keeps its apex at the caster and its aim as an angle. Nothing follows a unit; an area anchored on a unit is slice 1.10.
- **Positions when it acts.** A telegraph picks its units on the tick it acts, from where they stand then, with sight from its centre, by the area's caps, order and filters (no unit comes first). Stepping out during the delay dodges it.
- **Timing.** An area placed on a tick first counts down the next tick: a telegraph with delay D acts exactly D ticks after its cast, emits `AreaResolved`, applies the ability's effects and then becomes its zone, if any, for the full duration. A zone's step runs after damage and healing over time and before auto attacks.
- **Each zone tick, in order:** work out the holders; holders that lost their slot alive (walked out, or, in a `Nearest` zone, pushed out of the cap by nearer units) get the `Leave` rules and let go of the `Inside` auras; new holders get the `Enter` rules (on every entry), then the `FirstEnter` rules if they never entered this cast; every holder's `Inside` auras are kept up silently, started over once half their time has gone (so a snapshot delta resends one about twice per aura length, not every tick), or applied with `AuraApplied`; on interval ticks the `Tick` rules fire on the holders; on the last tick the `End` rules fire on the holders, they let go of the `Inside` auras and the zone is gone. Letting go takes non-lingering auras off (`AuraRemoved`, `Expired`) and starts lingering ones over at their full time, whatever side the unit is on by then. A fallen holder simply stops holding: no `Leave`.
- **Sources.** `Tick` hits and heals use the periodic source (`Source::Periodic(spell)`, as damage and healing over time); every other rule uses the spell's own source.
- **Replacement.** One area per spell per caster: a new cast of the same spell replaces the old area. A replaced zone does not fire its `End` rules; its holders let go of its `Inside` auras, and any it queued that tick for a unit just entering are dropped. If the list were full (never, given the kit limit) the oldest is dropped.
- **Caster death.** Telegraphs and zones outlive a fallen caster, as damage over time does. A hub `leave`, `occupy` or respawn resets the fighter and drops its areas (a respawn first has each zone's holders let go of its `Inside` auras; a leave drops every aura the leaver cast, as before); leaving or a new occupant also clears that seat from every zone's holders and first-entry record.
- Each caster's areas are part of its state (`Combatant.areas`), checked by `Combatant::is_valid` (known spell, one per spell, stage and timer within the data, holders within the cap and the roster, centre in bounds, aim only on a cone or line) and covered by the state hash. Replays and restores are exact.

### Wire (`PROTOCOL_VERSION` 24)

- `areas` follows `engaged` on each `FighterState`: a list of at most 4 `(spell, x, z, aim, stage, remaining_ticks, holders, entered)`, stage 0 telegraph or 1 zone; decoding refuses a longer list or another stage, and the rest through `Combatant::is_valid`. In a delta it is sent behind `MASK_AREAS` (bit 19) only when it differs from the previous areas counted down (an area reaching 0 drops out of the prediction), so a quiet zone costs nothing.
- One new event, `AreaResolved { actor, spell }` (variant 19), refused unless the spell is telegraphed. Entering, leaving and a zone ending are visible through aura events and the state.
- `fit_events` drops aura bookkeeping first, then periodic hits and heals (over time and zone ticks; health is in the state), latest first, then the latest of the rest, always keeping `Finished`.
- `WireSource::Periodic` is valid for a spell whose zone `Tick` rule damages or heals.
- The client's movement prediction strips areas; they are the server's.
- The largest server frame (a full hub world of `test_melee` fighters, each with its four areas at the widest: a telegraph and three zones far out with full slots naming the last seats) measures 20,009 bytes, 21,753 with two-byte spell indices (from 17,157 and about 18.7 KB); the 32 KiB limit holds.

### Client

- A decal per area on the floor: a ring with a translucent fill, the circle's size, ember (`ember-2` to `ember-5`) for an enemy's area and teal (`teal-2` to `teal-5`) for an ally's or the player's. A telegraph is a thin bright ring with a faint fill; in its warning phase the ring and fill brighten; a zone has a wider, darker ring and a fuller fill. Under the reticle, each decal at its own small height so overlaps never z-fight. Cone and line telegraphs are not drawn yet.

### Fixtures

- On `test_melee` only: `test_ground_flare` (a 1 s telegraph with a 0.3 s warning, then damage), `test_ground_mire` (a short telegraph, then a `Both` team zone: enemies inside slowed, hit on each entry and slowed briefly on leaving, allies inside take less damage, three slots nearest first), `test_ground_font` (a heal zone pulsing every second for 3 s) and `test_ground_eddy` (`FirstIn`, two slots: a lingering slow inside, a root on first entry, damage at the end). Their numbers are test values.
- `arena-headless` with no arguments also runs a zone scenario: a flare dodged by one of three enemies during its delay, then a heal zone, checked against the data.

### Versions

`RULES_VERSION` 17. `PROTOCOL_VERSION` 24.

## Consequences

- Kits write telegraphs and ground zones as data; TEMPLATE and ABILITIES describe the fields.
- **Deferred:** per-side caps in a `Both` zone (Bent Haven: three enemies capped, allies uncapped); a slot freed when its holder's effect ends rather than on leaving; per-cast application caps ("roots fewer than two"); areas anchored on or following a unit (1.10); a pull at a zone's end (1.7); a target that comes first in a delayed area; cone and line telegraph fixtures and decals; full spell VFX (2.3) and zone tooltips (2.2).

## Open items

- For human review in the browser (`docs/UI-REVIEW.md`): the decals' colours and phases, their readability over the floor and each other, and the warning phase's length.
- Proposed: zones outliving their caster; replacement without `End` rules.

## Amendment: no place for a paying caster (2026-12-14, proposed)

- A zone of an ability with a health cost never gives its caster a place (Lifeprice, [ADR 0113](0113-links-and-bonds.md) amended): Crimson Font heals up to three allies standing in it and never the Bloodbinder, which does not take one of the three. `RULES_VERSION` 46.

## Amendment: a cap a side (2026-12-14, proposed)

The Riftcaller's Bent Haven guards up to 3 allies and slows up to 3 enemies at a time (the orchestrated slice 1 decision, proposed, to confirm), but a `Both` zone's `max_targets` capped everyone together, so 3 of its units across both sides held slots. A zone gains `per_side` (default false; the loader refuses it unless the area `affects = "Both"`): its `max_targets` caps allies and enemies apart, each side's slots going by the zone's `slots` order within that side (`Nearest` by distance, `FirstIn` keeping held slots and filling a side's free ones in area order), so up to twice `max_targets` units hold slots at once; a restored state (a snapshot) is refused if one side holds more than `max_targets`. Nothing new is stored: a zone's held units already live in its state. `RULES_VERSION` 45 (44 on its first branch, renumbered when it joined the PlagueDoctor's line).

## Amendment: a timed cast's footprint (2026-12-14, proposed)

Phase 3 Tidesinger step e (the kit file: Brimwater "telegraphed to allies and enemies by a rippling ring during the cast", Rolling Breaker "telegraphed by a foam strip on the ground during the cast"). While a timed cast runs (`active_cast` with `total_ticks > 0`, already on the wire with its `point` and `target`) whose spell's area is a circle at its ground point or a line, the client lays its footprint on the ground as a telegraph in the caster's side's colour: a circle about the point (Brimwater's 8 m), or a strip from the caster toward its target, else along its facing (Rolling Breaker's 18 m × 4 m). Drawn by `ground_areas.rs` with the areas (a line's frame and fill are new meshes), with the spell's ground glyph inside a circle (`spell_vfx.rs`); a hidden caster's cast draws none. The rules are unchanged: the cast still lands at once when it completes; the footprint only shows where. No other shipped class has such a cast today (the test fixture's Ground Mend does). A line's lasting area and cone telegraphs are still not drawn. Presentation only; pending review (UI-REVIEW.md).

## Amendment: a rule on the zone's anchor (2026-12-14, proposed)

The Wildkeeper's Pack Oath is a ring around its hound that heals up to 3 allies and never the hound (ADR 0111), while the hound bears 30% less damage taken under it (the kit file; adding to its own 30%, proposed, to confirm). A zone rule gains `on_anchor` (default false): an `Inside` rule that does not linger acts on the unit the zone is centred on alone, while the zone sits on it (not once it falls back to the caster), and never on the units holding slots; it takes no slot. The loader refuses it on any other trigger, with `linger`, or on a zone not centred on a unit (an `AroundSummon` shape, or `AroundCaster` with a `relay`). Such a rule shelters no team, so it is no team zone. The aura is kept and released as other `Inside` auras are, from the anchor. `RULES_VERSION` 48 (46 on its first branch, renumbered when it joined the Tidesinger's line).

## Amendment: an outline for a look's own pool (2026-12-23, proposed)

The user, on the Bloodbinder's Crimson Font and Congealing Pool: the coloured disc round the pool is too strong, "a green outline to the pool instead of an entire circle". A second-generation look may set `decal = "outline"` (assets/data/visuals/, `[fx.<id>]`; the default `"full"` draws as before): its spell's decals draw no fill in any phase, a telegraph's and a warning's ring stay as every area's so the danger still reads, and a zone's ring becomes a thin, soft line of the side's colour (14 cm, opaque along its middle and fading to nothing at both edges), so the look's own pool fills the circle. The registry refuses it on a look none of whose abilities lays a ground decal. Crimson Font and Congealing Pool use it. Presentation only; the areas are unchanged.

## Amendment: a red tint in place of circles (2027-01-01, asked for by the user)

The user wants the green and red circles gone from every ground effect, class by class as each is reworked: an enemy's area is told by a slight red on the floor, an ally's by nothing. A look asks for it with `decal = "tint"`: no ring and no edge in any phase, a red disc that fades out toward the area's edge (a little stronger in the warning before it strikes), and nothing at all for an ally's. The look itself must then show how far the area reaches. First on Gravemire; the other classes keep their circles until their rework. Drawing only. Pending human review.
