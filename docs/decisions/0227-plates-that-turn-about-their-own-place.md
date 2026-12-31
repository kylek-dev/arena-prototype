# ADR 0227: Each plate turns about its own place, and a split coat hangs in chains

Date: 2026-12-31. **Status: proposed.** The user picked the design (Tidewarden, picture 4 of the Tidesinger's set) and, shown the rough set, named two things: "it's got a problem with the front of the shoulders clipping. yes remove the hanging belt thing". Both are done here. The finished set awaits the user. Builds on [ADR 0208](0208-shoulder-guards-follow-the-arm.md) and [ADR 0218](0218-mail-a-brow-band-and-the-hammer.md).

## Context

The Tidesinger's guards are the largest so far: a dome with a seashell and two plates below it, reaching from the neck's side to the middle of the upper arm. Turned about the arm's own joint, as in the other sets, the dome's front edge went up to 5 cm into the breast whenever the arm rose. The coat under the mail ends above the knee and is split in four, so its panels have to go with the legs.

## Decision

- **A plate turns about a place of its own**, nearer the neck and higher than the arm's joint. `pivot` in a set's `follow.json` could always say that; now `fit_guards.py` looks for the place together with the shares. The dome lifts off the breast instead of digging in.
- **A plate's covered edge goes with the plate above it**, its free edge with its own joint. So its top can neither come up through what covers it nor slide out from under it.
- **The cloth under a guard is drawn in** (17 mm under the plates, 11 mm before the arm's joint), and the arm's strap goes with the plate it holds, round the outside of the arm.
- **The staff keeps its place; the guards give way.** The dome ends about 4 cm earlier behind than before, and its rear is drawn in by 19 mm. Swinging it less instead was tried: the breast came through its front again by 37 mm.
- **`chained` in `follow.json`:** a rear panel takes the thigh's turn first and the shin's on top of it, instead of the larger of the two. Off unless a set asks for it; the other sets are unchanged.
- **Only what surely stays covered is left out:** the coat more than 30 mm inside the mail's edges. The measured rule of the other sets (`nightblade/cover.py`) also took the sleeve's top, which stands out beside a guard when the arm is raised, and left black holes.
- **Nothing hangs from the belt.** The strap's end lies flat under one loop.

## What was measured

NUMBERS

## Known faults and open points

FAULTS
