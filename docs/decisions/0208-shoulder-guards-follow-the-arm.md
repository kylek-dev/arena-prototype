# ADR 0208: Shoulder guards follow the arm; armor is built from a smith's kit

Date: 2026-12-27. **Status: proposed.** The user chose the design ("Pitwarden", the Gladiator's large shoulder guard),
the female body first and Blender over a generated model for this trial; how it is built and worn is proposed here.
Builds on [ADR 0129](0129-gear-fits-every-body.md) and [ADR 0145](0145-both-hands-and-a-shoulder-that-holds.md).

## Context

The guard is the first piece of armor made to a finished picture. It has a domed plate with a high neck ridge and three
plates below it over the upper arm. Nothing in the client draws worn armor yet, and ADR 0129 has rigid shoulder pieces
ride one bone. Measured over every clip of the female kit (892 moments), that does not work here: the upper arm swings
up to 139 degrees and rolls up to 93 about its own length. A guard on the collarbone is pierced by the raised arm; one
on the upper arm drives its ridge into the neck and spins with every roll.

## Decision

- **A smith's kit, not single models.** `scripts/gear/smithkit.py` makes plates, bronze rims, domed rivets, stitched
  leather, straps, a buckle and staples, each as a game mesh and as a dense twin with the hammer marks in it.
  `bake.py` carries the dense one onto the game mesh and `paint.py` paints steel, bronze, leather, iron and thread in
  real space, so every piece of a set has the same marks at the same scale. A piece is one script of its own
  (`scripts/gear/pitwarden`), its shape fitted to the lines of its concept picture.
- **Plates ride followers.** A follower is a joint the piece brings. It hangs from the parent of the bone it follows
  (here the collarbone) at one pivot in the shoulder, and turns by that bone's *swing* from rest, its roll left out,
  times a share for each of the model's axes. The dome takes the least, so that its ridge stays off the neck; each
  plate below takes more; so they slide under one another as real ones do. Between 95 and 135 degrees of swing the
  three lower plates come to take all of it. The shares are fitted over every clip (`fit_follow.py`).
- **Leather bends, straps lie on the skin.** The backing is weighted between the plates' followers. The strap takes
  the weights of the skin under it; its ends, hidden under the dome, go with the dome.
- **One file a body.** `carry.py` gives the other body the same piece, larger or smaller as a whole, never stretched,
  and lays the strap anew. `export.py` writes `assets/gear/<piece>/<kit>.glb`, whose followers are described in the
  file itself.
- **The gate knows worn pieces** (`gate_worn.py`): it reads the shipped files and moves body and piece as the game
  does, over every clip library and not only the kit's own clips.
- **In the game only behind a switch:** `?gear=pitwarden`, natively `ARENA_GEAR=pitwarden` (`worn_gear.rs`). Slots,
  inventory and hiding a slot (ADR 0207, on the branch docs/armor-types) are not part of this.

## Consequences

- No joint is added to the kits and no clip changes; a body without the piece pays nothing.
- A plate's motion is plain arithmetic from one bone, the same in the client, the gate and the picture tools. The
  formula is written twice (`Follow` in Rust, `shared` and `swing` in `kitpose.py`) and must stay the same.
- Coats, trousers, gloves and boots need more: weights carried from the body, body parts hidden under them, and an
  order of layers. The kit and the painting serve them; the followers do not.
