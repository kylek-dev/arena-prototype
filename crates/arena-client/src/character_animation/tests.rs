use super::*;
use arena_sim::arena::{Arena, ArenaCommand};
use arena_sim::spells::SpellId;

fn controller() -> Controller {
    Controller::new(Timing::BASE_MALE)
}

fn sample(position: Vec3, tick: u64) -> Sample {
    Sample {
        position,
        rotation: Quat::IDENTITY,
        tick,
        fighter: Arena::practice(arena_map::colosseum().layout, 1)
            .unwrap()
            .fighters()[0]
            .clone(),
        ground: 0,
        overstep: 0.5,
        dt: 1.0 / 60.0,
        walks: None,
        pressed: 0.0,
        held: false,
        gesture: None,
        due: None,
    }
}

#[test]
fn a_slide_along_a_wall_never_turns_the_body_its_player_runs_ahead() {
    let (ahead, aside) = (Vec2::NEG_Y, Vec3::NEG_X * 0.05);
    let run = |walks: Option<Vec2>, by: Vec3| {
        let mut controller = controller();
        let mut last = controller.step(sample(Vec3::ZERO, 0));
        for tick in 1..30 {
            let mut next = sample(by * tick as f32, tick);
            next.walks = walks;
            last = controller.step(next);
        }
        (controller, last.clip)
    };
    // Pressed into a wall at a slant it slides to its left: it still
    // runs ahead, hips and all.
    let (mut slid, clip) = run(Some(ahead), aside);
    assert_eq!((clip, slid.way), (Clip::Forward, (0.0, false)));
    assert!(slid.bearing().abs() < 1e-6);
    // Let go, its last drawn step flashes no strafe.
    assert_eq!(slid.step(sample(aside * 30.0, 30)).clip, Clip::Forward);
    assert_eq!(slid.step(sample(aside * 30.0, 31)).clip, Clip::Idle);
    // Stopped by the wall altogether, it stands.
    assert_eq!(run(Some(ahead), Vec3::ZERO).1, Clip::Idle);
    // Run straight into something, it runs on the spot until let go.
    let mut stopped = controller();
    for tick in 0..30 {
        let mut next = sample(Vec3::ZERO, tick);
        (next.walks, next.pressed) = (Some(ahead), 7.2);
        let shown = stopped.step(next);
        assert!(tick == 0 || shown.clip == Clip::Forward);
    }
    assert_eq!(stopped.step(sample(Vec3::ZERO, 30)).clip, Clip::Idle);
    // A strafe the player asks for is one, also slowed by a wall.
    assert_eq!(run(Some(Vec2::NEG_X), aside * 0.5).1, Clip::Left);
    // Carried back against the keys, or moved by no key: as it goes.
    assert_eq!(run(Some(ahead), Vec3::Z * 0.05).1, Clip::Backward);
    assert_eq!(run(None, aside).1, Clip::Left);
}

#[test]
fn movement_uses_actual_local_displacement_and_preserves_facing() {
    for (delta, expected) in [
        (Vec3::NEG_Z, Clip::Forward),
        (Vec3::Z, Clip::Backward),
        (Vec3::NEG_X, Clip::Left),
        (Vec3::X, Clip::Right),
        (Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
        (Vec3::new(1.0, 0.0, 1.0), Clip::Right),
    ] {
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 0));
        let rotation = Quat::from_rotation_y(1.2);
        let mut moving = sample(rotation * delta * 0.05, 1);
        moving.rotation = rotation;
        assert_eq!(controller.step(moving).clip, expected);
        // Blocked intent and orbit/turn without displacement are not walking.
        let mut stopped = sample(rotation * delta * 0.05, 2);
        stopped.rotation = Quat::IDENTITY;
        assert_eq!(controller.step(stopped).clip, Clip::Idle);
    }
}

