# ADR 0073: The Crimson Dome Citadel, dressed from detail kits

Date: 2026-12-07. **Status: superseded by [ADR 0081](0081-hub-town-master-plan.md) (the user retired the citadel from the hub on 2026-12-08)**. Builds on [ADR 0071](0071-clear-the-hub-for-new-art.md) (the user makes the hub's art) and [ADR 0072](0072-black-stone-town-wall.md) (the town wall).

## Context

Meshy textures a model from a few whole-model views. On a 30 m building that smears small ornament: the user's skull-and-swords shields and gilded reliefs came out as mush. The user's fix was to make a bare building and generate each detail as its own model, about 1 m across, so each gets a sharp texture of its own. They asked Claude to combine them.

The user supplied:

- **The shell.** The Crimson Dome Citadel, 4.65M triangles, 30.8 × 18.3 × 16 m. It has a main hall with a three-arch arcade, a gabled clerestory, a small red dome, an east wing, and a domed round tower with porches to the front and east. Its doors are open arches, its gables are plain, and its pilasters carry blank shield outlines.
- **Nine detail sheets.** Two banners, sconces and lanterns, griffin spandrels, a griffin tympanum relief, a twisted gilded column, eight windows, a sheet of relics (gargoyle, finial, weathervane, braziers and others), and an ironbound door.

Sources and hashes are in the gitignored `assets/hub/source/concepts/PROVENANCE.md`.

## Decision

**Detail kits in the build script.** A building's recipe in `scripts/hub/build_hub_models.py` may carry a `kit`, a list of parts. Each part names:

- a piece from `PIECES` (a source sheet, and for a sheet that holds several models, the item by its centre);
- where its back meets the wall, at its foot, in the built model's metres;
- the size it is stretched to;
- a turn about the vertical.

The script then does the following:

- **Replaces what a part stands in for.** A part with `replace` cuts the shell at its foot and top within that radius of its axis, removes what lies between and closes the cuts with flat caps. A twisted shaft takes the place of a column's plain one this way, between the shell's own base and capital.
- **Cuts each item from its sheet.** It finds connected parts, joining vertices Meshy split at UV seams, and merges parts whose boxes touch. Two braziers that stand interlocked are told apart by an x range. A piece can keep only a band of its height (`clip`): the twisted shaft is the gilded pillar without its base and capital.
- **Reduces the item** to its triangle budget by edge collapse, which keeps its UVs.
- **Mounts a copy per part.**
- **Shades the shell with the pieces present.** The pieces stand by while the shell's ambient occlusion bakes, so they shade the shell, and then join the model.
- **Gives the pieces no occlusion map.** Each keeps its sheet's material, with the texture scaled to 2K for large or close pieces and 1K for the rest. Copies share the sheet's UVs, so the pieces cannot carry a baked occlusion map of their own.
- **Lifts flush faces.** Pieces seated flat on a wall lift off it like flush parts, so nothing flickers.

**The citadel (`crimson-citadel`).** The shell is reduced to 150k triangles, as the Griffin Hall was, and dressed with 48 parts measured on the reduced shell (depth maps and floor-plan sections):

| Where | Parts |
| --- | --- |
| Main arcade | Twisted gilded shafts in place of its four columns' plain ones. Griffin spandrels over its three arches. An ironbound door in the middle arch. Skull stained glass in the side bays. Cage braziers on the stair's cheeks. |
| Front pilasters | War banners over the blank shields, with torches below. |
| Back corner pilasters (sides) | Dreadfang banners. |
| Gables | Griffin reliefs in the hall's, the clerestory's and both tower porches' gables. |
| Tower porches | Doors and twisted shafts, with torches either side of the front door. |
| East wing | Twisted shafts, stained glass and a grille window. |
| West wing | A door between lantern sconces. Skull and grille windows on the hall's west wall. |
| Rooftops | Gargoyles on the tower balcony's corner posts, spires on both domes and a weathervane on the clerestory's gable. |

- **Unused pieces.** The ram head, dragon bracket, spike rail, hanging lantern, tall brazier and the plain and sword windows stay in `PIECES` for later.
- **Its front.** The recipe gives `front` as 7.9 m, the main hall's pilasters. The measured 80th-percentile front would have put the tower and the east wing's faces, which stand back, on the lot line and pushed the hall into the square.

**Its place.** The citadel stands on the east side, at the end of the east–west avenue, facing the fountain (`at` [41.5, 0], facing 270). Its main door is on the avenue's axis (`aside` 6.3 m), and the tower stands to the south, toward the arrival rows. Its steps stop 1 m short of the walkable square, and its back stands 0.6 m inside the town wall.

**Fitting pass (2026-12-07).** The user found the first build's pieces clipping and overlapping. The whole twisted pillars had been wrapped round the shell's own columns. The plain shafts showed between the spirals, and the pillars' bases and capitals sat inside the shell's at the wrong heights. Each column's centre, base top and capital underside were measured by ray casts (circle fits), and only the twisted shaft now stands between the shell's base and capital, with the plain shaft cut away. The main door was made thinner and set back so it no longer runs into the columns beside it. The tower's east door was narrowed to fit between its columns. A check now reports each part's overlaps with the shell and the other parts.

## Consequences


- **The process for the user.** Generate a bare building and its details separately, then hand them over together. Claude measures the spots on the reduced shell and adds the parts list. Pieces generated for one building can dress another.
- **Hand-placed positions.** The positions are measured by hand for one shell. If the user regenerates the citadel's shell, the parts must be measured again.
- **Cost.** The citadel is the hub's largest model, and the pieces add about 121k triangles and nine materials (one per sheet used) to the shell's 150k. The numbers are in `models.json` (`kit`). The occlusion map darkens only the shell.
- **Download.** The GLB is 22.4 MB: about 7 MB of textures and 15 MB of geometry. The pieces' triangle budgets are the first thing to cut if loading is slow, then the sheets' textures.
