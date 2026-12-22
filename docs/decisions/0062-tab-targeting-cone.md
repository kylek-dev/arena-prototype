# ADR 0062: Tab targeting in a cone, and a bindable Shift+Tab

Date: 2026-11-29. **Status: proposed (implemented on `auto/tab-cone-targeting`,
pending the user's review)**, from the user's playtest note of 2026-11-29: Tab
"should not just cycle through all enemies"; it should look in a cone in front
of the character/camera, step forward with Tab and back with Shift+Tab (both
configurable), and let a held Tab follow the camera onto a unit.

Amends [ADR 0007](0007-react-combat-ui.md) and
[ADR 0008](0008-gameplay-first-ui.md), which reserved Shift+Tab as the
keyboard's way out of the game canvas.

## Context

`nextTarget` cycled through every living enemy in id order, wherever it stood,
behind the player included. The page had no positions to do better: the
engine's roster gave health and casts, not where units stand. Shift+Tab could
not be bound at all; it always left the canvas for the page's controls.

## Decision

- **The engine reports where roster units stand.** Each roster entry in the
  engine's snapshot JSON carries `x` and `z`, the unit's ground position in the
  rules' millimetres (as `player.x`/`player.z` already were). The page validates
  them as safe integers, both or neither; older engines without them make Tab
  fall back to the old cycle. Presentation only: no protocol, rule or server
  change, and the server still validates every cast's target.
- **Tab looks in a cone in front of the camera.** Candidates are living enemies
  within 45° either side of the camera's ground direction (−sin yaw, −cos yaw)
  and 40 m of the player (beyond the longest spell range). Turning the camera,
  or the character with it, changes the cone. Tab (`nextTarget`) takes the next
  candidate after the current target, nearest first, wrapping; Shift+Tab
  (`previousTarget`, new) takes the previous one. A target outside the cone
  starts again from the nearest (Tab) or the farthest (Shift+Tab). An empty
  cone leaves the target as it is. *Amended 2026-12-21 (2v2 playtest: "tab
  target has a short range?"):* Tab reaches 100 m, across the 108 × 84 m
  arena floor, not 40 m, so an enemy in view but beyond spell range can be
  targeted; and an empty cone widens to every living enemy in range, all
  around the player, stepped the same way (Tab the nearest first), instead
  of keeping the target. Only no enemy in range keeps it. A harmful
  (`Enemy`) spell, or a weapon's attack, pressed without a living enemy
  targeted first targets one this way and casts at it.
- **Holding Tab follows the camera.** Once Tab (or Shift+Tab) has been held for
  250 ms and the camera has turned by about 3° since the press, every snapshot
  moves the target onto the enemy nearest the cone's middle; releasing the key
  keeps the last one. A slow press without turning keeps the stepped target.
  The target itself is the highlight (its frame, nameplate light and ground
  marker), so the feedback is visible whatever nameplates show.
- **Shift+Tab is bindable, and bound by default to `previousTarget`.** New and
  existing profiles get the default (no profile could hold Shift+Tab before,
  so nothing is taken from another action). Spectating, it steps the followed
  player back, as Tab steps forward.
- **The keyboard is never trapped.** Shift+Tab still leaves the canvas for the
  page's controls when it is unbound, while the menu key is unbound, and while
  the game is still loading. With both bound (the default), Escape opens the
  menu, whose controls take the keyboard; a player who navigates the page by
  keyboard unbinds Shift+Tab in Settings to get the old way out back.

## Consequences

- A keyboard-only player with the defaults reaches the game menu with Escape
  but no longer reaches other page controls (the chat box's resize grip, for
  example) without first unbinding Shift+Tab. This trade is the user's request;
  the guard above keeps a way out in every configuration.
- The cone and hold rules are pure functions (`web/src/domain/units/
  tab-targeting.ts`) with unit tests; the hold's input wiring has runtime
  tests. Line of sight is not considered: an enemy behind a pillar in the cone
  can be selected, and casting at it fails as before (a follow-up if it
  matters in play).

## Validation

Vitest covers the cone (range, width, behind, turning, the player's own
position), stepping both ways, the hold (only after the delay and a turn;
release and blur end it), dead enemies, the fallback without positions, the
snapshot validation and both Shift+Tab routes. Rendered behaviour in the
browser is pending the user's review.
