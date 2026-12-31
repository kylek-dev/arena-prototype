# ADR 0228: A coat below the knee hangs in a small net of points

Date: 2026-12-30. **Status: proposed.** The user picked the design (Gravekeeper, picture 4 of the Necromancer's set). How the coat moves, and the rough set, await the user. Builds on [ADR 0129](0129-gear-fits-every-body.md), [ADR 0208](0208-shoulder-guards-follow-the-arm.md) and [ADR 0218](0218-mail-a-brow-band-and-the-hammer.md).

## Context

The Gravekeeper's coat ends below the knee. Nothing worn so far does. The Gladiator's strips and the Sunwarden's mail skirt end at mid-thigh or above and turn about one axis with the thighs (`hang`, `follow`); they know nothing of knee, calf or foot, which a runner kicks up behind to the height of the hip.

Tried first, with no new code: the coat weighted to pelvis, thighs and calves. A leg cut through it in 28 of 29 moments of the run and in nearly all of both strafes, and it looked like wide trousers.

## Decision

- **The skirt has joints of its own, moved by a small net.** Two halves, split before and behind; each has seven columns of three joints. Every frame the net falls, trails behind her, keeps its lengths, and last of all each point is put outside the legs.
- **The legs are balls** as wide as her flesh at 19 places a leg, plus room for trousers and boots. A point always leaves a leg to its own column's outward side, so a fast leg cannot end up on the wrong side of the cloth.
- **It is told by the file.** The piece's root says `drape` (the points at rest, the balls and their bones), its joints say `sway` (column and row). Any other long garment can use it without new client code. Pieces that do not say so are untouched.
- **The same arithmetic twice**: `crates/arena-client/src/worn_gear/drape.rs` for the game, `scripts/gear/necromancer/drape.py` for pictures and checks. A change to one goes into the other.
- **Trousers under the coat's hips are not drawn** while the coat is worn; they come back when the chest slot is hidden.
- It is presentation only. The simulation and the server know nothing of it.

## What was measured

- Worn trousers, boots and shin plates against the coat, 30 moments a second: no cut in standing, backpedal, both strafes, jump and fall. A few edges, at the hip under the belt, touch in 1 of 28 moments of the run and 4 of 26 of the attack; the first moment of the short cast and 2 of 35 of the long cast's release touch at the hem.
- A step of the net costs 0.04 ms a fighter on the development computer (native, optimized), nothing for a coat not in view. It adds one skinned mesh of 13,500 triangles and 62 joints, within WebGL2's 256.

## Known faults

- In the deepest moment of a landing (about 0.3 s) the coat lies open over the knees and its upper edge folds into the thighs under the belt.
- When a foot kicks up behind, the hem's rear corner is flung out level for a moment.
- Her coat is about 3 cm wider than the picture's from hip to mid-thigh: it needs room for her legs.
- Not measured: a browser build (WebGPU or WebGL2), and the change from one clip to another.
