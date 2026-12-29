# ADR 0218: Mail is painted, a brow band presses the hair, and the hammer hangs by its handle

Date: 2026-12-28. **Status: proposed.** The user chose the design (Ashen Penitent, picture 3 of the Sunwarden's set) and approved the rough set's shape. Shown the finished set, the user refused its hood ("a lot of issues", wanted something "significantly smaller/more subtle") and picked a narrow iron brow band from new pictures, and asked for the hammer to hang by the middle of its handle, as the staffs do. On 2026-12-29 the user accepted the brow band and said of the hammer: "hammer is too low now". It was raised 14 cm. How that height and the man's version look in the game awaits the user. Builds on [ADR 0129](0129-gear-fits-every-body.md) and [ADR 0208](0208-shoulder-guards-follow-the-arm.md).

## Context

The Sunwarden's starting set is the first with mail: a mantle, a skirt to mid-thigh and two knees. Mail can be a texture, or rows of geometry. It is also the first worn under the Sunface Hammer, whose head leaned into the hip.

## Decision

- **Mail is a texture, its rings laid in real space.** `sunwarden/rings.py` lays rings of one size (5.4 mm across, wire 1.4 mm) over the smooth surface, for the dense model only; the bake turns them into normal, occlusion and color. So rings do not stretch with the texture layout and are the same size on every part.
- **Tried against modelled rows.** Both were filmed in the game's renderer at 1920x1080 from the game's camera. At that distance they look the same, and flicker the same on a standing fighter (mean change from frame to frame .064 against .065, highest hundredth 1.82 against 1.84, of 255). The rows cost 8,000 triangles more, on a chest of 11,400. The texture stays.
- **The sleeve goes with the leather.** Under the leather shoulder the shirt takes the leather's joints, as cloth under the Nightblade's plates does, and lies closer below it.
- **On the man, cloth is lifted off his skin** where his forearm, wrist or shin is fuller than hers (`off_skin` in `sunwarden/carry_over.py`), so that a hidden bracer or boot shows a whole cuff or hem.
- **Hidden faces may be taken away.** The gate wanted every piece closed. `opened` in a set's `reviewed.json` now allows a piece a counted number of open edges, with the reason. Without it nothing changes for the other sets.
- **The head piece is a narrow forged iron band**, 21 mm high and 2.3 mm thick, level round the brow, with eight small rivets and one stud. `sunwarden/brow.py` makes it on each body's own head: just over the bold brows, 1 mm or more off the skin of every face, 3.6 mm off the skull at the sides. The mantle got the picture's low collar of brown leather, since no hood covers the neck now, and its mail goes up to that collar. The ends of the one cut that reaches into it (Shag) stay inside.
- **A band presses the hair; it does not hide it.** The head piece's file tells a `bind`: the band's inner face, the skin under it, how thick hair may lie between. The client moves the points of each hairstyle once, as it does for a lowered hood (`Tuck`): under the band they lie inside it, in their order, and swell out again above and below. A high ponytail, tied over the band, falls outside it. No hairstyle is cut or changed, and it is whole again when the slot is hidden. `bound` in `scripts/gear/kitpose.py` does the same for pictures. A new hairstyle needs nothing, unless it is tied over the band (`loose` in `brow.py`).
- **The hammer on the back** (`assets/data/visuals/weapons.toml`) hangs by the middle of its handle, on the spine as the staffs do ([ADR 0127](0127-class-weapons-swings-tints-and-clips.md)), slanted 38 degrees as they are. The middle lies between the shoulder blades and mid-back, 14 cm higher than the first try at the staffs' height, which the user found too low: this weapon's weight is all at its lower end. Its head lies left of the small of the back, at the belt, and leans out 12 degrees to stay off the body. Heights 7 and 21 cm up were filmed beside it. It hangs so with every outfit. The model is unchanged, and so is the drawing of daggers: the hammer has no such clip, it changes place at once.

## What was measured

- Widths from the front against the picture, in its pixels: chest 345 of 348, above the belt 317 of 321, belt 326 of 328, hips 422 of 422, skirt 461 of 464.
- 37,007 triangles seen of 43,632 (budget 52,000), on both bodies.
- The gear gate passes on both bodies over the clips a Sunwarden plays, highest shoulders included. 34 places on her and 36 on him are reviewed exceptions, each looked at close up.
- The band's inner face stands 1.0 mm or more off the skin of every face. Of the ten hairstyles, only a few points of two (Waves, Shag) come 0.1 to 0.3 mm past the band's outer face.
- Hammer to body, standing and running: 36 mm or more on the bare bodies, 26 mm with this set, 24 mm with the Nightblade's, 13 mm with the Gladiator's. The left arm brushes the hammer, by up to 24 mm, in up to a fifth of the moments of her gaits (18 mm and an eighth for him).

## Known faults

- In the man's deepest landing a small tongue of the left sleeve shows at the leather's rear corner for a moment.
- In the two-handed blow the hammer's haft passes through the tabard for a moment. That is the weapon's clip.
- The hammer lies where the left arm swings back, so the arm brushes it in a run (see above). The handle's place on the spine was chosen over that.
