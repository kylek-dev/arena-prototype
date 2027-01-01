# Architecture

**Human UI review update (2026-11-08):** the user verified and approved all implemented UI/rendered changes, including earlier pending revisions through ADR 0022. This supersedes the historical pending-review statements below. See [review scope and evidence](UI-REVIEW.md); automated checks, hosted CI, performance and asset licensing remain separate.

## Implemented today

[ADR 0033](decisions/0033-quaternius-default-female.md) supersedes the historical
default-off character selection below: the CC0 Quaternius female base plus
offline-retargeted UAL1 clips is the default when its sources are installed.
Only `quaternius-female.glb` ships, with embedded textures and canonical
animation states, using the existing manifest and Bevy controller. Backward
still uses a documented reverse-cycle substitute. Procedural
loading/error fallback and all simulation rules remain unchanged.

[ADR 0034](decisions/0034-dressed-character-and-jump-edges.md) adds source bun
hair and Ranger armor on that same verified skeleton, excludes covered base-body
triangles and appends the included UAL1 `Jump_Start`/`Jump_Land` clips to its
graph. Cosmetic takeoff/flight/landing phases follow rule-owned altitude;
landing cannot lock movement, casts or another jump. Foot discs and the world
target ring are removed; HUD selection feedback remains.

[ADR 0035](decisions/0035-character-startup-budget.md) bounds character PNGs
offline using the existing pinned native image crate and compacts unused/
duplicate glTF data, reducing the dressed model from 57.7 MB to 9.2 MB.
No image-preparation dependency enters the client/simulation. Takeoff/landing
now occupy 0.30/0.80 s. Equipped weapons are temporarily disabled by omitting
their carrier, preserving source files and preferences. Browser hitch
resolution remains unverified; no customization UI is added.

[ADR 0064](decisions/0064-effects-buffs-and-debuffs.md) (proposed) adds effects, buffs and debuffs to the rules. Each `Combatant` carries up to 16 timed auras in a fixed array (`arena_sim::auras`), each naming its spell effect, caster and remaining ticks. Crowd control (stun, incapacitate, fear, silence, root, disarm) gates movement and casting in the tick phases. Damage and healing over time pulse with the combat phase, and movement and damage modifiers scale walking and damage. Auras are part of `state_hash`, snapshots (`FighterState.auras`, protocol 15) and hub deltas. Fourteen test spells exercise every kind of effect.

[ADR 0044](decisions/0044-authoritative-match-server.md) makes the arena rules fair for networked play. `Arena::advance` takes one input slot per actor per tick (the slot index is the actor), and ticks resolve in phases instead of caller order. Every attack is checked against the same state and damage lands together, so simultaneous lethal hits both land and can produce a draw. Facing is now authoritative rule state, rejections name their actor, and `Arena::state_hash` digests the state. `Arena::step` remains as a command-list convenience for scripts and tests; it rejects duplicate commands of a kind. The `arena-protocol` crate defines the versioned postcard wire messages ([protocol](PROTOCOL.md)) with strict bounded decoding and a JSON debug dump. `arena-world` runs one Tokio task per match around a clock-free `Session`, verifies HMAC-signed join tickets, enforces the protocol's ingress limits and exposes health, readiness and Prometheus metrics; a loopback-only `--dev` mode issues tickets. Snapshots mark disconnected fighters, which stand idle (never forfeited) until their player rejoins with the same ticket. `arena-bot` plays matches through simulated latency and cross-checks that all players see the same state. Its first [load baseline](research/match-server-load.md) held about 2,000 concurrent 3v3 bots on one process. ADR 0044 records proposed horizontal per-match scaling. The browser now joins matches (Phase 5a): TypeScript owns the WebSocket, reconnects and stored tickets, while Rust speaks the protocol, renumbers seats so the local player stays actor 0, and renders remote fighters behind the newest snapshot using an adaptive interpolation buffer (`InterpDelay`, 1.25–5.0 ticks, [ADR 0049](decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)), except the player's own fighter, which is predicted from its unacknowledged inputs and eased toward the server's state when they disagree. `Arena` also retains a bounded 6-tick (200 ms) inline target-position history for cast-start geometry validation using server-clamped monotonic `view_tick` without trusting client coordinates ([ADR 0049](decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)). The match UI (Phase 5b) shows disconnected players greyed out, connection and reconnection status, and leave/rejoin controls; human browser review is pending.

