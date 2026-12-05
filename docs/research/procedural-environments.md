# Procedural environments: what makes them look good, and a test

**Update, same day:** the user accepted the result and chose the painted look. Shadows and sky light are now in the client ([ADR 0065](../decisions/0065-shadows-and-sky-light.md)), and the generators moved into it with the hub's walls, towers and gate described as data ([ADR 0066](../decisions/0066-procedural-scenery.md)). The lab now builds its town with the client's generators, so its stills differ a little in colour from those made for this note. Everything below is the note as first written.

Checked 2026-12-01. A research note with a working test (`crates/arena-proclab`), not a decision. It was asked for after the hub's first pass ([ADR 0063](../decisions/0063-dressed-hub-town-square.md)) showed how long the image → Meshy → Blender → layout → GLB route is for each piece. Nothing here is shipped or used by the client. No browser check was made: the stills were rendered natively and offscreen (see [What was and was not observed](#what-was-and-was-not-observed)).

## The test

`arena-proclab` builds a town corner from code alone: a gatehouse with a round arch, banded doors and banners, curtain walls with plinth, corbels and battlements, two round towers with slate roofs, a jettied timber-framed house, modelled flagstones, a cobbled road with kerbs, barrels and crates. The whole scene is 137,636 triangles in 11 meshes (one per texture set), from a few lines such as `kit.wall(start, direction, length, height)`.

```sh
python3 scripts/proclab/fetch_textures.py     # once: 15 texture sets and a sky, 128 MB, gitignored
cargo run -p arena-proclab -- --out shot.png  # options are listed at the top of src/main.rs
```

`--cam wide|gate|house|wall|tower`, `--light flat|shadows|sky|full`, `--scene compare` and `--look painted` produce the comparisons below. `--window` opens a fly-around window, which on this WSL machine needs `libxkbcommon-x11-0` installed first and was not tried.

## What makes procedural pieces look good

In order of how much each changed the picture in the test:

1. **Lighting.** The client lights everything with a flat ambient term and two directional lights without shadows (`lib.rs`, `assets/lighting.json`). Under that rig the test scene looks like a graybox whatever the assets are (`--light flat`). Shadow maps, then ambient and reflected light taken from the sky, account for most of the gap between "generated" and "built"; ambient occlusion, haze and a little bloom finish it.
2. **Geometry that carries the form.** A wall drawn as one flat box with a masonry picture on it stays flat at any texture quality. In the test every stone is its own chamfered block: set at a slightly different depth, with bevels that blend the two faces' normals so each edge catches light, and a joint you can see into. That costs about 22 triangles a stone and gives a real silhouette and real shadows. `--scene compare` puts the four stages side by side.
3. **Full texture sets at a steady texel density.** Colour, normal, roughness, occlusion and height, mapped in metres so every piece has the same sharpness. [ADR 0030](../decisions/0030-stylized-surface-textures.md) used 512 px colour-only textures on plain boxes, which is the weakest point on this scale and why that attempt read as flat.
4. **Variation that hides the repeat.** Each stone takes a different patch of the texture and its own tint; large surfaces drift slowly in colour; lower courses turn damp and green. All of it is vertex colour, so it costs nothing at run time.
5. **Shading baked where the generator knows it belongs.** Joints, the foot of a wall, under a parapet, the ground along a building. The generator knows where these are, so it darkens them in vertex colour. This works on WebGL2, where screen-space ambient occlusion does not.
6. **Small parts.** Corbels, kerbs, strap hinges, rafter ends, a keystone. Each is a few lines of code and they are what makes a piece read as designed.

What the test does not cover: trees, foliage, statues and other organic shapes. Those are still better made or generated as models and placed among procedural structures.

## Texture sources

Anything committed here is redistributed in a public MIT repository, so only CC0 sources can be committed. A paid library can be shipped in the game's build but must stay out of the repository.

