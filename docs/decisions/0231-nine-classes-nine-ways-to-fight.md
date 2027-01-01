# ADR 0231: Nine classes, nine ways to fight

Status: design accepted by the user 2026-12-31, all nine spell lists by 2027-01-01 (Set in Amber and the stun Pinned Shadows were added at their wish that evening). The Sunwarden and the Necromancer (shown as Soultaker) are built; the Nightblade and the Gladiator are next.

## Problem

Every class filled the same list (an interrupt, a stun, a sprint, a self-heal, a damage reduction), so they played alike. Most crowd control lasted 3 seconds or less. Rotations came down to two or three buttons.

## Decision

- **Each class has gaps.** It gets only what it is picked for.
- **No pets** that stay. A summon is on a cooldown, short and untargetable.
- **Crowd control is long and has a price**: stun 6 s, incapacitate and fear 8, silence 5, root 6; one or two a class. Diminishing returns stay (full, half, none within 20 s, by kind).
- **Healing reduction** is 30%, never stacks, and always comes with another effect, never as a spell of its own.
- **Every healer** dispels all Magic, controls included, about every 8 s. No healing on the ground. Only the Tidesinger of the healers interrupts.
- **Forced movement is rare**: after one, nothing moves that unit for 15 s.
- **Only the Nightblade** builds up to finishers.
- **Something to keep up**: two or three things a class. Renewed in its last 3 s, an effect keeps its time left and gives a small reward.
- **Procs give a choice** of two or three uses.
- **One way to grow stronger by playing well**, different for every class, visible to enemies.
- **No two-button rotation**: two or three buttons give about 50 to 75% of full output.
- **One spell leaves one buff or debuff** with its own icon; a dispel removes all of it ([ADR 0064](0064-effects-buffs-and-debuffs.md)).
- Cast for more, instant for less.
- **No bells** in any class: not in names, looks, icons or sounds. Two accepted exceptions: the Soultaker's Knell and the Tidesinger's staff.
- **Stasis** (Wildkeeper, 5 s): the target can't act and nothing can touch it. It shares diminishing returns with fear.

The spell lists with their first numbers are in [planning/class-redesign-spec.txt](../../planning/class-redesign-spec.txt). Numbers are data and will be tuned in play.

## Order

1. Shared rules: renewal rewards, procs with a choice, damage that is remembered, costs and effects that depend on a resource.
2. Own timers on name plates, icons that change by stage.
3. The bone wall: a wall both teams see that blocks walking and sight.
4. The Necromancer (taken over from Skide's design in pull request 309) and the Sunwarden.
5. The user plays them; then the others.

## Not decided here

Reckoning and Wither (how a match ends), the smoke bomb, the hedge and the window come with later slices and get their own records.
