//! Reading single fields of the page's input.

#[cfg(test)]
mod tests;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::classes::Class;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::fighters::MAX_ACTORS;

/// The cast buffer a shell sends in milliseconds, as whole ticks within the
/// rules' cap (ADR 0058). `None` for a missing or invalid value.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn cast_buffer_ticks(ms: Option<f64>) -> Option<u8> {
    let ms = ms.filter(|ms| ms.is_finite() && *ms >= 0.0)?;
    let ticks = (ms * TICKS_PER_SECOND as f64 / 1000.0).round();
    Some(ticks.min(f64::from(arena_sim::arena::max_cast_buffer_ticks())) as u8)
}

/// Input field 24 (ADR 0128): a class's wire index plus one; anything
/// else (0, missing, fractional, past the last class) is no choice.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn practice_class_field(value: Option<f64>) -> Option<Class> {
    value
        .filter(|n| n.fract() == 0.0 && *n >= 1.0 && *n <= f64::from(u8::MAX))
        .and_then(|n| Class::from_index(n as u8 - 1))
}

/// Input field 26 (rites): the actor a cast goes at; anything else
/// (-1, missing, fractional, past the last actor) is none.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn cast_target_field(value: Option<f64>) -> Option<usize> {
    value
        .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n < MAX_ACTORS as f64)
        .map(|n| n as usize)
}

/// Input fields 27 to 30 (ADR 0168): the points in cast speed, critical
/// strikes, defense and Ruin. Anything but four whole numbers within the budget
/// (missing, -1, over it) is no choice.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn practice_stats_fields(values: [Option<f64>; 4]) -> Option<StatPoints> {
    let points = |value: Option<f64>| {
        value
            .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u8::MAX)).contains(n))
            .map(|n| n as u8)
    };
    let stats = StatPoints {
        cast_speed: points(values[0])?,
        crit: points(values[1])?,
        defense: points(values[2])?,
        ruin: points(values[3])?,
    };
    stats.is_valid().then_some(stats)
}

#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn focus_cursor(x: f32, y: f32) -> Option<Vec2> {
    (x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0).then_some(Vec2::new(x, y))
}
