//! Hub worlds in the renderer ([ADR 0057](../../../docs/decisions/0057-hub-on-the-world-server.md)):
//! a hub is a network session like a match (the fighters, HUD, targeting
//! and casting all come from `network` and the match's own systems); this
//! module only swaps the venue. While the session is in a hub world, the
//! arena's venue gives way to the plaza, whose floor, fountain, planters and
//! enclosing blocks are the camera's only obstacles.
//!
//! The plaza is being dressed anew ([ADR 0071](../../../docs/decisions/0071-clear-the-hub-for-new-art.md)):
//! the user cleared the old town (its walls, gates, colosseum and buildings)
//! and keeps the painted floor tiles, the mosaic ring, the training yard's
//! sand and the fountain. Buildings stand in places listed in
//! `assets/hub/buildings.json` ([ADR 0070](../../../docs/decisions/0070-meshy-buildings-by-default.md)),
//! now all built offline from code ([ADR 0076](../../../docs/decisions/0076-procedural-black-stone-hall-pilot.md));
//! the user retired the Meshy Griffin Hall and Crimson Citadel
//! ([ADR 0081](../../../docs/decisions/0081-hub-town-master-plan.md)).
//! The planters round the fountain each hold the user's cherry maple, and
//! the training enemies in the yard are drawn as the user's wooden dummy
//! ([ADR 0075](../../../docs/decisions/0075-training-dummies-stand-still.md)).
//! Every solid piece except the fountain and the planters stands outside the rules'
//! 80 m square, so nothing the rules let a body reach looks solid (art rule
//! 7). Models are built offline by `scripts/hub/build_hub_models.py`; their
//! sizes come from its manifest.

use std::f32::consts::FRAC_PI_2;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use arena_sim::hub as rules;

use crate::palette;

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

    #[cfg(test)]
    pub(crate) fn standing() -> Self {
        Self {
            active: true,
            preview: false,
        }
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
pub const BLACK_STONE_PATH: &str = "hub/textures/black-stone.jpg";
pub const BLACK_STONE_NORMAL_PATH: &str = "hub/textures/black-stone-normal.jpg";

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
/// The town wall ([ADR 0072](../../../docs/decisions/0072-black-stone-town-wall.md)):
/// the user's black stone in a square round the town, its inner face this
/// far from the fountain each way: 120 m since the town grew into districts
/// ([ADR 0081](../../../docs/decisions/0081-hub-town-master-plan.md)),
/// `town.json`'s `wall`.
const WALL_INNER: f32 = 120.0;
const WALL_THICK: f32 = 2.0;
/// To the walk along its top; the merlons stand above that.
const WALL_HEIGHT: f32 = 8.0;
/// Metres one repeat of the black stone covers, both ways: ten courses of
/// about 0.5 m, near the size of the Griffin Hall's own blocks.
const WALL_TILE: f32 = 5.0;
const MERLON_WIDTH: f32 = 1.6;
const MERLON_GAP: f32 = 1.2;
const MERLON_HEIGHT: f32 = 1.5;
/// The wall's foot sinks this far, below the grass outside it.
const WALL_FOOT: f32 = -0.1;
/// Half the gap in the wall's south side where the South Gate stands, its
/// towers wrapping the wall's ends; the road runs through it to the Tourney
/// Field ([ADR 0083](../../../docs/decisions/0083-tourney-field.md)).
const GATE_HALF: f32 = 6.6;
/// The model that stands in that gap (`buildings.json` marks it `gate`).
#[cfg(test)]
const GATE: &str = "south-gatehouse";
/// The paving (flagstones, avenues and their kerbs) runs from the fountain
/// to the middle of the wall, so no grass shows at its foot inside.
const PAVED: f32 = WALL_INNER + WALL_THICK / 2.0;
/// The grass around the town and the road south out of it reach this
/// far from the fountain, a little below the plaza's floor.
const OUTSIDE: f32 = 250.0;
const OUTSIDE_Y: f32 = -0.02;
const GRASS_TILE: f32 = 6.0;
/// The planters on the rules' four columns, each holding a tree.
const PLANTER_HEIGHT: f32 = rules::PLANTER_TOP as f32 / 1000.0;
/// The tree in each planter: the user's Realistic Cherry Maple.
const TREE: &str = "maple-tree";
/// What a hub world's training enemies look like: the user's Wooden
/// Training Dummy (ADR 0075).
const DUMMY: &str = "training-dummy";
/// Models the hub's code places itself, not the layout or the buildings.
const CODE_PLACED: [&str; 2] = [TREE, DUMMY];
/// The town's streets and squares beyond the plaza (`assets/hub/town.json`,
/// ADR 0081): the rules walk them from the generated plan
/// (`arena_sim::hub_plan`); the client paves them with their surfaces.
const TOWN_JSON: &str = include_str!("../../../assets/hub/town.json");
/// Street and square paving sits just above the plaza's own avenues, squares
/// below streets, so where a street enters a square its cobbles show.
const SQUARE_Y: f32 = 0.012;
const STREET_Y: f32 = 0.015;
/// The finished models, written by the build script
/// (`scripts/hub/build_hub_models.py`): each one's size (`[across, up,
/// depth]` in metres) and, for buildings, where its front face stands.
const MODELS_JSON: &str = include_str!("../../../assets/hub/models/models.json");

/// A finished model, one of those in the manifest. Models are data: a new
/// Meshy building needs only its manifest entry (from the build script) and
/// a line in `assets/hub/buildings.json` ([ADR 0070](../../../docs/decisions/0070-meshy-buildings-by-default.md)).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Model(usize);

/// The manifest, read once.
struct Manifest {
    ids: Vec<String>,
    sizes: Vec<Vec3>,
    fronts: Vec<Option<f32>>,
    /// A planned building's camera solids (wall segments, ceilings, the
    /// roof's mass), boxes in model space (`[min, max]`, glTF axes), from its
    /// collision plan (`plan.solids`, ADR 0081); street furniture has none.
    /// A model without a plan meets the camera as its whole size.
    solids: Vec<Option<Vec<[Vec3; 2]>>>,
}

fn manifest() -> &'static Manifest {
    static MANIFEST: std::sync::OnceLock<Manifest> = std::sync::OnceLock::new();
    MANIFEST.get_or_init(|| {
        let file: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(MODELS_JSON).expect("hub models.json is a JSON object");
        let mut manifest = Manifest {
            ids: Vec::new(),
            sizes: Vec::new(),
            fronts: Vec::new(),
            solids: Vec::new(),
        };
        for (id, entry) in file {
            let size = &entry["size"];
            manifest.sizes.push(Vec3::new(
                size[0].as_f64().expect("size across") as f32,
                size[1].as_f64().expect("size up") as f32,
                size[2].as_f64().expect("size depth") as f32,
            ));
            manifest
                .fronts
                .push(entry["front"].as_f64().map(|front| front as f32));
            manifest
                .solids
                .push(entry["plan"]["solids"].as_array().map(|solids| {
                    solids
                        .iter()
                        .map(|solid| {
                            let n = |i: usize| solid[i].as_f64().expect("a solid's number") as f32;
                            [Vec3::new(n(0), n(1), n(2)), Vec3::new(n(3), n(4), n(5))]
                        })
                        .collect()
                }));
            manifest.ids.push(id);
        }
        manifest
    })
}

impl Model {
    fn all() -> impl Iterator<Item = Model> {
        (0..manifest().ids.len()).map(Model)
    }

    pub(crate) fn from_id(id: &str) -> Option<Model> {
        manifest()
            .ids
            .iter()
            .position(|known| known == id)
            .map(Model)
    }

    /// A model the hub's code relies on by name, such as the fountain.
    fn named(id: &str) -> Model {
        Model::from_id(id).unwrap_or_else(|| panic!("hub models.json has no {id}"))
    }

