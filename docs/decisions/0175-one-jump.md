# ADR 0175: A higher jump in one movement, and one way to stand unarmed

Date: 2026-12-22. Status: the height and the stance are the user's decisions; the animation accepted by the user in Blender, pending its look in the game. The animation is changed by [ADR 0177](0177-jumps-that-join-the-run.md).

## Context

The jump was three clips of a library: a takeoff, a loop and a landing in which her feet slid 30 cm and her hips sank 47 cm. The user asked for a slightly higher jump that lands where it began, arms that float up until she lands, the right knee curling, a short hard landing with the head jerking forward, and a barely visible push-off. They also wanted every class to stand unarmed as the Nightblade does.

## Decision

**The rule (rules 71), for every fighter:** `JUMP_SPEED` is 240 (was 220): 1.56 m high (was 1.32) and 25 ticks long (was 23). A running jump goes two ticks further. She still leaves the ground on the tick of the key.

**The animation, human female only** (`scripts/finished_kit/jump.py`):

- `Jump_Start` is the whole flight, `Jump_Land` a landing of half a second. A longer fall holds the last pose. The feet do not move on the ground.
- For her push-off the clip holds the body below the height of the rules and lets it catch up within 0.23 s. Only the drawing waits: height, reach and hits are those of the rules.
- Three versions, each from the stance it starts and ends in: a weapon in the hands (`Idle`, in the kit), daggers (`Dagger_Jump_*`) and empty hands (`Rest_Jump_*`), both in the library of the runs.

**Unarmed:** a human female of any class with her weapon on her back stands in `Dagger_Away` and jumps from it. With the weapon in hand each class stands as before.

## Consequences

- Only the player's own weapon can be on the back: others' sheathing is not sent, so they are drawn with it in hand.
- Everything between 1.32 and 1.56 m can now be jumped onto: hand carts, log piles, archery butts, goods piles, workbenches. By a reckoning of the hub's blocks, the forge's steps now lead to its roof (3.4 m), and from there to the row houses, the well and the obelisk. Nothing was closed off.
- The human male and the undead keep their clips, stretched over the longer flight.

## Checked by

- The shipped clips against the accepted poses: under 1 mm.
- Feet drift 0 cm. Daggers at least 2.5 cm clear of her legs, hands at least 3.3 cm clear of her body.
- Tests: height and length of the jump, ledges at the new height, one clip for the whole flight and half a second for the landing, the unarmed stance of another class, feet and stance at both ends of the clips.
- Not filmed.
