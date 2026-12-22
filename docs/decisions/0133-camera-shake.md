# ADR 0133: Camera shake, drawn but never aimed with

Date: 2026-12-17. **Status: accepted for implementation** as part of the user's request for darker, cinematic spell effects; the feel is pending the user's browser review.

## Context

Heavy spells should be felt. In a competitive arena a shaking camera must not move the aim, a ground target, what a click picks, the nameplates or the camera's collision, must stay readable when many blows land at once, and must be the player's to turn off, as some people are made ill by it.

## Decision

- **One call.** `CameraShake::add(amount, at)` (`crates/arena-client/src/camera_shake.rs`): an amount from 0 to 1 and the place of the blow. It counts in full within 6 m of what the camera looks at and not at all past 25 m.
- **Trauma.** Blows add up to at most 1, which runs out in 0.35 s. The view moves by the square of it in smooth noise: pitch, yaw, roll and a little position, never more than half a degree and 6 cm in all. The same blows at the same times give the same shake; nothing is allocated.
- **Only the drawn camera moves.** The shake is applied in the render world, to the copy of the camera extracted each frame. The game's camera never moves, so everything that reads it (aiming, picking, nameplates, combat text, collision, billboards, sound) is unaffected by construction, and nothing can add up or drift. What is culled is decided by the still camera: at the screen's very edge something can be missing for a frame by at most half a degree.
- **The player's setting.** Settings → Graphics → Effects → **Camera shake**, 0 to 100%, 100% by default, and 0% when the system asks for reduced motion and the player has not chosen. It is saved with the graphics settings, no preset sets it, and it is appended as the last value of the graphics channel, so an older page without it means 100%.

## Consequences

- HTML nameplates and combat text stay still while the world behind them trembles by a few pixels.
- A spell's look names its own shake; this record only bounds it.

## Alternatives considered

- **Moving the camera's transform and back.** Every reader of the camera would depend on system order, and one missed restore drifts.
- **Shaking the canvas in CSS.** It would move the edges of the picture, cost a layer in the browser, and not roll or move in depth.