    fn id(self) -> &'static str {
        &manifest().ids[self.0]
    }

    /// Its finished size, `[across, up, depth]` in metres.
    pub(crate) fn size(self) -> Vec3 {
        manifest().sizes[self.0]
    }

    /// How far a building's ground-floor front face stands ahead of its
    /// origin, if it is a building.
    fn front(self) -> Option<f32> {
        manifest().fronts[self.0]
    }

    /// Whether it carries a collision plan (ADR 0081): an enterable
    /// building, a town house with compound camera solids, or street
    /// furniture (blocks, no solids).
    #[cfg(test)]
    fn planned(self) -> bool {
        manifest().solids[self.0].is_some()
    }

    /// Planting and farm goods (a flower box, a hedge, hay, a topiary): no
    /// collision plan, and lower than anything a roof stands on.
    fn is_low_prop(self) -> bool {
        manifest().solids[self.0].is_none() && self.size().y < 2.0
    }

    /// The boxes the camera meets, placed by `transform`: a planned
    /// building's solids (none for street furniture), or an unplanned one's
    /// whole size from the ground up.
    /// Buildings turn by quarter turns (ADR 0081), so their boxes stay
    /// as they are; a station turned otherwise gets the boxes round its.
    pub(crate) fn solids(self, transform: &Transform) -> Vec<[Vec3; 2]> {
        let size = self.size();
        let boxes = manifest().solids[self.0].clone().unwrap_or_else(|| {
            vec![[
                Vec3::new(-size.x / 2.0, 0.0, -size.z / 2.0),
                Vec3::new(size.x / 2.0, size.y, size.z / 2.0),
            ]]
        });
        boxes
            .into_iter()
            .map(|[lo, hi]| {
                let corners = [
                    lo,
                    Vec3::new(lo.x, lo.y, hi.z),
                    Vec3::new(hi.x, hi.y, lo.z),
                    hi,
                ]
                .map(|corner| transform.transform_point(corner));
                [
                    corners.into_iter().fold(Vec3::MAX, Vec3::min),
                    corners.into_iter().fold(Vec3::MIN, Vec3::max),
                ]
            })
            .collect()
    }
}

/// A street or square of the town: its rectangle (min and max, metres, x
/// east and y south) and paving.
struct Street {
    min: Vec2,
    max: Vec2,
    surface: String,
}

fn streets() -> Vec<Street> {
    let file: serde_json::Value =
        serde_json::from_str(TOWN_JSON).expect("hub town.json is valid JSON");
    file["areas"]
        .as_array()
        .expect("town.json has areas")
        .iter()
        // Open areas (the whole town, the camp: ADR 0084) are walkable but
        // keep the ground beneath them: nothing paved, no kerbs.
        .filter(|area| area["surface"] != "open")
        .map(|area| {
            let n = |i: usize| area["rect"][i].as_f64().expect("a number") as f32;
            Street {
                min: Vec2::new(n(0), n(1)),
                max: Vec2::new(n(2), n(3)),
                surface: area["surface"].as_str().expect("a surface").to_owned(),
            }
        })
        .collect()
}

/// The parts of the segment `from`–`to` (axis-aligned) lying outside every
/// rectangle in `others`: where a kerb runs along a street's edge without
/// entering the plaza or another street.
fn kerb_runs(from: Vec2, to: Vec2, others: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let along = (to - from).normalize();
    let length = (to - from).length();
    let mut gaps: Vec<(f32, f32)> = others
        .iter()
        .filter_map(|(min, max)| {
            // The rectangle's span along the segment, if the segment's line
            // passes through its inside (not merely along its edge).
            let across = Vec2::new(-along.y, along.x);
            let at = from.dot(across);
            let (lo, hi) = (
                min.dot(across).min(max.dot(across)),
                min.dot(across).max(max.dot(across)),
            );
            if at <= lo + 0.01 || at >= hi - 0.01 {
                return None;
            }
            let (a, b) = ((*min - from).dot(along), (*max - from).dot(along));
            Some((a.min(b).max(0.0), a.max(b).min(length)))
        })
        .filter(|(a, b)| b > a)
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut runs = Vec::new();
    let mut start = 0.0;
    for (a, b) in gaps {
        if a > start + 0.05 {
            runs.push((from + along * start, from + along * a));
        }
        start = start.max(b);
    }
    if length > start + 0.05 {
        runs.push((from + along * start, to));
    }
    runs
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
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

/// The hub's procedural scenery (`assets/hub/scenery.json`; empty since
/// ADR 0071): walls, towers and gates built by `scenery.rs` from a few numbers
/// each ([ADR 0066](../../../docs/decisions/0066-procedural-scenery.md)).
const SCENERY_JSON: &str = include_str!("../../../assets/hub/scenery.json");

pub(crate) fn scenery() -> crate::scenery::Scenery {
    // Native look development can try another file without a rebuild
    // (`ARENA_SCENERY=path`, read by offscreen stills); never in the web build.
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = std::env::var_os("ARENA_SCENERY") {
        let text = std::fs::read_to_string(&path).expect("ARENA_SCENERY names a readable file");
        return crate::scenery::Scenery::parse(&text)
            .expect("ARENA_SCENERY is a valid scenery file");
    }
    crate::scenery::Scenery::parse(SCENERY_JSON).expect("hub scenery.json is valid")
}

/// The hub's Meshy buildings and the lots still waiting for one
/// (`assets/hub/buildings.json`, ADR 0070). A lot is described as the
/// scenery describes its pieces: `at` is the middle of the ground floor's
/// front face, `facing` the compass bearing (degrees) the front looks
/// toward, and `aside` (optional) moves the model along its front, toward
/// its own +x, from the middle of the lot. Street furniture marked
/// `centre` stands with its origin (its middle) at `at` instead.
const BUILDINGS_JSON: &str = include_str!("../../../assets/hub/buildings.json");

/// Meshy buildings stand this far behind their lot's front line, so a
/// hanging sign (the old tavern's reached 2.8 m out) stays outside the
/// walkable square.
const RECESS: f32 = 0.8;

/// Where each Meshy building stands. One naming a model this build does
/// not know is skipped (a test rejects such a file).
pub(crate) fn buildings() -> Vec<(Model, Transform)> {
    let file: serde_json::Value =
        serde_json::from_str(BUILDINGS_JSON).expect("hub buildings.json is valid JSON");
    file["buildings"]
        .as_array()
        .expect("hub buildings.json has buildings")
        .iter()
        .filter_map(|building| {
            let id = building["model"]
                .as_str()
                .expect("a building names its model");
            let Some(model) = Model::from_id(id) else {
                warn!("Hub buildings name an unknown model {id}; skipped");
                return None;
            };
            let number = |value: &serde_json::Value| value.as_f64().expect("a number") as f32;
            let at = Vec2::new(number(&building["at"][0]), number(&building["at"][1]));
            let facing = number(&building["facing"]);
            let aside = building.get("aside").map_or(0.0, number);
            let front = model
                .front()
                .unwrap_or_else(|| panic!("{id} has no front in models.json"));
            // The model faces +z with its front face `front` ahead of its
            // origin; the lot's `at` is the middle of that face. Street
            // furniture (`centre`) stands with its origin at `at`.
            let rotation = Quat::from_rotation_y(std::f32::consts::PI - facing.to_radians());
            let centred = building["centre"].as_bool().unwrap_or(false);
            let translation = if centred {
                Vec3::new(at.x, 0.0, at.y)
            } else {
                Vec3::new(at.x, 0.0, at.y) + rotation * Vec3::new(aside, 0.0, -(front + RECESS))
            };
            Some((
                model,
                Transform::from_translation(translation).with_rotation(rotation),
            ))
        })
        .collect()
}

/// The models to place: the layout's, less those the scenery stands in for,
/// the Meshy buildings and the stations.
pub(crate) fn placed_models() -> Vec<(Model, Transform)> {
    let replaced = scenery().replaces;
    let mut placed: Vec<_> = layout()
        .into_iter()
        .filter(|(model, _)| !replaced.iter().any(|id| id == model.id()))
        .collect();
    placed.extend(buildings());
    placed.extend(
        crate::stations::stations()
            .iter()
            .map(|station| (station.model, station.transform)),
    );
    placed
}

/// How far from the camera a placed model is drawn (ADR 0084): its meshes
/// fade out over the last `fade_share` of that distance, in the main view
/// and the shadow maps alike. Buildings reach across the whole town and the
/// Tourney Field from anywhere (the farthest pair is about 350 m apart);
/// that draws about as much as standing at the fountain did with the first
/// limits (160 m), some 2.3M triangles. Props go first; landmarks taller
/// than `landmark_height` (towers, the gate, the chapel, the town hall), the
/// planters' trees and the training dummies are always drawn
/// ([`ALWAYS_REACH`]). The numbers are `[fade]` in
/// `assets/data/shadows.toml` (ADR 0160).
fn draw_reach(size: Vec3) -> f32 {
    let fade = crate::shadow_casters::Settings::get().fade;
    if size.y > fade.landmark_height {
        ALWAYS_REACH
    } else if size.max_element() < fade.prop_size {
        fade.prop_reach
    } else {
        fade.building_reach
    }
}

/// How far a placed model's parts are drawn, for one added to it.
pub(crate) fn draw_range(model: Model) -> bevy::camera::visibility::VisibilityRange {
    let fade = crate::shadow_casters::Settings::get().fade;
    fade.range(draw_reach(model.size()))
}

/// The reach of what is always drawn: farther than any camera gets. It still
/// fades out there, so Bevy draws it with the same shader variants as the
/// models that do fade (`VISIBILITY_RANGE_DITHER`). With no range at all,
/// once the loading screens hold new meshes until Bevy knows them
/// (`pipeline_pacing`), each kind of material the town uses needed a second
/// set of pipelines just for these: a native count gave the hub 12 new
/// pipelines instead of 8 (the user's audio report of 2026-12-17).
const ALWAYS_REACH: f32 = 100_000.0;

/// A placed model's draw distance, applied to its meshes once it spawns.
#[derive(Component)]
struct DrawReach(f32);

fn limit_draw_reach(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    mut commands: Commands,
    reaches: Query<&DrawReach>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
) {
    let Ok(&DrawReach(reach)) = reaches.get(ready.entity) else {
        return;
    };
    let range = crate::shadow_casters::Settings::get().fade.range(reach);
    for entity in children.iter_descendants(ready.entity) {
        if meshes.contains(entity) {
            commands.entity(entity).insert(range.clone());
        }
    }
}

/// Hub models loading at once, from `assets/data/loading.toml` (at least 1).
fn models_at_once() -> usize {
    crate::loading::Settings::get().hub_models_at_once()
}

/// Models waiting to load and those loading, at most `limit` at a time:
/// loading the whole town at once held the page's only thread for long
/// stretches and starved the user's audio (their report of 2026-12-14).
#[derive(Debug)]
pub(crate) struct ModelQueue {
    waiting: std::collections::VecDeque<usize>,
    loading: Vec<usize>,
    limit: usize,
}

impl ModelQueue {
    pub(crate) fn new(models: impl IntoIterator<Item = usize>, limit: usize) -> Self {
        Self {
            waiting: models.into_iter().collect(),
            loading: Vec::new(),
            limit: limit.max(1),
        }
    }

    /// Forgets the loads that have `finished` and returns the models to
    /// start now, in order, so no more than `limit` are loading.
    pub(crate) fn next(&mut self, finished: impl Fn(usize) -> bool) -> Vec<usize> {
        self.loading.retain(|&model| !finished(model));
        let mut start = Vec::new();
        while self.loading.len() < self.limit {
            let Some(model) = self.waiting.pop_front() else {
                break;
            };
            self.loading.push(model);
            start.push(model);
        }
        start
    }

    /// Whether every model has started and finished loading.
    pub(crate) fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.loading.is_empty()
    }
}

