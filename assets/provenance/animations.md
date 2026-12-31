# Asset provenance: animations

## Shared universal strafe clips (2026-11-14)

`assets/animations/universal-strafes.glb`: two new in-place lateral cycles,
authored in Blender 5.3.0 Release Candidate via Blender MCP with OpenAI GPT-6.1
Sol assistance. The user requested missing left/right strafes that are
universal/shareable across bases, outfits and races, using neutral names.
Source rig and single baseline idle pose: Quaternius Universal Animation
Library 1 Standard, **CC0 1.0**. New gait curves and tiny skin carrier are
**MIT** with a notice alongside the library and in the production build.
No existing asset's license is changed.

The library contains only the shared 65-joint reference skeleton, two cycles
and a three-vertex carrier—no human, outfit, race or texture data, and no
proprietary game animations or motion capture. The authoring script scales
analytic leg poses to reference limb lengths and bakes ordinary glTF keys.
Source mannequins/downloads are not modified. No QAL race data is redistributed.
See [reuse instructions, hash, provenance and validation](../animations/README.md).

### Weapon moves (2026-12-18)

`assets/animations/weapons/meshy-human-male.glb` and `meshy-human-female.glb`: one dagger slash each, whole and from the waist up, on the finished kits' own skeletons, no mesh. **Motion: Meshy animation library, preset 219 "Right-hand Sword Slash"**, generated on the user's paid plan for this project's Meshy-made human female; chosen by the user, who decided to publish it here. Not original motion and not MIT. Fitted and retimed by `scripts/blender/motion_clips.py` (Anthropic Claude Opus 5.5 assistance). Meshy's terms do not state outright whether a library move may be published as a file of its own: see [the weapon moves' README](../animations/weapons/README.md) and [ADR 0139](../../docs/decisions/0139-weapon-swings-from-captured-moves.md). Posture reworked with the user on 2026-12-19 ([ADR 0140](../../docs/decisions/0140-hands-that-hold-the-weapon.md)). Since 2026-12-20 the female's is **preset 202 "Weapon Combo 1"** of the same library, on the same terms, reworked by `scripts/blender/power_slash.py` ([ADR 0144](../../docs/decisions/0144-a-slash-with-weight.md)); the skin weights of her shorts were evened by `scripts/finished_kit/hips.py`.

### Mended human kits and weapon holds (2026-12-19)

Both `assets/characters/kits/meshy-human-*/*.glb` were changed in place by `scripts/finished_kit/mend.py`: skin weights and normals round the shoulders, and the painted hem of the female's top. No new source: the paint is computed from the kits' own textures. `assets/data/weapon_holds.toml` is computed by `scripts/finished_kit/weapon_hold.py` from the kits and the Moonlit Voidblade. Both scripts were written with Anthropic Claude Opus 5.5 assistance; MIT.

### Stances and the female's face (2026-12-19)

`assets/animations/pairs/meshy-human-female.glb`: dagger cuts with both hands in turn, whole and from the waist up, on the finished kit's own skeleton, no mesh. Motion: Meshy animation library, preset 202, as the female's slash above; the left arm's cut and the ways between were posed as code with Anthropic Claude Opus 5.5 assistance, 2026-12-20, under the user's corrections in Blender. See `assets/animations/pairs/README.md` (ADR 0145).

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/side_run.py`, 2026-12-22: `Strafe_Left` and `Strafe_Right` are now computed from its own `Move_Forward`, with that clip's origin and terms (ADR 0173). No new source; Anthropic Claude Opus 5.6 assistance, accepted by the user in Blender.

`assets/animations/runs/meshy-human-female.glb`: her runs ahead, backwards and to both sides with a dagger in each hand, on the finished kit's own skeleton, no mesh. Legs, hips, spine and head are the kit's own `Move_Forward`, `Move_Backward`, `Strafe_Left` and `Strafe_Right`, with their origin and terms; the arms are computed by `scripts/finished_kit/dagger_run.py` from theirs, and backwards from her stance with both daggers drawn, 2026-12-22, with Anthropic Claude Opus 5.6 assistance, and accepted by the user in Blender. No new source; the new curves are MIT. See `assets/animations/runs/README.md` (ADRs 0172 to 0174). Also her jumps with daggers and with empty hands (`Dagger_Jump_*`, `Rest_Jump_*`, ADR 0175), posed as code from her stances `Dagger_Out` and `Dagger_Away` by `scripts/finished_kit/jump.py`, same date, assistance and terms.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/jump.py`, 2026-12-22: `Jump_Start` and `Jump_Land` are a new jump (ADR 0175) posed as code from the kit's own `Idle`, with that clip's origin and terms, with Anthropic Claude Opus 5.6 assistance under the user's corrections in Blender. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/backpedal.py`, 2026-12-22: `Move_Backward` is a new walk backwards (ADR 0174), its body and legs posed as code with Anthropic Claude Opus 5.6 assistance under the user's corrections in Blender, its arms and hands from the kit's own `Idle`, with that clip's origin and terms. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/slim.py`, 2026-12-22: arms and legs drawn in, and the muscles in the skin's and the shorts' colour and relief softened (ADR 0178). Computed from the kit's own mesh and textures, which keep their terms; no new source. Anthropic Claude Opus 5.6 assistance, chosen by the user in Blender. The same day `scripts/blender/even_stand.py` changed the stances in `assets/animations/stances/meshy-human-female.glb` to an even stand, computed from the accepted poses; MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/bends.py`, 2026-12-22: skin weights at armpits and elbows, and elbows up to 1 cm fuller, computed from the kit's own mesh (ADR 0179). The same day `scripts/finished_kit/jump.py` replaced `Jump_Start`, `Jump_Land` and `Jump` (now the loop of a long fall) in it, and `dagger_run.py` the jumps in the library of runs, with `Dagger_Fall` and `Rest_Fall` new there: posed as code from the user's own drawing, with Anthropic Claude Opus 5.6 assistance, accepted by the user in Blender. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/fingers.py`, 2026-12-31: the skin of her index and middle fingers, which had grown together, takes the shape of the male kit's fingers from `meshy-human-male.glb` (ADR 0228). Only positions and normals of `Body_Hands` changed. Computed from the two kits' own meshes, which keep their terms; no new source and no generator. Anthropic Claude Opus 5.6 assistance; the user's look at it is awaited.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/muscle.py`, 2026-12-22: a morph target `Muscle` on ten body pieces (ADR 0183), computed from the kit's own earlier mesh and relief and from seven shapes of the MPFB Blender extension 2.0.18 (`universal-female-` and `universal-male-young-maxmuscle-averageweight`, `l-`/`r-upperleg-muscle-incr`, `l-`/`r-lowerleg-muscle-incr`, `torso-muscle-dorsi-incr`), which the MakeHuman and MPFB projects publish as CC0. Anthropic Claude Opus 5.6 assistance; no generator was used. The human kits' `Brows_*` materials carry the tint `brows` (ADR 0181); no texture or model changed for it.

**Replaced by the entry below (ADR 0188).** Human female hairstyles (ADR 0182, 2026-12-23): `Hair_Braid`, `Hair_Bob`, `Hair_Pixie` and `Hair_Bun` are cut anew from the four busts generated in Meshy on 2026-12-17. `Hair_Ponytail` (the braid's combed hair, the bob's locks, a tie made in code), `Hair_Crown` (the braid's combed hair and its braid) and `Hair_LongLoose` (the bob, lengthened) are derived from the same busts. No new generation or third-party source. The `Hair_Scalp` stroke texture is drawn by `scripts/finished_kit/hair_edges.py` (removed since, ADR 0188). Anthropic Claude Opus 5.6 assistance and Blender 5.3.

Human female hairstyles (ADR 0188, 2026-12-23): `Hair_Waves`, `Hair_SideShave`, `Hair_Dreads`, `Hair_Shag`, `Hair_Mohawk`, `Hair_HighTail` and `Hair_LowBun` in `meshy-human-female.glb` replace the seven of ADR 0182. Each is cut from its own bust, generated with Meshy (Pro plan, 270 credits). Fitted, cut, reduced, unwrapped (xatlas) and painted by `scripts/finished_kit/hair_fit.py`, `hair_build.py` and `hair_install.py`; the painted scalp layer uses the kit's own head triangles. No other sources.

- Reference: refs/head_{front,side,back}.png, renders of the kit's own bald head (`scripts/finished_kit/hair_refs.py`). No outside image used.
- Concepts, nano-banana-2 multi-view image edits, 6 credits each: side shave 01a2a1e8-3c91-7138-a25b-373bef0a211e, then hair off the eye 01a2a1eb-73b9-7328-ac19-d9eee322fc33 (used); dreadlocks 01a2a1e8-4a56-7144-ac19-48464d7beaa5; long waves 01a2a1e8-5305-7095-9b3e-c6631d745dbc; shag 01a2a1e8-5d4a-7270-a800-c25deb82aff7, then calmer 01a2a1eb-7cfe-7740-af27-3b795fe1b86d (used); braided mohawk 01a2a1e8-68d8-765e-9db0-f95e32b98e29; high ponytail 01a2a1e8-74d7-74d9-9bb7-c7c792ff890d; big curls 01a2a1e8-8007-73ac-bf1f-43ee8864a17c (not chosen); low bun 01a2a1e8-8ba0-75f4-a69b-4f96b8195dd8.
- Chosen by the user: all but the curls. Sheets with two heads were cut apart (`split.py`, likewise not kept).
- Busts, Meshy 7.1 multi-image to 3D with the meshy-7 texture at 4K, 30 credits each: dreads 01a2a1eb-83ec-75a6-bb89-27e378ca7b3e; waves 01a2a1eb-8cdc-70bf-9361-2cbf5f793586; ponytail 01a2a1eb-957f-743a-8f45-3a2a5ef5c26a; lowbun 01a2a1eb-9edb-7781-a0fc-a9b7549ed70d; mohawk 01a2a1ec-342e-7498-b7f8-3e008539781a; sideshave 01a2a1ec-429c-72ed-b7cf-dcda2273d7d5; shag 01a2a1ec-4dac-7357-ac59-38e01934b489.

Human female faces and neck (ADR 0184, 2026-12-23): the face presets are mixed by `scripts/finished_kit/female_faces.py` from MakeHuman targets shipped with the MPFB add-on 2.0.18 (`data/targets`: cheek, chin, head, macrodetails, mouth, nose), CC0; no paid generation, no likeness of a real person. `scripts/finished_kit/neck_skin.py` evens the hard borders in the kit's own `Skin` and `Skin_Head` colour pictures, without new source material. Anthropic Claude Opus 5.6 assistance.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/braid.py` (removed since, ADR 0188), 2026-12-22: 156 triangles of the generated bust's back, left under the braid of `Hair_Braid`, taken away, and 74 over its own vertices that close the underside. No new source.

`assets/animations/stances/meshy-human-female.glb`: three standing loops with a pair of daggers (away, drawn, ready) and the five moves between them, on the finished kit's own skeleton, no mesh. Original motion, posed as code with Anthropic Claude Opus 5.5 assistance in a live Blender 5.3 with the user, who judged and corrected it frame by frame; no motion capture, generated motion or paid service. New curves MIT; they start from Idle (Quaternius, CC0). See [the stances' README](../animations/stances/README.md) and [ADR 0143](../../docs/decisions/0143-the-accepted-stances-and-a-face-that-moves.md).

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/face.py`: new eyelids, eye white, shapes of the eyes, lids, mouth and brows, the painted brows taken off the skin and turned into tintable strokes. No new source: the paint is computed from the kit's own textures, the shapes are computed from its own mesh. Same assistance; MIT for the new parts, the kit's own terms for what they are made from.

### Casting clips (2026-12-17)

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/shoulders.py`, 2026-12-20: two helper joints, `shoulder_l` and `shoulder_r`, and the skin weights round the shoulders handed to them (ADR 0145). No new source.

`assets/animations/casting/meshy-human-male.glb` and `meshy-human-female.glb`: six original keyframed clips each (a charge and a release for Rift Bolt, Sundering Lance and Fold Shut) on the finished kits' own skeletons, no mesh. Authored as code with Anthropic Claude Opus 5.5 assistance (`scripts/blender/cast_clips.py`, `cast_clip_keys.py`, Blender 5.3 headless), at the user's request, after concept frames the user approved; no motion capture, generated motion or paid service. New curves MIT; the skeleton and the Idle pose they start from are Quaternius', CC0. See [the casting clips' README](../animations/casting/README.md) and [ADR 0134](../../docs/decisions/0134-spell-performances.md).
AI assistance does not establish exclusive rights. Human browser review is
pending despite numerical checks and Blender pose inspection.

`characters/units/ghoul.glb` (ADR 0230, 2026-12-31): eleven clips for the Necromancer's Ghoul on Meshy's own 24 bone skeleton. Bent and timed by `scripts/blender/ghoul/clips.py` from six captured motions of Meshy's library, 3 credits each, applied to the rigged Ghoul:

- `Idle` from motion 0, task `01a2cbef-fed0-779b-8004-5f154f561b0e`
- `Walk` from 669 "Slow Orc Walk", `01a2cbf0-2a1f-70cb-a984-4ba4f3aac805`
- `Run` from 512 "Male Head Down Charge", `01a2cbf0-5528-760a-a8d9-0293bf2d06d6`
- `Strike` and, bent to come from the side, `Strike_3`, mirrored for `Strike_2` and `Strike_4`, from 219 "Right Hand Sword Slash", `01a2cbf0-6b98-7117-8db1-8db4fd534727`
- `Rise`, mirrored for `Rise_2`, from 345 "Stand Up 2", `01a2cbf0-8290-746f-aa47-bb4a5ee4991c`
- `Death` from 8, `01a2cbf0-9995-763c-ad32-5527bd41a477`
- `Hit` is the idle pose, thrown back by code: no captured motion of its own
