# Ability data: links, procs, channels and spreading (§4.10–4.13)

### 4.10 Links and Bonds

Implemented in slice 1.12 ([ADR 0113](../decisions/0113-links-and-bonds.md), proposed).

A `Link` effect puts a helpful aura on each unit its ability reaches; the caster is the link's other end. Its parts:

- **Bond**: `one_per_caster` keeps the caster's link of that ability on one unit (a cast on another moves it: `AuraRemoved`, `Cancelled`). With `leash`, it breaks (`Broken`) once its ends have stood farther apart than `range_mm` for `break_ms`, and as its caster falls.
- **Redirect**: `percent` of each blow on the bearer goes to the caster or its companion, taken before the bearer's modifiers and shields (`BeforeReductions`; the receiver's own damage-taken applies, and the dealer's damage-done) or after them (`AfterReductions`). A summon's `guard` share works the same for the ally it guards. All redirects and guards on one blow together move at most `[links] max_redirect_percent` (combat.toml) of it.
- **Share**: a blow on a bearer is split evenly across every living bearer of the same caster's link within `reach_mm` of the struck unit, after the struck unit's reductions; the remainder of the division stays on the struck unit.
- **Echo**: the caster's heals on one bearer (direct or over time) heal each other bearer in reach for `echo_percent` of the amount after the caster's healing-done (the healed bearer's healing-taken does not shrink it), each through its own healing-taken.
- **Overheal**: healing past full on the bearer flows to the caster, and on the caster to the bearer.

A heal of a spell with a health cost never reaches its caster (Lifeprice): not through a link, not directly (Communion of Blood heals the allies it links, not the Bloodbinder), and its ground zone gives the caster no place (rules 46, ADR 0113 amended). An ability with `heals_caster` (Crimson Font since rules 61, the user's request of 2026-12-21) is exempt: its heals reach its caster and its zone gives the caster a place. Under a `pay_health_in` buff the spell is paid in the resource and its heals may reach the caster directly and through links; a zone reads the ability's data cost. Moved damage or healing never moves again. A unit's own blow on itself is never moved, and a never-lethal blow fells none of its receivers. A link lasting until broken shows no clock on its frame. Each moved part is a `Transferred` event before the receiver's own `Hit`, `Immune` or `Healed`, credited to the dealer or healer; shields and immunity on the receiver apply to its part. The order in a blow: before-stage redirects, then modifiers, crits and resilience, then after-stage redirects and guards, then the share, then each unit's shields.

`SwapHealth` swaps the caster's and the target's health (or their shares of maximum health) after the tick's damage and healing, each clamped to its own maximum and never below 1; shields stay, and what either loses counts for `OnHealthLost`. A `Damage` effect's `leech_percent` heals the caster for that share of the blow after reductions, before shields. `BondPartner` abilities go to the caster's bond partner.

```toml
# Kinbond
target_type = "FriendlyNotSelf"
effects = [{ type = "Link", leash = { range_mm = 40_000, break_ms = 3_000 }, one_per_caster = true, redirect = { percent = 20, stage = "BeforeReductions", to = "Caster" }, overheal = true }]
# Communion of Blood (with an area around the caster, allies)
effects = [{ type = "Link", duration_ms = 8_000, share = true, echo_percent = 40, reach_mm = 40_000 }]
# Exchanged Hearts
effects = [{ type = "SwapHealth" }]
# Threadwalk
target_type = "BondPartner"
effects = [{ type = "Teleport", to = "BesideTarget", offset_mm = 1_500 }]
```

### 4.11 Procs and Ability Modifiers

Implemented in slice 1.13a ([ADR 0114](../decisions/0114-procs-and-modifiers.md), proposed).

A `Proc` effect is an event trigger: an aura for `duration_ms` on the unit the ability reaches, or, without `duration_ms` in a `passive = true` ability named by a class passive `{ type = "Proc", ability }`, always on. Each event of its kind fires its `effects` once:

| `on` | Event | Bearer | Other unit |
|---|---|---|---|
| `OnHitTaken` | an enemy blow strikes the bearer (a shield taking it or not) | struck unit | dealer |
| `OnDamageDealt` | the bearer's blow strikes an enemy | dealer | struck enemy |
| `OnParry` | the bearer parries a blow | parrier | attacker |
| `OnControlLanded` | the bearer's crowd control lands on an enemy (not refused or diminished to nothing) | caster | enemy |
| `OnInterrupt` | the bearer interrupts an enemy cast | interrupter | stopped caster |
| `OnPetHit` | a swing of one of the bearer's summons strikes an enemy | owner | struck enemy |
| `OnExpire` | its own aura runs out of time (not a dispel, a break or a cancel) | bearer | bearer |
| `OnBeat` | the world's clock: every tick its `cooldown_ms` divides, after the first (a passive's only; 2026-12-21, Arterial Surge) | bearer | bearer |
| `OnAllyLow` | an ally (a player, not the bearer) within `range_mm` falls below `below_percent` of its health by the tick's damage and lives ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)) | bearer | that ally (a friend: helpful effects) |

Filters: `abilities` (the event's spell), `category` (the blow's own damage effect deals it, or the swing's kind), `direct` (no damage over time), `units` and `order` (`OnPetHit`), `while_aura` and `unless_aura` (on the bearer). `cooldown_ms` is an internal cooldown per bearer (for `OnBeat`, the beat itself); `once_per_unit` fires once per other unit for each aura, starting over when the aura is refreshed. `to` is `Bearer` (default), `Other`, `LowestHealthAlly` (the living friend within `range_mm` of the bearer, not the bearer, with the lowest share of health after the tick's damage; the bearer when none), or `LowestHealthAllyNotSelf` (the same friend, but never the bearer: with none in reach the proc does not fire, its internal cooldown unspent; Sun Tithe since the user's decision 2026-12-14, rules version 40). Effects: auras, `Heal`, `GainResource` (to the proc's caster), `RefreshAura`, `ReduceCooldown`, and shields, which may take `scale = { type = "Trigger", percent }` of the blow that fired them (absorbed part included); an `OnExpire` proc fires only heals, gains and helpful auras, and may hold `Teleport { to = "Companion" }`, which needs the proc's `range_mm` (the companion must stand that close, else the bearer stays). No damage (direct or over time), moves, procs or ability modifiers, except (not on `OnExpire`) a `consume` `ModifyAbilities` on the bearer with no `cooldown_ms` of its own (2026-12-21, Arterial Surge): what a proc fires never fires a proc, so procs go one level deep. Procs answer the tick's events once, after shields drain and before health falls, and what they fire lands the same tick (an `OnExpire` proc as its aura ends). A bearer the tick's damage fells fires nothing.

A `ModifyAbilities` buff changes its bearer's own abilities while it lasts: those in `abilities` or carrying one of their `tags` (an ability's `tags`, lowercase words; every ability when it names neither). `instant` casts them at once; `amount_percent` changes their direct damage, heals and shields (not what their procs fire); `cost_percent` their resource costs (`resource`: only that one's; summed, rounded down); `cooldown_ms` replaces their cooldown when shorter, and cuts a running one to it as the buff lands (never for an ability with charges, which keeps its own recharge; naming one is an error); `splash = { radius_mm, max_targets, percent }` repeats a single-target cast's damage at `percent` on the nearest other enemies within `radius_mm` of its target; `pay_health_in = { resource, per_percent }` pays a health cost in the resource instead (`per_percent` per 1% of `summons.reference_health`, rounded up), before cost changes. `consume = true` (needs `abilities` or `tags`): the first of its abilities its bearer completes spends it (`AuraRemoved` `Consumed`), that cast still changed by it; one landing or refreshed in the same tick, or during a timed cast, waits for the next cast and changes nothing of this one (2026-12-21, ADR 0231). A `Conditional` whose condition is `{ type = "Empowered" }` takes its `then` branch while such a buff names the ability.

Cooldowns: `charges` (2 to 5) holds that many uses, each recharging over `cooldown_ms` one after another; `shared_cooldown = { abilities, ms }` makes those abilities wait at least `ms` as it is cast (one with charges has none for that long); `refund_on_kill = { within_ms }` gives back its resource cost if its enemy target dies that soon; `free_at_aura = "id"` lets one cast at a unit bearing the caster's aura of that ability go free of the cooldown, neither waiting for it nor starting it, whether or not it is cooling down (rules 52, ADR 0114 amended 2026-12-16) (once per aura; a refreshed aura allows another), leaving the cooldown running. `ReduceCooldown { abilities, by_ms | reset = true }` shortens or ends cooldowns (every charge back) of the unit it reaches, on a `Self` ability or in a proc.

Gain rules (§4.3): `per_second` caps what one rule grants in a second of the match clock (before `ResourceRates`; one such rule a resource); `from_aura = "id"` counts only blows from a dealer bearing the fighter's aura of that ability (`OnDamageTaken`, `OnSwingTaken`, `OnWeaponBlowTaken`).

What the rules remember for these (internal cooldowns, units fired on, free casts spent, refunds waiting, a capped second) is each fighter's ledger: in the state hash, never in a snapshot (a player who joins again is told its spent free casts, `FreeCastsSpent`).

```toml
# Sun Tithe (a passive ability named by { type = "Proc", ability = "sun_tithe" })
effects = [{ type = "Proc", on = "OnDamageDealt", category = "Radiant", to = "LowestHealthAllyNotSelf", range_mm = 12_000, unless_aura = "molten_vigil", effects = [{ type = "Shield", amount = 0, duration_ms = 8_000, scale = { type = "Trigger", percent = 20 }, stack = "Add", max_percent = 20 }] }]
# Quarantine Shroud
effects = [{ type = "Proc", duration_ms = 8_000, on = "OnHitTaken", to = "Other", direct = true, once_per_unit = true, effects = [{ type = "DamageDone", percent = -20, duration_ms = 4_000 }] }]
# Plague Bell
effects = [{ type = "ModifyAbilities", duration_ms = 8_000, resource = "Mana", cost_percent = -50 }]
# Shadeslip
free_at_aura = "shade_pact"
```

### 4.12 Channels

Implemented in slice 1.13b ([ADR 0115](../decisions/0115-channels-and-casting-while-moving.md), proposed).

A `channel` turns a timed cast into a channel lasting its `cast_time_ms`. Its costs (health included), its cooldown and the GCD are paid as it starts, and nothing is refunded if it ends early. Its `effects` act `pulses` times, evenly, the last as it ends; each pulse picks its units again through the ability's `area`, so line of sight, range and caps are judged per pulse (a channel without an area must be `Self`). After a full run, and only then, `on_complete` acts once through the same area and the cast counts as completed (`CastCompleted`, `OnSpellCompleted` gains, beats). Gains on blows and heals, procs and stealth breaks follow each pulse's own events.

Each tick only its caster is checked: alive, not stunned, incapacitated, feared, silenced, locked out of its school, disarmed (a weapon blow) or unable to act, and still unless `cast_while_moving`. Target, range and conditions hold at the start only (Millwheel's "target within 6 m to start" is an `Enemy` ability with `range_mm = 6_000`). Interrupts end it and lock its school. Another accepted cast ends it (`Cancelled`) and goes off at once; a refused press leaves it running; within its last cast-buffer window a press is held as for any cast. `move_percent` slows its caster's walk while it lasts; `follow = false` keeps an area around the caster where the channel began. Validation refuses channels without a cast time, passive ones, and channels with `spend_all`, summons, a relay, `instant_in_stealth`, moves, a delayed or zone area, or an area around a summon; `ModifyAbilities { instant }` never makes one instant.

```toml
# Millwheel
cast_time_ms = 3_000
cast_while_moving = true
channel = { pulses = 4, move_percent = 70 }
area = { shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Enemies", max_targets = 3 }
# Floodtide Canticle (its 20 Cadence: a gain rule { trigger = "OnSpellCompleted", abilities = ["floodtide_canticle"] })
cast_time_ms = 4_000
channel = { pulses = 8, on_complete = [{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], include_control = false, max = 1 }] }
```

An area filter `{ type = "IsCastTarget" }` holds for the unit the cast names; where an area's filters name it the target takes the first place, so the cap never leaves it out. Only in an area's `filters` (in an `Any` or `All` too) of an ability cast at a unit, never in a telegraph or zone, or on its own as a `Conditional`'s `condition` on such an ability acting as it lands (no telegraph, zone or channel): the cast's target takes `then`, every other unit `else` (Twilight Reel, amended in Nightblade step a). Millwheel's area: `filters = [{ type = "Any", conditions = [{ type = "IsCastTarget" }, { type = "TargetHasAura", ability = "heel_cutter", own = true }, …] }]`. A channel runs on when its target dies or slips into stealth: its pulses pick their units through the area. Any press the cast path accepts ends it, an off-GCD one too (a proposed default).

### 4.13 Spreading and Consuming Damage over Time

Implemented in slice 1.13c ([ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md), proposed).

An ability with `spread` is a strain. On every tick of the match clock that is a multiple of its pulse, for each caster in actor order, each enemy bearing the caster's debuffs of it (a carrier, in actor order) passes a copy to the nearest other living enemy within the reach and in sight that bears none (ties to the lower actor): one jump per carrier per strain per pulse, and new hosts pass it on from the next pulse. Jumps stop while `max_hosts` living enemies bear it. A direct cast at a new enemy while the cap is full moves the strain: it comes off the caster's last direct target (the unit it last cast the strain at, remembered in its ledger), or, when that unit no longer bears it, off the host with the least time left (ties to the lower actor), `AuraRemoved` reason `Replaced`, before the new target gets it; a recast on a host only refreshes. A copy keeps the carrier's time left and amount, at most `copy_max_ms` and the effect's own `spread_max_ms`; a copy of 0 is not made. Units immune to every copy, untargetable, or stealthed beyond the sight of every living unit of the caster's team are passed by, and a carrier hidden so passes nothing on; enemy summons carry and catch it (and hold places under the cap). A fallen caster's strains no longer spread. Each jump sends `Spread { actor, from, to, spell }` before the copies' `AuraApplied`, and counts for `OnStrainJump` gains. A cleanse, dispel or consume of one host takes only its copy.

`ModifyAbilities` takes `spread = { every_ms?, radius_mm? }` for the abilities it names (each with `spread`): a modified strain pulses on the shortest pulse and reaches the longest reach among its rule and its caster's modifiers; the cap never changes.

`ConsumeAura { ability, percent }` takes the caster's auras of `ability` that it counted off the target (`AuraRemoved` reason `Consumed`, after the tick's auras land; a target immune to the burst keeps them) and deals, at once, `percent` of the damage their pulses had left after this tick (this tick's pulse still lands), before modifiers, rounded down. The burst is a blow of the consuming spell in the strain's damage categories: the caster's and bearer's current damage modifiers, the cast's `amount_percent` and shields apply to it as to any blow (not those of the moment the strain was cast). Without the aura it does nothing, so the ability's other effects still land; a `conditions` entry (`TargetHasAura`) makes it unusable instead.

```toml
# Sallow Fever (Toxic Dart's debuffs)
spread = { every_ms = 3_000, radius_mm = 5_000, max_hosts = 3 }
# Plague Bell
effects = [{ type = "ModifyAbilities", duration_ms = 12_000, abilities = ["toxic_dart", "wasting_ague"], spread = { every_ms = 1_000, radius_mm = 8_000 } }]
# Caustic Rupture
effects = [{ type = "Damage", amount = 3_600, categories = ["Poison"] }, { type = "ConsumeAura", ability = "toxic_dart", percent = 150 }]
```
