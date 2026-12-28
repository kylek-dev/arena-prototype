//! The player's own fighter, moved at once and set right by the server.
use crate::network::view::CORRECTION_SNAP;
use arena_protocol::{InputFrame, ServerMessage, Snapshot, TickEvent, WireAction, WireEvent};
use arena_sim::arena::{ActorInput, Arena};
use arena_sim::spells::SpellId;
use bevy::math::Vec3;
use bevy::prelude::*;

use crate::network::events::{Shown, teleported};
use crate::network::seats::remap_motion;
use crate::network::tests::{
    feed, forward, hub_tick, joined, layout, nightblade_hub, running_session, snapshot,
};
use crate::network::view::{place, settle};
use crate::network::{Phase, Session};

#[test]
fn the_players_own_cast_and_timers_skip_the_interpolation_delay() {
    use arena_protocol::WireSpell;
    use arena_sim::arena::ActiveCastState;
    use arena_sim::spells::SpellId;

    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    let mut frames = Vec::new();
    for _ in 0..9 {
        server.step(&[]);
        frames.push(snapshot(&server, 0, vec![], &[true, true]));
    }
    // On the newest tick both fighters start casting and this player spent
    // resource on a global cooldown.
    let mut fighters = server.fighters().to_vec();
    let cast = |target| ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(target),
        point: None,
        remaining_ticks: 45,
        total_ticks: 45,
    };
    fighters[0].active_cast = Some(cast(1));
    fighters[0].gcd_remaining = 45;
    let mana = fighters[0].resource(arena_sim::classes::Resource::Mana);
    fighters[0].set_resource(arena_sim::classes::Resource::Mana, mana - 10);
    fighters[1].active_cast = Some(cast(0));
    let newest = Arena::restore(layout(), 10, fighters.clone(), None).unwrap();
    let started = |actor| TickEvent {
        tick: 9,
        event: WireEvent::CastStarted {
            actor,
            spell: WireSpell::named("rift_bolt"),
            target: Some(1 - actor),
            duration_ticks: 45,
        },
    };
    frames.push(snapshot(
        &newest,
        0,
        vec![started(0), started(1)],
        &[true, true],
    ));
    session.receive(&feed(1, frames), 0.0, &layout());
    // The view trails at tick 7, yet the player's own cast, cooldown and
    // resource are the newest snapshot's, and its cast start shows at once.
    let view = session.view(0.0, 0.0).unwrap();
    assert_eq!(view.tick, 7);
    assert_eq!(view.fighters[0].active_cast, fighters[0].active_cast);
    assert_eq!(view.fighters[0].gcd_remaining, 45);
    assert_eq!(view.fighters[0].resources, fighters[0].resources);
    assert_eq!(
        view.shown,
        vec![Shown::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: 45,
        }]
    );
    // The opponent stays in step with where it is drawn.
    assert_eq!(view.fighters[1].active_cast, None);
    let mut shown = Vec::new();
    for frame in 1..=4 {
        let now = f64::from(frame) / 30.0;
        shown.extend(session.view(1.0 / 30.0, now).unwrap().shown);
    }
    assert_eq!(
        shown,
        vec![Shown::CastStarted {
            actor: 1,
            spell: SpellId::named("rift_bolt"),
            target: Some(0),
            duration_ticks: 45,
        }]
    );
}

#[test]
fn the_players_own_fighter_moves_at_once_and_agrees_with_the_server() {
    let (mut session, mut server) = running_session();
    let start = session.own().unwrap().current;
    assert_eq!(start, place(&server.fighters()[0]));
    // The input moves the fighter before any server reply.
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    let own = session.own().unwrap();
    let step = arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0;
    assert_eq!(own.previous, start);
    assert!((own.current.z - (start.z - step)).abs() < 1e-4);
    assert_eq!(session.stats.predicted_ticks, 1);
    // Half-way through the tick it is drawn half-way along the step.
    assert!((own.at(0.5).z - (start.z - step / 2.0)).abs() < 1e-4);
    // The server applies the same input: no correction, nothing pending.
    server.advance(&[forward()]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.05,
        &layout(),
    );
    assert_eq!(session.stats.corrections, 0);
    assert_eq!(session.stats.predicted_ticks, 0);
    assert_eq!(session.own().unwrap().current, own.current);
    assert_eq!(session.own().unwrap().offset, Vec3::ZERO);
    assert_eq!(session.predicted(), Some(server.fighters()[0].clone()));
    // The HUD and rendering show the predicted fighter, not the delayed view.
    let view = session.view(0.0, 0.05).unwrap();
    assert_ne!(view.positions[0], own.current, "the view itself is delayed");
}

