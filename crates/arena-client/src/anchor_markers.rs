//! Ground anchor markers (ADR 0117, M62): each anchor a fighter holds
//! stands on the floor as a vertical rift sliver, two thin diamonds
//! crossed at right angles so it reads from any side. Teal for an anchor
//! of the player's team, ember for the other's (as the ground decals); a
//! flaring anchor is brighter and taller. A placeholder until anchors have
//! their own effect; unlit, palette colours, presentation only, read from
//! the server's state. Every client sees every anchor, a hidden owner's
//! included: the rules show anchors to both teams.
use arena_sim::arena::Arena;
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{Practice, palette, world};

/// The sliver's height and width (m), and its gap above the floor.
const HEIGHT: f32 = 1.6;
const WIDTH: f32 = 0.45;
const LIFT: f32 = 0.12;
/// A flaring anchor's size against an idle one's.
const FLARE_SCALE: f32 = 1.3;
/// Over-bright, so the thresholded bloom gives the sliver a soft glow.
const GLOW: f32 = 1.6;

/// One marker to draw: where, whose, and whether it flares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Marker {
    pub(crate) at: Vec3,
    pub(crate) hostile: bool,
    pub(crate) flaring: bool,
}

/// Every anchor in `arena`, owner by owner, hostile when its owner is on
/// the other side from the player (actor 0).
pub(crate) fn markers(arena: &Arena) -> Vec<Marker> {
    let own = arena.team(0);
    arena
        .fighters()
        .iter()
        .enumerate()
        .flat_map(|(owner, fighter)| {
            let hostile = arena.team(owner) != own;
            fighter.anchors.iter().map(move |anchor| Marker {
                at: world(anchor.centre),
                hostile,
                flaring: anchor.flare.is_some(),
            })
        })
        .collect()
}

/// Which marker an entity draws (by order).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MarkerPart {
    pub(crate) index: usize,
}

/// Materials by [ally, hostile] × [idle, flaring], and the sliver mesh.
#[derive(Resource)]
pub(crate) struct MarkerAssets {
    materials: [[Handle<StandardMaterial>; 2]; 2],
    sliver: Handle<Mesh>,
    /// Markers spawned so far.
    spawned: usize,
}

