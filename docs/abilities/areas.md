# Ability data: areas, telegraphs and zones (§3.2)

### 3.2 Areas

Implemented in slice 1.3a ([ADR 0100](../decisions/0100-area-shapes-caps-and-friendly-rules.md)). An ability with an `area` applies each of its effects to each unit the area picks, in the order picked, instead of to its target alone; the target (or the caster, for `Self`) is still validated as usual (range, sight, side) and places or aims the area. Example, a nova that stuns the three nearest enemies within 6 m:

```toml
[abilities.area]
shape = { type = "AroundCaster", radius_mm = 6_000 }
affects = "Enemies"
max_targets = 3
```

| Field | Type | Meaning |
|---|---|---|
| `shape` | table | One of the shapes below, by `type` |
| `affects` | `Enemies`, `Allies` or `Both` | The caster's enemies; its allies, the caster included; or everyone. Harmful effects (damage, damage over time, crowd control, interrupts, slows, negative `DamageDone`, positive `DamageTaken`) need `Enemies` and heals need `Allies`, whatever the target type; `Both` is only for buffs |
| `max_targets` | integer | Most units the area affects, at least 1 and at most the `area_caps` (§2.1) of what it does: `damage` with `Damage` or `DamageOverTime`, `crowd_control` with `ApplyCC`, `Interrupt` or a slow (negative `MovementSpeed`), `heal` with `Heal` or `HealOverTime`; an area doing none of these is capped by the roster size (44), allies and enemies together for `Both`. A cap of 1 hits only the first unit (a line that stops at the first enemy) |
| `order` | `Nearest` (default) or `LowestHealth` | Which units come first when more are inside than `max_targets`: nearest to the centre, or the lowest health fraction (then nearest). `LowestHealth` with `max_targets = 1` and `Allies` is "the lowest-health ally within the radius" |
| `filters` | list of conditions, default none | §5 conditions each unit must meet, read with the unit as the target: `{ type = "TargetHasAura", ability = "x", own = true }` keeps only units carrying the caster's own aura of `x`; `{ type = "IsCastTarget" }` (only here, on an ability cast at a unit, not in a telegraph or zone) holds for the unit the cast names, which then comes first (§4.12, [ADR 0115](../decisions/0115-channels-and-casting-while-moving.md)) |

| Shape `type` | Fields | Reaches |
|---|---|---|
| `AroundCaster` | `radius_mm` | Units within the radius of the caster |
| `AroundTarget` | `radius_mm` | Units within the radius of the target, the target first; not on `Self` abilities |
| `AroundSummon` | `unit`, `radius_mm`, `consume = false` | Units within the radius of the caster's living `unit` nearest the target within the ability's range (refused, `NoSummons`, with none), never that unit; the range is the unit's from the caster, the target needs none; a telegraph or zone follows it and ends unacted if it falls (a relayed ring instead carries on around its caster); `consume` spends it as the area acts (Carrion Bloom). Instant unit-target abilities only ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md)) |
| `AtPoint` | `radius_mm` | Units within the radius of the point the cast names; only and always on `Ground` abilities (§3.1), which take no other shape |
| `Cone` | `radius_mm`, `angle_degrees` (1–180, the full width), `aim` | Units within the radius of the caster and at most half the angle from the aim (180° is the half-plane ahead) |
| `Line` | `length_mm`, `width_mm`, `aim` | Units in the rectangle `length_mm` long and `width_mm` wide that starts at the caster and runs along the aim |
| `Chain` | `jump_radius_mm` | The target, then again and again the unit nearest the last one within the jump radius, never one already hit, until `max_targets` (so `max_targets − 1` jumps) or none is in reach; `affects` must be the target's side (`Enemies` for `Enemy`, `Allies` otherwise), `order` must be `Nearest`, not on `Self` abilities |

