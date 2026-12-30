//! The mountains round the hub ([ADR 0224](../../../docs/decisions/0224-peaks-above-a-sea-of-fog.md)):
//! a painted cube of snowy peaks (`hub/peaks/peaks-cube.jpg`), and in front
//! of it the two things near enough to shift as one walks: the sea of fog, a
//! plane far below the court, and three spires of rock that stand in it.
//! `peaks.wesl` draws both with the same painting. The numbers stand in
//! `assets/hub/look.json`. Presentation only: nothing here can be reached.
use bevy::{
    asset::{RenderAssetUsages, UntypedAssetId},
    camera::visibility::NoFrustumCulling,
    gltf::GltfAssetLabel,
    image::{
        ImageAddressMode, ImageArrayLayout, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    light::NotShadowCaster,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType, TextureViewDimension},
    shader::ShaderRef,
};

const PAINTING: &str = "hub/peaks/peaks-cube.jpg";
const FREE: &str = "hub/peaks/free-data.png";
const ROCK: &str = "hub/peaks/spires.png";
const SPIRES: &str = "hub/peaks/spires.glb";

/// `look.json`'s `peaks`.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Fog {
    /// Its height, which is also what the picture was painted with (m).
    pub height: f32,
    /// How fast it drifts (m/s, east and south).
    pub drift: [f32; 2],
    /// How long one stretch of the painted fog is seen as it drifts (s), and
    /// from how far off, round the court, the next one is taken (m).
    pub seconds: f32,
    pub stray: f32,
    /// Its eddies: how far they carry it, their size (m), and how fast they
    /// change (radians a second).
    pub eddies: [f32; 3],
    /// How high mist climbs the spires, and how ragged it is (m).
    pub climbs: f32,
    pub ragged: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct PeaksUniform {
    air: Vec4,
    drift: Vec4,
    eddies: Vec4,
}

impl PeaksUniform {
    fn now() -> Self {
        let look = crate::hub::Look::get();
        let fog = look.peaks;
        let [east, south] = fog.drift;
        Self {
            air: Vec4::new(fog.height, look.sky_brightness, fog.climbs, fog.ragged),
            drift: Vec4::new(east, south, fog.seconds, fog.stray),
            eddies: Vec3::from(fog.eddies).extend(0.0),
        }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct PeaksMaterial {
    #[uniform(0)]
    look: PeaksUniform,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    #[dependency]
    painting: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    #[dependency]
    free: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    #[dependency]
    rock: Handle<Image>,
}

const SHADER: &str = "embedded://arena_client/peaks.wesl";

impl Material for PeaksMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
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
        Ok(())
    }
}

/// What the mountains are drawn from, asked for with the hub's sky.
pub(crate) struct Peaks {
    pub painting: Handle<Image>,
    free: Handle<Image>,
    rock: Handle<Image>,
    spires: Handle<Mesh>,
}

impl Peaks {
    pub(crate) fn load(server: &AssetServer) -> Self {
        let image = |path: &'static str, across: ImageAddressMode, cube: bool| {
            server
                .load_builder()
                .with_settings(move |settings: &mut ImageLoaderSettings| {
                    settings.array_layout = cube.then_some(ImageArrayLayout::RowCount { rows: 6 });
                    settings.is_srgb = path != FREE;
                    settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: across,
                        address_mode_v: ImageAddressMode::ClampToEdge,
                        address_mode_w: ImageAddressMode::ClampToEdge,
                        mag_filter: ImageFilterMode::Linear,
                        min_filter: ImageFilterMode::Linear,
                        mipmap_filter: ImageFilterMode::Linear,
                        ..default()
                    });
                })
                .load(path)
        };
        let edge = ImageAddressMode::ClampToEdge;
        Self {
            painting: image(PAINTING, edge, true),
            free: image(FREE, ImageAddressMode::Repeat, false),
            rock: image(ROCK, edge, false),
            spires: server.load(
                GltfAssetLabel::Primitive {
                    mesh: 0,
                    primitive: 0,
                }
                .from_asset(SPIRES),
            ),
        }
    }

    /// Whether `id` is the painting and is not yet viewed as a cube.
    pub(crate) fn waiting(&self, id: AssetId<Image>, images: &Assets<Image>) -> bool {
        self.painting.id() == id && images.get(id).is_some_and(|image| !is_cube(image))
    }

    /// Whether the painting can be shown.
    pub(crate) fn painted(&self, images: &Assets<Image>) -> bool {
        images.get(&self.painting).is_some_and(is_cube)
    }

    /// Whether everything is in, or never will be.
    pub(crate) fn settled(&self, server: &AssetServer) -> bool {
        let done = |id: UntypedAssetId| {
            (server.get_load_state(id)).is_some_and(|state| state.is_loaded() || state.is_failed())
        };
        done(self.painting.id().untyped())
            && done(self.free.id().untyped())
            && done(self.rock.id().untyped())
            && done(self.spires.id().untyped())
    }

    pub(crate) fn failed(&self, server: &AssetServer) -> bool {
        (server.get_load_state(self.painting.id())).is_some_and(|state| state.is_failed())
    }
}

/// The compressed copy is a cube as it comes; the plain picture, which cards
/// without block compression take, is six layers until `sky` says otherwise.
fn is_cube(image: &Image) -> bool {
    (image.texture_view_descriptor.as_ref())
        .is_some_and(|view| view.dimension == Some(TextureViewDimension::Cube))
}

