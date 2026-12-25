//! A line of light with a soft glow round the silhouette of a thing in the
//! world that can be used ([ADR 0193](../../../docs/decisions/0193-hub-stations.md)).
//! To give one to a placed glTF model: spawn it with an [`Outline`], observe
//! [`dress`], and set [`Outline::light`] as it comes in and out of use. Its
//! rings are hidden, and cost nothing, while it is unlit. Rigid models only:
//! a skinned one would leave its outline in its bind pose.
use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ColorWrites, CompareFunction, ShaderType},
    shader::ShaderRef,
    world_serialization::WorldInstanceReady,
};

use crate::{palette, startup};

/// How long it takes to come or go whole (s).
const FADE: f32 = 0.15;
/// The rings, inner to outer: how far each reaches (px on a screen 1080 px
/// high) and how much it covers. The line, then the glow that thins out.
const RINGS: [(f32, f32); 6] = [
    (2.0, 0.95),
    (3.5, 0.42),
    (5.5, 0.27),
    (8.0, 0.16),
    (11.0, 0.08),
    (14.5, 0.03),
];

/// The outline of a placed model.
#[derive(Component, Default, Debug)]
pub(crate) struct Outline {
    /// How bright it should be: 0 none, 1 whole.
    light: f32,
    shown: f32,
    rings: Vec<Entity>,
}

impl Outline {
    pub(crate) fn light(&mut self, light: f32) {
        self.light = light.clamp(0.0, 1.0);
    }

    pub(crate) fn wanted(&self) -> f32 {
        self.light
    }

    /// How bright it is now, for what lights along with it.
    pub(crate) fn shown(&self) -> f32 {
        self.shown
    }
}

/// `shown` after `seconds` on its way to `light`.
fn ease(shown: f32, light: f32, seconds: f32) -> f32 {
    let step = seconds / FADE;
    if (light - shown).abs() <= step {
        light
    } else {
        shown + step.copysign(light - shown)
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct RingUniform {
    light: Vec4,
    size: Vec4,
}

/// One ring round every outlined thing; `order` 0 is the thing's own shape,
/// which only keeps the rings off it.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(bool)]
pub(crate) struct RingMaterial {
    #[uniform(0)]
    look: RingUniform,
    order: u8,
}

impl From<&RingMaterial> for bool {
    fn from(material: &RingMaterial) -> Self {
        material.order == 0
    }
}

const SHADER: &str = "embedded://arena_client/outline.wesl";

impl Material for RingMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// After the thing's own see-through parts, and in order: a ring takes
    /// only what those inside it left.
    fn depth_bias(&self) -> f32 {
        4.0 + f32::from(self.order) * 0.01
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let shape = key.bind_group_data;
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
        ])?];
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
            // Strictly nearer (reversed depth): a pixel is lit once.
            depth.depth_compare = Some(CompareFunction::Greater);
        }
        if shape && let Some(fragment) = &mut descriptor.fragment {
            for target in fragment.targets.iter_mut().flatten() {
                target.write_mask = ColorWrites::empty();
            }
        }
        Ok(())
    }
}

/// The rings' materials, shared by everything outlined.
#[derive(Resource)]
pub(crate) struct Rings(Vec<Handle<RingMaterial>>);

impl FromWorld for Rings {
    fn from_world(world: &mut World) -> Self {
        let gold = palette::color(palette::GOLD_4).to_linear().to_vec3();
        let mut made = world.resource_mut::<Assets<RingMaterial>>();
        let looks = std::iter::once((0.0, 0.0)).chain(RINGS);
        Self(
            looks
                .enumerate()
                .map(|(order, (reach, cover))| {
                    made.add(RingMaterial {
                        look: RingUniform {
                            light: gold.extend(cover),
                            size: Vec4::new(reach, 0.0, 0.0, 0.0),
                        },
                        order: order as u8,
                    })
                })
                .collect(),
        )
    }
}

