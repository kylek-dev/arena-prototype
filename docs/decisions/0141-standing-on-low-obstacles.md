# ADR 0141: Jumping onto low obstacles and standing on them

Date: 2026-12-19. **Status: accepted by the user as a request; implemented, human review in the game pending.** Rules 58.

## Context

The user asked that "character collision should allow you to jump over certain obstacles if the item is lower than the character after it reaches its jumping position", and, asked what should happen on coming down over one, chose to land and stand on top.

Until now every obstacle stopped a body at every height ([ADR 0013](0013-momentum-jumping.md): "Walls and pillars retain their full planar blocking footprint at every height"). Height was "above the floor", and on the ground meant `height == 0`. The hub town's blocks (counters, benches, crates, carts, braziers, wall pieces; [ADR 0081](0081-hub-town-master-plan.md)) had no heights at all: collision plans give them only as ground rectangles. A jump rises 1.32 m.

## Decision

- **A block has a top** (`map::Block { rect, top }`, millimetres above the floor). A body whose feet are below a block's top is stopped by it as before. One whose feet are at or above it passes over it.
- **The ground is the highest surface under the feet:** the floor (0), or the top of a block within `FOOTING` (half the body's 0.45 m radius) of the body's centre whose top is at or below its feet (`Layout::ground`). A body never hangs in the air beside what it stands on. Nearer than its radius, a block it is below still stops it. On the ground means at that height and not rising. Walking, jumping, carrying momentum, falling and landing all use it (`motion::Terrain`), so a body can:
  - land on a block it comes down onto;
  - stand on it and walk across it at that height;
  - jump from it (the same 1.32 m jump, from its top);
  - walk off its edge and fall, carried forward at the step it walked off with and unable to steer, as in any jump.
- **There is no stepping up.** A block even a few centimetres high must be jumped onto, as the user asked. Height stays absolute, so the network, prediction, the state hash and the client's drawing of a fighter at its height are unchanged.
- **A standing jump can be steered a little** (the user's request of 2026-12-19, after trying the first version). A body in the air with no momentum moves at half its walking pace (`AIR_NUDGE_PERCENT`) in any tick a direction is held, starting the tick after the jump, and drops straight down when it is let go. Such a body left the ground standing still, or was set down in the air. Its momentum stays none, so a running jump still cannot steer, as [ADR 0013](0013-momentum-jumping.md) says. This lets a player standing beside a bench hop onto its seat, which a running jump (about 5.5 m long) overshoots.
- **The hub town's tops come from its models.** `scripts/hub/build_town_plan.py` writes each block's top into `hub_plan.rs`:
  - a building's solid keeps its own recorded top;
  - a plan block (furniture) is measured from the committed model (`scripts/hub/block_heights.py`): the highest point of any triangle over the block's rectangle that reaches below head height (2.4 m, as for solids), rounded up. Ceilings, roofs and lintels above heads are not the obstacle.
  - a plan block below head height is cut into pieces of at most 0.2 m, each measured on its own and rounded up to 5 cm. Pieces over no geometry are dropped, and neighbours of one height merge back. So a bench is its seat (0.5 m) and its back (1.02 m), not one 1.02 m block: the first version stood the user on air above the seat. The town then has 1,683 blocks (was 487). Twenty players moving and jumping for 30 s of play took 137 ms of rules time in a release build, about 0.15 ms a tick.
  - a building without a plan (a whole footprint), and a town block without a `top`, are `TALL`: never stood on.

  The measurement agrees with recorded solid heights to within about 0.1 m, and it finds what the listed model sizes miss: the hand cart's stacked hay bales reach 1.99 m, not the 1.17 m listed. Measured whole, 49 of the town's 487 blocks were at or below 1.32 m, among them counters (0.97 m) and braziers (1.15 m). The tops enter the hub map's digest.
- **Walls and pillars are unchanged.** Arena pillars and walls, and every block above a jump's apex, still stop a body at every height, and jumping still does not bypass cover or line of sight. Blocks never blocked sight.
- **Moves made for a body keep to the floor.** Teleports, knockbacks, pulls, charges and leaps travel at floor level as before. A unit standing on a block that one of them moves is pushed off its edge and falls. A swap puts each unit on the highest surface at the other's place (`Layout::top_at`), so swapping with someone on a crate stands you on the crate.
- **The client** animates a fighter on a block as standing (idle and gaits, not flight), using `Arena::ground_under`. Landing on a block goes straight to the standing pose, without the crouched landing recovery kept for the floor (the user's request).
- **Online, the player's own body is animated as predicted** (the user's report of 2026-12-19: "still in the jumping animation and it's glitching when I place myself on the object"). The body is drawn where the client predicts it, but its animation read the snapshot, a round trip and the view's delay behind. Standing on the seat, the snapshot still had it in the air, so it held the jump pose, longer when the frame rate is low and the view delay grows. Its position, height and fall now come from the prediction, and its casts and weapon still come from the snapshot. Other fighters are drawn and animated from the same snapshot, so they already agree.
- **A standing body is drawn at its height exactly.** A prediction correction used to fade out over a few frames in all three directions, so a body on a seat bobbed above or below it and flickered the jump pose. While the prediction has the body standing (on the floor or a block), the vertical part of a correction is dropped at once and only the part along the ground fades. A body the server lands mid-jump is drawn standing at once, not floating down.
- `?debug=1`'s `arenaDebug.state.feet` reports the player's rule height, velocity, the surface under it (mm), its predicted height, its drawn height (m) and the clip playing, for checking this in the browser.

- **Amended by [ADR 0169](0169-hub-fountain-and-planting-as-they-look.md)** (2026-12-21): the hub's fountain and planters are low stone, no longer pillars, and planting and hay are measured too, no longer endlessly tall.

## Not covered

- No ceilings: a body jumping under a roof or beam still rises through it, as before.
- No slopes or stairs, and no stepping up onto small ledges.
- Bots and the headless runner do not seek or use block tops.
- Arena maps have no blocks; the map editor cannot make them.

## Checked by

- Rules tests (`arena_ledge_tests.rs`, `map.rs`, `hub.rs`) cover:
  - stopped on the floor;
  - a running jump landing on top and staying there;
  - walking and jumping on top;
  - walking off the edge, carried forward and without steering;
  - a block above the apex staying a wall, and one exactly at it being mountable;
  - swaps;
  - a standing jump moving only while a direction is held, and a running jump still unable to steer;
  - a hop from beside the town's real bench landing on its 0.5 m seat, below its back;
  - replaying to the same state hash;
  - the real town having at least 20 jumpable blocks, all with tops above 0.3 m.
- The client tests cover the idle pose on top, landing on it going straight to idle, an own body the prediction has landed standing while the snapshot still falls, and a standing body's vertical correction dropped at once.
- A probe of the online case (a server applying inputs 4 ticks late, the client predicting and reconciling every tick) landed the player on the bench seat at 500 mm with no corrections and kept it there; the rules and the prediction agree.
- No browser was run. A headless Chromium could not start in the development machine (a missing system library), and AGENTS.md leaves browser checks to the user.
- `./scripts/check.sh`, and the scenes the user names in the game, are recorded below as observed.
