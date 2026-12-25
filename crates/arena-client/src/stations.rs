//! The hub's stations ([ADR 0193](../../../docs/decisions/0193-hub-stations.md)):
//! objects the player walks up to and uses, the mirror that changes their
//! appearance and the forge that makes infusions. `assets/hub/stations.json`
//! says where each stands, which way it faces and how far it reaches;
//! nothing here knows a place. This says which is near, faced or under the
//! cursor (`station` in the snapshot) and lights it; the page opens it.
//! Presentation only: no rule asks where a station is.
use std::sync::LazyLock;

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    world_serialization::WorldInstanceReady,
};

use crate::{Practice, appearance::Preview, hover, hub, outline::Outline, palette};

const STATIONS_JSON: &str = include_str!("../../../assets/hub/stations.json");

/// Half the angle a player faces a station within: a little to its side
/// still counts, turning away does not.
const FACING_HALF_ANGLE: f32 = 75.0;
/// The cursor names a station up to this far from the player (m).
const HOVER_REACH: f32 = 30.0;
/// How brightly a station one can use shows its own colours; its outline
/// says the rest.
const HIGHLIGHT: f32 = 0.2;
/// How lit one is that is pointed at out of reach.
const AFAR: f32 = 0.45;
/// How much of its own colours a station always shows, so black stone still
/// reads in the dusk.
const REST: f32 = 0.1;
/// The mirror's light, unflickering.
const MIRROR_LUMENS: f32 = 3_000.0;

/// One station of the file, placed.
#[derive(Clone, Debug)]
pub(crate) struct Station {
    pub id: String,
    pub model: hub::Model,
    pub transform: Transform,
    /// How far from its footprint's edge it can be used (m).
    pub reach: f32,
}

/// The stations of a stations file, in its order. The convention for
/// `facing` is `buildings.json`'s; one naming an unknown model is skipped
/// (a test rejects such a file).
fn read(json: &str) -> Vec<Station> {
    let file: serde_json::Value = serde_json::from_str(json).expect("stations.json is valid JSON");
    let number = |value: &serde_json::Value| value.as_f64().expect("a number") as f32;
    file["stations"]
        .as_array()
        .expect("stations.json has stations")
        .iter()
        .filter_map(|station| {
            let name = station["model"]
                .as_str()
                .expect("a station names its model");
            let Some(model) = hub::Model::from_id(name) else {
                warn!("Hub stations name an unknown model {name}; skipped");
                return None;
            };
            let turn = std::f32::consts::PI - number(&station["facing"]).to_radians();
            Some(Station {
                id: station["id"].as_str().expect("a station's id").to_owned(),
                model,
                transform: Transform::from_xyz(
                    number(&station["at"][0]),
                    0.0,
                    number(&station["at"][1]),
                )
                .with_rotation(Quat::from_rotation_y(turn)),
                reach: number(&station["reach"]),
            })
        })
        .collect()
}

static STATIONS: LazyLock<Vec<Station>> = LazyLock::new(|| read(STATIONS_JSON));

pub(crate) fn stations() -> &'static [Station] {
    &STATIONS
}

impl Station {
    /// Metres from `at` to the footprint's edge, 0 on it.
    fn distance(&self, at: Vec3) -> f32 {
        let local = self.transform.rotation.inverse() * (at - self.transform.translation);
        let half = self.model.size() / 2.0;
        Vec2::new(
            (local.x.abs() - half.x).max(0.0),
            (local.z.abs() - half.z).max(0.0),
        )
        .length()
    }

    /// Whether a player at `at` heading `yaw` looks towards its middle.
    fn faced(&self, at: Vec3, yaw: f32) -> bool {
        let to = (self.transform.translation - at).xz();
        let forward = (Quat::from_rotation_y(yaw) * Vec3::NEG_Z).xz();
        to.length() < 0.01 || to.normalize().dot(forward) >= FACING_HALF_ANGLE.to_radians().cos()
    }

