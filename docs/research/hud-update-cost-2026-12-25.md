# What the HUD costs per frame, 2026-12-25

The user asked whether events should replace sending the whole state to the interface. This measures the present way first; [ADR 0204](../decisions/0204-hud-updates.md) decides.

## How it works

The engine writes the whole state as JSON every frame (`publish`, `crates/arena-client/src/lib.rs`), the page decodes, parses and checks it (`adaptSnapshot`). Nameplates and combat text take every state. The rest of the HUD takes one at most every 80 ms, or at once on an edge (`needsImmediateDelivery`). Spells are worked out again only when the rules' state changes ([ADR 0109](../decisions/0109-owner-only-kit-state.md)), but all are written every frame.

## Method

- Production builds (React's production build, the engine's `web` profile), Chrome 1920×1080, headless with the real GPU (RTX 3070 Ti). Weak computer: Chrome's 4x CPU slowdown. No build ran beside a measurement; a render on the graphics card sometimes did.
- **Game**: a 3v3 on own server ports, the page as a Nightblade that walks, targets and presses keys, five `arena-bot` players. 20 s from the fight's first seconds.
- **Replay**: the same production page, but the engine's module replaced by one that hands over the recorded states of such a match, one per frame (2,550 states, four or more fighters alive, median 12.9 KB). The same input every run, so builds compare fairly.
- The page's part is timed inside the page (5 µs clock), style, layout and paint from Chrome's trace. An *update* is a state whose React work is clearly above the nameplates' (the ordinary HUD was delivered); *other* frames redraw only the plates and what animates.

## Before

Game, ms (mean / 95th / longest):

| | WebGL2 | WebGPU | WebGL2, 4x slower |
| --- | --- | --- | --- |
| Engine writes the state | 0.10 / 0.18 / 0.4 | 0.10 / 0.18 / 0.3 | 0.78 / 1.02 / 1.2 |
| Crossing (text decoding) | 0.02 / 0.03 / 0.2 | 0.02 / 0.03 / 0.1 | 0.08 / 0.19 / 0.2 |
| Parsing | 0.05 / 0.07 / 0.2 | 0.05 / 0.06 / 0.1 | 0.27 / 0.41 / 0.8 |
| **State's way, whole** | **0.17 / 0.26 / 0.5** | **0.16 / 0.26 / 0.4** | **1.13 / 1.60 / 1.8** |
| Checking, comparing, feeds | 0.09 / 0.19 / 0.5 | 0.08 / 0.18 / 0.8 | 0.90 / 1.40 / 5.0 |
| An update: script | 2.9 / 5.9 / 9.0 | 2.8 / 5.8 / 17.3 | see below |
| An update: style to paint | 4.5 / 7.0 / 13.5 | 4.4 / 7.1 / 9.6 | |
| **An update, whole** | **7.4 / 10.8 / 20.4** | **7.2 / 10.3 / 20.7** | |
| **Every other frame** | **2.0 / 3.1 / 8.6** | **2.0 / 3.0 / 6.4** | |
| Style, layout and paint per frame | 2.2 | 2.2 | 31 |
| Main thread per frame, game and all | 8.0 | 7.7 | 103 |
| Garbage, MB/s | 38 | 52 | 16 |
| Longest collection | 4.2 | 3.9 | 15 |

State size: median 13 KB, largest 17 KB (26 KB with many log lines). At 4x slower the game ran at 10 frames/s, so nearly every frame was an update; React took 13 ms and style alone 21.5 ms of each.

So the state's way was already inside the aim of 0.3 ms. The cost was what the page did with it: about 2.7 ms of an 8 ms frame.

## Where it went

A script profile, an allocation profile and Chrome's style invalidation trace of the replay:

1. **Icons looked up by searching every file name** (`iconImage`), by every unit frame at every update: the largest single cost in script and 18 of 53 MB/s of garbage.
2. **Aura shades in a 120 ms transition started again at every update**: about 21 elements restyled and laid out at every frame, the screen's rate.
3. **Every action slot and aura icon drawn again at every update**, each with its tooltip's wiring, though almost none had changed.
4. **Nameplates moved by `left` and `top`**: laid out and painted again at every frame.
5. Looping flickers and drains (bar sparks, hit trails): Chrome restyles every running animation at every frame while the page draws each frame anyway.

## After

The changes are in [ADR 0204](../decisions/0204-hud-updates.md). The same recorded match, builds in turn, the middle of three rounds, ms:

| Build | Update, whole | 95th | Other frames | Garbage, MB/s |
| --- | --- | --- | --- | --- |
| Before | 6.86 | 10.6 | 2.05 | 51 |
| + icons looked up once | 6.40 | 10.1 | 2.05 | 35 |
| + aura shades in steps, auras compared | 4.96 | 8.0 | 1.78 | 33 |
| + action slots by their view | 4.57 | 7.6 | 1.81 | 23 |
| + nameplates moved, not laid out | 4.46 | 7.3 | 1.70 | 23 |
| + sparks ten times a second | 4.09 | 6.6 | 1.52 | 23 |
| + trails by transform | 4.08 | 6.6 | 1.44 | 23 |

The last two rows come from a later run, in which the row above them measured 4.41 and 1.68. A round differs from the next by about 0.1 to 0.2 ms.

At 4x slower, the same replay (two rounds): an update 40.3 → 26.8 ms, script per frame 5.1 → 2.7 ms, other frames 7.4 → 7.9 ms (no gain), states over 8 ms of script in 15 s 185 → 51.

In the game, one run each, so the fights differ:

| | WebGL2 | WebGPU | WebGL2, 4x slower |
| --- | --- | --- | --- |
| State's way, mean / 99th | 0.15 / 0.28 | 0.14 / 0.27 | 1.16 / 1.82 |
| An update, mean / 95th / longest | 4.1 / 6.6 / 8.4 | 3.9 / 5.9 / 8.1 | 42.5 / 84 / 96 |
| Every other frame | 1.44 | 1.21 | 24.1 |
| Longest script for one state (before: 9.0, 17.3, 122) | 5.8 | 5.7 | 64 |
| Garbage, MB/s | 20 | 30 | 7 |
| Longest collection | 3.1 | 3.1 | 10.7 |
| Frames per second (before: 117, 119, 10) | 139 | 150 | 15 |

The test page (`web/dev/hud.html`) cannot run in a production build as it is: its made-up chat server uses a test helper React leaves out, so the 10 to 11 ms measured there earlier came from a development build. With that helper replaced outside the repository and a made-up update every 80 ms, all main-thread work an update causes, the effects it starts in the frames after it included, went from 29.4 to 14.4 ms. That is another measure than the ones above.

## Tried and left out

- Unit frames measuring their art from a timer instead of inside an update: Chrome's forced layout only moved elsewhere (4.27 against 4.30 ms; at 4x slower 26.3 against 26.2).
- Hiding diminishing-returns badges or cooldown sweeps altogether saved nothing (2.85 against 2.86 ms a frame), so they were not touched.
- What is left: with every animation off, a frame's work fell from 2.86 to 1.81 ms; that part is the effects' look.
