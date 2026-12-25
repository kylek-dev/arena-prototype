# ADR 0112: Stealth

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-stealth`, slice 1.11 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0104](0104-immunity-break-free-and-parry.md) (untargetable units, facing arcs and `area::behind`), [ADR 0108](0108-resource-systems.md) (gain rules, out of combat), [ADR 0109](0109-owner-only-kit-state.md) (per-viewer snapshots, the shared hash) and [ADR 0110](0110-summons-and-pet-ai.md) (pet AI). Mechanics M47 and M48 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md), and "behind" of M04 and M22; the Nightblade's Draw the Veil, Shroud the Eyes, Shadeslip, Moonrun, Dusk Verdict and From the Dark are the users.

## Context

The Nightblade's Veil makes it unseen: enemies beyond 2.5 m cannot see or target it, within 2.5 m they see a shimmer. It breaks on damage dealt, a hostile ability or damage taken after 1 s, is slower and shorter in combat, and some abilities keep it. The first ability from it is an ambush (more damage and Dread), and blows from behind earn Dread and Dusk Verdict's bonus. Being unseen must hold against a modified client: a hidden unit's position may not reach the enemies it hides from.

## Decision

### Stealth is an aura

`{ type = "Stealth", duration_ms, combat_duration_ms, detection_mm, grace_ms, speed_percent }` on a `Self` ability puts a buff aura on the caster (`AuraEffect::Stealth`). Every number is data; the fixture's are the kit's (2.5 m, 1 s, 6 s in combat, 15% slower).

- **Hidden from whom.** A stealthed unit is *hidden from* an enemy farther than `detection_mm`, centre to centre on the ground (the edge sees; `stealth::hidden_from`). Teammates always see it.
- **What hidden means.** The enemy's casts at it are refused `Untargetable` and a timed cast at it fails as it would complete (ADR 0104's recheck: `target_context`); its weapon passes it by and drops an engagement with it; its summons never pick it (`summons::steer`); a charge does not home on it; server-side bots ignore it (`policy::decide`). **Areas still reach it** (the kit names none that spare it): an area hit after the grace breaks it.
- **Entering** (the aura lands, new or refreshed) drops every enemy's aim at the bearer, near or far, as the kit says ("drops every enemy's target on the Nightblade and makes casts aimed at it fail"): every enemy's engagement with it, its enemies' summons' focus on it and their `Attack`/`Hold` orders on it (a mirror keeps its target), and every enemy cast at it then under way, which fails `Untargetable` as it would complete however near its caster stands (`stealth::veiled_since`: the aura's age against the cast's elapsed time, so no new state). A cast begun after the veil landed, by an enemy within the radius, goes through. Clients drop an enemy's selection of the bearer on its stealth `AuraApplied` (`Shown::Veiled`), near or far; beyond the radius the unit is hidden anyway.
- **Duration.** The aura's `amount` holds the duration it was put on with (its age is `amount - remaining_ticks`). Out of combat it lasts `duration_ms`, or until broken (the longest round) when absent; in combat `combat_duration_ms`.
- **In combat.** A player's fighter is in combat for `resources.out_of_combat_ms` (6 s) after dealing damage to an enemy or taking damage from one, and (a proposed default) after putting crowd control on an enemy or having an enemy's put on it (`ControlApplied` between enemies), so a Nightblade locked by crowd control cannot redraw the Veil for free; resource decay's `OutOfCombat` (ADR 0108) still reads damage only; `Tempo.combat` counts it down, is hashed and is on the wire (summons and the fallen are never in combat). An ability's `combat_cooldown_ms` replaces its `cooldown_ms` when cast in combat (Draw the Veil: none out, 120 s in).
- **Breaking** (`AuraRemoved`, `Broken`; every stealth aura of the bearer goes): a hostile ability (at an enemy, or an area reaching enemies) as it is used, a timed one as it starts, unless the ability `keeps_stealth`; damage the bearer deals to an enemy (a `Hit` or `Absorbed`), unless it is a damage-over-time pulse (Hollow Rend works while the Nightblade resets) or from a `keeps_stealth` ability; and damage the bearer takes from an enemy (a blow that struck, a shield taking it or not) once `grace_ms` has passed since it landed; its own damage (Brimming's pulse) or a friend's never breaks it. A stealthed weapon does not swing.
- `instant_in_stealth` makes a timed ability instant while its caster is stealthed (Shroud the Eyes). `speed_percent` slows like a `MovementSpeed` aura. `CasterStealthed` is a condition and a cast gate (an ability usable only from stealth is refused `ConditionNotMet`, `InvalidTarget` on the wire).

### Ambush and behind

- The **ambush** is the instant hostile ability whose use breaks stealth. It deals the class's `AmbushDamage` passive percent more and fires `OnAmbush` gain rules. The percent is **additive** with the blow's other damage-done modifiers (auras and passives, like a passive's bonus) and the sum is clamped to `modifier_limits` (ADR 0098, ADR 0103), not a separate multiplier: the kit's "50% more" is exact only with no other modifier, and a cap already reached leaves the ambush nothing. A timed cast breaks stealth at its start and is no ambush; a `keeps_stealth` ability never is, so Shroud the Eyes from the Veil leaves the ambush to the next ability.
- **Behind**: `area::behind` (the target's rear 180°, the side line in front) between the caster's and the target's places and the target's facing as the tick began. `CasterBehind` is a condition, not a cast gate (positions change between the cast's start and end); Dusk Verdict is `Any[CasterBehind, CasterStealthed]` in a `Conditional`. `OnSpellFromBehind` fires for a spell used at an enemy target from behind: an instant as it is used, a timed cast as it completes. Gains land after spends, so a finisher's refund works as the kit asks.

### Per-viewer hiding

The server sends each seat its own view ([ADR 0109](0109-owner-only-kit-state.md)). A player is now sent every stealthed enemy beyond its detection radius from where the player stands **in hidden form** (`arena_protocol::hide`, `FighterState.hidden = true`): class, health, resources, diminishing returns, tempo, summon state, its own areas and `connected` kept; position, height, velocity, momentum, facing, timers, cooldowns, casts, auras, swing, engagement and timed move zeroed. Its bit is cleared from every area's holders and entrants in that view: those bits say which units a zone holds and which have entered it, so they would place the unit inside that zone's bounds (and the shared hash takes every stealthed unit so, below). For the same reason the events that tell where it is or what it does are dropped for that seat (`WireEvent::reveals`): its `Jumped`, `CastStarted`, `CastCompleted`, `CastInterrupted`, any `Displaced` of it, and anything an area or ground zone did to it (`Hit`, `Healed`, `Absorbed`, `Immune`, `Parried` with an area spell's source, direct or periodic; `AuraApplied`, `AuraRefreshed`, `AuraRemoved`, `ControlApplied`, `ControlBroken`, `ControlResisted`, `Dispelled`, `DisplacementResisted` of an area spell). The area still acts on it server-side. Outcomes of its own blows and of single-target effects on it still reach everyone, as its health does (arena frames show health; the combat log stays whole).

- **Teammates and spectators see every unit** in full (concealed as before), stealth aura included, so they draw it veiled. A spectator's view is sent behind the session's spectator delay, which is what keeps spectating from being a ghosting channel; a ghosting spectator in a private lobby is accepted.
- **Where it is computed.** `Snapshot::view(viewer)` decides hiding from the snapshot itself (the viewer's position, each fighter's auras and position, teams by actor parity or a hub's slots), so the match session's every path (`EncodedSnapshotBody::encode_for_seat`, the per-seat `Snapshot` path, rejoin, attach) and the hub's `view_for` all hide alike. `EncodedSnapshotBody` keeps the whole snapshot only when some fighter is stealthed and encodes a seat that something is hidden from on its own; every other seat still gets the spliced shared bytes.
- **Deltas.** `MASK_HIDDEN_FLIP` (bit 23) flips the flag; the fields change as any field does, so entering and leaving detection round-trips losslessly. A rejoin's first snapshot is a view like any other.
- **The shared hash.** Each seat must check the same `hash` from what it was sent. The hash now takes every fighter concealed **and every stealthed fighter in hidden form, its bits cleared from every area**: a seat that sees a stealthed unit reduces it itself (it has the aura), a seat sent it hidden already has that form (`Snapshot::shared_hash` treats `hidden` as stealthed). So the hash covers what everyone is sent; the stealthed units' places, auras and casts are not covered by it while they are stealthed (the server stays authoritative; it is the client's desync check that is narrower).
- **Decoding** refuses a `hidden` fighter not exactly in hidden form.
- **Clients** never draw, plate, list as present, hover, click or Tab-pick a hidden fighter, drop a selection that slips into hiding, and draw a unit leaving hiding where it is (never gliding from the hidden form's origin). The bot client treats a hidden enemy as fallen.

### Presentation (placeholders, pending human review)

The stealthed player's screen takes a faint night vignette even on every edge (palette only, no one-edge stripe, under the HUD); a stealthed unit the viewer sees is drawn as a dark, see-through version of its own body (`shade.rs`, amended 2026-12-18 below; until then a pulsing translucent shell round it); the stealth aura shows as "Stealthed"; a hidden enemy's frame fades and reads "Unseen", and it has no plate.

## Consequences

- `RULES_VERSION` 27, `PROTOCOL_VERSION` 35; the state hash's golden value changes (the combat timer).
- Kit wording not taken literally: casts at a hidden unit fail `Untargetable` and at completion, not "as if line of sight were lost" at once (the brief keeps ADR 0104's path; a `LineOfSight` reason would be a one-line change in `target_context`); the tint is a placeholder.
- Hidden units keep health, resources and tempo on the wire, and their areas: a stealther's own ground zones (the Nightblade's Pall of Night) stay visible to enemies where they were placed and hint at where it is, and its blows' outcomes on an enemy are sent to that enemy's team. Accepted: the zone is a cast the enemy saw land, as in the kit.
- An enemy within the detection radius sees the stealthed unit and may share where it is with its team (a call, a marker, its own position); stealth hides from each enemy's screen, not from a team that talks. Accepted.
- A per-viewer frame for a hidden seat costs one extra encode per such seat per tick, only while someone is stealthed.

## Alternatives considered

- **Leaving stealth to the client** (send everything, hide in the renderer): a modified client sees everyone. Rejected.
- **A per-seat hash**: each seat checks a hash of its own view. Costs a hash per seat per tick and changes the hash's meaning on the wire; the shared hash with stealthed units reduced keeps one hash.
- **Areas skipping stealthed units**: the kit does not say so, and it would make stealth an area immunity.

## Amendment (2026-12-13, Phase 3a Nightblade)

The user's decision 1 for the Nightblade: every ability that breaks the Veil is an ambush and deals the bonus, so an ambush's damage over time holds each pulse raised by the class's `AmbushDamage` percent as it lands (Hollow Rend's wound; with a finisher's growth, after it). The aura carries that pulse as its amount, as a finisher's does (ADR 0108); a refresh by a later, plain cast takes the plain pulse. The 40 Dread of From the Dark's `OnAmbush` rule goes only to the abilities it names (builders and Dusk Verdict). `RULES_VERSION` 38.

## Amendment (2026-12-14, the user's second balance pass)

The user decided that the Nightblade's ambushes cannot be parried. A class passive `AmbushUnparried` (data, no value) makes an ambush's weapon blows pass a parry stance ([ADR 0104](0104-immunity-break-free-and-parry.md)); the same blow out of stealth is parried as before, and an immune target still takes nothing. From the Dark carries it. `RULES_VERSION` 40.

## Amendment (2026-12-18, a body drawn as a shadow)

The pale capsule round a stealthed unit is gone. The unit's own body, hair, gear and weapons are drawn dark and see-through, with a thin violet outline, smoke drifting through them and a slow pulse (`crates/arena-client/src/shade.rs`, `shade.wesl`). The same drawing shows Umbral Double's shade ([ADR 0111](0111-companion-relays-and-mirror.md), amended the same day). Presentation only, pending human review.

- **The body is never touched.** Each of its meshes gets a twin, a child drawing the same mesh on the same bones in a shadow material made from the mesh's own (shared by bodies alike), and goes to no render layer while the twin stands in. So a model that loads late, a changed look or a drawn weapon is covered in the frame it appears, and leaving stealth shows the body exactly as it then is. The procedural placeholder body is covered the same way.
- **See-through by leaving samples out** (alpha to coverage; whole pixels without MSAA), not by blending: the body still writes depth, so its arm never shows through its chest and nothing is sorted. By design this is the same on WebGPU and WebGL2; neither has been looked at in a browser yet. The grain this leaves is wanted: it is smoke, not glass. The shadow casts no shadow.
- **A hidden enemy has no twins** and is not drawn, as before.
- **Its own small shader, not the PBR one**, so its pipelines are cheap; behind the loading screens each kind of mesh is drawn once as a quite clear shadow, through the same pacing as every other pipeline (`pipeline_pacing.rs`), so the first Veil of a fight compiles nothing.
- The look's numbers are in `Look::style` (`shade.rs`), colours from the palette.
- Not chosen: swapping the materials in place (every system that sets a body's look would have to know of it, and late parts would show plain), and blending (an unsorted skinned body shows its far side).

## Amendment 2026-12-20: the shadows blended, and the Veil's pace predicted

- **The shadows are blended, not grained.** The user: the Veil and Umbral Double's shade looked "distorted, grainy/dotted"; "I am fine with transparent/blurry". Leaving samples out is replaced by blending (`AlphaMode::Blend`). So that a body still never shows its own far side, each part is drawn twice among the see-through things: first its depth alone (a copy that writes depth and no colour, sorted a metre farther), then its colour only where it is nearest. Something see-through less than a metre behind a shadow can be hidden by it; that was so before too.
- **The Veil's slower walk is predicted.** A player's own movement replay kept only crowd control and movement-speed auras, so it dropped stealth and walked at full pace while the server walked at 85%: every snapshot pulled it back (the user: "desync, rubberbanding slightly"). The replay now keeps stealth too; it only counts down there, since weapons do not swing and casts do not complete in it.


## Amendment 2026-12-21: leaving the Veil

[ADR 0146](0146-cancel-buffs-interact-and-the-veil-toggle.md), the user's request: a stealth is a buff its bearer may cancel (right-click it in "Your buffs"), which leaves stealth with `AuraRemoved` `Cancelled`. And Draw the Veil is a toggle (`toggle = { after_ms = 1_000, cooldown_ms = 2_000 }`): pressed again once the Veil has lasted 1 s it leaves the Veil the same way and waits 2 s instead of its cooldown or combat cooldown; sooner it is refused `Cooldown`. Stealth broken any other way keeps the rules above.

## Amendment 2026-12-24: who is in combat

[ADR 0191](0191-regeneration-in-and-out-of-combat.md): a summon's blows, given or taken, hold its owner in combat (Umbral Double's shade only repeats its Nightblade's own blows, so the Veil's rules are unchanged), and helping a friend in combat holds the helper there as long as the friend.