/// A placed hub model's entity: its scene is attached once the model's
/// load has started (`load_models`), so the plaza can be spawned before.
#[derive(Component)]
pub(crate) struct HubModel(Model);

/// The plaza's materials and models. The materials and floor textures load
/// at startup; the models only once the arena is ready, a few at a time
/// ([`ModelQueue`]), so entering a hub world early waits behind its cover.
#[derive(Resource)]
pub(crate) struct HubAssets {
    flagstone: Handle<StandardMaterial>,
    cobble: Handle<StandardMaterial>,
    sand: Handle<StandardMaterial>,
    curb: Handle<StandardMaterial>,
    mosaic: Handle<StandardMaterial>,
    grass: Handle<StandardMaterial>,
    /// The town wall's black stone, with its normal map.
    wall: Handle<StandardMaterial>,
    /// Every model's scene, once its load has started; only placed models
    /// load.
    models: Vec<Option<Handle<WorldAsset>>>,
    /// The placed models (indices into `models`), every one counted by the
    /// hub cover's progress.
    placed: Vec<usize>,
    queue: ModelQueue,
    /// The procedural scenery, one mesh per surface, built at startup.
    scenery: Vec<(
        crate::scenery::Surface,
        Handle<Mesh>,
        Handle<StandardMaterial>,
    )>,
}

impl HubAssets {
    pub(crate) fn new(materials: &mut Assets<StandardMaterial>, meshes: &mut Assets<Mesh>) -> Self {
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
        // The layout's and buildings' models, and those the code places
        // (the planters' tree, the training dummy), in model order.
        let mut wanted: Vec<Model> = placed_models().into_iter().map(|(m, _)| m).collect();
        wanted.extend(CODE_PLACED.map(Model::named));
        let placed: Vec<usize> = Model::all()
            .filter(|model| wanted.contains(model))
            .map(|model| model.0)
            .collect();
        Self {
            flagstone: painted(),
            cobble: painted(),
            sand: painted(),
            curb: painted(),
            mosaic: painted(),
            grass: painted(),
            wall: painted(),
            models: Model::all().map(|_| None).collect(),
            queue: ModelQueue::new(placed.iter().copied(), models_at_once()),
            placed,
            scenery,
        }
    }

    /// Starts the models `queue` lets start now, given which have finished.
    fn load_next(&mut self, server: &AssetServer) {
        let models = &self.models;
        let finished = |model: usize| {
            models[model]
                .as_ref()
                .is_none_or(|handle| model_finished(server, handle))
        };
        for model in self.queue.next(finished) {
            self.models[model] = Some(
                server.load(
                    GltfAssetLabel::Scene(0)
                        .from_asset(format!("hub/models/{}.glb", Model(model).id())),
                ),
            );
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
        let mut sets = vec![(BLACK_STONE_NORMAL_PATH, vec![self.wall.clone()])];
        sets.extend(self.scenery_textures(true));
        sets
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
            (BLACK_STONE_PATH, vec![self.wall.clone()]),
        ];
        sets.extend(self.scenery_textures(false));
        sets
    }

    fn model(&self, model: Model) -> Option<Handle<WorldAsset>> {
        self.models[model.0].clone()
    }

    /// How many of the placed models have loaded with everything they use
    /// (or failed to), of how many: the hub cover waits for them all,
    /// including those not yet started.
    pub(crate) fn progress(&self, server: &AssetServer) -> (usize, usize) {
        let done = self
            .placed
            .iter()
            .filter(|&&model| {
                self.models[model]
                    .as_ref()
                    .is_some_and(|handle| model_finished(server, handle))
            })
            .count();
        (done, self.placed.len())
    }
}

/// Whether a model has loaded with everything it uses, or failed to.
fn model_finished(server: &AssetServer, handle: &Handle<WorldAsset>) -> bool {
    let Some(state) = server.get_load_state(handle.id()) else {
        return false;
    };
    state.is_failed()
        || server
            .get_recursive_dependency_load_state(handle.id())
            .is_some_and(|state| state.is_failed())
        || server.is_loaded_with_dependencies(handle.id())
}

