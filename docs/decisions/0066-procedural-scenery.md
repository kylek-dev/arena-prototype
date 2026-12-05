# ADR 0066: Procedural scenery, described as data

Date: 2026-12-01. **Status: accepted for implementation**, at the user's request: after the procedural environment test ([research](../research/procedural-environments.md)) they judged the result good enough, chose the painted texture look, and asked for the generators to move into the client with maps described as data. Implemented on `feat/scenery-lighting-webgpu`; **reviewed by the user in their browser on 2026-12-05, who approved merging**. Which renderer they used, and the checklist under Review, were not itemized.

Builds on [ADR 0063](0063-dressed-hub-town-square.md) (the dressed hub), [ADR 0065](0065-shadows-and-sky-light.md) (the lighting it relies on), [ADR 0042](0042-closed-color-palette.md) (colours) and [ADR 0052](0052-art-scope-and-quality-bar.md) ("procedural is allowed when it meets the bar").

## Context

Each hub structure went image → Meshy → Blender finishing → hand placement → GLB. That costs credits and hours per piece, every piece carries its own textures, and pieces placed by hand leave gaps where they meet: the hub's 26 wall segments were being nudged one at a time. Structures are regular enough to build from a few numbers.

## Decision

- **Structures are generated; organic pieces stay models.** `scenery.rs` builds curtain walls (plinth, coursed face, corbels, battlements, wall walk), round towers with conical roofs, gatehouses with a round arch (open or with doors) and banners, timber-framed houses, paving, barrels and crates. Every stone, beam and board is laid by the generator from a seed, so the same file always builds the same scene. Trees, statues, the fountain and one-off landmarks such as the colosseum remain generated or modelled assets.
- **How it is made to look built, not generated** (`builder.rs`): every stone is a chamfered block whose bevels blend the neighbouring faces' normals; stones differ in depth, tint and the patch of texture they take; joints, wall feet and the undersides of parapets are darkened in vertex colour; low courses turn damp. UVs are in metres, so texel density is the same everywhere.
- **A map's scenery is a file.** `assets/hub/scenery.json` lists pieces: `wall` (from, to, height), `tower` (at, radius, height, roof), `gate` (at, facing, width, height, open) and `house` (at, facing, width, depth, roof), with a `seed` and the model ids the scenery `replaces` in `layout.json`. A wall's dressed face is on the right of its direction, so walls listed clockwise face inward. The client embeds the file; bad files fail a test with the piece and the reason. The format is documented in `scripts/hub/README.md`.
- **The hub's walls, corner towers and town gate are now scenery.** The file replaces `city-wall`, `wall-tower` and `town-gate`; their entries stay in `layout.json` and their GLBs stay in the repository, so removing ids from `replaces` brings the models back. The fountain, the arena gate and the colosseum bays are unchanged. Walls now meet towers and each other exactly. The town gate is an open arch onto the road, as before.
- **No rules change.** Every piece's footprint stays outside the 80 m square (a test checks each against where bodies can be), so `plaza_digest`, prediction, camera obstacles and the server are untouched.
- **One mesh per surface, built at startup.** The hub's scenery is about 100k triangles in eight meshes sharing nine texture sets, built behind the loading screen. Anything opaque casts and receives shadows.
- **Painted textures, tinted from the palette.** `scripts/scenery/prepare_textures.py` turns nine Poly Haven CC0 sets into 1024 px colour and normal maps (2.8 MB in all, tracked under `assets/textures/scenery/`): a Kuwahara filter flattens photographic grain into brush-like patches, occlusion is baked in, the colour is pulled most of the way to neutral at one mean brightness, and the normal map is blurred to carry form, not noise. The client tints each surface with a palette swatch (or a blend of two) and colours stones individually, so one palette still governs the scene. Roughness stays high and there are no roughness, metal or height maps (art direction rule 5). Provenance is in `assets/textures/README.md`.
- **The lab previews it.** `arena-proclab` now builds its town with the client's generators, and renders the client itself offscreen (ADR 0065).

## Consequences

- A new structure is a generator and a line of JSON, with no credits, Blender step or GLB. Changing a wall's length or a tower's height is an edit to a number.
- Scenery is not arranged in Blender. `hub_layout_blender.py` still arranges the models; it does not show scenery pieces, so the two must be lined up by coordinates until that is added.
- The generators set the style. Their stone is plainer than the Meshy pieces' painted trim, and the walls sit beside the Meshy colosseum and arena gate, so review must judge whether they belong together.
- Texture download grows by 2.8 MB; the three replaced GLBs (2.8 MB) still ship while the swap is under review, and can be dropped from the build once it is accepted.
- Every vertex carries a world position, a per-stone colour and metre-scaled UVs, which a later shader extension can use for effects on the environment (frost spreading from a spell, runes along joints). None is built.

## Verification

Observed locally on 2026-12-01: `cargo test -p arena-client --lib --locked` (220 passed, 1 ignored), including tests that a scenery file reads as its pieces and a bad one names the piece and reason, the same file builds the same scenery and another seed differs, a wall faces the right of its direction and stands on the ground, a house turns to its bearing, footprints cover what stands on the ground, every hub piece stands outside the walkable square, the replaced models are known and the kept ones still placed, the hub's scenery fits a triangle budget, and textured surfaces average their palette colour. Offscreen stills of the hub were rendered natively with Mesa llvmpipe and compared by eye. See the session notes for the wider gate.

Not observed: any browser, frame rate on a GPU, start-up time of the mesh build in WebAssembly.

Human review must check in the hub, at default combat distance and close up: that the walls, towers and gate belong beside the colosseum and arena gate in colour and scale; joins at the corners, at the arena gate and at the town gate; the view through the open town gate; stone joints and battlements for shimmer with MSAA on and off; that nothing which looks solid can be walked through and the camera does not enter a wall; the loading time into the first frame; and frame time against the build before this change.
