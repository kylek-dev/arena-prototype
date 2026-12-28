# Browser: Admin panel, Proving Ground and map editor

## Admin panel and the Proving Ground

**Escape → Admin panel**, or its key (`\` unless rebound), for admins and anyone on `npm run dev` or `npm run serve` ([ADR 0194](../decisions/0194-a-proving-ground-in-the-browser.md)). **Enter the Proving Ground** opens a testing zone that runs in this browser alone: a floor drawn as a plan, with a ring and a dummy at every range the classes' abilities have, their circles, cones and lanes to scale, a cluster, a file, a wounded dummy, an ally to heal, units that attack, cast and strafe, a pillar, a wall and a ledge. The floor carries a 5 m grid with coordinates (x east, z south, in metres); its 1 m lines show round the player, and each station's measures, rule and ability names as you come near. A unit is measured at its middle.

- **Zone:** reset or leave; go to a spot or to a click; pause, step one tick, slow time; map editor; diagnostics.
- **Player:** position with copy, class, no damage, unlimited resources, no cooldowns, speed, combat, health, resources, any class's auras.
- **Units:** place, freeze, remove; what one does, which way it looks, its health, combat and auras. Health and resources take an exact value (`12000`) or a share (`40%`).
- **Overlays:** in the zone, practice and the hub, never in a live match: spell range and shape, facing and melee reach, hit bodies, line of sight and distance, movement, collision. In the zone also each unit's front and back, and how much the floor shows: Off, Basic (the default) or Full, every mark at once with a protractor and the coordinates of each crossing.
- **Combat:** the selected unit's live state, a damage and healing meter, and the events with their ticks, to copy.

The floor plan is `assets/data/proving.toml`. Ranges and shapes come from the class files.

## Map editor

The map editor is for admins only: **Escape → Admin panel → Map editor** and
`/mapeditor` appear only for an account in `ARENA_ADMIN_ACCOUNTS` (docs/DEPLOYMENT.md).
For local authoring, the menu's **Admin panel** also appears for anyone on
`npm run dev` or `npm run serve`, which answer `__map-editor/status` (a
deployed host, where Caddy serves `dist/`, never does); `/mapeditor` stays
admin-only everywhere.

Open **Escape → Admin panel → Map editor**. The movable window shows the arena from above
(north up), with the stands and building around the floor. Its parts:

- **Files:** **Open map** switches between the maps in `assets/maps`;
  **New map…** starts a blank arena (name, file id, ground). The map opened
  or saved last is the one the arena starts with on this device.
- **Plan:** drag pillars, rooms, spawns and props. Selected pillars get a corner size
  handle and selected rooms a back-wall depth handle. Moves snap to 0.5 m,
  or 0.1 m while holding Alt.
- **Inspector:** typed values for the selection. With nothing selected it
  shows the map name, ground (stone, sand, snow or grass), floor size and venue settings (pit wall, tiers,
  concourse, outer wall, pillar height). Values apply on Enter or when the
  field loses focus; Escape reverts a field.
- **Props:** pick a model and **Add prop**, then drag it; the inspector sets
  model, position, height, turn and scale. Props are decoration only:
  fighters, spells and the camera pass through them.
- **Keys:** arrows nudge 0.5 m (Shift: 2 m); Delete removes; Ctrl+D duplicates
  a pillar or prop; R / Shift+R turns a prop 15°; Ctrl+Z and Ctrl+Shift+Z (or Ctrl+Y) undo and redo; Escape clears
  the selection, then closes.

A map file may also have `walls` (the height of each side, in place of the
Colosseum's stands), `water` (flat rectangles) and a `height` on a pillar. The
editor keeps them as they are; they are changed in the file.

Each committed edit goes live in the arena. The round continues unless a unit
would end up inside a wall, in which case it restarts at the new spawns. The
game validates every edit and lists the problems (room ceilings, hiding
corners, blocked openings, unreachable spawns and so on). An invalid map is
never applied; the last valid one stays in play.

**Save as <id>.json** appears under `npm run dev` and `npm run serve`. It
writes `assets/maps/<id>.json` in the repository and only accepts
requests from the local machine, and only after the game has accepted the
map. Reload the page to start from the saved file; rebuild to embed it in the
WASM. Static hosting has no save endpoint, so use **Download** and **Import…**
there. Closing the window keeps your edits for the session, and the browser
warns before leaving with unsaved changes. See
[ADR 0037](../decisions/0037-map-files-and-browser-map-editor.md) and
[ADR 0041](../decisions/0041-map-props-grounds-and-new-maps.md). Human browser
review is pending.
