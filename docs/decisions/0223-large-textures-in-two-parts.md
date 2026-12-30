# ADR 0223: Large textures come in two parts

Status: accepted by the user (2026-12-29: "merge the hub download, build step 3"); after trying it in the hub on the local site: "nothing wrong go ahead". Builds on [ADR 0176](0176-compressed-textures.md) and [ADR 0222](0222-a-smaller-first-download.md).

## Context

After ADR 0222 a first visit still downloaded 185 MB before the hub showed, most of it textures. The largest level of a texture is three quarters of its bytes, and is only drawn from up close.

## Decision

**The build cuts every large texture in two.** `gpu-textures` writes `a.jpg.ktx2`, the texture at half its size and a whole KTX2 file of its own, and `a.jpg.ktx2.top`, the one level it lacks. Together they are the file there was, so nothing is sent twice.

- It applies to textures of 1024 texels and more in `characters/`, `gear/`, `hub/` and `textures/infusions/`. An arena map loads whole behind its own loading screen, so its textures stay in one file.
- Both parts are packed and kept in the cache by content, as before. Compressed textures already in the cache are cut, not made again.
- Each part carries the same number, made from the image's content. The client compares them, so a page that is open while a new build goes up never joins two different textures.
- `pack-build.mjs --check` compares each texture with its packed copy and each first part with its second; `check-static-assets.py` refuses a build that lacks one.

**The client makes the texture at its full size at once** (`sharpen.rs`), with the largest level empty and a view that leaves it out. The second part is later written into that same texture, and the view then takes it in.

- **Nothing is replaced, so nothing old has to be freed.** In the trial a second texture took the place of the first; the forge's glow still held the old one when it was destroyed, and WebGPU stopped the game. Here a user that was forgotten draws the half for longer, and that is all. The sampler stays too, so a wall repeats as its model says.
- **A material keeps the view it was made with** and has to be made again. `sharpen::follow` does so for each kind that has a texture: Bevy's standard one, weapon glows, coats, liquids, fringes and airs, the mirrors' shades, the forge's and the mirror's glow, the ink of the Proving Ground and a flooded map's water. A test reads the source and fails when a material with a texture lacks it. Maps set aside (`occlusion.rs`) are only handles and need nothing.
- **The price is memory:** the hub's textures take their full size on the card from the start, as they always did. The trial's way began with 46 MB less, for the seconds until the last one was in.

**One at a time, the player's own body first, then the nearest** by the camera's distance to what is drawn with it. The browser fetches it and keeps it; the engine copies out only what a frame sends, 1 MB in WebGL2 and 4 MB in WebGPU (`sharpen_kib_per_frame` and its `_webgl2`). It also keeps it in the pieces it arrived in: taking 16 MB into the engine at once was a frame of 30 to 47 ms, and putting it together in the browser still one of about 30.

**When:** in the hub and the Proving Ground, from a second after the loading screen, once the spells' effects are in (or after a minute, should they not come). On the launcher's page only the player's own body. In the character maker the player's body is sharpened first and everything it asks for comes whole.

**In a match the half stays.** The wait for the full size was worked out from the sizes and not taken. A 3v3 opened from a link at 50 Mbit/s was ready after 12.2 s (measured, WebGPU); the second parts of its two bodies are 8.4 MB, 1.4 s more. But each set of armor adds 25 MB, or 4 s, and all infusions 64 MB, or 10 s, and everyone in the match would wait for the slowest line. The match camera stands further off than the hub's. Who comes from the hub usually has their own body at full size already, and keeps it.

**A second part that fails, or takes over five minutes, leaves the half.** Nobody is told; the browser's console has the failed request.

A native build has the files at hand and always takes textures whole.

## Measured

On an RTX 3070 Ti in headless Chrome, nothing cached, a local server with the line held to 50 Mbit/s. Other work ran on the computer, so times vary between runs.

| | before (ADR 0222) | now |
| --- | --- | --- |
| Downloaded before the hub shows | 185 MB | 85 to 86 MB |
| Hub shows, WebGPU | 39 s | 22 to 29 s, four runs |
| Hub shows, WebGL2 | 46 to 48 s | 19 s, two runs; 71 s when the shaders had to be made first |
| Last second part in, after the hub shows | | about 30 s (91 parts, 101 MB) |
| The hub's textures on the card | 232 MB | 232 MB |

**The longest frame while one is written**, on a line without a limit, which is harder than a real one:

| | WebGPU | WebGL2 |
| --- | --- | --- |
| Running about | 26 ms | 29 ms |
| Standing about, eight runs | 26 to 36 ms | 24 to 32 ms |
| Ten others present | 19 ms (before the last change) | 26 ms |
| Fighting in the Proving Ground | 44 ms | 30 ms |
| At 50 Mbit/s, standing | 30 and 37 ms | 26 ms |

Most are 6 to 17 ms. The long ones are mostly the two textures of 4096 texels, once each. In WebGL2 with a set of armor on, one run had frames of 163 and 231 ms while other builds took the whole processor; two runs after it had 30 and 42 ms.

**To be seen:** in pictures before and after, the hub on arrival, the forge at arm's length and the mirror look the same in both renderers, and so does the church wall in WebGPU. The foot of a brazier right before the camera is visibly sharper after: a plain stone surface filling the view is where the change can be noticed.

With every second part refused, the halves stayed, 91 were counted as failed and nothing was shown.
