# ADR 0143: The stances accepted in Blender, and a face that moves

Date: 2026-12-19. Status: accepted by the user in Blender; pending their look at it in the game. Female human only.

## Context

The script-keyed stances of [ADR 0138](0138-a-stance-and-strikes-for-drawn-weapons.md) were refused, all but one part: the user loved how the daggers were drawn and put away, and wanted it back. The new ones were made the way the slash was repaired ([ADR 0140](0140-hands-that-hold-the-weapon.md)): in a live Blender, from the Idle already in the game, one named fault at a time. They asked for weight that shifts, a look about, and then for eyes, brows and lids that bear a close look.

## Decision

- **The accepted poses are the source.** `scripts/blender/stance_clips.py` turns the poses the user saw into a library of clips and does nothing else to them. Played back as the game does it, joints and daggers lie within 1.5 mm of the accepted ones.
- **A library may be missing.** The stances come last in the kit, so a kit without them (the male) has the clips it had, in the same places, and stands as before.
- **Only standing has a stance.** `stances.rs` (kept from ADR 0138) picks one of three by the rules' `engaged` and the player's sheathing, and the move from one to the next; gaits, jumps, casts and the slash stay shared. A blow never waits for a draw. On the run the arms draw over the gait, from a clip without legs.
- **The weapon's socket is animated.** In these clips the daggers move in the hands: a flip, and a grip that changes while one is drawn. `held_weapon` changes a dagger between back and hand at the moment the hand is there. Every other clip of the kit gets a curve that holds the sockets at rest; without it a blend would leave them where they were.
- **The hold lets go as a stance fades in.** Those clips were posed with the daggers and have their own fingers; the hold of ADR 0140 is put on by the share the other clips have.
- **The face is three nodes under the head.** Clips move them like any bone: look, lids, mouth, brows. `face.rs` turns them into the weights of the shapes `scripts/finished_kit/face.py` gave the kit. So expressions blend with the body's own clips, and the kit format needs no morph animation. Face presets keep their own weights.

## Not covered

The male's stances and face, which wait for the user's word (hips nearly level, wider, weight in shoulders and chest). Blinking while running or casting: the face rests there. The Bold and Fine brows are Natural's strokes made wider and narrower, not judged on their own. The slash was made for the older stance; it is blended, not redrawn, from the ready one.

## Checked by

- `stance_clips.py` and a replay of the shipped kit against the accepted poses.
- Tests: the clip table against the library; each move starts and ends in its stances; sockets and face at rest in every other clip; each dagger changes hands once; an enemy engaged during a draw; shapes in the order the client writes them.
- Films in the VFX lab: `cargo run -p arena-proclab -- --vfx-lab nightblade --stances --female --camera front|side|back|face --film DIR`.
