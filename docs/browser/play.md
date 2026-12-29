# Browser: build and play

## Build and play

The currently targeted unit has a light orbiting its team/opponent frame and its world nameplate (2026-11-28; it replaced a pale-gold border), and a target marker on the ground beneath it. Focus alone does not highlight it; clearing/changing target removes/moves the border. Nameplates read selection from the render-rate scene snapshot. Human rendered review of this selection highlight is pending.

Nameplates now include the unit's name in small, plain text just above the bar, aligned to its left edge. Long names truncate to the bar width; targeting/focus, health updates and visibility settings are unchanged. Human rendered review of the label placement is pending.

**New practice modes (human rendered review pending):** The launcher's **P** Play window → **Practice mode** selects 1v1, 2v2 or 3v3 and starts a fresh round (this replaced Escape → Practice mode on 2026-11-25). R and **Reset practice** keep the selected mode; reload defaults to 1v1. Team frames appear on the left and exclude yourself (0/1/2 teammates); opponents appear on the right (1/2/3). All other units are stationary and do not attack. Left-click targets and right-click focuses every frame/model/nameplate (since 2026-12-21, [ADR 0146](../decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md): a right-click on a model or nameplate interacts instead, see item 99; frames are unchanged); Tab cycles living enemies. Pulse rejects friendly targets, and the round ends only when every enemy is defeated. Layout editing includes a separately movable/saved team group. Existing positions are preserved. Rebuild WASM and frontend together. This supersedes historical single-opponent/no-teammate notes below; it does not implement multiplayer. See [ADR 0025](../decisions/0025-team-practice-rosters.md) for the manual checklist.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.122 --locked
npm ci
./scripts/build-web.sh
npm run serve
```

Open http://127.0.0.1:8000. The build compiles the engine twice, for WebGPU and for WebGL2; the page loads the WebGPU build when the browser offers a WebGPU adapter and WebGL2 otherwise. Add `?renderer=webgl2` or `?renderer=webgpu` to the URL to force one; the browser console logs `Pitborn renderer: …`. See [ADR 0067](../decisions/0067-webgpu-browser-build.md). Rust generates `web/public/pkg` and `web/public/assets`; Vite copies them with the React overlay to `dist/`. All output is ignored. Publish the entire `dist/` directory, not `web/`. URLs remain relative for subpath hosting. Use HTTPS, Brotli/gzip and `application/wasm`. A simple alternative is `python3 -m http.server 8000 --directory dist --bind 127.0.0.1` (no compression).

After one complete build, `npm run dev` provides frontend hot reload using the existing engine. `npm run build` rebuilds only TypeScript/CSS and copies existing engine assets; it cannot make a fresh checkout playable without the complete build. [Frontend boundaries and behavior](../FRONTEND.md) documents ownership, profiles and input modes.

### A build in seconds, for trying a change

```sh
scripts/build-quick.sh          # WebGPU engine, art and page: about 11 to 14 s after a change in the client
scripts/build-quick.sh --both   # the WebGL2 engine as well
scripts/build-quick.sh --ui     # the page alone: about 2 s
```

It compiles only what changed, optimizes nothing across crates (`[profile.quick]`) and links the art into `dist/` instead of copying it. `scripts/check-static-assets.py` refuses to ship it; `scripts/build-web.sh` makes the real build.

### Data and shaders without a build

With a quick engine, the game on `npm run dev` takes data files and shaders as they are saved, in the hub and in a match ([ADR 0210](../decisions/0210-saved-data-without-a-build.md)). The Cargo feature behind it, `live-data`, is for development only and is never in the shipped build.

- **At once:** `assets/data/visuals/` (weapons' `back`, glows, spell looks), `assets/data/weapon_holds.toml`, `assets/lighting.json`, `assets/hub/look.json` and nearly every shader.
- **After a page reload:** the other data files of the client: sounds, ambience, animation, shadows, culling, loading, the testing zone, the hub's buildings, models and stations, and the arenas' `scene.json`. The page checks the file when it is saved and says so.
- **Still a build:** Rust, three shaders the ADR names, and everything the rules read (`combat.toml`, the class files, the maps, `town.json`), which the world server needs too.

A note in the lower left corner says which file is shown and how long after its save, or what is wrong with it; a bad file changes nothing. `?live=0` turns all of it off, and shows the data the engine was built with.

### Rust without a reload

```sh
scripts/live-code.sh            # the page at http://127.0.0.1:8000, WebGPU; Ctrl+C ends it
scripts/live-code.sh --webgl2   # the same with the WebGL2 engine
scripts/live-code.sh --no-page  # beside a dev server that already runs in this checkout
```

The page then takes a saved Rust file in about 5 s while the match goes on, together with the data and shaders above ([ADR 0216](../decisions/0216-rust-code-taken-while-the-game-runs.md)). The first start takes some minutes, later ones about 80 s, and it holds 7 to 8 GB of memory while it runs. A new checkout needs its art first: run `scripts/build-quick.sh` once.

The note in the lower left corner says what became of a change:

- **"running 4.8 s after it was saved":** it is in the game.
- **A file, a line and an error:** it does not compile; the game goes on with the code it had.
- **"reload the page to take it", with the line and the reason:** a running game cannot take it, such as a new field in a struct, a new system or a changed query. Reload; no build is needed.
- **"the world server needs a build":** the change is in the rules. The page has it, the server does not, so only practice matches show it.
- **"building the game anew":** the change was in the functions shared with the page, or in a `Cargo.toml`. Wait about 80 s and reload.

`?live=0` loads the ordinary engine again. A long session costs memory (see the ADR); a reload frees it. `scripts/live-code.sh` fetches its tool, dx, once into `~/.local/share/pitborn/live-code`, and builds in `target/live-code` (5 to 7 GB). To be rid of it, delete both.

Controls:

- **WASD:** move relative to character facing. W/S move forward/backward; A/D strafe left/right. Movement never turns the character.
- **NumLock (or `):** toggle autorun forward (remappable in Settings → Keybindings → movement). Strafing and jumping keep it running; pressing forward/back, walking with both mouse buttons, or the autorun key again stops it, as do menus, focus loss and reset. Single-button clicks and drags (look, turn, target, focus) keep it running. Existing custom NumLock/` bindings are preserved.
- **Space:** jump, carrying takeoff momentum until landing (remappable in Settings → Keybindings → movement). No air steering, double-jump, or automatic repeat while held. Walls/pillars still block movement; jumping does not avoid attacks or bypass cover. Existing custom Space bindings are preserved.
- **Left-drag:** orbit the camera only. Character facing and movement direction remain independent of the camera, including after release or stopping and restarting movement.
- **Right-drag:** orbit the camera and turn the character to face that direction.
- **Ordinary right-click on a character model:** focus that character without changing target (superseded 2026-12-21 by [ADR 0146](../decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md): it interacts, see item 99). Empty space leaves focus unchanged. Both model buttons use nearest rendered-character picking and respect pillars; nameplate buttons remain usable through pillars. Rebuild WASM and frontend together. Human rendered review of model right-click focus is pending.
- **Left + right held:** walk forward while steering and turning with the camera.
- **Wheel:** zoom from 22 m down to 1.5 m, then one more step snaps into first person at eye level (your character is hidden; zoom out to return). The orbit pivot rises from chest to eye height inside 6 m. Dragging can raise the camera to just short of directly overhead (and as far below), so it can pass up and over the character. Rebuild the complete client for these camera changes. **Tab or ordinary left-click:** select. **Escape:** stops your current cast first; when you are not casting it closes the top panel, then opens the game menu (binding capture and text fields keep Escape). **Stop casting** is also a rebindable action (unbound by default) in the keybindings panel. Rebuild WASM and frontend together (`./scripts/build-web.sh`): the stop travels in a new input field the engine must read. **Shift+Escape:** clear target.
- **1 / Pulse:** attack. **R / Reset:** restart.
- **F:** set focus from selected target. **O:** settings. **P:** spellbook. Bind clear/target focus and other interface commands in Settings.
- **V:** toggle enemy nameplates. **Shift+V:** toggle friendly nameplates. Both are remappable in Settings → Keybindings. Existing custom uses of these keys are preserved.

Reset (keyboard or menu), round completion and an engine tick rollback now release mouse capture and restore the cursor together with clearing held movement/steering. Release and press a mouse button again to begin a new gesture. Late pointer-lock grants after cancellation are released, too. Human browser review of this lifecycle fix is pending: finish/reset while right-dragging or holding both buttons, with pointer lock allowed/denied, and verify visible cursor, no stale movement and clean steering after a fresh press.

World nameplates are compact health-only bars floating above other characters (red for enemies, green for friends). Left-click a bar to target; right-click to focus (since 2026-12-21, [ADR 0146](../decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md): right-click interacts and Shift+right-click opens the menu, see item 99). They follow rendered movement/camera motion, remain visible and clickable through pillars, hide offscreen/behind the camera, and never appear above your own character. **Settings → Nameplates** independently enables friendly/enemy bars, saved with the interface profile. The practice scene has one enemy and no teammates. Rebuild the complete client to install engine projections; older engine builds show no plates. The through-pillar correction follows the earlier UI approval and awaits human rendered review; world-hover occlusion and combat line-of-sight rules are unchanged.

Successful outgoing damage now floats above the recipient in gold, rising/fading over 1.2 seconds. Healing text supports green `+amount` numbers, but there is no healing ability yet. Other people's contributions and all numbers above your own character are excluded. Text is independent of target selection and nameplate visibility, passes pointer input through, and clears on reset. V/Shift+V and Settings nameplate changes show yellow **Enemy/Friendly nameplates enabled/disabled** notices for 2.5 seconds in the same top-center area as red cast errors. Rebuild the complete client; human rendered review of these additions is pending. See [ADR 0024](../decisions/0024-outgoing-combat-text.md) for the manual checklist and verification.

The camera automatically pulls in before hitting the floor, pit walls, stands, room walls or pillars, and your own character is hidden while the camera is inside it
(including their bases/caps). Continue orbiting to move along/around obstructions;
when the view clears, it smoothly returns to your chosen wheel zoom. Collision may
bring it closer than the normal wheel minimum without changing that preference.
Only camera contact triggers pillar collision: a distant pillar may sit between
the camera and character without forcing zoom-in. Camera movement slides against
either side of a pillar rather than passing through it; orbit around/over it to
reach the other side.
The pitch range includes low angles; floor collision keeps the eye above the map.
**Human rendered review of camera collision is pending.** Rebuild the complete
client with `./scripts/build-web.sh`; a frontend-only rebuild cannot add this change.

Single-button presses leave the cursor and look/turn modes unchanged until cumulative movement reaches 4 pixels; ordinary left/right clicks do not request pointer lock or flash its browser notice. Crossing that drag threshold, or holding both buttons to walk, hides and locks the cursor. Releasing one button stops mouse-driven walking and keeps the remaining button’s look/turn mode; releasing both restores the cursor. Drags and button chords never count as targeting clicks. Lost pointer lock, focus loss, and tab hiding cancel held mouse movement. If a browser denies pointer lock, the cursor is hidden over the canvas and dragging works within the page.
**Unit frame effects (2026-11-28, human rendered review pending):** health, resource and cast bars sit in a recessed track, with a small flickering spark on each partly filled bar's leading edge. A heal grows the health with a pale wave; health just lost glows on in gold and ember behind the bar, then drains away. At 25% health or less a living unit's bar turns ember and pulses. The targeted team or opponent frame shows a light orbiting its edge (never the player, target or focus frame). When a cast ends, its bar shows how, once: **completed** flashes gold with a flare and fades out, **cancelled** (stopped, moved, out of range or sight, target or caster down) greys and drains back, and **interrupted** (an interrupt or lockout) flashes, shakes and holds ember and hatched. The endings come from the engine's authoritative cast events (`castEnds` in the HUD snapshot), so rebuild the complete client. Nameplates share all of this at their size: the gradient health and cast fills with sand grain, the spark, heal wave, hit trail, low-health pulse, the orbiting light on the targeted plate, and the three cast endings (a lockout's **Locked** label waits until the interrupt has played). With reduced motion requested, the spark, pulse and orbit stop moving. Mockups: the unit frame FX canvas, board E.

**Unit frame art (2026-11-28, human rendered review pending):** unit frames wear a painted black-stone and gold frame (provenance in `assets/README.md`): the name in its plaque, health and resource bars inside its two troughs, a round socket that glows teal for you and friends and ember for foes and shows **Locked out**, **Disconnected** or **Not in this match**, and the cast bar hung under the health trough. Player and party frames show it as painted (socket on the left); target, focus and opponent frames mirror it, their bars still filling from the left and draining right to left. Every unit frame is the same size, 272 px wide (each frame's layout scale and the interface scale apply on top). The bars keep their own recessed, gradient style and sit on top of the art, each sized to its painted trough. Hovering lights the art's outline; the targeted team or opponent frame glows gold, breathing. The layout editor's background slider now applies to action bars only. Each frame's portrait can be hidden in the layout editor (**Show portrait**, on by default): the frame then draws without the round socket, narrower, with any status beside the name. Check the art at 1×/2× scale and 800×600, the mirrored frames' bars and numbers, long names in the plaque, and where the portrait's ring meets the frame.

**Cast bar art (2026-11-28, human rendered review pending):** every cast bar (in unit frames, the separate player cast bar and on nameplates) wears a stone-and-gold frame drawn as a 9-slice border image, so its gold ends keep their shape at any length; the fill, spark, label and the three cast endings sit in its dark trough. Heights: 29 px in frames, 34 px for the player's own bar (336 px wide), 19 px on nameplates. Check the ends at 1× and 2× scale and the nameplate label's fit.

**Obsidian interface (2026-11-28, human rendered review pending):** the interface's neutrals are obsidian (near-black glass with a faint violet sheen, the palette's obsidian family) instead of the blue-black night colours, and its accent is gold instead of blue (Radix's gray and gold scales are drawn from the palette; the 3D scene keeps its colours). Windows, dialogs and menus are dark glass: a gradient lit from the top; windows and dialogs also wear a stone frame with gold corner ornaments, drawn as a 9-slice so the corners keep their shape at any size. Check menus, the settings dialog, the Play/Friends/Hub windows, the layout editor window, focus rings and selected tabs, and that the frame's corners stay crisp at 60% and 160% interface scale.

**Interface scale (2026-11-28, human rendered review pending):** **Settings → General** has an **Interface scale** slider, 60–160%, 100% by default. It multiplies every HUD frame's own scale (unit frames, action bars, the cast bar, chat, the launcher and the unit tooltip) without changing it, and nameplates, the spell drag preview, the dock windows (Play, Friends, Hub) and Radix windows, menus and tooltips follow it. Other fixed-size panels keep their size. Check 60% and 160% at 1280×720 and 1920×1080: frames stay on screen, the attached chat still meets the launcher, and menus open beside their buttons.

**Target marker (2026-11-28, human rendered review pending):** the target stands inside four glowing corner brackets on the floor, which turn slowly and breathe, and close in quickly from wider when the target changes. They are ember for an enemy and teal for yourself or a friend (the palette's team colours), stay on the floor while the target jumps, and vanish with no target. Unlit, so they read in shadow; check they stay clear of the floor (no flicker) and are not lost on sand.

All live unit frames (player, target, focus and opponents) support left-click to target their represented unit and right-click to focus it. Player self-targeting is supported, but Pulse cannot attack the player. Layout mode instead selects/drags sample frames. Unit tags reserve Opponent1–3 and Team1–3; only one opponent and no teammates exist today. Rebuild the complete client for the appended self-selection bridge field. Human browser review of these interactions is pending.

Mouse gestures hide and lock the cursor. Releasing one button stops mouse-driven walking and keeps the remaining button’s look/turn mode; releasing both restores the cursor. Drags and button chords never count as targeting clicks. Lost pointer lock, focus loss, and tab hiding cancel held mouse movement. If a browser denies pointer lock, the cursor is hidden over the canvas and dragging works within the page.

Canvas focus is reclaimed after ordinary HUD interaction; gameplay also routes while a non-keyboard-owning HUD control briefly has focus. Text fields, binding capture, quick bind and layout editing own/suspend keyboard input and clear holds; plain HUD clicks and windows, the game menu and Settings included, do not ([ADR 0166](../decisions/0166-windows-leave-the-keys-with-the-game.md)). Window focus loss, hiding and unexpected pointer-lock loss still cancel input. Shift+Tab explicitly opts into UI navigation without automatic focus reclamation when it is unbound, while the menu key is unbound, or while the game loads (by default it is bound to the previous target, [ADR 0062](../decisions/0062-tab-targeting-cone.md)); clicking in the page or explicitly refocusing the canvas resumes gameplay routing.

Escape opens the game menu instead of a top-right toolbar. Its `menu` action is remappable in Settings alongside movement, targeting, reset, focus, slots and UI toggles. Physical unmodified and Shift chords are supported, and so are the middle and side mouse buttons and the wheel turned up or down (2026-12-15; the left and right buttons stay with clicking and the camera); Ctrl/Alt/Meta/function keys remain reserved; Shift+Tab can be bound (default: previous target in the cone, ADR 0062). Escape cancels captures except when assigning the menu action; use Cancel to leave that capture. Old default Escape-clear bindings migrate to the menu and Shift+Escape-clear; custom Escape uses and saved locks are preserved. Printed labels may differ on non-US layouts. Mobile controls are not implemented.

Spellbook contains only Pulse as an action-slot-sized draggable icon; tooltips show rule-owned metadata. New/default profiles start unlocked without a warning banner. Catalog drag copies; slot-to-slot drags move/swap; Shift-drag copies. Drop a slotted spell on the canvas to remove its assignment while retaining slot/bindings. Catalog-to-canvas and cancelled/invalid drops do nothing. Assignment is deliberately drag-only per user request: no dropdown or alternative placement/removal forms. Lock/unlock in Settings → Action bars; saved locks are preserved. Click/key activation shares assignments and authoritative cooldowns; dragging never casts. Unavailable actions explain why without submitting an attack; Rust validates submitted intents.

Quick bind edits a hovered/focused slot's primary key, offers Unbind, and exits with Escape/Done. Settings edits both entries with explicit Replace/Cancel for conflicts. Target/focus hide when absent. Layout editing always shows labelled sample frames, including hidden/absent units. Click a frame/bar to select it and drag its whole body (or use arrows): no frame dropdown, X/Y sliders or frame drag bars. Move the editor window by its title; adjust selected visibility/scale/lock and reset selected/all; Done/Escape exits. Assignment/position locks are independent. Limits remain four bars, twelve slots each, eight local profiles. Import adds unique profiles without overwriting another; invalid/future storage is preserved until explicit recovery. Export when saving fails. Minimum desktop viewport: 800×600; oversized content fits the viewport. Styling uses Radix Themes ([ADR 0008](../decisions/0008-gameplay-first-ui.md)).


The opponent is stationary and does not attack. Its health reaching zero ends the round. The playable arena is 108×84 metres, sunk in a pit beneath empty tiered stands with wooden benches, inside an enclosing textured colosseum hung with painted heraldic banners and rooftop pennants, under a high-resolution painted sky. Four 9×9 metre square pillars centered at (±21, ±15) metres rise 48 metres, leaving open central lanes. Base movement is 7.2 m/s. Each team spawns facing the other inside its own starting room behind a gateway at either end of the pit, so an opening approach takes about 12 seconds (see [ADR 0032](../decisions/0032-starting-rooms-camera-and-weapon-fit.md)). Walls and pillars block movement. Pillars also block Pulse's line of sight. Human rendered review of the venue and enlarged arena is pending; see [ADR 0031](../decisions/0031-colosseum-venue-and-larger-arena.md). All unit frames show only the unit name, green health bar and blue resource bar, with current/maximum values centered inside the taller bars. Resource values remain placeholders (identified in the tooltip and accessible text): resource costs and regeneration are not implemented. Role, selection/focus labels and frame descriptions are not displayed. Default/reset placement puts player and target side by side at the upper left, focus toward the center-right, and opponents at the right; existing saved positions are preserved. Use Layout → Reset all positions to adopt the new defaults in an existing profile.

The practice-round box is removed; reset remains available through R and the launcher's **P** Play window. A dedicated top-center area shows bold red errors only when an attempted spell cast fails (including missing target, range, line of sight, recharge or an authoritative rejection). Passive availability changes do not show errors. Messages expire after 2.5 seconds; repeated failed attempts restart that interval, while a valid cast attempt or reset clears them immediately. Empty slots and suspended gameplay/editing do not count as cast attempts. Startup failures and recovery remain in the loading panel, not the combat-error area. Human rendered review of these HUD changes is pending; automated DOM tests, frontend lint/format checks, WASM Clippy and the complete web build passed locally on 2026-11-07. No rendered/browser pass is claimed.

Action-bar slots show spell icons and keybinding labels, without printed spell names or separate slot-number labels. Tooltips retain spell details and bindings, accessible names retain slot identification, and cooldown/key-held feedback is unchanged. Human rendered review of this simplification is pending.