    /// Its right side on the screen, above its middle, by `project`; none
    /// when part of it is behind the camera.
    fn side(&self, project: impl Fn(Vec3) -> Option<Vec2>) -> Option<Vec2> {
        // A little narrower than the plinth, like `hit`.
        let half = self.model.size() * 0.42;
        let mut right = f32::NEG_INFINITY;
        for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let corner = self.transform * Vec3::new(x * half.x, half.y * 1.4, z * half.z);
            right = right.max(project(corner)?.x);
        }
        let middle = self.transform * (Vec3::Y * half.y * 1.4);
        Some(Vec2::new(right, project(middle)?.y))
    }

    /// How far along `ray` its box begins, if the ray meets it.
    fn hit(&self, ray: Ray3d) -> Option<f32> {
        let turn = self.transform.rotation.inverse();
        let size = self.model.size();
        let local = Ray3d::new(
            turn * (ray.origin - self.transform.translation),
            Dir3::new(turn * *ray.direction).ok()?,
        );
        // Narrower than the plinth: empty air over its corners is no hit.
        let half = Vec3::new(size.x * 0.42, 0.0, size.z * 0.42);
        hover::box_hit(local, -half, half + Vec3::Y * size.y)
    }
}

/// The station under `ray` for a player at `at`, unless something the
/// camera cannot see through stands before it.
pub(crate) fn hovered(
    stations: &[Station],
    ray: Ray3d,
    at: Vec3,
    walls: &[[Vec3; 2]],
) -> Option<usize> {
    let wall = walls
        .iter()
        .filter_map(|[lo, hi]| hover::box_hit(ray, *lo, *hi))
        .fold(f32::INFINITY, f32::min);
    stations
        .iter()
        .enumerate()
        .filter(|(_, station)| station.distance(at) < HOVER_REACH)
        .filter_map(|(i, station)| Some((i, station.hit(ray)?)))
        .filter(|(_, distance)| *distance < wall)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The stations there are to use: none unless the hub stands. Other worlds
/// laid out like one (the Proving Ground, ADR 0194) have none.
fn standing(hub: &hub::Hub) -> &'static [Station] {
    if hub.active() { stations() } else { &[] }
}

/// The station a right click along `ray` means, however far it is.
pub(crate) fn clicked(hub: &hub::Hub, ray: Ray3d, at: Vec3) -> Option<&'static str> {
    let stations = standing(hub);
    Some(&stations[hovered(stations, ray, at, buildings_walls())?].id)
}

/// What stands between the camera and a station.
fn buildings_walls() -> &'static [[Vec3; 2]] {
    static WALLS: LazyLock<Vec<[Vec3; 2]>> = LazyLock::new(hub::building_walls);
    &WALLS
}

/// The stations about the player this frame, as indices of [`stations`].
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub(crate) struct Sensed {
    /// The one the interact key uses.
    pub near: Option<usize>,
    /// Every one in reach.
    pub within: Vec<usize>,
    pub hovered: Option<usize>,
}

/// Which stations a player at `at` heading `yaw` has about them. The
/// nearest one in reach that they face or point at is `near`.
fn sense(stations: &[Station], at: Vec3, yaw: f32, hovered: Option<usize>) -> Sensed {
    let within: Vec<usize> = (0..stations.len())
        .filter(|&i| stations[i].distance(at) <= stations[i].reach)
        .collect();
    let near = within
        .iter()
        .copied()
        .filter(|&i| hovered == Some(i) || stations[i].faced(at, yaw))
        .min_by(|&a, &b| {
            stations[a]
                .distance(at)
                .total_cmp(&stations[b].distance(at))
        });
    Sensed {
        near,
        within,
        hovered,
    }
}

impl Sensed {
    /// How lit the station `i` is.
    fn light(&self, i: usize) -> f32 {
        if self.near == Some(i) || (self.hovered == Some(i) && self.within.contains(&i)) {
            1.0
        } else if self.hovered == Some(i) {
            AFAR
        } else {
            0.0
        }
    }

