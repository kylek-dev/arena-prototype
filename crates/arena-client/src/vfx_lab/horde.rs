//! Films a class's summoned units as a fight shows them (ADR 0230): `cargo
//! run -p arena-proclab -- --vfx-lab <class> --horde 6 --film DIR`. So many
//! of its first kind of unit rise at the caster's side, run at the enemy and
//! strike, are hurt once, and their time runs out: all by the rules.
use arena_sim::arena::{Combatant, Position};
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use arena_sim::spells::SummonId;
use bevy::prelude::*;

use super::{CAST_AT, Entry, Lab, Staging};
use crate::Practice;

/// Seconds the scene lasts, when one is hurt and when the first is over.
const PERIOD: f32 = 11.5;
const HURT: f32 = 6.9;
const OVER: f32 = 8.0;

/// The one thing the lab loops when it shows units.
pub(super) fn only(lab: &mut Lab) {
    lab.entries.truncate(1);
    let entry = &mut lab.entries[0];
    *entry = Entry {
        look: "horde".into(),
        period: PERIOD,
        after: PERIOD - CAST_AT,
        ..entry.clone()
    };
}

/// `count` units of `class`'s first kind for the fighter 0, before it and to
/// its sides, behind `fighters` (gone ones of the other team between them).
pub(super) fn raise(fighters: &[Combatant], class: Class, count: usize) -> Vec<Combatant> {
    let kind = CombatData::embedded()
        .class_of(class)
        .and_then(|class| class.units.first())
        .and_then(|unit| SummonId::named(&unit.id));
    let Some(kind) = kind else {
        return Vec::new();
    };
    let mut raised: Vec<Combatant> = Vec::new();
    let from = fighters[0].position;
    let first = fighters.len();
    for i in 0..count {
        let place = Position {
            x: from.x + (i as i32 * 2 - count as i32 + 1) * 750,
            z: from.z - 1_600 - (i as i32 % 2) * 900,
        };
        let one = |owner: usize| Combatant::summoned(kind, owner, class, (place, 0), 0);
        while !(first + raised.len()).is_multiple_of(2) {
            let mut gone = one(1);
            gone.health = 0;
            raised.push(gone);
        }
        let mut unit = one(0);
        if let Some(unit) = unit.unit.as_mut() {
            let ticks = arena_sim::TICKS_PER_SECOND as f32 * (OVER + 0.12 * i as f32);
            unit.expires = unit.born + ticks as u64;
            unit.focus = Some(1);
        }
        raised.push(unit);
    }
    raised
}

/// Hurts them all once, as an area would.
pub(super) fn hurt(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut practice: ResMut<Practice>,
    mut before: Local<f32>,
) {
    let was = std::mem::replace(&mut *before, lab.clock);
    if staging.horde == 0 || was >= HURT || lab.clock < HURT || was > lab.clock {
        return;
    }
    let mut fighters = practice.arena.fighters().to_vec();
    for unit in fighters.iter_mut().filter(|one| one.unit.is_some()) {
        unit.health = unit.health * 3 / 5;
    }
    let tick = practice.arena.tick();
    practice.arena.restore_in_place(tick, &fighters, None);
}
