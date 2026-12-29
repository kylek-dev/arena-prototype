# ADR 0221: Effects stand in the world, not before the eye

Status: accepted (2026-12-29; proposed 2026-12-28). The user said of the joined build on the local site: "everything else is good", "merge it all".

## Problem

The user, on the Gladiator's and the Sunwarden's new effects: "i also don't like any of the new effects that turn with the camera, like we fixed on the infusions". A wound, the flash of an edge, a star where steel lands and a large puff of dust were each one flat picture turned to the camera. Go round a fighter and the wound goes round with you.

## Decision

In the looks of these four classes, the Gladiator, the Sunwarden and (2026-12-29) the Riftcaller and the Nightblade, nothing may be seen to turn with the camera. These ways take the place of the turned picture:

| What it is | How it is drawn |
| --- | --- |
| A wound or a burn on a body | `pattern = "wound"`, a skin ([ADR 0171](0171-skins-drawn-on-the-body.md)): cut into the body's own surface on the side the blow came from. For one blow it is the impact's `mark`; for as long as an aura lasts it is the look's `skin`. It turns and bends with the body, and its far side hides it. It lies on armor too (`regions` with `armor`). |
| A burn with heat in it | `pattern = "burn"`, placed by the same `wound` table and laid flat on the side the blow came from. `stamp` is its shape: `face` (a hammer's), `sun`, `melt` (sags in `runs`), `spatter` (all round the limb) or `sink` (a band of light down the whole body). It starts white and cools through red to a black scar over `spread_ms`; `keeps = 1` holds its heat for as long as an aura lasts, and it flares at each pulse of that aura. |
| The flash of an edge, a cut in the air | `mesh = "cut"`: three sheets crossed along one line, with `pin = true`. It is laid across the blow's own line as the blow lands and stays there. It is a line from every side. |
| A knock | a burst of small, short sparks thrown out from the point, with or without a light |
| Dust, smoke, steam | many small clouds let go into the world, each under 0.7 m |
| A rip in the air | `mesh = "rift"`: two upright sheets crossed, the wide one across the way the caster or the blow faces, so it reads from behind the caster and is never seen edge on |
| The air bent, a black hole, a glow, a body of fire or thick smoke | a ball: `mesh = "shell"` with `round = true`. Its picture is laid on it as a ball is seen, so its outline is the same from every side; the noise that bends and tears it stays on the ball. Particles may be balls too: Sundering Lance's fire is 22 of them flying. A flying ball is written each frame, so it has a coarser grid than the `shell` (12 by 6) and only its half toward the eye |
| What stands round a body | meshes with `copies` round it and `far = true`: only the side beyond the body shows |
| A wide streak along a line | a ribbon with `planes = 2`: crossed sheets |
| Broken glass | particles with `mesh = "sliver"` that tumble and come to rest on the floor |
| A thing: a blade, a stake, a slab, stones, a black moon | a solid mesh with its own place and direction, which may fly, fall and lean (`speed`, `gravity`, `drag`, `spin`) |
| Ink or fire that stands up | fire: many torn strokes with `align = "velocity"` that rise, their length their way up in the world. Ink: small soft billows, and wide tongues that stand in the world (`licks`, `surge`, with `sheer`), never thin strokes |
| A furrow in the floor | particles with `align = "along"`: flat on the floor, the picture's length the way they move |

Small particles still face the camera. A test (`spell_vfx/tests/facing.rs`) refuses, in these classes, a single sprite turned to the camera, a mesh with `orient = "camera"`, a flat mesh along a line, a wide ribbon without `planes`, a facing particle over 0.7 m, and so few facing particles that each is seen as a picture. Each class's list `TURNING` names the layers still to be redone; the test fails when a name on it is no longer needed. The Gladiator's is empty and gone since its looks were redone.

`arena-proclab --vfx-lab LOOK --camera orbit` (or `orbit-caster`) goes once round the struck unit (or the caster) in two seconds, to see it.

## Limits

- A wound is only as large as the body. From the game's camera it is smaller than the picture it replaces; the blood that leaves it carries the size.
- A body without a character kit (a summon) shows no wound.
- The side a blow came from is kept in sixteenths of a turn. When the player is not shown who struck, the wound is on the front.
- Armor is one region, so a burn on the chest ends, with a torn edge and soot, where the sleeves begin (about 0.25 m to the side). A bare arm has none of it either.
- What is worn on the head is a region of its own, `helmet`: only a burn that goes over the whole body (`sink`) names it, and `hair` with it. A burn on the chest leaves the face and the helmet free.
- The picture on a ball (`round`) is laid by the eye. Only pictures that are alike all round (a glow, a dark disc, the bend of a glass ball) are used so.
- A crossed rip seen half way between its sheets shows both, a little apart at its ends.
- At most two marks lie on one body at once, beside its two aura skins. Each is one more draw for each mesh it lies on.
- An emitter starts at most 48 particles in one frame, whatever its `burst` says. A thicker cloud is a burst of 48 and a short stream after it (`rate`, `emit_ms`).

## Cost

Measured 2026-12-29 on an RTX 3070 Ti at 1920x1080 in the native renderer (WSL), all six fighters bearing the effect, the Gladiator's looks before and after. The card's time for effects: Serrated Draw 0.59 ms and 0.66 ms, Heel Cutter 0.59 ms and 0.67 ms, Roar of the Stands 0.71 ms both times with 693 and 1,267 particles at most. The CPU's time did not change beyond the noise. Browsers were not measured.
