---
name: spell-vfx
description: "Use when making, redoing or judging how a Pitborn spell looks (effects, not icons or animation): one spell, a group, or a whole class run without the user choosing each one ('do the Nightblade's visuals', 'make the next class like the Riftcaller', 'this spell looks too clean/cartoony'). Covers the class's visual language, writing [fx.*] looks and emitters, filming in the VFX lab, the checks and the independent review that stand in for the user's eye, endings, tests and docs, and the order of a whole-class run, which ends with the spell-sounds skill."
---

# Spell effects

How the Riftcaller's 23 looks went from "basic, cartoony" to "INSANE i love it" and a pass on the whole kit (2026-12-18). The style is settled: **dark and cinematic, original**. The user should see finished classes, not drafts, so the judging they did is written down here for you to do.

- `references/taste.md`: what they praised, what they refused and why. **Read it before designing anything.**
- `references/whole-class.md`: running a class from start to finish alone, with the Nightblade's brief.
- ADR 0130 (looks, emitters, the lab), 0132 (covering glow, ribbons, sheets, lights, the rough kit, openings and endings), 0133 (shake), 0134 (body performances). The format's reference is the comments in `assets/data/visuals/shared.toml` (looks at the top, emitters below the shared looks).

## One spell, start to finish

### 1. Know what it does

Read its entry in `docs/classes/<class>.md` and in `assets/data/classes/<class>.toml`: cast time, range, area, what it lays and for how long, what ends it early. Write one line that says what a player must be able to tell from the picture alone ("this one is stunned, for 3 s"). Effects never change a rule, a number or a timing.

### 2. Design it in three beats

Before numbers, write: **silhouette** (nameable in three words, unlike any other spell of the class), **matter** (what it is made of), and the **beats**: gather → strike → what is left. Compare with the approved sheets in `~/dev/pitborn-gen/vfx-approved/` (one strip a spell and camera) and the notes in `~/dev/pitborn-gen/vfx-reference/NOTES.md`. Both are private: never commit them, and never copy another game's spell.

### 3. Write it

Tune in a small Python source and let the tool write the TOML:

    python3 scripts/vfx/write_looks.py <scratchpad>/<group>.py [--part nightblade/blades.toml] [--visuals TRIAL-FOLDER]

Its docstring shows the form. One group is one marked block in one file of `assets/data/visuals/` (`--part`, needed for a new group; a new file is fine), so agents on different groups do not collide; give emitters a short prefix of the spell (`tc-cut`). It takes the old look out and refuses an emitter nobody uses, as the client does. Copy a good part from an approved look and change it, rather than inventing one: look in `assets/data/visuals/riftcaller/`.

