# ADR 0219: A blow shows what else it did

Status: accepted (2026-12-29; proposed 2026-12-28). The user said of the joined build on the local site: "everything else is good", "merge it all".

## Problem

Three of the Gladiator's abilities do more in one case than in another, and the look could not know which it was:

- Crowd-Pleaser hits harder on a stunned target;
- Guardbreaker breaks a shield, when there is one;
- Pommel Crack stops a cast, when there is one.

An effect that always shows plates coming off claims a shield that was not there. One that never does leaves out what the ability is for.

## Decision

A look's `impact` may hold `more = { when, emit, shake }`. Its emitters are drawn beside the impact's own when the blow found `when` on the one it struck, and its `shake` replaces the impact's. `when` is one of:

- `stunned`: the target is stunned as the blow lands, or the blow killed it and it was stunned the frame before;
- `shield_broken`: an absorb shield on it broke in the same tick (`AuraRemoved` with the reason `Broken`);
- `interrupted`: the blow stopped its cast.

The client reads all three from what the server already sends. The protocol and the rules do not change.

A unit's `trail` also runs along the way the unit goes. It used to run the way the unit faces, which is wrong for one that is shoved.

An area that only marks a place until its blow lands (Vaulting Strike) may have a `ground_end` sound, as it already had a look for that moment ([ADR 0135](0135-game-audio.md)).

## Limits

- `shield_broken` means any absorb that ended on the target in that tick. If another fighter's blow drains a shield in the very tick Guardbreaker lands, Guardbreaker shows the plates.
- Sounds do not know what a blow found. A broken shield, a broken floor and a stopped cast are only seen; an interrupt has its shared sound.
- A blow that travels as a projectile finds nothing on arrival. No such ability asks for it yet.
- The effects lab (`arena-proclab --vfx-lab`) seats the enemy stunned, shielded or casting for an ability that asks for it. `--plain` films it without.
