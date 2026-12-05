# Hub art tooling

The dressed hub ([ADR 0063](../../docs/decisions/0063-dressed-hub-town-square.md)):
floor textures and finished models, built offline, and the layout that places
them, arranged by hand in Blender.

| Script | Runs in | Does |
| --- | --- | --- |
| `prepare_hub_tiles.py` | Python 3.12 with Pillow | `assets/hub/source/tiles/*.png` → `assets/hub/textures/*.jpg` |
| `build_hub_models.py` | Blender 5.3, headless | raw Meshy downloads (`assets/hub/source/meshy/`) → `assets/hub/models/*.glb` and `models.json`, with review renders in `assets/hub/source/qa/` |
| `hub_layout_blender.py` | Blender, interactive | the **Hub** tab: load, arrange, check and export `assets/hub/layout.json` |

The `assets/hub/source/` folder is gitignored: concepts, raw downloads and
review renders stay local. Provenance is in [assets/README.md](../../assets/README.md).

## Arranging the hub in Blender

1. Open Blender, then in the Text Editor open
   `\\wsl.localhost\Ubuntu-24.04\home\kskel\pitborn\scripts\hub\hub_layout_blender.py`
   (from WSL: `scripts/hub/hub_layout_blender.py`) and press **Run Script**.
2. In a 3D view press **N** and pick the **Hub** tab, then **Load layout**.
   It builds the "Hub Layout" scene from `assets/hub/layout.json`: the pieces
   in "Hub Pieces", and a locked reference in "Hub Reference" (the floor, the
   walkable edge as a red band, the fountain's column and the planters in
   yellow, the training posts and the blue arrival area).
3. Move (G), turn (R Z) and scale (S) pieces. Shift+D or Alt+D duplicates;
   a duplicate exports as another piece. **Add at cursor** places a model.
   Snapping to vertices (Shift+Tab, snap to Vertex) helps close gaps.
4. **Check** selects pieces whose base reaches the walkable square (inside
   the red band). Only the fountain stands inside, on its column at the
   origin, at its built size. It also selects pairs of pieces whose surfaces
   lie flush on each other (two copies overlapping in line, say), which
   would flicker in game: nudge one a few centimetres.
5. **Export layout** writes `assets/hub/layout.json`; it refuses while Check
   finds problems. Save the .blend anywhere you like (it is only a
   convenience; the JSON is what the game reads).
6. Rebuild and reload: `./scripts/build-web.sh`, then refresh the page.
   `cargo test -p arena-client hub` runs the same checks as **Check**.

Only placement lives in the file. The floor (avenues, kerbs, yard, mosaic,
grass, planters) and the camera's enclosing blocks are drawn by
`crates/arena-client/src/hub.rs`; the reference in Blender mirrors them.
Rotate pieces about the vertical only unless a slope is intended: the
footprint check reads each piece's base.

## Rebuilding a model

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_hub_models.py -- town-gate

Each model is scaled to metres, repaired where its recipe says, has flush
parts lifted apart (the build fails if a z-fighting pair is left), and is
exported with JPEG textures. Reload the layout in Blender afterwards.

## Procedural scenery

The hub's walls, corner towers and town gate are not models: the client
builds them from `assets/hub/scenery.json`
([ADR 0066](../../docs/decisions/0066-procedural-scenery.md)). Edit the file
and rebuild the client. Positions are `[x, z]` in metres on the ground (x
east, z south, the fountain at `[0, 0]`); the walkable square reaches 40 m
each way and nothing may stand inside it (a test checks every piece).

| Kind | Fields | Notes |
| --- | --- | --- |
| `wall` | `from`, `to`, `height` | The dressed face is on the right of the direction from `from` to `to`, so list walls clockwise to face them inward. Battlements add about 2.8 m to `height`. |
| `tower` | `at`, `radius`, `height`, `roof` | `height` is to the foot of the corbelled head. `roof` is `"tiles"` or `"slate"`. |
| `gate` | `at`, `facing`, `width`, `height`, `open` | `at` is the middle of the arched face at the ground. `open` leaves the arch clear; `false` hangs doors. |
| `house` | `at`, `facing`, `width`, `depth`, `roof` | `at` is the middle of the front wall. Timber-framed, two floors. |

`facing` is a compass bearing in degrees: 0 north, 90 east, 180 south, 270
west. `seed` changes how the stones fall. `replaces` lists model ids from
`layout.json` that the scenery stands in for; take an id out and the models
come back. The Blender layout tool does not show scenery yet.

To see a change without a browser, after `./scripts/build-web.sh`:

```sh
cargo run -p arena-proclab -- --client hub --eye -6,7,30,0,4,-20 --out hub.png
```
