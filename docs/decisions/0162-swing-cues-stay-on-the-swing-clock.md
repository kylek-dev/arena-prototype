# ADR 0162: Swing cues stay on the swing's own clock; its times move to data

Date: 2026-12-21. **Status: proposed** (on `overnight/animation-events`). Concerns [ADR 0139](0139-weapon-swings-from-captured-moves.md), [ADR 0144](0144-a-slash-with-weight.md) and [ADR 0145](0145-both-hands-and-a-shoulder-that-holds.md).

## Context

The question was whether the weapon swing's cues (wind-up, the hit's sound, the trail) should fire from Bevy 0.20's animation events (`AnimationClip::add_event` and `On<E>` observers), so their timing follows the clip, with the times in data.

## How they are timed now

- **The hit's sound, the arc and the impact** fire from the rules' blow, on the tick the server lands it (`spell_vfx::weapon_blow`, then `audio::play` right after the visuals). They are not timed in the client. The clip is timed to meet them: `swing_clip::due` starts the wind-up early enough that the blade reaches the target (`strike`) as the blow lands. A first blow, which has no wind-up, starts `late` (67 ms) before its strike.
- **The trail (wake)** is sampled while `Pose::cuts()` holds: the swing's own time lies inside `cut` (`spell_vfx/blades.rs`).
- **The striker's hit pause** waits `until_strike` (strike minus the swing's time) before holding (`spell_vfx.rs`).

These read `Swinging`'s pose clock, which is the clip's own clock. The animation player is started at and seeked to that clock. Nothing is fired by a free-running timer. The numbers were constants in `swing_clip.rs`: strike 11/30 s, cut 0.27–0.38 s, turn 18/30 s, length 1 s, late 0.067 s, held 0.1 s, grace 0.1 s.

## Why not Bevy's animation events

These come from the `bevy_animation-0.20.1` source:

- **`seek_to` fires every event it skips.** It sets `last_seek_time` to the old time, and its own doc says the events between are triggered on the next update. The game seeks in several places:
  - a first blow starts part-way through its clip, already inside the cut;
  - the upper-body clip takes over from the whole one when the legs start, seeked to the same time (`Layer::drive`);
  - jumps and passing stances seek every frame.

  Each seek would fire cues again or out of turn. `set_seek_time` does not fire them, but it is not what `AnimationTransitions` and the stance code use.
- **Clips fading out still fire.** `trigger_untargeted_animation_events` fires every active, unpaused animation whatever its weight. During a 45–180 ms transition the old and the new clip can both cross a cue.
- **Characters on the animation LOD lose events at random.** `animation_lod` gives a character it skips this frame an empty graph from before `animate_targets` until `restore`. `restore` is ordered only after `animate_targets`, and Bevy's event trigger also runs after `animate_targets`, so the two run in no fixed order. When the trigger runs first it finds no clip, and that frame's events are lost. The trigger also returns early, for every player, when any one graph has not loaded.
- **The cues would get a second owner.** The rules decide the blow, and the swing clock is fitted to it. An event on the player's clock follows the player, which may be paused for a hit pause, seeked or blending, and can disagree with the pose by a frame.

Each of these can be worked around: seeking with `set_seek_time`, ignoring fading clips, ordering `restore` before the trigger, and de-duplicating cues per swing. But each workaround changes behaviour somewhere, and together they are more code than the cues they would replace. The brief said behaviour must not change, so this was stopped here.

## Decision

- **The swing's times move to data, unchanged**: `[swing]` in `assets/data/animation.toml`. The strike and the turn are given as frames of the 30 fps cut, and the rest in seconds. `swing_clip::timing()` and `swing_clips()` read them once. The file refuses times out of order. A test checks that they equal the old constants to the bit (11/30 and 18/30 included), so every cue lands on the frame it did.
- **The cues stay on the swing's own clock.** This is the clock that the rules' blow and the drawn clip already share.
- **If events are wanted later:** put the events on the clips at `[swing]`'s times, seek only with `set_seek_time`, take cues only from the clip with the largest weight, and order `animation_lod::restore` before `trigger_untargeted_animation_events`. Then prove it frame by frame against `Pose::cuts()` with real clips. Bevy's own early return on an unloaded graph is a reason to wait for an upstream fix.

## Checked by

- Tests:
  - the shipped times equal the old constants bit for bit;
  - times out of order are refused;
  - every existing swing test passes unchanged (612 client tests).
- No browser was used. Nothing visible changes.
