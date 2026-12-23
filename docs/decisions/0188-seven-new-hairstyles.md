# ADR 0188: Seven new hairstyles for the human female, from busts of their own

Date: 2026-12-23. Status: proposed. Replaces the styles of [ADR 0182](0182-hairlines-and-more-hairstyles.md); its rules for weights stay in part.

## Context

The user on her hairstyles in the character creator: "The hair styles did not hit the mark. They are buggy, and I can see flaws in the UI and also not unique enough." Four of the seven came from old busts and three were put together from their parts. The outline of each was drawn on an unrolled head and cut there, so an edge could only be as good as that drawing.

Seven new busts were generated on her own bald head, and the user approved their pictures: long waves, a side shave, dreadlocks, a shag, a braided mohawk, a high ponytail and a low bun.

## Decision

Human female only. The male, the undead and their hair stay as they are.

- **Where the hair stands is measured, not drawn.** The bust's bare skin is drawn onto hers, and the hair goes along. What then stands more than 1 mm clear of her skin is the piece; its edge is sunk 0.6 mm into the skin.
- **The rest is painted on her scalp.** A layer of the head's own triangles, 0.5 mm above them and with the same weights, carries the bust's hairline, baby hair, partings and shaved sides, with alpha. It cannot slide on the head. Both pictures take their colour from the same paint, so the piece's edge does not show against it. Shaved sides are stubble in this layer and take the hair colour.
- **Leather, cords and pins keep their colour.** They are a primitive of their own with the untinted material `Hair_<Style>_Band`.
- **Stubble is thin.** It covers the skin by at most 64 %, so it reads as shaved hair in white as well as in black. A dense layer looked like a white cap.
- **Locks full of slits are closed first.** The dreadlocks and the shag are turned into one solid surface before they are cut, or every slit in the generated mesh shows as a hole.
- **More triangles where it shows.** ADR 0053 gives a hair piece 8,000. Hers may take up to 14,000. One style is worn at a time.
- **Hair follows muscle.** Hair that lies on shoulders, chest or back carries a `Muscle` target, so the slider does not push the body through it.
- **Retired styles resolve in the web client.** A hair option may name the ids it `replaces`. A saved character with one of them wears the successor and is not bald. The server does not check ids, so nothing changes in the protocol. The first style in `kit.json` is what a look without one gets: long waves.
- **One script installs them (`hair_install.py`)**, including the shares of the faces and of muscle, and changes nothing that is not hair.

## Consequences

- Triangles, painted scalp included: long waves 12,446, side shave 9,800, dreadlocks 13,752, shag 13,417, braided mohawk 11,440, high ponytail 10,568, low bun 10,652.
- The kit's GLB goes from 13,474,296 to 12,993,228 bytes, under its limit of 14,000,000.
- Long waves pass into her back and shoulders for moments in the strafe and the slash (up to 353 of its corners in the frames measured); no skin came through the hair in the pictures of those poses.
- The kit scripts need `xatlas` and `scikit-image` for Python beside what they needed before.
- The hair hangs by weights and does not swing.
- `hair_cut.py`, `hair_tex.py` and `hair_low.py` still make the male's hair and beards. `hair_edges.py`, `hair_rim.py` and `braid.py` are gone.
