# ADR 0204: The HUD keeps the whole state and draws only what changed

Date: 2026-12-25. **Status: accepted in principle at the user's request 2026-12-25; result pending the user's review.**

## Context

The user asked whether events would be better than the interface getting the whole state all the time. Agreed: measure first, then use both where each pays. The numbers and the method are in [docs/research/hud-update-cost-2026-12-25.md](../research/hud-update-cost-2026-12-25.md).

They show that the state's way from the engine to the page (writing, crossing, parsing) takes 0.17 ms a frame in a full 3v3, already inside the aim of 0.3 ms. The cost was in what the page did with it: 7 ms for an update of the HUD, two thirds of it Chrome's restyling, layout and paint.

## Decision

- **The whole state stays, every frame.** It cannot go stale: a reconnect, a new map, a late join or a missed frame is put right by the next one. Real events (cast endings, combat log lines, combat text) already travel beside it, each with an id, repeated for about a second and taken once.
- **Draw only what changed.** An action slot reads a small view of the state (`features/action-bars/slot-view.ts`) and is drawn again only when that view differs. An aura icon compares what it shows (`sameIcon`).
- **Aura shades move in steps of 2%** instead of a 120 ms transition begun again at every update.
- **An icon's file is looked up once** (`iconImage`), not searched for among all files at every draw.
- **Things that move do not lay the page out again:** nameplates and names stand by `translate`, on whole screen pixels; a hit's trail shrinks by `transform`.
- **Sparks flicker ten times a second** from one timer (`runtime/spark-flicker.ts`), not as a CSS animation each. Chrome restyles every running animation at every frame while the page draws each frame.

No change to the protocol, the engine, or what a viewer may know.

## Consequences

- An update went from 6.9 to 4.1 ms on the same recorded match, every other frame from 2.05 to 1.44 ms, garbage from 51 to 23 MB/s. On this PC no state took over 8 ms of script. Slowed down four times, an update still takes 27 ms (from 40), and some states take over 8 ms.
- **The aim of 2 ms per update is not reached.** 1.4 ms is what any frame costs with the plates moving and the effects running; the rest is spread over many real changes (health, casts, auras, times), with no single large cause left. Less would mean fewer effects or drawing the HUD without HTML.
- A new fact shown on an action slot must go into `slotView`, a new one on an aura icon into `sameIcon`; otherwise it stays stale. `tests/ui/hud-updates.test.tsx` plays a match's changes and compares the open page with a fresh one after each.
- An endless CSS animation in the HUD costs style work at every frame. Prefer few, or slow steps.
- Small differences to the eye: sparks change in steps of 0.1 s, aura shades in steps of 2%, plates stand on whole pixels.

## Rejected

- Sending slow facts (names, class, kit) only when they change, or a flat binary form for numbers: at most 0.1 ms a frame, for a second path that can go stale.
- Hits and heals as new events: comparing two health values costs nothing measurable.
- Diminishing-returns badges and cooldown sweeps in coarser steps: no gain measured (2.85 against 2.86 ms a frame with them hidden).
- Measuring the unit frames' art outside an update: no gain.
- A new state library, or a HUD drawn on a canvas.
