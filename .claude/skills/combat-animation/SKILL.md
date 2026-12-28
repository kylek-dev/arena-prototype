---
name: combat-animation
description: "Use when making, repairing or judging how a Pitborn character moves in a fight: a weapon swing, a left-hand attack, a combo, a heavy finisher, a block, a hit reaction, a combat stance, or a complaint such as 'the slash looks weak', 'too feminine', 'hunched', 'the shoulder is twisted', 'no power'. Covers timing in frames, what the body does, flow between two attacks, what the game adds on a hit, the faults the user has refused, building the move in the live Blender, and the checks before it is shown. Not for spell effects (spell-vfx) or sounds (spell-sounds)."
---

# Combat animation

How the female Nightblade's slash went from "looks like a spank" to accepted (2026-12-20, ADR 0144), and what five showcase films of combat animation packs have in common. Load `blender-animation` as well for work in Blender.

- `references/body.md`: what the body does in a strike, two weapons, combos, heavy blows, being hit. Read it before posing.
- `references/taste.md`: every fault the user named, its cause and its repair. **Check each new move against it before showing it.**

**Others' films teach principles and ranges of time only.** Never trace, track or rebuild a move seen in one, and never name a pack in the game's files. The motion comes from a source we may use (Meshy's library, at 3 credits a move and with the user's yes; or our own accepted clips) or is posed by us.

## The four beats

Power is contrast: still, then very fast, then still. A swing that moves at one speed is weak however far it goes.

| beat   | seen in the films                          | our accepted slash (30 frames, 1.0 s) | what it must do                                                 |
| ------ | ------------------------------------------ | ------------------------------------- | --------------------------------------------------------------- |
| gather | 0.15 to 0.4 s                              | frames 0 to 5                         | make the body small and coiled, weapon far from the target      |
| hold   | 0.1 to 0.2 s; heavy 0.3 to 0.5             | 5 to 8.3                              | almost still, creeping, readable as a picture                   |
| cut    | 0.1 to 0.15 s, light or heavy              | 8.3 to 12.6 (blow on 11)              | the whole body travels; 3 to 5 frames, no more                  |
| stop   | 0.25 to 0.35 s; last of a combo 0.4 to 0.8 | 12.6 to 20                            | dead stop in a wide, low pose, then a drift of a few degrees    |
| return | 0.3 s or more, the slowest part            | 20 to 30                              | walk back, feet one after the other; or go into the next gather |

- A heavier blow gets a **longer hold and stop, not a slower cut**.
- When time is short, take it from the return, then the gather. Never from the stop.
- The rules fix the length and the blow (`swing_ms`, `SWING_CLIPS` in `swing_clip.rs`). Fit the beats round them; never move the blow to suit a pose.

## Making a move

1. **Say it in one line**: which hand, from where to where, how heavy, what the player must read from above. Then the silhouette of the hold and of the stop: if both look alike from the game camera, choose another move.
2. **Get a source.** Look first at what is paid for (`~/dev/pitborn-gen/nightblade/meshy-*`). An accepted move mirrored or redirected keeps what the user liked. A new Meshy move needs their yes; pick one with the body in it, not only the arm.
3. **First look from the game camera, rough.** Time it to the beats and film it before any detail: `--fight` (below), standing and running. Polishing every frame close up first cost two days and was refused in the game.
4. **Show it in the live Blender** beside the accepted one, same frame numbers, so the user can name frames. One named fault, one repair, nothing else changed.
5. **Build it into the repo**: `scripts/blender/power_slash.py` is the pattern (guard, wind-up, feet, weight as curves with names), called from `MOVES` in `motion_clips.py`. Compare the clip with the accepted poses, frame by frame.
6. **The game's share**: wake, stop on contact, kick (`[fx.*]` of the weapon in `assets/data/visuals/weapons.toml`). Set `SwingClip.cut` to the frames of the cut.

## Checks before it is shown

Answer with a frame number, not a feeling.

1. From the game camera, do hold and stop read as two different pictures at real size?
2. Is the cut at most 5 frames, and is the body's fastest frame inside it, hips before chest before hand?
3. Does the head drop 10 to 20 cm from hold to stop? Does a foot land with the blow, not after it?
4. Is it still for a quarter of a second after the cut?
5. Is the other arm doing something, against the first one?
6. Every line of `references/taste.md`.
7. Numbers: blades clear of the body (over 2 cm), feet not through the floor, elbows and wrists within their limits, over every gait (`motion_clips.py -- --check`).
8. The largest turn of each arm bone from one frame to the next: past about 50° inside a cut, or 12° outside one, look at that frame up close. A blade aimed nearly along the forearm leaves its roll undefined, and it flips.
9. On the run and turning, not only standing: chest over the hips, no more than about 45° of twist.
10. Two in a row and ten in a row: does the seam show?

```bash
blender -b --factory-startup -P scripts/blender/motion_clips.py -- --check
ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh
cargo run -p arena-proclab -- --vfx-lab nightblade --fight --female --film DIR          # then --camera side, front
```

Report what was measured and filmed. The user judges the feel, in the game.

## Studying another film

`scripts/sheet.py VIDEO OUT.png STEP COLUMNS WIDTH [FROM TO] [--crop x0,y0,x1,y1]` puts frames with their times on one sheet. Overview at a frame every 1.3 s, then 0.05 to 0.07 s over single strikes. Trust times only where the camera stands still and nothing is in slow motion. Keep downloads and notes in `~/dev/pitborn-gen/combat-reference/` (private, with sources); write into this skill only what held in more than one film.
