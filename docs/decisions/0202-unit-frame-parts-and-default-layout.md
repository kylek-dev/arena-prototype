# ADR 0202: Unit frame parts, the combat mark and a new default layout

Date: 2026-12-25. **Status: accepted in principle at the user's request 2026-12-25; result pending the user's review.** The default layout is a proposal.

## Context

The user asked: "add a combat indicator in the UI for each unit frame", "make the edit layout elements more configurable inside each unit frame. place drs, cast bars, buffs/debuffs etc. also gaps between arena frames", and "our default layout needs to be updated because of all the new features we added and ensure a usable default". The old default had the action bars, the player's debuffs, the focus frame and the unit tooltip on top of other things at common screen sizes.

## Decision

- **Combat mark.** Crossed swords in a small ring of dark stone (the user's picture, 2026-12-26; at first struck sparks on a lozenge) on the outside of the portrait's ring, at its lower corner toward the bars (moved there from the top at the user's request, 2026-12-26), on the player, target, focus, party and enemy frames, while the rules hold that unit in combat ([ADR 0112](0112-stealth.md), [ADR 0191](0191-regeneration-in-and-out-of-combat.md)). None on the dead, the disconnected or summons.
- **No protocol or rules version.** Each fighter's combat timer is already in the match snapshot; the engine now tells the page `inCombat` per unit. For an enemy hidden from the player it says `null`, and the page drops the value for a hidden unit whatever it is sent. The timer itself stays in a hidden fighter's snapshot, as ADR 0112 decided for prediction; a changed client could read it there, as before.
- **Parts.** A selected unit frame's cast bar, buffs, debuffs, diminishing returns, combat mark and summons can each be dragged, moved with the arrow keys, sized, hidden and reset; rows of icons can grow to either side. The player's cast bar is a part while it is attached. Diminishing returns are new on the target and focus frames, and off there until asked for. In a list, one setting holds for every frame.
- **Saved as offsets** in px from the built-in place, before the frame's scale, so parts follow their frame. Only changed parts are saved. Buffs normally follow the debuffs; once either has a place of its own, both do.
- **Gap** between enemy frames and between party frames, 0 to 160 px (41, as it was).
- **Snapping** for parts: the built-in place, the frame's edges and middle, else a quarter of the grid step.
- **Default places take px too** (`Layout.px`, times the interface scale) beside their share of the screen, so frames that meet keep a fixed distance on every screen. Moving a frame turns its place into a plain share again.
- **New default:** action bars at 85% in rows from the bottom, the cast bar above the third row for every class, the player's side on the left, the enemies' on the right, buffs over debuffs in the top right, tooltip and launcher in the bottom right. Lists at 90%, launcher at 75%, the player's auras at 80%. Until the player sizes it, the chat box narrows to the room beside the bars. Nameplates stack instead of overlapping.
- **Existing profiles keep what they have,** untouched old defaults too: places, bars, nameplates, and the places a class switch gives. The new default comes with a new profile or **Reset all positions**, which now also puts each bar on its own row (it put them all on one spot).

## Consequences

- `tests/domain/default-layout.test.ts` holds the default free of overlaps from 1280×720 to 2560×1440 at 100% interface scale. A larger scale on a small screen can still make frames meet, and a fourth action bar has no free place below 900 px of height.
- A new frame needs a default place there, and an earlier one in `earlierFrames` for older profiles.
- `web/dev/hud.html` shows the whole interface over a made-up 3v3 without the engine (`npm run dev`).

## Rejected

- Moving untouched old defaults to the new layout: a profile cannot tell "never touched" from "liked as it was".
- A second editor for parts: the present one has the selection, the grid and the window.