    /// The snapshot's `station`, with where the near one's right side is on
    /// `camera`'s screen. A unit under the cursor hides the station behind it.
    pub(crate) fn json(
        &self,
        unit_hovered: bool,
        camera: Option<(&Camera, &GlobalTransform)>,
    ) -> String {
        let screen = self
            .near
            .zip(camera)
            .and_then(|(i, (camera, view))| {
                stations()[i].side(|corner| camera.world_to_viewport(view, corner).ok())
            })
            .map_or("null".to_owned(), |at| format!("[{:.1},{:.1}]", at.x, at.y));
        let name = |i: Option<usize>| {
            i.map_or("null".to_owned(), |i| format!(r#""{}""#, stations()[i].id))
        };
        let within: Vec<String> = self.within.iter().map(|&i| name(Some(i))).collect();
        format!(
            r#"{{"near":{},"within":[{}],"hovered":{},"screen":{screen}}}"#,
            name(self.near),
            within.join(","),
            name(self.hovered.filter(|_| !unit_hovered)),
        )
    }
}

fn update(
    mut sensed: ResMut<Sensed>,
    practice: Res<Practice>,
    hub: Res<hub::Hub>,
    cameras: Query<(&Camera, &GlobalTransform)>,
) {
    let stations = standing(&hub);
    let next = if !stations.is_empty() && !practice.arena.slots().is_empty() {
        let at = crate::fighter_world(&practice.arena.fighters()[0]);
        let under = crate::platform::read_hover().and_then(|cursor| {
            let (camera, view) = cameras.single().ok()?;
            let ray = camera.viewport_to_world(view, cursor).ok()?;
            hovered(stations, ray, at, buildings_walls())
        });
        sense(stations, at, practice.facing, under)
    } else {
        Sensed::default()
    };
    sensed.set_if_neq(next);
}

/// At the mirror the player turns their back to it while they change their
/// look, so the close-up has it for a backdrop, and turns to it again after.
fn turn_at_mirror(
    preview: Res<Preview>,
    sensed: Res<Sensed>,
    mut practice: ResMut<Practice>,
    mut before: Local<Option<f32>>,
) {
    if !preview.open {
        if let Some(facing) = before.take() {
            practice.facing = facing;
        }
        return;
    }
    if before.is_some() {
        return;
    }
    let Some(mirror) = sensed
        .within
        .iter()
        .map(|&i| &stations()[i])
        .find(|station| station.id == "mirror")
    else {
        return;
    };
    let away =
        (crate::fighter_world(&practice.arena.fighters()[0]) - mirror.transform.translation).xz();
    if away.length() > 0.01 {
        *before = Some(practice.facing);
        // A heading of 0 looks along -z.
        practice.facing = (-away.x).atan2(-away.y);
    }
}

/// `station_glow.wesl`'s numbers, colours linear.
#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct GlowUniform {
    /// The dark of it, and in w which it is: 0 the mirror's glass, 1 coals.
    deep: Vec4,
    light: Vec4,
    /// What the glass mirrors.
    sky: Vec4,
    /// x: how near the player is to using it, 0 to 1.
    state: Vec4,
}

/// A station's moving parts, by the end of their material's name in the
/// model: `-glass` (the mirror) and `-embers` (what is molten in the forge,
/// drawn a second time over its own stone, which it covers where it is hot).
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(bool)]
pub(crate) struct GlowMaterial {
    #[uniform(0)]
    look: GlowUniform,
    #[texture(1)]
    #[sampler(2)]
    colour: Option<Handle<Image>>,
    /// Drawn over the same faces in their own material.
    over: bool,
}

impl From<&GlowMaterial> for bool {
    fn from(material: &GlowMaterial) -> Self {
        material.over
    }
}

const SHADER: &str = "embedded://arena_client/station_glow.wesl";

