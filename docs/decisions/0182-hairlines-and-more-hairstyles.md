# ADR 0182: Clean hairlines, and three more hairstyles for the human female

Date: 2026-12-23. Status: accepted by the user from rendered pictures, 2026-12-23; the look in the game is pending. Its seven styles are replaced by [ADR 0188](0188-seven-new-hairstyles.md), and the scripts named here (`hair_rim.py`, `hair_edges.py`) are gone.

## Context

The user found the edges of her hairstyles "very rough and jagged especially around the ears and the hairline" and asked for a few more styles. Seen close up, the causes were:

- The edge you saw was not the piece's edge. It was sunk 1.2 mm under the skin at a shallow angle and then reduced, so the visible line was where coarse hair triangles crossed coarse head triangles: steps and notches.
- The space cut round the ears followed the triangles.
- Nothing led from hair to skin, and beside the braid the flat scalp layer showed past the hair.
- Where paint decided what is hair, the shade in a fold counted as skin: slits in the locks, skin and slivers behind them.

## Decision

Human female only. The same generated busts, cut anew; no new generation.

- **The edge is drawn, not found (`hair_rim.py`).** The head is unwrapped to a plane, the hair painted on the bust gives an outline, and the smoothed outline is where the piece is cut. It goes round the ears. The hair thins towards it, and after the reduction the edge's corners lie on the head's own triangles.
- **A painted hairline.** A ribbon of fine strokes on the skin fades out about 5 mm in front of the edge. It uses the alpha-blended `Hair_Scalp` material the kit already had, so nothing new for WebGPU or WebGL2.
- **Folds stay closed,** needle triangles are turned, and scalp under a parting or a lock standing off at the temple is painted as roots.
- **No part shares its paint.** A piece's charts are tested after unwrapping, and one that lies over itself is split (`uv_overlap.py`). The first braid of this work had two spoiled lobes from that.
- **The edge keeps to the skin when the head moves.** Hair combed to the head takes its weights from the skin of head and neck together. Taken from the head alone, as before, the nape's edge slid up to 27 mm over the neck when the head turned 45 degrees, and broke into steps. Corners by the skin are fitted to it through turns and nods (`hair_turn.py`).
- **Free locks go by the head alone,** and further down by neck and back, in that order over about 25 cm; a braid is turned slice by slice. Raised arms do not pull them.
- **Hair is drawn from both sides,** so the inside of a lock is hair and not a hole.
- **Three new styles** from the parts there are: a high ponytail (the braid's combed hair, the bob's locks as a tail), a crown braid (the braid laid round the head) and long hair (the bob let down over the back). Ids `Hair_Ponytail`, `Hair_Crown`, `Hair_LongLoose`; `Hair_Long` is taken by an older kit.
- **One script puts them in (`hair_edges.py`)** and touches nothing that is not hair.

## Consequences

- Seven styles instead of four; the kit's file grows, since each new style brings a 1024 colour and normal map. Braid and bob stay at 2048 as before, the others at 1024. Every piece is within 8,000 triangles.
- Double-sided hair costs some fill; only one style is shown at a time.
- An undercut (long on one side, cropped on the other) was tried with the male's crop on her head and left out: the crop's locks end in cut flaps at the parting. It needs a bust generated for it, as would curls, dreadlocks or anything else whose locks none of the four busts has.
- The hair hangs by weights and does not swing. In deep neck bends some locks still pass into the neck or shoulder.
- The hair's weights are read from the kit it is put into, so `hair_edges.py` runs again after any change to the weights of head or neck, and a script that adds face shapes to the hair runs after it.
- `hair_cut.py` and `hair_tex.py` still make the male's hair and beards.
