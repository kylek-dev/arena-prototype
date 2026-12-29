//! The Proving Ground as it is drawn (ADR 0194): a plain dark floor with
//! the grid, range rings, shapes and labels in one mesh over it, and its
//! pillar, wall and ledge. Spawned when the zone opens, gone when it closes.
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::{
    Ground, Practice,
    drawing::{Detail, floor_marks},
    glyphs,
    marks::{self, Mark},
};
use crate::{camera, hub, palette, textures, venue};

/// Everything the zone spawns, its camera obstacles too.
#[derive(Component)]
pub(crate) struct ZoneEntity;

#[derive(Component)]
pub(crate) struct FloorInk;

const SHADER: &str = "embedded://arena_client/proving/ink.wesl";

/// `ink.wesl`: marks on the floor.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct InkMaterial {
    #[texture(0)]
    #[sampler(1)]
    #[dependency]
    letters: Handle<Image>,
    /// Where the player stands (x, z in metres), for what shows only near.
    #[uniform(2)]
    player: Vec4,
    /// Drawn over the zone's own markings.
    over: bool,
}

impl Material for InkMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Before every other see-through thing, so spells show over the floor's
    /// markings whichever way the camera looks.
    fn depth_bias(&self) -> f32 {
        if self.over { -1.8e4 } else { -1.9e4 }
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
            Mesh::ATTRIBUTE_TANGENT.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(4),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(5),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The two ink materials, made the first time something is drawn.
#[derive(Resource, Default)]
pub(crate) struct Ink {
    made: Option<[Handle<InkMaterial>; 2]>,
    images: Option<Handle<Image>>,
}

pub(super) struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "ink.wesl");
        app.add_plugins(MaterialPlugin::<InkMaterial>::default())
            .add_plugins(crate::sharpen::follow::<InkMaterial>)
            .init_resource::<Ink>()
            .add_systems(PreUpdate, follow.after(make_ink));
    }
}

/// The lettering and materials, once a zone or an overlay wants them.
pub(crate) fn make_ink(
    mut ink: ResMut<Ink>,
    panel: Res<super::Panel>,
    practice: Res<Practice>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<InkMaterial>>,
) {
    if ink.made.is_some() || (practice.zone.is_none() && !panel.watched) {
        return;
    }
    let letters = images.add(glyphs::atlas());
    ink.made = Some([false, true].map(|over| {
        materials.add(InkMaterial {
            letters: letters.clone(),
            player: Vec4::ZERO,
            over,
        })
    }));
    ink.images = Some(letters);
}

/// Tells the floor's ink where the player stands.
fn follow(ink: Res<Ink>, practice: Res<Practice>, mut materials: ResMut<Assets<InkMaterial>>) {
    let (Some([floor, _]), true) = (&ink.made, practice.zone.is_some()) else {
        return;
    };
    let at = marks::metres(practice.arena.fighters()[0].position);
    let player = at.extend(0.0).extend(0.0);
    if materials.get(floor).is_some_and(|ink| ink.player != player)
        && let Some(mut ink) = materials.get_mut(floor)
    {
        ink.player = player;
    }
}

/// `marks` as one drawn thing, `lift` metres above the floor.
pub(super) fn ink_bundle(
    ink: &Ink,
    meshes: &mut Assets<Mesh>,
    marks: &[Mark],
    lift: f32,
    over: bool,
) -> impl Bundle {
    let material = ink
        .made
        .as_ref()
        .map(|made| made[usize::from(over)].clone())
        .unwrap_or_default();
    (
        Mesh3d(meshes.add(marks::mesh(marks))),
        MeshMaterial3d(material),
        Transform::from_xyz(0.0, lift, 0.0),
        NotShadowCaster,
        NotShadowReceiver,
        bevy::camera::visibility::NoFrustumCulling,
    )
}

const LIFT: f32 = 0.01;
/// How far past its room the ground runs on, into the dark (m).
const APRON: f32 = 240.0;
/// The kerb round the floor: its height and width (m).
const KERB: Vec2 = Vec2::new(0.35, 0.8);

