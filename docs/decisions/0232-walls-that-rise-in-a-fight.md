# ADR 0232: Walls that rise in a fight

Status: proposed. Built in the rules, the wire, the prediction and the bots for the class redesign ([ADR 0231](0231-nine-classes-nine-ways-to-fight.md)), on the test class only. The Necromancer's Ossuary raises one since 2027-01-01, with a look of its own (`crates/arena-client/src/bone_wall.rs`); a wall without one is still drawn as a plain slab (`raised_walls.rs`). No person has seen it in a browser yet.

## The problem

A wall that stops walking changes where everyone may stand. Every client moves its own fighter ahead of the server, so a client that learns of the wall late walks through it, and is pulled back.

## Decision

**A wall is announced before it matters.** A cast that lands on tick `t` fixes two ticks at once: `solid_at = t + 1 + rise` and `ends_at = solid_at + duration`. Until `solid_at` it stops and hides nothing. Everyone is sent the wall with the first snapshot after the cast, so a client has the whole rise (0.5 s) to learn of it. Its replay then meets the wall on the same tick as the server. A wall broken early still stands `crumble_ms` (0.2 s) and then goes, for the same reason.

**Once solid, it is part of the map.** `Layout::risen` holds the walls standing on the coming tick, worked out from the fighters' state whenever the tick or the fighters change. Walking, charges, dashes, leaps, teleports, line of sight at the start and the end of a cast, heals, zones and spreading strains all ask the layout, so they treat a wall as they treat a pillar, for both teams. Nothing new had to be taught to them. What already landed or flies is judged as with pillars today.

**Two flags.** `blocks_walking` and `blocks_sight` are separate, so a hedge (sight only) is a data entry. It is not built.

**State.** `Combatant::wall` holds at most one per caster. It outlives a fallen caster and is never hidden by stealth, since it is in everyone's way. A second cast while one is there is refused, and the loader demands a cooldown longer than the wall's life.

### Where it rises

Across the line from the caster to the point, turned as the caster chose (next). Each half is cut short where it meets a pillar, a block, another wall (a rising one too) or the floor's edge. It is refused, as an invalid point, when:

- less than `min_width_mm` is left;
- it would cut any part of the floor off from the rest. This is asked of the floor, not of the people on it, so nobody can be shut in by walking into a pocket while it rises. Doorways and the mouths of start rooms are refused by this rule;
- it would stand on a hub's practice post, or someone on its line would have no way out;
- finding that out takes more looks at the floor than it may have (next).

It is also refused before the gates open.

The reticle asks the same question, with the same turn, so it is ember where the cast would be refused.

**The search is bounded by a count.** A refused cast costs its caster nothing, so a changed client can send one every tick, and many clients can at once. Each placing may take 8,000 looks at the floor (one look: can a body stand on this spot), and is refused when they run out. All placings of one tick share 16,000; once those are gone, each still has 1,000, so nobody's presses stop another's wall on ordinary ground. It is a count, never a time, so a replay refuses the same places. A client may accept a place the server refuses only when other casts of that tick used up the share: the cast is then refused, and nobody is moved. In the arena sweep no wall that rose needed more than 413 looks; over the hub the most was 6,873. A look reads only the part of the map near it, not the whole town.

### Turning it

Added 2027-01-01, at a player's question how to turn the wall. While a spell that raises a wall is aimed, each notch of the mouse wheel turns it 15 degrees, up one way and down the other. The outline turns at once, the camera does not zoom, and a binding on the wheel is not pressed. Each new aim starts across the line. Cast at the cursor without aiming, the wall always stands across.

The turn is an angle added to the line from the caster to the point, so the wall keeps its place to the caster as the cursor moves. It travels inside the action (`CastAt.turn`), so a cast held for the global cooldown keeps it. It is intent like the point: the server places the turned wall by the rules above. Any value is safe, since a turned wall is one that a caster standing elsewhere could have raised.

Other aimed spells leave the wheel alone. Only the page knows what the wheel is bound to, and it learns of an aim from the engine's next snapshot, so a turn in the first moment of an aim may still press a binding.

A mouse sends one event for each notch. A touchpad sends many small ones, and a run of those counts as a notch at most every 100 ms.

### People on the line are moved out

Chosen over refusing the cast: with a refusal, an enemy could stop the wall by standing in the way, and the caster could not use it in a melee, where it is needed most.

From halfway through the rise, whoever stands on the line is moved a little each tick toward the nearest free spot, and is clear of it on the last tick before it is solid. The first half is left alone so that clients know of the wall before it moves anyone. It counts as no move of the unit's own: it interrupts no cast, and a root does not stop it. It reads only the walls, the map and that one unit, so a client works out the same for its own fighter.

### Teleports and other moves

They meet a wall as they meet a pillar. A teleport to a point needs the point open and in sight. One forward, behind or beside a unit, or in front of the caster stops at the wall's face, on the side it came from. A swap needs its partner in sight. An anchor is reached wherever it lies, as behind a pillar.

A wall may rise over a place a pillar cannot: an anchor, or where someone is about to land. Whoever lands in it is moved out to open floor in the same tick if it stands. If it still rises, they are moved out before it stands. One move comes after that step: the teleport to a companion when an aura ends. If it lands on the line in the very last tick of the rise, it is put right on the next tick.

### Breaking it

It has no target of its own: no nameplate, no tab target. Only the owner's enemies can hurt it, and only once it is solid.

- **A blow at an enemy behind it lands on it.** A single-target spell with direct damage, or a weapon swing, aimed at an enemy whom only an enemy wall hides, is accepted and strikes the wall. Nothing of it reaches the enemy. A timed cast begun in sight does the same when the wall rises before it ends.
- **Area damage that reaches it strikes it**: cones, lines, circles, delayed areas, channels and the damage of zones. A wall takes none of the area's places for units.
- Everything else (heals, crowd control, damage over time, charges) needs its target in sight.

The amount is the blow's own, with its dealer's bonuses. A wall is never struck critically.

## What it costs

- **A tick**: about 1 µs more with six walls than with none (6 to 8 µs for a 3v3 tick, release build).
- **A placing**: about 40 µs, 0.31 ms at worst over both arena maps, and 0.34 ms at worst over the hub's floor, refused or not (release build). Twenty hub players all refused at its worst place on one tick take about 2 ms together. It is only looked at when the spell is ready.
- **The client**: while the spell is aimed, one look for the reticle each frame, and one for the outline each tick or move of the cursor.
- **The wire**: about 20 bytes when it rises or is struck, nothing while it stands. The largest hub snapshot is now 32,036 of 32,768 bytes; the next field for every player needs that limit looked at.

## Limits

- **Beyond the notice, corrections come back.** Tests hold with the client 200 ms ahead of the server (round trip and buffer together). On a slower connection, someone on the line or walking at a wall that breaks early may be corrected once. Walking at a wall as it rises has the full 0.5 s.
- **Summons do not walk round it.** They go straight at their target and slide, as at a pillar's flat side, and may wait behind a wall until it goes.
- **The view of others runs a little late**, so a player can be stopped by a wall not yet drawn at its full height. Both the plain slab and the wall of bone rise fast at first to cover this.
- Lag compensation judges where a target was against the walls that stand now.

## Alternatives

- **Solid at once.** Every client near it would be corrected by its full round trip. Refused.
- **A unit with health, like a summon.** It would bring targeting, nameplates, auras and crowd control that make no sense for a wall, and bodies are not obstacles in these rules.
- **The client is told "solid now" by an event.** The same lateness as solid at once.
