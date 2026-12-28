//! One arena map in memory at a time ([ADR 0201](../../../docs/decisions/0201-one-map-at-a-time.md)).
//!
//! Everything only an arena map draws belongs to its package: the venue's
//! entities, materials and textures, its props and the day sky. The package
//! is loaded when a match or practice needs it, behind the page's loading
//! screen, and dropped as a whole when the player goes to the hub or the
//! launcher. The next one starts only when the last has left the graphics
//! card. Characters, spells and the hub are nobody's package and stay.
//!
//! On WebGPU dropping a texture's handle frees nothing until the browser's
//! garbage collector happens to run (`Drop` does nothing in wgpu's WebGPU
//! backend), so the render world keeps the package's textures by name and
//! destroys them itself a few frames after the last draw that used them.
//! Only textures on the package's own list are ever destroyed.
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use bevy::{
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp, mesh::allocator::MeshAllocator,
        render_asset::RenderAssets, render_resource::Texture, texture::GpuImage,
    },
};

use crate::arena_scene::models::Models;
use crate::{ActiveMap, Net, hub, platform, props, sky, textures, venue};

/// Frames between a texture's last use and its destruction: the frame that
/// drew it has certainly been submitted.
const REST_FRAMES: u8 = 4;
/// Textures destroyed in one frame, so that freeing never bursts.
const DESTROYED_A_FRAME: usize = 4;
/// Never trap the player: a package that will not go is given up on.
const MAX_FREEING_SECONDS: f32 = 5.0;

/// What the scene needs of the package now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    /// The map in [`ActiveMap`].
    Map,
    /// None: the hub or the page's launcher is in front.
    Nothing,
    /// Whatever there is: the match is still being joined, or the Proving
    /// Ground stands on ground of its own.
    Same,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Empty,
    /// Loaded, or loading: the package of the map with this identity.
    Standing(u64),
    Freeing {
        frames: u8,
        seconds: f32,
    },
}

#[derive(Resource, Default)]
pub(crate) struct Package {
    stage: Stage,
    wanted: bool,
    /// Every texture of the package, by name: what may be destroyed.
    images: HashSet<AssetId<Image>>,
    /// The hub's textures, only to be counted.
    hub_images: HashSet<AssetId<Image>>,
}

impl Package {
    /// Whether the scene needs a map, standing already or not.
    pub(crate) fn wanted(&self) -> bool {
        self.wanted
    }
    /// The identity of the map that stands, if it is the one needed.
    pub(crate) fn standing(&self) -> Option<u64> {
        match self.stage {
            Stage::Standing(id) => Some(id),
            _ => None,
        }
    }
}

fn need(
    net: Option<&Net>,
    hub: Option<&hub::Hub>,
    practice: Option<&crate::Practice>,
    lab: bool,
) -> Need {
    if practice.is_some_and(|practice| practice.zone.is_some()) {
        return Need::Same;
    }
    if hub.is_some_and(hub::Hub::active) {
        return Need::Nothing;
    }
    match net.and_then(|net| net.session.as_ref()) {
        Some(session) if session.is_hub() => Need::Nothing,
        Some(session) if session.map_hash().is_some() => Need::Map,
        Some(_) => Need::Same,
        None if lab || platform::wants_arena() => Need::Map,
        None => Need::Nothing,
    }
}