#[test]
fn a_disagreeing_server_is_eased_in_rather_than_snapped() {
    let (mut session, mut server) = running_session();
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    let drawn = session.own().unwrap().at(1.0);
    // The server acknowledges the input but the fighter stood still.
    server.advance(&[]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.05,
        &layout(),
    );
    assert_eq!(session.stats.corrections, 1);
    assert_eq!(
        session.stats.last_correction_mm,
        Some(arena_sim::arena::MOVE_PER_TICK as u64)
    );
    let own = session.own().unwrap();
    assert_eq!(own.current, place(&server.fighters()[0]));
    // At first it is still drawn where it was ...
    assert!((own.at(1.0) - drawn).length() < 1e-4);
    // ... and the difference fades within a few frames.
    for _ in 0..30 {
        session.view(1.0 / 60.0, 0.05);
    }
    assert!((session.own().unwrap().at(1.0) - own.current).length() < 1e-3);
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert_eq!(status["corrections"], 1);
    assert_eq!(status["lastCorrectionMm"], arena_sim::arena::MOVE_PER_TICK);
    assert_eq!(status["predictedTicks"], 0);
}

#[test]
fn nothing_is_predicted_while_waiting_and_a_new_socket_starts_over() {
    let mut session = joined(0, 1);
    let server = Arena::practice(layout(), 1).unwrap();
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true, false])]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Waiting);
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    assert_eq!(session.own(), None, "nothing is drawn ahead while waiting");
    assert_eq!(session.stats.predicted_ticks, 1, "but the input is kept");
    // The match starts with that input still in flight; the server applies
    // it on its first tick and the prediction agrees.
    let mut server = server;
    let mut slot = ActorInput::default();
    InputFrame {
        seq: 1,
        movement: [0, -1000],
        facing: 0,
        jump: false,
        action: WireAction::None,
        view_tick: 0,
        cast_buffer: 0,
        target: None,
        cancel_aura: None,
    }
    .merge_into(&mut slot);
    server.advance(&[slot]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.1,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(session.stats.corrections, 0);
    assert_eq!(session.predicted(), Some(server.fighters()[0].clone()));
    let (mut session, _) = running_session();
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    assert!(session.own().is_some());
    session.receive(&feed(2, vec![]), 0.1, &layout());
    assert_eq!(
        session.own(),
        None,
        "a reconnect waits for the server again"
    );
}

#[test]
fn a_catch_up_burst_sends_two_inputs_a_frame_and_predicts_only_those() {
    let (mut session, _) = running_session();
    let start = session.own().unwrap().current;
    // A tab back from the background runs seven fixed ticks in one frame.
    let sent = (0..7)
        .filter_map(|_| session.input([0, -1000], 0, false, None, 5.0))
        .count();
    assert_eq!(sent, 2);
    assert_eq!(session.stats.skipped_inputs, 5);
    assert_eq!(
        (
            session.stats.steps_per_second,
            session.stats.sent_per_second
        ),
        (7, 2)
    );
    assert_eq!(session.stats.predicted_ticks, 2);
    let step = arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0;
    assert!((session.own().unwrap().current.z - (start.z - 2.0 * step)).abs() < 1e-4);
    // The next frame sends again.
    assert!(session.input([0, -1000], 0, false, None, 5.01).is_some());
}

#[test]
fn sending_is_paced_to_keep_one_input_queued_on_the_server() {
    let (mut session, mut server) = running_session();
    // The first snapshot shows an empty queue: send a little faster to
    // build one input of cushion.
    assert!(session.pace() < 1.0);
    let snapshot_with = |server: &Arena, queued: u8| {
        let mut snapshot = Snapshot::capture(server, 0, vec![], &[true, true]);
        snapshot.queued = queued;
        ServerMessage::Snapshot(snapshot).encode()
    };
    // A long queue slows sending (a longer interval) ...
    for _ in 0..60 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 4)]), 0.0, &layout());
    }
    assert!(session.pace() > 1.03, "{}", session.pace());
    assert!(session.pace() <= 1.0 + arena_protocol::prediction::MAX_PACE);
    // ... an empty one speeds it up, and one queued input holds it steady.
    for _ in 0..60 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 0)]), 0.0, &layout());
    }
    assert!(session.pace() < 0.97, "{}", session.pace());
    for _ in 0..120 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 1)]), 0.0, &layout());
    }
    assert!((session.pace() - 1.0).abs() < 0.002, "{}", session.pace());
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert!((status["queued"].as_f64().unwrap() - 1.0).abs() < 0.1);
    assert_eq!(status["queuedMin"], 1);
    // Not running: plain rules tick.
    assert_eq!(joined(0, 1).pace(), 1.0);
}

