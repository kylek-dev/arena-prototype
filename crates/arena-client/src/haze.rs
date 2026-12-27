//! The hub's air at dusk ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)):
//! mist that takes the far stone into the painted horizon, and the low sun
//! standing in it in shafts. Where the renderer can march through the sun's
//! shadows (WebGPU, Shadows on High or Ultra), it does over the whole close,
//! through mist that lies in banks and drifts; elsewhere, and always inside the minster, whose glass lets no
//! sunlight through, a shaft is a soft ribbon turned to the camera
//! (`shafts.wesl`), all of them one mesh and one draw. The numbers are in
//! `assets/hub/look.json`. Presentation only.
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{CascadeShadowConfig, FogVolume, NotShadowCaster, VolumetricFog, VolumetricLight},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
        renderer::RenderAdapterInfo,
    },
    shader::ShaderRef,
};

use crate::{graphics, hub::Hub, lighting::ArenaLight, platform};

/// `look.json`'s `haze`.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Haze {
    /// The mist's colour, the dusk picture's horizon away from the sun, and
    /// how fast it thickens (squared exponential, a metre).
    pub mist_color: [f32; 3],
    pub mist: f32,
    /// How much sun the mist scatters at the eye, and how closely about it.
    pub sun_scatter: f32,
    pub sun_spread: f32,
    /// How bright a ribbon is, before its own share.
    pub shafts: f32,
    /// The marched air: its density where the ground mist is thickest, the
    /// share of that high up, how much sun it gives back, and how many steps
    /// a ray takes on High and on Ultra.
    pub air: f32,
    pub air_above: f32,
    pub air_light: f32,
    pub steps: [u32; 2],
}

/// Where sunlight comes through: the middle of the opening (m), half its
/// width across the light, how far the shaft shows, its share of the
/// brightness.
struct Shaft {
    from: Vec3,
    half: f32,
    reach: f32,
    share: f32,
}

const fn shaft(x: f32, y: f32, z: f32, half: f32, reach: f32, share: f32) -> Shaft {
    Shaft {
        from: Vec3::new(x, y, z),
        half,
        reach,
        share,
    }
}

/// Through the nave's western clerestory, one a bay.
const NAVE: [Shaft; 4] = [
    shaft(-4.5, 9.9, -30.2, 0.62, 11.5, 1.0),
    shaft(-4.5, 9.9, -34.0, 0.62, 11.5, 0.8),
    shaft(-4.5, 9.9, -37.8, 0.62, 11.5, 1.0),
    shaft(-4.5, 9.9, -41.6, 0.62, 11.5, 0.7),
];

/// Through the yard's broken arches, between the maples and past the
/// gatehouse's towers.
const OPEN: [Shaft; 6] = [
    shaft(-38.4, 4.4, -1.4, 1.3, 13.0, 0.8),
    shaft(-38.4, 4.4, 3.1, 1.3, 13.0, 0.9),
    shaft(-38.4, 4.8, 7.9, 1.5, 13.5, 0.7),
    shaft(-19.5, 8.0, 21.5, 2.2, 22.0, 0.5),
    shaft(-11.0, 8.6, 24.0, 1.7, 23.0, 0.6),
    shaft(-1.0, 8.8, 27.0, 2.4, 24.0, 0.5),
];

/// The air the sun is marched through: the close from the church's front to
/// the gatehouse, past its edges and up to the lower roofs, from just under
/// the floor. Middle and size (m).
const AIR: (Vec3, Vec3) = (Vec3::new(-2.0, 5.2, 9.0), Vec3::new(80.0, 11.0, 58.0));
/// Cells of its density along x, y and z.
const CELLS: UVec3 = UVec3::new(64, 32, 48);

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct ShaftUniform {
    /// The colour, times how bright a ribbon is.
    light: Vec4,
    /// The way the light goes.
    way: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct ShaftMaterial {
    #[uniform(0)]
    look: ShaftUniform,
}

const SHADER: &str = "embedded://arena_client/shafts.wesl";

impl Material for ShaftMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// The shader gives no cover, so this only adds light.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The ribbons in the open, hidden while the air itself is marched.
#[derive(Component)]
pub(crate) struct OpenShafts;

pub(crate) struct HazePlugin;

impl Plugin for HazePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shafts.wesl");
        app.add_plugins(MaterialPlugin::<ShaftMaterial>::default())
            .add_systems(Update, (breathe, drift).after(crate::hub::venue));
    }
}

/// The way the hub's sunlight goes, as `lighting::apply` turns the key.
fn sunlight() -> Vec3 {
    crate::lighting::shines(crate::hub::Look::get().key_angles)
}

