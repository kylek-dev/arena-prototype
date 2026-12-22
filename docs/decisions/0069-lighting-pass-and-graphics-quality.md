# ADR 0069: Lighting pass and graphics quality settings

Date: 2026-12-06. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**, at the user's request after comparing the Meshy 7.5 tavern (150k triangles, the same matte material) in Unreal Engine 5 with the game: "it looks way better in UE5". Asked to start a lighting pass, the user also asked to "continue to expand our graphics settings in game so it can be tuned, lowered".

Builds on [ADR 0065](0065-shadows-and-sky-light.md) (shadows and sky light), [ADR 0067](0067-webgpu-browser-build.md) (WebGPU and WebGL2 builds) and [ADR 0068](0068-hub-buildings.md) (the Meshy tavern behind `?meshy=`).

## Context

The UE5 render used the same mesh and textures, so the difference is the renderer. Unreal gives the asset global illumination and ambient occlusion (Lumen), a filmic tone curve and temporal anti-aliasing (TSR). Bevy 0.20 has screen-space ambient occlusion, but it is documented as unsupported on WebGL2 and WebGPU. It has no global illumination for the browser either. It does read baked occlusion maps from glTF on every backend, and it has FXAA, SMAA, TAA and filmic tone curves behind Cargo features the client had not enabled.

The graphics settings offered 4× MSAA or off, model detail, bloom and shadows on or off.

## Decision

- **Baked ambient occlusion for imported models.**
  - `scripts/hub/build_hub_models.py` can bake occlusion (`"occlusion": <size>` on a model) in Cycles onto the model's own UVs. A ground plane is present during the bake, the search distance is 2.5 m and the strength is 75%, so bounced light still reaches doorways. The map is exported as the glTF occlusion texture.
  - Bevy darkens only indirect light with it (the sky's and the ambient), so sunlit faces keep their brightness.
  - The Meshy 7.5 tavern is the first model with one (2048², mean 0.75). The code-built scenery has none yet.
- **Anisotropic filtering for model textures.** Character and hub glTF textures, which already get mips, now also get trilinear 8× anisotropic filtering, like the arena's own textures. Roofs and cobbles seen at a glancing angle stay sharp.
- **More tone curves.** The lighting preset's `tonemapping` takes 3 AgX, 4 TonyMcMapface and 5 Blender filmic, as well as Reinhard, Reinhard luminance and ACES. These needed the `tonemapping_luts` Cargo feature.
  - The preset stays on Reinhard: on the tavern the filmic curves differed only a little, and ACES was too dark. Switching is a one-line change in `assets/lighting.json`, for review.
- **Graphics settings** (Settings → Graphics):
  - **Preset**: Low, Medium, High (the default, today's look) and Ultra. It sets everything below; changing any one shows Custom.
  - **Anti-aliasing**: Off, FXAA, SMAA, 4× MSAA or TAA. TAA needs depth and motion-vector prepasses that Bevy's WebGL2 backend cannot read back, so the WebGL2 build offers it disabled and draws MSAA in its place; Ultra there uses MSAA.
  - **Shadows**: Off, Low, Medium, High or Ultra. Each level sets the shadow map's size, the number of cascades, how far shadows reach and how their edges are filtered:
    - Low uses 2×2 hardware filtering.
    - Medium and up use the Gaussian filter.
    - With TAA, the temporal filter.
    - On WebGL2 there is always one cascade; the levels change its size and reach.
  - **Ambient occlusion** on or off. Off sets each material's occlusion map aside, and on puts it back, without a reload.
  - Model detail and bloom are unchanged.
- **Saved preferences** stay version 1 with optional fields. A saved `shadows: true` loads as High and `false` as Off; missing fields take the defaults. The engine's callback keeps its first four values and appends anti-aliasing, shadow quality and occlusion, so an older shell still works.
- **Cargo features**: `bevy_anti_alias`, `smaa_luts`, `tonemapping_luts` and `zstd_rust`. The lookup tables are zstd-compressed KTX2 files decoded in pure Rust, so the browser builds need no C code.

## Consequences

- Each WASM build grows by about 1.5 MB (35.1 → 36.5 MB for WebGL2, 32.8 → 34.3 MB for WebGPU), mostly from the lookup tables.
- The tavern's GLB grows by about 0.7 MB for its occlusion map. A bake takes about 80 s on the CPU.
- **Not done, recorded for later:**
  - Screen-space AO, for the native client only.
  - Render scale. Bevy 0.20's main-pass resolution override expects an upscaler such as DLSS, and changing the window's scale factor resizes the browser canvas instead of stretching it.
  - Occlusion for the code-built scenery, as vertex colours from the generator.
  - Keeping Meshy's roughness and metal maps.
  - Baked lightmaps (bounced colour). Bevy reads them from a second UV set, but the models do not have one yet.
- The look of TAA, the shadow levels, the occlusion and frame time on a real GPU are for the browser review, in both builds.

## Amendment, 2026-12-21: field of view

The camera never set a projection, so it drew with Bevy's default, 45° up and down (about 73° across a 16:9 screen), narrow for a third-person arena. At the user's word ("add a slider default it to 90") Graphics gets a **Field of view** slider, 50° to 90° (the user capped it at 90°), stored like the camera shake (`fieldOfView`, absent until chosen, no preset sets it) and sent as the graphics channel's ninth value. Its degrees are across a 16:9 screen, as players know the setting from other games; the engine (`field_of_view.rs`) turns them into the vertical angle they make there and keeps that, so a wider screen sees more at the sides ("Hor+"). The default is 90° across (about 59° up and down). The page's and the engine's range and default are the same numbers, held equal by a web test. The review films of `scripts/vfx` draw through the game's camera and now frame at the default too.

