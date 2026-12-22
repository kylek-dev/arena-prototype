# ADR 0172: Daggers held steady on the run

Date: 2026-12-22. Status: the forward run accepted by the user in Blender; pending their look at it in the game. Female human only.

## Context

The gaits were made for empty hands. With a dagger seated in each fist the blades did whatever the fists did: up to 73 degrees off their mean direction, from level to upright, twice a second. The user saw it: "they seem to move a lot".

## Decision

- **A run and a run backwards of their own for a body with its weapons in its hands**, `Dagger_Run_Forward` and `Dagger_Run_Backward`, computed from the gaits by `scripts/finished_kit/dagger_run.py`. Legs, hips, spine and head are the gait's to the frame. The arms pump two thirds as far, and the hands turn against the forearms so that the blades point forward and up and stay there: at most 15 degrees off the mean on the right, 23 on the left. The wrists bend 30 degrees at most.
- **The stance picks them** (`Stance::clip`), as it does the standing loops. With the weapons on the back, and for every other class, the run is as it was. Both share the gaits' length and footfalls, so a change between them keeps the step.
- **The hold is the game's** ([ADR 0140](0140-hands-that-hold-the-weapon.md)): the clips leave out the turn it gives the hand, and stand before the stances, whose clips grip by themselves.
- **Sidesteps stay**: their blades keep within 18 degrees already. (Replaced the same day by [ADR 0173](0173-she-runs-the-way-she-goes.md).)

## Consequences

A kit has the pair, the runs and the stances or none of them: the game finds clips by their place. New weapon holds mean running `dagger_run.py` again.

## Not covered

The male and the undead, who have no stances. Jumps.

## Checked by

- The shipped forward run against the accepted one: 0.2 mm, 0.02 degrees.
- Blades 10 cm or more clear of her body over the forward run (5 cm before). The left pommel passes her thigh at 1.2 cm (0.3 cm before), measured between vertices.
- Tests: the legs and the step are the gait's, the loop closes; a Nightblade with drawn daggers runs with them, with stowed ones as everybody, and changes over once when she draws on the run.
