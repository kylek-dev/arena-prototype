//! Films a class's weapon swings as a fight shows them (ADR 0144): `cargo
//! run -p arena-proclab -- --vfx-lab <class> --fight --film DIR`. The player
//! engages an enemy within reach and the rules swing the weapon, standing
//! first, then running round it: blows, their looks and the clips that wind
//! up for them, all from the real events.
use bevy::prelude::*;

use super::{CAST_AT, Entry, Lab, Staging};
use crate::Practice;

/// Seconds the fight lasts, and when the player starts to run.
const PERIOD: f32 = 10.5;
const RUNS: f32 = 5.8;
/// Millimetres between the two.
pub(super) const APART_MM: i32 = 1_700;

/// The one thing the lab loops when it shows a fight.
pub(super) fn only(lab: &mut Lab) {
    lab.entries.truncate(1);
    let entry = &mut lab.entries[0];
    *entry = Entry {
        look: "fight".into(),
        period: PERIOD,
        after: PERIOD - CAST_AT,
        ..entry.clone()
    };
}

/// The player's keys, before the rules take them.
pub(super) fn steer(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut practice: ResMut<Practice>,
    mut engaged: Local<bool>,
) {
    if !staging.fight || lab.clock < CAST_AT {
        *engaged = false;
        return;
    }
    if !std::mem::replace(&mut *engaged, true) {
        practice.selected = Some(1);
        practice.attack = true;
    }
    if lab.clock < RUNS {
        return;
    }
    let [own, enemy] = [0, 1].map(|actor| crate::world(practice.arena.fighters()[actor].position));
    let way = (enemy - own).xz();
    let apart = way.length();
    let ahead = way.normalize_or(Vec2::NEG_Y);
    // Round it, and no farther from it than at the start.
    let off = apart - APART_MM as f32 / 1000.0;
    practice.movement = (Vec2::new(-ahead.y, ahead.x) + ahead * off * 2.0).normalize_or_zero();
    practice.facing = (-ahead.x).atan2(-ahead.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fight_stands_within_reach_and_leaves_time_for_swings_each_way() {
        let rules = arena_sim::data::CombatData::embedded().rules();
        assert!(APART_MM < rules.melee_reach_mm as i32);
        const { assert!(RUNS - CAST_AT > 4.0 && PERIOD - RUNS > 4.0) };
    }
}
