//! Hub worlds in the renderer ([ADR 0057](../../../docs/decisions/0057-hub-on-the-world-server.md)):
//! a hub is a network session like a match (the fighters, HUD, targeting
//! and casting all come from `network` and the match's own systems); this
//! module only swaps the venue. While the session is in a hub world, the
//! arena's venue gives way to the plaza, whose floor, fountain, planters and
//! enclosing walls are the camera's only obstacles.
//!
//! The plaza is dressed as a walled town square at the foot of the arena
//! (the hub art plan, phase 1): painted floor tiles, a mosaic ring, the
//! fountain, the arena gate set into a colosseum ring to the north, the town
//! gate to the south, and city walls with corner towers. Every solid piece
//! except the fountain stands outside the rules' 80 m square, so nothing the
//! rules let a body reach looks solid (art rule 7). Models are built offline
//! by `scripts/hub/build_hub_models.py`; their sizes come from its manifest.

use std::f32::consts::FRAC_PI_2;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use arena_sim::hub as rules;

/// Whether the plaza stands in for the venue.
#[derive(Resource, Default)]
pub struct Hub {
    active: bool,
    /// Shows the plaza without a hub session, for offscreen stills.
    preview: bool,
}

impl Hub {
    pub fn active(&self) -> bool {
        self.active
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn previewing() -> Self {
        Self {
            active: false,
            preview: true,
        }
    }
}

#[derive(Component)]
pub struct Plaza;
/// The plaza's camera obstacles: the only ones the boom meets in the hub.
#[derive(Component)]
pub struct PlazaObstacle;

pub const FLAGSTONE_PATH: &str = "hub/textures/flagstone.jpg";
pub const COBBLE_PATH: &str = "hub/textures/cobble.jpg";
pub const SAND_PATH: &str = "hub/textures/sand.jpg";
pub const CURB_PATH: &str = "hub/textures/curb.jpg";
pub const MOSAIC_PATH: &str = "hub/textures/mosaic.jpg";

/// Metres covered by one repeat of each floor tile.
const FLAGSTONE_TILE: f32 = 5.0;
const COBBLE_TILE: f32 = 3.0;
const SAND_TILE: f32 = 6.0;
/// The kerb strip: its width, and the length one repeat of the 2048 × 96
/// texture covers at that width.
const CURB_WIDTH: f32 = 0.35;
const CURB_TILE: f32 = CURB_WIDTH * 2048.0 / 96.0;
/// The mosaic disc around the fountain, and how far out in its image the
/// painted circle reaches (measured: 0.965 of the half-width).
const MOSAIC_RADIUS: f32 = 10.0;
const MOSAIC_UV_RADIUS: f32 = 0.5 * 0.965;
/// Floor layers sit a little above each other so they never fight for depth.
const AVENUE_Y: f32 = 0.01;
const CURB_Y: f32 = 0.02;
const MOSAIC_Y: f32 = 0.03;
/// The two cobble avenues are 8 m wide; the sand yard holds the training posts.
const AVENUE_HALF: f32 = 4.0;
const YARD_MIN: Vec2 = Vec2::new(-14.0, -31.0);
const YARD_MAX: Vec2 = Vec2::new(14.0, -18.0);
/// The paving (flagstones, avenues and their kerbs) runs this far past the
/// walkable edge, under the walls and gates, so no grass shows at their feet.
const PAVED_BEYOND: f32 = 6.0;
/// The grass around the town and the road out of the town gate reach this
/// far from the fountain, a little below the plaza's floor.
const OUTSIDE: f32 = 250.0;
const OUTSIDE_Y: f32 = -0.02;
const GRASS_TILE: f32 = 6.0;
/// Placeholder planters on the rules' four columns until the trees (phase 3).
const PLANTER_HEIGHT: f32 = 0.55;

/// The models' finished sizes (`[across, up, depth]` in metres), written by
/// the build script.
const MODELS_JSON: &str = include_str!("../../../assets/hub/models/models.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Model {
    Fountain,
    ArenaGate,
    ColosseumBay,
    TownGate,
    CityWall,
    WallTower,
}

impl Model {
    const ALL: [Model; 6] = [
        Model::Fountain,
        Model::ArenaGate,
        Model::ColosseumBay,
        Model::TownGate,
        Model::CityWall,
        Model::WallTower,
    ];

