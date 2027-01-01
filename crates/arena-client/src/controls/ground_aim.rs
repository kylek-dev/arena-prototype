//! A frame's input while a ground spell is aimed (ADR 0101, `aiming`).

#[cfg(test)]
mod tests;

use arena_sim::arena::{Arena, Position};
use arena_sim::spells::{Attack, SpellId};
use bevy::prelude::*;

use crate::aiming;
use crate::controls::Input;
use crate::practice::Practice;
use crate::practice::feedback::NO_POINT_FEEDBACK;

/// The wheel while a wall is aimed (ADR 0232): each notch turns the wall, and
/// nothing is left of it in `input` for the camera's zoom.
pub(crate) fn turn_wall(practice: &mut Practice, input: &mut Input) {
    if practice.aim.turns() {
        practice
            .aim
            .turn_by(std::mem::take(&mut input.wheel_notches));
        input.zoom = 0.0;
    }
}

/// Ground aiming (ADR 0101, `aiming`): while a ground spell is aimed, a
/// left click casts it at the clicked point, and a right click or Escape
/// (the page's stop-cast press) ends aiming instead of focusing or stopping
/// a cast; those inputs are taken from `input`. Then the spell press: a
/// ground spell aims (or casts at the cursor), any other casts as usual.
/// Last, the floor point under `hover` and whether the aimed spell may be
/// placed there, for the reticle. `floor_at` maps a cursor to the floor.
pub(crate) fn update_aim(
    practice: &mut Practice,
    input: &mut Input,
    floor_at: impl Fn(Vec2) -> Option<Position>,
    hover: Option<Vec2>,
) {
    // An Escape that arrives the frame after a confirm was sent while the
    // page still saw the aim: it ended the aim, not the cast just started.
    if std::mem::take(&mut practice.aim_confirmed) && practice.aim.spell().is_none() {
        input.stop_cast = false;
    }
    // The defeated, a finished round, and a class that no longer has the
    // spell, stop aiming.
    let player = &practice.arena.fighters()[0];
    let over = practice.arena.result().is_some();
    if practice
        .aim
        .spell()
        .is_some_and(|spell| over || player.health == 0 || !player.knows(spell))
    {
        practice.aim.end();
    }
    if practice.aim.spell().is_some() {
        if input.focus_click.take().is_some() || std::mem::take(&mut input.stop_cast) {
            practice.aim.end();
        } else if let Some(cursor) = input.click.take()
            && let Some(spell) = practice.aim.click()
        {
            cast_at_point(practice, spell, floor_at(cursor));
        }
    }
    // The attack input (ADR 0125): a caster presses its basic spell, a
    // weapon engages the selected enemy with no cast.
    let attack = input
        .attack
        .then(|| practice.arena.fighters()[0].class_kit().attack)
        .flatten();
    if input.cast.is_none() && attack == Some(Attack::Weapon) {
        // Like a unit spell's key, it ends ground aiming.
        practice.aim.end();
        practice.attack = true;
    }
    let basic = match attack {
        Some(Attack::Spell(spell)) => Some(spell),
        _ => None,
    };
    if let Some(spell) = input.cast.or(basic) {
        match practice.aim.press(spell, input.ground_at_cursor) {
            aiming::Press::Cast(spell) => {
                practice.cast = Some(spell);
                // Only the page's own cast names a unit (rites); the
                // attack input's basic spell aims as usual.
                practice.cast_target = input.cast_target.filter(|_| input.cast == Some(spell));
            }
            aiming::Press::AtCursor(spell) => {
                let point = hover.and_then(&floor_at);
                cast_at_point(practice, spell, point);
            }
            aiming::Press::Aiming => {}
        }
    }
    practice.aim_point = practice.aim.spell().and_then(|spell| {
        let point = hover.and_then(&floor_at)?;
        Some((
            point,
            placeable(&practice.arena, spell, point, practice.aim.turn(spell)),
        ))
    });
}

/// Sends `spell` at `point` on the next tick and ends aiming; with no point
/// (the cursor off the floor) the player is told and keeps aiming.
fn cast_at_point(practice: &mut Practice, spell: SpellId, point: Option<Position>) {
    match point {
        Some(point) => {
            let turn = practice.aim.turn(spell);
            practice.aim_confirmed = practice.aim.end();
            practice.cast = None;
            practice.cast_target = None;
            practice.cast_at = Some((spell, point, turn));
        }
        None => practice.feedback = NO_POINT_FEEDBACK,
    }
}

/// Whether the player may place the ground `spell` at `point` as far as
/// the point goes (range, minimum range, open floor, sight; ADR 0101,
/// ADR 0106), its wall turned by `turn`, for the reticle's colour. Timers
/// and costs are the action bar's business.
pub(crate) fn placeable(arena: &Arena, spell: SpellId, point: Position, turn: u16) -> bool {
    !matches!(
        arena.can_cast_turned(0, spell, point, turn),
        Err(arena_sim::arena::Rejection::OutOfRange
            | arena_sim::arena::Rejection::TooClose
            | arena_sim::arena::Rejection::InvalidPoint
            | arena_sim::arena::Rejection::LineOfSight)
    )
}