impl Material for GlowMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.over {
            AlphaMode::Premultiplied
        } else {
            AlphaMode::Opaque
        }
    }

    /// The second drawing of the same faces lies just before the first.
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.bias.constant = 8;
        }
        Ok(())
    }
}

fn linear(swatch: palette::Swatch) -> Vec4 {
    palette::color(swatch).to_linear().to_vec4()
}

fn glass() -> GlowMaterial {
    GlowMaterial {
        look: GlowUniform {
            deep: (linear(palette::OBSIDIAN_1) * 0.6).with_w(0.0),
            light: linear(palette::ARCANE_4),
            sky: linear(palette::STONE_5),
            state: Vec4::ZERO,
        },
        colour: None,
        over: false,
    }
}

fn embers(colour: Option<Handle<Image>>) -> GlowMaterial {
    GlowMaterial {
        look: GlowUniform {
            deep: linear(palette::EMBER_2).with_w(1.0),
            light: linear(palette::GOLD_3),
            sky: linear(palette::EMBER_4),
            state: Vec4::ZERO,
        },
        colour,
        over: true,
    }
}

/// On a placed station: which it is, how lit, and what lights with it.
#[derive(Component)]
#[require(Outline)]
pub(crate) struct Lit {
    station: usize,
    level: f32,
    bodies: Vec<Handle<StandardMaterial>>,
    glows: Vec<Handle<GlowMaterial>>,
}

impl Lit {
    pub(crate) fn new(station: usize) -> Self {
        Self {
            station,
            level: 0.0,
            bodies: Vec::new(),
            glows: Vec::new(),
        }
    }
}