/// Loads and frees the package as the scene needs it, before
/// `rebuild_venue` builds the map's geometry with it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn drive(
    mut commands: Commands,
    mut package: ResMut<Package>,
    mut map: ResMut<ActiveMap>,
    (net, hub, practice, lab): (
        Option<Res<Net>>,
        Option<Res<hub::Hub>>,
        Option<Res<crate::Practice>>,
        Option<Res<crate::vfx_lab::Lab>>,
    ),
    time: Res<Time>,
    server: Res<AssetServer>,
    (mut meshes, mut materials, mut images): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<Image>>,
    ),
    (mut textures, mut props, mut scene_models, mut sky, mut mips, mut baked): (
        ResMut<textures::ArenaTextures>,
        ResMut<props::PropModels>,
        ResMut<Models>,
        ResMut<sky::Sky>,
        ResMut<textures::MipQueue>,
        ResMut<crate::occlusion::Baked>,
    ),
    assets: Option<Res<venue::VenueAssets>>,
    venue: Query<Entity, With<venue::VenueEntity>>,
    on_card: Option<Res<Resident>>,
) {
    let need = need(
        net.as_deref(),
        hub.as_deref(),
        practice.as_deref(),
        lab.is_some(),
    );
    let wanted = match need {
        Need::Map => true,
        Need::Nothing => false,
        Need::Same => package.wanted,
    };
    if package.wanted != wanted {
        package.wanted = wanted;
    }
    match package.stage {
        Stage::Empty if wanted => {
            let assets = venue::VenueAssets::new(&mut meshes, &mut materials, &mut images, &map.0);
            load_textures(&mut textures, &server, &assets, &map);
            sky.load_day(&server, map.scene().map_or(sky::PATH, |scene| &scene.sky));
            package.images = assets.images().chain(textures.images()).collect();
            commands.insert_resource(assets);
            package.stage = Stage::Standing(map.id());
            // The venue is built from it this frame (`rebuild_venue`).
            map.set_changed();
        }
        Stage::Standing(id) if need != Need::Same && (!wanted || id != map.id()) => {
            for entity in &venue {
                commands.entity(entity).despawn();
            }
            commands.remove_resource::<venue::VenueAssets>();
            *textures = textures::ArenaTextures::default();
            props.clear();
            scene_models.clear();
            sky.drop_day();
            mips.forget(&package.images);
            baked.forget(&package.images);
            package.stage = Stage::Freeing {
                frames: 0,
                seconds: 0.0,
            };
        }
        Stage::Standing(_) => {
            // The editor may give a plain map stands, which need textures.
            if map.is_changed()
                && textures.progress().1 == 0
                && let Some(assets) = &assets
            {
                load_textures(&mut textures, &server, assets, &map);
                let added: Vec<_> = textures.images().collect();
                package.images.extend(added);
            }
            let missing: Vec<_> = sky
                .day_images()
                .filter(|id| !package.images.contains(id))
                .collect();
            package.images.extend(missing);
        }
        Stage::Freeing { frames, seconds } => {
            let seconds = seconds + time.delta_secs().min(0.1);
            let gone = package.images.iter().all(|&id| !images.contains(id))
                && on_card.is_none_or(|on_card| on_card.map_textures() == 0);
            if (gone && frames >= REST_FRAMES) || seconds > MAX_FREEING_SECONDS {
                if !gone {
                    warn!("Part of the last map could not be freed");
                }
                package.images.clear();
                package.stage = Stage::Empty;
            } else {
                package.stage = Stage::Freeing {
                    frames: frames.saturating_add(1),
                    seconds,
                };
            }
        }
        Stage::Empty => {}
    }
}

/// The surfaces' textures, for a map that shows any.
fn load_textures(
    textures: &mut textures::ArenaTextures,
    server: &AssetServer,
    assets: &venue::VenueAssets,
    map: &ActiveMap,
) {
    if map.0.walls.is_none() {
        *textures = textures::ArenaTextures::load(server, assets.texture_sets(), []);
    }
}

/// Lists textures that come out of model files with their owner: a map's
/// props and its own models while one stands, and the hub's, which a map's
/// models may share and which are never destroyed.
pub(crate) fn list_model_textures(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut package: ResMut<Package>,
) {
    let package = package.bypass_change_detection();
    for event in events.read() {
        match event {
            AssetEvent::Added { id } => {
                let Some(path) = server.get_path(*id) else {
                    continue;
                };
                if path.path().starts_with("props") || path.path().starts_with("arenas") {
                    // Also one that arrives as its map leaves.
                    if package.stage != Stage::Empty {
                        package.images.insert(*id);
                    }
                } else if path.path().starts_with("hub") || path.path() == sky::DUSK_PATH {
                    package.hub_images.insert(*id);
                }
            }
            AssetEvent::Removed { id } => {
                package.hub_images.remove(id);
            }
            _ => {}
        }
    }
}

/// Tells the server once a connection that this client has the match's map
/// on the screen: the match may be waiting for it.
pub(crate) fn report_loaded(net: Option<ResMut<Net>>, startup: Res<crate::startup::State>) {
    let Some(mut net) = net else {
        return;
    };
    let loaded = startup.ready() && startup.map_loaded();
    if let Some(session) = net.bypass_change_detection().session.as_mut()
        && let Some(frame) = session.report_loaded(loaded)
    {
        platform::send_network(&frame);
    }
}

