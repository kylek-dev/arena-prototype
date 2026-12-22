# ADR 0131: Hub frame time: shared looks, animation level of detail and draw counts

Date: 2026-12-17. **Status: accepted for implementation** at the user's request (implemented on `perf/hub-frame-time`); pending the user's browser review and a second profile.

## Context

The user's hub ran at about 72 FPS on an RTX 3070 Ti (Chrome, WebGPU build), against about 163 FPS seen on 2026-12-16. A Chrome profile showed the page's main thread busy about 100% of the time, about 13.9 ms a frame, so the frame is bound by the CPU, not the GPU:

- rendering about 4.1 ms, of it the shadow pass about 2.4 ms. On wgpu's WebGPU backend Bevy 0.20.1 asks the device for its limits on every draw (`SetMeshBindGroup`), about 40 calls into JavaScript each time, about 1.2 ms a frame over all passes. The cost grows with draw calls, and the shadow pass draws each caster once per cascade it falls in (four cascades at High).
- publishing the page's state about 1.8 ms, of it the spells' statuses about 0.8 ms ([ADR 0109](0109-owner-only-kit-state.md), note of 2026-12-17).
- the debug panel counted 7,232 entities, 1,177 meshes and 715 materials.

Patching Bevy (`[patch.crates-io]`) to cache the limits was ruled out: the repository pins its dependencies to released versions and documents against them. The draw count is ours to reduce; the per-draw cost is reported upstream (`docs/research/bevy-webgpu-per-draw-limits-2026-12-17.md`).

## Decision

- **Draw counts in the debug panel.** `?debug` now shows, under the entity counts, last frame's draw calls and queued meshes for the opaque pass, the depth prepass, the shadow pass (with the number of shadow views: cascades) and the transparent pass. The render world counts its phases after queueing and shares the numbers with the main world (`render_counts`).
- **Small character parts cast no shadow** ([ADR 0065](0065-shadows-and-sky-light.md), amendment of 2026-12-17): eyes, brows and stubble.
- **Fighters wearing the same look share its materials.** A kit's overridden material (a tint, a swapped texture) was cloned per fighter, so no two fighters' draws could batch. Now one material exists per look (source material, tint, texture) and every fighter wearing it shares it; a changed look is another material, never an edit of the shared one, and a look no fighter wears is dropped. The healing dummies, whose shaded materials were copied per dummy, now share one copy per source material, so all of them draw as one instanced draw per part and pass. No character effect edits a fighter's materials (stealth is a separate shell mesh), so nothing needs a material of its own.
- **Animation level of detail.** Characters far from the camera or out of its view are posed less often: every frame within 15 m, 15 times a second to 35 m, 7.5 beyond, twice a second out of view (`assets/data/animation.toml`). The player's own character and their target are posed every frame. Clips still advance every frame, so a character never falls behind its clip; only its pose steps more coarsely. Bevy 0.20 has no per-character rate: on a skipped frame the character's player wears an empty graph while `animate_targets` runs, and gets its own back straight after (`animation_lod`). Bones left alone are not changed, so their transforms and skins are not propagated or uploaded again.

## Consequences

- Fewer shadow draws per character (eight of about 26 primitives on today's kits), and with shared looks, fighters and dummies of the same look draw instanced.
- Far characters move in visible steps at 7.5 poses a second; the distances and rates are data, for the review to tune.
- A character coming into view near the camera is posed at once; one coming into view far away waits at most one far interval.
- Skinned bounds follow the posed bones, as before; a skipped frame keeps the last pose and its bounds.

## Verification

Unit tests cover the counts' hand-over and JSON, the rate choice (distance, view, the player and target always full) and when a pose falls due, the shared looks (two fighters with one look share a material; a changed look is a new one; an unworn look is dropped), the healing dummies' shared copies, and which kit parts cast no shadow. Frame time, the look of the shadows and of distant animation are for the user's browser review and a second profile.
