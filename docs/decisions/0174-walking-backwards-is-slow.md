# ADR 0174: Walking backwards is slow

Date: 2026-12-22. Status: the pace is the user's decision; the animation accepted by the user in Blender, pending its look in the game.

## Context

Everyone ran backwards as fast as ahead, with the run ahead played in reverse. The user asked for a backpedal at half the speed, with small steps and the arms at her sides, and for it to angle when she backs away and to a side.

## Decision

**The rule (rules 70), for every fighter:**

- A step a fighter chooses within `backward_arc_degrees` (126) behind it goes at `backward_percent` (50) of the speed it would have, slows and quickening included. Both are in `assets/data/combat.toml`. Back and to a side at once is in the arc, a strafe is not.
- The heading sent with the step decides, not the one before it: turning round and running costs no slow tick, and turning back in the same tick saves none.
- Not for fear, charges, knockbacks and other moves nobody chose, nor for summons, whose own mind steers them.
- A jump keeps the pace it left the ground with; the drift of a standing jump is halved backwards too.

**The animation, human female only** (`scripts/finished_kit/backpedal.py`): low steps, feet flat after they land, the chest 5 degrees back, the head level, the arms at her sides, wider with daggers so that the blades clear her legs. It takes the place of `Move_Backward` and `Dagger_Run_Backward`. The game plays it so that a planted foot keeps its place: 3.4 steps a second at 3.6 m/s. At a slant the hips turn as in [ADR 0173](0173-she-runs-the-way-she-goes.md).

## Consequences

Kiting while facing the enemy is weaker, and melee is stronger for it: ranged classes turn and run, or strafe. Bots do not know this and back off as before, slower. Class balance was not measured again.

The human male and the undead play their old run backwards, at a slower pace.

## Checked by

- The shipped clips against the accepted ones: 0.3 mm. A planted foot moves at 3.60 m/s against the body.
- Daggers 8.5 cm clear of her body straight back, 3.3 cm at 45 degrees, touching at the edge of the arc (63 degrees from straight back).
- Tests: eight directions and three headings; the heading sent with a step; fear at full pace; the data's limits; the feet's pace against the rule.
- Not filmed.