/// The swatch and opacity for a side, idle or flaring.
fn look(hostile: bool, flaring: bool) -> (palette::Swatch, f32) {
    use palette::{EMBER_4, EMBER_5, TEAL_4, TEAL_5};
    match (hostile, flaring) {
        (false, false) => (TEAL_4, 0.7),
        (false, true) => (TEAL_5, 0.95),
        (true, false) => (EMBER_4, 0.75),
        (true, true) => (EMBER_5, 0.95),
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

/// Two diamonds crossed on the vertical axis, from the floor up: a point
/// at the bottom and top, widest at half height.
pub(crate) fn sliver() -> Mesh {
    let half = WIDTH / 2.0;
    let mid = HEIGHT / 2.0;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (x, z) in [(half, 0.0), (0.0, half)] {
        let base = positions.len() as u32;
        positions.extend([
            [0.0, 0.0, 0.0],
            [x, mid, z],
            [0.0, HEIGHT, 0.0],
            [-x, mid, -z],
        ]);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count])
    .with_inserted_indices(Indices::U32(indices))
}

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> MarkerAssets {
    let mut material = |hostile, flaring| {
        let (swatch, alpha) = look(hostile, flaring);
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
    let materials =
        [false, true].map(|hostile| [false, true].map(|flaring| material(hostile, flaring)));
    MarkerAssets {
        materials,
        sliver: meshes.add(sliver()),
        spawned: 0,
    }
}

/// Stands every anchor of the arena on the floor, spawning markers as more
/// are needed and hiding those not in use.
pub(crate) fn place(
    practice: Res<Practice>,
    assets: Option<ResMut<MarkerAssets>>,
    mut commands: Commands,
    mut parts: Query<(
        &MarkerPart,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let markers = markers(&practice.arena);
    for (part, mut transform, mut visibility, mut material) in &mut parts {
        let Some(marker) = markers.get(part.index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let scale = if marker.flaring { FLARE_SCALE } else { 1.0 };
        *transform =
            Transform::from_translation(marker.at + Vec3::Y * LIFT).with_scale(Vec3::splat(scale));
        let wanted =
            assets.materials[usize::from(marker.hostile)][usize::from(marker.flaring)].clone();
        if material.0 != wanted {
            material.0 = wanted;
        }
        *visibility = Visibility::Inherited;
    }
    // More anchors than markers: spawn the rest, placed next frame.
    while assets.spawned < markers.len() {
        commands.spawn((
            Name::new("Ground anchor"),
            MarkerPart {
                index: assets.spawned,
            },
            Mesh3d(assets.sliver.clone()),
            MeshMaterial3d(assets.materials[0][0].clone()),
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
    use arena_sim::anchors::{Anchor, AnchorKind, Flare};
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;

    /// The player's idle Tear and the enemy's flaring one.
    fn arena_with_anchors() -> Arena {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::TestMelee, Class::TestMelee],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        fighters[0].anchors = vec![Anchor {
            kind: AnchorKind::named("test_tear").unwrap(),
            centre: Position {
                x: 3_000,
                z: -2_000,
            },
            remaining_ticks: 300,
            flare: None,
        }];
        fighters[1].anchors = vec![Anchor {
            kind: AnchorKind::named("test_tear").unwrap(),
            centre: Position {
                x: -1_000,
                z: 4_000,
            },
            remaining_ticks: 300,
            flare: Some(Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: 6,
            }),
        }];
        Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
    }

    #[test]
    fn each_anchor_is_a_marker_by_side_and_flare() {
        assert_eq!(
            markers(&arena_with_anchors()),
            [
                Marker {
                    at: Vec3::new(3.0, 0.0, -2.0),
                    hostile: false,
                    flaring: false,
                },
                Marker {
                    at: Vec3::new(-1.0, 0.0, 4.0),
                    hostile: true,
                    flaring: true,
                },
            ]
        );
    }

    #[test]
    fn the_looks_differ_and_come_from_the_palette() {
        let mut seen = Vec::new();
        for hostile in [false, true] {
            for flaring in [false, true] {
                let look = look(hostile, flaring);
                assert!(!seen.contains(&look), "{hostile} {flaring}");
                assert!((0.0..=1.0).contains(&look.1));
                seen.push(look);
            }
        }
    }

    #[test]
    fn the_sliver_is_two_crossed_diamonds_standing_on_the_floor() {
        let mesh = sliver();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert_eq!(positions.len(), 8);
        let lowest = positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let highest = positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert_eq!((lowest, highest), (0.0, HEIGHT));
        assert_eq!(mesh.indices().map(|indices| indices.len()), Some(12));
    }

    #[test]
    fn markers_are_spawned_as_needed_placed_and_hidden_when_gone() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice {
                arena: arena_with_anchors(),
                ..default()
            })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let materials = assets.materials.clone();
        app.world_mut().insert_resource(assets);
        let parts = |app: &mut App| {
            let mut parts: Vec<_> = app
                .world_mut()
                .query::<(
                    &MarkerPart,
                    &Transform,
                    &Visibility,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(app.world())
                .map(|(part, t, v, m)| (*part, *t, *v, m.0.clone()))
                .collect();
            parts.sort_by_key(|(part, ..)| part.index);
            parts
        };
        // The first frame spawns two markers; the next places them.
        app.update();
        assert_eq!(parts(&mut app).len(), 2);
        app.update();
        let shown = parts(&mut app);
        assert!(shown.iter().all(|(_, _, v, _)| *v == Visibility::Inherited));
        assert_eq!(shown[0].3, materials[0][0]);
        assert_eq!(shown[1].3, materials[1][1]);
        assert_eq!(shown[0].1.translation, Vec3::new(3.0, LIFT, -2.0));
        assert_eq!(shown[1].1.scale, Vec3::splat(FLARE_SCALE));
        // The anchors close: hidden, not despawned.
        let mut fighters = app.world().resource::<Practice>().arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.anchors.clear();
        }
        let layout = app.world().resource::<Practice>().arena.layout().clone();
        app.world_mut().resource_mut::<Practice>().arena =
            Arena::restore(layout, 0, fighters, None).unwrap();
        app.update();
        let hidden = parts(&mut app);
        assert_eq!(hidden.len(), 2);
        assert!(hidden.iter().all(|(_, _, v, _)| *v == Visibility::Hidden));
    }
}