| Source | Style | Size | Licence | Scripting | Fit |
| --- | --- | --- | --- | --- | --- |
| [Poly Haven](https://polyhaven.com/textures) | Photoscanned | 874 texture sets to 8K, 1,000 HDRI skies | CC0: "You can redistribute them … include them … in a product you sell" ([licence](https://polyhaven.com/license)) | [API](https://api.polyhaven.com/assets?t=textures) with file URLs and MD5 | **Used in the test.** The most consistent free library; also the source of the sky light |
| [ambientCG](https://ambientcg.com/) | Photoscanned | 2,047 materials | CC0 ([licence](https://docs.ambientcg.com/license/)) | [API v3](https://ambientcg.com/api/v3/assets?type=material) | Same role as Poly Haven; a second well to draw from |
| [stylizedtextures.com](https://stylizedtextures.com/) | Stylized, sculpted look | 99 sets at 4K | FAQ says CC0; the terms add "unless stated otherwise" and bar "repackaging or selling the textures without significant modification" ([terms](https://stylizedtextures.com/terms.html)) | No API; Google Drive links | The only free stylized library of any size. Uneven from set to set |
| [3DTextures.me](https://3dtextures.me/category/stylized-textures/) | The same author's older site | About 90 stylized sets, 1K free | CC0 ([about](https://3dtextures.me/about/)) | Google Drive folders | Already used by ADR 0030 |
| LowlyPoly bundles on [Fab](https://www.fab.com/listings/ee052616-3a78-4c8b-879c-34f6f1af90ae) | Stylized, one studio's hand | 400 sets at 2K in "Mega Bundle 8" | Fab Standard License: "usage is not limited to Unreal Engine"; private repositories only ([EULA](https://www.fab.com/eula)) | None | The most consistent stylized library found. $35.99 on the day (possibly a sale price). Cannot be committed here |
| [Material Maker](https://www.materialmaker.org/) | Whatever you author | Unlimited | MIT tool; community materials are CC0, CC-BY or CC-BY-SA each | Procedural graphs export full sets | The route to a house style that is wholly ours |

Ruled out for this repository: ShareTextures and FreeStylized (both now "custom CC0" with bans on redistribution), Textures.com (no open-source release), Megascans and Substance 3D Assets (no standalone redistribution).

**A painted look from scanned sets.** `scripts/proclab/paint_textures.py` filters every Poly Haven set the same way: a Kuwahara filter flattens photographic grain into brush-like patches, saturation is lifted, and the normal map is blurred so it carries form, not noise. It takes 25 seconds for 15 sets. Because one filter is applied to one consistent library, the result is consistent across all 874 sets, which no free stylized library is. `--look painted` renders with it. Whether it meets [ART-DIRECTION.md](../ART-DIRECTION.md) rule 2 is the user's call, from the stills.

## Cost in this renderer

- Shadow maps and sky lighting from a pre-filtered cubemap work on WebGL2. The test filters the sky at run time with compute shaders (`GeneratedEnvironmentMapLight`), which WebGL2 lacks; the client would need the two filtered cubemaps baked ahead of time (`EnvironmentMapLight`).
- Screen-space ambient occlusion needs compute shaders: native and WebGPU only. The baked vertex shading stands in for most of it.
- Parallax mapping is used on the cobbles, roof tiles and slates. Seen face on it changes little; it shows at grazing angles.
- Texture memory: the test uses 11 texture sets at 2K for everything. The hub's six GLBs each carry their own 1K–2K textures and total 223k triangles for less scene.
- The lab's JPEG textures are decoded and given mip chains on the CPU at start-up, which takes a few seconds. A shipped version would use GPU-compressed KTX2 textures.

## What was and was not observed

- Observed: `cargo clippy -p arena-proclab --all-targets --locked -- -D warnings` and `cargo test -p arena-proclab --locked` (8 tests) passed on 2026-12-01. Twelve stills were rendered offscreen at 1600×900 (2× supersampled) with Mesa llvmpipe, a software Vulkan driver, at about 20 seconds each.
- Not observed: frame rate on a GPU, the window mode, WebGL2 or WebGPU in a browser, and anything inside the game client. The lab is a separate program with its own camera and lights.
- The lab adds a workspace member (one new `Cargo.lock` entry) and turns on Bevy's `hdr` image feature for itself. `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` passed with it; the rest of `./scripts/check.sh` was not run.

## If this direction is taken

1. Lighting first, in the client, for every map: shadow maps on the key light and a baked sky cubemap. This improves the existing Meshy hub too.
2. Move the mesh builder and generators into the client (or a crate it depends on) and describe a map as data: wall runs, towers, gates and houses with their numbers, in the same JSON the layout already uses.
3. Choose the texture route from the stills (scanned, painted from scans, a bought stylized library, or authored) and record it in a decision record with the provenance rules.
4. Keep generated models for what code does badly: trees, statues, the fountain.

Because every vertex carries a world position, a per-stone tint and a metre-scaled UV, one shader extension can act on all of it at once: frost creeping out from a spell's centre, scorch marks, runes lighting along joints, a shockwave lifting flagstones. That is not built in the test.

## Sources

- Poly Haven API terms: <https://github.com/Poly-Haven/Public-API/blob/master/ToS.md>
- Trim sheets and modular kits: <https://www.gdcvault.com/play/1022323/The-Ultimate-Trim-Texturing-Techniques>
- Hiding texture repeats (hex tiling): <https://jcgt.org/published/0011/03/05/>
- Height-blended materials: <https://www.gamedeveloper.com/programming/advanced-terrain-texture-splatting>
- Bevy 0.20.1 sources for environment maps, ambient occlusion and parallax mapping (`bevy_pbr` `light_probe/environment_map.rs`, `ssao/mod.rs`, `pbr_material.rs`).
