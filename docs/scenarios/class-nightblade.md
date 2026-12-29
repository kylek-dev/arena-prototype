# Scenarios: Nightblade

### Scenario 148

148. **Faint weapon swings and the Nightblade's abilities (pending human review, docs/UI-REVIEW.md, looks only):** rebuild the client and open `?vfxlab=nightblade` in both `&renderer=webgpu` and `&renderer=webgl2`; `?vfxlab=nightblade:fight`, `gladiator:fight` and `sunwarden:fight` show auto attacks alone. A swing leaves a faint short trace in its weapon's colours; each ability matches its line in docs/classes/nightblade.md; nothing lasting shows before its blade or flight lands, and everything lasting breaks up when it ends. Hollow Rend shows no Gloomscar seam beside its hole. Go round each effect with the camera while it lasts: wounds stay on the side they were cut and bend with the body, the stake, the blades, the slab and the ring of signs keep their place and direction, the black moon stays round, and no picture swings round with the view (ADR 0221).