    fn from_id(id: &str) -> Option<Model> {
        Model::ALL.into_iter().find(|model| model.id() == id)
    }

    fn id(self) -> &'static str {
        match self {
            Model::Fountain => "fountain",
            Model::ArenaGate => "arena-gate",
            Model::ColosseumBay => "colosseum-bay",
            Model::TownGate => "town-gate",
            Model::CityWall => "city-wall",
            Model::WallTower => "wall-tower",
        }
    }
}

/// Each model's size from the manifest, in `Model::ALL` order.
fn model_sizes() -> [Vec3; 6] {
    let manifest: serde_json::Value =
        serde_json::from_str(MODELS_JSON).expect("hub models.json is valid JSON");
    Model::ALL.map(|model| {
        let size = &manifest[model.id()]["size"];
        Vec3::new(
            size[0].as_f64().expect("size across") as f32,
            size[1].as_f64().expect("size up") as f32,
            size[2].as_f64().expect("size depth") as f32,
        )
    })
}

/// Where every model stands: `assets/hub/layout.json`, arranged by hand in
/// Blender (`scripts/hub/hub_layout_blender.py`) and checked by the tests
/// below. Bevy axes: x east, y up, z south; rotations as `[x, y, z, w]`.
const LAYOUT_JSON: &str = include_str!("../../../assets/hub/layout.json");

/// The placed pieces. A piece naming a model this build does not know is
/// skipped (a test rejects such a file).
pub(crate) fn layout() -> Vec<(Model, Transform)> {
    let file: serde_json::Value =
        serde_json::from_str(LAYOUT_JSON).expect("hub layout.json is valid JSON");
    let numbers = |value: &serde_json::Value, count: usize| -> Vec<f32> {
        let list = value.as_array().expect("an array of numbers");
        assert_eq!(list.len(), count, "{value}");
        list.iter()
            .map(|n| n.as_f64().expect("a number") as f32)
            .collect()
    };
    file["pieces"]
        .as_array()
        .expect("hub layout.json has pieces")
        .iter()
        .filter_map(|piece| {
            let id = piece["model"].as_str().expect("a piece names its model");
            let Some(model) = Model::from_id(id) else {
                warn!("Hub layout names an unknown model {id}; skipped");
                return None;
            };
            let t = numbers(&piece["translation"], 3);
            let r = numbers(&piece["rotation"], 4);
            let s = numbers(&piece["scale"], 3);
            Some((
                model,
                Transform::from_xyz(t[0], t[1], t[2])
                    .with_rotation(Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize())
                    .with_scale(Vec3::new(s[0], s[1], s[2])),
            ))
        })
        .collect()
}

/// The hub's procedural scenery (`assets/hub/scenery.json`): its walls,
/// corner towers and town gate, built by `scenery.rs` from a few numbers
/// each ([ADR 0066](../../../docs/decisions/0066-procedural-scenery.md)).
const SCENERY_JSON: &str = include_str!("../../../assets/hub/scenery.json");

pub(crate) fn scenery() -> crate::scenery::Scenery {
    crate::scenery::Scenery::parse(SCENERY_JSON).expect("hub scenery.json is valid")
}

/// The models to place: the layout's, less those the scenery stands in for.
pub(crate) fn placed_models() -> Vec<(Model, Transform)> {
    let replaced = scenery().replaces;
    layout()
        .into_iter()
        .filter(|(model, _)| !replaced.iter().any(|id| id == model.id()))
        .collect()
}