/// Opens and closes the zone's scene with the round, after the hub has
/// settled whether its own stands.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn stage(
    mut commands: Commands,
    practice: Res<Practice>,
    panel: Res<super::Panel>,
    ink: Res<Ink>,
    hub: Res<hub::Hub>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
    mut venue: Query<&mut Visibility, With<venue::VenueEntity>>,
    rebuilt: Query<(), Added<venue::VenueEntity>>,
    standing: Query<Entity, With<ZoneEntity>>,
    floor: Query<Entity, With<FloorInk>>,
    mut drawn: Local<Option<Detail>>,
) {
    let open = practice.zone.is_some() && ink.made.is_some();
    if !open {
        if drawn.take().is_some() {
            for entity in &standing {
                commands.entity(entity).despawn();
            }
            if !hub.active() {
                for mut visibility in &mut venue {
                    *visibility = Visibility::Inherited;
                }
            }
        }
        return;
    }
    if drawn.is_none() || !rebuilt.is_empty() {
        for mut visibility in &mut venue {
            *visibility = Visibility::Hidden;
        }
    }
    if drawn.is_none() {
        spawn_solids(&mut commands, &mut meshes, &mut solids);
    }
    let detail = panel.overlays.floor;
    if *drawn != Some(detail) {
        for entity in &floor {
            commands.entity(entity).despawn();
        }
        let marks = floor_marks(detail);
        if !marks.is_empty() {
            commands.spawn((
                Name::new("Proving Ground markings"),
                ZoneEntity,
                FloorInk,
                ink_bundle(&ink, &mut meshes, &marks, LIFT, false),
            ));
        }
        *drawn = Some(detail);
    }
}

const PILLAR: &str = "Proving Ground pillar";

/// The floor and what stands on it, each in one plain matte colour: nothing
/// under the drawing but an even ground.
fn spawn_solids(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    solids: &mut Assets<StandardMaterial>,
) {
    let ground = Ground::get();
    let half = ground.half_mm as f32 / 1000.0;
    let mut plain = |swatch| {
        solids.add(StandardMaterial {
            base_color: palette::color(swatch),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })
    };
    let (dark, stone) = (plain(palette::ASH_1), plain(palette::OBSIDIAN_9));
    let mut stand = |name: &'static str, obstacle: (Transform, camera::Obstacle)| {
        let on_ground = obstacle.0.translation.y < 0.0;
        let mesh = if name == PILLAR {
            textures::tiled_hexagon(&obstacle.0, 1.0)
        } else {
            Cuboid::from_length(1.0).into()
        };
        commands.spawn((
            Name::new(name),
            ZoneEntity,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(if on_ground { &dark } else { &stone }.clone()),
            obstacle,
        ));
    };
    let boxed =
        |min: Vec3, max: Vec3| Transform::from_translation((min + max) / 2.0).with_scale(max - min);
    let square = Vec3::new(half, 0.0, half);
    stand(
        "Proving Ground floor",
        camera::solid_floor(boxed(-square - Vec3::Y, square)),
    );
    // The ground runs on below, so the edge of the floor is an edge.
    let apron = Vec3::new(APRON, -1.2, APRON);
    stand(
        "Proving Ground apron",
        camera::solid_floor(boxed(-apron.with_y(2.2), apron)),
    );
    for side in 0..4 {
        let turn = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        let near = turn * Vec3::new(-half - KERB.y, 0.0, half);
        let far = turn * Vec3::new(half, KERB.x, half + KERB.y);
        stand(
            "Proving Ground kerb",
            camera::solid_floor(boxed(near.min(far), near.max(far))),
        );
    }
    for pillar in &ground.layout().pillars {
        let (at, tall) = (marks::metres(pillar.center), 6.0);
        let size = Vec3::new(
            pillar.half_x as f32 / 500.0,
            tall,
            pillar.half_z as f32 / 500.0,
        );
        stand(
            PILLAR,
            camera::solid_pillar(Transform::from_xyz(at.x, tall / 2.0, at.y).with_scale(size)),
        );
    }
    for block in &ground.layout().blocks {
        let (min, max) = (marks::metres(block.rect.min), marks::metres(block.rect.max));
        stand(
            "Proving Ground block",
            camera::solid_box(boxed(
                Vec3::new(min.x, 0.0, min.y),
                Vec3::new(max.x, block.top as f32 / 1000.0, max.y),
            )),
        );
    }
}
