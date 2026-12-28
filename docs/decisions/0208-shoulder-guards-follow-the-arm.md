# ADR 0208: Armor is built from a smith's kit, and worn as one file a slot

Date: 2026-12-27. **Status: accepted** for the design, the female and how the set looks in the game (the user, 2026-12-27: "gladiator and nightblade armor look correct"). The user chose the design (the Gladiator's starting set, with the large
"Pitwarden" shoulder guard), the female body first, hand-built parts over generated models, and approved how the finished
set looks on her. The screen that hides pieces is accepted too. The Nightblade's shoulders, mended for the shrug, were accepted in the game on 2026-12-28. The male version still awaits the user's look. Builds on
[ADR 0129](0129-gear-fits-every-body.md) and [ADR 0145](0145-both-hands-and-a-shoulder-that-holds.md).

## Context

This is the first armor made to a finished picture: helmet, shoulders, chest, shirt, bracers, gloves, belt, pants and
boots. The hard part is the large guard. It has a domed plate with a high neck ridge and three
plates below it over the upper arm. Nothing in the client drew worn armor before, and ADR 0129 has rigid shoulder pieces
ride one bone. Measured over every clip of the female kit (892 moments), that does not work here: the upper arm swings
up to 139 degrees and rolls up to 93 about its own length. A guard on the collarbone is pierced by the raised arm; one
on the upper arm drives its ridge into the neck and spins with every roll.

## Decision