#[test]
fn accepted_cooldown_edge_casts_once_and_rejected_input_cannot_cast() {
    let mut controller = controller();
    controller.step(sample(Vec3::ZERO, 0));
    assert_eq!(controller.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
    let mut accepted = sample(Vec3::ZERO, 2);
    accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
    let playback = controller.step(accepted);
    assert_eq!(playback.clip, Clip::Cast);
    assert!(playback.cast_started);
    for tick in 3..80 {
        let mut unchanged = sample(Vec3::ZERO, tick);
        unchanged.fighter.cooldowns[SpellId::named("pulse").index()] =
            32u32.saturating_sub(tick as u32);
        assert!(!controller.step(unchanged).cast_started);
    }
    assert_eq!(controller.cast_remaining, 0.0);
    assert_eq!(controller.step(sample(Vec3::ZERO, 80)).clip, Clip::Idle);
}

#[test]
fn a_looks_strike_plays_the_attack_clip_once_and_a_cast_gesture_the_cast() {
    use crate::spell_vfx::Gesture;
    let asked = |tick: u64, clip| {
        let mut sample = sample(Vec3::ZERO, tick);
        sample.gesture = Some(Gesture { tick: 5, clip });
        sample
    };
    let mut animated = controller();
    animated.step(sample(Vec3::ZERO, 4));
    let playback = animated.step(asked(5, ClipName::Attack));
    assert_eq!(playback.clip, Clip::Attack);
    assert!(playback.attack_started && !playback.cast_started);
    assert_eq!(playback.seek, Some(animated.timing.attack.0));
    // The same asking tick is not replayed; the strike runs its length.
    let length = (animated.timing.attack.1 - animated.timing.attack.0) / ATTACK_SPEED;
    let frames = (length / (1.0 / 60.0)).ceil() as u64;
    for tick in 6..6 + frames - 1 {
        let playback = animated.step(asked(tick, ClipName::Attack));
        assert_eq!(playback.clip, Clip::Attack, "{tick}");
        assert!(!playback.attack_started);
    }
    let after = 6 + frames + 1;
    assert_eq!(
        animated.step(asked(after, ClipName::Attack)).clip,
        Clip::Idle
    );
    // A cast gesture plays the cast clip, as a basic spell's does.
    let mut animated = controller();
    animated.step(sample(Vec3::ZERO, 4));
    let playback = animated.step(asked(5, ClipName::Cast));
    assert_eq!(playback.clip, Clip::Cast);
    assert!(playback.cast_started);
    // A gesture seen across a reset is dropped, not replayed.
    let mut animated = controller();
    animated.step(sample(Vec3::ZERO, 20));
    let mut reset = asked(0, ClipName::Attack);
    reset.tick = 0;
    assert_eq!(animated.step(reset).clip, Clip::Idle);
    let playback = animated.step(asked(1, ClipName::Attack));
    assert_eq!(playback.clip, Clip::Idle);
    // The next round's gesture on the very tick of the last round's plays.
    let mut animated = controller();
    animated.step(sample(Vec3::ZERO, 4));
    assert!(animated.step(asked(5, ClipName::Attack)).attack_started);
    animated.step(sample(Vec3::ZERO, 0));
    assert!(animated.step(asked(5, ClipName::Attack)).attack_started);
}

/// ADR 0163: a gesture begun standing goes on where it was over the run,
/// and stays off the legs once they have left it.
#[test]
fn a_strike_goes_over_the_run_from_where_it_is_and_never_snaps_back() {
    use crate::spell_vfx::Gesture;
    if !crate::animation_masks::on() {
        return;
    }
    let mut body = controller();
    let mut at = Vec3::ZERO;
    body.step(sample(at, 1));
    let mut last = 0.0;
    for frame in 0..30 {
        let runs = (5..15).contains(&frame);
        if runs {
            at.z -= 0.1;
        }
        let mut next = sample(at, 2 + frame);
        next.gesture = Some(Gesture {
            tick: 2,
            clip: ClipName::Attack,
        });
        let playback = body.step(next);
        if frame < 5 {
            assert_eq!((playback.clip, playback.over_gait), (Clip::Attack, None));
            last = body.gesture.unwrap().time;
            continue;
        }
        let expected = if runs { Clip::Forward } else { Clip::Idle };
        assert_eq!(playback.clip, expected, "{frame}");
        assert_eq!(playback.body(), Body::Gestures);
        let over = playback.over_gait.unwrap();
        assert_eq!((over.clip, over.started), (Clip::Attack, false));
        assert!((over.time - last - ATTACK_SPEED / 60.0).abs() < 1e-4);
        last = over.time;
    }
}

/// In the air as well, where a cast was not seen before.
#[test]
fn a_cast_in_the_air_leaves_the_legs_to_the_jump() {
    use crate::spell_vfx::Gesture;
    if !crate::animation_masks::on() {
        return;
    }
    let mut body = kit(Clip::KIT_COUNT);
    body.step(sample(Vec3::ZERO, 1));
    let mut leaps = sample(Vec3::Y * 0.3, 2);
    leaps.fighter.height = 300;
    leaps.fighter.vertical_velocity = 100;
    leaps.gesture = Some(Gesture {
        tick: 2,
        clip: ClipName::Cast,
    });
    let playback = body.step(leaps);
    assert_eq!(playback.clip, Clip::JumpStart);
    assert_eq!(playback.over_gait.map(|over| over.clip), Some(Clip::Cast));
}

#[test]
fn reset_teleport_and_tab_resume_clear_stale_casts_and_velocity() {
    for mode in 0..3 {
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 20));
        let mut accepted = sample(Vec3::ZERO, 21);
        accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
        assert_eq!(controller.step(accepted).clip, Clip::Cast);
        let mut reset = sample(Vec3::ZERO, 22);
        if mode == 0 {
            reset.tick = 0;
        } else if mode == 1 {
            reset.position = Vec3::X * 10.0;
        } else {
            reset.dt = 2.0;
        }
        let playback = controller.step(reset);
        assert!(playback.reset);
        assert_eq!(playback.clip, Clip::Idle);
        assert!(!playback.cast_started);
    }
}

#[test]
fn jump_pose_tracks_rule_flight_without_supplying_height() {
    use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
    for timing in [
        BASE_MALE.timing,
        BASE_FEMALE.timing,
        QUATERNIUS_FEMALE.timing,
    ] {
        // The loop's seek contract is independent of optional edge clips.
        let timing = Timing {
            jump_edges: None,
            ..timing
        };
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut controller = Controller::new(timing);
        controller.step(sample(Vec3::ZERO, 0));
        arena.step(&[ArenaCommand::Jump { actor: 0 }]);
        let mut previous_seek = 0.0;
        let mut seeks = Vec::new();
        for _ in 0..25 {
            let fighter = arena.fighters()[0].clone();
            if fighter.height > 0 {
                let mut airborne = sample(Vec3::Y * fighter.height as f32 / 1000.0, arena.tick());
                airborne.fighter = fighter;
                let playback = controller.step(airborne);
                assert_eq!(playback.clip, Clip::Jump);
                assert_eq!(playback.speed, 0.0);
                let seek = playback.seek.unwrap();
                assert!(seek >= previous_seek);
                assert!((timing.jump.0..=timing.jump.1).contains(&seek));
                previous_seek = seek;
                seeks.push(seek);
            }
            arena.step(&[]);
        }
        // Flight covers most of the authored airborne segment, in order.
        let span = timing.jump.1 - timing.jump.0;
        assert!(seeks[0] < timing.jump.0 + 0.15 * span);
        assert!(*seeks.last().unwrap() > timing.jump.1 - 0.15 * span);
        assert_eq!(arena.fighters()[0].height, 0);
        assert_eq!(
            controller.step(sample(Vec3::ZERO, arena.tick())).clip,
            Clip::Idle
        );
    }
}

#[test]
fn included_jump_edges_follow_flight_and_landing_once_without_delaying_rules() {
    use crate::character::QUATERNIUS_FEMALE;
    let timing = QUATERNIUS_FEMALE.timing;
    let edges = timing.jump_edges.unwrap();
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut controller = Controller::new(timing);
    let rule_sample = |arena: &Arena| {
        let fighter = arena.fighters()[0].clone();
        let mut value = sample(Vec3::Y * fighter.height as f32 / 1000.0, arena.tick());
        value.fighter = fighter;
        value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
        value
    };
    controller.step(rule_sample(&arena));
    arena.step(&[ArenaCommand::Jump { actor: 0 }]);
    assert!(
        arena.fighters()[0].height > 0,
        "animation must not delay takeoff"
    );
    let mut changes = Vec::new();
    let mut last = None;
    let mut start_frames = 0;
    let mut land_frames = 0;
    let mut last_start_seek = 0.0;
    let mut first_loop_seek = None;
    for _ in 0..80 {
        let playback = controller.step(rule_sample(&arena));
        if last != Some(playback.clip) {
            changes.push(playback.clip);
            last = Some(playback.clip);
        }
        match playback.clip {
            Clip::JumpStart => last_start_seek = playback.seek.unwrap(),
            Clip::Jump => {
                first_loop_seek.get_or_insert(playback.seek.unwrap());
            }
            _ => {}
        }
        match playback.clip {
            Clip::JumpStart | Clip::Jump => {
                start_frames += usize::from(playback.clip == Clip::JumpStart);
                assert!(arena.fighters()[0].height > 0);
                let range = if playback.clip == Clip::JumpStart {
                    edges.start
                } else {
                    timing.jump
                };
                assert!((range.0..=range.1).contains(&playback.seek.unwrap()));
                assert_eq!(playback.speed, 0.0);
            }
            Clip::JumpLand => {
                land_frames += 1;
                assert_eq!(arena.fighters()[0].height, 0);
                assert!((edges.land.0..=edges.land.1).contains(&playback.seek.unwrap()));
                assert_eq!(playback.speed, 0.0);
            }
            _ => {}
        }
        arena.step(&[]);
    }
    assert_eq!(
        changes,
        vec![Clip::JumpStart, Clip::Jump, Clip::JumpLand, Clip::Idle]
    );
    // Visible at the 30 Hz rule-sample cadence, not the former 0.12/0.28 s.
    assert!(start_frames >= 14);
    assert!(land_frames >= 23);
    // The takeoff finishes on the loop's first pose before handing over.
    let span = edges.start.1 - edges.start.0;
    assert!(last_start_seek > edges.start.1 - 0.1 * span);
    let first_loop_seek = first_loop_seek.unwrap();
    assert!(first_loop_seek - timing.jump.0 < 0.1);
}

