//! Rain in an arena map with a scene of its own, and how much of it the
//! player wants ([`Weather`]). One mesh of thin streaks, one draw, moved
//! entirely by `rain.wesl` round the camera without reading depth, so WebGPU
//! and WebGL2 show the same. Presentation only.
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{Front, Scene, flood::RainRings};
use crate::{ActiveMap, graphics::Weather, venue::VenueEntity};

/// Rooms with a roof the shader can keep dry: a map has two.
const ROOMS: usize = 2;
/// The stone round the floor and the rooms, where nothing is seen (m).
const WALL: f32 = 3.0;
/// Rain rings left with the weather reduced.
const FEWER_RINGS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct RainUniform {
    /// The streaks' colour, and how much of what is behind they cover.
    colour: Vec4,
    /// The fog's colour and density.
    fog: Vec4,
    /// How near the eye they come (m), 1 with the weather reduced, and half
    /// the floor with its walls, x and z (m).
    place: Vec4,
    /// The rooms' roof (m).
    roof: Vec4,
    /// Each room's min x, min z, max x and max z (m).
    rooms: [Vec4; ROOMS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct RainMaterial {
    #[uniform(0)]
    look: RainUniform,
}

const SHADER: &str = "embedded://arena_client/arena_scene/rain.wesl";

impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// After the water (`water.rs`) and before every other see-through
    /// thing: spells lie over the rain.
    fn depth_bias(&self) -> f32 {
        -1.0e4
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

/// The rain that falls now.
#[derive(Component)]
struct Rainfall;

pub(crate) struct RainPlugin;

impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "rain.wesl");
        app.add_plugins(MaterialPlugin::<RainMaterial>::default())
            .init_resource::<Weather>()
            .add_systems(Update, (read_setting, fall).chain());
    }
}

fn read_setting(front: Res<Front>, mut weather: ResMut<Weather>) {
    if front.0.is_some() {
        weather.set_if_neq(crate::platform::read_weather());
    }
}

/// Starts, changes and ends the rain with the scene in front and the setting.
#[allow(clippy::too_many_arguments)]
fn fall(
    mut commands: Commands,
    front: Res<Front>,
    weather: Res<Weather>,
    map: Res<ActiveMap>,
    old: Query<Entity, With<Rainfall>>,
    mut rings: ResMut<RainRings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RainMaterial>>,
    mut drawn: Local<Option<(u32, RainUniform)>>,
) {
    rings.set_if_neq(RainRings(match *weather {
        Weather::Full => 1.0,
        Weather::Reduced => FEWER_RINGS,
    }));
    let now = front.0.and_then(|scene| look(scene, &map.0, *weather));
    // A rebuilt venue takes the rain with it: then it starts again.
    if *drawn == now && old.is_empty() == now.is_none() {
        return;
    }
    for entity in &old {
        commands.entity(entity).try_despawn();
    }
    if let Some((streaks, look)) = now {
        commands.spawn((
            Name::new("Arena rain"),
            Rainfall,
            VenueEntity,
            Mesh3d(meshes.add(streak_mesh(streaks))),
            MeshMaterial3d(materials.add(RainMaterial { look })),
            Transform::default(),
            NotShadowCaster,
            // The shader puts it round the camera.
            NoFrustumCulling,
        ));
    }
    *drawn = now;
}

/// How many streaks fall on `map`, and what the shader is told of them;
/// nothing in a scene without rain.
fn look(scene: &Scene, map: &arena_map::MapFile, weather: Weather) -> Option<(u32, RainUniform)> {
    let rain = scene.rain?;
    let metres = |units: i32| units as f32 / 1000.0;
    let layout = &map.layout;
    // A room that is not there holds nothing.
    let mut rooms = [Vec4::new(1.0, 1.0, -1.0, -1.0); ROOMS];
    for (dry, room) in rooms.iter_mut().zip(&layout.rooms) {
        let rect = layout.room_rect(room);
        let (min, max) = (rect.min, rect.max);
        *dry = Vec4::new(metres(min.x), metres(min.z), metres(max.x), metres(max.z));
    }
    let roof = map.rooms.iter().map(|room| room.ceiling);
    let reduced = weather == Weather::Reduced;
    let streaks = if reduced { rain.outside } else { rain.streaks };
    // Lit by the sky, whose colour the key light has.
    let colour = Vec3::from(scene.light.key_color);
    let uniform = RainUniform {
        colour: colour.extend(rain.opacity),
        fog: Vec3::from(scene.fog.color).extend(scene.fog.density),
        place: Vec4::new(
            rain.near,
            f32::from(u8::from(reduced)),
            metres(layout.half_x) + WALL,
            metres(layout.half_z) + WALL,
        ),
        roof: Vec4::splat(roof.fold(0.0, f32::max)),
        rooms,
    };
    Some((streaks, uniform))
}

