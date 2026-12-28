# ADR 0113: Links and bonds

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-links`, slice 1.12 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0103](0103-shields-and-modifiers.md) (the damage and healing pipeline), [ADR 0108](0108-resource-systems.md) (gain rules, health costs), [ADR 0110](0110-summons-and-pet-ai.md) and [ADR 0111](0111-companion-relays-and-mirror.md) (guard orders, the companion) and [ADR 0112](0112-stealth.md) (per-viewer hiding). Mechanics M49 to M54 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md); the Bloodbinder's Kinbond, Communion of Blood, Exchanged Hearts, Vein Hook, Threadwalk and Lifeprice, the Nightblade's Shade Pact, the Necromancer's Grave Wardens and the Wildkeeper's Guard order and Stand Over are the users.

## Context

Several kits move damage or healing between units: a bond that takes a share of an ally's blows and returns spare healing (Kinbond), a group that splits every blow evenly and echoes the caster's heals (Communion), pacts and guards that move a share to the caster, the companion or guarding summons, a health swap, and leech. Each needs a fixed place in the ADR 0103 pipeline, deterministic rounding, and a tether that shows the link without telling where a hidden unit is.

## Decision

### A link is an aura

`{ type = "Link", duration_ms, leash = { range_mm, break_ms }, one_per_caster, redirect = { percent, stage, to }, share, echo_percent, reach_mm, overheal }` puts a helpful aura (`AuraEffect::Link`) on each unit the ability reaches; its caster is the link's other end. Every number is data; the fixtures' are the kits'.

- **Bond** (M49): `one_per_caster` keeps the caster's link of that ability on one unit: landing on another removes it elsewhere (`AuraRemoved`, `Cancelled`). With a `leash`, the aura's `amount` counts the ticks its ends have stood farther apart than `range_mm` (back to 0 within it); at `break_ms` it breaks (`Broken`), and it breaks as its caster falls. Without `duration_ms` it lasts until broken (the longest round), which needs a leash or `one_per_caster`.
- **Redirect** (M50): `percent` of each blow on the bearer goes to the link's caster (`to = "Caster"`) or the caster's living companion (`"Companion"`), taken from the amount before the bearer's modifiers (`stage = "BeforeReductions"`: the dealer's damage-done and the receiver's own damage-taken then apply to the part) or from what the bearer's modifiers, crits and resilience leave (`"AfterReductions"`: the receiver's damage-taken applies again). A summon's `[[units]] guard = { percent, stage, range_mm }` does the same for every unit of that kind guarding an ally (Order `Guard`) within `range_mm` of it (one still running to the ally takes none; the kits name no range, so the fixtures' 10 m is proposed), the share split evenly among an owner's guards of a kind (Grave Wardens' two Ghouls, the hound's Guard). Every redirect and guard on one blow together move at most `links.max_redirect_percent` (80) of it, in aura order then guards, the last cut to what is left.
- **Share** (M51): with `share`, a blow on a bearer is split evenly across every living bearer of the same caster's link of that ability within `reach_mm` of the struck unit, after the struck unit's reductions; each other part then passes its receiver's damage-taken, immunity and shields. The division rounds down and the remainder stays on the struck unit.
- **Echo** (M52): with `echo_percent`, the caster's heal on one bearer heals every other bearer in reach for that percent of the heal's amount after the caster's healing-done only (the healed bearer's healing-taken does not shrink it), each echo through its own receiver's healing-taken. Direct heals and heal-over-time pulses echo; a leech heal does not.
- **Overheal** (M52): with `overheal`, healing past full on the bearer flows to the caster, and past full on the caster to the bearer (the receiver's healing-taken applies).
- **Lifeprice**: a heal from a spell with a health cost never reaches its own caster through a link (neither echo nor overheal).
- **One hop**: moved damage and healing never move again.
- **Own blows and never-lethal blows**: a unit's own blow on itself (Brimming's pulse) is never redirected or shared, and a blow that may not fell its target (a never-lethal pulse) fells no receiver of its parts either: each keeps at least 1 health.

### Swap, leech and the bond partner

- `{ type = "SwapHealth", mode = "Values" | "Percent" }` (M53) on a `FriendlyNotSelf` or `BondPartner` ability swaps the caster's and the target's current health (or shares of their maxima) after the tick's damage and healing, each clamped to its own maximum and never below 1, nothing when either falls that tick. Shields stay. What each loses is health lost for `OnHealthLost` gain rules, and a rule's `caps = [{ ability, max }]` caps what one source grants (Exchanged Hearts' 30 Blood).
- `leech_percent` on a `Damage` effect (M54) heals the caster for that percent of what the blow dealt in all after reductions and before shields, through `healing()`.
- `target_type = "BondPartner"` (Threadwalk) aims at the caster's bond partner (the unit bearing its `one_per_caster` link) whatever the cast names, refused `NoBond` without one; range and sight apply as to a friend.

### Pipeline order

For each blow (`land_blow`, the ADR 0103 order with links in it): base amount → before-stage redirects come off the base → the dealer's damage-done and the struck unit's damage-taken → crits and resilience → after-stage redirects and guards (of that result) → the even share → events (`Hit` on the struck unit, then for each part a `Transferred` and the receiver's `Hit` or `Immune`) → combat phase 4c drains each unit's shields from its own `Hit` → damage to health (capped at health) → leech heal queued from the total → heals land (each queued with its healer's healing-done, each receiver's healing-taken applied once as it lands), each followed by its overheal flow and echoes → health swaps → gains, which do not count a moved `Hit` as one of the dealer's hits (`OnHit`, `OnSwingTaken`, `OnPetHit`) but do count it as health lost → deaths. Every moved `Hit` names the original dealer, so scoreboards and killing blows credit it; links read the state as the tick began.

### On the wire and the screen

`Transferred { actor, from, to, amount, kind, link }` (protocol 36) precedes each moved part; `NoBond` is a rejection. Link auras travel as auras, `amount` their leash count. A recipient is never sent a link aura cast by a unit hidden from it, the shared hash drops every stealthed unit's links, and `Transferred` naming a hidden unit is withheld, so a tether never places a hidden unit. The landing, refresh and end of a link a hidden unit cast are withheld from that recipient too. The client draws a placeholder tether from each bearer to its caster (palette teal for the player's team, ember for the other, pending human review), none when either end is hidden or down; the page shows the link as a buff on its bearer's frame, a link lasting until broken without a clock (`untimed`). Telemetry counts a moved part's damage but not as another hit (`moved_hits`).

## Consequences

- Rules 28, protocol 36. The melee fixture carries `test_kinbond`, `test_communion`, `test_shade_pact`, `test_stand_over`, `test_hearts`, `test_vein_hook` and `test_threadwalk`, guard shares on `test_hound` and `test_ghoul`, and a capped Blood rule; its kit limit is 101.
- Communion echoes every heal its caster casts on a linked unit. The kit's "every Blood-cost heal" needs no filter: every Bloodbinder heal costs Blood or health, and Lifeprice (a health-cost heal never reaches its caster) already keeps health-cost echoes off the Bloodbinder.
- Not expressed (listed for the kits): "within 40 m of each other" is read as within reach of the struck unit; Kinbond cast before the round starts; the shared cooldown of Exchanged Hearts with Opened Artery (slice 1.13); Shade Pact's Shadeslip cooldown rule (1.13).

## Amendment: the Bloodbinder (2026-12-14, proposed)

Phase 3 slice 1 for the Bloodbinder (`auto/bloodbinder-core`), rules 46:

- **Lifeprice outside the links.** A heal of a spell paid in health never lands on its caster directly either (`land_heal`, the same test as the links': under Ichor Carapace the spell is paid in Blood and counts as not paid in health), and a ground zone of an ability with a health cost gives its caster no place ([ADR 0102](0102-telegraphs-and-ground-zones.md), amended): Communion of Blood heals the allies it links but not the Bloodbinder, and Crimson Font's three places go to allies. The zone reads the ability's data cost (its places are not tied to how one cast was paid).
- The shared cooldown of Exchanged Hearts with Opened Artery is now expressed with `shared_cooldown` (either starts the other's at its own length, proposed); Kinbond is Magic (an enemy purge cuts the bond, proposed).
- Blood from enemy blows, moved parts included, is 1 per 2% (`OnDamageTaken`, `every_percent = 2`); health paid and swapped stays 1 per 1% (`OnHealthLost` filtered to the health-cost abilities and Exchanged Hearts), proposed.

## Amendment: links drawn (2026-12-14, proposed)

Phase 3 Bloodbinder step e (`auto/bloodbinder-visuals`). The client now draws each `Transferred` event (the wire already carried it) as a short pulse along the link from its `from` to its `to`, in the link ability's look ([ADR 0127](0127-class-weapons-swings-tints-and-clips.md), its Bloodbinder section): so a damage share (Kinbond's share of a blow, Communion of Blood's split) runs from the struck unit to the one that takes the share; a heal's echo or a bond's overheal from the unit healed to the one that gains the echo or the overflow; Exchanged Hearts' swap from the unit that lost health to the one that gained it. It needs both ends shown, as the tether does. The tether keeps its side colours (teal for the viewer's team, ember for the other), so both teams read a bond the same way. Presentation only; no rules or protocol change.

## Alternatives considered

- **Links as a separate state** beside auras: more wire and hash surface; an aura already carries a caster, a duration, a dispel type and an amount.
- **Splitting after shields**: shields would absorb what a link should have moved, against the kits' "before the ally's absorbs".
- **Remainders shared round-robin**: deterministic too, but the struck unit keeping them is simpler and never favours a receiver.

## Amended 2026-12-21: Crimson Font heals its caster

The user: "Crimson Font should allow you to also be healed from it ... clotting ward as well should also be applied to yourself as well." An ability with a `health_cost` may set `heals_caster`. Its heals then reach the caster, and its zone gives the caster a place, as an exception to Lifeprice (validation refuses `heals_caster` without a health cost). Crimson Font is the only such ability. Clotting Ward, a shield and not a heal, now targets `Friendly`, the caster included. The other health-cost heals still never land on their caster. Rules version 61.

## Amended 2026-12-23: a link's own tether

The user, on the Bloodbinder's links: the green line between the players should go, Communion of Blood's red swirl round both is enough, and Kinbond's (also seen in Threadwalk, which travels it) should be "a blood line connecting them instead of the green". A link spell's second-generation look may set `tether` (assets/data/visuals/, `[fx.<id>]`): `"line"` (the default: the side-coloured placeholder above), `"hidden"` (none) or `"blood"`, a dark, wet strand of blood that sags and wavers, uneven in width, with slow crimson pulses running from the caster to the bearer and drops gathering under it and falling (`bond_tether.rs`; a camera-facing ribbon of vertex colours, unlit and alpha blended, the same on both web builds). Where two links bind one pair the most visible style is drawn. The strand kept no side colour (changed 2026-12-24, below). The registry refuses `tether` on a look none of whose abilities lays a link. Kinbond draws blood, Communion of Blood none. Hiding is unchanged: a tether still needs both ends shown and standing.

### Amended 2026-12-24: whose bond it is, and none invisible

Accepted in principle at the user's request 2026-12-24; the look is pending the user's review.

- **The strand has a faint edge.** The user decided that Kinbond's cord must show whose it is: it keeps its blood and gains an edge in the colour the plain line uses (`bond_tether::side`, the one source; there is no player setting for these colours today, and one would belong there), teal for the viewer's team, ember for the other. The first version, a bright rim, was too strong for the user (2026-12-25), so the edge is now a thin, soft, less saturated band drawn behind the blood, which it never colours; it gives off no glow, and readable on a second look is enough. Its opacity is one number, `links.side_edge` in assets/data/visuals/shared.toml (0.5).
- **Communion of Blood has the same edge.** On the aura of a link whose `tether` is `"hidden"`, the look's `accent` is the side's colour, at the same `links.side_edge`: one soft ring just outside the ring of blood at the waist. No line returns.
- **A bond is never invisible.** A unit shows only a few auras (`auras_per_unit`). What controls it still comes first; a link's look now comes next, before every ordinary aura. Where such a look still has no place on either end that bears it, the plain line is drawn between the two until it has.
