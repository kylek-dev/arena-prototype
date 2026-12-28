//! The relay thread (ADR 0111, M45): while a fighter's timed cast resolves
//! through its companion, a thin beam runs from the companion to the
//! target, teal for an ally's cast and ember for an enemy's (as the ground
//! decals). A placeholder until the companion has its own effect;
//! presentation only, read from the server's state with the rules' own
//! `relay_via`.
use arena_sim::arena::{Arena, relay_via};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    palette, world,
};

/// The beam's thickness (m) and its height above the floor (about chest
/// height of a hound and a fighter) at each end, on a body of the visuals
/// file's `stature`: an end on a unit drawn shorter or taller is lower or
/// higher by its `Statures::factor`.
const WIDTH: f32 = 0.05;
const HEIGHT: f32 = 0.9;

/// One thread: from the companion to the target, and whose cast it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Thread {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    /// The units at its ends: the companion and the target.
    pub(crate) ends: (usize, usize),
    pub(crate) hostile: bool,
}

/// Every relayed timed cast in `arena`: each fighter casting at a unit
/// through its companion.
pub(crate) fn threads(arena: &Arena) -> Vec<Thread> {
    let fighters = arena.fighters();
    let own = arena.team(0);
    fighters
        .iter()
        .enumerate()
        .filter_map(|(actor, fighter)| {
            let cast = fighter.active_cast?;
            let target = cast.target?;
            let via = relay_via(fighters, arena.layout(), actor, target, cast.spell)?;
            Some(Thread {
                from: world(fighters[via].position),
                to: world(fighters.get(target)?.position),
                ends: (via, target),
                hostile: arena.team(actor) != own,
            })
        })
        .collect()
}

/// The beam's mesh and its [ally, hostile] materials.
#[derive(Resource)]
pub(crate) struct ThreadAssets {
    beam: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 2],
    spawned: usize,
}

/// Which thread an entity draws.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ThreadPart(usize);

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> ThreadAssets {
    let mut look = |swatch| {
        let c = palette::color(swatch).to_linear();
        materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 0.85, ..c }),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    };
    ThreadAssets {
        beam: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        looks: [look(palette::TEAL_4), look(palette::EMBER_4)],
        spawned: 0,
    }
}

/// Stretches a beam along each thread, spawning beams as more are needed
/// and hiding those not in use.
pub(crate) fn place(
    (practice, statures): (Res<Practice>, Res<crate::stature::Statures>),
    ground: Option<Res<Ground>>,
    assets: Option<ResMut<ThreadAssets>>,
    mut commands: Commands,
    mut parts: Query<(
        &ThreadPart,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let ground = ground::under(ground);
    let threads = threads(&practice.arena);
    for (part, mut transform, mut visibility, mut material) in &mut parts {
        let Some(thread) = threads.get(part.0) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let lift = |unit: usize, at: Vec3| {
            Vec3::Y * (ground.height(at.x, at.z) + HEIGHT * statures.factor(unit))
        };
        let (from, to) = (
            thread.from + lift(thread.ends.0, thread.from),
            thread.to + lift(thread.ends.1, thread.to),
        );
        let length = from.distance(to);
        if length < 0.01 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *transform = Transform::from_translation((from + to) / 2.0)
            .looking_at(to, Vec3::Y)
            .with_scale(Vec3::new(WIDTH, WIDTH, length));
        let wanted = assets.looks[usize::from(thread.hostile)].clone();
        if material.0 != wanted {
            material.0 = wanted;
        }
        *visibility = Visibility::Inherited;
    }
    while assets.spawned < threads.len() {
        commands.spawn((
            Name::new("Relay thread"),
            ThreadPart(assets.spawned),
            Mesh3d(assets.beam.clone()),
            MeshMaterial3d(assets.looks[0].clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
        ));
        assets.spawned += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{ArenaCommand, Position};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;

    #[test]
    fn a_heal_through_the_hound_draws_a_thread_from_it_to_the_ally() {
        let mut arena =
            Arena::seated(arena_map::colosseum().layout, &[Class::TestMelee; 4]).unwrap();
        arena.set_auto_attacks(false);
        let mut fighters = arena.fighters().to_vec();
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            fighter.position = Position {
                x: 0,
                z: -15_000 + actor as i32 * 1_200,
            };
        }
        let mut arena = Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap();
        arena.set_auto_attacks(false);
        let cast = |arena: &mut Arena, spell: &str, target: usize| {
            arena.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named(spell),
                target: Some(target),
            }])
        };
        cast(&mut arena, "test_call_hound", 0);
        let hound = arena.fighters().len() - 1;
        assert!(arena.fighters()[hound].unit.is_some());
        assert!(threads(&arena).is_empty());
        // The ally beyond the caster's 30 m, by the hound guarding it.
        for _ in 0..20 {
            arena.step(&[]);
        }
        cast(&mut arena, "test_send", 2);
        let mut fighters = arena.fighters().to_vec();
        fighters[2].position = Position { x: 0, z: 18_000 };
        fighters[2].health -= 1_000;
        fighters[hound].position = Position { x: 0, z: 16_000 };
        let tick = arena.tick();
        let mut arena =
            Arena::restore(arena_map::colosseum().layout, tick, fighters, None).unwrap();
        arena.set_auto_attacks(false);
        for _ in 0..20 {
            arena.step(&[]);
        }
        let events = cast(&mut arena, "test_relay_mend", 2);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        let drawn = threads(&arena);
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].from, world(arena.fighters()[hound].position));
        assert_eq!(drawn[0].to, world(arena.fighters()[2].position));
        assert!(!drawn[0].hostile);
    }

    #[test]
    fn a_companion_is_tagged_listed_and_selectable_and_a_gone_one_is_not() {
        let mut arena =
            Arena::seated(arena_map::colosseum().layout, &[Class::TestMelee; 2]).unwrap();
        arena.set_auto_attacks(false);
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("test_call_hound"),
            target: Some(0),
        }]);
        let hound = arena.fighters().len() - 1;
        let tags = crate::targeting::unit_tags(&arena);
        assert_eq!(tags[hound], format!("Summon{hound}"));
        assert!(crate::targeting::actor_selectable(&arena, hound));
        let mut json = String::new();
        crate::publish::units::write_summons_json(&mut json, &arena, &tags);
        assert!(json.starts_with(r#","summons":[{"actor":"#), "{json}");
        assert!(json.contains(r#""kind":"test_hound""#), "{json}");
        assert!(
            json.contains(r#""order":"Heel","companion":true,"regrowMs":0"#),
            "{json}"
        );
        // Killed, it waits with its time to regrow, and is no target.
        let mut fighters = arena.fighters().to_vec();
        fighters[hound].health = 0;
        fighters[hound].unit.as_mut().unwrap().expires = arena.tick() + 30;
        let arena =
            Arena::restore(arena_map::colosseum().layout, arena.tick(), fighters, None).unwrap();
        let tags = crate::targeting::unit_tags(&arena);
        assert!(tags[hound].is_empty());
        assert!(!crate::targeting::actor_selectable(&arena, hound));
        let mut json = String::new();
        crate::publish::units::write_summons_json(&mut json, &arena, &tags);
        assert!(json.contains(r#""regrowMs":1000"#), "{json}");
    }
}
