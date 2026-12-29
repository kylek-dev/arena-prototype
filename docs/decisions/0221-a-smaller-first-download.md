# ADR 0221: A smaller first download

Status: accepted by the user (2026-12-28: "yes, start steps 1 and 2, then test step 3"). Builds on [ADR 0176](0176-compressed-textures.md) and [ADR 0217](0217-the-shipped-builds-settings.md).

## Context

A first visit downloaded about 349 MB of art before the hub showed. At 50 Mbit/s that is a minute.

## Models are sent packed

Caddy packs text on the way, but not `model/gltf-binary`, so the models went out as they are. `scripts/pack-build.mjs` (before: `pack-engine.mjs`) now puts a `.glb.zst` beside every model of the shipping build, zstd at level 19. Caddy sends it as it does the engines and textures.

- **A packed copy of an older model would be sent in place of the new one.** So `build-web.sh` deletes every model and packed model before it writes any; `--check` unpacks each copy in `dist/` and compares; `check-static-assets.py` refuses a shipping build that lacks one and a quick build that has one.
- **The quick build and `ARENA_ASSETS_ONLY=1` pack no models.** The page is on the same machine there. Saved data (ADR 0210) never touches a model.
- `build-web.sh` deletes the models rather than writing into them, because a quick build's `dist/` is hard links to `web/public/`: writing into the file would change the served one as well.
- Packed models are kept by content in `~/.cache/pitborn/gpu-textures/models`, which GitHub already keeps between builds.
