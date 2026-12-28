# Ability data: movement and stealth (§4.8–4.9)

### 4.8 Movement

Implemented in slice 1.7 ([ADR 0106](../decisions/0106-movement.md)); matrix rows M03 and M27–M31.

**Timed moves.** A knockback, pull, charge, leap or dash moves its unit along the ground over time: each tick it goes one step toward its goal, walked in pieces of at most 200 mm (as a teleport's path is, so a 4 m step never passes through a 650 mm wall or a 1 m pillar), sliding along the faces of walls and pillars it grazes, and ends on arrival, when a piece makes less than half its length (a wall or a pillar stops it), or when its time runs out (at most 3 s). Its pace is `speed_mm_per_s` (1,000–120,000, the step `speed / 30` per tick) or `duration_ms` (whole ticks, at most 3,000: the move covers its full length in that time), exactly one of them, and no path may take longer than 3 s or go faster than 120 m/s. The move lives on the unit (in its state, the state hash and the snapshot), so a restore continues it exactly. While it lasts:

- the unit's own walking, jumping and fear running are ignored, and it counts as moving, so a cast that needs stillness is interrupted (`Moved`) and one may only be cast if `cast_while_moving`;
- zones see its position each tick, so it enters and leaves them on the way (their `Enter`, `FirstEnter`, `Inside` and `Leave` rules fire as for walking);
- a root that lands as or after the move begins does not stop a knockback or a pull (Chain Haul pulls, then roots); crowd control marked `after_move` that the same cast puts on the moved unit gets the move's planned ticks added when the move starts, so it lasts its full time after the landing (Chain Haul's 1 s root; a resisted move adds nothing, and a wall that ends the move early leaves the extra time on); a charge, leap or dash whose ability a root stops (`blocked_by_root`, the default for them) ends where it is when a root or lost control holds its unit;
- a new timed move replaces it; a teleport ends it; death ends it.

**Knockback** (`from`): straight away from the caster, from the area's centre (an `AtPoint`, `AroundTarget` or zone centre; the caster's position otherwise), or along the caster's facing (Rolling Breaker's line). **Pull** (`to`): toward the caster ending `stop_mm` short of it, to the point `stop_mm` in front of the caster (Chain Haul), or toward the area's centre ending `stop_mm` short (Seam Collapse, Dragging Eddy's `End` rule); at most `distance_mm` either way. A zone's knockback or pull may sit in any rule but `Inside`.

**Charge:** the goal is the target's position each tick less `stop_mm`, so it follows a target that runs; at a speed it runs until it arrives (at most 3 s); it ends at once if the target falls or turns untargetable to it. **Leap** (`Point`): to the cast's ground point along the ground path; walls and pillars stop it (the arena has no low obstacles, so "over low obstacles" adds nothing yet). **Leap** or **Dash** (`Movement`): `distance_mm` in the direction the caster walked this tick, else along its facing (`standing = "Facing"`) or straight back (`"Backward"`, Censer Vault). With `untargetable`, enemies cannot target the unit while it flies (as an untargetable immunity, §4.6). Its landing damage is a separate telegraph: Vaulting Strike's circle is the ability's `AtPoint` area with `delay_ms` equal to the flight; Censer Vault's smoke is an `AroundCaster` zone, placed at the take-off point.