/// The plaza's materials and models, loaded once at startup so entering a
/// hub world spawns them at once.
#[derive(Resource)]
pub(crate) struct HubAssets {
    flagstone: Handle<StandardMaterial>,
    cobble: Handle<StandardMaterial>,
    sand: Handle<StandardMaterial>,
    curb: Handle<StandardMaterial>,
    mosaic: Handle<StandardMaterial>,
    grass: Handle<StandardMaterial>,
    models: Vec<Handle<WorldAsset>>,
    sizes: [Vec3; 6],
    /// The procedural scenery, one mesh per surface, built at startup.
    scenery: Vec<(
        crate::scenery::Surface,
        Handle<Mesh>,
        Handle<StandardMaterial>,
    )>,
}

impl HubAssets {
    pub(crate) fn new(
        server: &AssetServer,
        materials: &mut Assets<StandardMaterial>,
        meshes: &mut Assets<Mesh>,
    ) -> Self {
        let scenery = scenery()
            .build()
            .into_parts()
            .into_iter()
            .filter(|(_, part)| !part.is_empty())
            .map(|(surface, part)| {
                (
                    surface,
                    meshes.add(part.build()),
                    materials.add(surface.material()),
                )
            })
            .collect();
        // White leaves the painted tiles untinted; `attach_arena_textures`
        // adds each texture once it has loaded.
        let mut painted = || {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.9,
                ..default()
            })
        };
        Self {
            flagstone: painted(),
            cobble: painted(),
            sand: painted(),
            curb: painted(),
            mosaic: painted(),
            grass: painted(),
            models: Model::ALL
                .iter()
                .map(|model| {
                    server.load(
                        GltfAssetLabel::Scene(0)
                            .from_asset(format!("hub/models/{}.glb", model.id())),
                    )
                })
                .collect(),
            sizes: model_sizes(),
            scenery,
        }
    }

    /// The scenery's colour (`normal == false`) or normal map textures and
    /// the materials that wear them.
    fn scenery_textures(&self, normal: bool) -> Vec<(&'static str, Vec<Handle<StandardMaterial>>)> {
        self.scenery
            .iter()
            .filter_map(|(surface, _, material)| {
                let (colour, normals) = surface.texture_paths()?;
                Some((
                    if normal { normals } else { colour },
                    vec![material.clone()],
                ))
            })
            .collect()
    }

    /// Materials grouped by normal map, for `textures::ArenaTextures`.
    pub(crate) fn normal_sets(&self) -> Vec<(&'static str, Vec<Handle<StandardMaterial>>)> {
        self.scenery_textures(true)
    }

    /// Materials grouped by texture, for `textures::ArenaTextures`.
    pub(crate) fn texture_sets(&self) -> Vec<(&'static str, Vec<Handle<StandardMaterial>>)> {
        let mut sets = vec![
            (FLAGSTONE_PATH, vec![self.flagstone.clone()]),
            (COBBLE_PATH, vec![self.cobble.clone()]),
            (SAND_PATH, vec![self.sand.clone()]),
            (CURB_PATH, vec![self.curb.clone()]),
            (MOSAIC_PATH, vec![self.mosaic.clone()]),
            (crate::textures::GRASS_PATH, vec![self.grass.clone()]),
        ];
        sets.extend(self.scenery_textures(false));
        sets
    }

    fn model(&self, model: Model) -> Handle<WorldAsset> {
        self.models[model as usize].clone()
    }
}

