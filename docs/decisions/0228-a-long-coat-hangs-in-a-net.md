# ADR 0228: A coat below the knee hangs in a small net of points

Date: 2026-12-30. **Status: accepted (2026-12-31).** The user picked the design (Gravekeeper, picture 4 of the Necromancer's set), and on 2026-12-31 accepted the outfit from pictures, on the woman and the man. Of the headband the user said: "I don't like how the helm band squishes the head/hair. same for sunwarden", and picked version A of two: the band goes under the hair. How the coat moves and how the band looks in the game, the user has not seen yet. Builds on [ADR 0129](0129-gear-fits-every-body.md), [ADR 0208](0208-shoulder-guards-follow-the-arm.md) and [ADR 0218](0218-mail-a-brow-band-and-the-hammer.md).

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
- **Trousers under the coat's hips are not drawn** in front and at the sides while the coat is worn; they come back when the chest slot is hidden. The seat is drawn: the back slit opens to right under the belt at a kick, and without it one saw through the body (found in a film of running ahead and to a side).
- **Long hair goes inside the collar** (`tuck`, the shag cut's tips), and **a weapon on the back stands off the coat** (`behind`: 26 mm on the woman, 31 mm on the man).
- **The man's is carried over** (`necromancer/carry_over.py`): what hangs is fitted height by height to how wide and deep he is, the net's points by the same map; plates and buckle keep their form. His shoulder plates lie 3 to 11 mm further off, for his arm is thicker raised than at rest. Net, rules and textures are the same. His gloves are not carried by the nearest skin, which mixes neighboring fingers and cut his short: both bodies' hands are one mesh, so each point keeps its place on the same triangle of skin and its height over it.
- **Hair falls over a brow band and keeps its shape.** This replaces the pressing of ADR 0218, for the Sunwarden too. The band lies on the forehead and runs under the hair at the sides and behind. Only where hair stands less than about 7 mm off the band, too thin to cover it, is it laid under it, and the short crop all round, since its tufts would come and go over the band. `thin` in `sunwarden/brow.py` measures that for each hairstyle on each body and the head piece's file tells it; the rule is `Bind` in `crates/arena-client/src/worn_gear.rs` and `bound` in `scripts/gear/kitpose.py`. After a new or changed hairstyle, `scripts/gear/retell.py SET MODULE` writes it anew. Refused: a band outside the hair, sized to each hairstyle (version B).
- It is presentation only. The simulation and the server know nothing of it.

## What was measured

On the human female; the rough, unbaked set where nothing else is said.

- **Cuts**: worn trousers, boots and shin plates against the coat, 30 moments a second. None in standing, the long cast, left strafe, fall and the heavy attack's charge and release. A few edges in 4 of 28 moments of the run (front of the hip, under the cloth), 1 of 28 of backpedal and of right strafe, 1 of 26 of the attack. 2 of 40 in the crouch before a jump, 9 of 38 in the landing.
- **The hem**, share of moments in which any of its columns stands more than 60 degrees from hanging straight down, and the steepest: run 20 % and 77 degrees, backpedal 7 % and 65, left strafe 20 % and 84, right strafe 29 % and 76, attack 4 %, landing 13 % and 118. An earlier version of this record said 7 % and 75 degrees for the run. That was wrong: it was measured before the halves were held together behind, and the version it described stood at 36 % and 162 degrees.
- **Processor**: a step of the net costs 0.05 ms a fighter on the development computer (native, optimized), nothing for a coat not in view.
- **Browser**, the finished set: four fighters in view, 1920x1080, no frame cap, the median frame while they run, against the same fighters in the Gladiator's set: WebGPU 4.6 and 4.3 ms against 4.5 and 4.0, WebGL2 4.6 against 4.2. Without armor 4.1 and 4.2 ms. Two pages each but for WebGL2, where the first page of each was still compiling and is left out.
- The coat is one skinned mesh of 13,900 triangles and 76 joints, within WebGL2's 256.

- **The man**, same measure of the hem: run 38 % and 140 degrees, backpedal 21 % and 82, left strafe 89 % and 79, right strafe 86 % and 82, landing 39 % and 136. His strafe is a wide side step: the coat lies over the spread legs. Looked at in stills and films, it reads as cloth. Trousers and boots cut it in 8 of 28 moments of run and left strafe, 11 of 28 of the right one, 26 of 38 of the landing, nearly all under the cloth at the hip.
- **Gate** (`scripts/gear/gate.py`, 6 moments a second, blends between moves on the woman): passes for both bodies. 32 places on her and 30 on him cut deeper than 6 mm; each was looked at and is listed with its reason in `necromancer/reviewed.json`. It now also asks of a closed glove that every finger lies on its own finger of the body, within 4.5 mm: his first gloves stood up to 33 mm off, and so did the Gladiator's on the man (30 mm), since carried over the same way (3 mm).
- **Films** of the native client: both bodies running, in a strafe, ahead and to a side, and jumping; the woman also backpedaling, back and to a side, and casting. Starting to run, landing and coming to rest show no jump of the cloth.
- **The band**, all ten hairstyles at rest: hair moves by 0 to 5.5 mm in nine of them, by up to 13.7 mm in the short crop. Before, thick hair was pressed in by 10 to 43 mm, the tied dreads by 84. `tests/unit/test_brow_band.py` holds this for every shipped band. Looked at in stills from the front, side and back on both sets; not in motion and not in the game.

## Known faults

- The shag cut's fringe covers most of the band at the forehead.
- **Her index fingertips** were grown into her middle fingers on both hands, in the bare body's own mesh and so in every closed glove. Mended 2026-12-31 in the kit (`finished_kit/fingers.py`), and the gloves of all five sets with it. What is left: her joints still lean the way the lump did, so in an empty fist the index finger stands about 20 degrees outward; round a weapon it does not show. Straight joints would need every clip's index finger keyed anew.
- **The scythe in the hand goes through the skirt** (it stays so, by the user's decision of 2026-12-31) at the right side, with the lower end of its shaft, standing and in most gaits. Fifteen other angles and a grip up to 35 cm lower do not keep it out, and cloth that gives way to the shaft made the hem swing wildly. Changing it means changing how the scythe is held. In the heavy attack the shaft also brushes the circlet, and in the right strafe her boot kicks the shaft on her back, as it does without armor.
- In the deepest squat of a landing the thigh cuts the coat at the hip, black in black; the coat spreads beside the raised knee and a hand goes through it, for about a third of a second.
- A kicked leg flings the rear corner of one half out level for a few frames a stride; seen from its edge it looks like a ribbon.
- Not measured: a full three against three, turning on the spot at the mouse's speed.