/// ADR 0175: a kit with every clip rises, floats and comes down in one
/// clip, and is up again half a second after it lands.
#[test]
fn a_kit_with_every_clip_jumps_in_one_movement() {
    // Out of the long idle its arms are carried over, never dropped.
    let stood = joins(Some(Clip::Idle), Clip::JumpStart);
    assert_eq!(stood, Some(leap::Join::Stand));
    assert_eq!(joins(Some(Clip::JumpLand), Clip::Idle), None);
    let mut body = kit(Clip::ALL.len());
    let timing = crate::character::QUATERNIUS_FEMALE.timing;
    let edges = timing.jump_edges.unwrap();
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let (mut flight, mut landing) = (Vec::new(), Vec::new());
    for tick in 0..60 {
        let fighter = arena.fighters()[0].clone();
        let height = fighter.height;
        let mut value = sample(Vec3::Y * height as f32 / 1000.0, arena.tick());
        value.fighter = fighter;
        value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
        let playback = body.step(value);
        match playback.clip {
            Clip::JumpStart => flight.push(playback.seek.unwrap()),
            Clip::JumpLand => landing.push(playback.seek.unwrap()),
            clip => assert_eq!((clip, height), (Clip::Idle, 0)),
        }
        let jump = [ArenaCommand::Jump { actor: 0 }];
        arena.step(if tick == 0 { &jump } else { &[] });
    }
    assert_eq!(flight.len(), 24, "every tick off the ground");
    assert!(flight.is_sorted() && landing.is_sorted());
    assert!(*flight.last().unwrap() > 0.9 * edges.start.1);
    let seconds = landing.len() as f32 / arena_sim::TICKS_PER_SECOND as f32;
    assert!((seconds - QUICK_LANDING).abs() < 0.07, "{seconds}");
}

/// ADR 0179: longer in the air than a jump, it floats, and reaches for
/// the ground only when that is near.
#[test]
fn a_long_fall_floats_until_the_ground_is_near() {
    let fall = |from: i32, jumps: bool| {
        let mut body = kit(Clip::ALL.len());
        let mut fighter = sample(Vec3::ZERO, 0).fighter;
        fighter.height = from;
        fighter.vertical_velocity = if jumps { JUMP_SPEED } else { 0 };
        let (mut clips, mut rise) = (Vec::new(), Vec::new());
        for tick in 0..200 {
            // It stands there for a frame, then the ground is far below.
            let mut value = sample(Vec3::Y * fighter.height as f32 / 1000.0, tick);
            value.ground = if tick == 0 { from } else { 0 };
            value.fighter = fighter.clone();
            value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
            let playback = body.step(value);
            if tick > 0 && clips.last() != Some(&playback.clip) {
                clips.push(playback.clip);
            }
            if playback.clip == Clip::JumpStart {
                rise.push(body.rise);
            }
            if fighter.height == 0 {
                break;
            }
            fighter.height = (fighter.height + fighter.vertical_velocity).max(0);
            fighter.vertical_velocity -= GRAVITY;
        }
        assert!(
            rise.windows(2).all(|two| two[1] - two[0] < 0.09),
            "never in a jerk: {rise:?}"
        );
        assert!(*rise.last().unwrap() > 0.9, "down with its feet: {rise:?}");
        clips
    };
    let whole = [Clip::JumpStart, Clip::JumpLand];
    let long = [Clip::JumpStart, Clip::Jump, Clip::JumpStart, Clip::JumpLand];
    assert_eq!(fall(300, true), whole);
    assert_eq!(fall(6_000, true), long);
    assert_eq!(fall(8_000, false), long);
}

/// A frame can miss the one tick on the ground between two jumps.
#[test]
fn a_jump_on_the_tick_of_the_landing_is_a_jump_of_its_own() {
    let mut body = kit(Clip::ALL.len());
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut again = Vec::new();
    for tick in 0..40 {
        let fighter = arena.fighters()[0].clone();
        if tick == 0 || fighter.height > 0 {
            let height = fighter.height as f32 / 1000.0;
            let mut value = sample(Vec3::Y * height, arena.tick());
            value.fighter = fighter;
            value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
            let clip = body.step(value).clip;
            assert_eq!(clip == Clip::JumpStart, tick > 0);
            again.extend(body.again.map(|join| (tick, join)));
        }
        arena.step(&[ArenaCommand::Jump { actor: 0 }]);
    }
    assert!(
        matches!(again[..], [(25..=27, leap::Join::Stand)]),
        "once, at the second jump: {again:?}"
    );
}

#[test]
fn landing_while_moving_runs_on_instead_of_sliding_the_recovery_pose() {
    use crate::character::QUATERNIUS_FEMALE;
    let timing = QUATERNIUS_FEMALE.timing;
    let run = |arena: &mut Arena, controller: &mut Controller, x: &mut f32, steps, moving| {
        let mut clips = Vec::new();
        for _ in 0..steps {
            let fighter = arena.fighters()[0].clone();
            let mut value = sample(
                Vec3::new(*x, fighter.height as f32 / 1000.0, 0.0),
                arena.tick(),
            );
            value.fighter = fighter;
            value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
            clips.push(controller.step(value).clip);
            if moving {
                *x -= 0.24;
            }
            arena.step(&[]);
        }
        clips
    };
    // Moving through touchdown never enters the planted landing pose.
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut controller = Controller::new(timing);
    let mut x = 0.0;
    run(&mut arena, &mut controller, &mut x, 1, true);
    arena.step(&[ArenaCommand::Jump { actor: 0 }]);
    let clips = run(&mut arena, &mut controller, &mut x, 40, true);
    assert!(clips.contains(&Clip::Jump));
    assert!(!clips.contains(&Clip::JumpLand));
    assert_eq!(*clips.last().unwrap(), Clip::Left);
    // A standing landing recovers until movement starts, then never resumes.
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut controller = Controller::new(timing);
    let mut x = 0.0;
    run(&mut arena, &mut controller, &mut x, 1, false);
    arena.step(&[ArenaCommand::Jump { actor: 0 }]);
    let clips = run(&mut arena, &mut controller, &mut x, 26, false);
    assert_eq!(*clips.last().unwrap(), Clip::JumpLand);
    let clips = run(&mut arena, &mut controller, &mut x, 3, true);
    assert!(clips[1..].iter().all(|clip| *clip == Clip::Left));
    let clips = run(&mut arena, &mut controller, &mut x, 3, false);
    assert!(clips[1..].iter().all(|clip| *clip == Clip::Idle));
}

