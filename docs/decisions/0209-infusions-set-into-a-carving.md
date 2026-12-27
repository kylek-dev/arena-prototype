# ADR 0209: Infusions set into a thick weapon's carving

Status: accepted (2026-12-27). The user saw the blade infusions on the Sunwarden's hammer and called them "TERRIBLE", said yes to a mockup of this way, then approved Ember Temper ("the hammer infusion looked good"), Hoarfrost Creep and Thunder Vein ("frost and thunder are right, do the other 14") and all 17 ("all hammer infusions looked good"), from pictures. Not yet judged in a match.

## Why

An infusion's coat ([ADR 0200](0200-each-infusion-its-own-shape.md)) is painted for a thin blade: a strip with two edges, laid over the whole `Glow` part. Wrapped round a hammer head it hides the model and has no edge to grow from.

## Decision

- **The steel stays steel.** On a weapon with `carved = true` in its `[weapons.<name>]` (`visuals.toml`), the infusion fills the carved emblem, runs from it through cracks to the rims, and changes the metal round them only as far as its matter would. Swords and daggers keep their coats unchanged.
- **One map per weapon**, `assets/textures/infusions/carved-<name>.png`, baked by `scripts/weapons/carve_map.py`: red how deep a place is carved, green its distance from the emblem (1 is 0.25 m), blue its distance from the nearest crack (1 is 12 mm). So a new weapon needs a map and no new shader.
- **One shader per infusion**, `weapon_glow/<id>/carved.wesl`, on the shared `carving.wesl`. Its numbers are the infusion's `carved = { light, edge, relief, depth, extra, air, shed }`, on one line, since the lab rereads one infusion's own section only.
- **What it sheds** (`shed`) fits a head: flames and light smoke rise from the top, fog and fumes fall from below. `air` is for the infusion's own small things with a fixed place: bolts, moons.
- **How a weapon lies on a back** may be its own too (`back`). The hammer hangs with its haft over the right shoulder (the user, 2026-12-27).

## Limits

- An infusion with no `carved` falls back to its coat on such a weapon.
- The two sheets of a map are read on every pixel of the head; the cost in a fight has not been measured.
- Crack lines are the same for every infusion on one weapon.
