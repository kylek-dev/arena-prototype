# Game direction

**Working title:** Arena Prototype. All mechanics below are proposals, not locked requirements.

## Core promise

Short, readable team fights won through positioning, target choices, coordinated pressure, defensive timing, and counterplay. Build our own world, characters, terminology, visual identity, and ability kits.

## Smallest useful playtest

Start with a 1v1 technical duel, then a 2v2 human playtest with two contrasting kits. Preserve the option of 3v3 after readability and pacing work. One small arena with line-of-sight blockers; WASD movement, mouse camera, explicit targeting, hotkeys, and remappable controls. Prototype a small toolkit: primary pressure, casted pressure, defense, interrupt, mobility, and one readable control effect. Validate each mechanic before adding another.

No gear advantage in the first playtests. Use equalized loadouts and fast rematches. Separate mechanical skill from unlock progression. Explore match duration, resource pressure, and anti-stall rules using data rather than cloning another game's numbers.

**Decided (2026-11-15):** a round lasts at most 20 minutes (`MAX_ROUND_TICKS`); a round still running then ends in a draw. This bounds stalled play and how long a server must keep a match. Shorter limits or tie-breaks (for example remaining health) remain open to tuning from playtests.

## Questions to answer through play

1. How much of the fun comes from targeting versus aiming? Start with targeted attacks plus line-of-sight and range checks; compare a limited directional ability later.
2. Does 2v2 produce enough teamwork without requiring a healer? Test sustain limits before committing to role composition.
3. How many buttons produce meaningful choices? Start small and count unused abilities and confusing deaths.
4. What makes this world memorable? Develop original races, classes, factions, silhouettes and materials; the art scope is in [ADR 0052](decisions/0052-art-scope-and-quality-bar.md).
5. What should players learn after a loss? Plan readable combat events, a death recap, and eventually replays.

## Effects, buffs and debuffs

[ADR 0064](decisions/0064-effects-buffs-and-debuffs.md) (proposed, 2026-11-30) replaces the earlier naming-only "Positive/Negative Effects" terms at the user's request:

- An **effect** is what a spell does: damage, damage over time, healing, healing over time, crowd control (stun, incapacitate, fear, silence, root, disarm), movement, or a modifier.
- A lasting effect leaves a timed **aura** on its target: a **buff** when it helps the bearer, a **debuff** when it harms them.

One caster's aura from one spell refreshes rather than stacks; death clears auras. A test spell for each kind of effect is in the shared kit until class kits replace them. Diminishing returns, dispels and immunities are not decided yet.

## Classes and tuning

[ADR 0091](decisions/0091-class-kits-and-tunable-combat-data.md) (proposed, 2026-12-12): nine classes, three each of melee, caster and healer, built from one [kit template](classes/TEMPLATE.md). Area effects are limited, only melee classes auto attack, and every combat number (health pools in the tens of thousands, resources, damage, cooldowns) is tunable data rather than code. The numbers live in [`assets/data`](../assets/data/combat.toml): `combat.toml` for the global rules and one file per class in `assets/data/classes/` ([ADR 0092](decisions/0092-combat-data-files.md), format in [ABILITIES.md](ABILITIES.md)).

## Walking backwards

Backing away is half as fast as running, straight or at a slant; a strafe is not slowed ([ADR 0174](decisions/0174-walking-backwards-is-slow.md), the user's decision of 2026-12-22). To get away, turn and run.

A jump rises 1.56 m and lasts 25 ticks, 0.83 s ([ADR 0175](decisions/0175-one-jump.md)); whatever is no higher can be jumped onto.

## Stat points

Every player spreads the same 30 points over **cast speed**, **critical strikes**, **defense** and **damage** dealt (Ruin in code and data) ([ADR 0165](decisions/0165-ruin.md)) ([ADR 0168](decisions/0168-stat-points.md), the user's request of 2026-12-21). A build is a sidegrade: nothing earns or buys more points. Each class keeps its own build, set in the Character window (U); it applies at once in the hub and in practice, and a match plays the one it started with. The numbers are `[stats]` in `combat.toml`.

## Defer

Open world, MMO progression, guilds, mod scripting, mobile controls and runtime generative AI. These are outside the first playable milestone.

**Progression, ranked and loot** are designed in [ADR 0087](decisions/0087-arena-progression-ranked-and-hub-services.md) (proposed, 2026-12-10). The user decided:
- progression gives sidegrades, never power, and equipment has no stats;
- real money buys cosmetics only;
- 2v2 and 3v3 take solo players and parties;
- seasons last 8 to 10 weeks;
- random cosmetic drops with epic and legendary rarities are the main chase.

A store selling more epic class equipment and progression-based class equipment are planned ([ADR 0052](decisions/0052-art-scope-and-quality-bar.md)). Building them waits until the core loop is proven, and progression equipment has no stats: it is cosmetic ([ADR 0087](decisions/0087-arena-progression-ranked-and-hub-services.md)).

## Art and AI

Art is a primary goal: every piece that ships is finished to the highest quality ([ADR 0052](decisions/0052-art-scope-and-quality-bar.md)), following the [art direction](ART-DIRECTION.md). AI can help with code, tests, documentation and concept exploration. It can also produce production assets offline when a human directs the art, the result is finished to the bar, and provenance and commercial licensing are recorded. Procedural primitives and downloaded packs are placeholders until they are replaced or meet the same bar. Bots should consume ordinary game commands so AI-assisted testing remains independent of rendering or cloud model availability.
