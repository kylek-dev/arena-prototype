# A whole class, without asking along the way

The user wants to review a finished class once, in the game. Decide what can be decided from this skill; ask only what is theirs.

## Before starting

Needed from the user, in **one** question: a credit cap for the sounds (the plan's `budget`, spell-sounds skill). Never spend without it, and never raise it yourself. Everything else here costs nothing. Meshy concept pictures were useful for the first class's three hero spells and are optional; they need the user's yes as well.

Work on a branch from the current one, in a worktree. Commit each finished group. Do not push or open a pull request unless told.

## Animations come first

Effects and sounds are timed to the body, so a class that needs animations of its own gets them before any look. List them, get the user's yes to the list, then:

- **Author them as the casting clips are** ([ADR 0134](../../../../docs/decisions/0134-spell-performances.md)): keys in code, solved in Blender on every finished body's own skeleton, shipped as a library beside the kit. No credits, no outside motion.
- **Use the Blender skills** (`~/.claude/skills/blender-*`, when installed), loaded before the work, not after: `blender-animation` for posing, spacing and its `loop_check`; `blender-character-rigging` for stress poses at shoulder and wrist; `blender-rendering` and `blender-camera-framing` for the review strips; `blender-asset-qa` before calling a file done. Run their tools through `blender-core/scripts/run_in_blender.py`.
- **Pose with the weapon in the hand**: attach the shipped GLB to the grip socket and measure that no blade passes through the body on any frame, on every body, and with each strike laid over the gaits and the jump (`scripts/blender/dagger_clips.py --check`).
- **One look by the user**, in the game, before the effects are built on them. Then the rest runs without asking.

## Order

1. **Class language** (you, not an agent; everything after depends on it). One page in the class's doc: the hue and its white-hot heart, the dark, the matter, how damage, control, defence and movement differ, what it must not look like (the classes already done, above all), and a table with one row a spell: silhouette in three words, matter, size, beats. No two silhouettes alike. Film the old looks first (`film_looks.sh` on all of them, a few minutes) to see the staging works.
2. **One hero spell of each kind** (damage, control, defence), through every step of the skill. They set the class's standard. Do not start the rest until a fresh reviewer says *ship* on all three.
3. **The rest in groups**, one agent a group of five to seven, each in its own worktree, GROUP name and scratchpad folder. Give each the class page, the three hero sheets and this skill. Films queue on the machine's lock, so more than three agents only wait.
4. **The class together**: merge, film everything, one sheet with a row a spell. A fresh reviewer gets only this sheet and the spell names, and must match them; what it confuses is changed.
5. **Finish** as in step 8 of the skill.
6. **Sounds**: the spell-sounds skill, last, because it times each sound to its film.
7. **Put it where the user plays**: build the page the 8443 server serves, rebuild and restart the server if the rules changed, put films and one sound reel in the Review tab (`~/dev/pitborn-gen/command-center/review.json`).
8. **One report**: what to look at first, what you are least sure of (spells that needed a third pass, sounds near the floor), credits spent, checks run and not run.

## Stop and ask when

- a look needs a change to a rule, number, timing or the protocol;
- the credit cap would be passed;
- something needs a new model, an animation not on the agreed list, or a paid tool;
- two of the three hero spells fail three passes: the language is wrong, and the user should see it before 22 spells follow it.

## The Nightblade

Nothing here is approved yet except where it repeats the class's own doc.

- **Now:** built (2026-12-18), pending the user's look; its page is "How it looks" in docs/classes/nightblade.md. It holds a pair of curved daggers (the Moonlit Voidblade, dark steel with a violet line, since 2026-12-18), small at game distance: the cut itself must still be the picture, and should follow the blade. Every ability is instant except Shroud the Eyes (1.5 s, instant from the Veil), so there is almost no gather: the weight goes into the strike and what it leaves.
- **Its animations are built** (2026-12-18, [ADR 0138](../../../../docs/decisions/0138-a-stance-and-strikes-for-drawn-weapons.md)), pending the user's look in the game: a stance with its own gaits and jump, slashes (right, left, both), a finisher, a toss, a reel, a guard and a call. Each lands 67 ms after the cast; where the hands are is in [the clips' README](../../../../assets/animations/daggers/README.md). Film a strike with `--run` too: on the move it plays over the legs. Later, not now: stealth crouch, sprint, blink.
- **Seen on film (2026-12-18):** a thin white arc beside the caster, not on the target (Twinfang Cut, Quiet Severance); dots over a stunned head (Hiltfall); a clean violet hoop (Nightburst); a clean five-pointed star (Pall of Night); Become the Dark barely shows. In the lab Umbral Double's shade is a placeholder villager in a teal shirt: judge the effect round it, and tell the user it needs a body.
- **The floor is dark in shade and pale in sun.** Black smoke vanishes on the first and a faint glow on the second, so a dark shape needs a lit violet or steel edge. Film with `--back 12` too, by the lab directly, to see a target in the sun.
- **Two schools, two matters.** *Blade*: cold steel, `night-*`, thin and fast, strand ribbons sweeping round the body, white where they meet (`slash.jpg`). *Umbral*: dark ink-like smoke torn upward, violet only at its edges (`v2-shadow.jpg`). The old looks could not draw dark smoke because they were additive; `blend = "alpha"` can.
- **Accents from its doc:** ember seam on Quiet Severance and Dusk Verdict. Violet must not turn to wine pink.
- **Keep apart from the Riftcaller:** no blue-black glass, no cracked panes, no seams in the air. Its control is glass; this class's is shadow and steel.
- **Frequent and small:** Twinfang Cut (no cooldown), the swings, Crescent Toss. Quick cuts of 0.3 s, no shake.
- **Must read at distance for their whole length:** Hiltfall (stun), Nightburst (fear), Pinned Shadows (root), Shroud the Eyes, Severed Word. Nightburst's fear must not look like Hiltfall's stun.
- **Hiding rules (ADR 0112, 0127) are gameplay.** A unit hidden from a viewer draws nothing and sounds nothing; an effect stops as its unit slips into hiding. Draw the Veil's leaving burst must not point to where it went. Check Shadeslip, Moonrun and Shroud the Eyes from the enemy's side.
- **Keep:** Crescent Toss flies back to the hand (`returns`), and Umbral Double's shade repeats blows in the ability's own look, so a blow must work on a shade too.
- **Hero spells:** Quiet Severance or Dusk Verdict (damage), Hiltfall (control), Become the Dark (defence).
- **Learned building it:** a lasting state on a body that runs needs `space = "local"` (or the runner leaves it behind), plus a thin `world` trail. With `fit`, sizes and offsets are multiplied by the area's radius: a 0.95 puff in a 6 m zone is 5.7 m wide and is cut flat by the floor. One tuft sprite used everywhere makes every opening the same skirt of ink: vary its way (down, in, round, up). White only for the first two frames of a cut, then grey and worn. Ask a fresh reviewer for the states, not only the blows: the blows passed and the states did not. Before dropping a layer, look for it in `bend` as well as `sprite`.
- **Tests that pin old parts:** `every_nightblade_ability_has_its_own_look...` and `the_nightblades_signature_looks...` in `spell_vfx/tests.rs`.
