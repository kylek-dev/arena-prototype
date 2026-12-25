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

- **The second team wins more Nightblade mirrors, and it is not the map's side.** 1,000 further matches on other seeds: 575 against 421 in 3v3 and 542 against 444 in 2v2. With the two start rooms exchanged the counts are the same to within one match, so the lean follows the team's number and not the room. The Colosseum shows less of it (518 against 479, 499 against 461). Whether the order in which the rules or the bots take their turns causes it is not known; it is to be found before the map is opened to players.

## Open

The Nightblade lean above. Weather and its Reduced setting, real shapes, water, light and sound come with the art. The plan also asks for the sides to be drawn at random once the window's light makes them differ.
