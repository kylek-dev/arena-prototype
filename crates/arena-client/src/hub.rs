//! Hub worlds in the renderer ([ADR 0057](../../../docs/decisions/0057-hub-on-the-world-server.md)):
//! a hub is a network session like a match (the fighters, HUD, targeting
//! and casting all come from `network` and the match's own systems); this
//! module only swaps the venue. While the session is in a hub world, the
//! arena's venue gives way to the close of the Black Minster
//! ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)), whose
//! buildings are the camera's only obstacles.
//!
//! Everything that stands in the close, its ground and the crag under it
//! included, is a model listed in `assets/hub/buildings.json`: the black
//! stone built offline from code (`scripts/hub/minster_designs.py`,
//! `close_designs.py`), the user's planting, farm goods and dummies from
//! Meshy (`build_hub_models.py`). The code places only what the rules place:
//! the three maples in their beds and the practice posts' dummies
//! ([ADR 0075](../../../docs/decisions/0075-training-dummies-stand-still.md)).
//! What stops a body in the rules comes from the same file
//! (`scripts/hub/build_town_plan.py`), so nothing the rules let a body reach
//! looks solid (art rule 7). The hub's own light, sky and first view are
//! `assets/hub/look.json`.

use bevy::prelude::*;

use arena_sim::hub as rules;

use crate::{live::Data, palette};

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

/// The top of a tree's bed, where the tree stands.
const PLANTER_HEIGHT: f32 = rules::PLANTER_TOP as f32 / 1000.0;
/// The tree in each bed: the user's Realistic Cherry Maple.
const TREE: &str = "maple-tree";
/// The kerb and earth round its roots.
const TREE_BED: &str = "tree-bed";
/// What a hub world's training enemies look like: the user's Wooden
/// Training Dummy (ADR 0075).
const DUMMY: &str = "training-dummy";
/// The tank dummy, which hits back: a man of iron plates and chains.
const TANK_DUMMY: &str = "iron-dummy";
/// Models the hub's code places itself, not the buildings' file.
const CODE_PLACED: [&str; 4] = [TREE, TREE_BED, DUMMY, TANK_DUMMY];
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
pub(crate) struct Manifest {
    ids: Vec<String>,
    sizes: Vec<Vec3>,
    fronts: Vec<Option<f32>>,
    /// A planned building's camera solids (wall segments, ceilings, the
    /// roof's mass), boxes in model space (`[min, max]`, glTF axes), from its
    /// collision plan (`plan.solids`, ADR 0081); street furniture has none.
    /// A model without a plan meets the camera as its whole size.
    solids: Vec<Option<Vec<[Vec3; 2]>>>,
    /// The materials of each model's solid parts, whose faces nobody sees
    /// from behind (`scripts/hub/solid_parts.py`, ADR 0229).
    one_sided: Vec<Vec<String>>,
}

pub(crate) static MANIFEST: Data<Manifest> =
    Data::new("assets/hub/models/models.json", MODELS_JSON, |text| {
        #[derive(serde::Deserialize)]
        struct Entry {
            size: [f32; 3],
            front: Option<f32>,
            #[serde(default, rename = "oneSided")]
            one_sided: Vec<String>,
            #[serde(default)]
            plan: Plan,
        }
        #[derive(Default, serde::Deserialize)]
        struct Plan {
            solids: Option<Vec<[f32; 6]>>,
        }
        // As a map first: in the order every reader has numbered them.
        let file: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(text).map_err(|error| error.to_string())?;
        if let Some(gone) = CODE_PLACED.iter().find(|id| !file.contains_key(**id)) {
            return Err(format!("no `{gone}`, which the hub's code places"));
        }
        let mut manifest = Manifest {
            ids: Vec::new(),
            sizes: Vec::new(),
            fronts: Vec::new(),
            solids: Vec::new(),
            one_sided: Vec::new(),
        };
        for (id, entry) in file {
            let entry: Entry =
                serde_json::from_value(entry).map_err(|error| format!("`{id}`: {error}"))?;
            manifest.sizes.push(entry.size.into());
            manifest.fronts.push(entry.front);
            manifest.one_sided.push(entry.one_sided);
            manifest.solids.push(entry.plan.solids.map(|solids| {
                let boxes = solids.into_iter();
                boxes
                    .map(|[a, b, c, d, e, f]| [Vec3::new(a, b, c), Vec3::new(d, e, f)])
                    .collect()
            }));
            manifest.ids.push(id);
        }
        Ok(manifest)
    });

