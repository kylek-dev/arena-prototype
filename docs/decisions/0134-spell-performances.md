# ADR 0134: Spells with a body performance of their own

Date: 2026-12-17. **Status: proposed (implemented on `feat/vfx-cast-clips`; pending the user's review in both browser builds).** Extends [ADR 0127](0127-class-weapons-swings-tints-and-clips.md) (a look names its caster's clip) and [ADR 0130](0130-spell-vfx-v2.md); uses the kits of [ADR 0053](0053-finished-character-kits.md).

## Context

Every timed spell played the kits' one Cast gesture slowly while it was cast, then dropped to idle as it completed: nothing in the body marked the moment the spell left. The user approved concept frames for three Riftcaller spells in which the caster's body tells the spell: Rift Bolt, Sundering Lance and Fold Shut.

## Decision

### Two parts

A performance is a **charge** and a **release**.

- The charge gathers once, then loops a short **hold** whose two ends are the same pose, so a cast of any length (haste, pushback) is held without a seam. A cast too short for the gathering plays it up to 2.5 times faster, so it is held before the spell completes.
- The release starts in that hold and reaches its strike 67 ms later, because the projectile leaves the hand as the cast completes. It ends on Idle's first pose.

| look `clip` | spell | gathers | hold loop | strike | free to leave | release length |
| --- | --- | --- | --- | --- | --- | --- |
| `cast_throw` | Rift Bolt | 600 ms | 1,200 ms | 67 ms | 260 ms | 700 ms |
| `cast_heavy` | Sundering Lance | 1,000 ms | 1,600 ms | 67 ms | 360 ms | 1,150 ms |
| `cast_crush` | Fold Shut, Elsewhere | 450 ms | 1,200 ms | 67 ms | 320 ms | 1,000 ms |

### When they play

`spell_clips.rs` holds the table and the rules; `character_animation.rs` plays what it picks. Both follow the rules' state and events only, so other players' and bots' characters perform as well.

- The charge plays while the running timed cast's look names a performance. The release plays on `CastCompleted`, asked through the gesture of ADR 0127; an instant cast of such a look plays the release alone.
- An interrupted or cancelled cast eases back to idle over 260 ms, with no release.
- The release is always seen up to "free to leave". After that a caster who runs goes straight to the gait (the recovery is planted and cannot carry a moving body), and a caster already casting again goes to the next charge.
- As before this decision a gesture uses the whole body: there is no upper-body mask, so legs do not run under a gesture. The three spells cannot be cast while moving, so only a release's first 260 to 360 ms can slide.
- A character whose file lacks these clips (the older models) plays the Cast clip instead: slowly while casting, and once more as the spell completes.

### Where the clips live

One small library a body, `assets/animations/casting/<kit id>.glb`: the kit's 65 joints and six clips, no mesh. `scripts/character_kits.py` adds the clips to the kit's GLB when it is prepared for the browser, after the kit's own ten.

- **Not inside the tracked kit GLBs:** those 7 to 9 MB files stay byte for byte as built, a kit rebuilt by `scripts/finished_kit` does not lose the clips, and changing a clip adds about 0.2 MB to Git, not a kit.
- **Not a file the client loads by itself:** a kit's clips come from one loaded file, by index, into one animation graph. A second file would be another request to wait for and another state in which a character has no clips. Both bodies in view cost the same bytes either way.
- **One library a body, not one for all:** the fists meet and the feet stand by each body's own lengths, solved on its own skeleton. A new body needs one run of the script; without a library it falls back to Cast.

The curves are 16-bit normalized quaternions with keys dropped where a straight slerp stays within 0.03 degrees (fingers 0.15).

### How they are made

`scripts/blender/cast_clips.py` (Blender, headless) with the keys in `scripts/blender/cast_clip_keys.py`. The performance is keyed on hips, chest, head, shoulders, hands, elbows, fingers and feet as Blender F-curves; each frame is solved onto the kit's skeleton relative to its own Idle, with two-bone IK that bends elbows and knees only about their own hinge. `--strips DIR` renders review strips.

## Consequences

- Two authored times (hold, length) exist twice, in the keys and in `SPELL_CLIPS`; a Rust test reads the shipped libraries and fails if they differ.
- The effects sit at these hands: the points measured in [assets/animations/casting/README.md](../../assets/animations/casting/README.md) are `[body.hands]` in `assets/data/visuals/shared.toml`, held and striking ([ADR 0132](0132-cinematic-spell-vfx.md)).

## Evidence

Python tests (`tests/unit/test_casting_clips.py`): each library sits on its kit's own joints and rest pose; clips start and end on Idle, holds close, releases leave the hold; planted feet do not slide or sink; the strikes land in time; adding the clips leaves everything else in the kit unchanged. Rust tests (`spell_clips.rs`, `character_animation.rs`, the Riftcaller's looks): which clip plays when, interruption, chained casts, running off, fallback. Blender frame strips of both bodies were inspected, and the three spells were filmed in the client itself with the native VFX lab (ADR 0130) on both bodies: the strike shows on the frame the projectile leaves. Not seen in a browser.

Filming found an older fault, fixed here: a character kept the tick of the last gesture it played across a new round, so a gesture asked on that same tick of the next round was dropped (the lab repeats ticks exactly; a match rarely would).

## Amendment (2026-12-23): effects at the real palm

**Context.** The effects sat at fixed body points: `[body].hand`, or a performance's `hold` and `strike`. While a gesture plays, the real hand moves off them, and the user saw Vital Offering's growing bead and Vein Hook's channel float beside the hand rather than in front of it. Moving the points with offsets cannot fix this, because the hand does not stay still.

**Decision.** An emitter of a cast (`cast.emit` or `cast.flash`) may say `at = "palm"`. This is the caster's real palm in this frame: half way from its `hand_l`/`hand_r` bone to its `middle_01` knuckle, on the hand its look's clip casts with. That is the left hand for the shared Cast gesture, the right for `cast_throw` (and the strikes), and between both palms for `cast_heavy` and `cast_crush`. Its `offset` is read in the caster's facing, as every other offset is, so "a hand-width in front of the palm" is written `[0.0, 0.0, 0.1]`. Sprites, ribbons and `space = "local"` particles there follow the hand. A completed cast's gesture drops the hand at once, so the flash stays where the palm was when the charge was last drawn (within 0.25 s), on the caster's body. A look's `projectile` may say `from = "palm"`: it then leaves from that same point and, if it returns, comes back to the palm where the palm is then. `palms.rs` reads the bones once transforms are propagated, before the effects are built, from the shown model only (a kit still loading is hidden). A body without those bones keeps the body's hand point: a summon, or the procedural stand-in, whose hands are both named "Hand". It is refused outside a cast and with `pin`, and inside a weapon glow. `at = "hand"` is unchanged, so no other look moves. This is presentation only.

**Evidence.** Unit tests: a palm sits between wrist and knuckles for each shown character and is absent for a hidden model or one without bones (`palms.rs`). The bead follows a moving palm, and its local particles go with it. The flash and the flight leave where the charge last was after the hand has dropped. A body without bones keeps its hand point. The schema refuses `palm` in an impact, with `pin`, and a `from` other than `hand` or `palm` (`tests/cinematic.rs`). Filmed in the native lab on both bodies (male and `--female`): Vital Offering and Vein Hook sit in front of the palm on every frame of the cast.