[ADR 0045](decisions/0045-front-door-and-playtest-deployment.md) adds the front door for remote playtests. A match starts on a world server when the first ticket for it arrives (tickets carry the team size). The stateless `arena-door` therefore only signs tickets: its `/lobby/` page and `POST /api/matches` hand out one join link per seat. Both services check the page `Origin` and limit each client address (behind a trusted proxy, by `X-Forwarded-For`). `deploy/` packages them as one container image, with a proposed single-machine Compose setup behind Caddy for TLS ([DEPLOYMENT.md](DEPLOYMENT.md)). Since ADR 0046 the door keeps queues, parties and lobbies in memory, so it runs as one instance. With [ADR 0055](decisions/0055-accounts-oauth-login-in-arena-door.md) it also keeps accounts: an `identity` module (`crates/arena-world/src/identity/`) logs players in through WorkOS AuthKit (email and password, emailed codes, Google or GitHub), keeps the minimum in a PostgreSQL database of its own (`identity-db`), and signs the account id into their tickets. Finished matches report a result signed with the ticket key, which the door checks against the seats it issued and keeps in a second database (`matches-db`) for match history ([ADR 0088](decisions/0088-match-results-and-history.md)) and ranked ratings: a pure whole-number Weng-Lin rating (`ranked.rs`) updated in the same transaction, with ranked queues matched by rating ([ADR 0089](decisions/0089-ranked-ratings-tiers-and-queues.md)). Each rewarded match then pays its accounts from a third database (`economy-db`): experience, Marks, Glory and a loot drop rolled by a pure function (`economy.rs`) from a seed and the account's luck, recorded once in an append-only ledger ([ADR 0090](decisions/0090-rewards-and-loot.md)). The world server still trusts only the ticket. The hub ([ADR 0057](decisions/0057-hub-on-the-world-server.md)) is a world on the world server: `arena_sim::Arena` under hub rules (a dynamic roster of up to 40 players and four training enemies, one friendly team, no rounds; each player is sent every other player in the world, mostly as deltas) played through the same tickets, inputs and snapshots as a match, so the page shows the whole HUD there. The door only places players: it picks a world from the instance directory it asks the world server for once a second (`POST /worlds/report`, signed with the ticket key, carrying the block pairs and the placed players), and hands out a `Role::Hub` ticket.

[ADR 0043](decisions/0043-hexagonal-pillars.md) makes pillars hexagons inscribed in their map box. The rules test exact integer hexagon contact and sight lines, and movement pushes a body out to the pillar's surface so it glides along faces it grazes and rounds corners, while a player who runs straight into one stops at it ([ADR 0190](decisions/0190-straight-into-things-stops.md)); the camera, picking, meshes and map editor share the same hexagon. The map format is unchanged.

[ADR 0042](decisions/0042-closed-color-palette.md) makes [`docs/palette.json`](palette.json) the closed color palette. `scripts/palette.mjs` generates CSS variables (and Radix scale overrides), a TypeScript map and the engine-free `arena-palette` crate; the client, the sky painter and the HUD take every color from it, with spell effects as the only exemption. Tests reject other color literals.

[ADR 0193](decisions/0193-hub-stations.md) puts the customizer and the forge behind stations in the hub: `stations.rs` reads `assets/hub/stations.json`, senses which is in reach, faced or under the cursor and publishes it as the snapshot's `station`; `web/src/runtime/stations.ts` opens and closes what each stands for. Its light round the silhouette is `outline.rs`, for any placed model. The rules know a station only as blocks in the town plan.

