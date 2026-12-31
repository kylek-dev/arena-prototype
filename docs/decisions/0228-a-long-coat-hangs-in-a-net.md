# ADR 0228: A coat below the knee hangs in a small net of points

Date: 2026-12-30. **Status: proposed.** The user picked the design (Gravekeeper, picture 4 of the Necromancer's set) and accepted the shape on 2026-12-31. The finished set, and how the coat moves in the game, await the user. Builds on [ADR 0129](0129-gear-fits-every-body.md), [ADR 0208](0208-shoulder-guards-follow-the-arm.md) and [ADR 0218](0218-mail-a-brow-band-and-the-hammer.md).

## Context

The Gravekeeper's coat ends below the knee. Nothing worn so far does. The Gladiator's strips and the Sunwarden's mail skirt end at mid-thigh or above and turn about one axis with the thighs (`hang`, `follow`); they know nothing of knee, calf or foot, which a runner kicks up behind to the height of the hip.

Tried first, with no new code: the coat weighted to pelvis, thighs and calves. A leg cut through it in 28 of 29 moments of the run and in nearly all of both strafes, and it looked like wide trousers.

## Decision

- **The skirt has joints of its own, moved by a small net.** Two halves, split before and behind; each has seven columns of four joints. Every frame the net falls, trails behind her, keeps its lengths, and last of all each point is put outside the legs.
- **The legs are balls** as wide as her flesh at 19 places a leg, plus room for trousers and boots. A point always leaves a leg to its own column's outward side, so a fast leg cannot end up on the wrong side of the cloth.
- **A leg kicked up behind leaves through the back slit.** The more a calf lies level behind her, the more it sends the rear columns to their own half's side instead of out behind. Lifted over the foot, as at first, the hem's rear corner was flung out level at every stride. The slit is closed, but not sewn, up to under the belt; two limits hold the halves together there while no leg is between them.
- **A raised knee lifts only its own half's front.** The other half's leg sends the front columns to their own side; pushed square to that thigh, they rode up over the knee.
- **A squat is not a kick.** The rule for the back slit works only for a calf at least 6 cm behind the hips, and behind a thigh that points away the push is level, not upward. No point lies higher than the row it hangs from, nor lower than just under the ball of the lower foot.
- **Heavy cloth is lifted, not thrown**: a leg gives it at most 1 m/s of upward speed.
- **At rest it hangs as drawn.** No ball is wider than the coat's own cut leaves room for, so the hips stay as slim as the picture's.
- **The belt is one even strap.** It lies on her waist drawn in to a band of nearly one width (`waist` in base.py), and shirt, trousers and coat give way under it (`girded`).
- **It is told by the file.** The piece's root says `drape` (the points at rest, the balls and their bones), its joints say `sway` (column and row). Any other long garment can use it without new client code. Pieces that do not say so are untouched.
- **The same arithmetic twice**: `crates/arena-client/src/worn_gear/drape.rs` for the game, `scripts/gear/necromancer/drape.py` for pictures and checks. A change to one goes into the other.
- **Trousers under the coat's hips are not drawn** while the coat is worn; they come back when the chest slot is hidden.
- It is presentation only. The simulation and the server know nothing of it.

## What was measured

On the rough, unbaked set, human female.

- **Cuts**: worn trousers, boots and shin plates against the coat, 30 moments a second. None in standing, the long cast, left strafe, fall and the heavy attack's charge and release. A few edges in 4 of 28 moments of the run (front of the hip, under the cloth), 1 of 28 of backpedal and of right strafe, 1 of 26 of the attack. 2 of 40 in the crouch before a jump, 9 of 38 in the landing.
- **The hem**, share of moments in which any of its columns stands more than 60 degrees from hanging straight down, and the steepest: run 20 % and 77 degrees, backpedal 7 % and 65, left strafe 20 % and 84, right strafe 29 % and 76, attack 4 %, landing 13 % and 118. An earlier version of this record said 7 % and 75 degrees for the run. That was wrong: it was measured before the halves were held together behind, and the version it described stood at 36 % and 162 degrees.
- **Processor**: a step of the net costs 0.05 ms a fighter on the development computer (native, optimized), nothing for a coat not in view.
- **Browser**: four fighters in view, 1920x1080, no frame cap, the median frame against the same fighters in the Gladiator's set: WebGPU 3.8 against 3.5 ms, WebGL2 3.7 to 3.9 against 3.5 ms. Runs of the same page differ by about as much. The rough set has no baked textures yet.
- The coat is one skinned mesh of 13,900 triangles and 76 joints, within WebGL2's 256.

## Known faults

- In the deepest squat of a landing the coat touches the trousers at the groin.
- Not measured: the change from one clip to another, running diagonally, a full three against three.
