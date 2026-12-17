//! Ground anchor markers (ADR 0117, M62): each anchor a fighter holds
//! stands on the floor as a vertical rift sliver, two thin diamonds
//! crossed at right angles so it reads from any side. Its edge is teal
//! for an anchor of the player's team, ember for the other's (as the
//! ground decals); a flaring anchor is brighter and taller. A kind whose
//! look the spell visuals registry names (`[anchors]` in
//! assets/data/visuals.toml, ADR 0127: the Riftcaller's Tear) also draws a
//! narrower core inside the edge in that look's colour, turned 45° so no
//! face of the core lies on one of the edge's; its motes are drawn with
//! the spell visuals. A placeholder until anchors have their own model;
//! unlit, palette colours, presentation only, read from the server's
//! state. Every client sees every anchor, a hidden owner's included: the
//! rules show anchors to both teams.
use arena_sim::{anchors::AnchorKind, arena::Arena};
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{Practice, palette, spell_vfx::registry::Registry, world};

/// The sliver's height and width (m), and its gap above the floor.
const HEIGHT: f32 = 1.6;
const WIDTH: f32 = 0.45;
const LIFT: f32 = 0.12;
/// A flaring anchor's size against an idle one's.
const FLARE_SCALE: f32 = 1.3;
/// Over-bright, so the thresholded bloom gives the sliver a soft glow.
const GLOW: f32 = 1.6;
/// A core's width and height against the edge's, standing centred in it.
const CORE_WIDTH: f32 = 0.45;
const CORE_HEIGHT: f32 = 0.8;
/// A flaring core's brightness against an idle one's.
const CORE_FLARE: f32 = 1.6;

/// One marker to draw: where, which kind, whose, and whether it flares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Marker {
    pub(crate) at: Vec3,
    pub(crate) kind: AnchorKind,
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
                kind: anchor.kind,
                hostile,
                flaring: anchor.flare.is_some(),
            })
        })
        .collect()
}

/// Which marker an entity draws (by order), and whether it is the
/// marker's edge or its core.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MarkerPart {
    pub(crate) index: usize,
    pub(crate) core: bool,
}