#[test]
fn diagonals_always_strafe_whichever_key_was_pressed_first() {
    // W then A, A then W, S then D, D then S: every diagonal is a strafe.
    for (first, diagonal, clip) in [
        (Vec3::NEG_Z, Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
        (Vec3::NEG_X, Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
        (Vec3::Z, Vec3::new(1.0, 0.0, 1.0), Clip::Right),
        (Vec3::X, Vec3::new(1.0, 0.0, 1.0), Clip::Right),
    ] {
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 0));
        let mut position = first * 0.24;
        controller.step(sample(position, 1));
        let diagonal = diagonal.normalize() * 0.24;
        for tick in 2..40 {
            // Alternating jitter of a few degrees never flips the clip.
            let wobble = if tick % 2 == 0 { 1.05 } else { 0.95 };
            position += Vec3::new(diagonal.x * wobble, 0.0, diagonal.z);
            assert_eq!(controller.step(sample(position, tick)).clip, clip);
        }
    }
    // Near-straight drift (e.g. sliding along a wall) stays forward, and
    // jitter around the strafe boundary keeps the current clip.
    let mut controller = controller();
    controller.step(sample(Vec3::ZERO, 0));
    let mut position = Vec3::ZERO;
    for (tick, across) in [0.02, 0.0, 0.02, 0.10, 0.096, 0.10].into_iter().enumerate() {
        position += Vec3::new(-across, 0.0, -0.24);
        let clip = controller.step(sample(position, tick as u64 + 1)).clip;
        assert_eq!(clip, Clip::Forward, "{tick}");
    }
    position += Vec3::new(-0.12, 0.0, -0.24);
    assert_eq!(controller.step(sample(position, 10)).clip, Clip::Left);
    for (tick, across) in [0.10, 0.096, 0.10].into_iter().enumerate() {
        position += Vec3::new(-across, 0.0, -0.24);
        assert_eq!(
            controller.step(sample(position, tick as u64 + 11)).clip,
            Clip::Left
        );
    }
    position += Vec3::new(-0.03, 0.0, -0.24);
    assert_eq!(controller.step(sample(position, 20)).clip, Clip::Forward);
}

#[test]
fn a_backpedals_feet_keep_their_place_at_the_rules_pace() {
    let rules = arena_sim::data::CombatData::embedded().rules();
    let ahead =
        arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0 * arena_sim::TICKS_PER_SECOND as f32;
    let back = Vec2::new(0.0, ahead * rules.backward_percent as f32 / 100.0);
    assert!((pace(Clip::Backward, back, true) * BACKPEDAL - back.y).abs() < 1e-4);
    assert!((pace(Clip::Backward, back, false) - 1.5).abs() < 1e-4);
    assert_eq!(pace(Clip::Forward, Vec2::new(0.0, -ahead), true), 2.0);
}

#[test]
fn aligned_loops_carry_the_step_phase_across_switches() {
    let cycle = 28.0 / 30.0;
    for (from, time, to, expected) in [
        (Clip::Forward, 0.2, Clip::Left, 0.2),
        (Clip::Left, 0.5, Clip::Right, 0.5),
        (Clip::Right, cycle + 0.1, Clip::Forward, 0.1),
        (Clip::Forward, 0.2, Clip::Backward, cycle - 0.2),
        (Clip::Backward, cycle - 0.2, Clip::Left, 0.2),
    ] {
        let seek = carried_seek(from, time, to, cycle).unwrap();
        assert!((seek - expected).abs() < 1e-5, "{from:?}->{to:?}: {seek}");
    }
    assert_eq!(carried_seek(Clip::Idle, 0.2, Clip::Left, cycle), None);
    assert_eq!(
        carried_seek(Clip::Forward, 0.2, Clip::JumpLand, cycle),
        None
    );
    use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
    // Only the profile whose loops are authored frame-aligned carries phase.
    assert_eq!(QUATERNIUS_FEMALE.timing.locomotion_cycle, Some(cycle));
    assert_eq!(BASE_FEMALE.timing.locomotion_cycle, None);
    assert_eq!(BASE_MALE.timing.locomotion_cycle, None);
}

#[test]
fn standing_on_a_block_is_on_the_ground_and_landing_on_it_stands_at_once() {
    use crate::character::QUATERNIUS_FEMALE;
    let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
    let on_top = |tick| {
        let mut sample = sample(Vec3::Y * 0.9, tick);
        sample.fighter.height = 900;
        sample.ground = 900;
        sample
    };
    // Standing on a 0.9 m block: idle, not flying.
    assert_eq!(controller.step(on_top(10)).clip, Clip::Idle);
    assert_eq!(controller.step(on_top(11)).clip, Clip::Idle);
    // Coming down onto it: in the air until the rules put it on top.
    let mut falling = sample(Vec3::Y * 1.1, 12);
    falling.fighter.height = 1_100;
    falling.fighter.vertical_velocity = -100;
    falling.ground = 900;
    assert!(matches!(
        controller.step(falling).clip,
        Clip::JumpStart | Clip::Jump
    ));
    // Landing on it: standing at once, no crouched landing.
    assert_eq!(controller.step(on_top(13)).clip, Clip::Idle);
    assert_eq!(controller.step(on_top(14)).clip, Clip::Idle);
}

#[test]
fn an_own_body_landed_by_its_prediction_stands_while_the_snapshot_still_falls() {
    use crate::character::QUATERNIUS_FEMALE;
    // The snapshot, a round trip behind, still has the player in the
    // air over a 0.5 m seat; the prediction (where it is drawn) has it
    // standing on the seat.
    let mut late = sample(Vec3::Y * 0.5, 30).fighter;
    late.height = 1_020;
    late.vertical_velocity = -120;
    let mut predicted = late.clone();
    predicted.height = 500;
    predicted.vertical_velocity = 0;
    let body = moved_as(late.clone(), &predicted);
    assert_eq!((body.height, body.vertical_velocity), (500, 0));
    assert_eq!(body.health, late.health);
    let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
    for tick in 30..34 {
        let mut standing = sample(Vec3::Y * 0.5, tick);
        standing.fighter = body.clone();
        standing.ground = 500;
        assert_eq!(controller.step(standing).clip, Clip::Idle);
    }
}