fn ribbons(
    name: &'static str,
    shafts: &[Shaft],
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ShaftMaterial>,
) -> impl Bundle {
    let look = crate::hub::Look::get();
    let [r, g, b] = look.key_color;
    let light = Color::srgb(r, g, b).to_linear().to_vec3() * look.haze.shafts;
    (
        Name::new(name),
        Mesh3d(meshes.add(mesh(shafts))),
        MeshMaterial3d(materials.add(ShaftMaterial {
            look: ShaftUniform {
                light: light.extend(0.0),
                way: sunlight().extend(0.0),
            },
        })),
        Transform::default(),
        NotShadowCaster,
        // The ribbons are spread by the vertex shader.
        NoFrustumCulling,
    )
}

/// The minster's shafts.
pub(crate) fn nave_shafts(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ShaftMaterial>,
) -> impl Bundle {
    ribbons("Hub nave shafts", &NAVE, meshes, materials)
}

/// The court's and the yard's, for where the air is not marched.
pub(crate) fn open_shafts(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ShaftMaterial>,
) -> impl Bundle {
    (
        OpenShafts,
        ribbons("Hub open shafts", &OPEN, meshes, materials),
    )
}

/// How thick the mist is at a cell, 0 to 1: banks on the ground that thin
/// out over a metre or so, and `above` of the thickest higher up. It repeats
/// along x and z, so that it can drift.
fn density(cell: UVec3, above: f32) -> f32 {
    let height = (cell.y as f32 + 0.5) / CELLS.y as f32 * AIR.1.y + AIR.0.y - AIR.1.y / 2.0;
    let noise = |cells: u32, seed: u32| {
        let at = Vec2::new(
            cell.x as f32 / CELLS.x as f32,
            cell.z as f32 / CELLS.z as f32,
        ) * cells as f32;
        let (low, part) = (at.floor(), at.fract());
        let part = part * part * (3.0 - 2.0 * part);
        let corner = |dx: u32, dz: u32| {
            let (x, z) = ((low.x as u32 + dx) % cells, (low.y as u32 + dz) % cells);
            let mut n = (x * 0x9e37 + z * 0x79b9 + seed).wrapping_mul(0x85eb_ca6b);
            n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
            (n >> 16) as f32 / 65535.0
        };
        corner(0, 0)
            .lerp(corner(1, 0), part.x)
            .lerp(corner(0, 1).lerp(corner(1, 1), part.x), part.y)
    };
    let banks = 0.6 * noise(7, 3) + 0.4 * noise(16, 11);
    let bank = ((banks - 0.3) / 0.4).clamp(0.0, 1.0);
    // The taller the bank, the thicker it is.
    let layer = (-(height.max(0.0) / (0.5 + 0.9 * bank)).powi(2)).exp() * bank;
    above + (1.0 - above) * layer
}

/// The air over the close.
pub(crate) fn air(images: &mut Assets<Image>) -> impl Bundle {
    let look = crate::hub::Look::get();
    let [r, g, b] = look.key_color;
    (
        Name::new("Hub air"),
        FogVolume {
            fog_color: Color::WHITE,
            density_factor: look.haze.air,
            density_texture: Some(images.add(banks(look.haze.air_above))),
            absorption: 0.1,
            scattering: 0.9,
            scattering_asymmetry: 0.35,
            light_tint: Color::srgb(r, g, b),
            light_intensity: look.haze.air_light,
            ..default()
        },
        Transform::from_translation(AIR.0).with_scale(AIR.1),
    )
}

