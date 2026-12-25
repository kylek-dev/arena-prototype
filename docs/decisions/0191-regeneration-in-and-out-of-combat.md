# ADR 0191: Regeneration in and out of combat

Date: 2026-12-24. Status: accepted in principle at the user's request 2026-12-24; result pending the user's review. The numbers are proposed. Rules version 73; the wire is unchanged (protocol 58).

## Context

The user: "there should be health regen while out of combat. similar for other resources where it makes sense for them to get more resource if they leave combat ... mana also comes back in combat slower." Health never came back by itself, and Mana, Energy and Life Essence came back at one rate at all times. The combat timer existed ([ADR 0112](0112-stealth.md): `Tempo.combat`, 6 s after the last blow or crowd control between enemies).

## Decision

### Health

**Out of combat, a living player regains 1% of maximum health a second in a match and 10% in hub worlds and local practice.** It starts with the first step after combat ends (6 s after the last blow) and stops at the next blow. No ramp. `combat.toml` `[health_regen]`, one rule for every class.

- Why 1%: leaving a match's fight for 16 s gives back 10%, about one Theriac, while the enemy, also out of combat, regains the same share. So a rest is worth something, but a won trade stays won, and a heal is worth far more. 10% fills a bar in ten seconds where nothing is at stake.
- **Not in stealth.** A Nightblade could otherwise wait out a lost trade unseen; now only its visible enemy regains health meanwhile. Resources are not affected by stealth.
- It lands in steps of 100 ms so the bar climbs evenly. It is not a heal: no event, so no floating numbers, combat log lines, procs or gains from it. The unit frame draws one wave as it begins, not one a step.
- Healing-taken modifiers change it as they change a heal.
- The fallen, summons, companions and practice posts regain none. Summons are short-lived or their owner's to heal, and a companion regrows.
- In the preparation phase the same rules run; the round's start resets health and resources anyway.

### Who is in combat

As before: damage given or taken, shields or not, and crowd control between enemies, for 6 s. **Damage over time counts on every pulse, for both sides**, so a strain or bleed keeps its caster and its bearer in combat for as long as it ticks. A unit's own damage (Brimming) does not.

Two gaps closed, or healers and pet classes would have rested while fighting:

- **Healing or strengthening a friend in combat** holds the helper in combat as long as the friend is, never longer, so two healers cannot hold each other there.
- **A summon's or companion's blows, given or taken,** hold its owner in combat.

These are the one combat state, so rites, bot conditions and Draw the Veil's combat cooldown read them too. Decay that waits `OutOfCombat` ([ADR 0108](0108-resource-systems.md)) still reads only the fighter's own damage.

### Resources

A class resource may name `regen_out_of_combat`, which takes the place of `regen` out of combat.

| Resource (class) | Before | In combat | Out of combat | Why |
|---|---|---|---|---|
| Mana (PlagueDoctor) | 2 a second | 1.5 a second | 5 a second | Spent down: slower in a fight, full after 20 s of rest |
| Life Essence (Wildkeeper) | 1 a second | 2 every 3 s | 2 a second | Mostly earned by healing and the hound; resting now helps too |
| Energy (Nightblade) | 17 a second | 17 | 17 | Full in 6 s, so it is back before combat ends: a second rate would change nothing |
| Dread (Nightblade) | −10 a second after 6 s without dealing damage | same | same | Built by fighting |
| Momentum (Gladiator) | −10 a second out of combat | same | same | Built by fighting |
| Zeal (Sunwarden) | −10 a second after 5 s without a gain | same | same | Built by fighting |
| Suffering (Necromancer) | −5 a second out of combat | same | same | Built by fighting |
| Souls (Necromancer) | −1 every 6 s out of combat | same | same | Built by fighting |
| Toxicity (PlagueDoctor) | −5 a second after 6 s without dealing damage | same | same | Built by fighting |
| Flux (Riftcaller) | −5 a second after 6 s without a gain | same | same | Built by casting |
| Blood (Bloodbinder) | −3 a second after 8 s without a gain | same | same | Built from health; more health at rest already feeds it |
| Cadence (Tidesinger) | −10 a second after 4 s without a spell | same | same | Built by rhythm |

`ResourceRates` auras scale whichever rate runs.

### Server and client

The rule runs in the shared simulation at the end of the tick, after the tick's blows and before the timers count down, so replays and the server agree. The combat timer, health and resources were already hashed and sent. Practice is marked by the client (`Arena::set_practice`); a server never does.

## Balance

Bot batch, seeds 1 to 8, both sides, 512 cross-class matches a class and format (`balance --seeds 1-8`), before and after. Win rate and mean length:

| Class | 1v1 win | 1v1 length, s | 2v2 win | 2v2 length, s |
|---|---|---|---|---|
| Gladiator | 86% → 86% | 36.7 → 36.6 | 75% → 76% | 45.4 → 45.6 |
| Nightblade | 85% → 85% | 32.4 → 32.4 | 80% → 80% | 40.7 → 40.8 |
| Sunwarden | 63% → 63% | 38.2 → 38.4 | 59% → 60% | 50.1 → 49.6 |
| Necromancer | 32% → 34% | 59.4 → 59.6 | 68% → 69% | 67.9 → 67.1 |
| PlagueDoctor | 21% → 21% | 52.1 → 50.5 | 25% → 21% | 55.7 → 54.2 |
| Riftcaller | 6% → 5% | 51.9 → 52.3 | 2% → 2% | 52.2 → 52.7 |
| Wildkeeper | 35% → 34% | 82.4 → 80.7 | 29% → 28% | 94.0 → 90.5 |
| Bloodbinder | 56% → 57% | 73.4 → 72.5 | 44% → 45% | 82.4 → 80.6 |
| Tidesinger | 27% → 26% | 115.6 → 115.4 | 28% → 28% | 131.5 → 131.3 |

- Health regeneration and the wider combat state alone (old resource rates) moved no class by more than 2 points: bots seldom leave a fight, so this says little about how players will use a rest.
- Mana at 1 a second in combat cost the PlagueDoctor more (21% to 14% in 1v1, 25% to 17% in 2v2), so it is 1.5. The class was already near the bottom; at 1.5 its 2v2 rate is still a few points lower. Holding more Mana in reserve did not help its bots. One bot rule changed: snared with an enemy within 8 m, the PlagueDoctor drinks Quicksilver Tonic before spending on Purging Salts (without it the bot proof never saw the Tonic used in 1v1); the table includes it, and it moved no rate by more than two points.

## Alternatives considered

- **A ramp** that grows the longer one rests: harder to read, and 1% needs no brake.
- **One rate everywhere:** either slow in the hub or strong enough in a match to undo trades.
- **Health for summons through their owner's rest:** more rules for units that live seconds.

## Amendment, 2026-12-25: 0.5% a second everywhere

The user, after playing it: "regen is too fast, much too fast, should take like multiple mins, maybe 0.5% per second". Health out of combat is now 0.5% of maximum a second in matches, hub worlds and practice alike, so an empty bar takes 200 s, in steps of 200 ms. The data counts in permille (`match_permille`, `world_permille`). The testing zone heals at a button. Resources are unchanged. The bot measurements above were made at 1% and not repeated: they showed almost no effect even then.
