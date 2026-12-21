# ADR 0111: Companion, relays and mirror

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-companion`, slice 1.10c of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0110](0110-summons-and-pet-ai.md) (summons are fighters), [ADR 0106](0106-movement.md) (leaps, teleports, swaps), [ADR 0102](0102-telegraphs-and-ground-zones.md) (telegraphs and zones) and [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (areas). Mechanics M44, M45 and M42 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md), and the unit-centred parts of M07, M10, M29, M30, M43 and M46; the Wildkeeper's Rootbound Hound, the Nightblade's Umbral Double and the Necromancer's Carrion Bloom and Clutching Dead are the users.

## Context

Slice 1.10b made summons fighters. Three kits need more: a companion that is always there and comes back (the Wildkeeper's hound, whose abilities the owner casts but which resolve from where the hound stands), a shade that repeats its owner's blows (Umbral Double), and areas that sit on a unit rather than the caster, the target or a point (Pack Oath around the hound, Carrion Bloom around a Ghoul). The page also knew players only; summons needed tags, plates, a frame and targeting.

## Decision

### The companion is a summon that does not end

A unit with `companion = { regrow_ms, area_taken_percent }` is a companion: `lifetime_ms = 0`, `cap = 1`, no `cap_raised_by`, never `untargetable` or a `mirror` (the loader refuses otherwise). A class passive `{ type = "Companion", unit }` (at most one a class) raises it beside its owner as the round starts (`Arena::seated`), in a summon place of the owner's parity; an ability's `Summon` may raise one too (the fixture's way, below).

- **No lifetime, no new fields.** While it stands its `expires` equals `born` and the lifetime check skips companions. Killed, its `expires` becomes the tick it regrows (`regrow_ms` later); it keeps its place (a place is held by a standing summon or a companion waiting, `holds_place`), counts toward its team's limit, and is never the place another rises in. At the end of the tick its time is up it stands again beside its owner at full health with no order, and the tick sends `Regrown { actor: owner, unit }`. One gone without dying (its owner fell, it was consumed or a new one replaced it) has `expires = born` again: it never regrows. Keeping the state in `expires` needs no new field on the wire or in the hash.
- **Areas hurt it less.** `area_taken_percent` (within `modifier_limits`) stands in for its `damage_taken_percent` against a blow of a spell with an area. The fixture hound takes 30% less, 50% less from areas.
- **It never decides a round** and dies with its owner, as every summon. Another kind's rise never replaces it past the team limit.

### Orders

`CommandSummons` gains `Hold` (stand on an enemy, face it, never swing: Clutching Dead's grappling Ghoul) and `ByTarget` (a companion only: `Attack` an enemy, `Guard` an ally, back to free on the caster itself: Send the Hound), `within_mm` (only units within that of the target: the Ghoul within 3 m) and `duration_ms = 0` (a companion's order lasts until another, `UNTIL_REPLACED`). A companion's free order is **Heel**: it follows its owner within `follow_mm` and bites the nearest enemy engaged with its owner within its owner's melee reach, else nothing. Its `Attack` is **Harry**: it chases and bites that enemy until the enemy is past the leash from the owner (`leash_mm`, 40 m on the fixture), when the order ends at the end of the tick. Guard is 1.10b's; guarding an ally who has fallen ends at the end of the tick (a companion back to Heel, another unit free). Hold lasts its time and then the unit is free, not back on the order it had before: a Ghoul's free order attacks its owner's focus, which after Clutching Dead is the held enemy, so it claws on at the same target without another field on the wire. A unit that does not swing (`Unit::swings`: a mirror, or one holding) never auto-attacks.

### Relayed abilities

An ability's `relay = { unit, mode = "Always" | "Fallback", range_mm }` names the caster's companion (a companion unit).

- **Always** (Bowl Over, Gnaw Away, Trade Ground): the ability's range and line of sight are measured from the companion, standing and in control (not stunned, incapacitated or feared); without one it is refused, `NoCompanion` (a new rejection). On a `Self` ability its `range_mm` is how far the companion may be from the caster (Trade Ground's 40 m, the loader's one exception to `Self` abilities having no range).
- **Fallback** (Through the Hound, Pack Oath, Sink to the Roots): the caster's own range and sight first; when the target is out of them, the companion's within `relay.range_mm` (15 m for the heal), checked at the start and the end of a timed cast like any range. A cast that does not actually go through the companion keeps the lag-compensated range check every other cast has; one that does is checked as things stand on the tick (the companion's position has no history).
- A timed cast that must go through its companion (`Always`, or a `Self` one with the companion's `range_mm`) is checked for it again as it completes: gone or out of reach, the cast is interrupted `OutOfRange` (no new interrupt reason on the wire).
- An `AroundCaster` area of a relayed ability is centred on the companion (Pack Oath; a Fallback one on the caster while the companion is down). If the companion falls while the ring lasts, it carries on around the caster for the rest of its time (the kit: "on the keeper if the hound is dead"), and then may pick the caster.
- The rules expose `relay_via(fighters, layout, actor, target, spell)`, the companion a cast goes through, and the client draws the **relay thread** from it (a thin beam from the companion to the target while the cast lasts; teal for an ally's cast, ember for an enemy's): nothing on the wire.
- `usable_while = ["Silence"]` already lets an ability be used while silenced (ADR 0104); the relayed Beast commands carry it.

### Companion moves

`Leap { to = "Target", stop_mm, by = "Companion" }` leaps the companion to the target (`stop_mm` short; Bowl Over, Stand Over); `Teleport { to = "Companion", offset_mm }` puts the caster beside its companion (Sink to the Roots' rising); `Swap { with = "Companion" }` trades the caster's and its companion's places (Trade Ground). Each needs the ability's `relay`; without a companion in control the move does nothing. They are the 1.7 moves (`forced.rs`), with the companion as the mover or the place.

### Areas centred on a unit

`shape = { type = "AroundSummon", unit, radius_mm, consume }` centres an instant ability's circle on the caster's living unit of that kind nearest the target within the ability's range of the caster (refused `NoSummons` with none). The range is the unit's from the caster, as the kit has it ("your Ghoul nearest your current target", 40 m): the target itself needs no range or sight from the caster. A telegraph or zone of it carries its anchor (`GroundArea.anchor`, hashed and on the wire): each tick it follows the unit, and if the unit falls first it ends without acting (a relayed ring instead carries on around its caster, above). With `consume`, the burst spends the unit as it acts (`Despawned { Consumed }`; at cast for an instant one): Carrion Bloom. An area never picks its own anchor (`Placement.excluded`): Pack Oath never heals the hound.

### The mirror

A unit with `mirror = { percent, abilities, categories }` and `untargetable = true` (Umbral Double's shade) rises beside its target (`Summon { at = "Target" }`) bound to it: its order is `Attack { target }` for its whole life. It does not move or swing; each time its owner's listed ability lands a `Hit` on that target, the mirror deals `percent` of the dealt damage to it as its own `Hit` (same source). It fades (`Despawned { Expired }`) when the target is down or farther than its leash from the owner, and at its lifetime's end. `untargetable` makes it untargetable by everyone: enemies (the 1.6 rule) and its own side alike, by casts and by areas (`Combatant::untargetable_by_all`).

### The page (Lane B, pending human review)

A match's summons get tags `Summon{actor}` and their own list in the bridge (`summons`: kind, owner, side, health, order, a waiting companion's regrowth time, untargetable). They are clickable and selectable, Tab-targetable after the enemy players (Tab ranks players first), plated smaller in their side's colour, carry combat text, and a pet frame under the player's frame lists the player's own summons, companion first, with health and order (or "Regrows in n s"); a row click targets. The roster, scoreboard and spectator views still hold players only.

### Fixtures

`test_melee` gains `test_hound` (companion), `test_shade` (mirror) and `test_call_hound`, `test_send`, `test_relay_mend`, `test_bowl`, `test_oath`, `test_trade`, `test_rise`, `test_gnaw`, `test_umbral`, `test_bloom`; Test Clutch now holds with the nearest Ghoul. The fixture's hound rises by an ability rather than the passive, which would raise one for every melee fixture in every test; the passive's loading is data-tested, and raising at round start is tested through `Arena::raise_companions_by`, which takes the class-to-companion lookup (the round start passes the class passive's): a 1v1 where only one side has a companion (padded where its parity needs it), the roster valid and restored the same. A fixture's kit may now hold more lingering abilities than a fighter holds areas (`MAX_FIXTURE_KIT_ABILITIES` 90); its oldest area gives way.

### Wire and versions

`WireOrder::Hold` (after `Guard`), `GroundArea.anchor: Option<u8>` (after `entered`), `WireRejection::NoCompanion` (variant 24), `WireEvent::Regrown { actor, unit }` (variant 24; refused unless `actor` is a player and `unit` a summon). Frame: the worst match with summons (a companion on every player among them) is 17,715 bytes, 19,247 with two-byte spell indices; the worst hub world 19,485 / 21,017; of 32,768. `RULES_VERSION` 25, `PROTOCOL_VERSION` 33.

## Not expressible yet (kit rules left for later)

- Deferred to slice 1.13 (procs, channels and modifiers), three kit rules: Harry's 50% slow on each bite (a bite that applies an aura; pets carry no spells), Sink to the Roots' teleport when its aura ends (an aura-end trigger; the rising is built as its own ability), and "heals 10% stronger while the hound is dead" (a passive condition on the companion's state).
- Guard's 15% and Stand Over's 40% damage transfer to the hound (M50, slice 1.12).
- Bristling Howl's fear running from the hound (M64, slice 1.15); its area around the hound is expressible.
- The mirror repeats a share of the dealt blow (the target's modifiers apply once, before the share); its `categories` are data only for now.
- Bots fight players only (ADR 0110); they do not target summons or use relays.

## Consequences

- A companion is a summon with one more state ("waiting"), so every summon rule holds for it; the rules that must treat it apart (lifetime, the team limit's replacement, owner death) check `is_companion`.
- An area may follow a unit; client decals already redraw at the area's centre each snapshot.
- The page lists summons apart from the roster, so seat counts, the scoreboard and spectating are unchanged.

## Amendment (2026-12-13, Phase 3a Nightblade)

A mirror's `categories` are now applied: each copy is a blow of the mirror's own categories, not the repeated blow's (Umbral Double's shade copies as Shadow damage). An immunity to those categories refuses the copy (`Immune`, nothing dealt), and modifiers keyed on them apply where the copy meets them afresh (a link moving part of it to an ally: that ally's Shadow taken modifier applies). The share is still of the dealt blow, so the target's own modifiers apply once. An area's blow is copied only on the unit its cast names, so Twilight Reel's splash on the shade's target, cast at a neighbour, is not repeated. The user's decision 4 (2026-12-13) limits Umbral Double to direct hits: its `abilities` list Twinfang Cut, Crescent Toss, Twilight Reel and Quiet Severance, not Hollow Rend's damage over time. `RULES_VERSION` 38.

## Amendment (2026-12-14, Phase 3 Wildkeeper slice 1, proposed)

- A companion's move may go to its owner: Stand Over cast on the keeper itself (the decision taken while the user slept, proposed, to confirm) has the hound leap to the keeper, heal it and take 40% of its blows for 6 s. Before, a move to the caster was dropped, so the hound stayed where it was. The caster itself still never moves to itself. A leap that chases a unit (the hound's Bowl Over and Stand Over) is now a valid motion on the wire and in a restored state, as a charge was: before, a snapshot with the hound mid-leap was refused (found by the network bot test once the Wildkeeper became playable). `RULES_VERSION` 48 (46 on its first branch, renumbered when it joined the Tidesinger's line).
- Bots now use relays (Phase 3 step c, ADR 0126): a rule's range is measured as the server does (an `Always` relay's from the companion in control, a `Fallback` one's from the bot or else the companion within the relay's range), a relayed self area counts enemies around the companion, and bot conditions read the companion's order (`CompanionOrder`, docs/BOTS.md). Bots may aim at enemy summons and companions (`EnemyUnit`), so the Wildkeeper's bot sometimes brambles an enemy hound or Ghoul.

## Amendment (2026-12-15, Phase 3 Wildkeeper slice 3, proposed)

- A companion's order is drawn above it for everyone who sees it (ADR 0127, its Wildkeeper section): a sign while it guards or harries, none at heel. Its owner also sees a ring on the ally it guards or the enemy it harries, a burst as each order is given and a burst on it as it is called to heel (not when an order runs out by itself). Presentation only, from each unit's order already on the wire.
- Tooltips name a `Fallback` relay's reach (`{relay}`, ADR 0121), and an area around the caster of a relayed spell reads as round the companion.

## Amendment (2026-12-18, the mirror is drawn as its owner's shadow)

Presentation only; the rules are unchanged. Umbral Double's shade was the placeholder summon body (its team's colour at 0.75 scale). A mirror is now its owner's shadow: its owner's body at full size, with the same look and the same drawn weapons, standing in its owner's stance, near-black with a faint violet outline ([ADR 0112](0112-stealth.md), amended the same day, says how a body is drawn as a shadow). `appearance::lend` lends it its owner's look, which it follows; its class, and so its weapons and stance, is its owner's already. It rises out of nothing in 0.4 s. Each copied blow is its own `Hit`, so it already asked for the spell's clip and swing: with a body that has the clips, the shade strikes together with its owner. Its side shows as any unit's does, by its plate and the target marker. Other summons keep the placeholder body until they have models. Pending human review.

## Amendment 2026-12-21: Tab skips summons

The user: "tab target should not target pets". Tab, Shift+Tab, a Tab hold and a harmful ability's automatic target (ADR 0062) choose among the enemy players only. Summons and companions stay clickable and selectable.
