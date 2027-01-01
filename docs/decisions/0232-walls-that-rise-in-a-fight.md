# ADR 0232: Walls that rise in a fight

Status: proposed. Built in the rules, the wire, the prediction and the bots for the class redesign ([ADR 0231](0231-nine-classes-nine-ways-to-fight.md)), on the test class only. The Necromancer's Ossuary and its real look come later. No person has seen it in a browser yet.

## The problem

A wall that stops walking changes where everyone may stand. Every client moves its own fighter ahead of the server, so a client that learns of the wall late walks through it, and is pulled back.

## Decision

**A wall is announced before it matters.** A cast that lands on tick `t` fixes two ticks at once: `solid_at = t + 1 + rise` and `ends_at = solid_at + duration`. Until `solid_at` it stops and hides nothing. Everyone is sent the wall with the first snapshot after the cast, so a client has the whole rise (0.5 s) to learn of it. Its replay then meets the wall on the same tick as the server. A wall broken early still stands `crumble_ms` (0.2 s) and then goes, for the same reason.

**Once solid, it is part of the map.** `Layout::risen` holds the walls standing on the coming tick, worked out from the fighters' state whenever the tick or the fighters change. Walking, charges, dashes, leaps, teleports, line of sight at the start and the end of a cast, heals, zones and spreading strains all ask the layout, so they treat a wall as they treat a pillar, for both teams. Nothing new had to be taught to them. What already landed or flies is judged as with pillars today.

**Two flags.** `blocks_walking` and `blocks_sight` are separate, so a hedge (sight only) is a data entry. It is not built.

**State.** `Combatant::wall` holds at most one per caster. It outlives a fallen caster and is never hidden by stealth, since it is in everyone's way. A second cast while one is there is refused, and the loader demands a cooldown longer than the wall's life.

### Where it rises

Across the line from the caster to the point. Each half is cut short where it meets a pillar, a block, another wall (a rising one too) or the floor's edge. It is refused, as an invalid point, when:

- less than `min_width_mm` is left;
- it would cut any part of the floor off from the rest. This is asked of the floor, not of the people on it, so nobody can be shut in by walking into a pocket while it rises. Doorways and the mouths of start rooms are refused by this rule;
- it would stand on a hub's practice post, or someone on its line would have no way out.

It is also refused before the gates open.

The reticle asks the same question, so it is ember where the cast would be refused.

### People on the line are moved out

Chosen over refusing the cast: with a refusal, an enemy could stop the wall by standing in the way, and the caster could not use it in a melee, where it is needed most.

From halfway through the rise, whoever stands on the line is moved a little each tick toward the nearest free spot, and is clear of it on the last tick before it is solid. The first half is left alone so that clients know of the wall before it moves anyone. It counts as no move of the unit's own: it interrupts no cast, and a root does not stop it. It reads only the walls, the map and that one unit, so a client works out the same for its own fighter.

### Breaking it

It has no target of its own: no nameplate, no tab target. Only the owner's enemies can hurt it, and only once it is solid.

- **A blow at an enemy behind it lands on it.** A single-target spell with direct damage, or a weapon swing, aimed at an enemy whom only an enemy wall hides, is accepted and strikes the wall. Nothing of it reaches the enemy. A timed cast begun in sight does the same when the wall rises before it ends.
- **Area damage that reaches it strikes it**: cones, lines, circles, delayed areas, channels and the damage of zones. A wall takes none of the area's places for units.
- Everything else (heals, crowd control, damage over time, charges) needs its target in sight.

The amount is the blow's own, with its dealer's bonuses. A wall is never struck critically.

## What it costs

- **A tick**: about 1 µs more with six walls than with none (6 to 8 µs for a 3v3 tick, release build).
- **A placing**: about 40 µs, 0.4 ms at worst over both arena maps (release build, a quiet machine). On the hub's crowded floor the worst place tried took 12 ms, one that would cut off a large part of it. It is only looked at when the spell is ready, so pressing it during its cooldown costs nothing; pressing it over and over at a refused place does cost that.
- **The wire**: about 20 bytes when it rises or is struck, nothing while it stands. The largest hub snapshot is now 32,036 of 32,768 bytes; the next field for every player needs that limit looked at.

## Limits

- **Beyond the notice, corrections come back.** Tests hold with the client 200 ms ahead of the server (round trip and buffer together). On a slower connection, someone on the line or walking at a wall that breaks early may be corrected once. Walking at a wall as it rises has the full 0.5 s.
- **Summons do not walk round it.** They go straight at their target and slide, as at a pillar's flat side, and may wait behind a wall until it goes.
- **The view of others runs a little late**, so a player can be stopped by a wall not yet drawn at its full height. The stand-in rises fast at first to cover this.
- Lag compensation judges where a target was against the walls that stand now.

## Alternatives

- **Solid at once.** Every client near it would be corrected by its full round trip. Refused.
- **A unit with health, like a summon.** It would bring targeting, nameplates, auras and crowd control that make no sense for a wall, and bodies are not obstacles in these rules.
- **The client is told "solid now" by an event.** The same lateness as solid at once.
