# ADR 0086: Live fire, and the user's hay and grain

Date: 2026-12-10. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Builds on [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings) and [ADR 0084](0084-open-town-and-back-wards.md) (the user's models as inserts).

## Context

The user showed two close-ups and asked for real effects instead of fake glow:

- **The forge's hearth.** Its flames were three glowing cones on a glowing slab.
- **A hand cart.** Its load was three rounded yellow boxes.

The same fake flames stood in:

- the fireplaces of the tavern, the guild and the lantern house;
- the champion's pavilion brazier and the camp braziers;
- the candles of the guild's and the tavern's candle wheels.

The market stalls' goods drew one jar colour in five from the fire material, so those jars glowed.

## Decision

### Fire is drawn by the game

- **Designs mark fires instead of modelling them.** `effect(kind, at, size)` in `build_procedural_building.py` records a fire. The build exports it as an empty node named `fx-<kind>`, scaled to its size.
  - **`fire`:** a hearth, the forge, a brazier; size is the bed's width in metres.
  - **`candle`:** size is the flame's height.
- **The effects in the town:**
  - the forge: two fires over its coal bed;
  - each fireplace and brazier: one fire;
  - the apothecary's cauldron: a small fire over its coals;
  - each candle: a candle flame.
- **What stays modelled:** the glowing coals and embers (coals do glow), and the logs and fire-dogs. So do glows that are meant to glow: lamps behind glass, the guild's cupola lantern, the mage tower's crystal and the cauldron's brew.
- **The client (`fire.rs`) draws them.**
  - **Finding them.** It finds the nodes as a model spawns and gives each a mesh of soft additive blobs, rebuilt every frame the way the Pulse lightning is. (Since [ADR 0233](0233-a-leaner-frame.md) the mesh stays and the graphics card moves it.)
  - **Flames.** Each fire has 26 flames that rise from points across the bed, sway, narrow to a tip and cool from yellow-white through orange to deep red. A dim glow fills the base.
  - **Sparks.** Up to nine drift up over a fire and twinkle out.
  - **Candles.** A candle burns as two nested teardrops that stretch and lean a little.
  - **Light.** A fire lights the room round it with a warm point light (2,600 lumens per metre of bed, reaching 7 m, no shadows) that breathes and licks.
  - **Statelessness.** Every particle is a pure function of the time and its index: nothing is simulated or stored.
- **Its range is limited.** Fires within 90 m of the camera are drawn and candles within 30 m. Their lights are on within 45 m, so only a few are lit at once (there are 11 fires in the town).
- **It works in both renderers.** It is unlit additive geometry with vertex colours, which WebGL2 and WebGPU both draw, and plain point lights, which both support. Bright cores exceed 1.0, so they bloom where the graphics settings have bloom on.

### Organic loads are the user's models

- **The hand cart carries the user's hay bales**, one along the bed and one across it, as inserts.
- **The goods piles carry the user's grain sacks.** The user made three in the Meshy app: a tied upright sack, an open one spilling grain, and a stack of three. Each has its full model's look baked onto its low-poly remesh (5k, 6k and 8k triangles). In each goods pile the tied sack stands on the low crate and the open one on the ground in front, in place of the rounded boxes and a barrel. The stack is built but not placed yet.
- **The wells are the user's.** The user made a well in the Meshy app (4.2k triangles, used as it came). The code-built `town-well` design now only carries it as an insert, on a paved stone apron, keeping its collision and the townsfolk's gathering spot. All five wells in the squares changed with it.
- **The market stalls' jars** draw wood instead of the fire material.

## Consequences

- **Thirteen models rebuilt:**
  - `emberfall-forge`, `gilded-tankard`, `adventurers-guild`, `lantern-house`;
  - `hollowroot-apothecary`, `champions-pavilion`, `camp-brazier`;
  - `market-stall-red`, `-blue`, `-gold`;
  - `hand-cart`;
  - `goods-pile` with the sacks;
  - and `town-well` with the user's well.

  The other forty were adopted as built (`--adopt`): the build script changed, but not what it makes of them.
- **A new effect is a new kind.** `effect` refuses unknown kinds. A kind needs drawing in `fire.rs`, for example smoke from chimneys or a torch.
- **The fire is procedural, not hand-painted.** If the user wants a painted or photographic look later, a flipbook texture could replace the blobs without touching the designs.
