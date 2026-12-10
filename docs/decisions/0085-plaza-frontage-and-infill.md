# ADR 0085: Plaza frontage, infill and the forge on Smithy Lane

Date: 2026-12-10. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Revises [ADR 0081](0081-hub-town-master-plan.md) (the hub town) and [ADR 0084](0084-open-town-and-back-wards.md) (the open town).

## Context

The user asked for a review of the town's layout. The review measured:

- **Sparse ground.** Buildings covered 22% of the ground inside the wall. Since ADR 0084 the whole town is walkable, so streets and squares were paving of another texture, not spaces enclosed by buildings.
- **An empty middle.** The plaza, an 80 m square, had only a fountain and four trees. With the paving round it, that was the town's largest empty patch: about 4,000 m², 15 m or more from any building.
- **A west avenue that led nowhere.** Smithy Lane ended at the back of a row house; the forge stood off to the north-west, out of the line of sight.
- **Bare stretches** behind the districts, where the town wall showed between buildings.

The review proposed six changes. The user chose three: fill in with terraces of existing houses, frame and dress the plaza, and give the west avenue an end. Shrinking the town is deferred: where it goes depends on what players do in the hub (queueing, vendors, quests, customisation, training), still to be designed.

## Decision

A layout pass with existing models only. It is placement data (`assets/hub/buildings.json`, two lanes in `assets/hub/town.json`) and the regenerated rules plan:

- **House fronts round the plaza.** Sixteen row houses face the plaza from just outside its edge (±40 m), with the Black Stone Hall and the fieldstone cottage on the north side. The avenues' mouths stay open, and two gaps on the south side lead into alleys. The row house beside the cottage on Guild Road made way for one facing the plaza.
- **Two alleys south of the plaza**, either side of Arrival Road:
  - **Coopers' Alley:** houses on both sides.
  - **Tanners' Alley:** houses on its east side, with yards (logs, timber, a cart) to the west.
- **The north wall's gaps** between the wards and the guild court each get a house.
- **The forge ends Smithy Lane.** The Emberfall Forge moves to the west side of the craft yard, on the avenue's line and facing up it. Two row houses on that side made way; two others take the forge's old lot.
- **The plaza is dressed:**
  - lamps at each avenue's mouth;
  - market stalls on both sides of the arrivals, where vendors can stand later;
  - benches by the fountain;
  - banners at the north, east and west mouths (the south had them already).
  The training yard, the arrival rows and the tree planters stay clear (the layout script checks it).

## Results

| | Before | After |
|---|---|---|
| Placements | 300 | 353 |
| Placed triangles | about 2.10M | about 2.56M |
| Ground covered by buildings | 22% | 26% |
| Ground 15 m or more from a building | 10% | 8% |
| Largest empty patch | about 4,000 m² | about 2,600 m², the plaza's open middle |

## Consequences

- **The rules plan changes.** The new houses' walls are blocks. Two lanes join the walkable areas. The plaza's floor and the arrival and training spots are unchanged.
- **Coverage is still well short of a real town's.** The plaza and eight squares are a large share of the ground, and they are meant to stay open. The review's figure of 40–50% would mean filling them in. Closing gaps between frontages matters more than the percentage.
- **More triangles.** About 22% more placed triangles. The draw distances (ADR 0084) keep ordinary houses beyond 160 m from being drawn, so a frame from the plaza draws about as much as before. The frame rate needs checking in the browser.
- **Shrinking the town remains open**, to be settled with the hub's gameplay: what players do between matches decides where things stand.
