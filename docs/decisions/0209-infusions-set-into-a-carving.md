# ADR 0209: Infusions set into a thick weapon's carving

Status: accepted (2026-12-27). The user saw the blade infusions on the Sunwarden's hammer and called them "TERRIBLE", said yes to a mockup of this way, then approved Ember Temper ("the hammer infusion looked good"), Hoarfrost Creep and Thunder Vein ("frost and thunder are right, do the other 14") and all 17 ("all hammer infusions looked good"), from pictures. Not yet judged in a match.

## Why

An infusion's coat ([ADR 0200](0200-each-infusion-its-own-shape.md)) is painted for a thin blade: a strip with two edges, laid over the whole `Glow` part. Wrapped round a hammer head it hides the model and has no edge to grow from.

## Decision

- **The steel stays steel.** On a weapon with `carved = true` in its `[weapons.<name>]` (`assets/data/visuals/weapons.toml`), the infusion fills the carved emblem, runs from it through cracks to the rims, and changes the metal round them only as far as its matter would. Swords and daggers keep their coats unchanged.
- **One map per weapon**, `assets/textures/infusions/carved-<name>.png`, baked by `scripts/weapons/carve_map.py`: red how deep a place is carved, green its distance from the emblem (1 is 0.25 m), blue its distance from the nearest crack (1 is 12 mm). So a new weapon needs a map and no new shader.
- **One shader per infusion**, `weapon_glow/<id>/carved.wesl`, on the shared `carving.wesl`. Its numbers are the infusion's `carved = { light, edge, relief, depth, extra, air, shed }`, on one line, since the lab rereads one infusion's own section only.
- **What it sheds** (`shed`) fits a head: flames and light smoke rise from the top, fog and fumes fall from below. `air` is for the infusion's own small things with a fixed place: bolts, moons.
- **How a weapon lies on a back** may be its own too (`back`). The hammer hangs with its haft over the right shoulder (the user, 2026-12-27).

## Amendment (2026-12-27, proposed): the casters' six weapons

Bell staff, crook and vial cane are carved; scythe, needle and split staff are thin and keep the coats. What a part is that no sword's blade is, its weapon says once for all 17 infusions, in `[weapons.<name>] glow` (`GlowShape`):

- `low_edge`: the cutting edge is on the low side across the part. The scythe's flame and slime then take its inner edge, not its back.
- `prongs`: two blades side by side, each with edges of its own.
- `whole`: the infusion covers all of the weapon, from its head to its foot, instead of its `Glow` part (bell staff and crook). See below.
- `broad`: the carved place is a wide surface (a bell's mouth, a glass). Filled evenly it looked like a lamp or flat paint, so eight infusions put bright currents and dark depths in it (`currents` in `carving.wesl`). The hammer's emblem is drawn as before.
- `vent`: the line that fire and smoke are born on, for a head that is hollow or bent; it takes the place of a shed list's `at`.
- `clear`: how much farther fog is drawn before and behind a wide blade. A flat cloud otherwise cuts through the scythe in a hard line.

**Two staffs covered whole (2026-12-27).** The user saw the six in the game: "the infusions need fixing on the wildkeeper staff and tidesinger staff as they have a harsh cutoff on the staff which part is covered by the infusion - lets do the entire thing instead for these since they have no clear spot?" So these two have `whole = true`:

- The `Glow` part still says where the head is (smoke, light, moons and bolts start there), but the carved surface is drawn on every mesh of the staff.
- Their map covers all of it (`carve_map.py`, `whole=D`). Its green is no distance in metres but how thin the infusion has become: true close to the seat, 1 at the foot. So all 17 thin out over the staff's length with the numbers they had: cracks, frost and blood grow sparser. Cracks run along the shaft, as wood splits.
- What an infusion makes of the wood itself (`Place::hold` in `carving.wesl`) thins in torn patches and stays at two thirds at the foot. Where it went to nothing, bare wood began at a line again. Ember Temper and Starless Maw also darken pale wood toward the tone of the rope (`evened`): else the bell staff's rope ended them. Wandering Moons' band of light is torn and soft there, and Rime Whisper lays no snow on the foot, where it made a white ring.
- The filled place ends raggedly (`jag=`). Rope, leather and amber are covered like the wood, so no line runs along them.

The cane keeps its glass alone, and the hammer, cane and thin weapons are drawn as before: for them `hold` is 1 and their maps are untouched.

The user accepted this in the game on 2026-12-27, with the crook's smaller curl (39 cm wide). Not measured in a fight: they draw the whole staff twice, about 5,000 triangles more each.

## Limits

- An infusion with no `carved` falls back to its coat on such a weapon.
- The two sheets of a map are read on every pixel of the head; the cost in a fight has not been measured.
- Crack lines are the same for every infusion on one weapon.
