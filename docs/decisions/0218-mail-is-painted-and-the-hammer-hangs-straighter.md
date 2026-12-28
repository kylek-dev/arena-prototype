# ADR 0218: Mail is painted, and the hammer hangs straighter

Date: 2026-12-28. **Status: proposed.** The user chose the design (Ashen Penitent, picture 3 of the Sunwarden's set), approved the rough set's shape, and allowed the hammer to hang straighter. How the finished set, the hammer and the man's version look in the game awaits the user. Builds on [ADR 0129](0129-gear-fits-every-body.md) and [ADR 0208](0208-shoulder-guards-follow-the-arm.md).

## Context

The Sunwarden's starting set is the first with mail: a mantle, a skirt to mid-thigh, a coif and two knees. Mail can be a texture, or rows of geometry. It is also the first worn under the Sunface Hammer, whose head leaned into the hip.

## Decision

- **Mail is a texture, its rings laid in real space.** `sunwarden/rings.py` lays rings of one size (5.4 mm across, wire 1.4 mm) over the smooth surface, for the dense model only; the bake turns them into normal, occlusion and color. So rings do not stretch with the texture layout and are the same size on every part.
- **Tried against modelled rows.** Both were filmed in the game's renderer at 1920x1080 from the game's camera. At that distance they look the same, and flicker the same on a standing fighter (mean change from frame to frame .064 against .065, highest hundredth 1.82 against 1.84, of 255). The rows cost 8,000 triangles more, on a chest of 11,400. The texture stays.
- **The sleeve goes with the leather.** Under the leather shoulder the shirt takes the leather's joints, as cloth under the Nightblade's plates does, and lies closer below it.
- **On the man, cloth is lifted off his skin** where his forearm, wrist or shin is fuller than hers (`off_skin` in `sunwarden/carry_over.py`), so that a hidden bracer or boot shows a whole cuff or hem.
- **Hidden faces may be taken away.** The gate wanted every piece closed. `opened` in a set's `reviewed.json` now allows a piece a counted number of open edges, with the reason. Without it nothing changes for the other sets.
- **The hammer on the back** (`assets/data/visuals/weapons.toml`): tilt 28, lean -3 (was 22 and 12), and 12 cm higher. Straightened alone it would stand 12 to 20 cm off the back to clear the hips. It hangs so with every outfit. The model is unchanged, and so is the drawing of daggers: the hammer has no such clip, it changes place at once.

## What was measured

- Widths from the front against the picture, in its pixels: chest 345 of 348, above the belt 317 of 321, belt 326 of 328, hips 422 of 422, skirt 461 of 464.
- 43,756 triangles seen of 50,330 (budget 52,000), on both bodies.
- The gear gate passes on both bodies over the clips a Sunwarden plays, highest shoulders included. 36 places on her and 37 on him are reviewed exceptions, each looked at close up.
- Hammer to body, standing, with this set: head 34 mm off, haft 50 mm. Nearest while strafing: 4 mm. With the Gladiator's set the head sinks in 11 mm at the worst moment of a strafe.

## Known faults

- In the man's deepest landing a small tongue of the left sleeve shows at the leather's rear corner for a moment.
- In the two-handed blow the hammer's haft passes through the tabard for a moment. That is the weapon's clip.
