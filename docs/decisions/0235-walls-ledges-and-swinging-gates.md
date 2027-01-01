# ADR 0235: Long walls, low blocks and gates that swing in

- Status: Proposed. The map with its look waits for the user to play it.
- Date: 2027-01-01
- Builds on: [ADR 0119](0119-preparation-phase.md) (closed gates), [ADR 0141](0141-standing-on-low-obstacles.md) (standing on low blocks), [ADR 0201](0201-one-map-at-a-time.md) (grey layouts)

## Context

The user chose a crypt for the next map, the Candle Crypt: three lanes between two long walls, a round tomb in the middle, four low coffins to jump onto, and starting gates that swing open into the room, toward the players, as the match begins. Map files knew only hexagonal pillars, which make no long wall, and gates only sank into the floor.

## Decision

- **Blocks.** A map file may list `blocks`: rectangles with a height. From 4 m up a block is a wall, which stops bodies and sight at any height, as a pillar does. Up to 1.4 m it is the low block of ADR 0141: players jump onto it, and see and cast over it. Heights between the two are refused, since nobody could tell what they do. The rules already had such blocks for the hub; new is only `Block::hides`, which the hub's blocks do not have.
- **Round stones.** `rounds` lists low round stones, 0.3 to 1.4 m high, with a middle and a radius: the hub's round obstacles (ADR 0141), now open to map files. Like low blocks they stop feet, not sight.
- **Gates.** A room may say `"gate": "swinging"`: two leaves, hinged at the sides of the opening, that turn into the room in 0.9 s as the round begins. They are drawn from the round's clock, so whoever joins late sees them as they are. The leaves are only drawn and stop nobody.
- **Room to swing.** While such a gate is shut, the rules hold players half the opening's width back (`Room::held_back`), so a leaf never turns through somebody who waits. The way is free from the round's first tick, as on every map.
- **The map.** `assets/maps/candle-crypt.json`, 80 x 60 m, first played in plain grey. It is in no queue. The tomb in the middle was full cover in the first grey version. The user wanted to go over it, so it is now a round stone 1.35 m high: a player jumps onto it, crosses it, and sees and casts over it. Nothing hides the two gates from each other any more; only the long walls give cover.
- **First models.** The user also asked for openings with the dead in them in the long walls. After two looks they asked for ten openings on each side, filled at random (a skeleton, potions, or nothing) with no pose twice on one wall, and for the walls to end just above the second row: they are 4 m high now, the least that still hides (6 m before). The openings are looks only: bodies, sight and the camera meet the plain wall. The walls, coffins and tomb have models made by code (`scripts/arenas/crypt_cover.py`).
- **The hall.** The user then asked for the whole map, after the look they chose: stone floor with closed, glowing hatches, tall outer walls with fourteen arched gates chained shut, green light behind them, stone starting rooms, candles, and a few dead along the walls (`scripts/arenas/crypt_hall.py`). The two halves of the map are the same turned half round, so neither team sees more light or less. The light through the gates, with the bars' shadows, and the candles' light on the floor are painted into the floor's picture, as so many lights with shadows would be too dear in a browser; fourteen green lamps and two warm ones without shadows light the fighters near them. Nothing of it stops anybody.
- **Leaves as models.** A scene's model may have the role `leaf`. It stands at every swinging leaf's hinge, turns as the plain one did, and takes its place.

## Consequences

- Maps without blocks, round stones or swinging gates play and replay exactly as before.
- The map editor keeps and shows blocks and round stones but cannot edit them yet.
- A scene's models can take the blocks' place (`"replaces": ["blocks"]`).
