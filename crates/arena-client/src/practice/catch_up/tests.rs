use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::Arena;
use bevy::prelude::*;

use crate::network::receive::Net;
use crate::practice::catch_up::{CatchUp, PRACTICE_CATCH_UP_MAX_TICKS, practice_catch_up};
use crate::practice::{Practice, simulate};
use crate::{network, startup};

#[test]
fn catch_up_repays_whole_ticks_keeps_the_remainder_and_caps_long_gaps() {
    let tick = 1.0 / TICKS_PER_SECOND as f64;
    let mut debt = CatchUp::default();
    // Normal frames lose nothing.
    assert_eq!(debt.take_ticks(0.0, tick), 0);
    // Half a tick waits; the next half completes it.
    assert_eq!(debt.take_ticks(tick * 0.5, tick), 0);
    assert_eq!(debt.take_ticks(tick * 0.6, tick), 1);
    assert!(debt.debt_secs > 0.0 && debt.debt_secs < tick);
    // Ten seconds hidden: 300 ticks.
    let mut debt = CatchUp::default();
    assert_eq!(debt.take_ticks(10.0 + tick * 0.01, tick), 300);
    // An hour hidden is capped at one minute and leaves no debt behind.
    let mut debt = CatchUp::default();
    assert_eq!(debt.take_ticks(3_600.0, tick), PRACTICE_CATCH_UP_MAX_TICKS);
    assert_eq!(debt.debt_secs, 0.0);
    // Nonsense inputs never schedule work.
    let mut debt = CatchUp::default();
    assert_eq!(debt.take_ticks(f64::NAN, tick), 0);
    assert_eq!(debt.take_ticks(-5.0, tick), 0);
    assert_eq!(debt.take_ticks(f64::INFINITY, tick), 0);
    assert_eq!(debt.take_ticks(1.0, 0.0), 0);
    assert_eq!(debt.debt_secs, 0.0);
}

#[test]
fn practice_regenerates_through_a_hidden_tab_gap_but_matches_do_not_catch_up() {
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    let build = || {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                20,
            )))
            .add_systems(PreUpdate, practice_catch_up)
            .add_systems(FixedUpdate, simulate);
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            let mut fighters = practice.arena.fighters().to_vec();
            fighters[0].set_resource(arena_sim::classes::Resource::Mana, 0);
            let layout = practice.arena.layout().clone();
            practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        }
        app.update();
        app
    };

    let mut app = build();
    let before = app.world().resource::<Practice>().arena.tick();
    // The browser withholds frames for ten seconds, then resumes.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
    app.update();
    let practice = app.world().resource::<Practice>();
    let advanced = practice.arena.tick() - before;
    // 9.75 s replayed by catch-up plus 0.25 s through the clamped fixed loop.
    assert!(
        (TICKS_PER_SECOND * 10 - 1..=TICKS_PER_SECOND * 10).contains(&advanced),
        "{advanced}"
    );
    // Ten seconds of regeneration (capped at the pool), give or take a
    // tick's worth.
    let regen = arena_sim::spells::class_kit(arena_sim::classes::Class::DEFAULT)
        .resource(arena_sim::classes::Resource::Mana)
        .and_then(|kit| kit.regen)
        .unwrap();
    let ten_seconds = (u64::from(regen.amount) * TICKS_PER_SECOND * 10 / regen.every_ticks).min(
        u64::from(arena_sim::spells::max_resource(
            arena_sim::classes::Class::DEFAULT,
            arena_sim::classes::Resource::Mana,
        )),
    );
    assert!(
        u64::from(practice.arena.fighters()[0].resource(arena_sim::classes::Resource::Mana))
            >= ten_seconds * 95 / 100
    );
    assert!(practice.catch_up.debt_secs < 1.0 / TICKS_PER_SECOND as f64);

    // Slow frames behind the loading overlay are not time away.
    let mut app = build();
    app.init_resource::<startup::State>();
    let before = app.world().resource::<Practice>().arena.tick();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
    app.update();
    let advanced = app.world().resource::<Practice>().arena.tick() - before;
    assert!(advanced <= 8, "only the clamped 250 ms ran: {advanced}");
    assert_eq!(
        app.world().resource::<Practice>().catch_up,
        CatchUp::default()
    );

    // A match's clock belongs to the server: nothing is replayed locally.
    let mut app = build();
    app.world_mut().resource_mut::<Net>().session = Some(network::Session::default());
    let before = app.world().resource::<Practice>().arena.tick();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
    app.update();
    assert_eq!(app.world().resource::<Practice>().arena.tick(), before);
}
