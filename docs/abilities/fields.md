# Ability data: ability fields and target types (§3–3.1)

## 3. Ability Fields

Implemented (every field required unless marked optional):

| Field | Type | Description |
|---|---|---|
| `id` | string | Unique, stable ability identifier across all class files: code, saved action bars and the page name a spell by it. Each id is defined exactly once; the default class's `attack` names its basic spell (`pulse`), which client helpers and tests read as the attack. Its **spell index**, the number the rules' tables and the wire use, is its position in the data: the class files in order (`arena_sim::data::CLASSES`), then each file's abilities in the order written, from 0 ([ADR 0093](../decisions/0093-one-spell-list.md)); at most 1024 abilities in all |
| `name` | string | Display name |
| `target_type` | string | `Enemy`, `Friendly` (a friend or oneself), `FriendlyNotSelf` (a friend, never oneself: a cast at oneself is refused as an invalid target), `EnemyOrFriendly` or `EnemyOrFriendlyNotSelf` (a unit of either side, §3.1), `Self`, `Ground`, or `BondPartner` (the caster's bond partner whatever the cast names, refused `NoBond` without one; a friend for range and sight, §4.10) |
| `resource` | string | A resource of the class, or `None` |
| `resource_cost` | integer | Amount consumed: 1 to the resource's `max`, or 0 with `None` |
| `health_cost` | integer, default 0 | Health paid ([ADR 0108](../decisions/0108-resource-systems.md)): checked as the cast starts and as it completes, taken when it completes, straight from health (shields and modifiers never lower it). Never lethal: a cast it would kill is refused (`NotEnoughResource`), or stopped at completion. 1 to the class's pool less 1; class abilities only. Lost health feeds `OnHealthLost` (Blood) |
| `spend_all` | `{ resource, min, refund }`, optional | A **finisher** ([ADR 0108](../decisions/0108-resource-systems.md)): refused below `min` (1 to the resource's `max`), it spends all of the class's `resource` (not its `resource`) when it lands, and each effect's `per_spent` (§4) scales by the points spent. `refund = { resource, amount, per }` (optional) gives back `amount` of another class resource for every `per` points spent, rounded down, up to its `max`, as the costs are paid (no gain rule or modifier changes it; a refused cast gives nothing): the Nightblade's finishers, 1 Energy per 4 Dread (the user's decision 2026-12-14) |
| `passive` | boolean, default `false` | Never cast: its auras are held by a `Threshold` passive ([ADR 0108](../decisions/0108-resource-systems.md)). `Self`, instant, `gcd = "Off"`, free, no cooldown, area or conditions, only auras; its damage over time is `non_lethal` |
| `cast_time_ms` | integer | Casting time; 0 means instant |
| `cooldown_ms` | integer | The ability's own cooldown |
| `gcd` | string | `Normal` (the global cooldown after haste), `Off`, or `Custom` |
| `gcd_ms` | integer, optional | Only with `gcd = "Custom"`: the ability's own global cooldown, at most twice `gcd_ms` in `combat.toml` |
| `range_mm` | integer or `"melee"` | Maximum range; 0 for `Self` (except a `Self` ability with an `Always` relay: how far its companion may be), 1–65,535 otherwise. `"melee"` is `melee_reach_mm`, put in its place as the data loads, so one number tunes every melee ability's reach (the user's decision 2026-12-14) |
| `relay` | `{ unit, mode = "Always" \| "Fallback", range_mm = 0 }`, optional | Resolved through the caster's companion ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md), §4.4): `Always` from the companion's place and sight (refused `NoCompanion` without one in control), `Fallback` from it only when the caster does not reach or see the target, within `range_mm` of the companion |
| `min_range_mm` | integer, default 0 | Minimum range ([ADR 0106](../decisions/0106-movement.md)): a target or ground point nearer than this is refused `TooClose`, at the start of the cast and again when a cast time ends (Headlong 8 m, Vaulting Strike 6 m). Below `range_mm`; not on a `Self` ability |
| `must_face` | boolean, default `false` | The caster must have its target within `melee_arc_degrees` ([ADR 0167](../decisions/0167-melee-needs-facing.md)), or the cast is refused `NotFacing`, at its start and again when a cast time ends. Always so with `range_mm = "melee"` on an `Enemy` ability; set it for a melee blow with its own distance (Chainsweep). Only on `Enemy` abilities |
| `one_target` | boolean, default `false` | Its auras are on one unit at a time per caster (§8.2, M63: Bloodless Swoon): when one lands, the caster's auras of the ability on any other unit end (`AuraRemoved` reason `Cancelled`) |
| `keeps_stealth` | boolean, default `false` | Using it never breaks its caster's stealth, nor does its damage, and it is never an ambush (§4.9; Shroud the Eyes, Shadeslip) |
| `instant_in_stealth` | boolean, default `false` | Instant while its caster is stealthed (§4.9; Shroud the Eyes). Only on a timed ability |
| `combat_cooldown_ms` | integer, whole ticks, optional | Its cooldown when cast in combat (§4.9; `resources.out_of_combat_ms`), over `cooldown_ms` out of combat (Draw the Veil: none out of combat, 120 s in). Only on an instant ability |
| `no_cancel` | bool, default false | Its bearer may never cancel its auras ([ADR 0146](../decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)). Without it, a unit may cancel (right-click off) any buff on itself, whoever cast it, but never a debuff, a link, a guard mark or a passive's aura |
| `toggle` | table, optional | `{ after_ms, cooldown_ms, icon_id? }` ([ADR 0146](../decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)): pressed again in its own stealth, once it has lasted `after_ms`, it leaves that stealth (refused `Cooldown` sooner) and waits `cooldown_ms` instead of `cooldown_ms`/`combat_cooldown_ms`. `icon_id` (optional) is an icon another ability already paints, shown in its slot while it is on; without it the slot shows its own icon marked active. Only on an instant `Self` ability with a `Stealth` effect, without charges or a channel (Draw the Veil: 1 s, 2 s) |
| `cast_while_moving` | boolean | Whether moving does not stop a timed cast or channel (forced moves included); instants ignore it, being usable on the move already. The one flag for M23's "usable while moving" ([ADR 0115](../decisions/0115-channels-and-casting-while-moving.md)) |
| `channel` | `{ pulses, move_percent?, follow = true, on_complete = [] }`, optional | Makes the timed cast a channel (§4.12, [ADR 0115](../decisions/0115-channels-and-casting-while-moving.md)): its effects act `pulses` times (1–30) evenly over `cast_time_ms`, its caster walks at `move_percent` of its speed (only with `cast_while_moving`), its area follows the caster or (`follow = false`, around the caster only) stays where it began, and `on_complete` acts once after a full run |
| `spread` | `{ every_ms, radius_mm, max_hosts, copy_max_ms? }`, optional | Makes the ability's debuffs a spreading strain (§4.13, [ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md)): every `every_ms` of the match clock each enemy bearing the caster's auras of it passes them to the nearest enemy within `radius_mm` in sight without them, while fewer than `max_hosts` (2 to `area_caps.damage`) living enemies bear them; a copy keeps the carrier's time left, at most `copy_max_ms` (and an effect's own `spread_max_ms`). A cast ability leaving debuffs on enemies (`Enemy`, or an area on `Enemies`) and no crowd control |
| `renew` | `{ within_ms, effects = [] }`, optional | Cast again at its own aura with at most `within_ms` left, it adds its duration to what is left and gives the caster `effects` (§4.15). The aura's icon lights up then |
| `on_spent` | `{ resource, damage, categories }`, optional | On an `Enemy` ability that leaves an aura: while an enemy bears it, each point of `resource` its caster's own cast at that enemy pays deals `damage` more, as one blow of this ability (§4.15) |
| `zone_share` | `{ zone, percent, max_targets }`, optional | On an `Enemy` ability with `Damage`: cast at an enemy in the caster's ground zone of the ability `zone`, its damage also strikes up to `max_targets` others there at `percent` (§4.15) |
| `school` | string | The ability's spell school ([ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)): one of `combat.toml`'s `[[schools]]`, or `"None"` for a schoolless ability (Break Free), which no lockout stops. An interrupt locks the school of the cast it stops; spells of other schools stay castable. A physical school makes the ability physical or martial for dispels (§4.7) |
| `usable_while` | list of `Stun`, `Incapacitate`, `Fear`, `Silence`, `Lockout`, default none | What does not stop the ability ([ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)): those crowd controls, and `Lockout`, any interrupt lockout of its school ([ADR 0107](../decisions/0107-spell-schools-and-lockouts.md); only on an ability with a school, since no lockout stops a schoolless one). Break Free has the four crowd controls and no school; Sealed Phylactery stun, incapacitate and fear; a hound's command (the fixture `test_command`) `Silence`. Each listed once |
| `dispel` | `Magic`, `Poison`, `Curse`, `Bleed` or `None`; required unless each aura's effect names its own | The dispel type of every aura the ability leaves ([ADR 0105](../decisions/0105-dispels.md), §4.7); an effect that leaves an aura may name its own `dispel`, over the ability's. Every aura has one: a debuff any of the five, a buff `Magic` or `None`. Physical and martial abilities (a `weapon`, `Physical` damage or a physical school) are `None` or `Bleed`; a healing reduction is `None` |
| `weapon` | boolean, default `false` | A **weapon blow** ([ADR 0099](../decisions/0099-melee-auto-attacks.md)): a disarm stops it and a silence does not. Without it the ability is a spell: a silence stops it and a disarm does not. Before slice 1.2 any ability with `Physical` damage counted as a weapon blow; `haft_strike`, the only one, is now tagged |
| `effects` | array of tables | Effects applied when the ability succeeds (§4), one to four (a `Conditional` counts the effects of its branches): to its target, or with an `area` to each unit the area picks |
| `area` | table, optional | The units the effects reach instead of the target alone (§3.2, [ADR 0100](../decisions/0100-area-shapes-caps-and-friendly-rules.md)) |
| `conditions` | array of tables, optional | Conditions that must all hold for the cast to start and complete (§5); a failed one refuses the cast |
| `vfx_id` | string, optional | Its spell visual ([ADR 0122](../decisions/0122-spell-visuals-registry.md)); presentation only, the rules never read it. A key of the client's visuals registry, `assets/data/visuals/`, in the icon id's form (lowercase ASCII letters and digits in words joined by single hyphens, starting with a letter, at most 40 characters); several abilities may share one, and the client's tests fail on an id the registry lacks. A look is built from reusable parts (cast glow, weapon swing arc, projectile or lightning beam, impact, aura motes, ground glyph, movement trail) tinted by the ability's school or by the look's own `tint`, and may ask its caster's character for a clip ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)). Without one the ability draws its school's default look (`fallback` in the registry's `[schools]`). Combat events name the spell, so the client picks the look by spell, never by amount ([ADR 0096](../decisions/0096-spell-aware-combat-events.md)). Pulse's is `lightning`. Replaces slice 0.6's `vfx` key, which is now refused |
| `icon_id` | string; required on a playable roster class's abilities and shared abilities, optional on the test classes' | Its painted icon ([ADR 0120](../decisions/0120-icon-ids-and-the-icon-pipeline.md)); presentation only, the rules never read it. Lowercase ASCII letters and digits in words joined by single hyphens, starting with a letter, at most 40 characters (`rift-bolt`), one ability's alone. The generated `assets/icons/manifest.json` lists every one; `scripts/prepare_icons.py` turns the master `assets/icons/source/<class>/<icon_id>.png` or `.jpg` (`shared/` for a shared ability) into `assets/icons/spells/<icon_id>-{128,256}.webp`, and the page shows it by the table's `icon`, or the spell's text symbol while it is not prepared. Style brief: [ART-PRODUCTION.md](../ART-PRODUCTION.md) "Spell icons" |
| `tooltip` | string, optional | Its tooltip text ([ADR 0121](../decisions/0121-tooltips-from-data.md)); presentation only, the rules never read it. Plain words with `{placeholders}` the page fills from the ability's own numbers (§3.3), so retuning a number never leaves the text stale; at most 600 bytes. Without one the page describes the ability from its effects. Either way the tooltip closes with a facts block built from the data |