**Teleports** land at once, as far as walls let them from where the traveller starts (never inside a wall or a pillar): `Point` at the cast's ground point (already checked for open floor and sight), `Forward` `distance_mm` along the caster's facing (Stepthrough's fallback), `BehindTarget` `offset_mm` behind its target's back, turning to face it wherever it lands (Shadeslip), `BesideTarget` `offset_mm` from its target toward the caster (to an ally). When walls leave no room there for the two bodies apart (a target with its back to a wall), it lands on the target's left or right flank, else on the caster's side, else wherever has the most room; it never lands on the target. `TeleportTarget` puts the target `offset_mm` in front of the caster (Misplace until Tears exist, slice 1.14). `Swap` trades the caster's and its target's places. With a relayed companion ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md)): `Leap { to = "Target", stop_mm, by = "Companion" }` leaps the companion to the target, `stop_mm` short (Bowl Over); `Teleport { to = "Companion", offset_mm }` puts the caster beside its companion (a `Self` ability); `Swap { with = "Companion" }` trades the caster's and its companion's places (a `Self` ability); with no companion in control they do nothing. Every teleport and swap puts each unit it moves, caster, target, ally or companion, on the floor where it lands: momentum, any timed move and any jump are over, and the unit may jump again on the next tick (the user's requests of 2026-12-15 for Shadeslip and 2026-12-18 for all of them, rules version 55; no option). Teleports and swaps are usable while rooted unless `blocked_by_root = true`; a charge, leap or dash is refused while rooted (`Rooted`) unless `blocked_by_root = false` (Ashen Flight, which also carries `RemoveControls { controls = ["Root"] }`), and while a timed move still carries the caster (`Moving`).

**Diminishing returns and immunity** (M03, M31). An enemy's knockback, pull, `TeleportTarget` or swap counts toward the target's `Displacement` diminishing returns (§8.1): the second within the window moves it half as far (a timed move's goal and length halved, its pace kept; a teleport lands halfway, or as near it as the walls allow, walked there from its full landing and from where the target stood, the nearer kept: never inside walls around that point, a building's interior), the third not at all (`DisplacementResisted`, reason `Diminished`). **Roots stop knockbacks and pulls** (the user's decision, 2026-12-12): a unit that held a root as the tick began is not moved by anyone's knockback or pull, a friend's included (`DisplacementResisted`, reason `Rooted`), which counts no diminishing returns; a pull's own `after_move` root lands in the same tick and so does not refuse it. Teleports and swaps, an enemy's included, still move a rooted unit. Displacement immunity (`Immunity { to = ["Displacement"] }`, Hollow of the Wave), crowd control immunity and harmful immunity refuse it (`DisplacementResisted`, reason `Immune`) and it counts nothing; a refused move still lets the ability's other effects land (Misplace's root under its own diminishing returns). A friend's pull, teleport or swap and the caster's own moves count neither. A charge counts none (it moves the caster).

**Order.** Moves are queued as the tick's casts resolve and applied after its damage and auras, in queue order (completed timed casts, then new casts, each by actor index), so command order never changes them; each reads the positions as they stand when it applies (after the tick's steps of timed moves and walking), and a unit that fell this tick is not moved. Each sends `Displaced` (`actor` the caster, `target` the unit moved, `from`, `to` its goal); a swap sends one per unit. A hub's training enemies stand on their posts ([ADR 0075](../decisions/0075-training-dummies-stand-still.md)): nothing moves them, a swap with one does nothing, and no `Displaced` or diminishing returns is recorded.

**Minimum range.** `min_range_mm` (§2) refuses a target or ground point too near (`TooClose`): a charge or leap needs its run-up. The reticle shows such a point as invalid.

```toml
# Broadside: a 120° cone, 5 m straight back, at most 3 enemies.
effects = [{ type = "Knockback", from = "Caster", distance_mm = 5_000, duration_ms = 300 }]
# Chain Haul: pulled 2 m in front of the caster over 0.3 s, then rooted
# for 1 s from the landing.
effects = [
  { type = "Pull", to = "CasterFront", stop_mm = 2_000, distance_mm = 25_000, duration_ms = 300 },
  { type = "ApplyCC", category = "Root", duration_ms = 1_000, after_move = true },
]
# Ashen Flight: 14 m over 0.5 s, untargetable, usable while rooted.
effects = [
  { type = "Dash", distance_mm = 14_000, duration_ms = 500, untargetable = true, blocked_by_root = false },
  { type = "RemoveControls", controls = ["Root"] },
]
# Shadeslip (target_type = "EnemyOrFriendlyNotSelf"): 1.5 m behind the
# target, facing it, on the ground even when cast mid-jump.
effects = [{ type = "Teleport", to = "BehindTarget", offset_mm = 1_500 }]
# Headlong (range_mm = 25_000, min_range_mm = 8_000): a charge with a run-up.
effects = [{ type = "Charge", stop_mm = 1_500, speed_mm_per_s = 30_000 }]
```

### 4.9 Stealth

Implemented in slice 1.11 ([ADR 0112](../decisions/0112-stealth.md)).

A `Stealth` aura hides its bearer from every enemy farther than `detection_mm` (centre to centre; the edge sees): such an enemy cannot cast at it (`Untargetable`; a timed cast at it fails as it would complete), its weapon passes it by and drops its engagement, its summons leave it alone, server-side bots ignore it, and the server sends that enemy nothing of where it is or what it does, nor what an area or ground zone does to it (each recipient's own view; [ADR 0112](../decisions/0112-stealth.md)). The bearer's own ground zones stay visible to everyone. An enemy within the radius sees it (the client draws a shimmer) and may target it; teammates and spectators always see it. Areas still reach it (a hit after its grace breaks it). Entering stealth drops every enemy's aim at the bearer, near or far: their weapon engagements with it, their summons' focus and attack or hold orders on it, their selection of it (on the clients), and their casts at it then under way, which fail `Untargetable` as they would complete. An enemy within the radius may target it again afterwards. A stealthed weapon does not swing. Movement is `speed_percent` slower, as a slow.

It lasts `duration_ms` (absent: until broken, at most the round) when drawn out of combat and `combat_duration_ms` when drawn in combat. A player's fighter is **in combat** for `resources.out_of_combat_ms` after it dealt damage to an enemy or took damage from one, or put crowd control on an enemy or had an enemy's put on it, or while its summon or companion did or suffered either; healing or strengthening a friend in combat holds it there as long as that friend ([ADR 0191](../decisions/0191-regeneration-in-and-out-of-combat.md); summons themselves never are); this timer is hashed and on the wire. It breaks (`AuraRemoved`, `Broken`) when its bearer:

- uses a hostile ability (at an enemy, or whose area reaches enemies), unless the ability `keeps_stealth`: a timed one as it starts;
- deals damage to an enemy, unless it is damage over time (Hollow Rend works on while the Nightblade resets) or comes from an ability that `keeps_stealth`;
- takes damage from an enemy, a shield taking it or not, once `grace_ms` has passed since it was put on (its own or a friend's damage never breaks it).

The instant hostile ability whose use breaks stealth is an **ambush**: an `AmbushDamage` passive raises its damage (its percent adds to the blow's other damage-done modifiers, the sum within `modifier_limits`), and `OnAmbush` gain rules fire. A timed cast breaks stealth as it starts and is no ambush; an ability that keeps stealth is never one. Draw the Veil, Shroud the Eyes and Dusk Verdict:

```toml
# Draw the Veil
cooldown_ms = 0
combat_cooldown_ms = 120_000
effects = [{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 1_000, speed_percent = -15 }]
# Shroud the Eyes
cast_time_ms = 1_500
keeps_stealth = true
instant_in_stealth = true
# Dusk Verdict
effects = [{ type = "Conditional", condition = { type = "Any", conditions = [{ type = "CasterBehind" }, { type = "CasterStealthed" }] }, then = [{ type = "Damage", amount = 5_280, categories = ["Physical"] }], else = [{ type = "Damage", amount = 3_960, categories = ["Physical"] }] }]
```
