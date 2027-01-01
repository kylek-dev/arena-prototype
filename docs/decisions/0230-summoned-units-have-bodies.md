# ADR 0230: Summoned units have bodies of their own

Status: accepted 2026-12-31 (the user, in the game: "might need to adjust animations in the future but its fine now").

## Problem

A summoned unit was drawn as the plain figure in its team's color, scaled down. The Necromancer's Ghoul wore a black cloth over it ([ADR 0226](0226-the-necromancers-grave-matter.md)). It moved like a player and showed team color through the slits. The Wildkeeper's Rootbound Hound needs a body next.

## Decision

- **A kind of unit names its model in the visuals data**: `[units.<kind>.model]` with the file, its height, the speed of its walk and run, the moment its strike lands and the bones its gait needs. The file has its clips by name: `Idle`, `Run` and `Strike` must be there; `Walk`, `Strike_2` to `Strike_4`, `Hit`, `Rise`, `Rise_2` and `Death` play when they are. A new unit needs a file and this table, no code. A unit without one keeps the plain figure, and so does one whose file cannot be read.
- **One module draws them everywhere** (`unit_body.rs`): hub, arena, practice, matches and the effects lab. All units of a kind share the file, its textures and one animation graph.
- **Its place wears no player's kit.** A practice or match roster names a look for more places than have a player, so a summoned unit could stand in a player's body. A unit with its own model is never given one.
- **The rules' times lead.** A strike is wound up so that the claw arrives on the tick the rules swing. A blow on the run moves only the upper body. Every other blow is the other hand's.
- **No two are in step.** Each unit has its own place in the idle and the run, stands about up to 15% faster or slower, is up to 4% larger or smaller (its stride with it), rises up to 0.12 s later on one arm or the other, and winds up each blow up to 16% faster or slower, from above or from the side. All of it comes from its place in the roster, so every viewer sees the same. The blow itself stays on the rules' tick.
- **The planted foot stays put.** The run is made for 6 m/s: each foot that bears weight is led straight back at that speed, with a deeper lean. At the rules' 7.2 m/s it plays 1.2 times as fast. What slips is 4 cm a step on the left foot and 2 cm on the right (measured from the clip at 7.2 m/s; before, 17 and 15).
- **It climbs out where it rose.** The rules let a new Ghoul run at once, so its body stays at the hole for 0.42 s and has caught up by 0.95 s. Its name plate, its mark and where it is clicked stay with the body, so for that first second they are behind its true place too: by about 3 m at most, at full run. The rules, and what hits it, use the true place.
- **A dead unit's body stays a moment.** The rules drop it at once; the client keeps the body out of the roster, so nothing can pick it. It falls, lies half a second and sinks. One spent by Ossuary Mantle falls three times as fast. One that Carrion Bloom bursts leaves no body.
- **The Ghoul keeps the skeleton it was captured on** (24 bones, not the players' 65). The motions fit its long arms without retargeting, and six at once have fewer bones to move. It cannot wear players' gear; nothing asks for that.
- **Its motions are captured, then bent** (`scripts/blender/ghoul/clips.py`): lower back, head forward, arms low, an uneven step. Only the flinch has no capture of its own.
- **No farther mesh level.** No character in the game has one, and the Ghoul is lighter than a player.
- **No team color on the body**, as for players: the mark at the feet and the name plate tell the side.
- **Its looks fit the body.** The black cloth and the two bare bone arms at its hole are gone: its own hands come first. It never had a light in its eyes in ADR 0226's looks, and has none now.

## Amendment, 2027-01-01: a body an aura brings along

Since the class redesign the Ghoul of Unleash the Starved is damage over time and no unit, so nothing was drawn of it. A look may now name a unit's model (`brings`), and the client draws that body beside whoever bears the look's aura (`unit_body/brought.rs`): one for each caster, out of walls and of its bearer, gone with the aura. It is no fighter, so it has no name plate and cannot be picked or run into. Its bearer hidden, it is hidden; it comes up on a side chosen from where the caster is only if the viewer sees the caster. Its file loads with the class, and a tiny one is drawn under the floor for 3 seconds so that the first cast does not wait. Pending the user's review.

## Cost

11,936 triangles in one part, 0.8 MB, with three 1024 px textures (2.9 MB as compressed copies, of which 0.8 MB is enough to show them; 1.0 MB as the JPEGs a browser without them loads). At the game camera 2048 px looked the same.

Six Ghouls that run at an enemy and claw it, milliseconds a frame over the same run without them (2026-12-31, the lab's bench at 1920x1080 on an RTX 3070 Ti through WSL's OpenGL, middle of repeated runs; 0.1 is noise):

| | Processor | Card |
| --- | --- | --- |
| Plain figure under a cloth (before) | 2.7 | 0.7 |
| The Ghoul's own body | 0.6 | 0.2 |

The figure was several parts and each was drawn on its own; the Ghoul is one.

## Checked by

- Tests: which units have a body, when it stands, walks, runs and strikes, that a blow lands on the rules' tick, what falls and what goes at once, and what a bad `model` table says.
- Films: `cargo run -p arena-proclab -- --vfx-lab necromancer --horde 6 --camera game --film DIR` (new: so many units rise, run, strike, are hurt and end), and the real spells that raise and spend a Ghoul.
- `ARENA_BENCH="no effects,six ghouls"` with `--bench` times six of them.