[ADR 0040](decisions/0040-character-customization-kits.md) replaces the single dressed female with per-body customization kits: one GLB per body holding every hairstyle/outfit piece as a named node and body regions that outfit pieces hide. The browser resolves the saved look into a render spec (visible nodes, material tints/texture variants, morph) that `arena-client/src/appearance.rs` applies; a close-up preview camera serves the Character screen. Presentation only.

[ADR 0036](decisions/0036-universal-strafe-library.md) replaces the forward-jog
left/right substitutes with a standalone Blender-authored universal strafe
library. It targets the common 65-joint skeleton, not the current body/outfit,
and retargets offline into the unchanged graph indices. No QAL race data ships
in that library. New curves carry an MIT notice; Quaternius reference data
retains CC0 provenance. Compatibility checks cover all ten supplied humanoid
targets; browser animation review remains pending.

[ADR 0038](decisions/0038-matched-locomotion-and-jump-transitions.md) re-authors
those strafes as jog-cadence lateral runs (frame-aligned footfalls, speed-matched
planted feet) with a standard-library Python script. The client strafes on
diagonals (with boundary hysteresis), carries step phase across aligned loops, plays the complete
takeoff and skips the planted landing recovery while moving. All of this stays
presentation-only; browser review is pending.

[ADR 0039](decisions/0039-render-warmup-behind-loading-screen.md) holds the
loading screen until the render world settles: a camera sweep and beam draw
behind the overlay, with readiness read from pipeline/GPU-asset state during
extraction and a 15 s cap. The bridge snapshot gains an optional `startup` field.

`arena-headless` supplies a scripted list of commands to `arena-sim`. The simulation contains a deliberately tiny one-dimensional duel: bounded movement, range, damage, cooldown, and match completion. The script prints tick-tagged events. Rules run at a proposed 30 Hz and use integer state. Commands resolve in supplied order; ties are not simultaneous. The test replays the same input twice and compares events and state.

The browser spike adds `arena_sim::arena`: planar movement with integer coordinates, normalized movement limits, wall/pillar collision, range and line-of-sight checks, cooldowns and round completion. `arena-client` presents these rules in a Bevy 3D scene with character-relative movement and a React HTML/CSS HUD. Browser input is sampled before fixed updates; positions interpolate for rendering. See [ADR 0002](decisions/0002-browser-spike.md) and [ADR 0007](decisions/0007-react-combat-ui.md).

`web/input.js` retains deterministic mouse intent and the positional input contract. `web/src/runtime` owns event arbitration, pointer lifecycle, startup and diagnostics. Its physical-key resolver supplies movement and dispatches one-shot domain actions; the old fixed keyboard methods remain only as a tested compatibility API. `bridge` validates read-only engine snapshots and loads WASM; Rust publishes rule-owned health limits and Pulse metadata. Static local entity IDs identify the two practice actors independently of target/focus selection. They are not multiplayer IDs.

Reset intent synchronously notifies input adapters before queuing the one-shot engine reset, so resolver holds, mouse gestures and browser pointer capture cancel together from either keyboard or menu commands. The input router also cancels on observed round completion, engine disappearance or tick rollback; round-completion snapshots bypass HUD throttling. This does not automatically restart a round or change combat rules. Human browser review of this lifecycle correction is pending.

`domain` is framework-independent configuration and deterministic transitions. `state` owns separate immutable engine, interaction and preference stores with narrow React subscriptions. `features` compose shared `ui` primitives; feature editors are public composition entry points, not shared component internals. `ui/Placed` provides viewport layout; `runtime/spell-drag` is the same-page drag adapter. Nothing below the React features imports feature internals. `app` composes loading, practice, frames, bars, spellbook, settings and opt-in diagnostics; no legacy HUD runs in parallel. The canvas is outside React's root.