#[test]
fn returning_from_a_background_tab_keeps_the_server_rate_and_full_speed() {
    // A server 9% slow against this clock. The tab hides for ten seconds,
    // then the queued snapshots trickle in over the next six.
    let mut server = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    server.step(&[]);
    let mut session = joined(0, 1);
    // Parsed once: this loop runs about ten thousand frames.
    let layout = layout();
    let local_per_tick = 1.09 / 30.0;
    let truth = 30.0 / 1.09;
    let mut pending: std::collections::VecDeque<(f64, Vec<u8>)> = Default::default();
    for tick in 1..1200u64 {
        server.step(&[]);
        let sent = tick as f64 * local_per_tick;
        let arrives = if (300..600).contains(&tick) {
            sent + 10.0 - (tick - 300) as f64 / 30.0 + (tick - 300) as f64 * 0.02
        } else if (600..800).contains(&tick) {
            sent + 6.0 * (800 - tick) as f64 / 200.0
        } else {
            sent
        };
        pending.push_back((arrives, snapshot(&server, 0, vec![], &[true, true])));
    }
    let mut now = 0.0;
    let mut worst: f64 = 0.0;
    // Frames the runtime holds while the engine is paused, in order.
    let mut held: Vec<Vec<u8>> = Vec::new();
    let hidden = 300.0 * local_per_tick..300.0 * local_per_tick + 10.0;
    while now < 1200.0 * local_per_tick {
        now += 1.0 / 240.0;
        while pending.front().is_some_and(|(at, _)| *at <= now) {
            held.push(pending.pop_front().unwrap().1);
        }
        if hidden.contains(&now) {
            continue;
        }
        session.receive(&feed(1, std::mem::take(&mut held)), now, &layout);
        // After the first estimate (about a second of snapshots).
        if now > 2.0 {
            worst = worst.max((session.tick_rate() - truth).abs());
        }
    }
    assert!(
        worst < 0.5,
        "the server rate was misjudged by {worst} ticks/s"
    );
}

/// ADR 0106: a correction while the predicted fighter is under a timed
/// move eases however large; otherwise a large one snaps. A remote
/// fighter snaps where a teleport or swap put it (its `Displaced` event of
/// kind `Teleport`), and a charge's goal names the unit in local order.
#[test]
fn timed_moves_ease_and_teleports_snap() {
    use arena_protocol::{WireDisplacement, WireSpell};
    use arena_sim::forced::{ForcedMotion, MotionGoal};
    let mut fighter = Arena::practice(layout(), 1).unwrap().fighters()[0].clone();
    let big = Vec3::new(CORRECTION_SNAP + 1.0, 0.0, 0.0);
    let small = Vec3::new(CORRECTION_SNAP / 2.0, 0.0, 0.0);
    assert_eq!(settle(big, Some(&fighter), false), Vec3::ZERO);
    assert_eq!(settle(small, Some(&fighter), false), small);
    assert_eq!(settle(big, None, false), Vec3::ZERO);
    // Standing (ADR 0141), the height is drawn exactly: only the ground
    // correction fades.
    let lifted = Vec3::new(0.2, 0.3, -0.1);
    assert_eq!(
        settle(lifted, Some(&fighter), true),
        Vec3::new(0.2, 0.0, -0.1)
    );
    assert_eq!(settle(lifted, Some(&fighter), false), lifted);
    fighter.motion = Some(ForcedMotion {
        kind: arena_sim::arena::Displacement::Dash,
        spell: SpellId::named("test_ashen"),
        goal: MotionGoal::Point(arena_sim::arena::Position { x: 0, z: 0 }),
        step_mm: 900,
        remaining_ticks: 10,
        untargetable: true,
    });
    assert_eq!(settle(big, Some(&fighter), false), big);

    let displaced = |target: u8, kind: WireDisplacement| TickEvent {
        tick: 1,
        event: WireEvent::Displaced {
            actor: 0,
            target,
            spell: WireSpell::named("test_misplace"),
            kind,
            from: [0, 0],
            to: [0, 0],
        },
    };
    let events = [
        displaced(1, WireDisplacement::Teleport),
        displaced(2, WireDisplacement::Pull),
        displaced(3, WireDisplacement::Teleport),
    ];
    // Server actors 1 and 3 teleported; locally the order is reversed.
    assert_eq!(teleported(&events, Some), 0b1010);
    assert_eq!(teleported(&events, |server| Some(3 - server)), 0b0101);
    assert_eq!(teleported(&events, |_| None), 0);
    // A charge at server actor 3 follows local unit 0.
    let mut charger = fighter.clone();
    charger.motion = Some(ForcedMotion {
        kind: arena_sim::arena::Displacement::Charge,
        spell: SpellId::named("test_rush"),
        goal: MotionGoal::Unit {
            actor: 3,
            stop_mm: 1_500,
        },
        step_mm: 1_000,
        remaining_ticks: 90,
        untargetable: false,
    });
    remap_motion(&mut charger, |server| Some(3 - server));
    assert_eq!(
        charger.motion.unwrap().goal,
        MotionGoal::Unit {
            actor: 0,
            stop_mm: 1_500
        }
    );
}

