# ADR 0203: The Drowned Cathedral as a grey layout

Date: 2026-12-25. Status: accepted in principle at the user's request 2026-12-25 (they approved the plan); built in grey, sizes and look pending the user's playtest. Not in the queue. Rules, protocol and combat numbers unchanged by this record.

## Context

The first of the planned arenas. The user's rules for all of them: no small obstacles, no damage from the map, other layouts than four pillars, start rooms in different places that are part of the map, and maps that favour melee, casters or neither: "they should not all be equally fair". Sizes should be played before any art is made.

## Decision

- **Layout** (`assets/maps/drowned-cathedral.json`): a floor of 88 × 64 m, two rows of four hexagonal columns 5 m wide, 13 and 19 m apart, and a bell 7.6 m across in the middle. The start rooms open in the two long walls, 42 m apart along them, so they do not face each other. It favours melee on purpose: cover is never more than 19 m away.
- **Fair by a half turn.** Turned half round, covers, rooms and starting places fall on each other. The low west wall and the high east wall are the difference in looks, not in rules.
- **The bell is a low cover:** drawn 6 m high, so the camera sees over it, while it stops bodies and sight like any column. The rules know no heights. Whether that reads as a fault is the first thing to ask of the playtest.
- **Three optional fields in a map file:** `height` on a pillar, `walls` (each side's height, in place of the Colosseum's stands) and `water` (flat rectangles, looks only). The format stays 1 and the Colosseum's file is unchanged.
- **A map with `walls` is drawn plain** (`venue/shell.rs`): grey, no textures. An undrawn barrier at the floor's edge stops the camera whatever a wall's height, so the 3 m wall does not let it out.
- **Only for testing.** `/dev/match?map=drowned-cathedral` and `scripts/dev-match.sh` on a development server, `arena-bot --map`, `arena-headless --map`, and the map editor. Lobbies and the queue refuse it (`queue: false` in `assets/data/maps.json`).

## Checked

- Tests: half-turn symmetry, no line of sight from gate to gate or start to start, every half metre reachable, bodies run at every cover from 72 directions without getting stuck, the camera kept inside from 30 places, no two faces in one plane, bots finishing 2v2 and 3v3.
- Bots, 400 matches a row, the same class on both sides, wins of the first (south) and second (north) team; the rest are draws:

| | First | Second | Mean length | Colosseum: wins, length |
| --- | --- | --- | --- | --- |
| Gladiator 2v2 | 217 | 170 | 35 s | 182 / 195, 33 s |
| Gladiator 3v3 | 205 | 194 | 38 s | 191 / 206, 36 s |
| Riftcaller 2v2 | 203 | 194 | 63 s | 189 / 208, 53 s |
| Riftcaller 3v3 | 211 | 189 | 65 s | 214 / 185, 55 s |
| Nightblade 2v2 | 178 | 220 | 31 s | 170 / 205, 46 s |
| Nightblade 3v3 | 164 | 235 | 37 s | 204 / 195, 40 s |

Casts refused or broken by cover are about eleven times as many for Riftcallers as in the Colosseum (3v3: 9,879 against 874). Two Nightblade matches here ran into the time limit, 18 in the Colosseum.

- **The table was measured with bots that leaned to the second team, now corrected.** A bot took its first side, for strafing and for passing an obstacle, by its actor number, whose parity is the team; so the two teams always turned opposite ways. That is even where the start rooms are mirror images of each other, as in the Colosseum, and not where they are a half turn of each other, as here: the second team won 58.8% of 8,000 Nightblade 3v3. Each bot now tosses for its side. It is not in the rules: with every pair of actors renumbered and the bodies left in place, Nightblade and Gladiator matches are the same tick for tick, and Riftcaller matches until a dispel picks at random (`crates/arena-headless/tests/actor_order.rs`).

| 3v3, share won by the second team | Before | After (8,000 matches each) |
| --- | --- | --- |
| Nightblade, here | 58.8% (8,000) | 49.2% |
| Riftcaller, here | not measured at length | 50.1% |
| Nightblade, Colosseum | 50.2% (4,000) | 50.8% |
| Riftcaller, Colosseum | 50.3% (4,000) | 49.7% |
| Gladiator, Colosseum | 50.3% (4,000) | 49.7% |

None of the shares after the change is further from half than chance allows (at most 1.5 standard deviations).

## Open

Weather and its Reduced setting, real shapes, water, light and sound come with the art. The plan also asks for the sides to be drawn at random once the window's light makes them differ.