Proposed, not accepted by the loader yet (unknown fields are rejected): `class` (the file says it), `spec`, `needs_los` (every ability needs line of sight today), `animation_clip`. The draft's `condition` table is implemented as `conditions` (§5), its `Cone` target type and `cone_angle` as an `area` with a `Cone` shape (§3.2), its `Ally` as `Friendly` and `FriendlyNotSelf`, and its `Ground` target is implemented with an `AtPoint` area (§3.1, §3.2).

The draft table:

| Field | Type | Required | Description |
|---|---|---|---|
| `id` | string | Yes | Unique ability identifier |
| `class` | string | Yes | Class that owns the ability |
| `spec` | string | No | Specialization restriction, if applicable |
| `name` | string | Yes | Display name |
| `cast_time_ms` | integer | Yes | Casting time in milliseconds; 0 means instant |
| `cooldown_ms` | integer | Yes | Ability cooldown |
| `gcd_ms` | integer | Yes | Global cooldown; 0 means off-GCD |
| `resource` | string | Yes | Resource required to cast |
| `resource_cost` | integer | Yes | Amount of resource consumed |
| `range` | number | Yes | Maximum range in game-world units |
| `needs_los` | boolean | Yes | Whether line of sight is required |
| `target_type` | string | Yes | Enemy, Ally, Self, Ground, or Cone |
| `cone_angle` | number | Conditional | Cone angle in degrees, required for Cone targeting |
| `school` | string | Yes | Spell school used for interrupt lockouts |
| `animation_clip` | string | Yes | Animation identifier |
| `vfx_id` | string | Yes | Visual effect identifier |
| `icon_id` | string | Yes | Ability icon identifier |
| `condition` | table | No | Additional casting requirements |
| `effects` | array of tables | Yes | Effects applied when the ability succeeds |

