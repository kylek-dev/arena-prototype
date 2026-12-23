//! Films how a class stands and moves with its weapons (ADR 0143) instead
//! of a spell: `cargo run -p arena-proclab -- --vfx-lab <class> --stances
//! --film DIR`. The player puts the weapons away and draws them, is engaged
//! with an enemy and let go, strikes, runs each way and jumps, on one
//! timetable, so that every stance and every change between them is seen
//! in the game's own drawing.
use bevy::prelude::*;

use super::{Entry, Lab, Staging};
use crate::{Practice, held_weapon::Sheathed, spell_vfx::registry::ClipName};

/// Seconds the whole timetable takes.
const PERIOD: f32 = 42.0;

/// What the player does at a moment of the loop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Doing {
    sheathed: bool,
    engaged: bool,
    /// As the movement keys say it: right, back.
    way: Vec2,
}

/// From when (s), and what. Each holds until the next.
const DOINGS: [(f32, Doing); 26] = {
    const fn doing(sheathed: bool, engaged: bool, x: f32, y: f32) -> Doing {
        Doing {
            sheathed,
            engaged,
            way: Vec2::new(x, y),
        }
    }
    [
        // Away, drawn, ready, struck from, let go, put away.
        (0.0, doing(true, false, 0.0, 0.0)),
        (1.5, doing(false, false, 0.0, 0.0)),
        (3.8, doing(false, true, 0.0, 0.0)),
        (8.2, doing(false, false, 0.0, 0.0)),
        (10.0, doing(true, false, 0.0, 0.0)),
        // An attack with the weapons away: the page draws them first, and
        // the enemy is engaged a round trip later.
        (11.8, doing(false, false, 0.0, 0.0)),
        (11.9, doing(false, true, 0.0, 0.0)),
        // Each way round a square, the weapons drawn.
        (13.5, doing(false, true, 0.0, -1.0)),
        (14.7, doing(false, true, 1.0, 0.0)),
        (15.9, doing(false, true, 0.0, 1.0)),
        (17.1, doing(false, true, -1.0, 0.0)),
        (18.3, doing(false, true, 0.0, 0.0)),
        // Put away and drawn on the run.
        (20.6, doing(true, false, 0.0, -1.0)),
        (22.0, doing(true, true, 0.0, -1.0)),
        (23.2, doing(true, true, 0.0, 0.0)),
        (24.2, doing(false, false, 0.0, 0.0)),
        // Drawn by choice, and the enemy engaged half way and at the end.
        (25.0, doing(true, false, 0.0, 0.0)),
        (26.5, doing(false, false, 0.0, 0.0)),
        (26.95, doing(false, true, 0.0, 0.0)),
        (28.4, doing(false, false, 0.0, 0.0)),
        (29.2, doing(true, false, 0.0, 0.0)),
        (30.7, doing(false, false, 0.0, 0.0)),
        (31.4, doing(false, true, 0.0, 0.0)),
        // Long enough in each to look about and blink.
        (33.0, doing(true, false, 0.0, 0.0)),
        (37.5, doing(false, false, 0.0, 0.0)),
        (PERIOD, doing(true, false, 0.0, 0.0)),
    ]
};

/// When a blow lands (s), and the move it asks for.
const STRIKES: [(f32, ClipName); 4] = [
    (5.4, ClipName::DaggerSlash),
    (6.4, ClipName::DaggerSlash),
    (7.4, ClipName::DaggerSlash),
    (14.2, ClipName::DaggerSlash),
];

/// When the player jumps (s): standing ready, on the run to the side and on
/// the run ahead, coming down while it still runs.
const JUMPS: [f32; 3] = [18.6, 14.8, 22.05];

fn doing(clock: f32) -> Doing {
    let mut now = DOINGS[0].1;
    for (from, doing) in DOINGS {
        if clock >= from {
            now = doing;
        }
    }
    now
}

/// The one thing the lab loops when it shows stances.
pub(super) fn only(lab: &mut Lab) {
    lab.entries.truncate(1);
    let entry = &mut lab.entries[0];
    *entry = Entry {
        look: "stances".into(),
        period: PERIOD,
        after: PERIOD - super::CAST_AT,
        ..entry.clone()
    };
}

/// Keys of the timetable, before the rules take them.
pub(super) fn steer(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut practice: ResMut<Practice>,
    mut last: Local<f32>,
) {
    let before = std::mem::replace(&mut *last, lab.clock);
    if !staging.stances || lab.clock < 0.0 {
        return;
    }
    practice.movement = doing(lab.clock).way;
    if JUMPS.iter().any(|at| before < *at && lab.clock >= *at) {
        practice.jump = true;
    }
}

/// What the rules and the page would tell the client: whom the player is
/// engaged with, where the weapons are wanted, and the strikes.
pub(super) fn stage(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut practice: ResMut<Practice>,
    mut sheathed: ResMut<Sheathed>,
    mut last: Local<f32>,
) {
    use arena_sim::arena::{Arena, Engaged};
    let before = std::mem::replace(&mut *last, lab.clock);
    if !staging.stances || lab.clock < 0.0 {
        return;
    }
    let now = doing(lab.clock);
    sheathed.set_if_neq(Sheathed(now.sheathed));
    let arena = &practice.arena;
    if arena.fighters()[0].engaged.is_some() != now.engaged {
        let mut fighters = arena.fighters().to_vec();
        fighters[0].engaged = now.engaged.then_some(Engaged {
            actor: 1,
            chosen: true,
        });
        let layout = arena.layout().clone();
        if let Some(mut arena) = Arena::restore(layout, arena.tick(), fighters, None) {
            arena.set_auto_attacks(false);
            practice.arena = arena;
        }
    }
    for (at, clip) in STRIKES {
        if before < at && lab.clock >= at {
            let tick = practice.arena.tick();
            practice.vfx.ask(0, tick, clip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timetable_runs_in_order_and_shows_every_stance_and_gait() {
        assert!(DOINGS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(DOINGS.last().unwrap().0, PERIOD);
        let seen = |wanted: &dyn Fn(&Doing) -> bool| DOINGS.iter().any(|(_, now)| wanted(now));
        for (sheathed, engaged) in [(true, false), (true, true), (false, false), (false, true)] {
            assert!(seen(
                &|now| (now.sheathed, now.engaged) == (sheathed, engaged)
            ));
        }
        // The page's own order: drawn, then engaged.
        let draws = DOINGS.windows(3).filter(|seen| {
            let [away, drawn, engaged] = [0, 1, 2].map(|n| seen[n].1);
            away.sheathed && !drawn.sheathed && !drawn.engaged && engaged.engaged
        });
        assert_eq!(draws.count(), 4);
        for way in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y, Vec2::ZERO] {
            assert!(seen(&|now| now.way == way), "{way}");
        }
        assert_eq!(doing(2.0), DOINGS[1].1);
    }
}
