# ADR 0169: The hub's fountain and planting stand as high as they look

Date: 2026-12-21. **Status: requested by the user** ("theres a bug that annoys me with the fountain in the hub, it glitches the camera, can't be jumped on, and is weird. also the flower pot object can't be jumped on (its taller than it looks? same with the bush)"); implemented, the user's look pending. Rules 69. Amends [ADR 0141](0141-standing-on-low-obstacles.md).

## What was wrong

- **The fountain and the four planters** were arena pillars: solid to any height, so no jump cleared them. The fountain's was 4 m in radius round a rim of 3.2 m, so a body stopped up to 0.8 m short of the stone.
- **Flower boxes, hedges, hay and topiaries** have no collision plan, and the town plan gave a model without one its whole footprint at an endless height, as it should a building.
- **The camera** treated the fountain as a solid drum of its whole size (7.5 m across, 5.5 m high), mostly air over the basin. Anything within 2 m of the player pulls the boom in, so beside the fountain the view collapsed onto the player. Flower boxes and hedges were camera walls, which always pull it in.

## Decision

- **Round stone** (`map::Round`): a disc or a ring with a top. It stops, carries and lets bodies over as a block does (ADR 0141), and they slide along its curve. Like blocks it does not block sight.
- **The fountain**, measured from its model (`tests/unit/test_hub_fountain.py` compares them): a rim to stand on at 1.16 m (radius 2.65 to 3.2 m), a pedestal at 1.3 m on each side with its scroll foot in front, and water at 0.46 m to stand in. A jump rises 1.32 m, so all of it is in reach. Only the column and its bowl (radius 1.25 m) are solid to any height and block sight.
- **The planters:** the kerb and soil at 0.55 m. Only the trunk (0.5 m) is solid to any height and blocks sight.
- **Planting and hay** (street models without a plan) are measured from their models as furniture is. Parts within 0.2 m of each other stand as one surface, so nobody trips on a petal: a flower box is 0.5 m, a hedge 0.95 m, a hay bale 0.7 m, stacked bales 0.7 and 1.3 m. A topiary (1.9 m) is above a jump and stays a wall of its own height.
- **The camera** meets only the fountain's column, and moves round it instead of through it. The column never pulls the boom in for standing near the player. Planting and hay are no camera obstacles, as other furniture is none.
- **Stepping away from an edge:** a body that dropped just past an edge overlaps the obstacle by up to 0.225 m. A step shorter than that (slowed, or steered in the air) could not leave it, and held the body there. Now any step that leads out is taken.

## Not covered

- The bowl and tree canopies are no ceilings: a jump in the water can pass through the bowl's edge, as jumps pass through roofs (ADR 0141).
- Water has no splash, sound or slowing.

## Checked by

Rules tests (hopping onto the rim, into the water and out again; onto a planter, a flower box and a hedge; round the column; leaving an edge slowly), a camera test that orbits all the way round from beside, on and in the fountain, and the measurements above. No browser was run.
