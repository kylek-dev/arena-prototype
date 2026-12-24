# ADR 0190: Running straight into something stops you

Date: 2026-12-24. Status: chosen by the user, 2026-12-24; the feel in the game is pending. Rules version 72.

## Context

A body that met a wall, a pillar or a round object kept the part of its step that ran along the face. Run straight into a fountain a little off its middle, it was carried round it. The user: "I don't want a slide at all, straight into a rounded object should keep going straight." Asked about brushing a wall at a shallow angle, they chose to glide past it.

## Decision

- **More than 45 degrees into a face stops.** The body goes on along its own line up to the face and no further, and is never moved aside (`Layout::step_at`, `Layout::stops`). At 45 degrees or less it glides as before (`Layout::slide_at`).
- **The same in the air** and at a closed gate.
- **On the player's own screen it runs on the spot** against what stops it, facing as before. A glide does not turn hips or chest ([ADR 0173](0173-she-runs-the-way-she-goes.md)).
- **What nobody steers still slides round things:** summons, and a player driven by fear. They walk straight at, or away from, someone and have no other way past a pillar.
- **Charges, leaps, knockbacks and teleports are unchanged** ([ADR 0106](0106-movement.md), `forced.rs`).
- **Bots turn aside** where their way is stopped (`Memory::past_obstacles`), since they used to rely on the slide.

## Consequences

Rounding a pillar tightly now takes steering: cutting its corner still glides, running into its face stops. Client and server share the rule, so prediction agrees; both must be updated together (rules version 72).

Other players' keys are not sent, so another player stopped by a wall is seen standing, not running on the spot.