All times are expressed in milliseconds.

Damage, healing, and resource values are fixed prototype numbers. Scaling formulas may be added later.

### 3.1 Target Types

Implemented: `Enemy` (an enemy unit), `Friendly` (a friendly unit or oneself), `FriendlyNotSelf` (a friendly unit other than the caster, slice 1.3a), `Self` (the caster), `Ground` (a point on the floor, slice 1.3b), and since slice 1.7 `EnemyOrFriendly` (a unit of either side, oneself included: Chainvault) and `EnemyOrFriendlyNotSelf` (either side, never oneself: Shadeslip). The draft's `Cone` is an area shape (§3.2), not a target type.

A two-sided ability ([ADR 0106](../decisions/0106-movement.md)) is single target (no `area`) and carries only effects that make sense on either side: moves of the caster (`Charge`, `Teleport` behind or beside), and with `EnemyOrFriendlyNotSelf` a `TeleportTarget` or `Swap`; an effect only harmful (`ApplyCC`, a debuff, damage) or only helpful (a heal, a buff) is refused, as on the other side's types. Effects stay side-aware: an enemy's `TeleportTarget` or swap counts its Displacement diminishing returns and a friend's does not, and casting it is a hostile action (ending an `ends_on_hostile` immunity, §4.6) only at an enemy.

A `Ground` ability is cast at a point, not a unit ([ADR 0101](../decisions/0101-ground-point-targeting.md)). It needs an `area` with the `AtPoint` shape and reaches the units that area picks around the point; its `conditions` cannot read a target (filter the units with `area.filters`). The cast names the point in whole millimetres on the floor (`x`, `z`; the floor is flat), and the server checks, at the start of the cast and again when a cast time ends:

1. Range: the point is within `range_mm` of the caster (a point exactly at the range is in range). Refused `OutOfRange`.
2. The floor: the point is open floor a unit could stand on (inside the arena's edges, clear of pillars and blocks). Refused `InvalidPoint` ("Can't target that location").
3. Line of sight from the caster to the point (pillars and walls block it, as for casts at units). Refused `LineOfSight`.

A point is never sent with a unit spell and a ground spell is never sent without one; such a message, or a point more than 1,000 m from the centre, is malformed and refused when decoded. The client aims a ground spell with a reticle the size of its area (ADR 0101).

The client supplies its target and facing, but the server determines which units are actually hit.
