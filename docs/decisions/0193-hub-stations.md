# ADR 0193: Stations in the hub

Date: 2026-12-24. Status: **accepted in principle at the user's request 2026-12-24; result pending the user's review**.

## Context

The user asked for "an object you must interact with to get into the customization screen", unique and made for it, and for the forge to "move out of being in the UI but be also another object you must interact with to forge things like the infusions. once you forge it you can swap it any time in the infusion UI." Both were windows opened from anywhere.

## Decision

- **A station is an object of the hub that opens a window.** `assets/hub/stations.json` lists them: id, model, place, facing and reach. The town plan (collision), the camera, the highlight, the prompt, the cursor and the tests all read that file, so moving a station is a change of one line and a run of `scripts/hub/build_town_plan.py`.
- **Two stations.** `mirror` opens the character customizer, `forge` the Forge window. Every other way to them is gone: the launcher's **C**, `/customize`, and the Inventory's Forge tab. Infusions already owned are swapped in the Inventory anywhere.
- **Reach runs from the footprint's edge**, not its middle, so a large object needs no larger number. The nearest station in reach that the player faces (within 75° either side) or points at is the one the key uses.
- **Key and mouse.** *Interact* is a new action, bound and rebound like every other (two entries, clearing, conflicts, saved with the profile). It is on **E**, because F already sets the focus. The user also asked for the right mouse button: a right click on a station uses it, by the same rule as on a unit (released within 4 px of travel, so turning the camera never opens one). Too far, it says "Too far away" in the error line and the player does not walk there. A left click keeps its targeting role. A unit in front takes the click; the player's own body does not count, since it stands between the camera and what they walk up to.
- **It shows it can be used** (second pass, the user's request of 2026-12-25). A thin gold line with a soft glow runs round the station's silhouette: whole when it can be used, fainter when it is pointed at from out of reach, fading in 150 ms. `outline.rs` draws it for any placed model that has an `Outline`: the model a few times more, each a little wider on the screen, all at the depth of its middle, so each pixel is lit once and no inner edge shows. It needs no depth texture or stencil, so WebGPU and WebGL2 draw the same, and it is hidden while unlit. Things standing before the middle of the model cover it.
- **Stations exist only while the hub stands.** Click, hover, label, outline and key all ask one list, empty anywhere else; the Proving Ground (ADR 0194) is laid out like a hub world but has none.
- **The label is where the player looks.** Pointed at, the station's key (or a right mouse button when none is bound) and name stand beside the cursor and follow it, with "Too far away" out of reach. Otherwise, and while the camera turns, they stand beside the near station. There is never more than one label.
- **The cursor is always the game's own.** No part of the game page asks for a system cursor. Each state (use, out of reach, enemy, ally, grab, grabbing, move, resize, not allowed, text) is the same painted cursor with an edge of light or a small mark, on the same click point, made by `scripts/build_cursors.py`. `tests/unit/cursors.test.mjs` refuses a system cursor in `web/src`.
- **It closes by itself** when the player leaves its reach, falls, or enters a match; Escape closes it too, and the key closes the forge.
- **Nearness is a rule of the interface, not a security boundary.** `POST /api/forge` runs on the door, which knows no positions. A player who calls it by hand from elsewhere gains nothing: forging is cosmetic, and the server checks the account, the item and the Materials it costs.
- **The first character is made on the launcher page.** Until this device holds a saved look, the page offers **Create your character** beside **Enter the game**; finishing it enters the game. Until now nobody was led there: a new player started with the default look. That look can still be kept by entering at once.
- **At the mirror the player turns their back to it** while the customizer is open, so the close-up has room and the mirror behind it. Their heading comes back when it closes.
- **The look.** Two siblings in black gothic stone and tarnished gold: a pointed arch of obsidian glass under a gable with three spires, and a banded hearth under an arch from which a crucible hangs on chains, an anvil before it. They were generated with Meshy (`assets/README.md`: 78 credits, and 87 for a first pair with stone arms and hands that the user refused) and reduced by our own script. The glass and what is molten are separate materials (`station_glow.wesl`), moved from numbers alone, so WebGPU and WebGL2 draw the same. The mirror has one point light, the forge one at each of its two flames, none casting shadows.
- **Collision** measures each model in 20 cm pieces. The low steps can be jumped onto; anything above 0.7 m is too tall to stand on, so nobody stands in the coals.

## Consequences

- Without a hub (offline practice, or a server without one) a player who has a character cannot change it, nor forge.
- The page trusts the engine's word on which station is near; nothing is added to the wire protocol. The town's digest changes with the plan, so client and world server must be deployed together.
- A third station needs its id and label in `web/src/domain/stations.ts` and what it opens in `web/src/runtime/stations.ts`.

## Checked by

See scenario 135 in [BROWSER.md](../BROWSER.md) and the tests of `stations.rs` and `tests/ui/stations.test.tsx`.
