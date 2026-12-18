# ADR 0110: Summons and pet AI

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-summons`, slice 1.10b of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0109](0109-owner-only-kit-state.md) (frame room), [ADR 0108](0108-resource-systems.md) (the reserved pet triggers), [ADR 0103](0103-shields-and-modifiers.md) (the `PerSummon` shield hook), [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (areas and caps) and [ADR 0099](0099-melee-auto-attacks.md) (swings and engagement). Mechanics M41, M43 and M46 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md); the Necromancer's Ghouls are the first user.

## Context

Kits need units that are not players: the Necromancer's Ghouls (raised per enemy hit, capped, ordered, guarded with, consumed), and in slice 1.10c the Wildkeeper's companion and the Nightblade's mirror. They must be targeted, take area effects, crowd control and diminishing returns like anyone, be deterministic, and go on the wire within the 32 KiB frame.

## Decision

### Units are fighters

A summon is a `Combatant` in the arena's one `fighters` list, marked by `Combatant.unit: Option<summons::Unit>` (kind, owner, birth and expiry ticks, order, its end, swing haste, focus). The alternative, a separate list of units, would need its own targeting, areas and caps, auras, immunity, diminishing returns, zone slots, moves, events and wire codec, each a copy of the fighters' code. As fighters they get all of that unchanged: they are targeted, hit by areas and counted toward their caps (nearest first, like anyone; decided here for the kit's open question), take crowd control with their own diminishing returns, bear auras, are pushed and pulled, and their blows are ordinary `Hit`s.

- **Places.** Players are actors `0..seats`; summons follow. Teams are actor parity everywhere, so a summon takes a place of its owner's parity: the first place of that parity whose summon is gone (never one that fell or left this tick, a summon risen and replaced within it included, so nobody sees a place change hands within a tick), else a new one at the end, padded by a gone summon of the other team when the parity needs it. A summon place keeps its number while it stands.
- **Bounds.** `summons.max_per_team` (data, 18 proposed, at most 19) caps a team's living summons, so a match roster stays within the 44 places of `MAX_ROSTER`. Past it the owner's oldest summon of any kind is replaced; with none, nothing rises.
- **No kit.** A summon plays by an empty kit (no spells, resources, passives or weapon); its `class` is its owner's, for the client's colours only. It swings by its unit's `attack` (reach, time, damage, categories), its order's haste included.
- **Gone is not dead.** A summon that dissolves at its lifetime's end, is replaced past a cap, is consumed or goes with its owner falls with nothing on it, and the tick sends `Despawned { why }` instead of `Died`. One that is killed dies as anyone (`Died`, its killer credited).
- **Rounds.** Only players decide a round: a team with only summons standing has lost. Summons die with their owner. On the server's scoreboard (one seat a player, also when a session starts from a roster with summons) a summon's blows and killing blows are its owner's; what summons take and their deaths are nobody's score.
- **Hub worlds** ~~raise nothing (the plaza has no summons)~~ raise pets into slots of their own since 2026-12-15 (below).

### Data

`[[units]]` in a class file (its id, name, health as a percent of `summons.reference_health`, damage taken, speed, lifetime, cap, `cap_raised_by` auras, leash, follow distance, model, school, attack), validated with the class's abilities. Effects: `Summon { unit, count, at = Caster | Target | Point, cost, min_total }` (an area raises one beside each enemy it hits; `cost = { resource, amount }` is paid by each as it rises, and one its owner cannot pay for does not rise and replaces nothing; with an area, `min_total` is the fewest that rise in all when it picks anyone, the extras beside the first unit picked: Reaper's Crescent's two) and `CommandSummons { unit, order = Attack | Guard, duration_ms, swing_percent, max }`. An ability's `summons = { unit, at_least, consume, consume_all, share }` needs and spends summons, or with `share` (a `Self` ability without an area) lands its effects on the caster's living summons too (Funeral March); such an ability must be instant, since they are counted and spent as it is cast. Two conditions read the roster as the tick began: `CasterSummons { unit, at_least, at_most }` (Grave Wardens' "if you have none", `at_most = 0`) and `SummonWithin { unit, within_mm }` (Clutching Dead's "a Ghoul within 3 m of the target"); they work in a `Conditional` and an area's `filters`, and the loader refuses them as cast gates, which do not see the roster. All numbers are data; the `test_melee` fixture holds one unit and six spells (and shares Test Unchain) for the tests.

### Pet AI

Server-side and deterministic, run each tick from the state as it began, before movement (`summons::steer`), as a unit's input (its own commands are refused):

1. An `Attack` order's living target, or a `Guard` order's ally (follow it within `follow_mm`, swinging at whatever enemy is in reach).
2. Else the enemy its owner chose (engaged by a cast), the one its owner last cast a hostile spell at (`focus`), or the one its owner swings at, in that order, if it is within `leash_mm` of the owner.
3. Else the nearest enemy player, then the nearest enemy summon, within the leash.
4. Else back to its owner, within `follow_mm`.

It never picks, and never swings at, an enemy its owner holds under a fear or an incapacitate, even under an order. Unordered, it also leaves alone an enemy under any control that damage breaks, whoever cast it (a partner's sap or fear: the proposed answer to the kit's open question), so steps 2 and 3 skip such enemies and its engagement is never "chosen". An `Attack` order chooses its target, like its owner's own chosen swings: ~~it may break a partner's control, never its owner's~~ since the user's decision of 2026-12-12 ([ADR 0099](0099-melee-auto-attacks.md)) its claws pause on an enemy under any control that damage breaks, whoever cast it, and resume when the control ends (the order and the chase stay); its owner's fear stays off limits as before. Once it has an enemy it swings only at that enemy, not at those it passes. It walks with the map's slide like any fighter; crowd control stops it as it stops anyone.

### Consuming

Spent summons are the caster's nearest of the kind, up to `consume` (or all); the count reaches the cast's effects (`PerSummon` shields), and they go in phase 4c, after the tick's moves. Like every scaling, the count is of the state as the tick began: a summon killed by a blow of the same tick counts toward the shield, then dies (`Died`, scored, `OnPetDeath`) rather than being despawned. Too few is refused before anything is paid, `NoSummons`, on the server and in `can_cast`.

### Triggers

`OnPetHit` (a claw of one of the fighter's summons that struck an enemy) and `OnPetDeath` (one killed by an enemy, not one gone without dying) are live.

### Wire

`FighterState.unit` (after `tempo`; a delta's `MASK_UNIT`, bit 22); a match's `fighters` are its players and then their summons (`MAX_MATCH_FIGHTERS` 44), decoded only if `arena_sim::arena::valid_match_roster` holds (summons after players, each owned by a player of its place's parity, each team within its limit); the scoreboard has one entry per player; `Summoned { actor, unit, spell, kind }` and `Despawned { actor, why }` are checked (the spell raises that kind; only a summon despawns). A summon has no cooldowns or held cast, so it is concealed for every recipient, its owner's included, and ADR 0109's "one fighter in full" rule stands as is.

Frame: the worst match with summons (6 players at their widest, one in full, and 38 summon places each with full shields, every diminishing-returns window, a move, an engagement and its own state at the longest varints, a full scoreboard and 256 events) is **17,627 bytes, 19,159 with two-byte spell indices**, of 32,768 (`the_largest_match_with_summons_fits_a_frame`). The worst hub world is unchanged at 19,134 / 20,666.

### Clients and bots

The client takes a match snapshot's summons into its local numbering (a summon keeps its place, or swaps with its pair's when the local teams swap parity, padded by a gone summon), renumbering owners, orders, focus and engagements (the engagement was not renumbered before; it is now). A summon is drawn as a 75% practice body of its team's colour; a gone one is hidden. The page knows players only: summons have no tags, frames, nameplates, hover, combat text or click and Tab targeting yet (deferred; a "your pets" frame is Phase 2), which keeps the bridge's contract unchanged. Bots and the headless policy fight players first (the bot ignores summons; the headless policy takes them only when no enemy player is left).

### Versions

`RULES_VERSION` 24, `PROTOCOL_VERSION` 32 (Rust, `web/src/domain/network.ts`, both golden Hello frames).

## Not expressible yet (kit rules left for later)

Every summon rule of the Necromancer's kit is expressible except these:

- Carrion Bloom (slice 1.10c): its target is "your Ghoul nearest your current enemy target", and its burst is an area around that Ghoul after a 0.5 s telegraph, none for a Ghoul killed meanwhile (areas centred on a summon, M07 and M10).
- Grave Wardens' 40% damage transfer to the guards, split evenly, ending when both guards die (M50, slice 1.12). The guard order, and the Ghoul that rises when there is none, are built.
- Hollow Brand refreshed by each Ghoul claw on the branded target (M15, slice 1.13).
- Clutching Dead's grappling Ghoul not clawing while it holds (the longer stun with a Ghoul near is built): it needs a "hold" order on the nearest summon for the stun's length, a new order on the wire. Left for 1.10c.
- Dread Visitation's fear breaking after 15% damage taken, Ghoul claws included (a damage threshold on a control; not a summon rule, so not this slice's).
- The persistent companion, relayed abilities and the mirror summon (slice 1.10c), and targeting summons by click and Tab, their frames and nameplates (1.10c).

Proposed defaults the kit's open questions leave to playtests: summons count toward area caps, nearest first (above); summons leave alone any breakable control, a partner's included, ~~unless ordered~~ ordered or not (since 2026-12-12: an ordered summon's claws pause on it, above); and an enemy hit by a claw gains its swing-taken resource (`OnSwingTaken`), since a claw is a swing.

## Consequences

- Every rule that works on fighters works on summons with no copy; a rule that must not (round end, scoring, the hub) checks `unit`.
- A summon's place is reused, so clients must not keep per-place state across a `Despawned` (the client hides gone summons and does not glide a reused place, since a place is never reused within a tick).
- The roster's shape is now checked by one function shared by the rules and the decoder (`valid_match_roster`).

## Amendment: a guard's mark (2026-12-14)

The user decided that Grave Wardens' guard is a purgeable Magic buff, but a guard order lived only on the summons, so nothing on the ally could be purged. `CommandSummons` gains `mark` (a timed `Guard` order only; the loader refuses it elsewhere): the guarded ally bears a mark, an aura of the ability's dispel type (a buff), for the order's duration. At the end of each tick a unit whose `Guard` order names an ally whose mark from the unit's owner, for the unit's kind, was removed that tick (dispelled, expired or pushed out of a full aura list) goes free, so its share of the ally's blows stops. Nothing new is stored: the end reads the tick's `AuraRemoved` events. `RULES_VERSION` 43.

## Changed by the user, 2026-12-15: summons in hub worlds

The user: "there's a bug with summons in the hub, its not summoning my umbral, i also noticed this on the other classes not summoning their pets". `Arena::raise` returned early outside a match, as this ADR decided. Hub worlds now raise pets. **Status: proposed** (built on `auto/hub-summons`, for the user's browser check, BROWSER.md scenario 35); the user decided the player cap and the roster size, the rest is proposed.

- **Slots (proposed).** A hub world's pet is a fighter in a slot of its own, `Occupant::Summon` (team 0, friendly to every player, hostile to the training enemies), with a fresh fighter id. A world has no parity, so a pet takes the first vacant slot, else a new slot at the end. Its fighter's `unit` names its owner's `Player` slot.
- **Roster size (the user's decision, coordinator 2026-12-15).** `MAX_ROSTER` rises from 44 to **64**, the most a `u64` bit set of actors (a zone's holders and entered, the stealth masks) can name; an assert keeps it there. A match keeps its 44 places (`MAX_MATCH_ROSTER`, used by its summon placement, roster check and the wire's `MAX_MATCH_FIGHTERS`), so matches do not change.
- **Players per world (the user's decision).** `HUB_PLAYER_CAP` falls from 40 to **20**. A world holds 20 players, 4 training enemies, 4 healing dummies ([ADR 0075](0075-training-dummies-stand-still.md) amended the same day) and 36 places for pets (`HUB_PET_PLACES`): every player can have at least one pet out, most two.
- **Per owner (proposed).** A player has at most `summons.max_per_team` (18) pets holding a place; past it its oldest (not its companion) is replaced, as a team's cap is in a match. The kind caps (`cap`) apply as in a match.
- **A full world (the user's decision on the policy, proposed in its details).** When no place is free, a rising pet replaces a pet of the player with the most pets out (ties: the lowest slot), if that player has more than the raiser would have after rising: their oldest standing pet, or their companion awaiting regrowth only when that is all they have. Otherwise it does not rise (and costs nothing). The replaced pet goes with `Despawned { Replaced }` and the new one takes its slot in the same tick, under a fresh id, which tells clients it is another fighter; a match never reuses a place within a tick.
- **Arrivals.** A join never fails because of pets. A player arriving to a world with no free slot takes the slot of a pet that is gone, else of the pet the fair-share rule would replace (any player's with the most). This can only happen when pets fill places players left empty (fewer than 20 players, more than 36 pets); the pet goes silently (no `Despawned`, which would name a slot no longer the pet's).
- **Leaving, class changes.** A leaver's pets go with it, and a player's pets go when it changes class, silently; aims at them are interrupted as at the fallen.
- **Falls and gone pets.** A pet that falls or goes keeps its slot to the tick's end (so its `Died` or `Despawned` names it) and the slot is vacated at the next tick's start; it never stands up again. A companion awaiting regrowth keeps its slot and regrows as in a match.
- **Companions.** At each tick's start, a standing player whose class has a companion and has none holding a place gets one beside it (arrival, class change, standing up from a fall, a place freed), with no event (the roster and fighters show it).
- **Swings.** Hub worlds run swings (`auto_attacks`), ~~but only for pets: players never engage in a hub, so their casts and the attack input do not start a swing~~ for pets and, since 2026-12-18, for a player's weapon at a training enemy the player chose ([ADR 0099](0099-melee-auto-attacks.md) amended). A pet swings at training enemies only (players and healing dummies are its friends).
- **Never pinned or spared.** A pet is not a practice post: it moves, takes fears and falls.
- **Roster check.** `valid_hub_roster` takes a fighter as a pet exactly in a `Summon` slot, owned by a `Player` slot, never waiting to respawn, within the per-owner limit, with no order or focus on a vacant slot; only a pet or (since 2026-12-18, ADR 0099 amended) a player who chose it may be engaged, and only with an enemy.
- **Wire.** `WireOccupant::Summon` (3) at the enum's end; a world snapshot has up to 64 fighters. The world server hides a blocked player's pets with it and scrubs a pet's order, focus and engagement aimed at a hidden slot. Rules version 51, protocol 45.
- **Frame.** The worst hub world is now 64 fighters: one player in full, 19 concealed players at their widest; 8 practice posts at full health, waiting as long as a wait may, each with a full set of the widest shields, every diminishing-returns window, lockouts, tempo and anchors (everything the roster check lets a post hold but a move); 36 pets with what a unit may hold (full shields, every window, a move, an attack order, focus and engagement at the last slot); and 256 events: **28,853 bytes, 30,741 with two-byte spell indices**, of 32,768 (`the_largest_world_snapshot_fits_a_frame`, corrected after the fresh-eyes review of 2026-12-16: the first count gave the posts no auras and the pets state a unit never holds). The worst match with summons is 20,498 / 22,206 (`the_largest_match_with_summons_fits_a_frame`). 64 fits, with 2,027 bytes to spare.

Two known presentation effects, left as they are (proposed): in a full world a replaced pet's slot is reused within the tick (its `Despawned { Replaced }` and the newcomer's `Summoned` name the same actor, the newcomer under a fresh id), so a client sees that slot change hands in one tick; and a client predicting in local order (its own player first, `world_order`) may place a pet it predicts in another slot than the server, whose fair-share rule ties by lowest server slot. Both show at most as a pop the next snapshot corrects.