/// Shows the plaza while the network session is in a hub world, and the
/// arena's venue otherwise; a venue rebuilt meanwhile (an edited map) stays
/// hidden in the hub.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn venue(
    mut commands: Commands,
    mut hub: ResMut<Hub>,
    net: Option<Res<crate::Net>>,
    assets: Option<Res<HubAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut venue: Query<&mut Visibility, With<crate::venue::VenueEntity>>,
    rebuilt: Query<(), Added<crate::venue::VenueEntity>>,
    plaza: Query<Entity, With<Plaza>>,
    mut orbit: Option<ResMut<crate::Orbit>>,
) {
    let in_world = hub.preview
        || net
            .as_ref()
            .and_then(|net| net.session.as_ref())
            .is_some_and(crate::network::Session::is_hub);
    if in_world == hub.active {
        if hub.active && !rebuilt.is_empty() {
            for mut visibility in &mut venue {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    }
    let Some(assets) = assets else {
        return;
    };
    hub.active = in_world;
    for mut visibility in &mut venue {
        *visibility = if in_world {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    if in_world {
        spawn_plaza(&mut commands, &mut meshes, &assets);
    } else {
        for entity in &plaza {
            commands.entity(entity).despawn();
        }
    }
    // The boom starts afresh where the player now stands.
    if let Some(orbit) = orbit.as_mut() {
        orbit.eye = None;
    }
}

/// A rules position (millimetres) as a world point on the floor.
pub fn world(at: arena_sim::arena::Position) -> Vec3 {
    Vec3::new(at.x as f32 / 1000.0, 0.0, at.z as f32 / 1000.0)
}

/// The walkable square's edge, in metres.
fn edge() -> f32 {
    rules::PLAZA_HALF as f32 / 1000.0
}

/// A flat rectangle at height `y` facing up, with UVs following world
/// position so neighbouring floors continue one pattern.
fn floor_quad(min: Vec2, max: Vec2, y: f32, tile: f32) -> Mesh {
    let corners = [
        Vec2::new(min.x, max.y),
        Vec2::new(max.x, max.y),
        Vec2::new(max.x, min.y),
        Vec2::new(min.x, min.y),
    ];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners.map(|c| [c.x, y, c.y]).to_vec(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        corners.map(|c| (c / tile).to_array()).to_vec(),
    )
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

/// A kerb strip from `from` to `to` (on the floor plane), `CURB_WIDTH` wide,
/// its texture running along it.
fn curb(from: Vec2, to: Vec2) -> Mesh {
    let along = to - from;
    let side = along.perp().normalize() * CURB_WIDTH / 2.0;
    let length = along.length() / CURB_TILE;
    let corners = [from - side, to - side, to + side, from + side];
    let uvs = [[0.0, 0.0], [length, 0.0], [length, 1.0], [0.0, 1.0]];
    // Wind the triangles counter-clockwise seen from above (normal +Y).
    let up = (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]) < 0.0;
    let indices = if up {
        vec![0, 1, 2, 0, 2, 3]
    } else {
        vec![0, 2, 1, 0, 3, 2]
    };
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners.map(|c| [c.x, CURB_Y, c.y]).to_vec(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs.to_vec())
    .with_inserted_indices(Indices::U32(indices))
}

/// The mosaic disc, its image's painted circle stretched to its edge, north
/// (−Z) at the top of the image.
fn mosaic_disc() -> Mesh {
    const SEGMENTS: u32 = 96;
    let mut positions = vec![[0.0, MOSAIC_Y, 0.0]];
    let mut uvs = vec![[0.5, 0.5]];
    for i in 0..SEGMENTS {
        let angle = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        positions.push([MOSAIC_RADIUS * cos, MOSAIC_Y, MOSAIC_RADIUS * sin]);
        uvs.push([0.5 + MOSAIC_UV_RADIUS * cos, 0.5 + MOSAIC_UV_RADIUS * sin]);
    }
    // Rim points run from +X towards +Z, which is clockwise seen from
    // above, so each fan triangle is (centre, next, this) to face up.
    let indices = (0..SEGMENTS)
        .flat_map(|i| [0, (i + 1) % SEGMENTS + 1, i + 1])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; SEGMENTS as usize + 1],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

fn spawn_plaza(commands: &mut Commands, meshes: &mut Assets<Mesh>, assets: &HubAssets) {
    let e = edge();
    let mut floor = |mesh: Mesh, material: &Handle<StandardMaterial>| {
        commands.spawn((
            Plaza,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
        ));
    };
    let paved = e + PAVED_BEYOND;
    floor(
        floor_quad(Vec2::splat(-paved), Vec2::splat(paved), 0.0, FLAGSTONE_TILE),
        &assets.flagstone,
    );
    // Beyond the walls: grass to the horizon, and the road to town seen
    // through the open town gate. Both sit just below the plaza's floor.
    floor(
        floor_quad(
            Vec2::splat(-OUTSIDE),
            Vec2::splat(OUTSIDE),
            OUTSIDE_Y,
            GRASS_TILE,
        ),
        &assets.grass,
    );
    floor(
        floor_quad(
            Vec2::new(-AVENUE_HALF, paved),
            Vec2::new(AVENUE_HALF, OUTSIDE),
            OUTSIDE_Y / 2.0,
            COBBLE_TILE,
        ),
        &assets.cobble,
    );
    // The north–south avenue stops at the training yard; the east–west one
    // runs side to side. Both pass under the mosaic in the middle.
    let avenues = [
        (
            Vec2::new(-AVENUE_HALF, -paved),
            Vec2::new(AVENUE_HALF, YARD_MIN.y),
        ),
        (
            Vec2::new(-AVENUE_HALF, YARD_MAX.y),
            Vec2::new(AVENUE_HALF, paved),
        ),
        (
            Vec2::new(-paved, -AVENUE_HALF),
            Vec2::new(paved, AVENUE_HALF),
        ),
    ];
    for (min, max) in avenues {
        floor(floor_quad(min, max, AVENUE_Y, COBBLE_TILE), &assets.cobble);
    }
    floor(
        floor_quad(YARD_MIN, YARD_MAX, AVENUE_Y, SAND_TILE),
        &assets.sand,
    );
    // Kerbs along every edge where cobble or sand meets flagstone (under the
    // mosaic they are hidden, so the lines may cross there).
    let a = AVENUE_HALF;
    let kerbs = [
        (Vec2::new(-a, -paved), Vec2::new(-a, YARD_MIN.y)),
        (Vec2::new(a, -paved), Vec2::new(a, YARD_MIN.y)),
        (Vec2::new(-a, YARD_MAX.y), Vec2::new(-a, paved)),
        (Vec2::new(a, YARD_MAX.y), Vec2::new(a, paved)),
        (Vec2::new(-paved, -a), Vec2::new(paved, -a)),
        (Vec2::new(-paved, a), Vec2::new(paved, a)),
        (YARD_MIN, Vec2::new(YARD_MAX.x, YARD_MIN.y)),
        (Vec2::new(YARD_MIN.x, YARD_MAX.y), YARD_MAX),
        (YARD_MIN, Vec2::new(YARD_MIN.x, YARD_MAX.y)),
        (Vec2::new(YARD_MAX.x, YARD_MIN.y), YARD_MAX),
    ];
    for (from, to) in kerbs {
        floor(curb(from, to), &assets.curb);
    }
    floor(mosaic_disc(), &assets.mosaic);

    for (model, transform) in placed_models() {
        commands.spawn((
            Plaza,
            Name::new(format!("Hub {}", model.id())),
            WorldAssetRoot(assets.model(model)),
            transform,
        ));
    }
    for (surface, mesh, material) in &assets.scenery {
        commands.spawn((
            Plaza,
            Name::new(format!("Hub scenery {surface:?}")),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
        ));
    }

    // Camera obstacles: the floor, the fountain and planters, and enclosing
    // blocks just outside each edge, so the boom never enters a wall.
    let (transform, obstacle) = crate::camera::solid_floor(
        Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(2.0 * e, 1.0, 2.0 * e)),
    );
    commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    let fountain = assets.sizes[Model::Fountain as usize];
    let (transform, obstacle) = crate::camera::solid_pillar(
        Transform::from_xyz(0.0, fountain.y / 2.0, 0.0).with_scale(fountain),
    );
    commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    let thick = 20.0;
    let height = 30.0;
    for (at, scale) in [
        (
            Vec3::new(0.0, height / 2.0, -e - thick / 2.0),
            Vec3::new(2.0 * e + 2.0 * thick, height, thick),
        ),
        (
            Vec3::new(0.0, height / 2.0, e + thick / 2.0),
            Vec3::new(2.0 * e + 2.0 * thick, height, thick),
        ),
        (
            Vec3::new(-e - thick / 2.0, height / 2.0, 0.0),
            Vec3::new(thick, height, 2.0 * e),
        ),
        (
            Vec3::new(e + thick / 2.0, height / 2.0, 0.0),
            Vec3::new(thick, height, 2.0 * e),
        ),
    ] {
        let (transform, obstacle) =
            crate::camera::solid_wall(Transform::from_translation(at).with_scale(scale));
        commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    }

    // Placeholder planters on the rules' columns (the fountain is column 0):
    // kerb stone round the side, grass on top, until the trees are made.
    for column in &rules::COLUMNS[1..] {
        let radius = column.radius as f32 / 1000.0;
        let centre = world(column.center) + Vec3::Y * PLANTER_HEIGHT / 2.0;
        commands.spawn((
            Plaza,
            Mesh3d(meshes.add(Cylinder::new(radius, PLANTER_HEIGHT))),
            MeshMaterial3d(assets.curb.clone()),
            Transform::from_translation(centre),
        ));
        commands.spawn((
            Plaza,
            Mesh3d(meshes.add(Circle::new(radius * 0.92).mesh().resolution(48))),
            MeshMaterial3d(assets.grass.clone()),
            Transform::from_translation(centre + Vec3::Y * (PLANTER_HEIGHT / 2.0 + 0.005))
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        ));
        let (transform, obstacle) =
            crate::camera::solid_pillar(Transform::from_translation(centre).with_scale(Vec3::new(
                2.0 * radius,
                PLANTER_HEIGHT,
                2.0 * radius,
            )));
        commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far bodies reach: their centres stop a radius short of the
    /// edge, so their surfaces reach the edge itself.
    fn walkable() -> f32 {
        edge() - 0.001
    }

    /// The four floor corners of a placed model's box.
    fn footprint(model: Model, transform: &Transform, sizes: &[Vec3; 6]) -> [Vec2; 4] {
        let half = sizes[model as usize] / 2.0;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| {
            let p = transform.transform_point(Vec3::new(x * half.x, 0.0, z * half.z));
            Vec2::new(p.x, p.z)
        })
    }

    /// Whether a convex quad overlaps the square |x|, |z| ≤ `half`
    /// (separating axes: the square's two and the quad's edge normals).
    fn overlaps_square(quad: &[Vec2; 4], half: f32) -> bool {
        let square = [
            Vec2::new(-half, -half),
            Vec2::new(half, -half),
            Vec2::new(half, half),
            Vec2::new(-half, half),
        ];
        let mut axes = vec![Vec2::X, Vec2::Y];
        for i in 0..4 {
            axes.push((quad[(i + 1) % 4] - quad[i]).perp());
        }
        axes.iter().all(|axis| {
            let span = |points: &[Vec2; 4]| {
                points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    let d = p.dot(*axis);
                    (lo.min(d), hi.max(d))
                })
            };
            let (a, b) = (span(quad), span(&square));
            a.0 < b.1 && b.0 < a.1
        })
    }

    #[test]
    fn the_manifest_has_every_model_at_a_plausible_size() {
        let sizes = model_sizes();
        for (model, size) in Model::ALL.iter().zip(sizes) {
            assert!(
                size.min_element() > 1.0 && size.max_element() < 40.0,
                "{model:?}: {size}"
            );
        }
    }

    #[test]
    fn nothing_solid_but_the_fountain_reaches_where_bodies_walk() {
        let sizes = model_sizes();
        for (model, transform) in layout() {
            if model == Model::Fountain {
                continue;
            }
            let quad = footprint(model, &transform, &sizes);
            assert!(
                !overlaps_square(&quad, walkable()),
                "{model:?} at {} reaches the walkable square: {quad:?}",
                transform.translation
            );
        }
    }

    #[test]
    fn scenery_stands_outside_where_bodies_walk_and_replaces_known_models() {
        use crate::scenery::Footprint;
        let scenery = scenery();
        assert!(!scenery.pieces.is_empty());
        for piece in &scenery.pieces {
            let reaches = match piece.footprint() {
                Footprint::Quad(quad) => overlaps_square(&quad, walkable()),
                Footprint::Circle { centre, radius } => {
                    let nearest = centre.clamp(Vec2::splat(-walkable()), Vec2::splat(walkable()));
                    centre.distance(nearest) < radius
                }
            };
            assert!(!reaches, "{piece:?} reaches the walkable square");
        }
        for id in &scenery.replaces {
            assert!(Model::from_id(id).is_some(), "unknown model {id}");
        }
        // The fountain, the arena gate and the colosseum stay as models.
        let kept: Vec<Model> = placed_models()
            .into_iter()
            .map(|(model, _)| model)
            .collect();
        for model in [Model::Fountain, Model::ArenaGate, Model::ColosseumBay] {
            assert!(kept.contains(&model), "{model:?}");
        }
        for model in [Model::CityWall, Model::WallTower, Model::TownGate] {
            assert!(!kept.contains(&model), "{model:?} is built as scenery");
        }
    }

    #[test]
    fn the_scenery_is_one_mesh_a_surface_within_a_triangle_budget() {
        let parts = scenery().build().into_parts();
        let triangles: usize = parts.iter().map(|(_, part)| part.triangle_count()).sum();
        assert!((20_000..260_000).contains(&triangles), "{triangles}");
        for (surface, part) in parts {
            if let Some((low, high)) = part.bounds() {
                assert!(low.is_finite() && high.is_finite(), "{surface:?}");
                assert!(low.y > -0.5 && high.y < 40.0, "{surface:?}: {low} {high}");
            }
        }
    }

    #[test]
    fn the_fountain_fits_its_column() {
        // Bodies stop at the hexagon inscribed in the column: its flat faces
        // are √3/2 of the radius out, plus the body's radius. The basin may
        // reach a little past the faces but not past where a body stands.
        let sizes = model_sizes();
        let fountain = sizes[Model::Fountain as usize];
        let column = rules::COLUMNS[0];
        assert_eq!(column.center, arena_sim::arena::Position { x: 0, z: 0 });
        let closest =
            (column.radius as f32 * 0.866 + arena_sim::arena::BODY_RADIUS as f32) / 1000.0;
        assert!(fountain.x.max(fountain.z) / 2.0 < closest, "{fountain}");
    }

    #[test]
    fn every_piece_names_a_known_model_and_stands_sensibly() {
        let file: serde_json::Value = serde_json::from_str(LAYOUT_JSON).unwrap();
        let pieces = file["pieces"].as_array().unwrap();
        assert_eq!(file["version"], 1);
        assert_eq!(layout().len(), pieces.len(), "every model is known");
        for (model, transform) in layout() {
            let t = transform.translation;
            assert!(
                t.is_finite() && t.abs().max_element() < 300.0,
                "{model:?} at {t}"
            );
            let s = transform.scale;
            assert!(
                s.min_element() > 0.25 && s.max_element() < 4.0,
                "{model:?} scale {s}"
            );
            assert!(transform.rotation.is_normalized(), "{model:?}");
        }
    }

    #[test]
    fn the_fountain_stands_on_its_column_unscaled() {
        // The rules' column 0 is the fountain: one, at the origin, upright
        // and at its built size, so `the_fountain_fits_its_column` holds.
        let fountains: Vec<_> = layout()
            .into_iter()
            .filter(|(model, _)| *model == Model::Fountain)
            .collect();
        assert_eq!(fountains.len(), 1);
        let transform = fountains[0].1;
        assert!(
            transform.translation.length() < 0.01,
            "{}",
            transform.translation
        );
        assert!((transform.rotation * Vec3::Y).dot(Vec3::Y) > 0.9999);
        assert!((transform.scale - Vec3::ONE).abs().max_element() < 0.001);
    }

    #[test]
    fn floor_pieces_face_up() {
        for mesh in [
            floor_quad(Vec2::ZERO, Vec2::ONE, 0.0, 1.0),
            curb(Vec2::ZERO, Vec2::new(0.0, 5.0)),
            curb(Vec2::new(5.0, 0.0), Vec2::ZERO),
            mosaic_disc(),
        ] {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            let Some(Indices::U32(indices)) = mesh.indices() else {
                panic!("indices");
            };
            for tri in indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(p[tri[i] as usize]));
                assert!((b - a).cross(c - a).y > 0.0, "triangle faces down");
            }
        }
    }
}
