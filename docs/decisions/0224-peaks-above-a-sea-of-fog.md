# ADR 0224: Peaks above a sea of fog

Status: proposed. The user approved the picture this is built from ("yes, build it", 2026-12-29), not yet the game. Builds on [ADR 0195](0195-black-minster-hub.md), [ADR 0176](0176-compressed-textures.md) and [ADR 0223](0223-large-textures-in-two-parts.md).

## Context

Round the hub's court there was only a dusk sky. The user chose jagged snowy peaks above a sea of fog, from mockups rendered in Blender. The picture had to become part of the game without looking like wallpaper: a player walks 60 m about the court, and stands at its edge for minutes.

## Decision

**One painting is the source of everything.** `peaks-cube.jpg` is the approved scene, seen from the middle of the court, as six faces of 2048 texels. It is our own work from start to end: terrain grown and eroded by script, rendered in Blender (`scripts/hub/peaks/`).

- **The mountains and the sky** are that painting, as the skybox. They are kilometres away: nobody could see them shift.
- **The sea of fog is a plane 280 m under the court.** Its shader looks up the painting where the middle of the court would see that place, so it joins the mountains without an edge, and lies at its true depth from everywhere else. It drifts with the wind the hub's smoke has. Two stretches of the drift take turns, each beginning unseen from another offset. `free-data.png` says how freely the fog moves at each place: not at all at a mountain's foot.
- **Three spires of rock are one real mesh** (17,903 triangles) at 1.7 to 2.6 km, so they shift against the mountains as one walks. They carry their own picture, taken from the same view. Mist climbs their feet until there is only the painting's fog.
- Nothing faces the camera, nothing collides, nothing casts a shadow.

**The court's light does not change.** The dusk picture it was computed from (`sky-dusk.png`) is still loaded, but only read by the processor. If the painting fails to load, the dusk is shown as before.

**A picture named `-cube` becomes a compressed cube texture.** `gpu-textures` cuts it into six faces, each with its own smaller levels, and into two parts as in ADR 0223: the hub shows with faces of 1024 texels and sharpens them later.

**The hub's air above the court is thinner** (`haze.airAbove` 0.03 to 0.01). It is only drawn in WebGPU at High and Ultra. As it was, it veiled the mountains and turned the west brown. The mockups did not have it, so this is a change nobody has seen yet.

**The numbers** are in `assets/hub/look.json` under `peaks`, and can be changed live.

## Measured

RTX 3070 Ti, headless Chrome, 1920×1080, without a frame limit; four runs in WebGPU and three in WebGL2, in turns with `main`. The user's own browser was open, so runs vary by more than the difference. Median of the runs' mean frame times:

| | WebGPU before | WebGPU now | WebGL2 before | WebGL2 now |
| --- | --- | --- | --- | --- |
| Arrival | 3.40 ms | 3.72 ms | 2.10 ms | 1.95 ms |
| Looking west | 2.51 ms | 2.85 ms | 1.67 ms | 1.64 ms |
| Looking east | 2.66 ms | 2.80 ms | 1.73 ms | 1.71 ms |
| At the west edge | 1.87 ms | 2.01 ms | 1.53 ms | 1.56 ms |

About 0.1 to 0.3 ms a frame in WebGPU, and nothing that can be told from noise in WebGL2.

| | Added |
| --- | --- |
| Downloaded before the hub shows | 5.8 MB (about 86.5 to 92.3 MB) |
| Downloaded after it | 13.9 MB |
| Together | 19.7 MB |
| Textures on the card, WebGPU | 21 MB (848 to 869 MB, counted by the engine's own calls) |

Faces of 1536 texels would bring the download to about 11 MB, for softer mountains.

## Not measured

- **A card without block compression** takes the plain picture, which is about 100 MB on the card. Not tried.
- A view filled with fog on a weak card. The fog's shader is dearer than a skybox.