**Nothing turns with the camera** ([ADR 0221](../../../docs/decisions/0221-effects-stand-in-the-world.md); the user's word on the Gladiator and the Sunwarden, and the way for every new class). Never one picture that faces the eye. Instead:

- **A wound or burn on a body**: painted into its skin, on the side it was struck from.

      impact = { emit = [...], duration_ms = 620, mark = { regions = ["chest", "abdomen", "trunks", "armor"], pattern = "wound", color = "ember-3", deep = "ember-2", gloss = 0.8, glow = 0.0, opacity = 1.0, spread_ms = 400, fade_ms = 200, wound = { length = 0.6, width = 0.085, tilt = 24.0, runs = 0.16 } } }

  It lasts as long as the impact. One that stays with an aura is the same table as the look's `skin`. `wound` also takes `axis` (the middle of the limb in the rest pose: left, up, forward) and `radius` (its thickness; the chest is `[0, 1.25, 0]`, 0.17), `turn`, and `count` with `apart` (several cuts, one after another). It opens in the first fifth of `spread_ms`, and what runs from it takes the rest. A burn is `pattern = "burn"` with a `stamp` (`face`, `sun`, `melt`, `spatter`, `sink`) in the same table, `keeps = 1` for one that stays hot with an aura (`helmet` and `hair` only for `sink`); copy one from `assets/data/visuals/sunwarden/hammer.toml`. Glow 4 to 7: more is a flat white patch.
- **The flash of an edge**: `kind = "mesh"`, `mesh = "cut"`, `sprite = "rift-cut"`, `pin = true`, `offset = [0, 0, -0.3]` (toward the striker, or the body hides it), `tilt` as the blade went, 60 to 90 ms. `size` is its length.
- **A knock**: 10 to 20 `spark-streak` with `align = "velocity"`, `life = [0.06, 0.14]`, `speed = [4, 9]`, thrown `out` from the point, and a `light` if it matters. No star.
- **Dust, smoke, steam**: clouds of at most 0.6 m, about (old size / 0.6)^1.5 times as many, let go into the world (no `space = "local"`).
- **A furrow**: `kind = "particles"`, `align = "along"`.
- **A thing** (a blade, a shard, a stone): a mesh.

A new class gets its line in its own tests file: `none_turns("<class>", &[])` (`spell_vfx/tests/facing.rs`).

### 4. Film it

    scripts/vfx/film_looks.sh --assets LOOK            # --assets once a checkout
    scripts/vfx/film_looks.sh LOOK:game,impact,close LOOK2
    uv run --no-project --with pillow==12.3.0 --with numpy==2.2.6 \
      python scripts/vfx/film_sheet.py OUT.jpg target/vfx-review/film/LOOK-game ... 

About 13 s a film, one at a time (it takes the machine's lock itself). `--foe` films it as an enemy's. Trial looks: `ARENA_VISUALS=FOLDER` (a changed copy of `assets/data/visuals/`). The text file beside the frames gives the times of cast, release and impact. Crops for `--crop`: game `400,0,1180,520`, impact `100,0,1200,720`, close `150,60,1000,600`. Then **look at the sheet** with Read: the game camera first, uncropped at `--width 1280`, because that is what a player sees.

Then go round it: `arena-proclab --vfx-lab LOOK --film DIR --camera orbit` (`orbit-caster` for what is on the caster) goes once round in 2 s. Whatever keeps its face to you is wrong.

If the film shows nothing, the cast was refused: the test `the_lab_stands_a_caster_where_each_of_its_spells_is_allowed` (`vfx_lab.rs`) names spell and reason; add your class to its list.

### 5. Judge it against the list

Answer each with a frame number, not a feeling. One "no" is another pass.

1. At the game camera, can you tell within half a second who did what to whom?
2. Could you pick it out from the class's other spells by silhouette alone?
3. Does it hold its colour over the **pale sunlit** floor as well as the shade?
4. Is anything a perfect circle, an even rim, a clean pane, evenly spaced, or a straight guide line? (Refused every time.)
5. Is there one dominant colour with a white-hot heart, and real dark beside it?
6. Does the strike have one or two near-white frames, then fall away quickly?
7. Does light fall on the floor and bodies?
8. Is everything from the gather gone once it is released, and everything gone within 1.2 s of the end?
9. Can you still see the character, its face and its feet through a lasting effect?
10. Does a control show for its whole length, on the right unit, and stop the moment it ends?
11. Is an area's edge where the rules put it, for friend and enemy?
12. Is it as big as it is important? A spell pressed every second is small and quick.
13. Put beside Sundering Lance and Fold Shut on one sheet, does it belong to the same game?
14. With the camera going round, does every wound stay on its body and every cut, crack and cloud where it was made?

### 6. A second pair of eyes

You made it, so you see what you meant. Give a fresh agent **only** the sheets, the approved sheets, the spell's one line from step 1, `references/taste.md` and the list above; ask for the three worst things, each with a frame number, and a verdict of *ship* or *again*. Do not tell it what you were going for. Fix the worst of what it names and film again.

Then compare blind: give another fresh agent the old and new sheets as A and B, in random order and without saying which is new, with the spell's one line, `references/taste.md` and the list. Keep the new version only if it wins; otherwise go back to the old one. This applies to looks only: how a body moves is judged by the user.

Two rounds at most. If the second still ends in *again*, stop, keep the better version and say in the final report what falls short.

### 7. Openings and endings

Anything that lasts needs `aura_end` or `ground_end` (broken pieces, ≤1.2 s) and an area a `ground_open`. Instant spells show on dummies and with nobody hit (ADR 0132's amendment). Nothing may claim what did not happen: a purge that took nothing shows no shell coming off.

### 8. Finish

- Tests beside the old ones in `crates/arena-client/src/spell_vfx/tests.rs`. Tests that name parts of the old `[vfx.*]` looks must be rewritten to check the same promise on the new look, never deleted.
- Once, after the last edit: `./scripts/check.sh` (it includes the client tests; while working, run only the `spell_vfx` ones), then the WASM Clippy for WebGL2 and WebGPU and `./scripts/build-web.sh`, `npm run build`, each under `scripts/with-lock.sh`.
- Update the class's doc, `docs/ui-review/class-<class>.md` and the browser scenario in `docs/scenarios/class-<class>.md`.
- Cost, for a spell with many parts: `arena-proclab --bench`.
- Copy the finished films' sheets to `~/dev/pitborn-gen/vfx-approved/` only **after the user approves**. That folder is the standard; a draft in it lowers the bar for every later class.

## When the user comments

Change exactly what they named and nothing beside it. "Visual was good just needed the lines removed not a redesign" was said once; do not earn it twice. Add what you learned to `references/taste.md`.
