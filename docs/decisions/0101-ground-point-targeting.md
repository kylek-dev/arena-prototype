# ADR 0101: Ground-point targeting

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-ground-target`, slice 1.3b of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (area shapes, caps and filters), [ADR 0058](0058-cast-buffer.md) (the cast buffer) and [ADR 0049](0049-bounded-targeting-lag-comp-and-adaptive-interp.md) (lag compensation).

## Context

Matrix row M09 asks for abilities cast at a point on the ground (a blast, a heal circle, a trap placed at range), which no rule could express: every cast named a unit or the caster. Slice 1.3a built area selection with a centre the arena resolves (`area::Placement::centre`), leaving "around a point" for this slice. `docs/ABILITIES.md` §7.1 also left open how ground positions are represented.

## Decision

### Data

- The target type `Ground`: an ability cast at a point, not a unit. It needs an `area` with the new shape `AtPoint { radius_mm }`, and `AtPoint` is only for `Ground` (a `Ground` ability takes no other shape). Caps, order and filters are 1.3a's, with the point as the circle's centre: units nearest the point first, in line of sight of the point.
- A `Ground` ability's `conditions` may not read a target (there is none); the units are tested with `area.filters`. The loader refuses both mistakes.
- The page's generated spell table gains `groundRadiusMm` (the `AtPoint` radius, or null), so tooltips read "Ground target, radius 5 m" from the data.

### The point

- Whole millimetres on the floor, `Position { x, z }`; the floor is flat, so there is no height. `MAX_GROUND_COORD` = 1,000,000 mm (1 km) bounds each axis: far beyond any map, small enough that no distance overflows.
- **Validation, server-side, in this order after the usual checks of the caster (alive, able to act, cooldown, GCD):** range from the caster to the point (`range_mm`, exactly at the range is in range; `OutOfRange`), the point is open floor (`Layout::walkable`: inside the arena's edges and clear of pillars and blocks, as a unit's centre must be; the new `InvalidPoint`), then line of sight from the caster to the point (`LineOfSight`). Then conditions and costs as for any cast.
- A timed ground cast keeps its point (`ActiveCast.point`) and is checked again at completion from where the caster then stands: out of range or out of sight interrupts it, as for a unit target (ADR 0048). A cast held by the cast buffer keeps its point too and is judged when it fires.
- **No lag compensation:** a point is a world position, not a unit seen in the past, so a `CastAt` never rewinds.
- The point of an active or held cast is part of the fighter's state and of the state hash; `Combatant::is_valid` refuses a point on a unit spell, a ground spell without one, or a point out of bounds, so `Arena::restore` and snapshots cannot hold one.

### Wire (`PROTOCOL_VERSION` 23)

- `WireAction::CastAt { spell, point: WirePoint { x: i32, z: i32 } }` (variant 3), merged like a `Cast` with the cast buffer. Decoding refuses a point outside the bounds (`Malformed`), and a client `Input` whose `Cast` names a ground spell or whose `CastAt` names a unit spell (`OverLimit`).
- `point: Option<WirePoint>` follows `target` in `WireCast` and `WireBufferedCast`; `WireRejection::InvalidPoint` is variant 18.
- The largest server frame (a full hub world of `test_melee` fighters, each with a ground cast under way and another held) measures 17,157 bytes, about 18.7 KB with two-byte spell indices; the 32 KiB limit holds.

### Aiming (client)

- Pressing a ground spell's key starts aiming it: a ring the size of its area (the data's radius), with a faint fill, lies on the floor under the cursor; gold (`gold-4`) where the point would pass range, open floor and sight for the local rules, ember (`ember-3`) where it would not. Hidden with the cursor off the floor.
- A left click on the game, or the same key again, casts at the cursor's point and ends aiming. The click is taken: it does not change the selection.
- A right click or Escape ends aiming and does nothing else (no focus, no cast stopped, no menu); Escape reaches the game through the page's stop-cast press, which the page sends while the engine reports it is aiming. Another spell's key ends aiming and casts that spell as usual. The round ending, the player's defeat and the character preview also end aiming. An Escape arriving on the frame after a confirm is dropped: the page sent it while it still saw the aim.
- A confirm with the cursor off the floor says "Aim at the ground" and keeps aiming. A point the reticle shows as ember is still sent: the server judges it and the HUD names its refusal ("Out of range · move closer", "Can't target that location", "Line of sight blocked by pillar").
- Setting "Cast ground spells at the cursor" (Action bars, off by default; input field 23): the key casts at the cursor's point at once, without the reticle.
- The engine publishes `aiming: {spell, placeable} | null` so the page holds the pending cast without calling it rejected and knows Escape belongs to the aim.

### Fixtures

- `test_ground_blast` (instant damage), `test_ground_mend` (a 1.5 s cast heal; not while moving) and `test_ground_snare` (a slow filtered to units carrying the caster's `test_brand`) on the `test_melee` fixture class only, so the default class plays as before. Their numbers are test values.
- `arena-headless` with no arguments also runs a ground scenario: a blast and a heal placed among a 3v3, and casts out of range and off the floor refused, checked against the data.

### Versions

`RULES_VERSION` 16 (ground casts; the point in the state hash). `PROTOCOL_VERSION` 23.

## Consequences

- Kits write ground abilities as data. Telegraphs and lasting ground zones (1.3c) build on the point and the `AtPoint` circle.
- **Deferred:** ground spells with other shapes (a line or cone from a point), a minimum range, height (the floor is flat), placing at the range's edge when the cursor is beyond it, aiming with a gamepad or the keyboard, an area event for visuals (2.3), and the reticle on the hub's raised ground (it is drawn on the floor plane).

## Open items

- For human review in the browser (`docs/UI-REVIEW.md`): the reticle's look, its size against the real area, the in and out of range colours, cancel and confirm.
- Proposed: refusing points off the open floor (a point inside a pillar or past an edge) rather than moving them to the nearest open floor.
