//! Link tethers (ADR 0113, M49): a thin line from each unit bearing a link
//! to the link's caster while both stand, teal for the player's team and
//! ember for the other (as the relay thread and the ground decals). A
//! placeholder until links have their own effect; presentation only, read
//! from the server's state. A tether needs both ends shown: the server
//! never sends a link cast by a unit hidden from this player, and a hidden
//! bearer carries no auras, so a tether never tells where a hidden unit is.
use arena_sim::arena::Arena;
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{Practice, palette, world};

/// The line's thickness (m) and its height above the floor (waist height,
/// under the relay thread) on a body of the visuals file's `stature`: an
/// end on a unit drawn shorter or taller is lower or higher by its
/// `Statures::factor`.
const WIDTH: f32 = 0.035;
const HEIGHT: f32 = 1.1;

/// One tether: from the link's bearer to its caster, and whose link it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tether {
    pub(crate) bearer: usize,
    pub(crate) caster: usize,
    pub(crate) hostile: bool,
}

/// Every tether `arena` holds between units `shows` lets through: each
/// standing unit bearing a link another standing unit cast, once per pair.
pub(crate) fn tethers(arena: &Arena, shows: impl Fn(usize) -> bool) -> Vec<Tether> {
    let fighters = arena.fighters();
    let own = arena.team(0);
    let standing = |unit: usize| shows(unit) && fighters.get(unit).is_some_and(|f| f.health > 0);
    let mut out: Vec<Tether> = Vec::new();
    for (bearer, fighter) in fighters.iter().enumerate() {
        if !standing(bearer) {
            continue;
        }
        for aura in fighter.auras.iter() {
            let caster = aura.caster;
            if caster == bearer
                || arena_sim::links::link_of(aura).is_none()
                || !standing(caster)
                || out
                    .iter()
                    .any(|tether| tether.bearer == bearer && tether.caster == caster)
            {
                continue;
            }
            out.push(Tether {
                bearer,
                caster,
                hostile: arena.team(caster) != own,
            });
        }
    }
    out
}

/// The line's mesh and its [ally, hostile] materials.
#[derive(Resource)]
pub(crate) struct TetherAssets {
    line: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 2],
    spawned: usize,
}

/// Which tether an entity draws.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TetherPart(usize);

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> TetherAssets {
    let mut look = |swatch| {
        let c = palette::color(swatch).to_linear();
        materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 0.6, ..c }),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    };
    TetherAssets {
        line: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        looks: [look(palette::TEAL_4), look(palette::EMBER_4)],
        spawned: 0,
    }
}

/// Stretches a line along each tether, spawning lines as more are needed
/// and hiding those not in use.
pub(crate) fn place(
    (practice, statures): (Res<Practice>, Res<crate::stature::Statures>),
    assets: Option<ResMut<TetherAssets>>,
    mut commands: Commands,
    mut parts: Query<(
        &TetherPart,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let arena = &practice.arena;
    let tethers = tethers(arena, |unit| practice.shows(unit));
    let at = |unit: usize| {
        world(arena.fighters()[unit].position) + Vec3::Y * HEIGHT * statures.factor(unit)
    };
    for (part, mut transform, mut visibility, mut material) in &mut parts {
        let Some(tether) = tethers.get(part.0) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (from, to) = (at(tether.bearer), at(tether.caster));
        let length = from.distance(to);
        if length < 0.01 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *transform = Transform::from_translation((from + to) / 2.0)
            .looking_at(to, Vec3::Y)
            .with_scale(Vec3::new(WIDTH, WIDTH, length));
        let wanted = assets.looks[usize::from(tether.hostile)].clone();
        if material.0 != wanted {
            material.0 = wanted;
        }
        *visibility = Visibility::Inherited;
    }
    while assets.spawned < tethers.len() {
        commands.spawn((
            Name::new("Link tether"),
            TetherPart(assets.spawned),
            Mesh3d(assets.line.clone()),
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

    fn match_of(count: usize) -> Arena {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::seated(layout.clone(), &vec![Class::TestMelee; count]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            fighter.position = Position {
                x: 0,
                z: -15_000 + actor as i32 * 1_200,
            };
        }
        let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
        arena.set_auto_attacks(false);
        arena
    }

    fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) {
        let events = arena.step(&[ArenaCommand::Cast {
            actor,
            spell: SpellId::named(spell),
            target: Some(target),
        }]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
    }

    #[test]
    fn a_bond_draws_one_tether_and_none_to_a_hidden_or_fallen_end() {
        let mut arena = match_of(4);
        assert!(tethers(&arena, |_| true).is_empty());
        cast(&mut arena, 0, "test_kinbond", 2);
        assert_eq!(
            tethers(&arena, |_| true),
            vec![Tether {
                bearer: 2,
                caster: 0,
                hostile: false
            }]
        );
        // An enemy's link is ember.
        cast(&mut arena, 1, "test_kinbond", 3);
        assert!(
            tethers(&arena, |_| true)
                .iter()
                .any(|tether| tether.caster == 1 && tether.bearer == 3 && tether.hostile)
        );
        // Either end hidden from this player: no tether to it.
        assert!(
            tethers(&arena, |unit| unit != 0)
                .iter()
                .all(|tether| tether.caster != 0)
        );
        assert!(
            tethers(&arena, |unit| unit != 2)
                .iter()
                .all(|tether| tether.bearer != 2)
        );
        // Its caster fallen: none.
        let mut fighters = arena.fighters().to_vec();
        fighters[0].health = 1;
        fighters[1].gcd_remaining = 0;
        let mut arena =
            Arena::restore(arena_map::colosseum().layout, arena.tick(), fighters, None).unwrap();
        arena.set_auto_attacks(false);
        cast(&mut arena, 1, "pulse", 0);
        assert_eq!(arena.fighters()[0].health, 0);
        assert!(
            tethers(&arena, |_| true)
                .iter()
                .all(|tether| tether.caster != 0)
        );
    }

    #[test]
    fn a_group_link_draws_each_member_to_its_caster_once() {
        let mut arena = match_of(6);
        cast(&mut arena, 0, "test_communion", 0);
        let mut drawn: Vec<(usize, usize)> = tethers(&arena, |_| true)
            .iter()
            .map(|tether| (tether.bearer, tether.caster))
            .collect();
        drawn.sort_unstable();
        assert_eq!(drawn, vec![(2, 0), (4, 0)]);
    }
}
