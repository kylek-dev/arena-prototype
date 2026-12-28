# Scenarios: the basics every release needs

### Scenario 1

1. **Startup and assets:** a clean clone loads the procedural player with no missing model requests. If the optional character is installed, verify its appearance and movement. An unavailable configured model should retain a playable fallback and show a notice.

### Scenario 2

2. **Combat loop:** WASD approaches the target; Tab and an ordinary click select it; 1 reports no target/out of range/recharge correctly, deals four hits to finish, and R or Reset starts a fresh round.

### Scenario 3

3. **Mouse modes:** left drag changes only the view; hold W, left-drag, and release left-click to verify that character heading, walking direction, and camera angle remain unchanged. Stop, orbit the camera, release, then press each WASD key: movement must remain character-relative, with A/D strafing and S backing up without turning. Right drag turns without walking; both buttons walk and steer in either press order. Releasing either button stops mouse walking and retains the remaining look/turn mode. Releasing both restores the cursor. Drags/chords must not target or focus. Ordinary model right-clicks focus player/opponent without changing target, attacking, pointer lock or a context menu; right-click misses preserve focus (since 2026-12-21 they interact instead, item 99, still without pointer lock or a context menu). Verify rendered jumping positions, nearest-unit selection, pillar blocking, movement held during clicks and cancellation by menus/blur. Model-focus review is pending separately from earlier UI approval.
   **Jumping:** Space at rest jumps in place; WASD or both-button walking plus Space carries movement through the air. Releasing/reversing movement or turning midair must not redirect the jump. Check walls/pillars, exact landing, no held-Space repeat/double-jump, reset during flight, rebindings and typing/menu suppression. Review the follow camera and both procedural/optional characters. **Human rendered review of jumping is pending.** Rebuild the complete client; a frontend-only build cannot add the rule/engine change.

### Scenario 4

4. **Cancellation and focus:** movement survives ordinary mouse release and HUD focus/clicks. Typing/capture/editing owners, window blur, hiding and unexpected lock loss clear holds. Confirm canvas recovery never steals typing focus or Shift+Tab navigation and the spellbook, the game menu and Settings stay open while moving. Verify Escape menu/rebinding and Shift+Escape clear. Independent focus follows current health and clears on reset; absent target/focus hide.

### Scenario 5

5. **Presentation and errors:** inspect the HUD, arena, target indicator, model, and camera at desktop dimensions; check the console. `?debug=1` exposes read-only diagnostics, while `/` does not expose `arenaDebug`. Loading failures must remain visible.
   **Camera collision:** orbit behind each pillar at low/high angles and walk/steer alongside its faces/corners. A pillar well between the eye and player must not force zoom-in; actual camera contact must stop/slide against the near or far face without clipping or tunneling. Include pillar bases/caps and arena rims. Pitch down to floor contact and continue orbiting, then raise the view. The camera should pull in at contact, remain responsive along surfaces and ease back to the chosen zoom when clear. Repeat while jumping, at minimum/maximum wheel zoom, after reset and with rapid direction changes. Check close character views and intended viewport aspect ratios. Human rendered review of this contact-only revision remains pending.

### Scenario 6

6. **Configuration:** remap movement and both binding entries, exercise Replace/Cancel, reserved shortcuts and capture cancellation. Quick-hover/focus binding must not cast, reset, select or move. Tab must navigate UI normally.

### Scenario 7

7. **Spell placement:** default unlocked without warning, catalog-copy, slot move/swap/Shift-copy, cancelled/invalid drops and slot-to-canvas removal (binding retained). Confirm icon sizes and no assignment forms. Drags must never turn the camera or cast. Lock to protect assignments; verify shared click/key mapping and cooldown.
   Icons and bar tracks now use a shared 64×64 px base size. Check the captured-pointer ghost/target outline, short click versus drag, release over icon text/cooldown layers, fast drags, Escape cancellation and outside release. If a saved profile is locked, explicitly use Unlock action bars in the spellbook. Native HTML drag events are no longer used.
   Verify the cooldown reveals clockwise smoothly rather than stepping with snapshots; duplicated Pulse slots must stay in phase. Test tab hiding/resume and reduced-motion static shading. Animation must never enable casting before Rust reports ready.
   Bound slots show a simple white highlight while their key is held, including empty slots and rejected casts (no target/recharging). Verify primary/alternate/Shift bindings, release and focus-loss cleanup, and no highlight while typing or binding. This feedback reflects input only, not spell activation. Human rendered review of this highlight is pending.

### Scenario 8

8. **Layout and persistence:** always-sample frames, direct click selection, whole-frame dragging/arrows, movable editor title, visibility/scale/locks and resets; no frame dropdown/coordinate sliders/drag bars. Resize at 800×600 and larger. Verify menu reachability, profiles/import/export/reload and storage-failure feedback.

### Scenario 11

11. **Practice clock while hidden ([ADR 0051](../decisions/0051-practice-catches-up-hidden-tab-ticks.md), pending):** in practice, spend some resource, switch to another tab for about 10 s, then return. The pool should have refilled about +1 per 0.3 s (to full after ~10 s), cooldowns should have finished, and the round clock should show the time away. Movement keys held when hiding must not keep walking.
