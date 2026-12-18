# ADR 0065: Shadows and light from the sky

Date: 2026-12-01. **Status: accepted for implementation**, at the user's request after the procedural environment test ([research](../research/procedural-environments.md)) showed lighting to be the largest gap in how scenes read. Implemented on `feat/scenery-lighting-webgpu`; **reviewed by the user in their browser on 2026-12-05, who approved merging** (the hub's exposure was lowered after their feedback; see below). Which renderer they used, and the checklist under Review, were not itemized.

## Context

Every scene was lit by a flat ambient term and two directional lights that cast no shadows. Nothing was grounded: buildings, pillars and characters did not darken the floor, and every surface took the same ambient colour whichever way it faced. The lighting preset made up for it with brightness, which washed pale surfaces toward white.

## Decision

- **The key light casts shadows.** Shadow maps are on for the key light only; the fill light stays an unshadowed wash. A browser build draws them from one 4096 px map reaching 75 m from the camera, because Bevy gives WebGL2 a single cascade; other builds use four 2048 px cascades to 160 m.
- **A browser build has one directional light.** Bevy's WebGL2 backend draws only one (`MAX_DIRECTIONAL_LIGHTS` is 1 there) and, of several, keeps the one without shadows: it orders lights by `(volumetric, shadow_maps_enabled, entity)` ascending and takes the first. The first build of this change kept the fill light, so turning shadows on dropped the key light itself and the user saw no shadows at all (reported 2026-12-02). A browser build therefore spawns the key light alone (`graphics::one_directional_light`); the sky's light is its fill. The fill light never reached the browser before either: with no light casting shadows, Bevy kept the key light, which was spawned first. `fillLight` and its colour and angles apply to native builds only. ([ADR 0067](0067-webgpu-browser-build.md) since limits this to WebGL2 builds: WebGPU browsers get the fill light and native shadow cascades.)
- **A Shadows preference.** Settings → Graphics gains **Shadows** (on by default, saved with the other graphics preferences; preferences saved earlier turn it on). It is the fourth value of the graphics callback, so an older shell leaves shadows on. Off returns to unshadowed light, for performance or for players who want an evenly lit floor.
- **Ambient light comes from the painted sky.** At startup the sky cubemap is blurred on the CPU into the diffuse and specular cubemaps of Bevy's `EnvironmentMapLight` (`skylight.rs`). Surfaces facing up take the sky's blue; below the horizon the bake swaps the painted sky's dark underside for warm light bounced off the floor (the palette's `sand-6`), which walls and undersides pick up. Bevy can filter such maps on the GPU, but only with compute shaders, which WebGL2 lacks; the CPU bake works everywhere and follows the sky if it is repainted. The maps are small (16 px and 64 px faces) and built once.
- **`skyLight` in the preset.** `assets/lighting.json` gains `skyLight` (the sky light's strength, in the skybox's units), appended as the thirtieth value of the lighting callback.
- **The preset is rebalanced** so shadows show and pale surfaces keep their colour: `ambient` 500 → 300, `keyLight` 6500 → 3200, `skyLight` 360. (First set to 380, 4000 and 450; the user found that a bit too bright in the browser on 2026-12-02, and all three were lowered by a fifth.) Exposure, tone mapping, light colours and directions, bloom and the skybox are unchanged, so weapon glow and spell effects keep their tuning.
- **The hub has its own exposure** (`hubExposure`, the thirty-first value, EV100 10 against the arena's 8.5), used while the plaza shows. The user still found the hub's sun extremely bright in the browser on 2026-12-05: its pale painted stone washed toward white. Offscreen stills at EV 10 brought back the stone's colour and the gold mosaic, but the same exposure made the arena's darker venue gloomy, so the user chose a hub-only exposure over one compromise value or a weaker sun.
- **Offscreen stills of the client** (`still.rs`, native only): `cargo run -p arena-proclab -- --client arena|hub --eye x,y,z,x,y,z --out shot.png` renders the real client without a window, after `./scripts/build-web.sh` has prepared `web/public/assets`. `ARENA_GRAPHICS` and `ARENA_LIGHTING` stand in for the browser shell's callbacks (for example `ARENA_GRAPHICS=4,1,1,0` for shadows off, `ARENA_LIGHTING=3=500,4=6500,29=0` for the old balance). It exists to compare lighting quickly; it does not replace browser review.

- **Slow frames still reach the loading limits** (`startup.rs`). A frame longer than 0.1 s was counted as no time at all, so a machine managing only a few frames a second never left the loading screen; a software renderer does exactly that once shadows are on. Such frames still never count as settled, but their time now counts toward the 15 s warm-up limit, capped at 0.1 s a frame so a hidden tab adds almost nothing.

No simulation, collision, camera, input or protocol change. Line of sight is the rules' own and is not affected by what is drawn in shadow.

## Consequences

- The arena's four 48 m pillars throw long shadows across the floor and stands at the preset's sun height, and the starting rooms sit in the pit walls' shade. That adds depth and changes how the floor reads; review must judge it against art direction rule 6 (gentle shadows, nothing hidden). The remedies, in order: more `ambient`, a higher `keyPitch`, or Shadows off.
- Shadowed areas are cooler than lit ones, because they are lit by the sky. The neutral `ambient` term tempers it.
- Cost: one more render pass for shadow casters, two small cubemaps, and a CPU bake at startup (about 13 million weighted samples). None of it has been measured in a browser.
- Unlit and additive effects (target marker, lightning, weapon halos) neither cast nor receive, as before.
- Models and procedural pieces need nothing new to take part: anything opaque casts and receives.

## Verification

Observed locally on 2026-12-01: `cargo test -p arena-client --lib --locked` (206 passed, 1 ignored), including the new tests for the bake (a uniform sky lights every direction alike; sky from above, ground bounce from below; the mip chain's size and order; only a stacked cube sky is baked) and the Shadows preference; the graphics and lighting Vitest files (8 passed). Offscreen stills of the hub and arena were rendered natively with Mesa llvmpipe, before and after, and compared by eye. See the pull request or session notes for the wider gate (`./scripts/check.sh`, WASM Clippy, the web build).

Observed on 2026-12-02, after the one-light fix: the rebuilt client served by the local Docker stack, loaded in headless Chromium with software WebGL2 (ANGLE on SwiftShader), entered the hub from the home screen and drew character shadows on the paving, with no directional-light warning in the console. It ran at about 3 frames a second, as a software renderer does; that run says nothing about speed on a GPU.

Not observed: a GPU-backed browser, WebGPU, frame rate, and the shell's Shadows checkbox driving the engine end to end.

Human review must check, in the hub and the arena, at default combat distance and close up, with MSAA on and off and Shadows on and off: that shadows appear under buildings, pillars, the fountain and characters, without flicker, striping (acne) or a gap where a wall meets the floor; where shadows stop in the distance; that shaded characters, nameplates, the target marker and spell effects still read; the starting rooms' brightness; the browser console for shader or pipeline errors on load; and frame time against the build before this change.

## Amendment, 2026-12-17: small character parts cast no shadow

A character kit's eyes (six primitives inside the head), brows and stubble no longer cast shadows (`character::casts_no_shadow`); they still receive them. Their shadows fall inside or flat on the head and cannot be seen, but each was drawn again in every shadow cascade, and the shadow pass was the largest part of the hub's render cost in the user's profile (about 2.4 ms of a 13.9 ms frame on WebGPU). Hair, beards other than stubble, bodies and gear still cast. Browser review: faces close up, in sun and shade, look as before.

