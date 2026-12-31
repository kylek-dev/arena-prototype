# ADR 0229: A quicker hub

Status: accepted 2026-12-31 (the user, in the game: "yes, might need to revisit fps in the future but its fine for now"). Builds on [ADR 0195](0195-black-minster-hub.md), [ADR 0161](0161-gpu-occlusion-culling.md) and [ADR 0224](0224-peaks-above-a-sea-of-fog.md).

## Context

On arrival in the hub a frame took about 7 ms in WebGPU at High (1920×1080, RTX 3070 Ti), nearly all of it the graphics card's. The aim was under 5 ms, without a visible change and without another smoothing mode for High. Timing each pass showed where it went: 4.5 ms drew solid surfaces, up to six times over for one pixel on the buildings, and 0.8 ms marched the hub's air (2.8 ms at Ultra).

## Decision

**Two of Bevy's shaders are changed as they load** (`quick_shading.rs`), so that they leave out work that shows in no pixel:

- A lamp out of a point's reach, or behind its surface, is left at once, and what all lamps share is computed once (`lamp_light.wesl`, the same formulas).
- A sun behind a surface is left before its shadow is looked up.
- The mist looks up the sun's shadow only where the sun would add 0.0005 or more to its color.
- The air is marched once, for the sun. Bevy also marched it for the fill light and for lamps, which give it nothing.

This holds while lamps have no size and no shadow, and only the sun lights the air. A test looks for others. If a new Bevy version words a shader differently, the test fails, and the game would draw it as it came.

**Solid things are drawn from outside only.** The hub's models said two-sided for everything, so the inside of every wall was shaded too. `scripts/hub/solid_parts.py` finds the materials whose parts are all closed solids and lists them in `models.json` (`oneSided`). For the church's dressed stone and trim it is told so by hand (`COVERED`): their few open edges lie inside other stone. Leaves, cloth with open edges, the ground and the Meshy props stay two-sided.

**Depth is drawn first where MSAA is on** (`depth_first` in `culling.toml`), in WebGPU only. ADR 0161 found a depth prepass not worth its cost for culling; here it saves shading.

## Measured

2026-12-31, headless Chrome without a frame limit, shipping builds of the code before and after, in turns. Mean frame in ms.

At arrival, one line for each run:

| | Before | Now |
| --- | --- | --- |
| High | 8.04, 7.11, 7.51, 6.89 | 4.49, 6.27, 4.29, 4.39 |
| Ultra | 8.39, 7.83, 7.79 | 5.57, 5.06, 4.78 |

The 6.27 was not seen again; other work was running on the computer in between.

Elsewhere, one run each:

| | Before | Now |
| --- | --- | --- |
| High: west, east | 5.29, 5.35 | 4.65, 4.71 |
| High: edge, church | 4.01, 7.71 | 3.45, 4.06 |
| WebGL2 at High: arrival, west, church | 4.21, 3.80, 4.56 | 4.16, 3.86, 3.97 |
| Practice arena at High (two runs) | 3.37, 3.33 | 3.54, 3.57 |

In the arena the card's part fell from 1.45 to 1.26 ms, but the frame waits for the processor there, and the depth pass gives it about 0.2 ms more to do.

What each gave the card at arrival at High, measured one after the other: lamps 0.8 ms, sun and mist 0.8, air 0.4 (1.6 at Ultra), one-sided solids 0.6, depth first about 0.2.

**The picture**, compared in one session with time held still, at arrival, west, east, the edge and in the church: the shaders change no pixel by more than 1 of 255, except 170 at arrival by up to 7. One-sided solids change at most 11 pixels of a view by more than 2, by up to 15. Depth first changes 2 pixels in one view, by up to 8.

## Tried and left

- The same shortening for the two suns: slower.
- One-sided crag, forge, mirror and fountain: 0.05 ms.
- One-sided trees and Meshy props: leaves went missing.

The hub's ground is a dense grid (27,700 triangles), whose edges MSAA shades again in the distance. A coarser one may give more.