[ADR 0008](decisions/0008-gameplay-first-ui.md) revises the overlay to gameplay-first focus (`runtime/focus`), a bindable Escape menu, direct whole-frame selection/dragging with a movable editor, hidden absent target/focus, drag-only icon spellbook and canvas discard. `ui/useMovable` shares bounded positioning between HUD elements and the editor window. Radix Themes 3.3.0 supplies styling tokens/components; its themed overlay contains dialog/tooltip portals without owning the canvas. Typing/modal/editing owners suspend gameplay; ordinary HUD focus and the nonmodal spellbook do not.

[ADR 0009](decisions/0009-pointer-spell-placement.md) replaces native HTML spell dragging with a captured-pointer controller, shared 64px icon/track sizing, ghost/target feedback and a visible unlock action for saved locked profiles. Armed presses defer focus recovery; only threshold-crossing gestures become assignment drags. No simulation or positional engine ABI changed.

Node tests exercise legacy input directly; Vitest exercises domain modules and production DOM/runtime adapters without a browser or WASM. Rust tests exercise rules and presentation contracts. See [ADR 0004](decisions/0004-unit-first-validation.md) and [frontend boundaries](FRONTEND.md). Rendered integration remains manual.

[ADR 0010](decisions/0010-unit-tag-frame-interactions.md) unifies live frame clicks through unit tags: left-click targets, right-click focuses, including the player. The local bridge appends self-selection at input index 13 and publishes `selectedPlayer`; existing indices remain unchanged. Missing future opponent/team slots resolve to nothing. Self-targeted attacks remain invalid under simulation rules.