/// Loads the hub's models a few at a time once the arena's own startup is
/// done (its loading screen is down; with `hub_models_after_arena = false`
/// in `assets/data/loading.toml`, from the start), and gives each placed
/// entity its scene as soon as that model's load has started.
pub(crate) fn load_models(
    mut commands: Commands,
    startup: Res<crate::startup::State>,
    server: Res<AssetServer>,
    assets: Option<ResMut<HubAssets>>,
    waiting: Query<(Entity, &HubModel), Without<WorldAssetRoot>>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    // From data: hub models may instead load alongside the arena's assets.
    if crate::loading::Settings::get().hub_models_after_arena() && !startup.ready() {
        return;
    }
    if !assets.queue.is_empty() {
        assets.load_next(&server);
    }
    for (entity, model) in &waiting {
        if let Some(handle) = assets.model(model.0) {
            commands.entity(entity).insert(WorldAssetRoot(handle));
        }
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
    mut waters: ResMut<Assets<crate::water::WaterMaterial>>,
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
        commands.spawn((Plaza, crate::water::fountain(&mut meshes, &mut waters)));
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

/// A training dummy drawn for one of a hub world's practice posts, a child
/// of that actor's fighter visual (ADR 0075), and which post it is.
#[derive(Component)]
pub(crate) struct DummyModel(usize, DummyKind);

/// Which practice post a [`DummyModel`] stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DummyKind {
    /// A training enemy: the wood as built.
    Training,
    /// A healing dummy, shaded green (ADR 0075 amended 2026-12-15).
    Healing,
    /// A tank dummy, shaded red (the user's request of 2026-12-21).
    Tank,
}

/// The swatch a healing dummy's wood is shaded toward (ADR 0075 amended
/// 2026-12-15, the user's request: a green shade), and how far.
const HEALING_SHADE: palette::Swatch = palette::LEAF_4;
const HEALING_SHADE_AMOUNT: f32 = 0.55;
/// The swatch a tank dummy's wood is shaded toward (the user's request of
/// 2026-12-21): a red that says it hits back. Mixed in as far as the
/// healing dummy's green.
const TANK_SHADE: palette::Swatch = palette::EMBER_3;

/// In a hub world, draws each practice post as the wooden dummy: its
/// humanoid body is hidden and the dummy model stands in its place, turned
/// to its facing (built models face +z, fighters -z); a healing dummy's is
/// shaded green. Elsewhere, and for players and pets, the bodies show and
/// no dummy is left.
pub(crate) fn dress_training_dummies(
    mut commands: Commands,
    hub: Res<Hub>,
    practice: Res<crate::Practice>,
    assets: Option<Res<HubAssets>>,
    visuals: Query<(Entity, &crate::FighterVisual)>,
    mut bodies: Query<(&crate::appearance::FighterBody, &mut Visibility)>,
    dummies: Query<(Entity, &DummyModel)>,
) {
    if assets.is_none() {
        return;
    }
    let slots = practice.arena.slots();
    // `Some(kind)` for a practice post.
    let post = |actor: usize| {
        use arena_sim::arena::Occupant;
        slots
            .get(actor)
            .filter(|slot| {
                slot.occupant.is_post()
                    && match &practice.zone {
                        // Some of the Proving Ground's are bodies (ADR 0194).
                        Some(zone) => zone.wooden(actor),
                        None => hub.active,
                    }
            })
            .map(|slot| match slot.occupant {
                Occupant::HealingDummy => DummyKind::Healing,
                Occupant::TankDummy => DummyKind::Tank,
                _ => DummyKind::Training,
            })
    };
    for (body, mut visibility) in &mut bodies {
        visibility.set_if_neq(if post(body.0).is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    let mut dressed = [false; crate::MAX_ACTORS];
    for (entity, dummy) in &dummies {
        if post(dummy.0) == Some(dummy.1) && !dressed[dummy.0] {
            dressed[dummy.0] = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (entity, visual) in &visuals {
        let Some(kind) = post(visual.0) else {
            continue;
        };
        if visual.0 < dressed.len() && !dressed[visual.0] {
            commands.entity(entity).with_children(|parent| {
                let mut model = parent.spawn((
                    DummyModel(visual.0, kind),
                    Name::new(match kind {
                        DummyKind::Training => "Training dummy",
                        DummyKind::Healing => "Healing dummy",
                        DummyKind::Tank => "Tank dummy",
                    }),
                    HubModel(Model::named(DUMMY)),
                    Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                    DrawReach(ALWAYS_REACH),
                ));
                model.observe(limit_draw_reach);
                match kind {
                    DummyKind::Training => {}
                    DummyKind::Healing => {
                        model.observe(shade_healing_dummy);
                    }
                    DummyKind::Tank => {
                        model.observe(shade_tank_dummy);
                    }
                }
            });
        }
    }
}

/// The healing dummies' shaded materials, one per source material and
/// shared by every healing dummy, so their draws batch: eight dummies cost
/// one draw per part and pass, not eight.
#[derive(Resource, Default)]
pub(crate) struct HealingShades(Vec<(AssetId<StandardMaterial>, Handle<StandardMaterial>)>);

/// The tank dummies' shaded materials, as [`HealingShades`] are the
/// healing dummies'.
#[derive(Resource, Default)]
pub(crate) struct TankShades(Vec<(AssetId<StandardMaterial>, Handle<StandardMaterial>)>);

/// A healing dummy's model, once spawned: each of its materials replaced by
/// a copy shaded toward [`HEALING_SHADE`] (one copy per source material,
/// shared by all healing dummies).
fn shade_healing_dummy(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    children: Query<&Children>,
    mut handles: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shaded: ResMut<HealingShades>,
) {
    shade_dummy(
        ready.entity,
        HEALING_SHADE,
        &children,
        &mut handles,
        &mut materials,
        &mut shaded.0,
    );
}

/// A tank dummy's model, once spawned: shaded toward [`TANK_SHADE`] as a
/// healing dummy's is toward green.
fn shade_tank_dummy(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    children: Query<&Children>,
    mut handles: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shaded: ResMut<TankShades>,
) {
    shade_dummy(
        ready.entity,
        TANK_SHADE,
        &children,
        &mut handles,
        &mut materials,
        &mut shaded.0,
    );
}

/// Every material under `root` replaced by a copy shaded toward `swatch`,
/// one copy per source material kept in `shaded` and shared.
fn shade_dummy(
    root: Entity,
    swatch: palette::Swatch,
    children: &Query<&Children>,
    handles: &mut Query<&mut MeshMaterial3d<StandardMaterial>>,
    materials: &mut Assets<StandardMaterial>,
    shaded: &mut Vec<(AssetId<StandardMaterial>, Handle<StandardMaterial>)>,
) {
    for descendant in children.iter_descendants(root) {
        let Ok(mut handle) = handles.get_mut(descendant) else {
            continue;
        };
        let source = handle.0.id();
        if let Some((_, copy)) = shaded.iter().find(|(id, _)| *id == source) {
            handle.0 = copy.clone();
            continue;
        }
        let Some(mut material) = materials.get(source).cloned() else {
            continue;
        };
        material.base_color = shade(material.base_color, swatch);
        let copy = materials.add(material);
        handle.0 = copy.clone();
        shaded.push((source, copy));
    }
}

/// `base` shaded toward `swatch`: a multiply by the swatch, mixed in by
/// [`HEALING_SHADE_AMOUNT`], alpha kept.
fn shade(base: Color, swatch: palette::Swatch) -> Color {
    let base = base.to_linear();
    let tint = palette::color(swatch).to_linear();
    let mix = |channel: f32, toward: f32| {
        channel * (1.0 - HEALING_SHADE_AMOUNT) + channel * toward * HEALING_SHADE_AMOUNT * 2.0
    };
    Color::LinearRgba(LinearRgba {
        red: mix(base.red, tint.red),
        green: mix(base.green, tint.green),
        blue: mix(base.blue, tint.blue),
        alpha: base.alpha,
    })
}

/// Where a planter's tree stands: on the planter's soil, its front (glTF
/// +z) toward the fountain.
fn tree_transform(column: rules::Column) -> Transform {
    let at = world(column.center);
    let toward = -at;
    Transform::from_translation(at + Vec3::Y * PLANTER_HEIGHT)
        .with_rotation(Quat::from_rotation_y(toward.x.atan2(toward.z)))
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

/// Boxes gathered into one mesh, their UVs following world position
/// (`WALL_TILE` metres a repeat) with the image upright on every side, so
/// the stone runs on from one box to the next.
#[derive(Default)]
struct Masonry {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Masonry {
    /// A flat face; its corners go round its edge in either direction.
    fn face(&mut self, mut corners: [Vec3; 4], normal: Vec3) {
        if (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .dot(normal)
            < 0.0
        {
            corners.reverse();
        }
        // Side faces: u runs to the right of someone looking at the face,
        // v down it. The top: u east, v south.
        let right = Vec3::Y.cross(normal);
        let base = self.positions.len() as u32;
        for corner in corners {
            let uv = if normal.y > 0.5 {
                Vec2::new(corner.x, corner.z)
            } else {
                Vec2::new(corner.dot(right), -corner.y)
            };
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.uvs.push((uv / WALL_TILE).to_array());
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// A box from `min` to `max` with no bottom.
    fn block(&mut self, min: Vec3, max: Vec3) {
        let (a, b) = (min, max);
        self.face(
            [
                Vec3::new(a.x, b.y, a.z),
                Vec3::new(b.x, b.y, a.z),
                Vec3::new(b.x, b.y, b.z),
                Vec3::new(a.x, b.y, b.z),
            ],
            Vec3::Y,
        );
        for (x, normal) in [(a.x, Vec3::NEG_X), (b.x, Vec3::X)] {
            self.face(
                [
                    Vec3::new(x, a.y, a.z),
                    Vec3::new(x, a.y, b.z),
                    Vec3::new(x, b.y, b.z),
                    Vec3::new(x, b.y, a.z),
                ],
                normal,
            );
        }
        for (z, normal) in [(a.z, Vec3::NEG_Z), (b.z, Vec3::Z)] {
            self.face(
                [
                    Vec3::new(a.x, a.y, z),
                    Vec3::new(b.x, a.y, z),
                    Vec3::new(b.x, b.y, z),
                    Vec3::new(a.x, b.y, z),
                ],
                normal,
            );
        }
    }

    fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_indices(Indices::U32(self.indices));
        // The black stone's normal map needs tangents.
        mesh.generate_tangents()
            .expect("the wall has positions, normals and UVs");
        mesh
    }
}

/// The town wall: four straight walls of black stone in a square, the north
/// and south ones running across the corners, with merlons along the top.
/// The town wall's runs on the ground: (min, max) and which way each runs.
/// The south side is two runs either side of the gate.
fn wall_runs() -> [(Vec2, Vec2, Vec2); 5] {
    let (w, o) = (WALL_INNER, WALL_INNER + WALL_THICK);
    [
        (Vec2::new(-o, -o), Vec2::new(o, -w), Vec2::X),
        (Vec2::new(-o, w), Vec2::new(-GATE_HALF, o), Vec2::X),
        (Vec2::new(GATE_HALF, w), Vec2::new(o, o), Vec2::X),
        (Vec2::new(-o, -w), Vec2::new(-w, w), Vec2::Y),
        (Vec2::new(w, -w), Vec2::new(o, w), Vec2::Y),
    ]
}

fn town_wall() -> Mesh {
    let (foot, top) = (WALL_FOOT, WALL_HEIGHT);
    let mut wall = Masonry::default();
    for (min, max, along) in wall_runs() {
        wall.block(Vec3::new(min.x, foot, min.y), Vec3::new(max.x, top, max.y));
        // Merlons spread evenly from end to end, one at each end.
        let (start, length) = (min.dot(along), (max - min).dot(along));
        let count = ((length + MERLON_GAP) / (MERLON_WIDTH + MERLON_GAP)).round() as u32;
        let spacing = (length - MERLON_WIDTH) / (count - 1) as f32;
        for i in 0..count {
            let from = start + i as f32 * spacing;
            let (lo, hi) = if along == Vec2::X {
                (
                    Vec2::new(from, min.y),
                    Vec2::new(from + MERLON_WIDTH, max.y),
                )
            } else {
                (
                    Vec2::new(min.x, from),
                    Vec2::new(max.x, from + MERLON_WIDTH),
                )
            };
            wall.block(
                Vec3::new(lo.x, top, lo.y),
                Vec3::new(hi.x, top + MERLON_HEIGHT, hi.y),
            );
        }
    }
    wall.build()
}

/// Each building's solids.
pub(crate) fn building_walls() -> Vec<[Vec3; 2]> {
    buildings()
        .iter()
        .filter(|(model, _)| !model.is_low_prop())
        .flat_map(|(model, transform)| model.solids(transform))
        .collect()
}

/// The enclosing boxes the camera meets besides the floor and columns:
/// each building's solids and the town wall (to 30 m up, so the boom never
/// looks in from beyond it). Planting and hay are no walls: standing on or
/// beside a hedge leaves the camera alone (ADR 0169).
fn camera_walls() -> Vec<[Vec3; 2]> {
    let mut boxes = building_walls();
    boxes.extend(
        wall_runs()
            .into_iter()
            .map(|(min, max, _)| [Vec3::new(min.x, 0.0, min.y), Vec3::new(max.x, 30.0, max.y)]),
    );
    boxes
}

/// The fountain's camera obstacle: its column and bowl only. The air over
/// the basin is open and the rim, like other low stone, is no obstacle, so
/// the camera stays put for a player beside, on or in the fountain (ADR
/// 0169).
fn fountain_shaft() -> (Transform, crate::camera::Obstacle) {
    let across = 2.0 * rules::SHAFT_RADIUS as f32 / 1000.0;
    let height = Model::named("fountain").size().y;
    crate::camera::slim_pillar(
        Transform::from_xyz(0.0, height / 2.0, 0.0).with_scale(Vec3::new(across, height, across)),
    )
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
    let paved = PAVED;
    floor(
        floor_quad(Vec2::splat(-paved), Vec2::splat(paved), 0.0, FLAGSTONE_TILE),
        &assets.flagstone,
    );
    // The town's streets and squares, with kerbs along every edge that
    // meets neither the plaza nor another street.
    let streets = streets();
    let mut rects: Vec<(Vec2, Vec2)> = vec![(Vec2::splat(-e), Vec2::splat(e))];
    rects.extend(streets.iter().map(|street| (street.min, street.max)));
    for (i, street) in streets.iter().enumerate() {
        let (material, tile) = match street.surface.as_str() {
            "cobble" => (&assets.cobble, COBBLE_TILE),
            "sand" => (&assets.sand, SAND_TILE),
            _ => (&assets.flagstone, FLAGSTONE_TILE),
        };
        let size = street.max - street.min;
        let y = if size.min_element() < 12.0 {
            STREET_Y
        } else {
            SQUARE_Y
        };
        floor(floor_quad(street.min, street.max, y, tile), material);
        let others: Vec<_> = rects
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i + 1)
            .map(|(_, rect)| *rect)
            .collect();
        let (a, b) = (street.min, street.max);
        for (from, to) in [
            (a, Vec2::new(b.x, a.y)),
            (Vec2::new(b.x, a.y), b),
            (b, Vec2::new(a.x, b.y)),
            (Vec2::new(a.x, b.y), a),
        ] {
            for (from, to) in kerb_runs(from, to, &others) {
                floor(curb(from, to), &assets.curb);
            }
        }
    }
    // Around the square: grass to the horizon, and the road south out of
    // town. Both sit just below the plaza's floor.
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
            Vec2::new(-AVENUE_HALF, -e),
            Vec2::new(AVENUE_HALF, YARD_MIN.y),
        ),
        (
            Vec2::new(-AVENUE_HALF, YARD_MAX.y),
            Vec2::new(AVENUE_HALF, e),
        ),
        (Vec2::new(-e, -AVENUE_HALF), Vec2::new(e, AVENUE_HALF)),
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
        (Vec2::new(-a, -e), Vec2::new(-a, YARD_MIN.y)),
        (Vec2::new(a, -e), Vec2::new(a, YARD_MIN.y)),
        (Vec2::new(-a, YARD_MAX.y), Vec2::new(-a, e)),
        (Vec2::new(a, YARD_MAX.y), Vec2::new(a, e)),
        (Vec2::new(-e, -a), Vec2::new(e, -a)),
        (Vec2::new(-e, a), Vec2::new(e, a)),
        (YARD_MIN, Vec2::new(YARD_MAX.x, YARD_MIN.y)),
        (Vec2::new(YARD_MIN.x, YARD_MAX.y), YARD_MAX),
        (YARD_MIN, Vec2::new(YARD_MIN.x, YARD_MAX.y)),
        (Vec2::new(YARD_MAX.x, YARD_MIN.y), YARD_MAX),
    ];
    for (from, to) in kerbs {
        floor(curb(from, to), &assets.curb);
    }
    floor(mosaic_disc(), &assets.mosaic);
    floor(town_wall(), &assets.wall);

    for (model, transform) in placed_models() {
        let mut placed = commands.spawn((
            Plaza,
            Name::new(format!("Hub {}", model.id())),
            HubModel(model),
            transform,
        ));
        placed
            .insert(DrawReach(draw_reach(model.size())))
            .observe(limit_draw_reach);
        let station = crate::stations::stations()
            .iter()
            .position(|station| station.model == model && station.transform == transform);
        if let Some(station) = station {
            placed
                .insert(crate::stations::Lit::new(station))
                .observe(crate::stations::dress)
                .observe(crate::outline::dress);
            for [lo, hi] in model.solids(&transform) {
                let (transform, obstacle) = crate::camera::solid_object(
                    Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo),
                );
                commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
            }
        }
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

    // Camera obstacles: the town's floor, the fountain and planters, every
    // building's compound solids (walls, ceilings and roofs, never its
    // awnings, signs or furniture) and the town wall, so the boom never
    // enters a wall.
    // The floor reaches as far as the grass: since the Tourney Field (ADR
    // 0083) bodies walk outside the wall, and there the boom went under the
    // ground.
    let (transform, obstacle) =
        crate::camera::solid_floor(Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(
            2.0 * OUTSIDE,
            1.0,
            2.0 * OUTSIDE,
        )));
    commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    let (transform, obstacle) = fountain_shaft();
    commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    for [lo, hi] in camera_walls() {
        let (transform, obstacle) = crate::camera::solid_wall(
            Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo),
        );
        commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    }

    // Planters on the rules' columns (the fountain is column 0): kerb stone
    // round the side, grass on top and a tree in each, turned to show the
    // fountain its broad side.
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
        commands
            .spawn((
                Plaza,
                Name::new("Hub tree"),
                HubModel(Model::named(TREE)),
                tree_transform(*column),
                DrawReach(ALWAYS_REACH),
            ))
            .observe(limit_draw_reach);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_load_a_few_at_a_time_in_order() {
        let mut queue = ModelQueue::new([4, 7, 9, 12, 15], 2);
        // Nothing has finished: the first two start, and no more while they
        // are loading.
        assert_eq!(queue.next(|_| false), vec![4, 7]);
        assert_eq!(queue.next(|_| false), Vec::<usize>::new());
        // One finishing (or failing) frees one place, taken in order.
        assert_eq!(queue.next(|model| model == 7), vec![9]);
        assert_eq!(queue.next(|model| model == 4 || model == 9), vec![12, 15]);
        assert!(!queue.is_empty());
        assert_eq!(queue.next(|_| true), Vec::<usize>::new());
        assert!(queue.is_empty());
        // A limit of 0 still loads, one at a time.
        let mut single = ModelQueue::new([1, 2], 0);
        assert_eq!(single.next(|_| false), vec![1]);
    }

    /// Every healing dummy wears the same shaded copies, one per source
    /// material, so their draws batch.
    #[test]
    fn healing_dummies_share_their_shaded_materials() {
        use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>()
            .init_resource::<HealingShades>()
            .init_resource::<TankShades>();
        let (wood, cloth) = {
            let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            (
                materials.add(StandardMaterial::from_color(Color::srgb(0.5, 0.4, 0.3))),
                materials.add(StandardMaterial::from_color(Color::srgb(0.8, 0.8, 0.7))),
            )
        };
        let dummy = |app: &mut App| {
            let parts = [wood.clone(), cloth.clone(), wood.clone()];
            let root = app
                .world_mut()
                .spawn_empty()
                .with_children(|parent| {
                    for part in parts {
                        parent.spawn(MeshMaterial3d(part));
                    }
                })
                .observe(shade_healing_dummy)
                .id();
            let instance_id =
                WorldInstanceSpawner::default().spawn(Handle::<WorldAsset>::default());
            app.world_mut().trigger(WorldInstanceReady {
                entity: root,
                instance_id,
            });
            app.world_mut().flush();
            let children: Vec<Entity> = app.world().get::<Children>(root).unwrap().to_vec();
            children
                .iter()
                .map(|child| {
                    app.world()
                        .get::<MeshMaterial3d<StandardMaterial>>(*child)
                        .unwrap()
                        .0
                        .id()
                })
                .collect::<Vec<_>>()
        };
        let first = dummy(&mut app);
        let second = dummy(&mut app);
        assert_eq!(first, second, "both dummies wear the same copies");
        assert_eq!(first[0], first[2], "one copy per source material");
        assert_ne!(first[0], first[1]);
        assert!(!first.contains(&wood.id()) && !first.contains(&cloth.id()));
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        assert_eq!(materials.len(), 4, "two sources, two shaded copies");
        assert_eq!(
            materials.get(first[0]).unwrap().base_color,
            shade(Color::srgb(0.5, 0.4, 0.3), HEALING_SHADE)
        );
    }

    #[test]
    fn the_loading_data_asks_for_a_few_models_at_once() {
        assert!((1..=8).contains(&models_at_once()), "{}", models_at_once());
    }

    #[test]
    fn hub_models_load_a_few_at_a_time_past_failures_after_the_arena_if_asked() {
        use bevy::asset::AssetPlugin;
        // An empty folder: every model's file is missing, as a 404 would be.
        let empty = std::env::temp_dir().join(format!("pitborn-hub-models-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: empty.to_string_lossy().into_owned(),
                ..default()
            },
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::mesh::MeshPlugin,
            AnimationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_resource::<crate::startup::State>()
        .add_systems(Update, load_models);
        app.finish();
        app.cleanup();
        let assets = {
            let world = app.world_mut();
            world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
                HubAssets::new(&mut materials, &mut world.resource_mut::<Assets<Mesh>>())
            })
        };
        let placed = assets.placed.len();
        let limit = models_at_once();
        assert!(placed > limit);
        app.insert_resource(assets);
        // A model the plaza places, waiting for its scene.
        let tree = app.world_mut().spawn(HubModel(Model::named(TREE))).id();
        let server = app.world().resource::<AssetServer>().clone();
        for _ in 0..3 {
            app.update();
        }
        // The cover counts every placed model from the start. Whether any
        // starts before the arena is ready is data (`hub_models_after_arena`).
        let hub = app.world().resource::<HubAssets>();
        assert_eq!(hub.progress(&server).1, placed);
        if crate::loading::Settings::get().hub_models_after_arena() {
            assert!(hub.models.iter().all(Option::is_none));
            assert_eq!(hub.progress(&server), (0, placed));
            assert!(app.world().get::<WorldAssetRoot>(tree).is_none());
        } else {
            // Some start at once; failed loads free their places, so count
            // only the unfinished.
            let started = hub.models.iter().flatten().count();
            let (done, _) = hub.progress(&server);
            assert!(started >= 1, "nothing started alongside the arena");
            assert!(started - done <= limit, "{started} started, {done} done");
        }
        app.world_mut()
            .resource_mut::<crate::startup::State>()
            .finish_for_tests();
        // `limit` start; each failed load frees its place for the
        // next, never more than `limit` unfinished at once.
        let mut started = 0;
        for _ in 0..100_000 {
            app.update();
            let hub = app.world().resource::<HubAssets>();
            started = hub.models.iter().flatten().count();
            let (done, _) = hub.progress(&server);
            assert!(started - done <= limit, "{started} started, {done} done");
            if done == placed {
                break;
            }
            std::thread::yield_now();
        }
        assert_eq!(started, placed, "every model started past the failures");
        assert_eq!(
            app.world().resource::<HubAssets>().progress(&server),
            (placed, placed)
        );
        app.update();
        // The waiting entity got its scene once its model started.
        assert!(app.world().get::<WorldAssetRoot>(tree).is_some());
        let _ = std::fs::remove_dir(&empty);
    }

    /// How far bodies reach: their centres stop a radius short of the
    /// edge, so their surfaces reach the edge itself.
    fn walkable() -> f32 {
        edge() - 0.001
    }

    /// The four floor corners of a placed model's box.
    fn footprint(model: Model, transform: &Transform) -> [Vec2; 4] {
        let half = model.size() / 2.0;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| {
            let p = transform.transform_point(Vec3::new(x * half.x, 0.0, z * half.z));
            Vec2::new(p.x, p.z)
        })
    }

    /// Camera boxes from this height up (lintels, ceilings, roofs) may span
    /// where bodies walk: they are over heads, not in the way.
    const HEADROOM: f32 = 2.4;

    /// Where bodies reach in the rules' town (ADR 0081): each walkable
    /// region (its centres) grown by the body's radius, in metres, less a
    /// millimetre.
    fn walked() -> Vec<(Vec2, Vec2)> {
        rules::plaza()
            .regions()
            .into_iter()
            .map(|region| {
                let grown = region.shrunk(-arena_sim::arena::BODY_RADIUS + 1);
                (
                    Vec2::new(grown.min.x as f32, grown.min.z as f32) / 1000.0,
                    Vec2::new(grown.max.x as f32, grown.max.z as f32) / 1000.0,
                )
            })
            .collect()
    }

    /// Whether a body (its centre, held a body's radius off every block)
    /// can stand anywhere inside a convex quad: sampled every 20 cm, a
    /// centimetre in from its edges. The whole town is walkable (ADR 0084),
    /// so what keeps bodies out of a solid is its block in the rules.
    fn reaches_walked(quad: &[Vec2; 4]) -> bool {
        let town = rules::plaza();
        let (a, b, d) = (quad[0], quad[1], quad[3]);
        let (u, v) = (b - a, d - a);
        let steps = |len: f32| ((len / 0.2).ceil() as usize).max(1);
        let (nu, nv) = (steps(u.length()), steps(v.length()));
        let (iu, iv) = (0.01 / u.length().max(0.02), 0.01 / v.length().max(0.02));
        (0..=nu).any(|i| {
            (0..=nv).any(|j| {
                let s = (i as f32 / nu as f32).clamp(iu, 1.0 - iu);
                let t = (j as f32 / nv as f32).clamp(iv, 1.0 - iv);
                let p = (a + u * s + v * t) * 1000.0;
                town.walkable(arena_sim::arena::Position {
                    x: p.x.round() as i32,
                    z: p.y.round() as i32,
                })
            })
        })
    }

    /// The floor quad of an axis-aligned box.
    fn box_quad([lo, hi]: [Vec3; 2]) -> [Vec2; 4] {
        [
            Vec2::new(lo.x, lo.z),
            Vec2::new(hi.x, lo.z),
            Vec2::new(hi.x, hi.z),
            Vec2::new(lo.x, hi.z),
        ]
    }

    /// Whether a convex quad overlaps the square |x|, |z| ≤ `half`.
    fn overlaps_square(quad: &[Vec2; 4], half: f32) -> bool {
        overlaps_rect(quad, Vec2::splat(-half), Vec2::splat(half))
    }

    /// Whether a convex quad overlaps a rectangle (separating axes: the
    /// rectangle's two and the quad's edge normals).
    fn overlaps_rect(quad: &[Vec2; 4], min: Vec2, max: Vec2) -> bool {
        let square = [
            Vec2::new(min.x, min.y),
            Vec2::new(max.x, min.y),
            Vec2::new(max.x, max.y),
            Vec2::new(min.x, max.y),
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

    /// The user's Meshy planting and farm goods, set about the wards and
    /// hung in the apothecary (ADR 0084), and their grain sacks (ADR 0086):
    /// props without a plan, each blocking its footprint.
    const PLANTING: [&str; 9] = [
        "hay-bale",
        "hay-bales",
        "hedge",
        "herb-bundles",
        "flower-box",
        "topiary",
        "grain-sack",
        "grain-sack-open",
        "grain-sacks",
    ];

    #[test]
    fn landmarks_are_always_drawn_and_props_fade_first() {
        let reach = |id: &str| draw_reach(Model::named(id).size());
        let fade = crate::shadow_casters::Settings::get().fade;
        for landmark in [
            "mage-tower",
            "south-gatehouse",
            "chapel",
            "town-hall",
            "black-stone-hall",
        ] {
            assert_eq!(reach(landmark), ALWAYS_REACH, "{landmark}");
        }
        for house in ["row-house-a", "row-house-e", "drovers-rest", "warehouse"] {
            assert_eq!(reach(house), fade.building_reach, "{house}");
        }
        for prop in ["hay-bale", "flower-box", "town-bench", "market-stall-red"] {
            assert_eq!(reach(prop), fade.prop_reach, "{prop}");
        }
        // Always drawn means beyond any camera, but still a fading range, so
        // landmarks share the faded models' pipelines (no second variant).
        assert!(ALWAYS_REACH * (1.0 - fade.fade_share) > 10.0 * fade.building_reach);
    }

    #[test]
    fn the_manifest_has_every_model_at_a_plausible_size() {
        for (model, size) in Model::all().map(|model| (model, model.size())) {
            // The training dummy stands in for a fighter: a fighter's height
            // on a narrow post. Everything else is scenery a few metres up.
            // Street furniture (a collision plan with blocks and no camera
            // solids) may be as slim as a lamppost.
            // So may the user's planting and farm goods, and the camp's
            // palisade, a log's width deep (ADR 0084).
            let furniture = model.planned() && model.solids(&Transform::IDENTITY).is_empty()
                || PLANTING.contains(&model.id())
                || ["palisade", "palisade-gate"].contains(&model.id());
            let smallest = if model.id() == DUMMY {
                0.5
            } else if furniture {
                0.25
            } else {
                1.0
            };
            assert!(
                size.min_element() > smallest && size.max_element() < 40.0,
                "{model:?}: {size}"
            );
        }
        let dummy = Model::named(DUMMY).size();
        assert!((1.6..2.4).contains(&dummy.y), "{dummy}");
    }

    #[test]
    fn nothing_solid_but_the_fountain_reaches_where_bodies_walk() {
        let fountain = Model::named("fountain");
        for (model, transform) in placed_models() {
            if model == fountain {
                continue;
            }
            // A planned building's walls and ceilings stand clear of its
            // doorways and rooms (and furniture is blocked in the rules
            // instead); an unplanned one stands clear as a whole.
            let quads: Vec<[Vec2; 4]> = if model.planned() {
                model
                    .solids(&transform)
                    .into_iter()
                    .filter(|[lo, _]| lo.y < HEADROOM)
                    .map(box_quad)
                    .collect()
            } else {
                vec![footprint(model, &transform)]
            };
            for quad in quads {
                assert!(
                    !reaches_walked(&quad),
                    "{model:?} at {} reaches where bodies walk: {quad:?}",
                    transform.translation
                );
            }
        }
    }

    #[test]
    fn scenery_stands_outside_where_bodies_walk_and_replaces_known_models() {
        use crate::scenery::Footprint;
        let scenery = scenery();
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
    }

    #[test]
    fn the_cleared_hub_keeps_only_the_fountain_and_the_new_buildings() {
        // The user cleared the town for new art (ADR 0071): of the old
        // dressing only the floor, the sandpit and the fountain stay.
        let layout: Vec<&str> = layout().into_iter().map(|(model, _)| model.id()).collect();
        assert_eq!(layout, ["fountain"]);
        assert!(scenery().pieces.is_empty() && scenery().replaces.is_empty());
        for model in Model::all() {
            assert!(
                model == Model::named("fountain")
                    || CODE_PLACED.contains(&model.id())
                    || model.front().is_some(),
                "{model:?} is neither the fountain, a model the code places nor a building"
            );
        }
    }

    #[test]
    fn the_trees_stand_in_their_planters() {
        // The tree's trunk and roots (what the build script measured below
        // `base.below`) stay on the planter's soil, so the planter's kerb,
        // not the tree, shows where bodies stop (art rule 7).
        let file: serde_json::Value = serde_json::from_str(MODELS_JSON).unwrap();
        let base = file[TREE]["base"]["radius"].as_f64().unwrap() as f32;
        let tree = Model::named(TREE).size();
        for column in &rules::COLUMNS[1..] {
            let radius = column.radius as f32 / 1000.0;
            assert!(
                base < radius * 0.92,
                "base {base} m on a {radius} m planter"
            );
            let transform = tree_transform(*column);
            assert!((transform.translation.y - PLANTER_HEIGHT).abs() < 1e-6);
            // Turned to face the fountain: its front points back at the origin.
            let front = transform.rotation * Vec3::Z;
            let back_home = -world(column.center).normalize();
            assert!(front.dot(back_home) > 0.999, "{front} {back_home}");
        }
        // A tree, not a building: about 8.5 m tall, its canopy over the
        // heads of those walking by but well clear of the fountain.
        assert!((6.0..11.0).contains(&tree.y), "{tree}");
        assert!(tree.x.max(tree.z) / 2.0 < 5.0, "{tree}");
    }

    #[test]
    fn meshy_buildings_stand_outside_where_bodies_walk_and_none_is_code_built() {
        let file: serde_json::Value = serde_json::from_str(BUILDINGS_JSON).unwrap();
        assert_eq!(file["version"], 1);
        let listed = file["buildings"].as_array().unwrap();
        let placed = buildings();
        assert_eq!(
            placed.len(),
            listed.len(),
            "every building is a built model"
        );
        for (model, transform) in &placed {
            assert!(model.front().is_some(), "{model:?} has a measured front");
            // Upright, unscaled, at ground level.
            assert!((transform.rotation * Vec3::Y).dot(Vec3::Y) > 0.9999);
            assert_eq!(transform.scale, Vec3::ONE);
            assert_eq!(transform.translation.y, 0.0);
        }
        for (id, name) in [
            // Built offline from code, not by Meshy (ADR 0076): a model
            // like the others, so the scenery still builds no building.
            ("black-stone-hall", "the procedural Black Stone Hall pilot"),
            ("fieldstone-cottage", "the procedural fieldstone cottage"),
        ] {
            assert!(
                placed.iter().any(|(model, _)| model.id() == id),
                "{name} stands in the hub"
            );
        }
        // The user chose Meshy buildings only (ADR 0070): the hub's scenery
        // builds no building itself.
        for piece in &scenery().pieces {
            assert!(
                !matches!(
                    piece,
                    crate::scenery::Piece::Building { .. } | crate::scenery::Piece::Belfry { .. }
                ),
                "{piece:?} is a code-built building"
            );
        }
        // Each lot still waiting for a building lies outside where bodies
        // walk, so a model fitted to it can drop straight in.
        for lot in file["lots"].as_array().unwrap() {
            let number = |value: &serde_json::Value| value.as_f64().unwrap() as f32;
            let (width, depth) = (number(&lot["width"]), number(&lot["depth"]));
            assert!(lot["trade"].as_str().is_some_and(|trade| !trade.is_empty()));
            assert!((4.0..40.0).contains(&width) && (4.0..20.0).contains(&depth));
            let rotation =
                Quat::from_rotation_y(std::f32::consts::PI - number(&lot["facing"]).to_radians());
            let at = Vec3::new(number(&lot["at"][0]), 0.0, number(&lot["at"][1]));
            let corner = |x: f32, z: f32| {
                let p = at + rotation * Vec3::new(x, 0.0, z);
                Vec2::new(p.x, p.z)
            };
            let quad = [
                corner(-width / 2.0, 0.0),
                corner(width / 2.0, 0.0),
                corner(width / 2.0, -depth),
                corner(-width / 2.0, -depth),
            ];
            assert!(!reaches_walked(&quad), "{lot} reaches where bodies walk");
        }
    }

    #[test]
    fn the_scenery_is_one_mesh_a_surface_within_a_triangle_budget() {
        let parts = scenery().build().into_parts();
        let triangles: usize = parts.iter().map(|(_, part)| part.triangle_count()).sum();
        // None since the user cleared the hub (ADR 0071); about 390k with
        // the code-built buildings of the hub plan's phase 2 (ADR 0068).
        assert!(triangles < 420_000, "{triangles}");
        for (surface, part) in parts {
            if let Some((low, high)) = part.bounds() {
                assert!(low.is_finite() && high.is_finite(), "{surface:?}");
                assert!(low.y > -0.5 && high.y < 40.0, "{surface:?}: {low} {high}");
            }
        }
    }

    #[test]
    fn the_fountain_fits_its_column_and_its_feet_end_where_the_rules_say() {
        let fountain = Model::named("fountain").size();
        let column = rules::COLUMNS[0];
        assert_eq!(column.center, arena_sim::arena::Position { x: 0, z: 0 });
        let reach = fountain.x.max(fountain.z) / 2.0;
        assert!(reach < column.radius as f32 / 1000.0, "{fountain}");
        // Its scroll feet reach farthest; the rules' end within 10 cm of
        // them (`tests/unit/test_hub_fountain.py` checks the rest).
        let feet = rules::PEDESTALS[2][1] as f32 / 1000.0;
        assert!((feet - reach).abs() < 0.1, "{feet} {reach}");
    }

    /// The user's report of 2026-12-21: "it glitches the camera". Standing
    /// beside, on and in the fountain, looking all the way round.
    #[test]
    fn the_fountain_leaves_the_camera_alone_wherever_a_player_stands() {
        let shaft = fountain_shaft().1;
        let dt = 1.0 / 60.0;
        let stone = |eye: Vec3| {
            Vec2::new(eye.x, eye.z).length() < 1.0 && eye.y < Model::named("fountain").size().y
        };
        // Within the obstacle's reach of the column, and a little more.
        let by_column = |eye: Vec3| Vec2::new(eye.x, eye.z).length() < 1.7 && eye.y < 6.0;
        let mut clear_orbits = 0;
        // Chest height of a body on the floor, on the rim and in the water.
        for (radius, feet) in [(3.66, 0.0), (2.93, 1.16), (2.2, 0.46)] {
            let focus = Vec3::new(0.0, feet + 0.96, radius);
            for boom in [6.0_f32, 8.0, 13.0, 22.0] {
                for pitch in [0.1_f32, 0.35, 0.8] {
                    let wanted: Vec<Vec3> = (0..=450)
                        .map(|frame| {
                            let yaw = frame as f32 / 450.0 * std::f32::consts::TAU;
                            Quat::from_rotation_y(yaw) * Vec3::new(0.0, pitch.sin(), pitch.cos())
                        })
                        .collect();
                    // Only an orbit that would take the eye through the
                    // column itself may be moved off its course.
                    let clear = !wanted.iter().any(|way| by_column(focus + way * boom));
                    clear_orbits += usize::from(clear);
                    let mut eye = None;
                    for way in wanted {
                        let next = crate::camera::resolve_eye(focus, way, boom, eye, dt, &[shaft]);
                        assert!(!stone(next), "in the stone at {next}");
                        assert!(
                            !clear || next.distance(focus + way * boom) < 1e-3,
                            "moved to {next}: {feet} m up, boom {boom}, pitch {pitch}"
                        );
                        eye = Some(next);
                    }
                }
            }
        }
        assert!(clear_orbits >= 30, "{clear_orbits} of 36");
        // From a distance the eye still never rests inside the stone.
        let focus = Vec3::new(0.0, 0.96, 8.0);
        let eye = crate::camera::resolve_eye(focus, Vec3::NEG_Z, 8.0, None, dt, &[shaft]);
        assert!(eye.z > rules::SHAFT_RADIUS as f32 / 1000.0, "{eye}");
    }

    #[test]
    fn planting_and_hay_are_no_camera_walls() {
        let walls = camera_walls();
        let mut low = 0;
        for (model, transform) in buildings() {
            if ["flower-box", "hedge", "hay-bale", "hay-bales", "topiary"].contains(&model.id()) {
                low += 1;
                let middle = transform.translation + Vec3::Y * 0.2;
                assert!(
                    !walls
                        .iter()
                        .any(|[lo, hi]| lo.cmplt(middle).all() && middle.cmplt(*hi).all()),
                    "{model:?}"
                );
            } else {
                assert!(!model.is_low_prop(), "{model:?}");
            }
        }
        assert_eq!(low, 36);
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
            .filter(|(model, _)| *model == Model::named("fountain"))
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
    fn the_town_wall_stands_clear_of_buildings_and_bodies_but_the_gate() {
        let file: serde_json::Value = serde_json::from_str(TOWN_JSON).unwrap();
        assert_eq!(file["wall"].as_f64().unwrap() as f32, WALL_INNER);
        let near = |min: Vec2, max: Vec2, margin: f32| {
            wall_runs().into_iter().any(|(lo, hi, _)| {
                min.x < hi.x + margin
                    && max.x > lo.x - margin
                    && min.y < hi.y + margin
                    && max.y > lo.y - margin
            })
        };
        // Bodies stay clear of the wall; they pass it only through the gate.
        for (min, max) in walked() {
            assert!(!near(min, max, 0.0), "{min} {max} reaches the town wall");
        }
        // Every building stands inside the wall or wholly outside it, but
        // the gate, which stands in the gap with its towers over the ends.
        let gate = Model::named(GATE);
        let mut gates = 0;
        for (model, transform) in buildings() {
            let quad = footprint(model, &transform);
            if model == gate {
                gates += 1;
                assert!(transform.translation.x.abs() < 0.01);
                assert!((transform.translation.z - (WALL_INNER + WALL_THICK / 2.0)).abs() < 0.01);
                assert!(
                    model.size().x / 2.0 > GATE_HALF + 2.0,
                    "the towers cover the wall's ends"
                );
                continue;
            }
            let inside = quad.iter().all(|c| c.abs().max_element() < WALL_INNER);
            let outside = quad
                .iter()
                .all(|c| c.abs().max_element() > WALL_INNER + WALL_THICK);
            assert!(
                inside || outside,
                "{model:?} reaches the town wall at {quad:?}"
            );
            let (min, max) = (
                quad.iter().fold(Vec2::MAX, |a, c| a.min(*c)),
                quad.iter().fold(Vec2::MIN, |a, c| a.max(*c)),
            );
            assert!(!near(min, max, 0.0), "{model:?} stands in the town wall");
        }
        assert_eq!(gates, 1, "one gate in the wall");
    }

    #[test]
    fn the_town_wall_faces_out_of_its_stones_within_a_small_budget() {
        let mesh = town_wall();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals");
        };
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices");
        };
        assert!(indices.len() / 3 < 5_000, "{} triangles", indices.len() / 3);
        for tri in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(p[tri[i] as usize]));
            let normal = Vec3::from(n[tri[0] as usize]);
            assert!(
                (b - a).cross(c - a).normalize().dot(normal) > 0.999,
                "a triangle at {a} faces away from its normal {normal}"
            );
        }
        // Nothing of the wall reaches the square or rises past the merlons.
        for point in p.iter().map(|q| Vec3::from(*q)) {
            assert!(point.x.abs().max(point.z.abs()) >= WALL_INNER - 0.001);
            assert!(point.y <= WALL_HEIGHT + MERLON_HEIGHT + 0.001);
        }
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

    #[test]
    fn the_paved_streets_are_the_rules_streets_and_the_camera_keeps_out_of_neither() {
        // The client paves town.json's areas; the rules walk the generated
        // plan, whose first areas are the same (in millimetres). A stale
        // plan (`scripts/hub/build_town_plan.py` not rerun) fails here.
        let town = rules::plaza();
        let streets = streets();
        assert!(town.areas.len() >= streets.len());
        for (street, area) in streets.iter().zip(&town.areas) {
            let mm = |v: f32| (v * 1000.0).round() as i32;
            assert_eq!(
                [area.min.x, area.min.z, area.max.x, area.max.z],
                [
                    mm(street.min.x),
                    mm(street.min.y),
                    mm(street.max.x),
                    mm(street.max.y)
                ],
            );
            assert!(["cobble", "sand", "flagstone"].contains(&street.surface.as_str()));
        }
        // No body stands inside a camera wall: the boom would start inside
        // it and collapse onto the player.
        for solid in camera_walls().into_iter().filter(|[lo, _]| lo.y < HEADROOM) {
            assert!(
                !reaches_walked(&box_quad(solid)),
                "camera wall {solid:?} reaches where bodies walk"
            );
        }
    }

    #[test]
    fn kerbs_run_along_street_edges_but_not_into_other_streets() {
        let others = [(Vec2::new(-1.0, -1.0), Vec2::new(1.0, 1.0))];
        // A segment through the middle of a square loses that part.
        let runs = kerb_runs(Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0), &others);
        assert_eq!(runs.len(), 2);
        assert!((runs[0].1.x + 1.0).abs() < 1e-5 && (runs[1].0.x - 1.0).abs() < 1e-5);
        // Along a square's edge it keeps all of it.
        let runs = kerb_runs(Vec2::new(-5.0, 1.0), Vec2::new(5.0, 1.0), &others);
        assert_eq!(runs.len(), 1);
    }
}
