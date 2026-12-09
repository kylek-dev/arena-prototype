# ADR 0082: Hub models share their textures

Date: 2026-12-09. **Status: accepted (on `feat/hub-buildings`)**. Builds on [ADR 0077](0077-building-texture-library.md) (the building texture library) and [ADR 0081](0081-hub-town-master-plan.md) (the hub town).

## Context

Every procedural building wears texture sets from the library, and its GLB embedded its own copy of each. With the market and craft quarters and half the guild quarter placed, the hub's 31 models carried 504 images. Only 126 were distinct; the rest were the same library sets (dressed stone, oak, iron, glass, beam…) in many files.

- **Memory.** The client decodes and uploads each embedded image separately, uncompressed with mipmaps: about 2.2 GB of textures where 0.74 GB would do, and growing with every building.
- **Downloads.** The model folder was 117 MB.
- **Tooling.** `arena-proclab`'s software renderer keeps CPU and GPU copies. A single in-game still grew to about 30 GB, and on 2026-12-08 that crashed the WSL VM twice.

## Decision

Hub models refer to their textures by URI instead of embedding them.

- **`scripts/hub/share_textures.py`** moves each embedded image into `assets/hub/models/textures/<hash>.<ext>`, named by the first 20 hex digits of its SHA-256. Equal images become one file. Each GLB's image then gets a `uri` (`textures/<hash>.jpg`), and the GLB's binary chunk is repacked without the image bytes.
  - **Pruning:** it deletes textures no model refers to any more.
  - **`--check`:** fails on an embedded image, a missing texture or an unused one. `check.sh` runs it.
- **The build runs it.** `build_procedural_building.py` runs it on every model it exports, and prunes the textures that model's last build left behind.
- **Shipping.** `build-web.sh` copies the folder beside the GLBs, and `check-static-assets.py` serves every shared texture from the build.
- **Loading.** Bevy loads an external glTF image as its own asset by path, so a texture shared by twenty buildings is fetched, decoded and uploaded once.

## Consequences

- **Measured:**
  - the model folder fell from 117 MB to 89 MB;
  - 134 shared files replace the 504 embedded copies;
  - the hub's distinct texture memory is the 0.74 GB that differs;
  - in-game stills of the whole town render again under an 8 GB cap (`scripts/hub/proclab-still.sh`).
- **What still costs.** The distinct textures are per-palette tints of library sets and each building's own occlusion and grime bakes. Tinting with the material's colour factor instead of baking tints into copies would cut more, and is left for later.
- **GLBs depend on the folder.** A hub GLB copied alone has no textures; copy `textures/` with it.
- **Rebuilds.** The Meshy models and props in the folder were shared the same way. Their images are unique, so only their packaging changed.