#[test]
fn jump_edges_do_not_replay_after_loading_and_reset_or_block_a_new_jump_or_cast() {
    use crate::character::QUATERNIUS_FEMALE;
    let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
    let mut airborne = sample(Vec3::Y * 0.1, 10);
    airborne.fighter.height = 100;
    airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
    assert_eq!(controller.step(airborne).clip, Clip::Jump);
    let mut airborne = sample(Vec3::Y * 0.2, 11);
    airborne.fighter.height = 200;
    airborne.fighter.vertical_velocity = JUMP_SPEED - 2 * GRAVITY;
    assert_eq!(controller.step(airborne).clip, Clip::Jump);
    assert_eq!(controller.step(sample(Vec3::ZERO, 12)).clip, Clip::JumpLand);
    let mut jump_again = sample(Vec3::Y * 0.1, 13);
    jump_again.fighter.height = 100;
    jump_again.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
    assert_eq!(controller.step(jump_again).clip, Clip::JumpStart);
    let mut successful_cast = sample(Vec3::ZERO, 14);
    successful_cast.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
    assert_eq!(controller.step(successful_cast).clip, Clip::Cast);
    // A reset discards both the cast and any pending landing recovery.
    assert_eq!(controller.step(sample(Vec3::ZERO, 0)).clip, Clip::Idle);
    assert_eq!(controller.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
}

#[test]
fn each_profile_seeks_inside_its_authored_clips() {
    use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
    // (timing, Jump length, Cast length) measured from each authored GLB.
    for (timing, jump, cast) in [
        (BASE_MALE.timing, 1.0 / 30.0 + 1.6, 1.0 / 30.0 + 2.0),
        (BASE_FEMALE.timing, 1.1, 1.2),
        (QUATERNIUS_FEMALE.timing, 2.5, 0.5),
    ] {
        assert!(0.0 <= timing.jump.0 && timing.jump.0 < timing.jump.1);
        assert!(timing.jump.1 <= jump);
        assert!(0.0 <= timing.cast.0 && timing.cast.0 < timing.cast.1);
        assert!(timing.cast.1 <= cast + 1e-4);
        let mut controller = Controller::new(timing);
        controller.step(sample(Vec3::ZERO, 0));
        let mut accepted = sample(Vec3::ZERO, 1);
        accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
        let playback = controller.step(accepted);
        assert_eq!(playback.clip, Clip::Cast);
        assert_eq!(playback.seek, Some(timing.cast.0));
        // The cosmetic release ends when its authored segment does.
        let wall = controller.cast_remaining;
        assert!((timing.cast.0 + wall * playback.speed - timing.cast.1).abs() < 1e-4);
        assert!(wall < 0.6);
    }
}

#[test]
fn late_asset_loading_does_not_replay_an_old_cast() {
    let mut first = sample(Vec3::ZERO, 100);
    first.fighter.cooldowns[SpellId::named("pulse").index()] = 10;
    let playback = controller().step(first);
    assert!(playback.reset);
    assert_eq!(playback.clip, Clip::Idle);
}

#[test]
fn timed_cast_plays_cast_clip_and_clears_on_interrupt() {
    use arena_sim::arena::ActiveCastState;
    let mut controller = controller();
    controller.step(sample(Vec3::ZERO, 0));
    let mut channeling = sample(Vec3::ZERO, 1);
    channeling.fighter.active_cast = Some(ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
        point: None,
        remaining_ticks: 44,
        total_ticks: 45,
    });
    let started = controller.step(channeling);
    assert_eq!(started.clip, Clip::Cast);
    assert!(started.cast_started);
    assert_eq!(started.speed, CHANNEL_SPEED);
    let mut continuing = sample(Vec3::ZERO, 2);
    continuing.fighter.active_cast = Some(ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
        point: None,
        remaining_ticks: 43,
        total_ticks: 45,
    });
    let held = controller.step(continuing);
    assert_eq!(held.clip, Clip::Cast);
    assert!(!held.cast_started);
    let interrupted = controller.step(sample(Vec3::ZERO, 3));
    assert_eq!(interrupted.clip, Clip::Idle);
}

/// A caster of `spell` with `left` ticks to go, or done (`None`), and the
/// clip its look asks for on this tick.
fn casting(spell: &str, left: Option<u32>, tick: u64, asked: Option<(u64, ClipName)>) -> Sample {
    let mut sample = sample(Vec3::ZERO, tick);
    sample.fighter.active_cast = left.map(|remaining_ticks| arena_sim::arena::ActiveCastState {
        spell: SpellId::named(spell),
        target: Some(1),
        point: None,
        remaining_ticks,
        total_ticks: 45,
    });
    sample.gesture = asked.map(|(tick, clip)| crate::spell_vfx::Gesture { tick, clip });
    sample
}

/// A controller over a file with the first `clips` of [`Clip::ALL`].
fn kit(clips: usize) -> Controller {
    let nodes = (0..clips).map(AnimationNodeIndex::new).collect();
    Controller::new_for(1, crate::character::QUATERNIUS_FEMALE.timing, nodes)
}

/// An infusion trails only then (ADR 0200): a run carries a blade as
/// fast as some swings.
#[test]
fn a_body_strikes_with_the_hand_that_cuts_and_never_by_running() {
    use crate::spell_vfx::Gesture;
    use held_weapon::Hand::{Left, Right};
    let at = |x: f32, tick, clip| {
        let mut sample = sample(Vec3::X * x, tick);
        sample.gesture = Some(Gesture { tick: 5, clip });
        sample
    };
    let mut body = kit(Clip::ALL.len());
    for tick in 0..5 {
        body.step(sample(Vec3::X * 0.2 * tick as f32, tick));
        assert!(!body.strikes(Right) && !body.strikes(Left), "{tick}");
    }
    // The slash: only its own hand, and only about its cut.
    let mut struck = Vec::new();
    for tick in 5..60 {
        body.step(at(0.8, tick, ClipName::DaggerSlash));
        assert!(!body.strikes(Left), "{tick}");
        struck.push(body.strikes(Right));
    }
    let some = struck.iter().filter(|&&strikes| strikes).count();
    assert!((1..15).contains(&some), "{some}");
    // The kit's plain strike has no cut of its own: all of it.
    let mut body = kit(Clip::ALL.len());
    for tick in 0..5 {
        body.step(sample(Vec3::ZERO, tick));
    }
    let playback = body.step(at(0.0, 5, ClipName::Attack));
    body.current = Some(playback.clip);
    assert!(body.strikes(Right));
}

