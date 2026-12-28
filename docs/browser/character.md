# Browser: character models

## Character asset

### Character customization (2026-11-14)

The customizer opens at the hub's mirror
([ADR 0193](../decisions/0193-hub-stations.md)); a player without a character
makes their first from the launcher page (the old start screen, with its own **Customize character**, became the
launcher page on 2026-11-26). It has Body / Head / Outfit
tabs: body type, ancestry (elf/orc only when the races pack is installed
locally), skin tone, underwear/complexion, build (races), hairstyle, hair
colour, eyebrows, facial hair, horns, eyes, each outfit slot with Ranger and
Peasant colors, plus Randomize and Reset. Drag the character to turn it;
scroll or use Full body / Face to zoom. Choices save on the device at once.
Done or Escape returns to the game. The combat HUD is
hidden meanwhile and movement is ignored. Rebuild with `scripts/build-web.sh`
after changing Quaternius sources. See
[ADR 0040](../decisions/0040-character-customization-kits.md).

Manual regression checklist (approved by the user on 2026-11-21; see [review record](../UI-REVIEW.md)): every option visibly changes the model;
no skin gaps or clipping at hems for mixed outfit pieces; cross-body
hairstyles sit on the head; switching body type/ancestry swaps without a flash
of every part; face view framing in the starting room; HUD returns on close.

### Quaternius default female (2026-11-14)

This supersedes the historical default-off/BaseFemale notes below. A complete
`./scripts/build-web.sh` now uses the CC0 Quaternius female full-body human base
and selected UAL1 Standard clips from `assets/quaternius` by default, generating
`characters/quaternius-female.glb` with embedded textures. The female now has
bun hair, source eyes/brows and Ranger armor (torso/belts, arms/bracers,
pauldrons, leggings and boots), without the hood. Covered base-body triangles
are excluded to prevent outfit clipping. Other practice units remain procedural.

Idle, forward jogging, airborne posing and successful Pulse spell presentation
use the source library. The actual included **`Jump_Start` → `Jump_Loop` →
`Jump_Land`** clips provide takeoff, flight and recovery, without delaying the
rule-owned jump or locking movement/casting during landing.
The complete takeoff now plays over the first 70% of flight and hands over on
the airborne loop's first pose. A standing landing plays the 0.80 second
recovery. Landing while moving, or starting to move during recovery, goes
straight into the gait ([ADR 0038](../decisions/0038-matched-locomotion-and-jump-transitions.md)).
**Left/right use the shared universal lateral run clips**, re-authored
2026-11-14 to the jog's cadence and footfall frames so planted feet keep up
with 7.2 m/s. Diagonals (W/S with A/D) always play the strafe, and
switching keeps the step phase. **Backward still reverses the jog cycle**;
the downloaded free Standard libraries lack a dedicated backward jog. Jump height and all
movement/combat rules remain simulation-owned.

The [110 KB shared strafe library](../../assets/animations/README.md) contains no
character, outfit or race meshes/textures. Both directions passed numerical
retargeting checks on all ten supplied humanoid base/race/outfit rigs. Numeric
and stick-figure checks are not a browser pass. Review A/D at full speed,
diagonals, rapid forward↔strafe switching, stopping, steering, standing/running
jumps and landing into a run in the actual game.

Dark foot discs and the gold world target ring are removed. Selection feedback
remains in HUD frames/nameplates.

**Entry-hitch mitigation:** character preparation now caps color images at
1024px and normal/detail maps at 512px, shares duplicate textures and drops
unused assets. The dressed GLB fell from 57.7 MB to 9.2 MB. This is measured
payload reduction, not a verified browser frame-time improvement; review a
fresh entry, texture quality and console errors on the intended device.
The loading screen now stays up while the scene renders behind it. The camera
sweeps around the player and the Pulse lightning is drawn once, until GPU uploads
and shader compilation settle; warmup gives up after 15 s
([ADR 0039](../decisions/0039-render-warmup-behind-loading-screen.md)).
**The player is temporarily unequipped:** no weapon/effect models are requested
or spawned. See [ADR 0035](../decisions/0035-character-startup-budget.md).

`ARENA_RIGGED_CHARACTER=0 ./scripts/build-web.sh` forces procedural presentation.
Missing Quaternius sources also use the procedural fallback; installed malformed
sources fail preparation. Only an explicit `ARENA_RIGGED_CHARACTER=1` permits
the historical BaseFemale/BaseMale fallback sources if Quaternius is absent.
Their publication licensing remains unconfirmed. The normal build does not
silently ship them.

**Human browser review is pending:** check source-base appearance, deformation,
scale/facing/feet, all WASD directions and transitions, jump/landing, Pulse
success/rejection, reset/tab resume and load failure.
Check hair/face visibility, neck/hand skin seams, armor clipping, repeated jumps
and movement/casts during landing recovery.
The real-loader headless test and static HTTP checks are not a rendered pass.
See [inventory and license distinctions](../../assets/quaternius/README.md) and
[ADR 0033](../decisions/0033-quaternius-default-female.md).

### Rounded procedural model and strafe refinement (2026-11-08)