/// Gives a station's glass its own material as its model spawns and lays the
/// glow over its embers, and remembers its stone to light it.
#[allow(clippy::type_complexity)]
pub(crate) fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    mut lit: Query<&mut Lit>,
    children: Query<&Children>,
    parts: Query<(
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        &bevy::gltf::GltfMaterialName,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut glows: ResMut<Assets<GlowMaterial>>,
) {
    let Ok(mut lit) = lit.get_mut(ready.entity) else {
        return;
    };
    lit.bodies.clear();
    lit.glows.clear();
    let range = hub::draw_range(stations()[lit.station].model);
    for entity in children.iter_descendants(ready.entity) {
        let Ok((mesh, MeshMaterial3d(material), name)) = parts.get(entity) else {
            continue;
        };
        if name.ends_with("-glass") {
            let glow = glows.add(glass());
            lit.glows.push(glow.clone());
            commands
                .entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert(MeshMaterial3d(glow));
            // A cold light off the glass, onto the steps before it. No
            // shadow: WebGL2 keeps one light that casts any (ADR 0067).
            commands.entity(ready.entity).with_child((
                Name::new("Hub mirror light"),
                PointLight {
                    color: palette::color(palette::ARCANE_4),
                    intensity: MIRROR_LUMENS,
                    range: 6.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 1.8, 1.1),
            ));
            continue;
        }
        // Its own colours are the light it shows when near.
        let mut colour = None;
        if let Some(mut own) = materials.get_mut(material) {
            colour = own.base_color_texture.clone();
            own.emissive_texture = colour.clone();
            own.emissive = LinearRgba::WHITE * REST;
        }
        lit.bodies.push(material.clone());
        if name.ends_with("-embers") {
            let glow = glows.add(embers(colour));
            lit.glows.push(glow.clone());
            commands.entity(entity).with_child((
                Name::new("Hub embers"),
                mesh.clone(),
                MeshMaterial3d(glow),
                Transform::default(),
                range.clone(),
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
}

/// Lights each station by whether it can be used or is pointed at: its
/// outline, and with it its own colours.
fn light(
    sensed: Res<Sensed>,
    mut stations: Query<(&mut Lit, &mut Outline)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut glows: ResMut<Assets<GlowMaterial>>,
) {
    for (mut lit, mut outline) in &mut stations {
        let to = sensed.light(lit.station);
        if outline.wanted() != to {
            outline.light(to);
        }
        let level = outline.shown();
        if lit.level == level {
            continue;
        }
        lit.level = level;
        for body in &lit.bodies {
            if let Some(mut body) = materials.get_mut(body) {
                body.emissive = LinearRgba::WHITE * (REST + level * HIGHLIGHT);
            }
        }
        for glow in &lit.glows {
            if let Some(mut glow) = glows.get_mut(glow) {
                glow.look.state.x = level;
            }
        }
    }
}

pub(crate) struct StationsPlugin;

impl Plugin for StationsPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "station_glow.wesl");
        app.init_resource::<Sensed>()
            .add_plugins((
                MaterialPlugin::<GlowMaterial>::default(),
                crate::outline::OutlinePlugin,
            ))
            .add_systems(PreUpdate, turn_at_mirror.after(crate::read_controls))
            .add_systems(Update, (update, light).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One station of a real model at the origin, facing south (+z).
    fn one(at: [f32; 2], facing: f32) -> Vec<Station> {
        read(&format!(
            r#"{{"version":1,"stations":[{{"id":"forge","model":"soul-forge","at":[{},{}],"facing":{facing},"reach":2.0}}]}}"#,
            at[0], at[1]
        ))
    }

    #[test]
    fn the_file_places_the_mirror_and_the_forge() {
        let ids: Vec<_> = stations().iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["mirror", "forge"], "the page knows these two");
        for station in stations() {
            assert!((0.5..=4.0).contains(&station.reach), "{station:?}");
            // Someone can stand in reach of its front.
            let front = station.transform
                * Vec3::new(0.0, 0.0, station.model.size().z / 2.0 + station.reach / 2.0);
            assert!(
                arena_sim::hub::plaza().walkable(arena_sim::arena::Position {
                    x: (front.x * 1000.0) as i32,
                    z: (front.z * 1000.0) as i32,
                }),
                "nobody can stand before {station:?}"
            );
        }
    }

    #[test]
    fn reach_runs_from_the_edge_whichever_way_it_is_turned() {
        for (at, facing) in [
            ([0.0, 0.0], 180.0),
            ([12.0, -7.0], 90.0),
            ([3.0, 3.0], 215.0),
        ] {
            let stations = one(at, facing);
            let half = stations[0].model.size().z / 2.0;
            let stand = |metres: f32| stations[0].transform * Vec3::new(0.0, 0.0, half + metres);
            assert_eq!(sense(&stations, stand(1.9), 0.0, None).within, [0]);
            assert!(sense(&stations, stand(2.1), 0.0, None).within.is_empty());
        }
    }

    #[test]
    fn the_key_needs_the_player_to_face_or_point_at_it() {
        let stations = one([0.0, 0.0], 180.0);
        let before = Vec3::new(0.0, 0.0, stations[0].model.size().z / 2.0 + 1.0);
        // Heading 0 looks north (-z), at the station.
        assert_eq!(sense(&stations, before, 0.0, None).near, Some(0));
        assert_eq!(sense(&stations, before, 1.1, None).near, Some(0));
        let away = sense(&stations, before, std::f32::consts::PI, None);
        assert_eq!((away.near, away.within.as_slice()), (None, &[0][..]));
        assert_eq!(
            sense(&stations, before, std::f32::consts::PI, Some(0)).near,
            Some(0)
        );
        // Pointing at one out of reach names it and no more.
        let far = sense(&stations, Vec3::new(0.0, 0.0, 12.0), 0.0, Some(0));
        assert_eq!((far.near, far.hovered), (None, Some(0)));
    }

    #[test]
    fn the_cursor_finds_a_station_but_not_through_a_wall() {
        let stations = one([0.0, 0.0], 180.0);
        let ray = Ray3d::new(Vec3::new(0.0, 1.0, 10.0), Dir3::NEG_Z);
        let at = Vec3::new(0.0, 0.0, 5.0);
        assert_eq!(hovered(&stations, ray, at, &[]), Some(0));
        let wall = [Vec3::new(-5.0, 0.0, 6.0), Vec3::new(5.0, 4.0, 6.5)];
        assert_eq!(hovered(&stations, ray, at, &[wall]), None);
        let over = Ray3d::new(Vec3::new(0.0, 9.0, 10.0), Dir3::NEG_Z);
        assert_eq!(hovered(&stations, over, at, &[]), None);
        assert_eq!(
            hovered(&stations, ray, Vec3::new(0.0, 0.0, 60.0), &[]),
            None
        );
    }

    #[test]
    fn there_are_none_unless_the_hub_stands() {
        // Straight down on the forge: the same click in the hub and in the
        // Proving Ground, which has no hub.
        let forge = &stations()[1];
        let above = forge.transform.translation + Vec3::Y * 20.0;
        let ray = Ray3d::new(above, Dir3::NEG_Y);
        let click = |hub| clicked(&hub, ray, forge.transform.translation);
        assert_eq!(click(hub::Hub::standing()), Some("forge"));
        assert_eq!(click(hub::Hub::default()), None);

        // Nor is one sensed there, which the label, the outline and the key
        // go by.
        let mut app = App::new();
        app.init_resource::<Sensed>()
            .init_resource::<hub::Hub>()
            .insert_resource(Practice::default())
            .add_systems(Update, update);
        *app.world_mut().resource_mut::<Sensed>() = Sensed {
            near: Some(1),
            within: vec![1],
            hovered: Some(1),
        };
        app.update();
        assert_eq!(*app.world().resource::<Sensed>(), Sensed::default());
    }

    #[test]
    fn one_out_of_reach_lights_only_when_pointed_at_and_less() {
        let mut sensed = Sensed {
            near: Some(0),
            within: vec![0],
            hovered: Some(1),
        };
        assert_eq!([0, 1].map(|i| sensed.light(i)), [1.0, AFAR]);
        sensed.hovered = None;
        assert_eq!([0, 1].map(|i| sensed.light(i)), [1.0, 0.0]);
        // Behind the player, but under the cursor and in reach.
        sensed.near = None;
        assert_eq!(sensed.light(0), 0.0);
        sensed.hovered = Some(0);
        assert_eq!(sensed.light(0), 1.0);
    }

    #[test]
    fn its_label_stands_at_its_right_side_as_seen() {
        let stations = one([0.0, 0.0], 180.0);
        let size = stations[0].model.size();
        // Seen from the south, x runs to the right.
        let seen = |p: Vec3| Some(Vec2::new(p.x * 100.0, -p.y * 100.0));
        let side = stations[0].side(seen).expect("on the screen");
        assert!((side.x - size.x * 42.0).abs() < 0.1);
        assert!(side.y < -size.y * 50.0);
        // From the north it is the other side.
        let behind = |p: Vec3| Some(Vec2::new(-p.x * 100.0, -p.y * 100.0));
        assert!((stations[0].side(behind).unwrap().x - size.x * 42.0).abs() < 0.1);
        assert_eq!(
            stations[0].side(|p| (p.z < 0.0).then_some(Vec2::ZERO)),
            None
        );
    }

    #[test]
    fn the_snapshot_names_stations_and_a_unit_before_one_hides_it() {
        let sensed = Sensed {
            near: Some(1),
            within: vec![1],
            hovered: Some(0),
        };
        assert_eq!(
            sensed.json(false, None),
            r#"{"near":"forge","within":["forge"],"hovered":"mirror","screen":null}"#
        );
        assert_eq!(
            Sensed::default().json(false, None),
            r#"{"near":null,"within":[],"hovered":null,"screen":null}"#
        );
        assert!(sensed.json(true, None).contains(r#""hovered":null"#));
    }
}
