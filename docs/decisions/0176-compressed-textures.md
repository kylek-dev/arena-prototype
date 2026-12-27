# 0176: Textures stay compressed on the graphics card

- Status: accepted for the build and the loader; how it looks is pending human review
- Date: 2026-12-22
- Builds on: [ADR 0039](0039-render-warmup-behind-loading-screen.md), which named compressed textures as later work, and [ADR 0067](0067-webgpu-browser-build.md) (two web builds)

## Context

JPEG and PNG are small to download only. The client unpacked each into four bytes a texel, on the page's one thread, made its mips there and sent all of it to the card. Every texture of the game that way is 2.5 GB, 1.5 GB of it the hub's models, on cards that often have 8 GB for everything.

## Decision

1. **The build makes a compressed copy of every model and surface texture.** `gpu-textures` (`crates/arena-textures`) runs last in `scripts/build-web.sh` and writes `<image>.ktx2`, with all its mips, beside the image, and `<image>.ktx2.zst`, the same file packed. It keeps results by content in `~/.cache/pitborn/gpu-textures` (`ARENA_TEXTURE_CACHE`), so only changed images are compressed again. The copies are build output, never in Git.
2. **The format follows what the image is for**, read from the materials of the glTF files, else from its name. An image used for two things that need different formats stops the build.

   | Use | Format | Bytes a texel |
   | --- | --- | --- |
   | colour, glow | BC7, sRGB | 1 |
   | metal and roughness | BC7, linear | 1 |
   | normal map | BC5 | 1 |
   | occlusion | BC4 | 0.5 |

3. **The client asks for the same names as before.** Its asset reader (`gpu_textures.rs`) answers `a.jpg` with `a.jpg.ktx2` where the card reads BC formats and the copy exists, else with the JPEG, which gets its mips in the client as it always did. Models and data files do not change.
4. **The browser unpacks the download.** Caddy sends the `.zst` file as `Content-Encoding: zstd`, so that work is not on the page's thread.
5. **`compressed_textures` in `assets/data/loading.toml`** turns it off.

Not compressed: `textures/sky.png` and the sheets in `vfx/`, which the client reads on the CPU (12 flipbook sheets of about 22 MB each since [ADR 0200](0200-each-infusion-its-own-shape.md), 2026-12-26); the four images inside the weapons' GLB files (about 22 MB on the card); the page's own pictures.

## Measured (2026-12-22)

335 textures: 463 MB on the card. The rest was measured in headless Chrome on Windows, RTX 3070 Ti, 1920 x 1080, from the page's opening to the hub's end of loading; "without" answers every `.ktx2` request with 404.

| | with | without |
| --- | --- | --- |
| card memory, WebGPU | 1.6 to 2.1 GB | 3.2 to 3.5 GB |
| card memory, WebGL2 | 0.9 GB | 2.3 GB |
| sent to the card while loading | 0.72 GB | 2.2 GB |
| time to the hub, WebGPU | 12 to 17 s | 17 to 18 s |
| time to the hub, WebGL2 | 18 s | 18 s |
| textures downloaded for the hub | 218 MB | 75 MB |

The server was on the same machine, so the times leave out a real download. Natively the whole game's memory fell from 5.7 to 2.5 GB (software Vulkan, where the card's memory is the machine's). Three stills of the hub differ by 0.8 to 1.2 of 255 a texel on average; the large differences are the moving water and leaves.

In WebGPU single texture writes now wait 0.2 to 1.5 s behind the loading screen, which they did not without; the page is still while they do. The cause was not found.

WebGL2 was measured with the draw distances' fade off: since `d2cba274` (2026-12-21) the fade stops that build when the hub loads, with or without this change (Bevy declares the ranges' uniform as 16 bytes, its shader reads 1,024); fixed since: in WebGL2 the draw distances end without a fade).

## Consequences

- The first download of all textures grows from about 90 MB to 262 MB. The browser keeps them afterwards. Rate-distortion optimisation brought the models' share from 206 to 158 MB for about 3 dB of quality, and was refused.
- Phones and tablets mostly lack BC and take the fallback. ASTC copies would be a second set.
- Character normal maps and props now have mips, which they lacked; all compressed textures are filtered with 8x anisotropy.
- The colour under fully clear texels is kept, or hair and leaves would get a dark edge.
- Bevy logs one warning at start, "Duplicate AssetLoader registered": ours takes `.jpg` and `.png` over on purpose.