/// The user, 2026-12-18: "Teleports drop you mid air, you should stay on
/// the ground." The rules put a teleported player on the floor; the client
/// draws it standing there at once, even where the way is too short for a
/// correction to snap, instead of easing it down out of its jump.
#[test]
fn the_players_own_teleport_is_drawn_on_the_ground_at_once_however_short() {
    use arena_protocol::{WireDisplacement, WireSpell};
    let landing = |teleport: bool| {
        let (mut session, mut server) = running_session();
        // Into a jump: the server agrees with every input.
        for seq in 1..=4u32 {
            session
                .input([0, 0], 0, seq == 1, None, f64::from(seq) / 30.0)
                .unwrap();
            server.advance(&[ActorInput {
                jump: seq == 1,
                facing: Some(0),
                ..ActorInput::default()
            }]);
            session.receive(
                &feed(1, vec![snapshot(&server, seq, vec![], &[true, true])]),
                f64::from(seq) / 30.0,
                &layout(),
            );
        }
        assert!(session.own().unwrap().current.y > 0.5, "in the air");
        // Then 1 m aside, on the floor.
        let mut fighters = server.fighters().to_vec();
        fighters[0].position.z += 1_000;
        fighters[0].height = 0;
        fighters[0].vertical_velocity = 0;
        let mut server = Arena::restore(layout(), server.tick(), fighters, None).unwrap();
        server.advance(&[]);
        let moved = TickEvent {
            tick: server.tick(),
            event: WireEvent::Displaced {
                actor: 0,
                target: 0,
                spell: WireSpell::named("test_blink"),
                kind: WireDisplacement::Teleport,
                from: [0, 0],
                to: [0, 1_000],
            },
        };
        let events = if teleport { vec![moved] } else { vec![] };
        session.receive(
            &feed(1, vec![snapshot(&server, 4, events, &[true, true])]),
            0.2,
            &layout(),
        );
        (session.own().unwrap(), place(&server.fighters()[0]))
    };
    let (own, at) = landing(true);
    assert_eq!(at.y, 0.0);
    for fraction in [0.0, 0.5, 1.0] {
        assert_eq!(own.at(fraction), at);
    }
    // Without a teleport so short a correction eases along the ground, as
    // before, but a body the rules stand on the floor is drawn on it at
    // once (ADR 0141): it never floats down out of its jump.
    let (own, at) = landing(false);
    assert_eq!(own.at(1.0).y, 0.0);
    assert_ne!(own.at(1.0), at);
    assert_eq!(own.current, at);
}

/// The same in a hub world, by a real Shadeslip cast mid-jump from beside
/// its landing.
#[test]
fn a_short_shadeslip_mid_jump_in_the_hub_is_drawn_on_the_ground_at_once() {
    let slip = SpellId::named("shadeslip");
    let (world, me, dummy, mut session) = nightblade_hub();
    let post = world.fighters()[dummy].clone();
    let mut probe = world.clone();
    let mut there = Session::default();
    hub_tick(&mut probe, &mut there, me, Some((slip, dummy)));
    let landing = probe.fighters()[me].position;
    assert_ne!(landing, world.fighters()[me].position);
    let mut fighters = world.fighters().to_vec();
    // Half a metre further out than where it lands.
    let out = |landing: i32, post: i32| landing + (landing - post) / 3;
    fighters[me].position = arena_sim::arena::Position {
        x: out(landing.x, post.position.x),
        z: out(landing.z, post.position.z),
    };
    fighters[me].height = 1_000;
    fighters[me].vertical_velocity = 60;
    let mut world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    hub_tick(&mut world, &mut session, me, None);
    assert!(session.own().unwrap().current.y > 0.5, "in the air");
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    let at = place(&world.fighters()[me]);
    assert_eq!(world.fighters()[me].position, landing, "it landed");
    assert_eq!(at.y, 0.0);
    let own = session.own().unwrap();
    for fraction in [0.0, 1.0] {
        assert!((own.at(fraction) - at).length() < 1e-4, "{own:?} {at:?}");
    }
}
