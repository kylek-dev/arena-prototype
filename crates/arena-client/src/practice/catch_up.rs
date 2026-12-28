//! Practice time lost while the tab was hidden, and its replay (ADR 0051).

#[cfg(test)]
mod tests;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::ActorInput;
use bevy::prelude::*;

use crate::fighters::binary_angle;
use crate::network::receive::Net;
use crate::practice::events::apply_practice_events;
use crate::practice::{Practice, fighter_positions};
use crate::startup;

/// Most practice ticks replayed at once after the tab was hidden: one minute
/// (ADR 0051). Lost time beyond this is dropped.
const PRACTICE_CATCH_UP_MAX_TICKS: u32 = 60 * TICKS_PER_SECOND as u32;

/// Real time the practice round lost to `Time<Virtual>`'s per-frame clamp
/// (browsers stop or throttle frames in hidden tabs), not yet replayed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CatchUp {
    debt_secs: f64,
}
impl CatchUp {
    /// Adds `lost_secs` of unsimulated real time and returns how many whole
    /// `tick_secs` ticks to replay now, at most [`PRACTICE_CATCH_UP_MAX_TICKS`].
    /// The sub-tick remainder is kept; debt beyond the cap is dropped.
    fn take_ticks(&mut self, lost_secs: f64, tick_secs: f64) -> u32 {
        if lost_secs.is_finite() && lost_secs > 0.0 {
            self.debt_secs += lost_secs;
        }
        if !(tick_secs.is_finite() && tick_secs > 0.0) {
            self.debt_secs = 0.0;
            return 0;
        }
        let whole = (self.debt_secs / tick_secs).floor();
        if whole < 1.0 {
            return 0;
        }
        let cap = f64::from(PRACTICE_CATCH_UP_MAX_TICKS);
        if whole >= cap {
            self.debt_secs = 0.0;
            return PRACTICE_CATCH_UP_MAX_TICKS;
        }
        self.debt_secs -= whole * tick_secs;
        whole as u32
    }
}

/// Keeps the practice round on real time when the browser withheld frames
/// (ADR 0051): replays the ticks `FixedUpdate` could not run, with the local
/// player idle, so resource and cooldowns recover as they would online.
pub(crate) fn practice_catch_up(
    mut practice: ResMut<Practice>,
    net: Res<Net>,
    real: Res<Time<Real>>,
    virt: Res<Time<Virtual>>,
    fixed: Res<Time<Fixed>>,
    startup: Option<Res<startup::State>>,
) {
    // The server owns the clock in a match; slow loading frames behind the
    // startup overlay are not time the player spent away.
    if net.session.is_some() || startup.is_some_and(|state| state.watching()) {
        practice.catch_up = CatchUp::default();
        return;
    }
    if virt.was_paused() {
        return;
    }
    // `effective_speed` already includes the clamp, so compare against the
    // requested speed: the difference is real time the fixed loop never saw.
    let lost = real.delta_secs_f64() * virt.relative_speed_f64() - virt.delta_secs_f64();
    let ticks = practice
        .catch_up
        .take_ticks(lost, fixed.timestep().as_secs_f64());
    if ticks == 0 {
        return;
    }
    let idle = ActorInput {
        facing: Some(binary_angle(practice.facing)),
        ..default()
    };
    for _ in 0..ticks {
        if practice.arena.result().is_some() {
            break;
        }
        let events = practice.arena.advance(&[idle]);
        apply_practice_events(&mut practice, events);
    }
    // Draw from where the round now stands rather than sliding from before.
    practice.previous = fighter_positions(&practice.arena);
}