/// What is on the graphics card, by owner, for `?debug`: read from the
/// render world, which keeps it, through shared atomics.
#[derive(Resource, Clone, Default)]
pub(crate) struct Resident(Arc<[AtomicU64; 8]>);

const MAP: usize = 0;
const HUB: usize = 2;
const SHARED: usize = 4;
const MESHES: usize = 6;

impl Resident {
    fn set(&self, at: usize, (count, bytes): (u64, u64)) {
        self.0[at].store(count, Ordering::Relaxed);
        self.0[at + 1].store(bytes, Ordering::Relaxed);
    }
    pub(crate) fn map_textures(&self) -> u64 {
        self.0[MAP].load(Ordering::Relaxed)
    }
    pub(crate) fn json(&self) -> String {
        let pair = |at: usize, what: &str| {
            format!(
                r#"{{"{what}":{},"bytes":{}}}"#,
                self.0[at].load(Ordering::Relaxed),
                self.0[at + 1].load(Ordering::Relaxed),
            )
        };
        format!(
            r#"{{"map":{},"hub":{},"shared":{},"meshes":{}}}"#,
            pair(MAP, "textures"),
            pair(HUB, "textures"),
            pair(SHARED, "textures"),
            pair(MESHES, "slabs"),
        )
    }
}

/// Bytes a texture takes on the card, all its mips and layers.
fn texture_bytes(image: &GpuImage) -> u64 {
    let descriptor = &image.texture_descriptor;
    let block = u64::from(descriptor.format.block_copy_size(None).unwrap_or(4));
    let (wide, high) = descriptor.format.block_dimensions();
    let size = descriptor.size;
    (0..descriptor.mip_level_count)
        .map(|level| {
            let across = u64::from((size.width >> level).max(1).div_ceil(wide));
            let down = u64::from((size.height >> level).max(1).div_ceil(high));
            across * down * block * u64::from(size.depth_or_array_layers)
        })
        .sum()
}

/// The package's textures as the render world holds them, and those on
/// their way out.
#[derive(Resource, Default)]
struct Textures {
    held: HashMap<AssetId<Image>, (Texture, u64)>,
    leaving: VecDeque<(u8, Texture)>,
    frame: u8,
}

fn render_side(
    mut textures: ResMut<Textures>,
    package: Extract<Res<Package>>,
    images: Res<RenderAssets<GpuImage>>,
    meshes: Option<Res<MeshAllocator>>,
    resident: Res<Resident>,
) {
    let textures = &mut *textures;
    for id in &package.images {
        let Some(image) = images.get(*id) else {
            continue;
        };
        let known = textures.held.get(id);
        if known.is_some_and(|(texture, _)| texture.id() == image.texture.id()) {
            continue;
        }
        let bytes = texture_bytes(image);
        if let Some((replaced, _)) = textures.held.insert(*id, (image.texture.clone(), bytes)) {
            textures.leaving.push_back((REST_FRAMES, replaced));
        }
    }
    let leaving = &mut textures.leaving;
    textures.held.retain(|id, (texture, _)| {
        let stays = images.get(*id).is_some();
        if !stays {
            leaving.push_back((REST_FRAMES, texture.clone()));
        }
        stays
    });
    for (frames, _) in leaving.iter_mut() {
        *frames = frames.saturating_sub(1);
    }
    for _ in 0..DESTROYED_A_FRAME {
        if leaving.front().is_none_or(|(frames, _)| *frames > 0) {
            break;
        }
        let (_, texture) = leaving.pop_front().expect("checked front");
        // WebGL2 frees a texture when its last handle is dropped, as here.
        if !crate::graphics::webgl2() {
            texture.destroy();
        }
    }
    let held = textures
        .held
        .values()
        .fold((0, 0), |(count, sum), (_, bytes)| (count + 1, sum + bytes));
    // What is leaving still takes its place, whatever its size.
    resident.set(MAP, (held.0 + textures.leaving.len() as u64, held.1));
    // The rest is only for the debug overlay: twice a second is enough.
    textures.frame = (textures.frame + 1) % 30;
    if textures.frame != 1 {
        return;
    }
    let (mut hub, mut shared) = ((0, 0), (0, 0));
    for (id, image) in images.iter() {
        if textures.held.contains_key(&id) {
            continue;
        }
        let owner = if package.hub_images.contains(&id) {
            &mut hub
        } else {
            &mut shared
        };
        owner.0 += 1;
        owner.1 += texture_bytes(image);
    }
    resident.set(HUB, hub);
    resident.set(SHARED, shared);
    if let Some(meshes) = meshes {
        resident.set(MESHES, (meshes.slab_count() as u64, meshes.slabs_size()));
    }
}