#[test]
fn a_weapon_move_lunges_standing_and_leaves_the_legs_to_a_gait_or_flight() {
    use crate::spell_vfx::Gesture;
    let struck = |x: f32, tick, on| {
        let mut sample = sample(Vec3::X * x, tick);
        let clip = ClipName::DaggerSlash;
        sample.gesture = Some(Gesture { tick: on, clip });
        sample
    };
    let mut body = kit(Clip::ALL.len());
    body.step(sample(Vec3::ZERO, 0));
    let playback = body.step(struck(0.0, 1, 1));
    assert_eq!(playback.clip, Clip::SlashRight);
    let pose = playback.swing.unwrap();
    assert!(pose.started && !pose.upper);
    assert_eq!(playback.seek, Some(pose.time));
    assert_eq!(playback.speed, 1.0);
    // It runs off: the legs are the gait's, the cut goes on over them.
    let playback = body.step(struck(0.1, 2, 1));
    assert_eq!(playback.clip, Clip::Right);
    let over = playback.swing.unwrap();
    assert!(over.upper && !over.started && over.time > pose.time);
    // Aloft as well.
    let mut airborne = struck(0.1, 3, 3);
    airborne.fighter.height = 100;
    airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
    airborne.position.y = 0.1;
    let playback = body.step(airborne);
    assert_eq!(playback.clip, Clip::JumpStart);
    assert!(playback.swing.unwrap().upper);
    // A strike of a spell takes the body, and a swing landing right
    // behind it does not cut it short.
    let mut body = kit(Clip::ALL.len());
    body.step(sample(Vec3::ZERO, 0));
    body.step(struck(0.0, 1, 1));
    let mut spell = struck(0.0, 2, 2);
    spell.gesture = Some(Gesture {
        tick: 2,
        clip: ClipName::Attack,
    });
    let playback = body.step(spell);
    assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
    let playback = body.step(struck(0.0, 3, 3));
    assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
    // A reset drops it, and a file without the move strikes as before.
    let playback = body.step(sample(Vec3::ZERO, 0));
    assert_eq!((playback.clip, playback.swing), (Clip::Idle, None));
    let mut body = kit(Clip::KIT_COUNT);
    body.step(sample(Vec3::ZERO, 0));
    let playback = body.step(struck(0.0, 1, 1));
    assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
}

#[test]
fn a_spell_with_a_performance_charges_then_releases_and_a_reset_drops_it() {
    for (spell, clip, charge, release) in [
        (
            "riftcaller_rift_bolt",
            ClipName::CastThrow,
            Clip::ThrowCharge,
            Clip::ThrowRelease,
        ),
        (
            "sundering_lance",
            ClipName::CastHeavy,
            Clip::HeavyCharge,
            Clip::HeavyRelease,
        ),
        (
            "fold_shut",
            ClipName::CastCrush,
            Clip::CrushCharge,
            Clip::CrushRelease,
        ),
    ] {
        let mut body = kit(Clip::ALL.len());
        body.step(sample(Vec3::ZERO, 0));
        let playback = body.step(casting(spell, Some(44), 1, None));
        assert_eq!((playback.clip, playback.seek), (charge, Some(0.0)));
        assert!(playback.performance_started);
        assert!(
            !body
                .step(casting(spell, Some(43), 2, None))
                .performance_started
        );
        // The completion's tick: at once the release, and only once.
        let playback = body.step(casting(spell, None, 3, Some((3, clip))));
        assert_eq!((playback.clip, playback.speed), (release, 1.0));
        assert!(playback.performance_started);
        let playback = body.step(casting(spell, None, 4, Some((3, clip))));
        assert!(playback.clip == release && !playback.performance_started);
        // A jump shows over it, as over any gesture.
        let mut airborne = casting(spell, None, 5, Some((3, clip)));
        airborne.fighter.height = 100;
        airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
        airborne.position.y = 0.1;
        assert_eq!(body.step(airborne).clip, Clip::JumpStart);
        // A reset forgets it.
        assert_eq!(body.step(sample(Vec3::ZERO, 0)).clip, Clip::Idle);
        assert_eq!(body.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
        // Interrupted: straight back to idle.
        body.step(casting(spell, Some(30), 2, None));
        assert_eq!(body.step(casting(spell, None, 3, None)).clip, Clip::Idle);
    }
    // Another spell's cast still plays the shared clip.
    let mut body = kit(Clip::ALL.len());
    body.step(sample(Vec3::ZERO, 0));
    let playback = body.step(casting("rift_bolt", Some(44), 1, None));
    assert_eq!(playback.clip, Clip::Cast);
}

#[test]
fn a_held_character_plays_its_release_and_its_gesture_out_afterwards() {
    // How many frames a release, or a plain cast, shows when held for
    // `held` of them from the third on.
    let shown = |spell: &str, clip, held: u64| {
        let mut body = kit(Clip::ALL.len());
        body.step(sample(Vec3::ZERO, 0));
        let mut frames = 0;
        for tick in 1..200 {
            let mut frame = casting(spell, None, tick, Some((1, clip)));
            frame.held = (3..3 + held).contains(&tick);
            if body.step(frame).clip == Clip::Idle {
                break;
            }
            frames += 1;
        }
        frames
    };
    for (spell, clip) in [
        ("sundering_lance", ClipName::CastHeavy),
        ("unthread", ClipName::Cast),
        ("unthread", ClipName::Attack),
    ] {
        let free = shown(spell, clip, 0);
        assert!(free > 10, "{clip:?}");
        assert_eq!(shown(spell, clip, 6), free + 6, "{clip:?}");
    }
}

#[test]
fn a_character_without_the_performances_falls_back_to_the_cast_clip() {
    for mut body in [kit(Clip::KIT_COUNT), controller()] {
        body.step(sample(Vec3::ZERO, 0));
        let spell = "riftcaller_rift_bolt";
        let playback = body.step(casting(spell, Some(44), 1, None));
        assert_eq!((playback.clip, playback.speed), (Clip::Cast, CHANNEL_SPEED));
        let asked = Some((2, ClipName::CastThrow));
        let playback = body.step(casting(spell, None, 2, asked));
        assert_eq!((playback.clip, playback.speed), (Clip::Cast, CAST_SPEED));
        assert!(playback.cast_started);
    }
}

#[test]
fn multiple_fighters_animate_independently_from_their_own_transforms() {
    let mut app = App::new();
    let (_, nodes_a) =
        AnimationGraph::from_clips(Clip::ALL.map(|_| Handle::<AnimationClip>::default()));
    let (_, nodes_b) =
        AnimationGraph::from_clips(Clip::ALL.map(|_| Handle::<AnimationClip>::default()));
    app.insert_resource(crate::character::CharacterModel::ready(
        &crate::character::QUATERNIUS_FEMALE,
    ))
    .init_resource::<Time>()
    .init_resource::<Time<Fixed>>()
    .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
    .add_systems(Update, animate);

    let f0 = app
        .world_mut()
        .spawn((crate::FighterVisual(0), Transform::default()))
        .id();
    let f1 = app
        .world_mut()
        .spawn((crate::FighterVisual(1), Transform::default()))
        .id();
    let p0 = app
        .world_mut()
        .spawn((
            Controller::new_for(
                0,
                crate::character::QUATERNIUS_FEMALE.timing,
                nodes_a.clone(),
            ),
            AnimationPlayer::default(),
            AnimationTransitions::new(),
        ))
        .id();
    let p1 = app
        .world_mut()
        .spawn((
            Controller::new_for(
                1,
                crate::character::QUATERNIUS_FEMALE.timing,
                nodes_b.clone(),
            ),
            AnimationPlayer::default(),
            AnimationTransitions::new(),
        ))
        .id();
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(1.0 / 60.0));
    app.world_mut().run_schedule(Update);
    // Move ONLY actor 1 forward while actor 0 stays idle.
    app.world_mut()
        .get_mut::<Transform>(f1)
        .unwrap()
        .translation
        .z = -0.05;
    let _ = f0;
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world()
            .get::<AnimationTransitions>(p0)
            .unwrap()
            .get_main_animation(),
        Some(nodes_a[Clip::Idle as usize])
    );
    assert_eq!(
        app.world()
            .get::<AnimationTransitions>(p1)
            .unwrap()
            .get_main_animation(),
        Some(nodes_b[Clip::Forward as usize])
    );
}