/// A quad a streak: its number, and which corner (across -1 to 1, along 0 at
/// its head to 1 at its tail). The shader does the rest.
fn streak_mesh(streaks: u32) -> Mesh {
    const CORNERS: [[f32; 2]; 4] = [[-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [1.0, 1.0]];
    let numbers: Vec<[f32; 3]> = (0..streaks)
        .flat_map(|streak| [[streak as f32, 0.0, 0.0]; 4])
        .collect();
    let corners: Vec<[f32; 2]> = (0..streaks).flat_map(|_| CORNERS).collect();
    let indices = (0..streaks)
        .flat_map(|quad| [0, 1, 2, 1, 3, 2].map(|at| 4 * quad + at))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, numbers)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices))
}

/// The rain without the page's setting or a renderer, for tests.
#[cfg(test)]
pub(super) fn dry_run(app: &mut App) {
    app.init_asset::<RainMaterial>()
        .init_resource::<Weather>()
        .init_resource::<RainRings>()
        .add_systems(Update, fall);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cathedral() -> (&'static Scene, &'static arena_map::BuiltIn) {
        let id = "drowned-cathedral";
        (Scene::of(id).unwrap(), arena_map::built_in(id).unwrap())
    }

    #[test]
    fn the_mesh_is_a_quad_a_streak() {
        let mesh = streak_mesh(1200);
        assert_eq!(mesh.count_vertices(), 4800);
        assert_eq!(mesh.indices().unwrap().len(), 7200);
    }

    #[test]
    fn both_start_rooms_are_dry() {
        let (scene, map) = cathedral();
        let (_, look) = look(scene, &map.map, Weather::Full).unwrap();
        assert_eq!(map.map.layout.rooms.len(), ROOMS);
        assert_eq!(look.rooms[0], Vec4::new(-26.0, 32.0, -16.0, 43.0));
        assert_eq!(look.rooms[1], Vec4::new(16.0, -43.0, 26.0, -32.0));
        assert_eq!(look.roof.x, 7.0);
        for spawn in (0..2).flat_map(|team| map.map.layout.spawns(team)) {
            let at = crate::world(spawn);
            let dry = look
                .rooms
                .iter()
                .any(|room| (room.x..=room.z).contains(&at.x) && (room.y..=room.w).contains(&at.z));
            assert!(dry, "{at}");
        }
    }

    #[test]
    fn reduced_weather_changes_only_how_much_falls_and_where() {
        let (scene, map) = cathedral();
        let (many, full) = look(scene, &map.map, Weather::Full).unwrap();
        let (few, mut reduced) = look(scene, &map.map, Weather::Reduced).unwrap();
        let rain = scene.rain.unwrap();
        assert_eq!((many, few), (rain.streaks, rain.outside));
        assert_eq!((full.place.y, reduced.place.y), (0.0, 1.0));
        reduced.place.y = 0.0;
        assert_eq!(full, reduced);
    }

    #[test]
    fn rain_falls_while_a_scene_is_in_front() {
        let (scene, map) = cathedral();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_resource::<Front>()
            .insert_resource(ActiveMap::built_in(map));
        dry_run(&mut app);
        let falling = |app: &mut App| {
            app.update();
            let mut rain = app.world_mut().query_filtered::<Entity, With<Rainfall>>();
            let all: Vec<_> = rain.iter(app.world()).collect();
            assert!(all.len() < 2);
            all.first().copied()
        };
        assert_eq!(falling(&mut app), None);
        app.insert_resource(Front(Some(scene)));
        let first = falling(&mut app);
        assert!(first.is_some());
        assert_eq!(falling(&mut app), first, "it stays as it is");
        app.insert_resource(Weather::Reduced);
        let fewer = falling(&mut app);
        assert!(fewer.is_some() && fewer != first);
        assert_eq!(app.world().resource::<RainRings>().0, FEWER_RINGS);
        // The venue is rebuilt.
        app.world_mut().despawn(fewer.unwrap());
        assert!(falling(&mut app).is_some());
        let mut dry = scene.clone();
        dry.rain = None;
        app.insert_resource(Front(Some(Box::leak(Box::new(dry)))));
        assert_eq!(falling(&mut app), None, "a scene without rain");
        app.insert_resource(Front(Some(scene)));
        assert!(falling(&mut app).is_some());
        app.insert_resource(Front(None));
        assert_eq!(falling(&mut app), None);
    }
}
