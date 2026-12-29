# ADR 0221: Effects stand in the world, not before the eye

Status: proposed (2026-12-28).

## Problem

The user, on the Gladiator's and the Sunwarden's new effects: "i also don't like any of the new effects that turn with the camera, like we fixed on the infusions". A wound, the flash of an edge, a star where steel lands and a large puff of dust were each one flat picture turned to the camera. Go round a fighter and the wound goes round with you.

## Decision

In the looks of the Gladiator, the Sunwarden and (2026-12-29) the Riftcaller nothing may be seen to turn with the camera. These ways take the place of the turned picture:

| What it is | How it is drawn |
| --- | --- |
| A wound or a burn on a body | `pattern = "wound"`, a skin ([ADR 0171](0171-skins-drawn-on-the-body.md)): cut into the body's own surface on the side the blow came from. For one blow it is the impact's `mark`; for as long as an aura lasts it is the look's `skin`. It turns and bends with the body, and its far side hides it. It lies on armor too (`regions` with `armor`). |
| The flash of an edge, a cut in the air | `mesh = "cut"`: three sheets crossed along one line, with `pin = true`. It is laid across the blow's own line as the blow lands and stays there. It is a line from every side. |
| A knock | a burst of small, short sparks thrown out from the point, with or without a light |
| Dust, smoke, steam | many small clouds let go into the world, each under 0.7 m |
| A rip in the air | `mesh = "rift"`: two upright sheets crossed, the wide one across the way the caster or the blow faces, so it reads from behind the caster and is never seen edge on |
| The air bent, a black hole, a glow, a body of fire or thick smoke | a ball: `mesh = "shell"` with `round = true`. Its picture is laid on it as a ball is seen, so its outline is the same from every side; the noise that bends and tears it stays on the ball. Particles may be balls too: Sundering Lance's fire is 22 of them flying. A flying ball is written each frame, so it has a coarser grid than the `shell` (12 by 6) and only its half toward the eye |
| What stands round a body | meshes with `copies` round it and `far = true`: only the side beyond the body shows |
| A wide streak along a line | a ribbon with `planes = 2`: crossed sheets |
| Broken glass | particles with `mesh = "sliver"` that tumble and come to rest on the floor |
| A furrow in the floor | particles with `align = "along"`: flat on the floor, the picture's length the way they move |

Small particles still face the camera. A test (`spell_vfx/tests/facing.rs`) refuses, in these classes, a single sprite turned to the camera, a mesh with `orient = "camera"`, a flat mesh along a line, a wide ribbon without `planes`, a facing particle over 0.7 m, and so few facing particles that each is seen as a picture. Each class's list `TURNING` names the layers still to be redone; the test fails when a name on it is no longer needed.

`arena-proclab --vfx-lab LOOK --camera orbit` (or `orbit-caster`) goes once round the struck unit (or the caster) in two seconds, to see it.

## Limits

- A wound is only as large as the body. From the game's camera it is smaller than the picture it replaces; the blood that leaves it carries the size.
- A body without a character kit (a summon) shows no wound.
- The side a blow came from is kept in sixteenths of a turn. When the player is not shown who struck, the wound is on the front.
- The picture on a ball (`round`) is laid by the eye. Only pictures that are alike all round (a glow, a dark disc, the bend of a glass ball) are used so.
- A crossed rip seen half way between its sheets shows both, a little apart at its ends.
- At most two marks lie on one body at once, beside its two aura skins. Each is one more draw for each mesh it lies on.