#[test]
fn a_class_with_a_stance_stands_in_it_and_runs_with_its_weapons_steady() {
    use crate::{character::QUATERNIUS_FEMALE, held_weapon::Sheathed};
    use arena_sim::classes::Class;
    let nightblade = Class::from_id("nightblade").unwrap();
    for (class, sheathed, clips, stands, runs) in [
        (
            nightblade,
            false,
            Clip::ALL.len(),
            Clip::DaggerOut,
            Clip::DaggerRunForward,
        ),
        (
            nightblade,
            true,
            Clip::ALL.len(),
            Clip::DaggerAway,
            Clip::Forward,
        ),
        // A kit without the stances yet, and one without any clip of
        // its own, and a class that has no stance.
        (
            nightblade,
            false,
            Clip::PERFORM_COUNT,
            Clip::Idle,
            Clip::Forward,
        ),
        (
            nightblade,
            false,
            Clip::KIT_COUNT,
            Clip::Idle,
            Clip::Forward,
        ),
        (
            Class::Riftcaller,
            false,
            Clip::ALL.len(),
            Clip::Idle,
            Clip::Forward,
        ),
        // With its weapon on its back every class stands alike (ADR 0175).
        (
            Class::Riftcaller,
            true,
            Clip::ALL.len(),
            Clip::DaggerAway,
            Clip::Forward,
        ),
        (
            Class::Riftcaller,
            true,
            Clip::PERFORM_COUNT,
            Clip::Idle,
            Clip::Forward,
        ),
    ] {
        let mut app = App::new();
        let nodes: Vec<_> = (0..clips).map(AnimationNodeIndex::new).collect();
        let mut practice = crate::Practice::new(&arena_map::colosseum(), 1);
        practice.arena = Arena::seated(arena_map::colosseum().layout, &[class; 2]).unwrap();
        app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .insert_resource(Sheathed(sheathed))
            .insert_resource(practice)
            .add_systems(Update, animate);
        let fighter = (crate::FighterVisual(0), Transform::default());
        let fighter = app.world_mut().spawn(fighter).id();
        let player = app
            .world_mut()
            .spawn((
                Controller::new_for(0, QUATERNIUS_FEMALE.timing, nodes.clone()),
                AnimationPlayer::default(),
                AnimationTransitions::new(),
            ))
            .id();
        let mut z = 0.0;
        let mut plays = |app: &mut App, step: f32, clips: &[Clip]| {
            z -= step;
            let mut at = app.world_mut().get_mut::<Transform>(fighter).unwrap();
            at.translation.z = z;
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(1.0 / 60.0));
            app.world_mut().run_schedule(Update);
            let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
            let main = transitions.get_main_animation();
            let found = clips
                .iter()
                .find(|clip| main == Some(nodes[**clip as usize]));
            *found.unwrap_or_else(|| panic!("{class:?} plays {main:?}, not {clips:?}"))
        };
        plays(&mut app, 0.0, &[stands]);
        plays(&mut app, 0.05, &[runs]);
        if stands != Clip::DaggerAway || class != nightblade {
            continue;
        }
        // Drawn on the run: the arms see to it, the legs run on, and the
        // run becomes the one with weapons, once.
        app.insert_resource(Sheathed(false));
        let over = nodes[Clip::DaggerDrawUpper as usize];
        let (mut seen, mut run) = (0, Clip::Forward);
        for _ in 0..70 {
            let either = [run, Clip::DaggerRunForward];
            run = plays(&mut app, 0.05, &either);
            let body = app.world().get::<AnimationPlayer>(player).unwrap();
            seen += usize::from(body.animation(over).is_some());
        }
        assert!((47..64).contains(&seen), "{seen}");
        assert_eq!(run, Clip::DaggerRunForward);
        let body = app.world().get::<Controller>(player).unwrap();
        assert_eq!(body.hands(), Some([true; 2]));
    }
}

/// The user's report of 2026-12-22: between ahead and the side the legs
/// ran straight to the side, and she slid.
#[test]
fn the_legs_run_the_way_the_body_goes_whatever_clip_is_on() {
    let left_of_ahead = |degrees: f32| {
        let (left, ahead) = degrees.to_radians().sin_cos();
        Vec2::new(-left, -ahead) * 6.0
    };
    for (went, clip, legs) in [
        (0.0, Clip::Forward, 0.0),
        (20.0, Clip::Forward, 20.0),
        (45.0, Clip::Left, 45.0),
        (-45.0, Clip::Right, -45.0),
        (90.0, Clip::Left, 90.0),
        (-90.0, Clip::Right, -90.0),
        (105.0, Clip::Left, 105.0),
        // Backwards at a slant: the legs point away from where she goes.
        (135.0, Clip::Backward, -45.0),
        (-135.0, Clip::Backward, 45.0),
        (180.0, Clip::Backward, 0.0),
    ] {
        let velocity = left_of_ahead(went);
        let found = locomotion(velocity, Some(Clip::Idle), true);
        assert_eq!(found, clip, "{went}");
        let way = bearing(found, velocity).to_degrees();
        assert!((way - legs).abs() < 0.01, "{went}: {way}");
    }
    // A kit whose strafe is a shuffle slants to the side either way.
    let back = locomotion(left_of_ahead(135.0), Some(Clip::Idle), false);
    assert_eq!(back, Clip::Left);
    assert_eq!(bearing(Clip::JumpStart, left_of_ahead(90.0)), 0.0);
}

