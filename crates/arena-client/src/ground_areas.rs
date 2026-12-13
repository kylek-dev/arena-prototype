//! Ground decals for telegraphs and zones (ADR 0102): each area a fighter
//! holds lies on the floor as a ring with a translucent fill, the size of
//! its circle. Ember for an enemy's area, teal for an ally's (as the target
//! marker); a telegraph is a thin ring with a faint fill, brightening in
//! its warning phase, and a zone a wider, darker ring with a fuller fill.
//! Unlit, just above the floor and under the reticle, palette colours.
//! Presentation only: the areas are the server's state. Cone and line
//! telegraphs are not drawn yet (no data uses them).
use std::collections::HashMap;

use arena_sim::{
    area::Shape,
    arena::Arena,
    zones::{GroundArea, Phase},
};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{Practice, ground_reticle::annulus, palette, world};

/// Ring widths (m): a telegraph's thin, a zone's wider.
const TELEGRAPH_BAND: f32 = 0.08;
const ZONE_BAND: f32 = 0.22;
/// Above the floor, under the reticle (0.025 m); each decal a little higher
/// than the last so overlapping ones never share a plane.
const LIFT: f32 = 0.008;
const STACK: f32 = 0.0004;
const STACK_LEVELS: usize = 32;
/// Over-bright, so the thresholded bloom gives the ring a soft glow.
const GLOW: f32 = 1.4;

/// One decal to draw: where, how big, whose and in which phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Decal {
    pub(crate) at: Vec3,
    pub(crate) radius_mm: u32,
    pub(crate) hostile: bool,
    pub(crate) phase: Phase,
}

/// The circle of an area, if it is one (also the spell visuals' glyph
/// size, ADR 0122).
pub(crate) fn radius(area: &GroundArea) -> Option<u32> {
    match area.spell.spell().area.as_ref()?.shape {
        Shape::Circle { radius, .. } => Some(radius),
        _ => None,
    }
}

/// Every circle area in `arena`, owner by owner, hostile when its owner is
/// on the other side from the player (actor 0).
pub(crate) fn decals(arena: &Arena) -> Vec<Decal> {
    let own = arena.team(0);
    arena
        .fighters()
        .iter()
        .enumerate()
        .flat_map(|(owner, fighter)| {
            let hostile = arena.team(owner) != own;
            fighter.areas.iter().filter_map(move |area| {
                Some(Decal {
                    at: world(area.centre),
                    radius_mm: radius(area)?,
                    hostile,
                    phase: area.phase(),
                })
            })
        })
        .collect()
}

/// Which part of a decal an entity draws, and which decal (by order).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DecalPart {
    pub(crate) index: usize,
    pub(crate) ring: bool,
}

/// Materials by [ally, hostile] × [telegraph, warning, zone], for the ring
/// and the fill; rings by (radius mm, zone), and the unit disc for fills.
#[derive(Resource)]
pub(crate) struct DecalAssets {
    ring: [[Handle<StandardMaterial>; 3]; 2],
    fill: [[Handle<StandardMaterial>; 3]; 2],
    rings: HashMap<(u32, bool), Handle<Mesh>>,
    disc: Handle<Mesh>,
    /// Decals spawned so far (each a ring and a fill).
    spawned: usize,
}

const fn phase_index(phase: Phase) -> usize {
    match phase {
        Phase::Telegraph => 0,
        Phase::Warning => 1,
        Phase::Zone => 2,
    }
}

/// The ring's and the fill's swatch and opacity for a side and phase.
fn look(hostile: bool, phase: Phase) -> [(palette::Swatch, f32); 2] {
    use palette::{EMBER_2, EMBER_3, EMBER_4, EMBER_5, TEAL_2, TEAL_3, TEAL_4, TEAL_5};
    match (hostile, phase) {
        (true, Phase::Telegraph) => [(EMBER_4, 0.8), (EMBER_3, 0.08)],
        (true, Phase::Warning) => [(EMBER_5, 0.95), (EMBER_4, 0.3)],
        (true, Phase::Zone) => [(EMBER_3, 0.75), (EMBER_2, 0.22)],
        (false, Phase::Telegraph) => [(TEAL_4, 0.7), (TEAL_3, 0.06)],
        (false, Phase::Warning) => [(TEAL_5, 0.9), (TEAL_4, 0.22)],
        (false, Phase::Zone) => [(TEAL_3, 0.7), (TEAL_2, 0.2)],
    }
}

