# ADR 0203: The Drowned Cathedral

Date: 2026-12-25. Status: accepted in principle at the user's request 2026-12-25 (they approved the plan); sizes, the eight columns and the low bell accepted by the user 2026-12-27 after walking the grey map; the look (below) played by the user 2026-12-27 ("the drowned cathedral looks amazing"), who asked for a bell that can be heard; approved by them the same day ("bell perfect, everything looks good"; "yes, add the cathedral to the normal queue"). In the queue since. Rules, protocol and combat numbers unchanged by this record.

## Context

The first of the planned arenas. The user's rules for all of them: no small obstacles, no damage from the map, other layouts than four pillars, start rooms in different places that are part of the map, and maps that favour melee, casters or neither: "they should not all be equally fair". Sizes should be played before any art is made.

## Decision

- **Layout** (`assets/maps/drowned-cathedral.json`): a floor of 88 × 64 m, two rows of four hexagonal columns 5 m wide, 13 and 19 m apart, and a bell 7.6 m across in the middle. The start rooms open in the two long walls, 42 m apart along them, so they do not face each other. It favours melee on purpose: cover is never more than 19 m away.
- **Fair by a half turn.** Turned half round, covers, rooms and starting places fall on each other. The low west wall and the high east wall are the difference in looks, not in rules.
- **The bell is a low cover:** drawn 6 m high, so the camera sees over it, while it stops bodies and sight like any column. The rules know no heights. Whether that reads as a fault is the first thing to ask of the playtest.
- **Three optional fields in a map file:** `height` on a pillar, `walls` (each side's height, in place of the Colosseum's stands) and `water` (flat rectangles, looks only). The format stays 1 and the Colosseum's file is unchanged.
- **A map with `walls` is drawn plain** (`venue/shell.rs`): grey, no textures. An undrawn barrier at the floor's edge stops the camera whatever a wall's height, so the 3 m wall does not let it out.
- **Only for testing, until 2026-12-27** (see "In the queue"). `/dev/match?map=drowned-cathedral` and `scripts/dev-match.sh` on a development server, `arena-bot --map`, `arena-headless --map`, and the map editor. Lobbies and the queue refuse it (`queue: false` in `assets/data/maps.json`).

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

## The look, 2026-12-27

- **A scene file per map** (`assets/arenas/<map>/scene.json`, `arena_scene.rs`): models, light, sky, fog, lamps, window, water and rain. It comes and goes with the map's package (ADR 0201). A model says which grey parts of the shell it `replaces`; what stops bodies and the camera stays the shell's. The hub and the Colosseum have none and keep their looks.
- **Built from code** (`scripts/arenas/`), with the hub's stonework, texture sets, baked shade and coplanar check. The window, floor, bell, stains and weed wear the user's own Gemini pictures; nothing was bought or generated for it.
- **The opening is cut to the glass**, 8.91 m wide and 24 m high, not the 13 m of the plan: the picture is never stretched.
- **Drawn heights** (`arena_scene/ground.rs`): a table every 25 cm lowers or raises bodies and ground marks by -12 to +3 cm, so feet stand in the water and on the slabs. The rules, server, ranges and sight stay flat and never see it. Marks never lie under the water.
- **The reflection is worked out, not rendered** (`flood.wesl`): each pixel follows its mirrored ray to the glass, a cover, a wall, a fire or the sky. Both builds draw the same.
- **No ring for a body the viewer is not shown.** Rings start only from bodies this client draws. There are no footstep sounds in arenas.
- **Weather, Full or Reduced,** in the graphics settings. Reduced takes the rain inside the arena away and nothing that decides a fight; without a choice it follows the system's reduced motion.
- **Light** aims at the look the user chose for arenas on 2026-12-27 (look E of the arena study): a stronger tone curve in arenas only, a dark calm floor, soft shade at the foot of walls and columns, warm fires in cool shade.
- **The bell's slabs close its hexagon.** 16,716 level rays at each of 0.5, 1.2, 1.7 and 1.9 m find no way through, so sight stops where the rules stop it.

### Measured on the MacBook (M3 Pro, Chrome, 1920 x 1080), 2026-12-27

WebGL2, 3v3 with the bots standing still, three rounds of 25 s a view, both maps from nearly the same place. About four GPU timings in five were thrown away as unsound: trust the difference more than the values.

| Camera | Cathedral, median GPU | Colosseum, median GPU |
|---|---|---|
| 13 m | 10.4 ms | 7.6-8.1 ms |
| 22 m | 10.2-10.7 ms | 9.2-9.3 ms |

WebGPU, one 3v3 fight: median frame 9.1 ms at 13 m and 8.5 ms at 22 m; median GPU 6.0 and 5.7 ms (44 and 135 samples). The WebGL2 cost of a full fight is not settled.

Films of six places in both builds, the camera still: nothing solid flickers; only fire, rain and water move.

## In the queue, 2026-12-27

- **The queue draws the map.** For every match it forms, 1v1 to 3v3, ranked or not, the front door draws one of the maps that are open in `assets/data/maps.json`, each as likely as the next, from the server's own random numbers (`MapId::drawn`). No client has a say. The tickets sign the map, so all seats get the same one. No earlier record keeps ranked matches to one map.
- **Custom games** offer both maps and keep the host's choice through rematches.
- **Challenges, practice and the hub stay on the Colosseum.** A challenge is not a queue and has no map choice.
- The draw knows nothing of the last match: the same map can come several times in a row.

## Open

The plan also asks for the sides to be drawn at random once the window's light makes them differ.
