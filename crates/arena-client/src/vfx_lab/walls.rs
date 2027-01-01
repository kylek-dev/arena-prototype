//! A loop that shows a raised wall (ADR 0232): where it goes, and what is
//! done to it while it stands.
use arena_sim::{
    arena::Position,
    spells::SpellId,
    walls::{Wall, rule_of},
};

use super::{CAST_AT, Staging};
use crate::Practice;

/// Seconds after the cast that its health falls to these shares of it.
const WEARS: [(f32, f32); 3] = [(1.9, 0.6), (3.0, 0.3), (4.1, 0.0)];
/// How far before the one cast at it stands.
const BEFORE_MM: i32 = 2_500;
/// How far behind the first a second stands.
const BEHIND_MM: i32 = 4_000;

/// Where the wall of a caster facing down the lab's floor at `enemy` goes,
/// and its turn.
pub(super) fn aimed(enemy: Position, staging: Staging) -> (Position, u16) {
    let point = Position {
        z: enemy.z + BEFORE_MM,
        ..enemy
    };
    let turn = staging.wall.turn.rem_euclid(360.0) / 360.0 * 65_536.0;
    (point, turn as u32 as u16)
}

/// What befalls the wall `spell` raised between two moments of the loop.
pub(super) fn stage(
    practice: &mut Practice,
    spell: SpellId,
    staging: Staging,
    (before, now): (f32, f32),
) {
    let Some(rule) = rule_of(spell) else {
        return;
    };
    let caster = staging.cast_by().0;
    let tick = practice.arena.tick();
    let mut fighters = practice.arena.fighters().to_vec();
    let Some(mut wall) = fighters[caster].wall else {
        return;
    };
    let old: [Option<Wall>; 2] = [Some(wall), fighters[1 - caster].wall];
    if let Some(length) = staging.wall.length_mm {
        wall.half_length = length / 2;
    }
    if !staging.plain {
        for (at, share) in WEARS.map(|(at, share)| (at + CAST_AT, share)) {
            if before < at && now >= at && !wall.is_broken() {
                wall.health = (rule.health as f32 * share) as u32;
                if wall.health == 0 {
                    wall.ends_at = tick + u64::from(rule.crumble_ticks);
                }
            }
        }
    }
    let second = staging.wall.two.then(|| {
        let mut other = wall;
        other.centre.z -= BEHIND_MM;
        other
    });
    if old == [Some(wall), second] {
        return;
    }
    fighters[caster].wall = Some(wall);
    fighters[1 - caster].wall = second;
    practice.arena.restore_in_place(tick, &fighters, None);
}
