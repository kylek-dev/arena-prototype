# ADR 0220: A chain is links of iron, and runs between two bodies

Status: accepted (2026-12-28: the user approved the first ten looks and asked for the chain on Chainbite, Shackle Wrap and Hobbling Chain; those three wait for their look).

## Why

Four of the Sunwarden's abilities are a chain. Until now it was a thrown shard with a ribbon behind the moved unit: nothing joined the two fighters, and a ribbon, however painted, is a flat strip that reads as a streak of light. The wanted picture ([ABILITY-EFFECTS.md](../../planning/ABILITY-EFFECTS.md)) is the chain itself: taut, hooked in the victim, dragging sparks, wound round an ankle or a waist.

## Decision

- **An emitter kind, `kind = "chain"`** (`spell_vfx/fx/chain.rs`): bent rods, every other one turned a quarter round, in the mesh and shader of all other effects. No model file, no new texture, no draw call. `size` is a link's length. `chain = { sag, heat, heated, throw_ms, hook }` says how it hangs, how hot it is and how far that reaches from its head, how long it takes to fly out, and whether it ends in a hook. `dissolve` lets go whole links. With `arc` and `radius` it lies wrapped round its point (`tilt`, `turn`, `phase`).
- **A `trail` that has a chain is a tow** (`spell_vfx/tow.rs`): played once from the cast, for the trail's `duration_ms`, from the caster's left palm to the target's chest, both as they are drawn that frame. Which of the two is moved is seen, not told, so one form does Chain Haul and Rescue Chain (the target comes) and Chainvault (the caster goes); it is also drawn when neither can be moved. Its other emitters sit on the one moved, and an `align = "path"` sprite lies along the way that one was dragged: the furrow.
- **A `projectile` may `sweep`**: it comes in from the caster's right by so many degrees, along the floor, to the target's ankles, instead of flying at the chest. A chain on it lies on the floor behind it (Chainsweep).
- **Nothing is given away.** A tow needs both its ends shown, at the cast and in every frame after, and goes with either (ADR 0112).

- **Where a tow takes hold is the look's** (`trail.to`): the chest unless given, the head (Chainbite), the feet (Hobbling Chain) or the palm (Shackle Wrap). These three move nobody and are told apart by that place and by what stays there. An `aura` may sit at the bearer's weapon hand (`at = "palm"`), so what is wound on it follows it.

At most 200 links a chain and the trails' own limit of chains at once.

## Not chosen

- **A chain model** repeated along a line: a file, a material and a draw call of its own, outside the effects' order of drawing, for something seen for a second.
- **A chain painted on a ribbon**: it turns flat to the eye and every link lies the same way.

## Consequences

- A chain takes more vertices than any other emitter; its cost is in [the class's page](../classes/sunwarden.md#looks).