/// Edge materials by [ally, hostile] × [idle, flaring], core materials by
/// anchor kind × [idle, flaring] (none for a kind without a look), and the
/// two meshes.
#[derive(Resource)]
pub(crate) struct MarkerAssets {
    materials: [[Handle<StandardMaterial>; 2]; 2],
    cores: Vec<Option<[Handle<StandardMaterial>; 2]>>,
    sliver: Handle<Mesh>,
    core: Handle<Mesh>,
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

/// The colour of a look's core, linear, over-bright and brighter when
/// flaring.
fn core_tint(core: Vec3, flaring: bool) -> Color {
    let lift = GLOW * if flaring { CORE_FLARE } else { 1.0 };
    Color::LinearRgba(LinearRgba {
        red: core.x * lift,
        green: core.y * lift,
        blue: core.z * lift,
        alpha: if flaring { 1.0 } else { 0.85 },
    })
}

/// Two diamonds crossed on the vertical axis, from the floor up: a point
/// at the bottom and top, widest at half height.
pub(crate) fn sliver() -> Mesh {
    diamonds(WIDTH, HEIGHT, 0.0, 0.0)
}

/// The core: narrower and shorter, centred in the edge's height, its
/// diamonds turned 45° from the edge's so the two never share a plane.
pub(crate) fn core_sliver() -> Mesh {
    let height = HEIGHT * CORE_HEIGHT;
    diamonds(
        WIDTH * CORE_WIDTH,
        height,
        (HEIGHT - height) / 2.0,
        std::f32::consts::FRAC_PI_4,
    )
}

/// Two diamonds `width` wide and `height` tall crossed on the vertical
/// axis from `base` up, the first turned `turn` radians from the x axis.
fn diamonds(width: f32, height: f32, base: f32, turn: f32) -> Mesh {
    let half = width / 2.0;
    let mid = base + height / 2.0;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for angle in [turn, turn + std::f32::consts::FRAC_PI_2] {
        let (x, z) = (angle.cos() * half, angle.sin() * half);
        let first = positions.len() as u32;
        positions.extend([
            [0.0, base, 0.0],
            [x, mid, z],
            [0.0, base + height, 0.0],
            [-x, mid, -z],
        ]);
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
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

/// An unlit, blended, two-sided marker material; `over` draws it after
/// the edges at the same distance (a core inside its edge).
fn unlit(base_color: Color, over: bool) -> StandardMaterial {
    StandardMaterial {
        base_color,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        depth_bias: if over { 1.0 } else { 0.0 },
        ..default()
    }
}

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> MarkerAssets {
    let edges = [false, true].map(|hostile| {
        [false, true].map(|flaring| {
            let (swatch, alpha) = look(hostile, flaring);
            materials.add(unlit(tint(swatch, alpha), false))
        })
    });
    let registry = Registry::embedded();
    let cores = (0..AnchorKind::count())
        .map(|index| {
            let kind = AnchorKind::from_index(index as u8)?;
            let look = registry.anchor(kind)?;
            Some(
                [false, true]
                    .map(|flaring| materials.add(unlit(core_tint(look.core, flaring), true))),
            )
        })
        .collect();
    MarkerAssets {
        materials: edges,
        cores,
        sliver: meshes.add(sliver()),
        core: meshes.add(core_sliver()),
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
        let flaring = usize::from(marker.flaring);
        let wanted = if part.core {
            match assets
                .cores
                .get(marker.kind.index())
                .and_then(Option::as_ref)
            {
                Some(cores) => cores[flaring].clone(),
                // A kind without a look: its edge alone.
                None => {
                    *visibility = Visibility::Hidden;
                    continue;
                }
            }
        } else {
            assets.materials[usize::from(marker.hostile)][flaring].clone()
        };
        let scale = if marker.flaring { FLARE_SCALE } else { 1.0 };
        *transform =
            Transform::from_translation(marker.at + Vec3::Y * LIFT).with_scale(Vec3::splat(scale));
        if material.0 != wanted {
            material.0 = wanted;
        }
        *visibility = Visibility::Inherited;
    }
    // More anchors than markers: spawn the rest (an edge and a core each),
    // placed next frame.
    while assets.spawned < markers.len() {
        for core in [false, true] {
            let (name, mesh) = if core {
                ("Ground anchor core", assets.core.clone())
            } else {
                ("Ground anchor", assets.sliver.clone())
            };
            commands.spawn((
                Name::new(name),
                MarkerPart {
                    index: assets.spawned,
                    core,
                },
                Mesh3d(mesh),
                MeshMaterial3d(assets.materials[0][0].clone()),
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
                    kind: AnchorKind::named("test_tear").unwrap(),
                    hostile: false,
                    flaring: false,
                },
                Marker {
                    at: Vec3::new(-1.0, 0.0, 4.0),
                    kind: AnchorKind::named("test_tear").unwrap(),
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

    /// The Tear's core is its look's colour (Riftcaller step e), the same
    /// for both sides: its edge alone tells whose it is. The test kit's
    /// Tear has no look, so it draws its edge alone.
    #[test]
    fn a_tear_has_a_core_in_its_looks_colour_inside_its_sides_edge() {
        let registry = Registry::embedded();
        let tear = registry.anchor(AnchorKind::named("tear").unwrap()).unwrap();
        assert_eq!(tear.id, "tear");
        let swatch = |id: &str| {
            let c = palette::color(palette::by_id(id).unwrap()).to_linear();
            Vec3::new(c.red, c.green, c.blue)
        };
        let tint = tear.parts.tint.as_ref().unwrap();
        assert_eq!(tear.core, swatch(&tint.core));
        // A white-blue heart, never an edge colour of either side.
        let heart = palette::by_id(&tint.core).unwrap();
        for hostile in [false, true] {
            for flaring in [false, true] {
                assert_ne!(look(hostile, flaring).0, heart, "{hostile} {flaring}");
            }
        }
        assert!(
            registry
                .anchor(AnchorKind::named("test_tear").unwrap())
                .is_none()
        );
        let (idle, flaring) = (core_tint(tear.core, false), core_tint(tear.core, true));
        assert!(flaring.to_linear().blue > idle.to_linear().blue);
    }

    #[test]
    fn the_core_stands_inside_the_edge_and_shares_no_plane_with_it() {
        let positions = |mesh: &Mesh| -> Vec<[f32; 3]> {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            positions.clone()
        };
        let (edge, core) = (positions(&sliver()), positions(&core_sliver()));
        let lowest = core.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let highest = core.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(lowest > 0.0 && highest < HEIGHT);
        let reach = |points: &[[f32; 3]]| {
            points
                .iter()
                .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
                .fold(0.0, f32::max)
        };
        assert!(reach(&core) < reach(&edge));
        // The widest points of each diamond: the core's lie off both of
        // the edge's planes (x = 0 and z = 0).
        for p in core
            .iter()
            .filter(|p| (p[0] * p[0] + p[2] * p[2]).sqrt() > 0.01)
        {
            assert!(p[0].abs() > 0.01 && p[2].abs() > 0.01, "{p:?}");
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
                .filter(|(part, ..)| !part.core)
                .map(|(part, t, v, m)| (*part, *t, *v, m.0.clone()))
                .collect();
            parts.sort_by_key(|(part, ..)| part.index);
            parts
        };
        let cores = |app: &mut App| {
            app.world_mut()
                .query::<(&MarkerPart, &Visibility)>()
                .iter(app.world())
                .filter(|(part, _)| part.core)
                .map(|(_, v)| *v)
                .collect::<Vec<_>>()
        };
        // The first frame spawns two markers, an edge and a core each; the
        // next places them. The test kit's Tear has no look: no core shows.
        app.update();
        assert_eq!(parts(&mut app).len(), 2);
        assert_eq!(cores(&mut app).len(), 2);
        app.update();
        let shown = parts(&mut app);
        assert!(shown.iter().all(|(_, _, v, _)| *v == Visibility::Inherited));
        assert!(cores(&mut app).iter().all(|v| *v == Visibility::Hidden));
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

    /// A Riftcaller's Tear shows its core over the edge of its side, for
    /// both sides alike, the flaring one in the brighter core.
    #[test]
    fn a_riftcallers_tears_show_their_core_on_both_sides() {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::Riftcaller, Class::Riftcaller],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        let tear = AnchorKind::named("tear").unwrap();
        fighters[0].anchors = vec![Anchor {
            kind: tear,
            centre: Position { x: 2_000, z: 0 },
            remaining_ticks: 300,
            flare: None,
        }];
        fighters[1].anchors = vec![Anchor {
            kind: tear,
            centre: Position { x: -2_000, z: 0 },
            remaining_ticks: 300,
            flare: Some(Flare {
                spell: SpellId::named("seam_collapse"),
                remaining_ticks: 6,
            }),
        }];
        let arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice { arena, ..default() })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let cores = assets.cores[tear.index()].clone().unwrap();
        app.world_mut().insert_resource(assets);
        app.update();
        app.update();
        let mut shown: Vec<_> = app
            .world_mut()
            .query::<(&MarkerPart, &Visibility, &MeshMaterial3d<StandardMaterial>)>()
            .iter(app.world())
            .filter(|(part, ..)| part.core)
            .map(|(part, v, m)| (part.index, *v, m.0.clone()))
            .collect();
        shown.sort_by_key(|(index, ..)| *index);
        assert_eq!(shown.len(), 2);
        assert!(shown.iter().all(|(_, v, _)| *v == Visibility::Inherited));
        assert_eq!(shown[0].2, cores[0]);
        assert_eq!(shown[1].2, cores[1]);
    }
}