[ADR 0023](decisions/0023-world-model-focus.md) extended right-click to world models. One-shot coordinates append at input indices 15–16; Rust uses rendered-unit/pillar picking shared with left-click targeting and returns a local tag through optional `onInteractUnit`. Since [ADR 0146](decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md) that right-click (and a nameplate's) is the page's interact action: an enemy is targeted and attacked, a friend targeted; focus is in the unit menu, the keybindings and the arena frames. Misses do nothing and drags/chords do not interact. Nameplates remain usable through pillars. ADR 0146 also adds input index 25, a buff the player cancels, carried to the server as `InputFrame.cancel_aura` (protocol 50).

[ADR 0030](decisions/0030-stylized-surface-textures.md) textures procedural geometry. Prepared CC0 hand-painted tiling PNGs (built offline by `crates/arena-textures`, never a client dependency) are attached to arena materials after load with client-generated mips, on world-anchored box UVs that leave collision transforms unchanged. Character parts use original painted-light textures generated at startup. Flat colours remain the loading/failure fallback. Human rendered review is pending.

[ADR 0176](decisions/0176-compressed-textures.md): the web build puts a GPU-compressed copy (BC7, BC5 or BC4 in KTX2, with mips) beside every model and surface texture, and the client's asset reader (`gpu_textures.rs`) serves it under the image's own name where the card reads it, else the image itself. A large one comes at half its size and gets its largest level later (`sharpen.rs`, [ADR 0223](decisions/0223-large-textures-in-two-parts.md)). A picture whose name ends in `-cube` is six faces of a cube and becomes a cube texture; the hub's mountains (`peaks.rs`, [ADR 0224](decisions/0224-peaks-above-a-sea-of-fog.md)) are the first.

[ADR 0029](decisions/0029-base-female-player-character.md) makes BaseFemale the preferred player model, then BaseMale, then the procedural fallback. Rigged players are currently disabled by default (opt in with `ARENA_RIGGED_CHARACTER=1` at build time), so the player is procedural. The build writes only the chosen model and names it in the manifest; per-model client profiles hold the runtime path, rest-bound normalization and authored Jump/Cast segments. Rules and the opponent are unchanged. Human browser review is pending.

The optional BaseMale glTF character is a presentation child of the existing player entity, normalized to the arena scale. A generated asset manifest lets builds without the local source use the procedural fallback without fetching a missing model. Loading state is exposed through the existing debug snapshot; collision and game rules do not depend on model geometry. See [asset provenance](../assets/README.md).

[ADR 0028](decisions/0028-rounded-procedural-motion.md) refines procedural bodies with overlapping ellipsoid limbs/joints and hands with thumbs. Chest/head pivots add directional lean, counter-motion and breathing; outward-only lateral hip steps replace leg-crossing strafes. Simulation, authored BaseMale animation and mesh-quality caching are unchanged. Human rendered review of this refinement is pending.

[ADR 0015](decisions/0015-procedural-humanoids.md) replaces capsule placeholders with procedural humanoids. Internal appearance data separates skin/hair/eye colors, clothing, proportions and hairstyle from simulation identity; customization UI/persistence and skeletal animation remain deferred. The player humanoid is also the optional model's loading/error fallback. Human rendered review is pending.

[ADR 0016](decisions/0016-procedural-locomotion.md) adds presentation-only procedural locomotion through shoulder/elbow/hip/knee transform pivots. Interpolated displacement drives local-direction gait and rule-owned height drives the airborne pose. A shared carrier keeps body bob and cosmetic weapons together without moving ground markers or gameplay bounds. Internal settings keep animation tuning separate from appearance and rules. The optional unrigged model receives only carrier motion, not limb animation. Human rendered review is pending.

[ADR 0021](decisions/0021-base-male-skeletal-character.md) supersedes the unrigged optional player with the local Blender-authored BaseMale skeleton and eight clips. A build adapter isolates its scene, strips authoring metadata and removes authored Jump root translation. A Bevy 0.20.1 animation graph selects locomotion from actual local displacement, seeks jump limb poses against rule-owned flight and plays a cosmetic Cast release on successful Pulse cooldown edges. No cast-time/damage or movement rules change; Attack is retained but has no new ability/binding. Authored models do not receive duplicate procedural bob. The opponent and absent/loading/error fallback stay procedural. Human browser review is pending.

[ADR 0025](decisions/0025-team-practice-rosters.md) adds local 1v1/2v2/3v3 practice rosters, left-side team frames excluding self, team-safe damage and whole-team elimination. Actor indices alternate sides; optional roster/selection snapshot fields and appended input fields preserve the legacy two-actor fallback. Nameplates, picking, target/focus and outgoing text resolve every active actor. Human rendered review is pending. This supersedes the earlier two-actor/no-teammate descriptions above and below.

[ADR 0194](decisions/0194-a-proving-ground-in-the-browser.md) adds the Proving Ground, a testing zone that runs in the browser like practice. Its switches (no cooldowns, set health, teleport) work only on an arena made by `Arena::testing_zone`, which the world server never makes. `crates/arena-client/src/proving` holds its units, floor and overlays; `Arena::preview` says where a cast would land and whom it would reach, by the rules' own functions.

Durable replay files and interrupts are not implemented. A world server now validates networked play ([ADR 0044](decisions/0044-authoritative-match-server.md)); the browser joins it through development links, pending human review. The public simulation API is provisional.

[ADR 0022](decisions/0022-world-health-nameplates.md) adds health-only world nameplates for non-player units. Optional normalized projections publish after camera/transform updates and feed a separate render-rate frontend store, independent of ordinary HUD throttling. Bars reuse unit-tag target/focus commands; profile settings and remappable friendly/enemy toggles control visibility. Nameplates remain visible/clickable through pillars; world-hover occlusion and combat line of sight remain unchanged. The current scene has no teammates. The through-pillar correction follows the earlier UI approval and awaits human rendered review.

The first two test weapons, worn on the back, are removed ([ADR 0192](decisions/0192-one-home-for-each-thing.md)); a class's weapon comes from its data.

[ADR 0019](decisions/0019-weapon-lighting-and-visibility.md) fixes missing visibility on weapon mounts (previously allowing both cached weapons to appear), adds descendant-level visibility regressions, and introduces optional thresholded HDR bloom. After user review found the initial HDR version too dark and without a body halo, the revision restores brighter lighting, sets explicit exposure/Reinhard mapping, raises crystal emission above the bloom threshold and adds camera-facing soft halos/animated sparks directly to the staff. Settings → Graphics saves the bloom toggle through an appended presentation callback field; local effects remain active independently. Human rendered review of this correction is pending.

[ADR 0020](decisions/0020-temporary-live-lighting-panel.md) adds a temporary movable nonmodal lighting panel with ten session-only sliders. A separate optional presentation callback updates background, tagged arena lights, camera exposure and existing bloom in place, after ordinary graphics preferences; combat input/rules and assets are unchanged. The user's manually tuned EV100 10.0 is preserved as the starting exposure. Human browser review remains pending.

The 2026-11-08 extension appends color grading, tagged light colors/directions and tone mapping to that callback (29 numeric fields total), preserving older ten-field shells and neutral starting grading. Visual grouping is independent of callback order. Updates remain presentation-only; camera/actor transforms, materials, HUD colors and simulation are unchanged. Human rendered review remains pending.

[ADR 0011](decisions/0011-unit-tooltips.md) adds a shared anchored unit tooltip for frame and world hover. A separate optional `readHover` shell callback supplies canvas coordinates; Rust presentation picking publishes a read-only `hoveredUnit` tag without changing the command ABI or simulation. The tooltip reuses `TooltipCard` and `Placed`, with a persisted bottom-right default and editable layout preview.

## Where things are in the client

`crates/arena-client/src`, for finding the file a task needs ([ADR 0214](decisions/0214-the-client-split-by-topic.md)). A module's own header says more; its tests are in the folder of its name.

| Topic | Files |
|---|---|
| Start, plugins, resources | `lib.rs` |
| Which system runs when | `systems.rs` |
| The round on screen, its ticks, events and messages to the player | `practice.rs`, `practice/` |
| Input, ground aiming | `controls.rs`, `controls/`, `aiming.rs` |
| Targets and unit tags | `targeting.rs` |
| Camera | `orbit.rs` (where it is), `camera.rs` (its boom), `camera_shake.rs`, `field_of_view.rs` |
| Fighters: where each is drawn | `fighters.rs` |
| First bodies, lights and camera | `scene_setup.rs` |
| The map in play and its art | `active_map.rs`, `map_package.rs`, `venue.rs`, `arena_scene/` |
| What the page is told | `publish.rs`, `publish/spells.rs` (action bar), `publish/units.rs` (casts, auras, resources) |
| Calls to and from the page | `platform/browser.rs`; `platform/native.rs` for tests, stills and labs |
| Matches and hub worlds | `network.rs`, `network/`: `receive` (each frame), `events`, `sending`, `seats` (numbering), `hub_world`, `view`, `page` |
| Characters | `character.rs`, `appearance.rs`, `character_animation.rs`, `stances.rs`, `swing_clip.rs`, `leap.rs` |
| Weapons and armor on a body | `held_weapon.rs`, `weapon_hold.rs`, `staff_carry.rs`, `worn_gear.rs` |
| Infusions | `weapon_glow.rs`, `weapon_glow/`: `dress` (put on), `part` (the blade measured), `motion` (trail, shed, light), a folder an infusion |
| Spell looks | `spell_vfx.rs`, `spell_vfx/`: `events` (what starts an effect), `effects` (what is kept), `drawing` (the frame's systems), `frame_build` (their geometry), `registry` and `fx_data` (`visuals.toml`) |
| Particles, ribbons, sheets | `spell_vfx/fx.rs`, `spell_vfx/fx/`: `write` (vertices), `layers` (textures) |
| VFX lab | `vfx_lab.rs`, `vfx_lab/`: `seat` (the round), `framing` (its camera), `native`, `film`, `bench` |
| Hub, Proving Ground, sound | `hub.rs`, `stations.rs`, `proving/`, `audio/` |

## Intended boundaries

[ADR 0027](decisions/0027-browser-focus-frame-pacing.md) makes WASM Winit updates continuous independently of canvas focus, preserving native low-power defaults and existing input/visibility cancellation. A separate engine-publication interval series distinguishes actual app update cadence from the browser rAF counter; neither is GPU-presented FPS. This follows a measured 239.8 browser callbacks/s versus 72.6 engine updates/s that returned to 240.2 engine updates/s after a canvas focus cycle. The exact upstream focus-event sequence remains unisolated; subjective human review of the correction is pending.

[ADR 0026](decisions/0026-frame-timing-overlay.md) isolates compact debug performance diagnostics from engine snapshot delivery. A bounded browser-interval ring feeds a four-Hz store only while the overlay is visible; the large JSON snapshot mounts/subscribes only on explicit expansion. Hidden/not-ready gaps are excluded and runtime cleanup stops the sampling loop. These are browser frame intervals, not GPU timings or a measured performance claim.

[ADR 0024](decisions/0024-outgoing-combat-text.md) adds presentation-only outgoing combat numbers from attributed successful events, never inferred health differences. A bounded queue excludes other sources and the local recipient, then publishes render-rate overhead projections through the existing scene store. Signed amounts support healing presentation; only damage is implemented in the simulation. Nameplate toggles/settings also announce enabled/disabled in yellow alongside independent red cast errors. Human rendered review is pending.

[ADR 0014](decisions/0014-camera-collision.md) adds presentation-only orbit-camera collision against bounds attached to static map boxes. Eye contact retracts the camera, while a padded eye-motion sweep slides along surfaces and prevents tunneling; distant pillars may obscure the player without forcing zoom-in. Floor constraints prevent below-map views, and eased recovery restores the separate requested zoom. No simulation or input ABI changes are involved. Human browser review of the contact-only revision is pending.

[ADR 0013](decisions/0013-momentum-jumping.md) adds simulation-owned momentum jumping: integer height/gravity, carried takeoff displacement, no air steering or double-jump, and the existing planar collision/combat footprint. The client interpolates height; remappable Space appends a one-shot intent at input index 14. Human browser review is pending.

[ADR 0133](decisions/0133-camera-shake.md) adds camera shake for heavy spells in the render world alone: the extracted copy of the camera moves, so aiming, picking, nameplates and collision keep reading the still one. A player setting scales it, off by default under reduced motion. Human rendered review is pending.

[ADR 0135](decisions/0135-game-audio.md) adds spell sounds. `assets/data/sounds.toml` is the data; `crates/arena-client/src/audio/mixer.rs` decides what plays from what the player is shown (never a unit hidden from it) and knows nothing of a browser; `web/src/runtime/audio.ts` carries out its commands with the Web Audio API. The sound files are private, beside the repository (`$PITBORN_PRIVATE_ASSETS`, by default `../pitborn-assets`), and `scripts/audio/pack_sounds.py` packs them into a local build; without them, and in CI, the game is silent. The hub's wind, water, fires and footsteps ([ADR 0199](decisions/0199-hub-ambience-and-footsteps.md)) are decided by `crates/arena-client/src/audio/ambience.rs` from `assets/data/ambience.toml` and played by `web/src/runtime/ambience.ts`, apart from the spells'. An arena map with a scene has its weather there too (`audio/ambience/arena.rs`). Human listening is pending. [ADR 0197](decisions/0197-interface-sounds.md) adds the interface's sounds, which are the page's alone: `assets/data/ui-sounds.json` is the data, `web/src/runtime/ui-sounds.ts` plays them (`playUi`) through the same AudioContext, and `ui-sound-controls.ts` and `ui-sound-events.ts` decide when.

[ADR 0136](decisions/0136-the-tear.md) draws ground anchors with a shader of their own (`anchor_markers.rs`, `rift.wesl`), following them in the state from frame to frame: their opening, flaring and going are presentation only.

[ADR 0012](decisions/0012-graphics-quality.md) adds device-local Off/4× MSAA and Low/High procedural detail through a separate optional graphics callback. Preferences apply only to presentation and persist independently of HUD profiles; simulation and combat input ordering are unchanged.

```mermaid
flowchart LR
    B[Browser input and renderer] -->|intent with sequence numbers| S[Server session and validation]
    S --> R[Shared rules crate]
    R -->|events and snapshots| S
    S -->|authoritative snapshots| B
    H[Headless scenarios and bots] --> R
    S -->|completed match record| D[Future persistence]
```

Headless and local browser adapters use the shared rules today; the server boundaries remain planned. The server will derive actor identity from an authenticated session. Never accept arbitrary actor IDs, damage, health or client-authored coordinates as authority. Add per-tick command budgets and length/rate limits at ingress. Decide fair command ordering explicitly before competitive play; a stable actor order alone could create bias.

Keep simulation time separate from rendering and transport. Browser prediction may reuse rules but does not decide outcomes. Snapshot interpolation and future reconciliation must expose correction metrics. Version replay content, rules and protocol so results remain explainable after balance changes.

A future development bridge should expose structured state and command injection for browser automation and screenshots. Keep debug capabilities out of public competitive sessions. Do not require editor interaction or an external AI service to run tests.

Model-focus review update (2026-11-08): the user approved the completed ADR 0023 change. Its pending human-review statement above is superseded; see [review record](ui-review/2026-11.md#subsequent-changes).

[ADR 0031](decisions/0031-colosseum-venue-and-larger-arena.md) triples the arena and pillar layout, raises movement to 7.2 m/s and adds presentation-only venue geometry (`venue.rs`: one pure box list for pit wall, textured stands, outer building, gates and 48 m pillars), painted heraldic banners and pennants (`heraldry.rs`) and an offline-painted 6×1024² cubemap sky loaded by `sky.rs`. The orbit camera now takes an unobstructed boom position directly, so it cannot wedge in concave venue corners. Every unit spawns facing the opposing team. Rules remain integer and graphics-free. Human rendered review is pending.

[ADR 0037](decisions/0037-map-files-and-browser-map-editor.md) moves the layout into `assets/maps/*.json`, the single source for the rules (`arena_sim::map::Layout`, integer mm, gameplay validation) and the venue (`arena-map`: parsing and presentation checks; the WASM embeds the default map). The browser editor sends revisions through `readMap`/`onMapStatus`; Rust validates each one, applies valid maps live (`Arena::relayout` keeps the round when every fighter stays walkable) and reports problems. A Vite plugin for dev/preview only saves files from loopback, same-origin JSON requests. Human browser review is pending.

[ADR 0201](decisions/0201-one-map-at-a-time.md): one arena map is in memory at a time. `assets/data/maps.json` lists the maps and whether players can get them; `arena-map` (`builtin.rs`) embeds each file and names it by its hash, which is what `Welcome.map` carries. In the client, `map_package.rs` owns everything only a map draws (the venue's entities, materials and textures, its props, the day sky): it loads the package when a match, practice or the character maker needs one, frees it for the hub and the launcher, and destroys its textures itself on WebGPU, where dropping them frees nothing. `startup.rs` warms each map behind the page's `ArenaCover`, and the server starts the match when every player has said `Loaded`. A map with `walls` is drawn by `venue/shell.rs` in plain grey instead of the Colosseum's stands ([ADR 0203](decisions/0203-drowned-cathedral-layout.md)).

[ADR 0235](decisions/0235-walls-ledges-and-swinging-gates.md): a map file may list `blocks`, long walls that hide what is behind them or low blocks that players jump onto, and `rounds`, low round stones, and a room may have a gate whose two leaves swing into it as the round begins (`arena_scene/gates.rs`, drawn by a scene's model with the role `leaf` where it has one); while it is shut the rules hold the players behind it out of the leaves' way (`Room::held_back`). Human review of the first map with them, the Candle Crypt, is pending.

[ADR 0032](decisions/0032-starting-rooms-camera-and-weapon-fit.md) adds walkable starting rooms behind gateways to the rules (overlapping walkable rectangles; walls block sight), carves them into the venue, limits camera occlusion to pillars, retracts the boom for obstacles beside the player, hides the player model when the camera is inside it, and fits back weapons flush per body. Human rendered review is pending.