/// `parts` as one closed shape about its middle, each corner once with the
/// mean direction of its faces (by angle), and where that middle is.
fn silhouette<'a>(parts: impl Iterator<Item = (&'a Mesh, Mat4)>) -> Option<(Mesh, Vec3)> {
    let mut corners: Vec<Vec3> = Vec::new();
    let mut known: HashMap<[i32; 3], u32> = HashMap::new();
    let mut indices: Vec<u32> = Vec::new();
    for (mesh, place) in parts {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        let welded: Vec<u32> = positions
            .iter()
            .map(|position| {
                let at = place.transform_point3(Vec3::from(*position));
                // To a tenth of a millimetre.
                let key = (at * 10_000.0).round().as_ivec3().to_array();
                *known.entry(key).or_insert_with(|| {
                    corners.push(at);
                    corners.len() as u32 - 1
                })
            })
            .collect();
        match mesh.indices() {
            Some(own) => indices.extend(own.iter().map(|i| welded[i])),
            None => indices.extend(welded),
        }
    }
    let lo = corners.iter().copied().reduce(Vec3::min)?;
    let hi = corners.iter().copied().reduce(Vec3::max)?;
    let middle = (lo + hi) / 2.0;
    let mut normals = vec![Vec3::ZERO; corners.len()];
    let mut whole = Vec::with_capacity(indices.len());
    for face in indices.as_chunks::<3>().0 {
        let at = [0, 1, 2].map(|i| corners[face[i] as usize]);
        let normal = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero();
        if normal == Vec3::ZERO {
            continue;
        }
        for i in 0..3 {
            let (a, b) = (at[(i + 1) % 3] - at[i], at[(i + 2) % 3] - at[i]);
            normals[face[i] as usize] += normal * a.angle_between(b);
        }
        whole.extend_from_slice(face);
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners
            .iter()
            .map(|at| (*at - middle).to_array())
            .collect::<Vec<_>>(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        normals
            .iter()
            .map(|normal| normal.normalize_or(Vec3::Y).to_array())
            .collect::<Vec<_>>(),
    )
    .with_inserted_indices(Indices::U32(whole));
    Some((mesh, middle))
}

/// Makes an [`Outline`]'s rings, hidden, once its model has spawned.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    mut outlines: Query<&mut Outline>,
    children: Query<&Children>,
    // What the model's file drew, not what code added to it.
    parts: Query<&Mesh3d, With<bevy::gltf::GltfMaterialName>>,
    placed: Query<(&Transform, &ChildOf)>,
    materials: Res<Rings>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let root = ready.entity;
    let Ok(mut outline) = outlines.get_mut(root) else {
        return;
    };
    for ring in outline.rings.drain(..) {
        commands.entity(ring).try_despawn();
    }
    let place = |mut entity: Entity| {
        let mut place = Mat4::IDENTITY;
        while entity != root {
            let Ok((transform, parent)) = placed.get(entity) else {
                break;
            };
            place = transform.to_matrix() * place;
            entity = parent.parent();
        }
        place
    };
    let found: Vec<(Handle<Mesh>, Mat4)> = children
        .iter_descendants(root)
        .filter_map(|part| Some((parts.get(part).ok()?.0.clone(), place(part))))
        .collect();
    let shapes = found
        .iter()
        .filter_map(|(mesh, place)| Some((meshes.get(mesh)?, *place)));
    let Some((mesh, middle)) = silhouette(shapes) else {
        return;
    };
    let mesh = meshes.add(mesh);
    for material in &materials.0 {
        let ring = commands
            .spawn((
                Name::new("Outline"),
                ChildOf(root),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                MeshTag::new(0),
                Transform::from_translation(middle),
                Visibility::Hidden,
                NotShadowCaster,
                NotShadowReceiver,
            ))
            .id();
        outline.rings.push(ring);
    }
    // Shown again from nothing, if it is lit.
    outline.shown = 0.0;
}

/// Fades each outline to its light, and hides it at none. Behind the loading
/// screen all are drawn, unlit, so their pipelines are built before one is
/// first wanted.
fn fade(
    time: Res<Time>,
    startup: Option<Res<startup::State>>,
    mut warming: Local<bool>,
    mut outlines: Query<&mut Outline>,
    mut rings: Query<(&mut Visibility, &mut MeshTag)>,
) {
    let warm = startup.is_some_and(|startup| startup.watching());
    let turned = warm || *warming;
    *warming = warm;
    for mut outline in &mut outlines {
        if outline.shown == outline.light && !turned {
            continue;
        }
        outline.shown = ease(outline.shown, outline.light, time.delta_secs());
        let shown = outline.shown;
        for &ring in &outline.rings {
            if let Ok((mut visibility, mut tag)) = rings.get_mut(ring) {
                *visibility = if shown > 0.0 || warm {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                *tag = MeshTag::new((shown * 255.0).round() as u32);
            }
        }
    }
}

pub(crate) struct OutlinePlugin;

impl Plugin for OutlinePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "outline.wesl");
        app.add_plugins(MaterialPlugin::<RingMaterial>::default())
            .init_resource::<Rings>()
            .add_systems(PostUpdate, fade.before(TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_box_becomes_one_closed_shape_about_its_middle() {
        // A box as models have it: every face with corners of its own.
        let cube = Mesh::from(Cuboid::new(1.0, 2.0, 1.0));
        assert_eq!(cube.count_vertices(), 24);
        let place = Mat4::from_translation(Vec3::new(3.0, 1.0, 0.0));
        let (shape, middle) = silhouette([(&cube, place)].into_iter()).expect("a shape");
        assert!(middle.abs_diff_eq(Vec3::new(3.0, 1.0, 0.0), 1e-4));
        assert_eq!(shape.count_vertices(), 8);
        assert_eq!(shape.indices().map(Indices::len), Some(36));
        let read = |attribute| match shape.attribute(attribute) {
            Some(VertexAttributeValues::Float32x3(values)) => {
                values.iter().copied().map(Vec3::from).collect::<Vec<_>>()
            }
            _ => panic!("no such attribute"),
        };
        let corners = read(Mesh::ATTRIBUTE_POSITION);
        for (corner, normal) in corners.iter().zip(read(Mesh::ATTRIBUTE_NORMAL)) {
            // Straight out of the corner, so no edge opens as it widens.
            let out = corner.signum().normalize();
            assert!(normal.abs_diff_eq(out, 1e-3), "{corner} {normal}");
        }
        assert!(silhouette(std::iter::empty()).is_none());
    }

    #[test]
    fn it_fades_in_and_out_and_is_hidden_unlit() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, fade);
        let ring = app
            .world_mut()
            .spawn((Visibility::Hidden, MeshTag::new(0)))
            .id();
        let thing = app
            .world_mut()
            .spawn(Outline {
                rings: vec![ring],
                ..default()
            })
            .id();
        let mut after = |light: f32, millis: u64| {
            let world = app.world_mut();
            world.get_mut::<Outline>(thing).unwrap().light(light);
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(millis));
            app.update();
            let world = app.world();
            (
                world.get::<Outline>(thing).unwrap().shown(),
                *world.get::<Visibility>(ring).unwrap() != Visibility::Hidden,
            )
        };
        assert_eq!(after(0.0, 16), (0.0, false));
        let (half, visible) = after(1.0, 75);
        assert!((half - 0.5).abs() < 0.01 && visible);
        assert_eq!(after(1.0, 80), (1.0, true));
        assert_eq!(after(0.4, 1000), (0.4, true));
        assert_eq!(after(0.0, 200), (0.0, false));
    }
}