fn manifest() -> &'static Manifest {
    MANIFEST.get()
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

    /// A model the hub's code relies on by name, such as the maple.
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

    /// Planting and farm goods (a flower box, hay, a topiary): no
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
                [(lo.x, lo.z), (lo.x, hi.z), (hi.x, lo.z), (hi.x, hi.z)]
                    .into_iter()
                    .flat_map(|(x, z)| [Vec3::new(x, lo.y, z), Vec3::new(x, hi.y, z)])
                    .map(|corner| transform.transform_point(corner))
                    .fold([Vec3::MAX, Vec3::MIN], |[a, b], p| [a.min(p), b.max(p)])
            })
            .collect()
    }
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// Everything that stands in the close (`assets/hub/buildings.json`, ADR
/// 0070, 0195). A building's `at` is the middle of the ground floor's front
/// face, its `facing` the compass bearing (degrees) the front looks toward,
/// and `aside` (optional) moves it along its front, toward its own +x. What
/// is marked `centre` stands with its middle at `at` instead, and may also
/// `turn` (degrees clockwise), `scale`, or hang `up` (metres).
const BUILDINGS_JSON: &str = include_str!("../../../assets/hub/buildings.json");

/// Buildings stand this far behind their lot's front line, so what hangs
/// over a door stays off the court.
const RECESS: f32 = 0.8;

/// Where each thing in the close stands. One naming a model this build does
/// not know is skipped (a test rejects such a file).
pub(crate) fn buildings() -> Vec<(Model, Transform)> {
    BUILDINGS.get().clone()
}

pub(crate) static BUILDINGS: Data<Vec<(Model, Transform)>> =
    Data::new("assets/hub/buildings.json", BUILDINGS_JSON, |text| {
        #[derive(serde::Deserialize)]
        struct File {
            buildings: Vec<Building>,
        }
        #[derive(serde::Deserialize)]
        struct Building {
            model: String,
            at: [f32; 2],
            facing: f32,
            #[serde(default)]
            aside: f32,
            #[serde(default)]
            turn: f32,
            #[serde(default)]
            up: f32,
            #[serde(default)]
            centre: bool,
            scale: Option<f32>,
        }
        let file: File = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let mut placed = Vec::new();
        for building in file.buildings {
            let id = &building.model;
            let Some(model) = Model::from_id(id) else {
                warn!("Hub buildings name an unknown model {id}; skipped");
                continue;
            };
            // The model faces +z with its front face `front` ahead of its
            // origin; the lot's `at` is the middle of that face. What is
            // marked `centre` stands with its origin at `at`.
            let bearing = building.facing + building.turn;
            let rotation = Quat::from_rotation_y(std::f32::consts::PI - bearing.to_radians());
            let at = Vec3::new(building.at[0], building.up, building.at[1]);
            let translation = if building.centre {
                at
            } else {
                let front = model
                    .front()
                    .ok_or_else(|| format!("{id} has no front in models.json"))?;
                at + rotation * Vec3::new(building.aside, 0.0, -(front + RECESS))
            };
            placed.push((
                model,
                Transform::from_translation(translation)
                    .with_rotation(rotation)
                    .with_scale(Vec3::splat(building.scale.unwrap_or(1.0))),
            ));
        }
        Ok(placed)
    });