- **A smith's kit, not single models.** `scripts/gear/smithkit.py` makes plates, bronze rims, domed rivets, stitched
  leather, straps, a buckle and staples, each as a game mesh and as a dense twin with the hammer marks in it.
  `bake.py` carries the dense one onto the game mesh and `paint.py` paints steel, bronze, leather, iron and thread in
  real space, so every piece of a set has the same marks at the same scale. A piece is one script of its own
  (`scripts/gear/gladiator`; the large guard's shape is in `scripts/gear/pitwarden`).
- **Plates ride followers.** A follower is a joint the piece brings. It hangs from the parent of the bone it follows
  (here the collarbone) at one pivot in the shoulder, and turns by that bone's *swing* from rest, its roll left out,
  times a share for each of the model's axes. The dome takes the least, so that its ridge stays off the neck; each
  plate below takes more; so they slide under one another as real ones do. Between 95 and 135 degrees of swing the
  three lower plates come to take all of it. The shares are fitted over every clip (`fit_follow.py`).
- **Leather bends, straps lie on the skin.** The backing is weighted between the plates' followers. The strap takes
  the weights of the skin under it; its ends, hidden under the dome, go with the dome.
- **Strips swing on joints of their own.** Each hanging strip of the belt has one joint under the pelvis. It turns as far
  as the thighs push it, and falls back like a pendulum. No kit or clip had anything that hangs, so this is new code in
  `worn_gear.rs`; it needs no physics.
- **One file a slot and body:** `assets/gear/<set>/<kit>/<slot>.glb`, written by `gladiator/ship.py`. All bodies share the
  textures in `assets/gear/<set>/textures`. The slots are head, shoulders, chest, shirt, wrists, hands, waist, legs, feet;
  both shoulder guards are one item.
- **A file says what it covers.** `hides` names the parts of the body that are wholly under the piece; they are not drawn
  while it is seen; `Body_Forearms with:shirt,hands` counts only beside those pieces. Meshes named `Gear unless:<slot>` and `Gear when:<slot>` are drawn only without, or only with,
  another slot: cloth that lies under a plate, and the guard's two straps, one for the bare shirt and one over a chest.
- **Every slot can be hidden**, for looks only; weapons cannot. A fighter's look carries `hidden_gear`, a list of slots.
  A hidden piece gives back all it covered, so no choice leaves a hole. The account and sending it to
  other players are not built.
- **The mirror hides them:** Appearance, tab Outfit (`ArmorSlots.tsx`). The user asked for it there on 2026-12-27, as
  something nicer than a list of checkboxes that can later change the piece in a slot. The nine slots are sockets down
  both sides of the chosen piece; an eye on the socket, or the button under the large picture, hides it. The choice is
  saved with the look on this device, as `hiddenArmor`. Status: accepted by the user in the game on
  2026-12-27. The names of the
  pieces are working names. Below is the place for a slot's list of pieces to change to.
- **Another body** gets the set from `gladiator/carry_over.py`. The bodies share their skin vertices one for one, so the
  skin near a point says how that point moves. A guard, a rivet and the helmet move as one and keep their form; cloth
  follows the skin. The breastplate is laid anew on the other trunk's own form (`breast`): broad and straight on the
  man, with the same parts, rims and textures. The man's pants are less loose, since his thighs fill them.
- **The gate knows sets** (`gate_worn.py`, `--slot set`): it reads the shipped files and moves body and pieces as the game
  does, over every clip library. What shows more than 6 mm through the layer over it fails, unless somebody has looked at
  that place: `scripts/gear/gladiator/reviewed.json` lists each one by layers, point, depth and reason, and a new place
  or a deeper one still fails.
- **The gate looks through solid plates** (since 2026-12-27). It first asked what lies over each point of cloth, met the
  plate's *inner* wall and took it for something the cloth lies against, so it never watched any cloth under a solid
  plate. The user then saw the Nightblade's sleeve come through her shoulder plates when she shrugs. Now it passes inner
  walls, watches the plates of one file against each other, and also takes moments halfway from a standing clip, at its
  highest and lowest shoulders, into every clip that can follow. A place counts when the two layers cut each other more
  than 10 mm inside the cover's edge, the cover still lies below the point, and a third of all sides can see the cut.
- **A second set, the Nightblade's Hushed Hide** (`scripts/gear/nightblade`, human female only so far): leather and cloth
  from the same kit, its mask leaves the hair free. `cover.py` finds which cloth another piece hides in every moment of
  every clip, so that it need not be drawn; `fit_follow.py` fits the plates' shares and the lower plates' pivot.
- **What lies under a leather plate goes with it.** Her plates first turned at the Gladiator's pivot, 75 mm inside the arm's
  joint. In a shrug the collarbone lifts the shoulder and the arm swings about 20 degrees against it, so the plate sank
  onto the shoulder while the cloth stayed. The lower plates now have a pivot of their own, and cloth under
  a plate is weighted to that plate's joint (`under` in `mantle.py`), as is the lower plate's own end under
  the upper one; the upper plate's end under the hood takes the hood's weights (`beneath_hood`). This holds for any motion, not only for the clips we have.
- **A lowered hood holds the hair, and weapons lie over it.** The user chose daggers on the back over a flatter hood. A
  file can carry `tuck`: hair behind the neck is pressed in to a line of heights and depths and ends below the rim. The
  client makes that copy of each hair mesh once and gives the whole hair back when the chest is hidden, so every
  hairstyle works. `behind` (38 mm here) is how much farther out weapons on the back stand while the piece is seen. It
  fades to nothing within 0.12 s of the moment a hand takes or lets go of a weapon, so the draw and stow clips are
  unchanged and the bare back keeps its pose.
- **In the game only behind a switch:** `?gear=gladiator` or `?gear=nightblade`, natively `ARENA_GEAR`. No class wears it by itself,
  and it is not in the inventory.

## Consequences

- No joint is added to the kits and no clip changes; a body without the piece pays nothing.
- A plate's or strip's motion is plain arithmetic, the same in the client, the gate and the picture tools. The formula is
  written twice (in `worn_gear.rs` and in `kitpose.py`) and must stay the same, as must that of `tuck`. The pendulum is in the client only.
- The full set draws 46,314 triangles and hides all of the body but 8,824: 55,138 in all, against 39,010 for the same
  woman without armor and with long hair. On an M3 Pro at 1080p six of them cost at most 0.33 ms more a frame. There is
  no lighter version for a distance; these numbers do not ask for one. No weaker computer was measured.
- The helmet hides every hairstyle. Long hair coming out below it would need hair made for that.
- As she lands and her head goes back, a few tips of long hair come over the hood for about a tenth of a second.
- There are no clips for a two-handed sword yet: the Gladiator wears the set in the clips it has.
- In the dagger draw and stow the forearm passes through the large guard. The clip would have to change, not the armor.
