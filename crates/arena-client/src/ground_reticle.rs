//! The ground reticle (ADR 0101): while a ground spell is aimed, a ring the
//! size of its area lies on the floor under the cursor, with a faint fill,
//! gold where the spell may be placed and ember where it may not (out of
//! range, off the open floor or out of sight). It shows the area's real
//! shape, a circle of the data's radius; hidden when nothing is aimed or
//! the cursor is off the floor. Unlit, just above the floor, palette
//! colours. Presentation only: the server judges the point.
use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    palette, world,
};

/// The ring's width (m): the same at any radius.
const BAND: f32 = 0.12;
/// Segments around the circle.
const SEGMENTS: u32 = 96;
/// Just above the floor, clear of z-fighting and under the target marker.
const LIFT: f32 = 0.025;
/// Opacity of the ring and of the fill inside it.
const RING_ALPHA: f32 = 0.9;
const FILL_ALPHA: f32 = 0.16;
/// Over-bright, so the thresholded bloom gives the ring a soft glow.
const GLOW: f32 = 1.6;

/// Which part of the reticle an entity draws.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReticlePart {
    Ring,
    Fill,
}

/// The reticle's materials, and its rings by radius (mm), made when a
/// spell of that radius is first aimed.
#[derive(Resource)]
pub(crate) struct ReticleAssets {
    rings: HashMap<u32, Handle<Mesh>>,
    /// [placeable, not placeable] for the ring, then for the fill.
    ring: [Handle<StandardMaterial>; 2],
    fill: [Handle<StandardMaterial>; 2],
}

pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mut material = |placeable: bool, alpha: f32| {
        materials.add(StandardMaterial {
            base_color: tint(placeable, alpha),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    };
    let ring = [material(true, RING_ALPHA), material(false, RING_ALPHA)];
    let fill = [material(true, FILL_ALPHA), material(false, FILL_ALPHA)];
    let disc = meshes.add(annulus(0.0, 1.0));
    // The ring's mesh is chosen by radius when a spell is aimed.
    for (part, mesh, material) in [
        (ReticlePart::Ring, disc.clone(), ring[0].clone()),
        (ReticlePart::Fill, disc, fill[0].clone()),
    ] {
        commands.spawn((
            Name::new("Ground reticle"),
            part,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, LIFT, 0.0),
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(ReticleAssets {
        rings: HashMap::new(),
        ring,
        fill,
    });
}

/// Gold where the spell may be placed, ember where it may not; over-bright
/// for the glow.
fn tint(placeable: bool, alpha: f32) -> Color {
    let swatch = if placeable {
        palette::GOLD_4
    } else {
        palette::EMBER_3
    };
    let c = palette::color(swatch).to_linear();
    Color::LinearRgba(LinearRgba {
        red: c.red * GLOW,
        green: c.green * GLOW,
        blue: c.blue * GLOW,
        alpha,
    })
}

/// A flat ring from `inner` to `outer` metres around the origin on the XZ
/// plane, facing up; a disc when `inner` is 0.
pub(crate) fn annulus(inner: f32, outer: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for step in 0..SEGMENTS {
        let angle = step as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        positions.push([cos * inner, 0.0, sin * inner]);
        positions.push([cos * outer, 0.0, sin * outer]);
        let (a, b) = (step * 2, step * 2 + 1);
        let (c, d) = (((step + 1) % SEGMENTS) * 2, ((step + 1) % SEGMENTS) * 2 + 1);
        indices.extend([a, c, b, b, c, d]);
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

/// Puts the reticle at the aimed point, sized to the aimed spell's area and
/// coloured by whether it may be placed there; hides it otherwise.
#[allow(clippy::type_complexity)]
pub(crate) fn place(
    practice: Res<Practice>,
    ground: Option<Res<Ground>>,
    assets: Option<ResMut<ReticleAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: Query<(
        &ReticlePart,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let aimed = practice.aim.spell().and_then(|spell| {
        let (point, placeable) = practice.aim_point?;
        Some((point, placeable, spell.ground_radius()?))
    });
    let Some((point, placeable, radius)) = aimed else {
        for (_, _, mut visibility, _, _) in &mut parts {
            *visibility = Visibility::Hidden;
        }
        return;
    };
    let metres = radius as f32 / 1000.0;
    let ring = assets
        .rings
        .entry(radius)
        .or_insert_with(|| meshes.add(annulus((metres - BAND).max(0.0), metres)))
        .clone();
    let colour = usize::from(!placeable);
    let at = world(point);
    let at = at + Vec3::Y * (ground::under(ground).mark(at, metres) + LIFT);
    for (part, mut transform, mut visibility, mut mesh, mut material) in &mut parts {
        match part {
            ReticlePart::Ring => {
                *transform = Transform::from_translation(at);
                if mesh.0 != ring {
                    mesh.0 = ring.clone();
                }
                if material.0 != assets.ring[colour] {
                    material.0 = assets.ring[colour].clone();
                }
            }
            ReticlePart::Fill => {
                // The unit disc, scaled to just inside the ring.
                let fill = (metres - BAND).max(0.0);
                *transform = Transform::from_translation(at).with_scale(Vec3::new(fill, 1.0, fill));
                if material.0 != assets.fill[colour] {
                    material.0 = assets.fill[colour].clone();
                }
            }
        }
        *visibility = Visibility::Inherited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::Position;
    use arena_sim::spells::SpellId;

    #[test]
    fn the_ring_is_a_flat_band_of_its_width_at_its_radius() {
        let mesh = annulus(4.88, 5.0);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert_eq!(positions.len(), SEGMENTS as usize * 2);
        for p in positions {
            assert_eq!(p[1], 0.0);
            let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
            assert!((r - 4.88).abs() < 1e-4 || (r - 5.0).abs() < 1e-4, "{p:?}");
        }
    }

    #[test]
    fn it_follows_the_aim_at_the_areas_size_in_its_placement_colour() {
        let mut app = App::new();
        app.init_resource::<Practice>()
            .init_resource::<Assets<Mesh>>()
            .add_systems(Update, place);
        let world = app.world_mut();
        let (mut meshes, mut materials) = (Assets::<Mesh>::default(), Assets::default());
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        spawn(&mut commands, &mut meshes, &mut materials);
        queue.apply(world);
        world.insert_resource(meshes);
        world.insert_resource(materials);
        let parts = |app: &mut App| {
            let mut parts: Vec<_> = app
                .world_mut()
                .query::<(
                    &ReticlePart,
                    &Transform,
                    &Visibility,
                    &Mesh3d,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(app.world())
                .map(|(part, t, v, m, mat)| (*part, *t, *v, m.0.clone(), mat.0.clone()))
                .collect();
            parts.sort_by_key(|(part, ..)| *part == ReticlePart::Fill);
            parts
        };
        app.update();
        assert!(
            parts(&mut app)
                .iter()
                .all(|(_, _, v, ..)| *v == Visibility::Hidden)
        );
        // Aiming at (3, -2) m where the spell may be placed.
        let spell = SpellId::named("test_ground_blast");
        let radius = spell.ground_radius().unwrap();
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.aim.press(spell, false);
            practice.aim_point = Some((
                Position {
                    x: 3_000,
                    z: -2_000,
                },
                true,
            ));
        }
        app.update();
        let shown = parts(&mut app);
        let assets = app.world().resource::<ReticleAssets>();
        let (ring_material, fill_material) = (assets.ring.clone(), assets.fill.clone());
        let ring_mesh = assets.rings[&radius].clone();
        let (_, ring_at, ring_shown, ring, ring_colour) = shown[0].clone();
        let (_, fill_at, fill_shown, _, fill_colour) = shown[1].clone();
        assert_eq!(
            (ring_shown, fill_shown),
            (Visibility::Inherited, Visibility::Inherited)
        );
        assert_eq!(ring_at.translation, Vec3::new(3.0, LIFT, -2.0));
        assert_eq!(fill_at.translation, ring_at.translation);
        assert_eq!(ring, ring_mesh);
        assert_eq!(
            (ring_colour, fill_colour),
            (ring_material[0].clone(), fill_material[0].clone())
        );
        // The ring's outer edge is the area's radius.
        let meshes = app.world().resource::<Assets<Mesh>>();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = meshes
            .get(&ring)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let outer = positions
            .iter()
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0_f32, f32::max);
        assert!((outer - radius as f32 / 1000.0).abs() < 1e-3, "{outer}");
        assert!((fill_at.scale.x - (radius as f32 / 1000.0 - BAND)).abs() < 1e-5);
        // Out of range: ember.
        app.world_mut().resource_mut::<Practice>().aim_point = Some((
            Position {
                x: 3_000,
                z: -2_000,
            },
            false,
        ));
        app.update();
        let shown = parts(&mut app);
        assert_eq!(shown[0].4, ring_material[1]);
        assert_eq!(shown[1].4, fill_material[1]);
        // The cursor off the floor, then aiming over: hidden.
        app.world_mut().resource_mut::<Practice>().aim_point = None;
        app.update();
        assert!(
            parts(&mut app)
                .iter()
                .all(|(_, _, v, ..)| *v == Visibility::Hidden)
        );
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.aim_point = Some((Position { x: 0, z: 0 }, true));
            practice.aim.end();
        }
        app.update();
        assert!(
            parts(&mut app)
                .iter()
                .all(|(_, _, v, ..)| *v == Visibility::Hidden)
        );
    }
}
