//! Live fire in the hub ([ADR 0086](../../../docs/decisions/0086-live-fire.md)):
//! real flames where a building's model marks one. Presentation only.
//!
//! A procedural building's GLB carries an empty node named `fx-fire` (a
//! hearth, the forge, a brazier), `fx-candle`, `fx-cold`, `fx-lamp` or `fx-smoke`, scaled
//! to its size: a fire's bed width or a candle flame's height in metres, or
//! a cold light's or a lamp's strength. The first two each get a mesh of
//! soft additive blobs, which `fire.wesl` moves and turns to the camera on the
//! graphics card (ADR 0233). Flames rise from the bed, sway, narrow to a tip and cool from
//! yellow-white through orange to deep red; a few sparks drift up over a
//! fire; a candle burns as one steady, flickering teardrop. A fire also gets
//! a warm light that flickers on the walls round it. A cold light and a lamp
//! are light alone, pale or warm and steady (ADR 0195). Fires, candles and
//! chimneys (`fx-smoke`) smoke, and the air glows round a light
//! (`vapour.rs`). Every particle is a
//! pure function of the time and its index, so nothing is simulated or kept.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// What a marked node burns as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Fire,
    Candle,
    /// A pale light with no flame.
    Cold,
    /// A warm light with no flame: a lamp's, or a lit room's at its door.
    Lamp,
    /// Smoke with no fire to be seen: a chimney's.
    Smoke,
}

impl Kind {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        if name.starts_with("fx-fire") {
            Some(Self::Fire)
        } else if name.starts_with("fx-candle") {
            Some(Self::Candle)
        } else if name.starts_with("fx-cold") {
            Some(Self::Cold)
        } else if name.starts_with("fx-lamp") {
            Some(Self::Lamp)
        } else if name.starts_with("fx-smoke") {
            Some(Self::Smoke)
        } else {
            None
        }
    }

    /// Beyond this many metres from the camera the effect isn't drawn.
    fn reach(self) -> f32 {
        match self {
            Self::Fire => 90.0,
            Self::Candle => 30.0,
            Self::Cold | Self::Lamp | Self::Smoke => 0.0,
        }
    }
}

/// Flame blobs a fire draws at once.
const FLAMES: u32 = 26;
/// Sparks over a fire.
const SPARKS: u32 = 9;
/// Each blob is a fan of this many triangles, opaque at its centre and clear
/// at its rim, so it needs no texture.
const RIM: u32 = 8;
/// A lick of flame's outline has this many corners.
const TONGUE: u32 = 12;
/// A fire's light: lumens per metre of bed, and its reach.
const LIGHT_LUMENS: f32 = 1_150_000.0;
const LIGHT_RANGE: f32 = 16.0;
/// A lamp's, per unit of its size.
const LAMP_LUMENS: f32 = 360_000.0;
const LAMP_RANGE: f32 = 15.0;
/// A cold light's lumens per metre, its reach and its colour.
const COLD_LUMENS: f32 = 70_000.0;
const COLD_RANGE: f32 = 15.0;
const COLD: crate::palette::Swatch = crate::palette::SKY_6;
/// Lights farther than this from the camera are off. An arena map's own
/// fires, like its flames, are never too far: there are few, all of it is in
/// view at once, and one that came on in a fight would be seen to.
const LIGHT_REACH: f32 = 75.0;

/// The particle mesh drawn for a marked node, its child.
#[derive(Component)]
pub(crate) struct Flames {
    kind: Kind,
}

const SHADER: &str = "embedded://arena_client/fire.wesl";

/// What every flame is drawn with. It has no settings: a fire's size is its
/// node's, its seed its mesh's tag.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct FlameMaterial {}

impl Material for FlameMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The meshes and the material every fire and every candle shares.
#[derive(Resource)]
pub(crate) struct Fires {
    fire: Handle<Mesh>,
    candle: Handle<Mesh>,
    material: Handle<FlameMaterial>,
}

impl FromWorld for Fires {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let (fire, candle) = (meshes.add(fire_mesh()), meshes.add(candle_mesh()));
        let material = world
            .resource_mut::<Assets<FlameMaterial>>()
            .add(FlameMaterial {});
        Self {
            fire,
            candle,
            material,
        }
    }
}

pub(crate) struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "fire.wesl");
        app.add_plugins(MaterialPlugin::<FlameMaterial>::default())
            .init_resource::<Fires>();
    }
}

/// A fire's light, a child of its node.
#[derive(Component)]
pub(crate) struct Firelight {
    kind: Kind,
    seed: u32,
}