/// Everything placed: the buildings and the stations.
pub(crate) fn placed_models() -> Vec<(Model, Transform)> {
    let mut placed = buildings();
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
/// limits (160 m). Props go first; landmarks taller
/// than `landmark_height` (the minster, the gatehouse), the maples and the training dummies are always drawn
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

/// Draws a model's solid parts one-sided, as it spawns. Their files say
/// two-sided, which drew every wall's inside too: hidden, but shaded wherever
/// it came before the outside (ADR 0229).
fn close_solids(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    placed: Query<&HubModel>,
    children: Query<&Children>,
    parts: Query<(
        &MeshMaterial3d<StandardMaterial>,
        &bevy::gltf::GltfMaterialName,
    )>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Ok(&HubModel(model)), Some(mut materials)) = (placed.get(ready.entity), materials) else {
        return;
    };
    let one_sided = &manifest().one_sided[model.0];
    for part in children.iter_descendants(ready.entity) {
        let Ok((MeshMaterial3d(material), name)) = parts.get(part) else {
            continue;
        };
        if one_sided.contains(&name.0)
            && materials
                .get(material)
                .is_some_and(|material| material.cull_mode.is_none())
            && let Some(mut material) = materials.get_mut(material)
        {
            material.cull_mode = Some(bevy::render::render_resource::Face::Back);
            material.double_sided = false;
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

    /// One more model, after those waiting.
    pub(crate) fn push(&mut self, model: usize) {
        self.waiting.push_back(model);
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

/// The hub's models. They load only once the arena is ready, a few at a
/// time ([`ModelQueue`]), so entering a hub world early waits behind its
/// cover.
#[derive(Resource)]
pub(crate) struct HubAssets {
    /// Every model's scene, once its load has started; only placed models
    /// load.
    models: Vec<Option<Handle<WorldAsset>>>,
    /// The placed models (indices into `models`), every one counted by the
    /// hub cover's progress.
    placed: Vec<usize>,
    queue: ModelQueue,
}

impl HubAssets {
    pub(crate) fn new() -> Self {
        // The buildings' models, and those the code places (the trees, the
        // dummies), in model order.
        let mut wanted: Vec<Model> = placed_models().into_iter().map(|(m, _)| m).collect();
        wanted.extend(CODE_PLACED.map(Model::named));
        let placed: Vec<usize> = Model::all()
            .filter(|model| wanted.contains(model))
            .map(|model| model.0)
            .collect();
        Self {
            models: Model::all().map(|_| None).collect(),
            queue: ModelQueue::new(placed.iter().copied(), models_at_once()),
            placed,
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
pub(crate) fn model_finished(server: &AssetServer, handle: &Handle<WorldAsset>) -> bool {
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
    hub: Res<Hub>,
    package: Option<Res<crate::map_package::Package>>,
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
    // Never beside an arena map (ADR 0201): a page reloaded into a match
    // loads its character and that map, and the town only on returning.
    let arena = package.is_some_and(|package| package.wanted());
    if !assets.queue.is_empty() && (hub.active() || !arena) {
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
    (mut images, mut shafts, mut vapours): (
        ResMut<Assets<Image>>,
        ResMut<Assets<crate::haze::ShaftMaterial>>,
        ResMut<Assets<crate::vapour::VapourMaterial>>,
    ),
    mut venue: Query<&mut Visibility, With<crate::venue::VenueEntity>>,
    rebuilt: Query<(), Added<crate::venue::VenueEntity>>,
    plaza: Query<Entity, With<Plaza>>,
    mut orbit: Option<ResMut<crate::Orbit>>,
    mut pitch_before: Local<Option<f32>>,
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
    if assets.is_none() {
        return;
    }
    hub.active = in_world;
    for mut visibility in &mut venue {
        *visibility = if in_world {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    if in_world {
        spawn_plaza(&mut commands);
        commands.spawn((Plaza, crate::water::fountain(&mut meshes, &mut waters)));
        commands.spawn((Plaza, crate::water::cataract(&mut meshes, &mut waters)));
        commands.spawn((Plaza, crate::haze::nave_shafts(&mut meshes, &mut shafts)));
        commands.spawn((Plaza, crate::haze::open_shafts(&mut meshes, &mut shafts)));
        commands.spawn((Plaza, crate::haze::air(&mut images)));
        commands.spawn((Plaza, crate::vapour::ground_mist(&mut meshes, &mut vapours)));
    } else {
        for entity in &plaza {
            commands.entity(entity).despawn();
        }
    }
    // The boom starts afresh where the player now stands.
    if let Some(orbit) = orbit.as_mut() {
        orbit.eye = None;
        // An arrival looks up at the minster's front, spires and all; back
        // in the arena the camera has the height it had there.
        if in_world {
            *pitch_before = Some(std::mem::replace(
                &mut orbit.pitch,
                Look::get().arrival_pitch,
            ));
            orbit.yaw = 0.0;
        } else if let Some(pitch) = pitch_before.take() {
            orbit.pitch = pitch;
        }
    }
}

/// The hub's own light, sky and first view (`assets/hub/look.json`): dusk
/// over the mist, where the arena keeps its day.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Look {
    /// How far above level the camera looks from as a player arrives
    /// (radians): low, so the whole front of the minster shows.
    pub arrival_pitch: f32,
    pub key_light: f32,
    pub key_color: [f32; 3],
    /// Down from level and round from north (degrees), as the preset's.
    pub key_angles: [f32; 2],
    pub fill_light: f32,
    pub fill_color: [f32; 3],
    /// How much of the fill comes from all round instead, where the renderer
    /// draws only one directional light (WebGL2).
    pub fill_around: f32,
    pub fill_angles: [f32; 2],
    pub ambient: f32,
    /// The light from the painted dusk, and how bright it is drawn.
    pub sky_light: f32,
    pub sky_brightness: f32,
    /// Over 1, contrast takes as much from every colour, which turns dark
    /// stone brown under a warm sun and black out of it.
    pub contrast: f32,
    pub haze: crate::haze::Haze,
    pub vapour: crate::vapour::Air,
    pub peaks: crate::peaks::Fog,
}

pub(crate) static LOOK: Data<Look> = Data::new(
    "assets/hub/look.json",
    include_str!("../../../assets/hub/look.json"),
    |text| serde_json::from_str(text).map_err(|error| error.to_string()),
);

/// A look a native still tries in place of the hub's (`still`).
#[cfg(not(target_arch = "wasm32"))]
static TRIED: std::sync::Mutex<Option<Look>> = std::sync::Mutex::new(None);

impl Look {
    pub(crate) fn get() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(look) = *TRIED.lock().unwrap() {
            return look;
        }
        *LOOK.get()
    }

    /// Shows the look of a file, or with none the hub's own again.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn try_out(file: Option<&std::path::Path>) {
        *TRIED.lock().unwrap() = file.map(|file| {
            let text = std::fs::read_to_string(file).expect("the look file can be read");
            serde_json::from_str(&text).expect("the look file holds a look")
        });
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
    /// The tank dummy, a man of iron (ADR 0195).
    Tank,
}

/// The swatch a healing dummy's wood is shaded toward (ADR 0075 amended
/// 2026-12-15, the user's request: a green shade), and how far.
const HEALING_SHADE: palette::Swatch = palette::LEAF_4;
const HEALING_SHADE_AMOUNT: f32 = 0.55;

/// In a hub world, draws each practice post as the wooden dummy: its
/// humanoid body is hidden and the dummy model stands in its place, turned
/// to its facing (built models face +z, fighters -z); a healing dummy's is
/// shaded green, and the tank dummy is of iron. Elsewhere, and for players and pets, the bodies show and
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
                    HubModel(Model::named(match kind {
                        DummyKind::Tank => TANK_DUMMY,
                        _ => DUMMY,
                    })),
                    Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                    DrawReach(ALWAYS_REACH),
                ));
                model.observe(limit_draw_reach);
                if kind == DummyKind::Healing {
                    model.observe(shade_healing_dummy);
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

/// Where a bed's tree stands: on its earth, its front (glTF +z) toward the
/// fountain.
fn tree_transform(column: rules::Column) -> Transform {
    let at = world(column.center);
    let toward = world(rules::FOUNTAIN.center) - at;
    Transform::from_translation(at + Vec3::Y * PLANTER_HEIGHT)
        .with_rotation(Quat::from_rotation_y(toward.x.atan2(toward.z)))
}

/// The boxes the camera meets besides the ground: each building's solids.
/// Planting and hay are no walls: standing on or beside a bale leaves the
/// camera alone (ADR 0169). Nor are the fountain, the beds and the parapets,
/// all lower than the camera ever flies past them.
pub(crate) fn building_walls() -> Vec<[Vec3; 2]> {
    buildings()
        .iter()
        .filter(|(model, _)| !model.is_low_prop())
        .flat_map(|(model, transform)| {
            let (yaw, ..) = transform.rotation.to_euler(EulerRot::YXZ);
            let quarter = std::f32::consts::FRAC_PI_2;
            let turn = (yaw - (yaw / quarter).round() * quarter).abs();
            model
                .solids(transform)
                .into_iter()
                .map(move |solid| within(solid, turn))
        })
        .collect()
}

/// The upright box that stands inside a box turned by `turn` (a well set at
/// an angle), from the box round it: a body beside a turned thing is never
/// inside its camera box.
fn within([lo, hi]: [Vec3; 2], turn: f32) -> [Vec3; 2] {
    if turn < 0.02 {
        return [lo, hi];
    }
    let (sin, cos) = turn.sin_cos();
    // Both ways the same sum: half a side, and its share of the other one.
    let part = |a: f32, b: f32| (a * cos - b * sin) / (cos * cos - sin * sin);
    let round = (hi - lo) / 2.0;
    let own = Vec2::new(part(round.x, round.z), part(round.z, round.x));
    let half = Vec3::new(part(own.x, own.y), round.y, part(own.y, own.x));
    let middle = (lo + hi) / 2.0;
    [middle - half, middle + half]
}

/// How far from the middle the ground under the camera reaches: past the
/// crag's edge the boom still stays above the court's level.
const GROUND_REACH: f32 = 120.0;

fn spawn_plaza(commands: &mut Commands) {
    for (model, transform) in placed_models() {
        let mut placed = commands.spawn((
            Plaza,
            Name::new(format!("Hub {}", model.id())),
            HubModel(model),
            transform,
            DrawReach(draw_reach(model.size())),
        ));
        placed.observe(limit_draw_reach).observe(close_solids);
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
    for bed in rules::PLANTERS {
        for (id, transform) in [
            (TREE_BED, Transform::from_translation(world(bed.center))),
            (TREE, tree_transform(bed)),
        ] {
            commands
                .spawn((
                    Plaza,
                    Name::new(format!("Hub {id}")),
                    HubModel(Model::named(id)),
                    transform,
                    DrawReach(ALWAYS_REACH),
                ))
                .observe(limit_draw_reach)
                .observe(close_solids);
        }
    }

    // Camera obstacles: the ground and every building's compound solids
    // (walls, ceilings and roofs, never its furniture), so the boom never
    // enters a wall.
    let (transform, obstacle) =
        crate::camera::solid_floor(Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(
            2.0 * GROUND_REACH,
            1.0,
            2.0 * GROUND_REACH,
        )));
    commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
    for [lo, hi] in building_walls() {
        let (transform, obstacle) = crate::camera::solid_wall(
            Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo),
        );
        commands.spawn((Plaza, PlazaObstacle, transform, obstacle));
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
            .init_resource::<HealingShades>();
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

    /// Only what the manifest lists is drawn one-sided, and it names
    /// materials the way the models do.
    #[test]
    fn solid_parts_are_drawn_from_outside_only() {
        use bevy::{gltf::GltfMaterialName, render::render_resource::Face};
        let (model, solid) = (0..manifest().one_sided.len())
            .find_map(|model| Some((model, manifest().one_sided[model].first()?.clone())))
            .expect("a model has solid parts");
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>();
        let [wall, leaf] = [(); 2].map(|()| {
            let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            materials.add(StandardMaterial {
                cull_mode: None,
                double_sided: true,
                ..default()
            })
        });
        let root = app
            .world_mut()
            .spawn(HubModel(Model(model)))
            .with_children(|parent| {
                parent.spawn((MeshMaterial3d(wall.clone()), GltfMaterialName(solid)));
                parent.spawn((
                    MeshMaterial3d(leaf.clone()),
                    GltfMaterialName("leaf".into()),
                ));
            })
            .observe(close_solids)
            .id();
        let instance_id = bevy::world_serialization::WorldInstanceSpawner::default()
            .spawn(Handle::<WorldAsset>::default());
        app.world_mut()
            .trigger(bevy::world_serialization::WorldInstanceReady {
                entity: root,
                instance_id,
            });
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let drawn = |material: &Handle<StandardMaterial>| {
            let material = materials.get(material).unwrap();
            (material.cull_mode, material.double_sided)
        };
        assert_eq!(drawn(&wall), (Some(Face::Back), false));
        assert_eq!(drawn(&leaf), (None, true));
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
        .init_resource::<Hub>()
        .add_systems(Update, load_models);
        app.finish();
        app.cleanup();
        let assets = HubAssets::new();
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

    /// Whether a body (its centre, held a body's radius off every block)
    /// can stand anywhere inside a convex quad: sampled every 20 cm, a
    /// centimetre in from its edges. What keeps bodies out of a solid is its block in the rules.
    fn reaches_walked(quad: &[Vec2; 4]) -> bool {
        let close = rules::plaza();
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
                close.walkable(arena_sim::arena::Position {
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

    /// The user's Meshy planting and farm goods (ADR 0084, 0086): props
    /// without a plan, each blocking its footprint.
    const PLANTING: [&str; 9] = [
        "hay-bale",
        "hay-bales",
        "herb-bundles",
        "flower-box",
        "topiary",
        "grain-sack",
        "grain-sack-open",
        "grain-sacks",
        "well",
    ];

    #[test]
    fn landmarks_are_always_drawn_and_props_fade_first() {
        let reach = |id: &str| draw_reach(Model::named(id).size());
        let fade = crate::shadow_casters::Settings::get().fade;
        assert_eq!(reach("black-minster"), ALWAYS_REACH);
        for prop in ["hay-bale", "flower-box", "close-bench"] {
            assert_eq!(reach(prop), fade.prop_reach, "{prop}");
        }
        // Always drawn means beyond any camera, but still a fading range, so
        // landmarks share the faded models' pipelines (no second variant).
        assert!(ALWAYS_REACH * (1.0 - fade.fade_share) > 10.0 * fade.building_reach);
    }

    /// The ground and what stands round the whole close.
    const GROUNDS: [&str; 3] = ["close-ground", "crag", "precinct"];

    #[test]
    fn the_manifest_has_every_model_at_a_plausible_size() {
        for (model, size) in Model::all().map(|model| (model, model.size())) {
            if GROUNDS.contains(&model.id()) {
                assert!(size.max_element() < 260.0, "{model:?}: {size}");
                continue;
            }
            assert!(
                size.min_element() > 0.15 && size.max_element() < 40.0,
                "{model:?}: {size}"
            );
        }
        for dummy in [DUMMY, TANK_DUMMY] {
            let size = Model::named(dummy).size();
            assert!((1.6..2.5).contains(&size.y), "{dummy}: {size}");
        }
    }

    #[test]
    fn nothing_solid_reaches_where_bodies_walk() {
        for (model, transform) in buildings() {
            // Hung on a wall, over or behind everyone.
            if transform.translation.y > 0.0 {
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
            } else if model.is_low_prop() {
                // Leaves and straw droop past their middle: only that.
                vec![footprint(
                    model,
                    &transform.with_scale(transform.scale * 0.8),
                )]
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
    fn every_model_is_placed_and_everything_placed_is_a_model() {
        let file: serde_json::Value = serde_json::from_str(BUILDINGS_JSON).unwrap();
        let placed = placed_models();
        assert_eq!(
            placed.len(),
            file["buildings"].as_array().unwrap().len() + crate::stations::stations().len()
        );
        for (model, transform) in &placed {
            assert!((transform.rotation * Vec3::Y).dot(Vec3::Y) > 0.9999);
            assert!((0.5..1.5).contains(&transform.scale.x), "{model:?}");
            let at = transform.translation;
            assert!(at.is_finite() && at.xz().length() < 80.0, "{model:?} {at}");
        }
        // Nothing is downloaded or kept in the repository for nothing.
        for model in Model::all() {
            assert!(
                CODE_PLACED.contains(&model.id())
                    || placed.iter().any(|(other, _)| *other == model),
                "{model:?} stands nowhere"
            );
        }
    }

    #[test]
    fn the_trees_stand_in_their_beds() {
        // The tree's trunk and roots (what the build script measured below
        // `base.below`) stay on the bed's earth, so the bed's kerb, not the
        // tree, shows where bodies stop (art rule 7).
        let file: serde_json::Value = serde_json::from_str(MODELS_JSON).unwrap();
        let base = file[TREE]["base"]["radius"].as_f64().unwrap() as f32;
        let tree = Model::named(TREE).size();
        for bed in rules::PLANTERS {
            let radius = bed.radius as f32 / 1000.0;
            assert!(base < radius * 0.92, "base {base} m on a {radius} m bed");
            let kerb = Model::named(TREE_BED).size();
            assert!((kerb.x / 2.0 - radius).abs() < 0.05, "{kerb}");
            let transform = tree_transform(bed);
            assert!((transform.translation.y - PLANTER_HEIGHT).abs() < 1e-6);
            let front = transform.rotation * Vec3::Z;
            let toward = (world(rules::FOUNTAIN.center) - world(bed.center)).normalize();
            assert!(front.dot(toward) > 0.999, "{front} {toward}");
        }
        assert!((6.0..11.0).contains(&tree.y), "{tree}");
    }

    /// Wherever a player appears, the camera behind them hangs at its whole
    /// length, and sees the minster's door over the fountain and the tips of
    /// its spires inside the picture.
    #[test]
    fn an_arrival_sees_the_whole_front_of_the_minster() {
        let solids: Vec<crate::camera::Obstacle> = building_walls()
            .into_iter()
            .map(|[lo, hi]| {
                crate::camera::solid_wall(
                    Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo),
                )
                .1
            })
            .collect();
        let (minster, at) = buildings()
            .into_iter()
            .find(|(model, _)| model.id() == "black-minster")
            .unwrap();
        let orbit = crate::Orbit::default();
        let pitch = Look::get().arrival_pitch;
        // Half the default picture's height, as an angle.
        let half = crate::field_of_view::vertical(None) / 2.0;
        for index in 0..rules::MAX_HUB_PLAYERS as u32 {
            let focus = world(rules::spawn_point(index)) + Vec3::Y;
            let way = Vec3::new(0.0, pitch.sin(), pitch.cos());
            let eye =
                crate::camera::resolve_eye(focus, way, orbit.distance, None, 1.0 / 60.0, &solids);
            assert!(
                (eye.distance(focus) - orbit.distance).abs() < 0.01,
                "arrival {index}'s camera is held at {eye}"
            );
            let tip = Vec3::new(
                at.translation.x,
                // Its model starts 0.6 m under the ground.
                minster.size().y - 0.6,
                at.translation.z - 2.65,
            );
            let up = ((tip.y - eye.y) / (eye.z - tip.z)).atan();
            assert!(up + pitch < half, "arrival {index}: spires at {up}");
            // The door, above its step, over the fountain's bud.
            let fountain = world(rules::FOUNTAIN.center);
            let share = (eye.z - fountain.z) / (eye.z + 20.0);
            let line = eye.y + (1.2 - eye.y) * share;
            assert!(line > rules::HEART_TOP as f32 / 1000.0, "{index}: {line}");
        }
    }

    /// What holds the camera in the close: the ground, the walls and the
    /// stations, as `spawn_plaza` spawns them.
    fn camera_obstacles() -> Vec<crate::camera::Obstacle> {
        let boxed =
            |[lo, hi]: [Vec3; 2]| Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo);
        let mut all = vec![
            crate::camera::solid_floor(
                Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(240.0, 1.0, 240.0)),
            )
            .1,
        ];
        all.extend(
            building_walls()
                .into_iter()
                .map(|walls| crate::camera::solid_wall(boxed(walls)).1),
        );
        for station in crate::stations::stations() {
            all.extend(
                station
                    .model
                    .solids(&station.transform)
                    .into_iter()
                    .map(|solid| crate::camera::solid_object(boxed(solid)).1),
            );
        }
        all
    }

    /// The boxes round what is drawn taller than a head: whoever's camera is
    /// behind one sees its back and not themself.
    fn tall_things() -> Vec<(&'static str, [Vec3; 2])> {
        let mut tall = vec![(
            "the altarpiece",
            [Vec3::new(-2.0, 0.0, -44.3), Vec3::new(2.0, 3.9, -43.7)],
        )];
        for station in crate::stations::stations() {
            for solid in station.model.solids(&station.transform) {
                if solid[1].y > HEADROOM {
                    tall.push((station.model.id(), solid));
                }
            }
        }
        for (model, at) in buildings() {
            if model.is_low_prop() && model.size().y * at.scale.y > HEADROOM {
                let half = Vec3::new(model.size().x, 0.0, model.size().z) * at.scale / 2.0;
                let top = Vec3::Y * model.size().y * at.scale.y;
                tall.push((
                    model.id(),
                    [at.translation - half, at.translation + half + top],
                ));
            }
        }
        tall
    }

    /// Turning round in front of a tall thing that stands by a wall (the
    /// altarpiece under the nave's window, the mirror, the forge, the
    /// statues), the eye follows the boom: it is not left behind in the gap
    /// between the two, nor thrown about.
    #[test]
    fn turning_round_before_a_tall_thing_never_leaves_the_eye_behind_it() {
        let obstacles = camera_obstacles();
        let close = rules::plaza();
        let dt = 1.0 / 60.0;
        let mut faults = std::collections::BTreeMap::<String, (u32, f32)>::new();
        for (name, [lo, hi]) in tall_things() {
            let middle = (lo + hi) / 2.0;
            for (side, off) in [2.0_f32, 3.5, 6.0]
                .into_iter()
                .flat_map(|off| (0..8).map(move |side| (side, off)))
            {
                let way =
                    Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_4) * Vec3::Z;
                let reach = way.x.abs() * (hi.x - lo.x) / 2.0 + way.z.abs() * (hi.z - lo.z) / 2.0;
                let focus = Vec3::new(middle.x, 1.0, middle.z) + way * (reach + off);
                let at = arena_sim::arena::Position {
                    x: (focus.x * 1000.0) as i32,
                    z: (focus.z * 1000.0) as i32,
                };
                if !close.walkable(at) {
                    continue;
                }
                for (turn, pitch, zoom) in [1.0_f32, -1.0].into_iter().flat_map(|turn| {
                    [0.1_f32, 0.35, 0.7, 1.1]
                        .into_iter()
                        .flat_map(move |pitch| {
                            [6.0_f32, 13.0, 22.0]
                                .into_iter()
                                .map(move |zoom| (turn, pitch, zoom))
                        })
                }) {
                    let boom = |frame: i32| {
                        let yaw = turn * frame as f32 * std::f32::consts::TAU / 120.0;
                        Quat::from_rotation_y(yaw) * Vec3::new(0.0, pitch.sin(), pitch.cos())
                    };
                    let mut eye = None;
                    // Sliding round a station takes a few frames.
                    let mut behind = 0;
                    for frame in 0..240 {
                        let next = crate::camera::resolve_eye(
                            focus,
                            boom(frame),
                            zoom,
                            eye,
                            dt,
                            &obstacles,
                        );
                        let off_boom = 1.0 - (next - focus).normalize_or_zero().dot(boom(frame));
                        let inside = |pad: f32| {
                            (next - lo + pad).cmpgt(Vec3::ZERO).all()
                                && (hi - next + pad).cmpgt(Vec3::ZERO).all()
                        };
                        let mut fault = |what: &str, much: f32| {
                            let seen = faults.entry(format!("{name}: {what}")).or_default();
                            seen.0 += 1;
                            seen.1 = seen.1.max(much);
                        };
                        behind = if off_boom > 0.02 { behind + 1 } else { 0 };
                        if behind > 10 || off_boom > 0.1 {
                            fault("off the boom", off_boom);
                        }
                        if inside(0.0) {
                            fault("inside", 1.0);
                        }
                        eye = Some(next);
                    }
                }
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }

    #[test]
    fn planting_and_hay_are_no_building_walls() {
        let walls = building_walls();
        let mut low = 0;
        for (model, transform) in buildings() {
            if !PLANTING.contains(&model.id()) || !model.is_low_prop() {
                continue;
            }
            low += 1;
            let middle = transform.translation + Vec3::Y * 0.2;
            assert!(
                !walls
                    .iter()
                    .any(|[lo, hi]| lo.cmplt(middle).all() && middle.cmplt(*hi).all()),
                "{model:?}"
            );
        }
        assert!(low > 15, "{low}");
    }

    /// The rules walk the areas of `town.json` (a stale plan, with
    /// `scripts/hub/build_town_plan.py` not rerun, fails here), and no body
    /// stands inside a camera wall: the boom would start inside it and
    /// collapse onto the player.
    #[test]
    fn the_plan_is_the_files_and_the_camera_keeps_out_of_where_bodies_stand() {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/hub/town.json")).unwrap();
        let close = rules::plaza();
        for (area, listed) in close.areas.iter().zip(file["areas"].as_array().unwrap()) {
            let mm = |i: usize| (listed["rect"][i].as_f64().unwrap() * 1000.0).round() as i32;
            assert_eq!(
                [area.min.x, area.min.z, area.max.x, area.max.z],
                [mm(0), mm(1), mm(2), mm(3)],
            );
        }
        for solid in building_walls()
            .into_iter()
            .filter(|[lo, _]| lo.y < HEADROOM)
        {
            assert!(
                !reaches_walked(&box_quad(solid)),
                "camera wall {solid:?} reaches where bodies walk"
            );
        }
    }

    /// Nothing but its own blocks stands within two metres of a station's
    /// front, across the whole of it.
    #[test]
    fn the_ground_before_the_stations_is_clear() {
        for station in crate::stations::stations() {
            let half = station.model.size() / 2.0;
            for ahead in [0.6, 1.3, 2.0] {
                for side in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                    let at = station.transform * Vec3::new(side * half.x, 0.0, half.z + ahead);
                    assert!(
                        rules::plaza().walkable(arena_sim::arena::Position {
                            x: (at.x * 1000.0) as i32,
                            z: (at.z * 1000.0) as i32,
                        }),
                        "{} {at}",
                        station.id
                    );
                }
            }
        }
    }
}