#[test]
fn hips_that_turn_far_take_longer_to_blend() {
    use Clip::*;
    assert_eq!(turn_ms(Some(Forward), Left), Some(220));
    assert_eq!(turn_ms(Some(Right), Idle), Some(220));
    assert_eq!(turn_ms(Some(Left), Right), Some(280));
    assert_eq!(turn_ms(Some(Left), JumpStart), Some(130));
    for (from, to) in [(Forward, Backward), (Idle, Forward), (Left, Cast)] {
        assert_eq!(turn_ms(Some(from), to), None);
    }
    assert_eq!(turn_ms(None, Left), None);
}

#[test]
fn the_share_of_hands_that_grip_by_themselves_is_the_stances_weight() {
    let body = kit(Clip::ALL.len());
    let mut player = AnimationPlayer::default();
    assert_eq!(body.grips(&player), 0.0);
    player.play(body.nodes[Clip::SlashRight as usize]);
    assert_eq!(body.grips(&player), 0.0);
    player
        .play(body.nodes[Clip::DaggerReady as usize])
        .set_weight(3.0);
    assert_eq!(body.grips(&player), 0.75);
    player.stop(body.nodes[Clip::SlashRight as usize]);
    assert_eq!(body.grips(&player), 1.0);
}

/// A Nightblade standing alone: the clip it plays and which hands hold
/// their daggers, frame by frame.
fn watched(
    sheathed: bool,
    engaged: impl Fn(usize) -> bool,
    strikes_at: Option<usize>,
) -> Vec<(Clip, [bool; 2])> {
    use crate::{character::QUATERNIUS_FEMALE, held_weapon::Sheathed};
    use arena_sim::{arena::Engaged, classes::Class};
    let nightblade = Class::from_id("nightblade").unwrap();
    let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
    let layout = arena_map::colosseum().layout;
    let seated = Arena::seated(layout.clone(), &[nightblade; 2]).unwrap();
    let mut app = App::new();
    app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .insert_resource(Sheathed(sheathed))
        .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
        .add_systems(Update, animate);
    app.world_mut()
        .spawn((crate::FighterVisual(0), Transform::default()));
    let player = app
        .world_mut()
        .spawn((
            Controller::new_for(0, QUATERNIUS_FEMALE.timing, nodes.clone()),
            AnimationPlayer::default(),
            AnimationTransitions::new(),
        ))
        .id();
    let mut seen = Vec::new();
    for frame in 0..240 {
        let mut fighters = seated.fighters().to_vec();
        fighters[0].engaged = engaged(frame).then_some(Engaged {
            actor: 1,
            chosen: true,
        });
        let tick = frame as u64;
        let mut practice = app.world_mut().resource_mut::<crate::Practice>();
        practice.arena = Arena::restore(layout.clone(), tick, fighters, None).unwrap();
        if strikes_at == Some(frame) {
            practice.vfx.ask(0, tick, ClipName::DaggerSlash);
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.world_mut().run_schedule(Update);
        let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
        let main = transitions.get_main_animation();
        let clip = Clip::ALL
            .into_iter()
            .find(|clip| main == Some(nodes[*clip as usize]));
        let hands = app.world().get::<Controller>(player).unwrap().hands();
        seen.push((clip.unwrap(), hands.unwrap()));
    }
    seen
}

fn in_order(seen: &[(Clip, [bool; 2])]) -> Vec<Clip> {
    let mut clips: Vec<_> = seen.iter().map(|(clip, _)| *clip).collect();
    clips.dedup();
    clips
}

#[test]
fn an_enemy_engaged_brings_the_ready_stance_and_letting_go_the_players_own_choice() {
    let fight = |frame: usize| (10..100).contains(&frame);
    let seen = watched(false, fight, None);
    assert_eq!(
        in_order(&seen),
        [
            Clip::DaggerOut,
            Clip::DaggerToReady,
            Clip::DaggerReady,
            Clip::DaggerToOut,
            Clip::DaggerOut
        ]
    );
    assert!(seen.iter().all(|(_, hands)| *hands == [true; 2]));
    // Sheathed: drawn for the fight, and put back after it.
    let seen = watched(true, fight, None);
    assert_eq!(
        in_order(&seen),
        [
            Clip::DaggerAway,
            Clip::DaggerDrawReady,
            Clip::DaggerReady,
            Clip::DaggerToOut,
            Clip::DaggerStow,
            Clip::DaggerAway
        ]
    );
    assert_eq!((seen[0].1, seen[90].1), ([false; 2], [true; 2]));
    assert_eq!(seen.last().unwrap().1, [false; 2]);
}

#[test]
fn a_strike_never_waits_for_the_weapons_to_be_drawn() {
    for frame in [10, 20, 40] {
        let seen = watched(true, |at| at >= 10, Some(frame));
        assert_eq!(seen[frame], (Clip::SlashRight, [true; 2]), "{frame}");
        // It ends in the ready stance, with nothing to make up for.
        let after: Vec<_> = in_order(&seen[frame..]);
        assert_eq!(after, [Clip::SlashRight, Clip::DaggerReady]);
    }
}

#[test]
fn a_shade_stands_in_its_owners_stance_and_other_summons_do_not() {
    use crate::character::QUATERNIUS_FEMALE;
    use arena_sim::{classes::Class, spells::SummonId};
    let nightblade = Class::from_id("nightblade").unwrap();
    for (unit, clip) in [
        ("umbral_shade", Clip::DaggerOut),
        ("test_ghoul", Clip::Idle),
        ("rootbound_hound", Clip::Idle),
    ] {
        let mut practice = crate::Practice::new(&arena_map::colosseum(), 1);
        let layout = arena_map::colosseum().layout;
        let seated = Arena::seated(layout.clone(), &[nightblade; 2]).unwrap();
        let mut fighters = seated.fighters().to_vec();
        fighters.push(Combatant::summoned(
            SummonId::named(unit).unwrap(),
            0,
            nightblade,
            (fighters[0].position, 0),
            0,
        ));
        practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let mut app = App::new();
        // Its owner's weapons put away change nothing: it holds its own.
        app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .insert_resource(held_weapon::Sheathed(true))
            .insert_resource(practice)
            .add_systems(Update, animate);
        app.world_mut()
            .spawn((crate::FighterVisual(2), Transform::default()));
        let player = app
            .world_mut()
            .spawn((
                Controller::new_for(2, QUATERNIUS_FEMALE.timing, nodes.clone()),
                AnimationPlayer::default(),
                AnimationTransitions::new(),
            ))
            .id();
        app.world_mut().run_schedule(Update);
        let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
        let playing = transitions.get_main_animation();
        assert_eq!(playing, Some(nodes[clip as usize]), "{unit}");
    }
}
