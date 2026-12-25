//! Films every infusion (weapon glow, ADR 0150 and 0180) one after another
//! on the player's own weapons: `cargo run -p arena-proclab -- --vfx-lab
//! <class> --infusions --camera blade --film DIR`, a folder of frames each.
//! The player stands ready, runs ([`RUNS`]), stands again and strikes
//! ([`STRIKE_AT`]), so the light over the still blade, what falls off it on
//! the run and the trail behind a real swing are all in one short loop.
//! `ARENA_INFUSIONS=ID,ID` films only those.
//! `--ground pale` lays the hub's pale sunlit stone under them, `--ground
//! dark` dark stone and a dark wall behind: a light has to hold over both.
use bevy::prelude::*;

use super::{CAST_AT, Entry, Lab, Staging};
use crate::{
    Practice,
    spell_vfx::registry::{ClipName, Registry},
    stances::Stance,
    weapon_glow::Trying,
};

/// Seconds an infusion is shown, from when to when the player runs, and
/// when it strikes.
const PERIOD: f32 = 5.2;
const RUNS: (f32, f32) = (1.8, 3.0);
pub(super) const STRIKE_AT: f32 = 3.9;

/// One entry an infusion, by its id.
pub(super) fn only(lab: &mut Lab) {
    let first = lab.entries[0].clone();
    let asked = std::env::var("ARENA_INFUSIONS").unwrap_or_default();
    let chosen = |id: &str| asked.is_empty() || asked.split(',').any(|one| one == id);
    lab.entries = Registry::embedded()
        .glows()
        .iter()
        .filter(|glow| chosen(&glow.id))
        .map(|glow| Entry {
            look: glow.id.clone(),
            period: PERIOD,
            after: PERIOD - CAST_AT,
            ..first.clone()
        })
        .collect();
}

/// The strike the player's weapon makes: the daggers' own slash, or the
/// kits' plain one.
fn strike(practice: &Practice) -> ClipName {
    let class = practice.arena.fighters()[0].class;
    match Registry::embedded().stance(class) {
        Some(Stance::Daggers) => ClipName::DaggerSlash,
        _ => ClipName::Attack,
    }
}

/// Puts the current infusion on both hands and strikes.
pub(super) fn stage(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut trying: ResMut<Trying>,
    mut practice: ResMut<Practice>,
    mut last: Local<f32>,
) {
    let before = std::mem::replace(&mut *last, lab.clock);
    if !staging.infusions {
        return;
    }
    trying.set_if_neq(Trying::parse(&lab.current().look));
    if before < STRIKE_AT && lab.clock >= STRIKE_AT {
        let tick = practice.arena.tick();
        let clip = strike(&practice);
        practice.vfx.ask(0, tick, clip);
    }
}

/// The player's keys, before the rules take them.
pub(super) fn steer(staging: Res<Staging>, lab: Res<Lab>, mut practice: ResMut<Practice>) {
    if staging.infusions && (RUNS.0..RUNS.1).contains(&lab.clock) {
        practice.movement = Vec2::NEG_Y;
    }
}

/// The ground an infusion is judged over, laid over the venue's floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Pale,
    Dark,
}

/// Lays the ground asked for, and behind the dark one a wall.
pub(super) fn lay(
    mut commands: Commands,
    staging: Res<Staging>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(ground) = staging.ground else {
        return;
    };
    let stone = materials.add(StandardMaterial {
        base_color: match ground {
            Ground::Pale => crate::palette::color(crate::palette::SAND_6),
            Ground::Dark => crate::palette::color(crate::palette::NIGHT_2),
        },
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    let feet = Vec3::Z * ((staging.apart_mm / 2 + staging.back_mm) as f32 / 1000.0);
    let floor = (Vec3::new(30.0, 0.02, 30.0), Vec3::Y * 0.02);
    let wall = (Vec3::new(0.1, 6.0, 30.0), Vec3::new(-2.5, 3.0, 0.0));
    let slabs = [floor, wall];
    for (size, at) in &slabs[..if ground == Ground::Dark { 2 } else { 1 }] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(*size))),
            MeshMaterial3d(stone.clone()),
            Transform::from_translation(feet + *at),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_infusion_is_shown_in_turn_by_its_id() {
        let mut lab = Lab::resolve("nightblade").unwrap();
        only(&mut lab);
        let shown: Vec<_> = lab.entries.iter().map(|e| e.look.as_str()).collect();
        let glows = Registry::embedded().glows();
        assert_eq!(shown, glows.iter().map(|g| &g.id).collect::<Vec<_>>());
        assert!(lab.entries.iter().all(|e| e.period > STRIKE_AT + 1.0));
        const { assert!(RUNS.0 > 1.5 && RUNS.1 < STRIKE_AT) };
    }
}
