# Ability data: summons and ground anchors (§4.4, §4.14)

### 4.4 Summoning

Implemented in slice 1.10b ([ADR 0110](../decisions/0110-summons-and-pet-ai.md), proposed). A class file lists the units its abilities raise in `[[units]]`; every class's units form one registry, in file order (a unit's number on the wire). A unit's `attack.reach_mm` is millimetres or `"melee"`, combat.toml's `melee_reach_mm` put in its place as the data loads (the user's decision 2026-12-14: summons fight at melee reach, as fighters do).

```toml
[[units]]
id = "ghoul"
name = "Ghoul"
health_percent = 20          # of `summons.reference_health` (combat.toml)
damage_taken_percent = 0     # its own damage taken, within modifier_limits
speed_percent = 100          # of a fighter's walking speed
lifetime_ms = 20_000
cap = 4                      # most one owner has at once (1–12)
cap_raised_by = [{ ability = "gravetide", add = 2 }]  # while the owner bears its aura
leash_mm = 30_000            # how far from its owner it fights
follow_mm = 3_000            # how close it keeps to its owner, idle
model = "ghoul"              # a visual id for the client
school = "Necromancy"        # or "None"
attack = { reach_mm = "melee", swing_ms = 1_500, damage = 600, categories = ["Pet"] }   # reach: millimetres or "melee"
guard = { percent = 40, stage = "AfterReductions", range_mm = 10_000 }   # optional (§4.10)
```

`guard` (optional; not on a mirror or an untargetable unit): units of this kind guarding an ally within `range_mm` (1 to the longest range) of it take `percent` (1–100) of each blow on it between them, split evenly among an owner's guards of the kind ([ADR 0113](../decisions/0113-links-and-bonds.md)).

`combat.toml` holds `[summons]`: `reference_health` (a unit's `health_percent` is of it) and `max_per_team` (living summons a team may have, 0–19, so the roster stays within 44 places).

Effects:

- `{ type = "Summon", unit, count = 1, at = "Caster" | "Target" | "Point", cost, min_total = 0 }` raises `count` units beside the caster, beside each unit the ability reaches (an area raises one beside each enemy hit, up to its cap) or at a `Ground` spell's point. Past the unit's cap the owner's oldest of the kind is replaced; past `max_per_team` the owner's oldest summon of any kind (with none, nothing rises). Summons rise only in matches. `cost = { resource, amount }` (a resource of the class) is paid by each unit as it rises; one its owner cannot pay for does not rise and replaces nothing. With `at = "Target"` and an area, `min_total` is the fewest that rise in all when the area picks anyone, the extras beside the first unit picked (Reaper's Crescent: one beside each enemy hit, two if it hits one, each for 1 Soul).
- `{ type = "CommandSummons", unit, order = "Attack" | "Guard" | "Hold" | "ByTarget", duration_ms, swing_percent = 0, max, within_mm }` gives the caster's living units of that kind (at most `max`, only those within `within_mm` of the target, nearest the target first) an order for `duration_ms`: `Attack` an enemy target (an `Enemy` ability), swinging `swing_percent` faster; `Guard` an ally (a `Friendly` or `FriendlyNotSelf` ability), keeping to it; `Hold` an enemy, standing on it without swinging (Clutching Dead's grapple); `ByTarget` a companion only: Harry an enemy, Guard an ally, Heel on the caster (Send the Hound, an `EnemyOrFriendly` ability). A companion's order with `duration_ms = 0` lasts until another ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md)). With `mark = true` (a timed `Guard` only) the ally bears a mark, an aura of the ability's dispel type, for the order's duration, and the order ends for the caster's units guarding it once the mark goes, purged, run out or pushed out (Grave Wardens, [ADR 0110](../decisions/0110-summons-and-pet-ai.md) amended, `RULES_VERSION` 43).

An ability's `summons = { unit, at_least = 0, consume = 0, consume_all = false, share = false }` needs at least `at_least` of the caster's living units of that kind (else it is refused, `NoSummons`) and spends `consume` of them (or every one), nearest the caster first, as it is cast; such an ability is instant. A `PerSummon` shield scale counts the units the cast spent, as they stood when the tick began (one killed in the same tick counts, then dies). With `share = true` (a `Self` ability without an area), its effects on the caster land on each of the caster's living units of that kind too (Funeral March). The conditions `CasterSummons` and `SummonWithin` (§5) test the caster's units in a `Conditional` or an area's `filters`: Clutching Dead's longer stun with a Ghoul near, Grave Wardens' Ghoul that rises when there is none.

Summons are fighters of their owner's team: they are targeted, take area effects and count for area caps, take crowd control with their own diminishing returns, and their claws are `Source::AutoAttack` blows of the unit's categories. They have no spells, resources or cooldowns. The pet AI: an order first; else the enemy its owner chose (cast at), last cast at, or swings at; else the nearest enemy player, then the nearest enemy summon, within `leash_mm` of its owner; never an enemy its owner holds under a fear or an incapacitate, and, unless ordered to attack it, none under any control that damage breaks; with none, back to its owner. They die with their owner, dissolve at the end of their lifetime (`Despawned`, not `Died`), and never decide a round. The gain triggers `OnPetHit` (a claw of one of the fighter's summons that struck an enemy) and `OnPetDeath` (one killed by an enemy) are live.

**Companions** (slice 1.10c, [ADR 0111](../decisions/0111-companion-relays-and-mirror.md), proposed). A unit with `companion = { regrow_ms, area_taken_percent = 0 }` (and `lifetime_ms = 0`, `cap = 1`, no `cap_raised_by`) is its owner's persistent companion. A class passive `{ type = "Companion", unit }` (at most one a class) raises it as the round starts; a `Summon` may raise one too. It takes `area_taken_percent` instead of its `damage_taken_percent` from a blow of a spell with an area; killed, it keeps its place and stands again beside its owner `regrow_ms` later (`Regrown`); gone without dying (its owner fell, it was consumed or replaced) it does not. Unordered it heels: follows its owner and bites the nearest enemy engaged with its owner within the owner's melee reach. Harried at an enemy (`Attack`), it lets go once that enemy is past `leash_mm` from its owner; guarding an ally who falls, it returns to heel.

**Relays.** An ability's `relay = { unit, mode = "Always" | "Fallback", range_mm = 0 }` resolves through the caster's companion (`unit`, a companion). `Always`: range and sight are measured from the companion, which must stand in control (not stunned, incapacitated or feared), else the cast is refused, `NoCompanion`; on a `Self` ability `range_mm` (the ability's) is how far the companion may be (Trade Ground). `Fallback`: the caster's own range and sight first, else the companion's within `relay.range_mm` (Through the Hound). A relayed `AroundCaster` area is centred on the companion (Pack Oath; a `Fallback` one on the caster while it is down). Not on `Ground` abilities. Companion moves (§4.8) need a relay.

**Mirrors.** A unit with `mirror = { percent, abilities, categories }` and `untargetable = true` (no one, enemy or ally, can target it or pick it in areas) rises with `at = "Target"` bound to that target (Umbral Double): it neither moves nor swings, and each `Hit` of one of its owner's `abilities` (each dealing direct damage) on that target is followed by its own `Hit` of `percent` of the dealt damage, of the mirror's own `categories` (Umbral Double's Shadow: an immunity to them refuses the copy, `Immune`, and the target's taken modifiers for them apply to what a link moves; amended in Nightblade step a). An area's blow is repeated only on the unit its cast names (Twilight Reel's main target). It fades when the target is down or farther than its `leash_mm` from the owner.

Since slice 1.13a (§4.11): auras refreshed by claws (Hollow Brand) and a bite that slows (Harry) are `OnPetHit` procs; an aura-end trigger (Sink to the Roots) is an `OnExpire` proc; `HealingDone { companion_down = true }` holds while the companion waits to regrow.

### 4.14 Ground Anchors

Implemented in slice 1.14 ([ADR 0117](../decisions/0117-ground-anchors.md), proposed). A class file lists the anchor kinds its abilities open in `[[anchors]]`; every class's kinds form one registry, in file order (a kind's number on the wire).

```toml
[[anchors]]
id = "tear"
name = "Tear"
lifetime_ms = 15_000          # 1 ms to 60 s, whole ticks
cap = 2                       # most one owner holds at once
cap_raised_by = [{ ability = "seamrend", add = 1 }]   # while the owner bears its aura
model = "tear"                # a visual id for the client
```

A fighter holds at most four anchors of all kinds together (`MAX_FIGHTER_ANCHORS`); a kind's cap with every raise stays within it. Anchors are the owner's, lie on open floor, last their lifetime, and everyone sees them, both teams, a stealthed owner's included. A new anchor past its kind's cap (raised by the owner's auras at that moment, or by a raising aura landing on it the same tick) closes the owner's oldest idle anchor of the kind (`Replaced`); flaring anchors neither count toward the cap nor are replaced. Each anchor serves one cast per tick: one a cast used is passed over by later casts that tick. An owner that falls drops its idle anchors at the next tick (`Dropped`); flaring ones still act. The round's end clears them with the rest of the state.

Effects and the ability `anchor` rule:

- `{ type = "OpenAnchor", anchor = "tear", at = "Point" }` opens an anchor once per cast, at the ground point (`Point`, a `Ground` ability), the caster (`Caster`) or the target (`Target`, an ability cast at a unit). Only among the ability's own effects, at most once.
- `anchor = { kind, pick = "Newest", within_mm = 0, from = "Caster", consume = false, required = true }` on an instant ability: the owner's idle anchors of `kind` within `within_mm` (0: anywhere) of the caster or the target (`from = "Target"`). `Newest` takes the newest of those, `All` every one (only with an `AroundAnchors` area). Without one, a `required` rule refuses the cast (`NoAnchor`); `required = false` lets the ability fall back. `consume` closes what it used (`Consumed`). No line of sight is needed to an anchor.
- `{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }` (a `Self` ability) lands the caster on the anchor its rule finds; with none, `distance_mm` forward, stopped by walls (0: stays). The anchor closes only if the caster moved.
- `{ type = "TeleportTarget", to = "Anchor" }` moves the target onto the anchor (no `offset_mm`), under the `Displacement` diminishing returns: halfway on the second step, not at all on the third, which leaves the anchor open (the ability's other effects still land).
- Area shape `{ type = "AroundAnchors", radius_mm }` (needs a rule): the area acts around each anchor the rule finds; a unit within reach of several counts once, by its nearest anchor (the older on a tie), the nearest units to their anchor first and `max_targets` over all of them, each in sight of its anchor. A `Pull` or `Knockback` with `from = "Centre"` uses that unit's anchor. With `delay_ms` (and `consume = true`) the anchors flare for the delay instead of a telegraph (no warning area), then act together and close.

```toml
# Score the Air (target_type = "Ground")
effects = [{ type = "OpenAnchor", anchor = "tear" }]
# Stepthrough
anchor = { kind = "tear", within_mm = 30_000, consume = true, required = false }
effects = [{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }, { type = "RemoveControls", controls = ["Root"] }]
# Misplace
anchor = { kind = "tear", within_mm = 20_000, from = "Target", consume = true }
effects = [{ type = "TeleportTarget", to = "Anchor" }, { type = "ApplyCC", category = "Root", duration_ms = 2_000 }]
# Seam Collapse
anchor = { kind = "tear", pick = "All", consume = true }
area = { shape = { type = "AroundAnchors", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3, delay_ms = 400 }
```

## Walls that rise (`RaiseWall`)

[ADR 0232](../decisions/0232-walls-that-rise-in-a-fight.md), proposed. An instant `Ground` ability raises a thin wall across its caster's aim, or turned from it with the mouse wheel while aiming. While it stands it is an obstacle like a pillar, for both teams. Its area only names the point, as for an anchor.

```toml
target_type = "Ground"
cast_time_ms = 0
cooldown_ms = 45_000
effects = [{ type = "RaiseWall", width_mm = 8_000, min_width_mm = 3_000, thickness_mm = 600, height_mm = 3_000, rise_ms = 500, duration_ms = 5_000, crumble_ms = 200, health = 6_000 }]
area = { shape = { type = "AtPoint", radius_mm = 1_000 }, affects = "Allies", max_targets = 1 }
```

| Field | Meaning |
|---|---|
| `width_mm`, `min_width_mm` | Its full width, 1,000 to 20,000, and the least it may be trimmed to. It is cut short at pillars, other walls and the floor's edge |
| `thickness_mm`, `height_mm` | 100 to 2,000, and 1,600 to 10,000. The height is for its look: it stops bodies at every height |
| `rise_ms` | Until it is over the wall stops and hides nothing. It is also the notice clients get, so keep it at 400 or more |
| `duration_ms` | How long it stands once solid. `cooldown_ms` must be longer than both together |
| `health`, `crumble_ms` | Damage that breaks it, and how long it still stands then. `health = 0` (the default) is a wall nothing breaks; otherwise `crumble_ms` must be above 0 |
| `blocks_walking`, `blocks_sight` | Both `true` by default; at least one must be |

The cast is refused (`InvalidPoint`) where too little of it fits, where it would cut off any part of the floor, and while the caster's last wall is there. Whoever stands on its line is moved out as it rises. Enemies of its owner break it with area damage, and with blows aimed at someone it hides.