fn tint(swatch: palette::Swatch, alpha: f32) -> Color {
    let c = palette::color(swatch).to_linear();
    Color::LinearRgba(LinearRgba {
        red: c.red * GLOW,
        green: c.green * GLOW,
        blue: c.blue * GLOW,
        alpha,
    })
}

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> DecalAssets {
    let mut material = |swatch, alpha| {
        materials.add(StandardMaterial {
            base_color: tint(swatch, alpha),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    };
    let phases = [Phase::Telegraph, Phase::Warning, Phase::Zone];
    let mut set = |part: usize| {
        [false, true].map(|hostile| {
            phases.map(|phase| {
                let (swatch, alpha) = look(hostile, phase)[part];
                material(swatch, alpha)
            })
        })
    };
    let ring = set(0);
    let fill = set(1);
    DecalAssets {
        ring,
        fill,
        rings: HashMap::new(),
        disc: meshes.add(annulus(0.0, 1.0)),
        spawned: 0,
    }
}

/// Lays every area of the arena on the floor, spawning decals as more are
/// needed and hiding those not in use.
#[allow(clippy::type_complexity)]
pub(crate) fn place(
    practice: Res<Practice>,
    assets: Option<ResMut<DecalAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut parts: Query<(
        &DecalPart,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let decals = decals(&practice.arena);
    for (part, mut transform, mut visibility, mut mesh, mut material) in &mut parts {
        let Some(decal) = decals.get(part.index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let zone = decal.phase == Phase::Zone;
        let metres = decal.radius_mm as f32 / 1000.0;
        let band = if zone { ZONE_BAND } else { TELEGRAPH_BAND };
        let inner = (metres - band).max(0.0);
        let at = decal.at + Vec3::Y * (LIFT + STACK * (part.index % STACK_LEVELS) as f32);
        let side = usize::from(decal.hostile);
        let phase = phase_index(decal.phase);
        let (wanted_mesh, wanted_material, scale) = if part.ring {
            let ring = assets
                .rings
                .entry((decal.radius_mm, zone))
                .or_insert_with(|| meshes.add(annulus(inner, metres)))
                .clone();
            (ring, assets.ring[side][phase].clone(), Vec3::ONE)
        } else {
            (
                assets.disc.clone(),
                assets.fill[side][phase].clone(),
                Vec3::new(inner, 1.0, inner),
            )
        };
        *transform = Transform::from_translation(at).with_scale(scale);
        if mesh.0 != wanted_mesh {
            mesh.0 = wanted_mesh;
        }
        if material.0 != wanted_material {
            material.0 = wanted_material;
        }
        *visibility = Visibility::Inherited;
    }
    // More areas than decals: spawn the rest, placed next frame.
    while assets.spawned < decals.len() {
        let index = assets.spawned;
        for ring in [true, false] {
            commands.spawn((
                Name::new("Ground area"),
                DecalPart { index, ring },
                Mesh3d(assets.disc.clone()),
                MeshMaterial3d(assets.fill[0][0].clone()),
                Transform::default(),
                NotShadowCaster,
                NotShadowReceiver,
                Visibility::Hidden,
            ));
        }
        assets.spawned += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;
    use arena_sim::zones::Stage;

    fn area(name: &str, stage: Stage, remaining_ticks: u32, centre: Position) -> GroundArea {
        GroundArea {
            spell: SpellId::named(name),
            centre,
            aim: 0,
            stage,
            remaining_ticks,
            holders: 0,
            entered: 0,
            anchor: None,
        }
    }

    /// The player's flare telegraph and an enemy's font zone; the flare in
    /// its warning phase when `warned`.
    fn arena_with_areas(warned: bool) -> Arena {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::TestMelee, Class::TestMelee],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        let flare_left = if warned { 5 } else { 25 };
        fighters[0].areas = vec![area(
            "test_ground_flare",
            Stage::Telegraph,
            flare_left,
            Position {
                x: 3_000,
                z: -2_000,
            },
        )];
        fighters[1].areas = vec![area(
            "test_ground_font",
            Stage::Zone,
            60,
            Position {
                x: -1_000,
                z: 4_000,
            },
        )];
        Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
    }

    #[test]
    fn each_circle_area_is_a_decal_by_side_and_phase() {
        let drawn = decals(&arena_with_areas(false));
        assert_eq!(
            drawn,
            [
                Decal {
                    at: Vec3::new(3.0, 0.0, -2.0),
                    radius_mm: 5_000,
                    hostile: false,
                    phase: Phase::Telegraph,
                },
                Decal {
                    at: Vec3::new(-1.0, 0.0, 4.0),
                    radius_mm: 5_000,
                    hostile: true,
                    phase: Phase::Zone,
                },
            ]
        );
        assert_eq!(decals(&arena_with_areas(true))[0].phase, Phase::Warning);
    }

    #[test]
    fn the_looks_differ_and_come_from_the_palette() {
        let phases = [Phase::Telegraph, Phase::Warning, Phase::Zone];
        let mut seen = Vec::new();
        for hostile in [false, true] {
            for phase in phases {
                let look = look(hostile, phase);
                assert!(!seen.contains(&look), "{hostile} {phase:?}");
                seen.push(look);
                assert!(look.iter().all(|&(_, alpha)| (0.0..=1.0).contains(&alpha)));
            }
        }
    }

    #[test]
    fn decals_are_spawned_as_needed_placed_and_hidden_when_gone() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice {
                arena: arena_with_areas(true),
                ..default()
            })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let (ring, fill) = (assets.ring.clone(), assets.fill.clone());
        app.world_mut().insert_resource(assets);
        let parts = |app: &mut App| {
            let mut parts: Vec<_> = app
                .world_mut()
                .query::<(
                    &DecalPart,
                    &Transform,
                    &Visibility,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(app.world())
                .map(|(part, t, v, m)| (*part, *t, *v, m.0.clone()))
                .collect();
            parts.sort_by_key(|(part, ..)| (part.index, !part.ring));
            parts
        };
        // The first frame spawns two decals; the next places them.
        app.update();
        assert_eq!(parts(&mut app).len(), 4);
        app.update();
        let shown = parts(&mut app);
        assert!(shown.iter().all(|(_, _, v, _)| *v == Visibility::Inherited));
        // The player's warning telegraph, then the enemy's zone.
        assert_eq!(shown[0].3, ring[0][1]);
        assert_eq!(shown[1].3, fill[0][1]);
        assert_eq!(shown[2].3, ring[1][2]);
        assert_eq!(shown[3].3, fill[1][2]);
        assert_eq!(shown[0].1.translation.x, 3.0);
        assert!(shown[0].1.translation.y > 0.0 && shown[0].1.translation.y < 0.025);
        assert_ne!(shown[0].1.translation.y, shown[2].1.translation.y);
        assert!((shown[1].1.scale.x - (5.0 - TELEGRAPH_BAND)).abs() < 1e-5);
        assert!((shown[3].1.scale.x - (5.0 - ZONE_BAND)).abs() < 1e-5);
        // The areas end: hidden, not despawned.
        let mut fighters = app.world().resource::<Practice>().arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.areas.clear();
        }
        let layout = app.world().resource::<Practice>().arena.layout().clone();
        app.world_mut().resource_mut::<Practice>().arena =
            Arena::restore(layout, 0, fighters, None).unwrap();
        app.update();
        let hidden = parts(&mut app);
        assert_eq!(hidden.len(), 4);
        assert!(hidden.iter().all(|(_, _, v, _)| *v == Visibility::Hidden));
    }
}
