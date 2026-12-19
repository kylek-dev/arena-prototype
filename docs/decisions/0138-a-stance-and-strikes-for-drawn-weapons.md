# ADR 0138: A stance and strikes for drawn weapons

Date: 2026-12-18. **Status: proposed (implemented on `auto/nightblade-animations`; the user has not seen it in the game).**

## Context

The Nightblade holds a dagger in each hand, but stood, ran, jumped and struck in the clips every body shares. The user saw the result in the game: the held blades cut the legs in the idle, the jump and the landing. Measured over every frame on both bodies it was worse: the running blades pass through the face, the shared strike through the shoulders, and the Cast gesture through the right hip. The shared strike is a punch, and a strike on the run froze the legs in it, so the body slid.

The user agreed the list on 2026-12-18: slashes (right, left, both), a heavy finisher, a throw, a spin, a crossed guard, and an armed idle, jump and landing, with the runs and strafes checked too.

## Decision

- **A stance.** `[classes.<id>] stance = "daggers"` in `visuals.toml`. While that class's weapons are in its hands, the body stands, runs, strafes, jumps and lands in clips of its own: the shared clips' legs and timing, with the arms solved again around the blades (how it stands, jumps and lands is amended below). Sheathed, it runs, strafes and steps back in the shared clips, and stands, jumps and lands in its own. On a body without the library every clip is the shared one. Gaits swap at the same step, since each pair has the same length; the idle starts again under a short blend.
- **Eight strikes.** Right, left, both, finisher, toss, reel, guard and the call (a charge and a release), asked by a look's `clip` (`dagger_right` and so on). The first frame is already wound up and the blade lands by 67 ms, because the rules apply an instant blow at once. The cost is that there is little wind-up to read.
- **The call was not on the agreed list.** It replaces the shared Cast gesture for the shadow techniques, because that one drives the right blade through the hip. Shroud the Eyes, the one timed spell, holds its charge.
- **Swings alternate hands.** Every second weapon swing plays the left hand's slash. Only the clip alternates so far; the drawn arc still sweeps one way.
- **Strikes over the legs.** A strike whose body moves or flies plays from the waist up, over the gait or the jump. A standing body lunges with its legs as well. One strike may change from one to the other half way, and keeps its time. This uses a second node for the same clip in the animation graph, with the hips and legs masked out and a weight that drowns the gait above them. The spin takes the legs on the run as well, since it turns the whole body.
- **Data, not mesh.** One library a body in `assets/animations/daggers/` (17 clips, about 367 KB each; 25 since the amendment below), added after the casting library when `scripts/character_kits.py` prepares the browser's files. Keys in code, no motion capture, no generated motion, no credits.

## Amended 2026-12-18: three ways to stand, and the moves between them

The user found the first stance not good enough and showed two videos of how it should feel: ready to attack with the weapons out, an idle with them out, and an idle with them away. The videos were looked at for posture, weight and timing only. Every key here is our own, and no frame of them is in the repository.

- **What decides it.** For every fighter, the roster the client draws. For the local player also their own choice to sheathe, which only their client knows. A spectator has no such choice: fighter 0 is somebody else's there, and is drawn like the others.
  - **Ready**: the fighter is engaged with an enemy (`Combatant::engaged`, [ADR 0099](0099-melee-auto-attacks.md)). Wide, low and side-on, the left blade upright before the chest, the right one low by the hip, with a slow bounce.
  - **Out**: the weapons are drawn and nobody is engaged. Upright, the weight on one hip, the blades low.
  - **Away**: the weapons are on the back, where the user accepted them. The same feet, empty hands.
- **An engaged enemy draws the weapons.** Whatever the player chose, they are in the hands while the engagement lasts, for every class with a weapon. When it ends the player's own choice holds again. Pressing an ability or the attack still counts as choosing "drawn", as before, so after a fight the weapons usually stay out until the player puts them away. Another player's choice is not sent over the network: theirs are drawn.
- **Moves, not only blends.** Five short clips join the three: into ready (0.40 s), out of it (0.65 s), draw (0.80 s), draw into ready (0.66 s) and stow (0.90 s). The feet step instead of sliding. A change of mind goes back from where the body is, where the stance has the move the other way: into ready and out of it, draw and stow. The draw into ready has none. It runs to its end, and the body relaxes and stows from there.
- **An attack with the weapons away.** The page draws the weapons first and then sends the attack, so the enemy is engaged a frame later, or online a round trip later, with the relaxed draw already under way. It goes over to the draw into ready at the same point of the arms' way (`Crossing` in `stances.rs`), so each dagger still changes hands once. In the first 0.27 s the feet have not moved in either draw, and the rest is simply the other clip. Until 0.65 s the arms go on in the other clip while the legs take the step into ready under them. After that the arms are nearly down, and the step into ready plays whole. From the engagement to the stance takes 0.40 to 0.66 s, whenever it comes.
- **Draw and stow.** Both hands reach over the shoulders to the hilts. Each weapon changes between the back and the hand at the moment its own hand is there (`takes` in the keys, `Passage::takes` in the game; a test compares them). On the run only the arms do it, over the legs.
- **A strike never waits.** It cuts any move short, with the weapons in the hands on its first frame, and ends in the ready stance. If nobody is engaged by then, the body relaxes from there.
- **Better moving clips.** The run, the strafes and the steps back keep the kits' legs, length and footfalls, with the spine and arms keyed again: the shoulders now turn against the hips. The jump and the landing are keyed whole, feet included, because the kits' own landing floats above the floor. A landing ends in the stance it lands in: an enemy engaged or let go during it changes the stance when it is over.
- **Where it lives.** `stances.rs` holds the state and the table of moves, and is meant for more classes: a class adds a `Stance`, its clips and its moves. `armed_clips.rs` keeps what plays over the legs.
- **Filming it.** `cargo run -p arena-proclab -- --vfx-lab nightblade --stances --female --camera front --film DIR` plays every stance, move, gait, jump and some strikes on one timetable.

The library is now 25 clips and about 553 KB a body (it was 17 and 367 KB), downloaded once per body.

## Consequences

- Another armed class needs its own stance and library; `Stance` and `ClipName` are where they go. Nothing is shared between weapons yet.
- Every kit download grows by the library, whichever class is played. It is fetched once per body.
- The clip order in the file is a contract between `character_kits.py` and `Clip::ALL`; tests read both.
- Still missing for the Nightblade: a stealth crouch, a sprint and a blink step (agreed to wait).

## Checked by

- `scripts/blender/dagger_clips.py --check`: casts rays along both blades against the skinned body on every frame of every clip, and every strike laid over each gait and the jump at three phases, and the draw into ready over the step from several moments of it; also planted feet. It exits with an error, and writes nothing, when a blade cuts. All clear on both bodies.
- `tests/unit/test_casting_clips.py`: names, order, size, the skeleton, that strikes end in the ready stance, that every move starts and ends in the stances it joins, that loops close, that standing feet stay put, that the call's hold closes, that the gaits keep the kits' own legs, and that the game and the clips agree on how the pair lies on the back and when it is taken, and that the two draws hold the same arms where the game goes from one to the other.
- `stances`, `armed_clips`, `held_weapon`, `spell_clips` and `character_animation` unit tests: the table's times match the shipped files, strikes hand over between whole body and waist up, and the stance follows the sheathed state, the class and the kit.
- Films in the VFX lab. Nobody has judged it in the browser.