/// Gives each marked node its flames (and a fire its light) as its model
/// spawns.
pub(crate) fn tag(
    mut commands: Commands,
    named: Query<(Entity, &Name), Added<Name>>,
    fires: Option<Res<Fires>>,
    vapours: Option<Res<crate::vapour::Vapours>>,
) {
    for (entity, name) in &named {
        let Some(kind) = Kind::from_name(name.as_str()) else {
            continue;
        };
        if let Some(vapours) = &vapours {
            if matches!(kind, Kind::Fire | Kind::Candle | Kind::Smoke) {
                commands
                    .entity(entity)
                    .with_child(vapours.smoke(kind == Kind::Candle));
            }
            if matches!(kind, Kind::Fire | Kind::Cold | Kind::Lamp) {
                commands
                    .entity(entity)
                    .with_child(vapours.glow(kind == Kind::Cold));
            }
        }
        if kind == Kind::Smoke {
            continue;
        }
        if matches!(kind, Kind::Cold | Kind::Lamp) {
            let light = if kind == Kind::Cold {
                light(kind, 0, COLD, COLD_RANGE, 0.0)
            } else {
                light(kind, 0, crate::palette::GOLD_3, LAMP_RANGE, 0.0)
            };
            commands.entity(entity).with_child(light);
            continue;
        }
        let Some(fires) = &fires else {
            continue;
        };
        let seed = hash(entity.index_u32(), 0x00f1_4e5d);
        // The middle of what it fills, for its place among what is seen
        // through: in front of its own smoke.
        let (mesh, middle) = if kind == Kind::Fire {
            (&fires.fire, 1.0)
        } else {
            (&fires.candle, 0.5)
        };
        commands.entity(entity).with_children(|node| {
            node.spawn((
                Name::new("Hub fire"),
                Flames { kind },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(fires.material.clone()),
                MeshTag::new(seed),
                // The vertex shader spreads it.
                Aabb {
                    center: (Vec3::Y * middle).into(),
                    half_extents: Vec3::splat(middle).into(),
                },
                NoAutoAabb,
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                Visibility::Hidden,
            ));
            if kind == Kind::Fire {
                // Well over the flames, so the floor round the bowl lies in its
                // light and the bowl's own stone does not burn out (the node
                // is scaled to the bed's width).
                node.spawn(light(kind, seed, crate::palette::GOLD_3, LIGHT_RANGE, 3.4));
            }
        });
    }
}

/// A marked node's light, dark until [`draw`] lights it.
fn light(
    kind: Kind,
    seed: u32,
    colour: crate::palette::Swatch,
    range: f32,
    up: f32,
) -> impl Bundle {
    (
        Name::new("Hub firelight"),
        Firelight { kind, seed },
        PointLight {
            color: crate::palette::color(colour),
            intensity: 0.0,
            range,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, up, 0.0),
        Visibility::Hidden,
    )
}