The procedural fallback and practice units now use an oval torso, rounded tapered limbs, overlapping shoulder/elbow/knee/wrist/ankle shapes and rounded hands with thumbs. Chest/head movement, relaxed shoulders and variable elbow flexion add expression to breathing and locomotion. Strafing uses alternating outward steps that close back to each leg's resting lane, rather than swinging across the other leg. This remains a procedural gait, not foot-planting IK; some ground sliding is possible. The optional BaseMale model/clips are unchanged.

Rebuild with `./scripts/build-web.sh` and reload; a frontend-only build cannot install these changes. **Human rendered review is pending for this refinement**, independently of earlier approvals. Check close front/side/rear silhouettes and joint seams, hands, Low/High detail, A/D and all diagonals/reversals, W/S, stopping against pillars, idle transitions, standing/moving jumps and landing/reset/tab resume. Check picking/hover and optional-model success/fallback. See [ADR 0028](../decisions/0028-rounded-procedural-motion.md).

### BaseFemale player (2026-11-14)

**Rigged players are currently disabled.** By default the build ignores installed character sources and the player uses the procedural model. Run `ARENA_RIGGED_CHARACTER=1 ./scripts/build-web.sh` to use the behavior described in this section and the next. The procedural body was also slimmed on 2026-11-14 (narrower torso, hips and limbs; same height and weapon mounts). Human rendered review is pending; see the [ADR 0028 update](../decisions/0028-rounded-procedural-motion.md#update--2026-11-14-slimmer-build).

When enabled, the build prefers **`assets/BaseFemale.glb`** for the player and falls back to `assets/BaseMale.glb`, then to the procedural character. Only the chosen model is generated, as `web/public/assets/characters/base-female.glb` or `base-male.glb`, and `character.json` names it (`{"available": true, "model": "base-female"}`). Rebuild with `./scripts/build-web.sh` and reload; a frontend-only build cannot install the change. The opponent stays procedural, and there is no in-game body selector. BaseFemale is normalized to the shared 1.9 m height and uses her own Jump/Cast timing; the locomotion, jump, Pulse and fallback behavior described below applies to her as well.

**Human rendered/browser review is pending.** Check her scale, facing and feet, all movement directions, jumps and landing, Pulse success/rejection, reset/tab resume, loading/failure fallback and console errors. See [ADR 0029](../decisions/0029-base-female-player-character.md).

### BaseMale player and animations

Place the authored model at **`assets/BaseMale.glb`** and run `./scripts/build-web.sh`. The build generates a character-only `web/public/assets/characters/base-male.glb` with the rig and all eight clips; the source is unchanged. The player switches from its procedural fallback only after the skinned scene and animation player are ready. Missing sources use the fallback without a model request; load errors retain it with a notice. The opponent stays procedural. The former optional unrigged stock model is no longer selected by the build.

W/S and A/D select forward/backward and left/right strafe from **actual movement**, without turning the character. Idle and locomotion loop with short crossfades. Space seeks the authored Jump limb poses against the simulation flight; exported vertical root animation is removed so jump height is not doubled. Successful Pulse plays a shortened cosmetic Cast release; it does not introduce a cast time or delay damage. Invalid/recharging/out-of-range attempts do not animate a cast. Jump takes priority in flight. Attack remains in the asset for future melee presentation; no new ability/key is added. Reset and tab-resume gaps clear stale playback. The rig replaces carrier bob.

The model has separate outfit parts and a 45-bone FK skeleton, not a facial/IK rig or complete unclothed body. Movement rate is bounded rather than foot-locked, and full-body Cast can slide during movement. Review animation speed, feet and clipping in-browser. With `?debug=1`, `window.arenaDebug.state.character` reports status, spawned mesh count and `animated: true` for both the ready rig and procedural fallback.

**Human rendered/browser review is pending.** Manually check all directions/diagonals, blocked movement, free-look/turning, idle transitions, standing/running jumps, landing/reset/tab resume, Pulse acceptance/rejection, close views, loading/failure fallback and console errors. See [ADR 0021](../decisions/0021-base-male-skeletal-character.md). Historical unrigged-model descriptions below are superseded by this section.

The default public models are stylized procedural humanoids with separate arms/hands, legs/boots, ears, nose, mouth, eyebrows, layered eyes and hair. Player and opponent use different appearance presets. Colors, height/build proportions and hairstyle live in internal presentation data, ready for a later customization UI; no character editor or saved appearance settings exist yet. Procedural shoulder/elbow/hip/knee pivots now animate opposed limbs from actual movement, including backward and lateral steps, with subtle body bob/idle breathing and a tucked-knee jumping pose that blends out on landing. Internal settings expose animation tuning; no animation editor, foot-planting IK or attack clips exist. The optional imported model still takes precedence when loaded; its unrigged limbs remain static, with only shared body motion. Debug `character.animated` is true for procedural limb animation and false for a ready imported model. After a complete rebuild, review front/side/back silhouettes, facial/hair readability, grounded feet, weapon fit, Low/High detail, backward/strafe/diagonal motion, stopping against pillars, idle transitions, standing/running jumps, landing/reset/tab resume and targeting/hover. **Human rendered review is pending.**

Bevy's glTF loader and `gltf_animation` support load the optional local BaseMale player and rig. The build generates an availability manifest; the browser requests the model only when present. Failure retains the procedural humanoid with a visible notice. Source geometry/materials and the saved GLB are preserved; only the generated runtime copy is adapted. Binary redistribution terms remain unconfirmed.
