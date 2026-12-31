# ADR 0227: Each plate turns about its own place, and a split coat hangs in chains

Date: 2026-12-31. **Status: accepted (2026-12-31).** The user approved the finished outfit on her and on him. The user picked the design (Tidewarden, picture 4 of the Tidesinger's set) and, shown the rough set, named two things: "it's got a problem with the front of the shoulders clipping. yes remove the hanging belt thing". Both are done here. Builds on [ADR 0208](0208-shoulder-guards-follow-the-arm.md) and [ADR 0218](0218-mail-a-brow-band-and-the-hammer.md).

## Context

The Tidesinger's guards are the largest so far: a dome with a seashell and two plates below it, reaching from the neck's side to the middle of the upper arm. Turned about the arm's own joint, as in the other sets, the dome's front edge went up to 5 cm into the breast whenever the arm rose. The coat under the mail ends above the knee and is split in four, so its panels have to go with the legs.

## Decision

- **A plate turns about a place of its own**, nearer the neck and higher than the arm's joint. `pivot` in a set's `follow.json` could always say that; now `fit_guards.py` looks for the place together with the shares. The dome lifts off the breast instead of digging in.
- **A plate's covered edge goes with the plate above it**, its free edge with its own joint. So its top can neither come up through what covers it nor slide out from under it.
- **The cloth under a guard is drawn in** (17 mm under the plates, 11 mm before the arm's joint), and the arm's strap goes with the plate it holds, round the outside of the arm.
- **The staff keeps its place; the guards give way.** The dome ends about 4 cm earlier behind than before, and its rear is drawn in by 19 mm. Swinging it less instead was tried: the breast came through its front again by 37 mm.
- **How far the plates may open** was then settled between two ends. Held closely together they left the arm by up to 22 mm when both arms rise; as first fitted one saw between them into the hollow in a strike. The set uses the middle.
- **`chained` in `follow.json`:** a rear panel takes the thigh's turn first and the shin's on top of it, instead of the larger of the two. Off unless a set asks for it; the other sets are unchanged.
- **Only what surely stays covered is left out:** the coat more than 30 mm inside the mail's edges. The measured rule of the other sets (`nightblade/cover.py`) also took the sleeve's top, which stands out beside a guard when the arm is raised, and left black holes.
- **The man's set is carried over** from hers (`tidesinger/carry_over.py`), his circlet made on his own head. His gloves are not carried by the nearest skin, which mixed neighboring fingers and cut two of them short: both bodies' hands are one mesh, so each point keeps its place on the same triangle of skin, as with the Necromancer's.
- **Nothing hangs from the belt.** The strap's end lies flat under one loop.

## What was measured

- **Gate** (`scripts/gear/gate.py`, 6 moments a second; blends between moves on the woman): passes for both bodies. 36 places on her and 28 on him are deeper than 6 mm. The worst moments were looked at in pictures; each place is listed with its reason in `tidesinger/reviewed.json`. Nearly all are a plate over a plate, a guard over a sleeve, or a belt over the coat.
- **The breast over the dome's front edge**: 1.3 mm in the mean of 310 arm poses, 10 mm at worst (left strafe). Turned about the arm's joint it had been up to 5 cm.
- **The staff on the back against the guards**: no crossing in eight moves on her (nearest 2.4 mm, in the run and strafes) and nine on him (nearest 9 mm).
- **Size**: 44,351 triangles seen of 46,452, nine meshes a fighter. The files are 1.8 MB a body and 18 MB of textures shared by both (Gladiator 12 MB, Sunwarden 18 MB), the coat's at 2688 pixels so that it stays sharp on the larger man.
- **Browser**, four fighters in view, 1920x1080, no frame cap, median frame while running: WebGPU 4.8 and 4.7 ms against 4.6 and 4.6 in the Gladiator's set and 4.7 without armor. WebGL2 4.2 and 4.4 ms against 4.3, and 4.9 without. Two pages of the same set differ by about as much. The first WebGL2 page was still compiling and is left out. No errors in either.

## Known faults and open points

- **The hair at the circlet** keeps its shape and falls over the band; only hair too thin to cover the band is laid under it (the user's choice of 2026-12-31, made for all sets at once; `scripts/gear/retell.py tidesinger circlet`). Under the shaggy cut's fringe most of the seashell is hidden, and its tip shows between the strands.
- **The raised guard stands near the cheek** in a strike and a cast. Lowered, it goes into the breast again, by 27 mm.
- **In the landing's deepest moment** the trousers come through the coat behind the thigh for a few frames, and in the strafes for one or two at the thigh.
- **Her fingertips** go through the raised rear panel for a moment in the right strafe.
- **Seen from behind with both arms raised** one looks into the hollow of the guards, as one would with real ones.
- Her index fingertips are grown into the middle fingers: the bare body's own mesh.
- Not looked at: the other faces with the circlet (it is measured to lie over the brows of every one), and running ahead and to a side at once.