/// The sea or the spires, in the hub.
#[derive(Component)]
pub(crate) struct Far;

/// Puts the sea and the spires into the hub once the painting is there, and
/// gives them the numbers as they stand.
pub(crate) fn stand(
    mut commands: Commands,
    hub: Option<Res<crate::hub::Hub>>,
    sky: Res<crate::sky::Sky>,
    images: Res<Assets<Image>>,
    standing: Query<&MeshMaterial3d<PeaksMaterial>, With<Far>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PeaksMaterial>>,
) {
    let look = PeaksUniform::now();
    if let Some(material) = standing.iter().next() {
        if (materials.get(material)).is_some_and(|material| material.look != look)
            && let Some(mut material) = materials.get_mut(material)
        {
            material.look = look;
        }
        return;
    }
    let Some(peaks) = sky.peaks() else {
        return;
    };
    if !hub.is_some_and(|hub| hub.active()) || !peaks.painted(&images) {
        return;
    }
    let material = materials.add(PeaksMaterial {
        look,
        painting: peaks.painting.clone(),
        free: peaks.free.clone(),
        rock: peaks.rock.clone(),
    });
    let mut stand = |name: &'static str, mesh: Handle<Mesh>| {
        commands.spawn((
            crate::hub::Plaza,
            Far,
            Name::new(name),
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            // Both lie beyond the camera's far plane, which only culls.
            NoFrustumCulling,
        ));
    };
    stand("Hub sea of fog", meshes.add(sea(look.air.x)));
    stand("Hub spires", peaks.spires.clone());
}

/// Out to where the horizon hides its edge.
const REACH: f32 = 60_000.0;
const SIDES: u32 = 48;

/// The fog's plane, a disc.
fn sea(height: f32) -> Mesh {
    let mut positions = vec![[0.0, height, 0.0]];
    positions.extend((0..SIDES).map(|side| {
        let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        [REACH * cos, height, REACH * sin]
    }));
    let indices = (0..SIDES)
        .flat_map(|side| [0, 1 + (side + 1) % SIDES, 1 + side])
        .collect();
    let corners = vec![[-1.0f32; 2]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices))
}

pub(crate) struct PeaksPlugin;

impl Plugin for PeaksPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "peaks.wesl");
        app.add_plugins(MaterialPlugin::<PeaksMaterial>::default())
            .add_plugins(crate::sharpen::follow::<PeaksMaterial>)
            .add_systems(Update, stand.after(crate::sky::attach));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Where the spires' corners are, from the model as it is shipped.
    fn spires() -> Vec<Vec3> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/hub/peaks/spires.glb");
        let file = std::fs::read(file).unwrap();
        let long = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&file[20..20 + long(12)]).unwrap();
        let binary = &file[28 + long(12)..];
        let meshes = json["meshes"].as_array().unwrap();
        assert_eq!(meshes.len(), 1);
        let primitives = meshes[0]["primitives"].as_array().unwrap();
        assert_eq!(primitives.len(), 1, "drawn at once");
        let number = |value: &serde_json::Value| value.as_u64().unwrap_or(0) as usize;
        let corners = &json["accessors"][number(&primitives[0]["attributes"]["POSITION"])];
        let from = number(&json["bufferViews"][number(&corners["bufferView"])]["byteOffset"]);
        binary[from..from + number(&corners["count"]) * 12]
            .chunks(12)
            .map(|corner| {
                let at = |n: usize| f32::from_le_bytes(corner[n..n + 4].try_into().unwrap());
                Vec3::new(at(0), at(4), at(8))
            })
            .collect()
    }

    #[test]
    fn the_spires_stand_in_the_fog_far_from_the_court() {
        let fog = crate::hub::Look::get().peaks;
        let corners = spires();
        assert!(corners.len() < 60_000, "{}", corners.len());
        for corner in &corners {
            let away = corner.with_y(0.0).length();
            assert!((1000.0..4000.0).contains(&away), "{corner}");
        }
        // Their feet are under the fog, their heads over it.
        let lowest = corners.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        let highest = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max);
        assert!(lowest < fog.height - 5.0, "{lowest}");
        assert!(highest > fog.height + fog.climbs + 100.0, "{highest}");
    }

    #[test]
    fn the_sea_faces_up_and_ends_under_the_horizon() {
        let mesh = sea(-280.0);
        let Some(positions) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("no corners");
        };
        let at = |n: usize| Vec3::from(positions.as_float3().unwrap()[n]);
        let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for triangle in corners.chunks(3) {
            let [a, b, c] = [at(triangle[0]), at(triangle[1]), at(triangle[2])];
            assert!((b - a).cross(c - a).y > 0.0);
        }
        // Less than a third of a degree: a few pixels.
        assert!((280.0 / REACH).atan().to_degrees() < 0.33);
    }

    #[test]
    fn the_fog_drifts_slowly_and_the_same_way_as_the_hubs_smoke() {
        let look = crate::hub::Look::get();
        let drift = Vec2::from(look.peaks.drift);
        assert!((0.5..12.0).contains(&drift.length()));
        assert!(
            drift
                .normalize()
                .dot(Vec2::from(look.vapour.wind).normalize())
                > 0.95
        );
    }
}