pub(crate) struct MapPackagePlugin;
impl Plugin for MapPackagePlugin {
    fn build(&self, app: &mut App) {
        let resident = Resident::default();
        app.init_resource::<Package>()
            .init_resource::<textures::ArenaTextures>()
            .insert_resource(resident.clone());
        // Without a renderer (tests, headless) nothing is on any card.
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(resident)
                .init_resource::<Textures>()
                .add_systems(ExtractSchedule, render_side);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena_scene::{Front, Scene};

    /// The package alone, without a renderer; textures are not found, as
    /// after a failed download, and must be freed all the same.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::world_serialization::WorldSerializationPlugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<bevy::gltf::Gltf>()
        .init_resource::<Package>()
        .init_resource::<ActiveMap>()
        .init_resource::<crate::Orbit>()
        .init_resource::<textures::ArenaTextures>()
        .init_resource::<textures::MipQueue>()
        .init_resource::<props::PropModels>()
        .init_resource::<sky::Sky>()
        .init_resource::<Models>()
        .init_resource::<Front>()
        .init_resource::<crate::occlusion::Baked>()
        .init_resource::<hub::Hub>()
        .add_systems(
            Update,
            (
                drive,
                crate::active_map::rebuild_venue
                    .run_if(resource_changed::<ActiveMap>)
                    .run_if(resource_exists::<venue::VenueAssets>),
                crate::arena_scene::models::load,
                crate::arena_scene::show,
            )
                .chain(),
        );
        app
    }

    /// (venue entities, meshes, materials, images)
    fn held(app: &mut App) -> [usize; 4] {
        let world = app.world_mut();
        let entities = world
            .query_filtered::<Entity, With<venue::VenueEntity>>()
            .iter(world)
            .count();
        [
            entities,
            world.resource::<Assets<Mesh>>().len(),
            world.resource::<Assets<StandardMaterial>>().len(),
            world.resource::<Assets<Image>>().len(),
        ]
    }

    fn settle(app: &mut App) {
        for _ in 0..12 {
            app.update();
        }
    }

    #[test]
    fn entering_leaving_and_entering_again_frees_everything_the_map_used() {
        let mut app = app();
        app.insert_resource(hub::Hub::standing());
        settle(&mut app);
        let empty = held(&mut app);
        assert_eq!(empty[0], 0, "no arena behind the hub");
        assert_eq!(app.world().resource::<Package>().standing(), None);
        let mut full = None;
        for round in 0..10 {
            app.insert_resource(hub::Hub::default());
            settle(&mut app);
            let id = ActiveMap::default().id();
            assert_eq!(app.world().resource::<Package>().standing(), Some(id));
            let now = held(&mut app);
            assert!(now.iter().zip(&empty).all(|(now, empty)| now > empty));
            assert_eq!(*full.get_or_insert(now), now, "round {round}");
            app.insert_resource(hub::Hub::standing());
            settle(&mut app);
            assert_eq!(held(&mut app), empty, "round {round}");
            let package = app.world().resource::<Package>();
            assert_eq!((package.stage, package.images.len()), (Stage::Empty, 0));
        }
    }

    #[test]
    fn another_map_stands_only_after_the_last_one_has_gone() {
        let mut app = app();
        settle(&mut app);
        let before = held(&mut app);
        let other = arena_map::built_in("drowned-cathedral").unwrap();
        app.insert_resource(ActiveMap::built_in(other));
        app.update();
        assert!(matches!(
            app.world().resource::<Package>().stage,
            Stage::Freeing { .. }
        ));
        assert_eq!(held(&mut app)[0], 0, "the old venue is gone first");
        settle(&mut app);
        let package = app.world().resource::<Package>();
        assert_eq!(package.standing(), Some(other.hash));
        assert!(held(&mut app)[0] > 0);
        app.insert_resource(ActiveMap::default());
        settle(&mut app);
        settle(&mut app);
        assert_eq!(held(&mut app), before);
    }