/// Shows the fires near the camera and flickers their light.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw(
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    nodes: Query<&GlobalTransform, Without<Flames>>,
    parents: Query<&ChildOf>,
    venue: Query<(), With<crate::venue::VenueEntity>>,
    mut flames: Query<(&Flames, &ChildOf, &mut Visibility)>,
    mut lights: Query<(&Firelight, &ChildOf, &mut PointLight, &mut Visibility), Without<Flames>>,
) {
    let Ok(eye) = cameras.single().map(GlobalTransform::translation) else {
        return;
    };
    let t = time.elapsed_secs_wrapped();
    let of_a_map = |node: Entity| parents.iter_ancestors(node).any(|at| venue.contains(at));
    for (flame, child_of, mut visibility) in &mut flames {
        let Ok(node) = nodes.get(child_of.parent()) else {
            continue;
        };
        let origin = node.translation();
        let near = origin.distance(eye) < flame.kind.reach() || of_a_map(child_of.parent());
        let next = if near {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
    }
    for (light, child_of, mut point, mut visibility) in &mut lights {
        let Ok(node) = nodes.get(child_of.parent()) else {
            continue;
        };
        let near = node.translation().distance(eye) < LIGHT_REACH || of_a_map(child_of.parent());
        let next = if near {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        if near {
            let size = node.scale().x.abs();
            point.intensity = size
                * match light.kind {
                    Kind::Cold => COLD_LUMENS,
                    Kind::Lamp => LAMP_LUMENS,
                    _ => LIGHT_LUMENS * flicker(light.seed, t),
                };
        }
    }
}

/// A fire's brightness, 0.7 to 1.05: a slow breath with faster licks on it.
pub(crate) fn flicker(seed: u32, t: f32) -> f32 {
    let phase = (seed % 997) as f32;
    0.88 + 0.09 * (t * 2.3 + phase).sin()
        + 0.05 * (t * 9.7 + phase * 1.7).sin()
        + 0.03 * (t * 23.1 + phase * 0.3).sin()
}

/// What a vertex of a flame is of, as the shader numbers them.
#[derive(Clone, Copy)]
enum Part {
    Glow,
    Tongue,
    Spark,
    /// A candle's flame and the bright one in it.
    Outer,
    Inner,
}

/// Outlines the shader sets in their places.
#[derive(Default)]
struct Outlines {
    outline: Vec<[f32; 3]>,
    part: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Outlines {
    /// A fan of [`RIM`] triangles round a middle.
    fn blob(&mut self, part: Part, which: u32) {
        let base = self.middle(part, which);
        self.ring(part, which, RIM, 1.0);
        for k in 0..RIM {
            self.indices
                .extend([base, base + 1 + k, base + 1 + (k + 1) % RIM]);
        }
    }

    /// A lick of flame: a middle and two rings.
    fn tongue(&mut self, which: u32) {
        let base = self.middle(Part::Tongue, which);
        self.ring(Part::Tongue, which, TONGUE, 0.68);
        self.ring(Part::Tongue, which, TONGUE, 1.0);
        for k in 0..TONGUE {
            let next = (k + 1) % TONGUE;
            let (a, b) = (base + 1 + k, base + 1 + next);
            self.indices
                .extend([base, a, b, a, a + TONGUE, b + TONGUE, a, b + TONGUE, b]);
        }
    }

    fn middle(&mut self, part: Part, which: u32) -> u32 {
        let base = self.outline.len() as u32;
        self.outline.push([0.0; 3]);
        self.part.push([part as u32 as f32, which as f32]);
        base
    }

    fn ring(&mut self, part: Part, which: u32, corners: u32, out: f32) {
        for k in 0..corners {
            let (sin, cos) = (k as f32 * TAU / corners as f32).sin_cos();
            self.outline.push([cos, sin, out]);
            self.part.push([part as u32 as f32, which as f32]);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.outline)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.part)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

fn fire_mesh() -> Mesh {
    let mut all = Outlines::default();
    all.blob(Part::Glow, 0);
    (0..FLAMES).for_each(|which| all.tongue(which));
    (0..SPARKS).for_each(|which| all.blob(Part::Spark, which));
    all.mesh()
}

fn candle_mesh() -> Mesh {
    let mut all = Outlines::default();
    all.blob(Part::Outer, 0);
    all.blob(Part::Inner, 0);
    all.mesh()
}

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of a map's comes on as the camera nears it; the hub's still
    /// rest when far.
    #[test]
    fn a_maps_fires_burn_across_the_whole_of_it() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Time>();
        world.spawn((Camera3d::default(), GlobalTransform::default()));
        let mut lamp = |map: bool| {
            let model = world.spawn_empty().id();
            if map {
                world.entity_mut(model).insert(crate::venue::VenueEntity);
            }
            let far = GlobalTransform::from_xyz(96.0, 0.0, 0.0);
            let node = world.spawn((far, ChildOf(model))).id();
            let light = light(Kind::Lamp, 0, crate::palette::GOLD_3, LAMP_RANGE, 0.0);
            let light = world.spawn((light, ChildOf(node))).id();
            let flames = Flames { kind: Kind::Candle };
            let flames = world
                .spawn((flames, Visibility::Hidden, ChildOf(node)))
                .id();
            [light, flames]
        };
        let (map, hub) = (lamp(true), lamp(false));
        world.run_system_once(draw).unwrap();
        for (lit, off) in map.into_iter().zip(hub) {
            assert_eq!(world.get::<Visibility>(lit), Some(&Visibility::Inherited));
            assert_eq!(world.get::<Visibility>(off), Some(&Visibility::Hidden));
        }
    }

    #[test]
    fn marked_nodes_name_their_kind() {
        assert_eq!(Kind::from_name("fx-fire"), Some(Kind::Fire));
        assert_eq!(Kind::from_name("fx-fire.003"), Some(Kind::Fire));
        assert_eq!(Kind::from_name("fx-candle.012"), Some(Kind::Candle));
        assert_eq!(Kind::from_name("fx-cold"), Some(Kind::Cold));
        assert_eq!(Kind::from_name("fx-lamp.001"), Some(Kind::Lamp));
        assert_eq!(Kind::from_name("fx-smoke"), Some(Kind::Smoke));
        assert_eq!(Kind::from_name("forge-fire"), None);
        assert_eq!(Kind::from_name("Hub fire"), None);
    }

    #[test]
    fn a_fires_light_flickers() {
        let samples: Vec<f32> = (0..200).map(|k| flicker(5, k as f32 * 0.05)).collect();
        let (low, high) = samples
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(
            low > 0.65 && high < 1.1 && high - low > 0.1,
            "{low}..{high}"
        );
    }

    /// The shader finds a vertex's part and outline in these; the meshes
    /// themselves never change.
    #[test]
    fn a_fires_mesh_holds_its_glow_flames_and_sparks() {
        let fire = fire_mesh();
        let blob = 1 + RIM as usize;
        let tongue = 1 + 2 * TONGUE as usize;
        assert_eq!(
            fire.count_vertices(),
            blob * (1 + SPARKS as usize) + tongue * FLAMES as usize
        );
        assert_eq!(candle_mesh().count_vertices(), 2 * blob);
        for mesh in [fire, candle_mesh()] {
            let count = mesh.count_vertices();
            assert!(mesh.indices().unwrap().iter().all(|at| at < count));
        }
    }
}