fn banks(above: f32) -> Image {
    let mut cells = Vec::with_capacity((CELLS.x * CELLS.y * CELLS.z) as usize);
    for z in 0..CELLS.z {
        for y in 0..CELLS.y {
            for x in 0..CELLS.x {
                cells.push((density(UVec3::new(x, y, z), above) * 255.0).round() as u8);
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: CELLS.x,
            height: CELLS.y,
            depth_or_array_layers: CELLS.z,
        },
        TextureDimension::D3,
        cells,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// The banks go with the wind that bends the smoke.
fn drift(time: Res<Time>, mut air: Query<&mut FogVolume>) {
    let [x, z] = crate::hub::Look::get().vapour.wind;
    for mut air in &mut air {
        let gone = Vec3::new(x, 0.0, z) * time.elapsed_secs_wrapped() / AIR.1;
        air.density_texture_offset = -gone.fract();
    }
}

/// Four corners a shaft: where it starts, (side, along), and (half width,
/// reach, share, seed).
fn mesh(shafts: &[Shaft]) -> Mesh {
    let mut positions = Vec::new();
    let mut corners = Vec::new();
    let mut numbers = Vec::new();
    let mut indices = Vec::new();
    for (which, shaft) in shafts.iter().enumerate() {
        let first = positions.len() as u32;
        for corner in [[-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [1.0, 1.0]] {
            positions.push(shaft.from.to_array());
            corners.push(corner);
            numbers.push([shaft.half, shaft.reach, shaft.share, which as f32 * 7.3]);
        }
        indices.extend([0, 1, 2, 1, 3, 2].map(|at| first + at));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, numbers)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many steps a ray through the hub's air takes, or `None` where the
/// ribbons stand in for it.
fn march(settings: graphics::Settings) -> Option<u32> {
    let [high, ultra] = crate::hub::Look::get().haze.steps;
    match settings.shadows {
        _ if graphics::webgl2() => None,
        graphics::Shadows::High => Some(high),
        graphics::Shadows::Ultra => Some(ultra),
        _ => None,
    }
    .filter(|steps| *steps > 0)
}

/// The fog of a map's own scene (squared exponential, as the hub's), or
/// else the mist of the place.
fn fog(in_hub: bool, scene: Option<&crate::arena_scene::Scene>) -> DistanceFog {
    let Some(scene) = scene.filter(|_| !in_hub) else {
        return mist(in_hub);
    };
    let [r, g, b] = scene.fog.color;
    DistanceFog {
        color: Color::srgb(r, g, b),
        falloff: FogFalloff::ExponentialSquared {
            density: scene.fog.density,
        },
        ..mist(false)
    }
}

/// The mist of the place shown. Every mesh's pipeline depends on whether the
/// camera has any, so it always has; the Colosseum's is none at all.
pub(crate) fn mist(in_hub: bool) -> DistanceFog {
    let haze = crate::hub::Look::get().haze;
    let [r, g, b] = haze.mist_color;
    if !in_hub {
        return DistanceFog {
            color: Color::srgb(r, g, b),
            directional_light_color: Color::NONE,
            directional_light_exponent: 8.0,
            falloff: FogFalloff::ExponentialSquared { density: 0.0 },
        };
    }
    DistanceFog {
        color: Color::srgb(r, g, b),
        directional_light_color: Color::WHITE.with_alpha(haze.sun_scatter),
        directional_light_exponent: haze.sun_spread,
        falloff: FogFalloff::ExponentialSquared { density: haze.mist },
    }
}

/// Puts the hub's mist and shafts up as the player comes, by the graphics
/// they chose, and takes them down as they leave; the same for the fog of a
/// map's scene.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn breathe(
    mut commands: Commands,
    hub: Res<Hub>,
    front: Option<Res<crate::arena_scene::Front>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut shown: Local<Option<(bool, Option<u32>)>>,
    cameras: Query<Entity, With<Camera3d>>,
    mut lights: Query<(Entity, &ArenaLight, &mut DirectionalLight)>,
    mut open: Query<&mut Visibility, With<OpenShafts>>,
) {
    let steps = march(platform::read_graphics()).filter(|_| {
        // OpenGL can't read the depth the march needs (a native lab on it).
        hub.active() && adapter.is_none_or(|adapter| adapter.backend.to_str() != "gl")
    });
    for mut visibility in &mut open {
        visibility.set_if_neq(if steps.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    // `graphics::apply` puts a changed setting's shadows on the key alone.
    for (_, role, mut light) in &mut lights {
        if matches!(role, ArenaLight::Fill) && light.shadow_maps_enabled != steps.is_some() {
            light.shadow_maps_enabled = steps.is_some();
        }
    }
    let anew = front.as_ref().is_some_and(|front| front.is_changed());
    if !anew && *shown == Some((hub.active(), steps)) {
        return;
    }
    *shown = Some((hub.active(), steps));
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        camera.insert(fog(hub.active(), front.as_ref().and_then(|front| front.0)));
        // Once there it stays: Bevy stops marching when no light asks for
        // it, but only on cameras that still have this.
        if let Some(step_count) = steps {
            camera.insert(VolumetricFog {
                ambient_intensity: 0.0,
                step_count,
                // About a step on a long ray, so that few steps show no bands.
                jitter: 40.0 / step_count as f32,
                ..default()
            });
        }
    }
    for (light, role, _) in &lights {
        let mut light = commands.entity(light);
        if steps.is_some() {
            light.insert(VolumetricLight);
        } else {
            light.remove::<VolumetricLight>();
        }
        // Bevy 0.20 marches the lights that come first, but sorts those that
        // are to be marched last: beside a fill that isn't, the sun never is.
        // So the fill is too, with shadows of no cascade: it casts none, and
        // the march, finding it outside every cascade, takes no light from it.
        if matches!(role, ArenaLight::Fill) {
            light.insert(CascadeShadowConfig {
                bounds: Vec::new(),
                overlap_proportion: 0.0,
                minimum_distance: 0.1,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shafts_run_the_way_the_sunlight_goes_and_end_over_the_floor() {
        let way = sunlight();
        // From the south-west, and down.
        assert!(way.x > 0.5 && way.z < -0.2 && way.y < -0.2, "{way}");
        for shaft in NAVE.iter().chain(&OPEN) {
            let end = shaft.from + way * shaft.reach;
            assert!(end.y > -0.6, "{end} runs under the floor");
        }
        // The nave's stay between its walls.
        for shaft in &NAVE {
            assert!((shaft.from + way * shaft.reach).x < 5.4);
        }
    }

    #[test]
    fn the_marched_mist_lies_low_and_meets_itself() {
        let above = crate::hub::Look::get().haze.air_above;
        let at = |x, y, z| density(UVec3::new(x, y, z), above);
        let (mut thick, mut worst) = (0.0f32, 0.0f32);
        for x in 0..CELLS.x {
            for z in 0..CELLS.z {
                thick = thick.max(at(x, 1, z));
                // Over a fighter's head there is only the thin air.
                assert!(at(x, 10, z) < above + 0.02);
            }
        }
        for z in 0..CELLS.z {
            worst = worst.max((at(0, 1, z) - at(CELLS.x - 1, 1, z)).abs());
        }
        assert!(thick > 0.8, "{thick}");
        assert!(worst < 0.4, "{worst} from one side to the other");
    }

    #[test]
    fn the_sun_is_marched_beside_the_fill_and_neither_in_the_arena() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.insert_resource(Hub::standing());
        let mut light = |role| {
            let light = DirectionalLight {
                shadow_maps_enabled: matches!(role, ArenaLight::Key),
                ..default()
            };
            world.spawn((role, light)).id()
        };
        let (key, fill) = (light(ArenaLight::Key), light(ArenaLight::Fill));
        world.run_system_once(breathe).unwrap();
        // Bevy marches a light only if every one before it is marched too,
        // and which comes first is not ours to say.
        for light in [key, fill] {
            assert!(world.get::<VolumetricLight>(light).is_some());
            assert!(
                world
                    .get::<DirectionalLight>(light)
                    .unwrap()
                    .shadow_maps_enabled
            );
        }
        let cascades = |light| {
            world
                .get::<CascadeShadowConfig>(light)
                .unwrap()
                .bounds
                .len()
        };
        assert_eq!(cascades(fill), 0, "the fill draws no shadow map");
        assert!(cascades(key) > 0);

        world.insert_resource(Hub::default());
        world.run_system_once(breathe).unwrap();
        for light in [key, fill] {
            assert!(world.get::<VolumetricLight>(light).is_none());
        }
        assert!(
            !world
                .get::<DirectionalLight>(fill)
                .unwrap()
                .shadow_maps_enabled
        );
    }

    #[test]
    fn only_the_hub_has_mist() {
        let density = |fog: DistanceFog| match fog.falloff {
            FogFalloff::ExponentialSquared { density } => density,
            _ => panic!("squared"),
        };
        assert_eq!(density(mist(false)), 0.0);
        assert_eq!(mist(false).directional_light_color.alpha(), 0.0);
        // A duel across the court stays clear; the far crag does not.
        let hidden = |metres: f32| 1.0 - (-(density(mist(true)) * metres).powi(2)).exp();
        assert!(hidden(20.0) < 0.05, "{}", hidden(20.0));
        assert!(hidden(120.0) > 0.25, "{}", hidden(120.0));
    }

    #[test]
    fn a_scenes_fog_leaves_the_fight_clear_and_the_hub_its_own() {
        let scene = crate::arena_scene::Scene::of("drowned-cathedral");
        let density = |fog: DistanceFog| match fog.falloff {
            FogFalloff::ExponentialSquared { density } => density,
            _ => panic!("squared"),
        };
        let hidden = |metres: f32| 1.0 - (-(density(fog(false, scene)) * metres).powi(2)).exp();
        assert!((0.02..0.10).contains(&hidden(40.0)), "{}", hidden(40.0));
        assert!((0.3..0.5).contains(&hidden(120.0)), "{}", hidden(120.0));
        assert_eq!(density(fog(true, scene)), density(mist(true)));
        assert_eq!(density(fog(false, None)), 0.0);
    }

    #[test]
    fn the_air_is_marched_only_from_high_shadows_up() {
        let with = |shadows| {
            march(graphics::Settings {
                shadows,
                ..default()
            })
        };
        assert_eq!(with(graphics::Shadows::Medium), None);
        assert_eq!(with(graphics::Shadows::Off), None);
        let steps = crate::hub::Look::get().haze.steps;
        assert!(steps[0] <= steps[1]);
        assert_eq!(with(graphics::Shadows::Ultra), Some(steps[1]));
    }
}
