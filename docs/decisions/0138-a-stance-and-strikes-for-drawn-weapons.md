# ADR 0138: A stance and strikes for drawn weapons

Date: 2026-12-18. **Status: rejected by the user in the game, 2026-12-18. The clips and their code are removed; one part is kept (below).**

## What was tried

The held daggers cut the legs, the face and the shoulders in the clips every body shares. So the Nightblade was given clips of its own, every pose written as numbers in a script: first a stance, gaits and eight strikes (on `auto/nightblade-animations`), then, after two reference videos from the user, three stances with moves between them (on `auto/ready-stance`, never pushed). Both are in those branches' history.

## The verdict

"The animations are basically all bad, nothing looks natural or human like in the video I sent, they all are bent/unnatural/twisted. The wrists look broken in half the animations, the standing is to one side, the attack animations are like slapping with the daggers not stabbing or slicing." The strikes of the first round are the "slapping" ones.

The checks had passed: no blade through the body, planted feet, loops that close. None of them measures whether a movement looks human, and neither did stills and film strips.

## Decision

- **No clips keyed by script.** New character animation waits for the user. If it is taken up again it starts from recorded human motion fitted to our skeleton, with one short clip shown to the user before any more are made.
- **Until then the Nightblade moves in the shared clips**, with the strike and the cast gesture of [ADR 0127](0127-class-weapons-swings-tints-and-clips.md), and the known fault that the held blades pass through the body in places.
- **Kept, since the user approved it: an engaged enemy draws the weapons.** While a fighter is engaged ([ADR 0099](0099-melee-auto-attacks.md)) its weapons are in its hands, whatever its player chose, for every class with a weapon; afterwards the player's own choice holds again. Attacking or casting still counts as choosing "drawn", so they usually stay out until the player puts them away. A spectator has no such choice: fighter 0 is somebody else's there. It is in `held_weapon.rs`, and the weapons change place at once, without a movement.

Taken up again the same day, that way: [ADR 0139](0139-weapon-swings-from-captured-moves.md).

## Checked by

`held_weapon` unit tests (an engaged enemy draws the weapons for as long as it lasts) and the spectator test in `network/tests.rs`.