`aim` is `Facing` (the caster's facing as the spell resolves) or `Target` (from the caster toward its target, the facing if they stand on one spot; not on `Self` abilities). Distances are 1 to 65,535 mm.

How the units are picked, against the state before the tick's damage like every other effect:

1. Every living unit on the affected side (the caster's team by actor parity in a match, by slot in a hub world) that meets every filter.
2. Those inside the shape (a unit is its position, as for ranges; on an edge counts as inside, within rounding: a cone's half angle to about 0.005°, an aimed direction to about 1/16384 of the distance across a diagonal) and in line of sight of where the area starts: the centre of a circle (the point for `AtPoint`), the caster for a cone or a line, the last link for a chain (pillars and walls block it, as for casts).
3. In order: the target of `AroundTarget` first, then by `order`, ties to the nearer to the centre, then to the lower actor index; at most `max_targets`.

Each picked unit takes every effect as if it were the spell's target: a `Conditional` decides for that unit, a scaled amount counts that unit's auras, each crowd control counts toward that unit's own diminishing returns (§8), and each hit, heal and aura is its own combat event (`Hit`, `Healed`, `AuraApplied`, `ControlApplied`) naming the spell. Geometry is integer only (ADR 0100). Not yet: areas around another unit such as a summon (the shape hook exists; not in slice 1.10b, §4.4). The main target and the others apart: a `Conditional` on `IsCastTarget` (§5) gives the unit the cast names its `then` effects and every other unit its `else` (Twilight Reel's 8% and 4%).

#### 3.2.1 Telegraphs and zones

Implemented in slice 1.3c ([ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md)). An area may act after a delay, drawn on the ground meanwhile (a telegraph), and may leave a lasting zone. Example, a flare that lands a second after the cast, then a mire that slows enemies inside it for 4 s:

```toml
[abilities.area]
shape = { type = "AtPoint", radius_mm = 6_000 }
affects = "Enemies"
max_targets = 3
delay_ms = 1_000
warn_ms = 300

[abilities.area.zone]
duration_ms = 4_000

[[abilities.area.zone.rules]]
when = "Inside"
effects = [{ type = "MovementSpeed", percent = -50, duration_ms = 1_000 }]
```

| Field | Type | Meaning |
|---|---|---|
| `delay_ms` | integer, default 0 | The area acts this long after the cast lands (whole ticks, at most 10,000), on the units inside it then; meanwhile clients draw a marker. Not on a `Chain` |
| `warn_ms` | integer, default 0 | The last part of the delay drawn as a warning; at most `delay_ms` |
| `zone.duration_ms` | integer | After acting the area stays this long (whole ticks, 1 to 60,000). A zone is a circle |
| `zone.interval_ms` | integer | How often `Tick` rules fire; needed with a `Tick` rule and only then, and the duration must be a whole number of intervals (the last pulse is on the final tick) |
| `zone.slots` | `Nearest` (default) or `FirstIn` | Who holds the zone's `max_targets` slots: each tick the eligible units nearest the centre, or the first to enter, keeping their slot while they stay eligible, a free slot going to the next unit in area order |
| `zone.per_side` | bool, default false | Only on a `Both` area: its `max_targets` caps allies and enemies apart, so up to that many of each hold slots (the Riftcaller's Bent Haven, 3 allies and 3 enemies; proposed, to confirm). Each side's slots go by `slots` within that side |
| `zone.rules` | list | At least one `{ when, affects, linger, on_anchor, effects }` |
| `when` | `Tick`, `Inside`, `Enter`, `FirstEnter`, `Leave` or `End` | Every interval on each holder; auras held while inside; on gaining a slot (each time); on gaining one for the first time this cast; on losing one alive (walking out, or nearer units taking it in a `Nearest` zone; not on falling); on each holder when the zone ends |
| `affects` | `Enemies`, `Allies` or `Both`, default the area's | The side the rule reaches; may narrow a `Both` area, never widen one. The side checks of §3.2 apply per rule |
| `linger` | bool, default false | Only on `Inside`: the aura stays its own full `duration_ms` after leaving or the zone's end. Otherwise an `Inside` aura comes off then, and its `duration_ms` is only how long it is refreshed to while inside (started over once half of it has gone) |
| `on_anchor` | bool, default false | Only on an `Inside` rule that does not `linger`, in a zone centred on a unit (an `AroundSummon` shape, or `AroundCaster` with a `relay`): the rule acts on that unit alone while the zone is centred on it, never on the units holding slots, and takes no slot. Pack Oath's 30% less damage taken on the Wildkeeper's hound (rules version 48, [ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md) amended). Such a rule is no team zone |
| `effects` | list | `Inside` rules hold only `MovementSpeed`, `DamageDone` and `DamageTaken`; no rule holds `Conditional` or `Interrupt` |

An ability with a zone may have no `effects` of its own. The zone's effects count as the ability's for the caps (a zone's slow is area crowd control), the area damage cooldown and the effect limit (8 per ability, its own first). A kit holds at most 4 telegraphed or zone abilities (counting `includes`), and at most one team zone: a zone with a rule giving allies a negative `DamageTaken`. The area is fixed where it lands; a new cast of the same spell replaces it (without its `End` rules); it outlives its caster. `Tick` hits and heals are periodic (as damage over time); everything else is the spell's. Crowd control in a zone diminishes per unit (§8).