    fn cathedral() -> ActiveMap {
        ActiveMap::built_in(arena_map::built_in("drowned-cathedral").unwrap())
    }

    fn front(app: &App) -> Option<&'static Scene> {
        app.world().resource::<Front>().0
    }

    /// Ten visits to a map with a scene, from the hub and from the other
    /// map: its scene is in front only while it stands, and all goes back.
    #[test]
    fn a_scene_comes_and_goes_with_its_map() {
        let mut app = app();
        settle(&mut app);
        let colosseum = held(&mut app);
        assert!(front(&app).is_none(), "the Colosseum has none");
        app.insert_resource(hub::Hub::standing());
        settle(&mut app);
        let empty = held(&mut app);
        let own = Scene::of("drowned-cathedral").unwrap();
        for round in 0..10 {
            app.insert_resource(cathedral());
            app.insert_resource(hub::Hub::default());
            settle(&mut app);
            assert!(front(&app).is_some_and(|scene| std::ptr::eq(scene, own)));
            let world = app.world_mut();
            let mut lamps = world.query::<(&PointLight, &venue::VenueEntity)>();
            assert_eq!(lamps.iter(world).count(), own.lamps.len());
            app.insert_resource(hub::Hub::standing());
            app.update();
            assert!(front(&app).is_none(), "round {round}");
            settle(&mut app);
            assert_eq!(held(&mut app), empty, "round {round}");
        }
        app.insert_resource(ActiveMap::default());
        app.insert_resource(hub::Hub::default());
        settle(&mut app);
        assert!(front(&app).is_none());
        assert_eq!(held(&mut app), colosseum);
    }

    /// An edited map keeps its scene, and whoever draws a part of it is told
    /// that the venue was built anew.
    #[test]
    fn an_edited_map_keeps_its_scene() {
        #[derive(Resource, Default)]
        struct Told(u32);
        let mut app = app();
        app.init_resource::<Told>().add_systems(
            Last,
            (|mut told: ResMut<Told>| told.0 += 1).run_if(resource_changed::<Front>),
        );
        app.insert_resource(cathedral());
        settle(&mut app);
        let told = app.world().resource::<Told>().0;
        app.update();
        assert_eq!(app.world().resource::<Told>().0, told, "nothing changed");
        app.world_mut().resource_mut::<ActiveMap>().0.name = "Edited".into();
        app.update();
        assert!(front(&app).is_some());
        assert_eq!(app.world().resource::<Told>().0, told + 1);
    }

    /// A map's own textures may be destroyed with it, the hub's that its
    /// models share never.
    #[test]
    fn only_the_maps_own_model_textures_are_on_its_list() {
        let mut app = app();
        app.add_message::<AssetEvent<Image>>()
            .add_systems(Last, list_model_textures);
        app.insert_resource(cathedral());
        settle(&mut app);
        let server = app.world().resource::<AssetServer>().clone();
        let own: Handle<Image> = server.load("arenas/drowned-cathedral/models/textures/a.png");
        let shared: Handle<Image> = server.load("hub/models/textures/a.png");
        for id in [own.id(), shared.id()] {
            app.world_mut().write_message(AssetEvent::Added { id });
        }
        app.update();
        let package = app.world().resource::<Package>();
        assert!(package.images.contains(&own.id()));
        assert!(!package.images.contains(&shared.id()));
        assert!(package.hub_images.contains(&shared.id()));
    }

    /// An edit of the map that stands rebuilds it and loads nothing again.
    #[test]
    fn an_edited_map_keeps_its_package() {
        let mut app = app();
        settle(&mut app);
        let images = app.world().resource::<Package>().images.clone();
        app.world_mut().resource_mut::<ActiveMap>().0.name = "Edited".into();
        app.update();
        let package = app.world().resource::<Package>();
        assert_eq!(package.standing(), Some(ActiveMap::default().id()));
        assert_eq!(package.images, images);
    }
}
