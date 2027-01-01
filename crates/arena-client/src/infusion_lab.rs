//! The infusion lab ([ADR 0206](../../../docs/decisions/0206-an-infusion-lab.md)):
//! a held weapon and its infusion alone, close up, over a background chosen
//! for the test, in the real renderer. A development page
//! (`web/dev/infusions.html`, started by `scripts/infusion-lab.sh`) says
//! what to show and sends edited looks, shaders and textures as they are
//! saved; no page of the game does, so a player never gets here.
//!
//! It is an app of its own rather than the client with most of it switched
//! off: no match, hub, fighters, HUD or arena is ever made. What draws the
//! picture is the game's own: camera, lights, bloom, tone mapping,
//! `weapon_glow` and the effects' particles, ribbons and lights.
use arena_sim::TICKS_PER_SECOND;
use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{EnvironmentMapLight, NotShadowCaster, Skybox};
use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    FighterVisual, Practice, appearance, field_of_view, gpu_textures, graphics, haze,
    held_weapon::HeldWeapon,
    lighting, loading, palette, platform,
    sky::Sky,
    spell_vfx::{self, registry::Registry},
    startup, stature, textures,
    weapon_glow::{self, OwnGlow},
};

mod motion;
mod page;
pub(crate) mod reload;

pub(crate) use page::asked;
#[cfg(feature = "live-data")]
pub(crate) use page::parse;

use motion::Motion;

/// How high (m) a weapon's grip is over the floor.
const HAND: f32 = 1.0;
/// Half the floor's side (m).
const FLOOR_HALF: f32 = 48.0;
/// How far off a stone background's walls stand (m), farther than the game's
/// camera, and how high they go.
const WALLS: f32 = 14.0;
const WALL_HIGH: f32 = 24.0;
/// Weapons a row of the picture of every infusion.
const COLUMNS: usize = 8;

/// What the page wants to see, all of it each time anything changes.
#[derive(Resource, Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wish {
    /// The infusion, or none: the bare weapon.
    glow: Option<String>,
    /// Every infusion at once, in rows.
    all: bool,
    /// The weapon model's served path.
    weapon: String,
    background: Background,
    /// The key light off, as in a wall's shadow.
    shade: bool,
    motion: Motion,
    /// Times real time.
    speed: f64,
    paused: bool,
    /// The camera's turn and height over the horizon (radians) and its
    /// distance (m).
    view: [f32; 3],
    /// How many single swings, single frames and new starts were asked for
    /// so far: each one more is one to do.
    swings: u32,
    steps: u32,
    restarts: u32,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            glow: None,
            all: false,
            weapon: "weapons/moonlit-voidblade.glb".into(),
            background: Background::Dark,
            shade: false,
            motion: Motion::Still,
            speed: 1.0,
            paused: false,
            view: [0.0, 0.3, 1.0],
            swings: 0,
            steps: 0,
            restarts: 0,
        }
    }
}

/// What stands behind the weapon.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Background {
    /// Nothing but a neutral tone.
    #[default]
    Dark,
    Grey,
    /// Pale stone, the hardest on a light.
    Pale,
    /// The arena's own dark flagstones.
    Stone,
    /// The arena's sand under its painted sky.
    Arena,
}

impl Background {
    /// The floor: its texture, the metres of a repeat, and its tint.
    fn floor(self) -> Option<(&'static str, f32, palette::Swatch)> {
        match self {
            Self::Dark | Self::Grey => None,
            Self::Pale => Some((textures::STONE_WALL_PATH, 6.0, palette::SAND_8)),
            Self::Stone => Some((textures::FLOOR_PATH, textures::FLOOR_TILE, palette::STONE_3)),
            Self::Arena => Some((textures::SAND_PATH, 6.0, palette::SAND_8)),
        }
    }

    /// What is seen past the floor, where the sky is not.
    fn far(self) -> Color {
        palette::color(match self {
            // The swatches with next to no tint.
            Self::Dark => palette::ASH_1,
            Self::Grey => palette::HAIR_GREY,
            Self::Pale => palette::SAND_6,
            Self::Stone => palette::NIGHT_2,
            Self::Arena => palette::SKY_7,
        })
    }
}

/// A floor or wall of the lab, shown with its background.
#[derive(Component)]
struct Slab {
    background: Background,
    /// Where it stands (m) along a run: a wall across its way goes with it,
    /// the others go by.
    ahead: Option<f32>,
}

/// Where a weapon stands: its place in the rows; what hangs from it moves.
#[derive(Component)]
struct Stand {
    place: Vec3,
    /// The infusion shown there, for its label.
    glow: Option<String>,
}

/// The lab's running state.
#[derive(Resource, Default)]
struct Stage {
    /// What stands there now: the weapon and whether every infusion does.
    built: Option<(String, bool)>,
    /// Lowest and highest point of the weapon from its grip, once loaded.
    reach: Option<[f32; 2]>,
    /// Seconds into the motion, and into a single swing.
    clock: f32,
    swing: Option<f32>,
    /// How far (m) a run has come.
    gone: f32,
    swings: u32,
    steps: u32,
    restarts: u32,
    /// The page was told that the weapon stands there.
    told: bool,
    /// The labels last told.
    labels: Vec<[f32; 2]>,
}

/// The arena's sky once it is in: what to hang on the camera.
#[derive(Resource, Default)]
struct Day(Option<(Skybox, Option<EnvironmentMapLight>)>);

/// The lab's app: what draws an infusion in the game, and nothing else.
pub(crate) fn build(app: &mut App, assets: &str, plugins: bevy::app::PluginGroupBuilder) {
    gpu_textures::read_from(app, assets);
    app.insert_resource(crate::practice_window_settings(cfg!(
        target_arch = "wasm32"
    )))
    .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
    .insert_resource(graphics::shadow_map())
    .insert_resource(GlobalAmbientLight::default())
    .init_resource::<ClearColor>()
    .init_resource::<textures::MipQueue>()
    .init_resource::<crate::occlusion::Baked>()
    .init_resource::<Practice>()
    .init_resource::<appearance::Desired>()
    .init_resource::<stature::Statures>()
    .init_resource::<spell_vfx::palms::Palms>()
    .init_resource::<spell_vfx::candles::Candles>()
    .init_resource::<startup::State>()
    .init_resource::<Sky>()
    .init_resource::<Wish>()
    .init_resource::<Stage>()
    .init_resource::<Day>()
    .add_plugins(plugins)
    .add_plugins((
        gpu_textures::GpuTexturesPlugin,
        loading::GpuPacingPlugin,
        spell_vfx::fx::FxPlugin,
        weapon_glow::WeaponGlowPlugin,
        crate::character_light::CharacterLightPlugin,
        crate::quick_shading::QuickShadingPlugin,
        field_of_view::FieldOfViewPlugin,
        reload::ReloadPlugin::Lab,
    ))
    .add_systems(Startup, setup)
    .add_systems(
        PreUpdate,
        (
            page::read,
            keep_time,
            graphics::apply,
            lighting::read_settings.pipe(lighting::apply),
            light,
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            stand,
            (
                textures::attach_arena_textures,
                textures::mip_model_textures,
            )
                .chain(),
            weapon_glow::dress,
            measure,
            pose,
            look,
        )
            .chain(),
    )
    .add_systems(
        PostUpdate,
        (
            textures::hold_until_prepared.after(bevy::asset::AssetEventSystems),
            (weapon_glow::follow, spell_vfx::draw, label)
                .chain()
                .after(bevy::transform::TransformSystems::Propagate)
                .after(bevy::camera::CameraUpdateSystems)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        ),
    );
}

fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sky: ResMut<Sky>,
) {
    sky.load_day(&server, crate::sky::PATH);
    commands.insert_resource(graphics::CharacterMeshes::new(&mut meshes));
    spell_vfx::spawn(&mut commands, &mut meshes, &mut materials);
    let mut sets = Vec::new();
    for background in [Background::Pale, Background::Stone, Background::Arena] {
        let Some((path, tile, tint)) = background.floor() else {
            continue;
        };
        let material = materials.add(StandardMaterial {
            base_color: palette::color(tint),
            perceptual_roughness: 0.92,
            ..default()
        });
        sets.push((path, vec![material.clone()]));
        let side = FLOOR_HALF * 2.0;
        let mut slabs = vec![(Vec3::NEG_Y * 0.1, Vec3::new(side, 0.2, side), None)];
        // Stone behind it from every side; the arena has its sky.
        if background != Background::Arena {
            for at in [-WALLS, WALLS] {
                let up = WALL_HIGH * 0.5;
                slabs.push((
                    Vec3::new(0.0, up, at),
                    Vec3::new(side, WALL_HIGH, 0.2),
                    None,
                ));
                slabs.push((
                    Vec3::new(at, up, 0.0),
                    Vec3::new(0.2, WALL_HIGH, WALLS * 2.0),
                    Some(at),
                ));
            }
        }
        for (at, size, ahead) in slabs {
            let slab = Transform::from_translation(at).with_scale(size);
            commands.spawn((
                Slab { background, ahead },
                Mesh3d(meshes.add(textures::tiled_cube(&slab, tile))),
                MeshMaterial3d(material.clone()),
                slab,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
    commands.insert_resource(textures::ArenaTextures::load(&server, sets, []));
    commands.spawn((
        lighting::ArenaLight::Key,
        DirectionalLight::default(),
        graphics::Shadows::High.cascades(),
        Transform::default(),
    ));
    if !graphics::one_directional_light() {
        commands.spawn((
            lighting::ArenaLight::Fill,
            DirectionalLight::default(),
            Transform::default(),
        ));
    }
    // Whoever holds them all, not drawn: the effects ask where its feet are.
    commands.spawn((
        FighterVisual(0),
        Transform::from_translation(BEARER),
        Visibility::default(),
    ));
    // The game's camera (`setup` in scene_setup.rs).
    let mut camera = commands.spawn((
        Camera3d::default(),
        bevy::camera::Hdr,
        Tonemapping::Reinhard,
        bevy::render::view::ColorGrading::default(),
        graphics::arena_exposure(),
        platform::read_graphics().msaa(),
        haze::mist(false),
        graphics::light_grid(),
        Transform::default(),
    ));
    if !graphics::webgl2() {
        camera.insert(bevy::pbr::ScreenSpaceTransmission {
            steps: 1,
            quality: bevy::pbr::ScreenSpaceTransmissionQuality::Low,
        });
    }
}

/// Where the bearer's feet are: behind the weapon as the camera first sees
/// it, so the infusion's light, turned away from them, comes forward.
const BEARER: Vec3 = Vec3::new(0.0, 0.0, -0.35);

/// Slows, stops and steps the clock everything runs by: the motion, the
/// shaders and the effects.
fn keep_time(
    wish: Res<Wish>,
    mut stage: ResMut<Stage>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut time: ResMut<Time>,
) {
    let speed = wish.speed.clamp(0.0, 4.0);
    if virtual_time.relative_speed_f64() != speed {
        virtual_time.set_relative_speed_f64(speed);
    }
    if wish.paused != virtual_time.is_paused() {
        if wish.paused {
            virtual_time.pause();
        } else {
            virtual_time.unpause();
        }
    }
    if stage.steps < wish.steps {
        // One a frame: each is drawn.
        stage.steps += 1;
        if wish.paused {
            virtual_time.advance_by(std::time::Duration::from_secs_f64(1.0 / 60.0));
            *time = virtual_time.as_generic();
        }
    }
}

/// The background's far colour, its sky and floor, and the key light off in
/// the shade. After `lighting::apply`, which sets the arena's.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn light(
    mut commands: Commands,
    wish: Res<Wish>,
    server: Res<AssetServer>,
    mut sky: ResMut<Sky>,
    mut day: ResMut<Day>,
    mut images: ResMut<Assets<Image>>,
    mut held: ResMut<textures::MipQueue>,
    mut far: ResMut<ClearColor>,
    mut lights: Query<(&lighting::ArenaLight, &mut DirectionalLight)>,
    mut slabs: Query<(&Slab, &mut Visibility)>,
    cameras: Query<(Entity, Has<Skybox>), With<Camera3d>>,
) {
    far.0 = wish.background.far();
    if wish.shade {
        for (role, mut light) in &mut lights {
            if matches!(role, lighting::ArenaLight::Key) {
                light.illuminance = 0.0;
            }
        }
    }
    for (slab, mut visibility) in &mut slabs {
        visibility.set_if_neq(if slab.background == wish.background {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if let Some(settled) = sky.settle_day(&server, &mut images, &mut held) {
        // It lights the weapon over every background, as in the arena.
        if let Some(light) = &settled.1 {
            for (camera, _) in &cameras {
                commands.entity(camera).insert(light.clone());
            }
        }
        day.0 = Some(settled);
    }
    let shown = wish.background == Background::Arena;
    if let Some((skybox, _)) = &day.0 {
        for (camera, has) in &cameras {
            if shown && !has {
                commands.entity(camera).insert(skybox.clone());
            } else if !shown && has {
                commands.entity(camera).remove::<Skybox>();
            }
        }
    }
}

/// Every infusion to show, in the file's order, or the one asked for.
fn shown(wish: &Wish, registry: &Registry) -> Vec<Option<String>> {
    if wish.all {
        registry
            .glows()
            .iter()
            .map(|glow| Some(glow.id.clone()))
            .collect()
    } else {
        vec![wish.glow.clone()]
    }
}

/// How far apart the weapons of the rows stand (m), beside and over each
/// other, for one `reach` tall in all.
fn apart(reach: [f32; 2]) -> Vec2 {
    let tall = (reach[1] - reach[0]).max(0.3);
    Vec2::new(0.22 + 0.3 * tall, 0.15 + 1.1 * tall)
}

/// Where weapon `k` of `count` stands: in rows from the top left.
fn place(k: usize, count: usize, reach: [f32; 2]) -> Vec3 {
    let columns = count.clamp(1, COLUMNS);
    let rows = count.div_ceil(columns);
    let apart = apart(reach);
    // The last row may be short: it stands in the middle too.
    let here = (count - k / columns * columns).min(columns);
    let across = (k % columns) as f32 - (here - 1) as f32 * 0.5;
    let up = (rows - 1 - k / columns) as f32;
    Vec3::new(across * apart.x, HAND + up * apart.y, 0.0)
}

/// What the camera looks at: the middle of the weapon, or of all of them.
fn middle(count: usize, reach: [f32; 2]) -> Vec3 {
    let rows = count.div_ceil(COLUMNS).max(1);
    let up = (rows - 1) as f32 * apart(reach).y;
    Vec3::Y * (HAND + up * 0.5 + (reach[0] + reach[1]) * 0.5)
}

/// The reach a weapon is thought to have until its model is in.
const UNKNOWN: [f32; 2] = [-0.14, 0.43];

/// Puts up the weapons asked for, and gives each its infusion. A change of
/// infusion alone keeps the weapon.
fn stand(
    mut commands: Commands,
    wish: Res<Wish>,
    server: Res<AssetServer>,
    mut stage: ResMut<Stage>,
    mut stands: Query<(Entity, &mut Stand)>,
    mut own: Query<&mut OwnGlow>,
) {
    let wanted = shown(&wish, Registry::embedded());
    let same = stage.built.as_ref() == Some(&(wish.weapon.clone(), wish.all))
        && stands.iter().count() == wanted.len();
    if same {
        if !wish.all
            && let (Ok((_, mut stand)), Ok(mut own)) = (stands.single_mut(), own.single_mut())
            && own.0 != wish.glow
        {
            own.0.clone_from(&wish.glow);
            stand.glow.clone_from(&wish.glow);
        }
        return;
    }
    for (entity, _) in &stands {
        commands.entity(entity).despawn();
    }
    if stage.built.as_ref().is_none_or(|was| was.0 != wish.weapon) {
        stage.reach = None;
    }
    stage.told = false;
    stage.built = Some((wish.weapon.clone(), wish.all));
    let model = server.load(GltfAssetLabel::Scene(0).from_asset(wish.weapon.clone()));
    let reach = stage.reach.unwrap_or(UNKNOWN);
    let count = wanted.len();
    for (k, glow) in wanted.into_iter().enumerate() {
        let at = place(k, count, reach);
        let hand = commands
            .spawn((
                Stand {
                    place: at,
                    glow: glow.clone(),
                },
                Transform::from_translation(at),
                Visibility::default(),
            ))
            .id();
        commands.spawn((
            WorldAssetRoot(model.clone()),
            ChildOf(hand),
            // Its flat to the camera: a weapon is thin along its own X.
            Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            Visibility::Inherited,
            HeldWeapon::free(hand, wish.weapon.clone()),
            OwnGlow(glow),
        ));
    }
}

/// Measures the weapon once its model is in, and says so to the page, which
/// comes as close as fits it.
fn measure(
    mut stage: ResMut<Stage>,
    weapons: Query<(Entity, &GlobalTransform), With<HeldWeapon>>,
    children: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform), With<MeshMaterial3d<StandardMaterial>>>,
    mut stands: Query<&mut Stand>,
) {
    if stage.told {
        return;
    }
    if stage.reach.is_none() {
        let Some((weapon, root)) = weapons.iter().next() else {
            return;
        };
        let from_world = root.affine().inverse();
        let mut reach = [f32::INFINITY, f32::NEG_INFINITY];
        for (bounds, at) in children
            .iter_descendants(weapon)
            .filter_map(|part| meshes.get(part).ok())
        {
            for corner in 0..8 {
                let sign = |bit: u32| if corner >> bit & 1 == 0 { -1.0 } else { 1.0 };
                let half = Vec3::from(bounds.half_extents) * Vec3::new(sign(0), sign(1), sign(2));
                let p = at.transform_point(Vec3::from(bounds.center) + half);
                let y = from_world.transform_point3(p).y;
                reach = [reach[0].min(y), reach[1].max(y)];
            }
        }
        if reach[1] <= reach[0] {
            return;
        }
        stage.reach = Some(reach);
        let count = stands.iter().count();
        // As spawned: from the top left, in order.
        let mut order: Vec<Mut<Stand>> = stands.iter_mut().collect();
        order.sort_by(|a, b| {
            (b.place.y.total_cmp(&a.place.y)).then(a.place.x.total_cmp(&b.place.x))
        });
        for (k, stand) in order.iter_mut().enumerate() {
            stand.place = place(k, count, reach);
        }
    }
    let Some([low, high]) = stage.reach else {
        return;
    };
    let count = stands.iter().count();
    let apart = apart([low, high]);
    let wide = (count.min(COLUMNS) - 1) as f32 * apart.x + 0.4;
    let tall = (count.div_ceil(COLUMNS) - 1) as f32 * apart.y + high - low;
    page::tell(&serde_json::json!({
        "standing": {
            "wide": wide,
            "tall": tall,
            "glows": Registry::embedded().glows().iter().map(|glow| &glow.id).collect::<Vec<_>>(),
        }
    }));
    stage.told = true;
}

/// Moves the weapons, and in a run everything with them but the floor and
/// the walls beside it, which go by in whole tiles.
#[allow(clippy::type_complexity)]
fn pose(
    wish: Res<Wish>,
    time: Res<Time>,
    mut stage: ResMut<Stage>,
    mut stands: Query<(&Stand, &mut Transform)>,
    mut feet: Query<&mut Transform, (With<FighterVisual>, Without<Stand>)>,
    mut slabs: Query<(&Slab, &mut Transform), (Without<Stand>, Without<FighterVisual>)>,
) {
    let dt = time.delta_secs();
    if stage.restarts != wish.restarts {
        stage.restarts = wish.restarts;
        stage.clock = 0.0;
        stage.gone = 0.0;
        stage.swing = None;
    }
    if stage.swings != wish.swings {
        stage.swings = wish.swings;
        stage.swing = Some(0.0);
    }
    stage.clock += dt;
    if let Some(swing) = &mut stage.swing {
        *swing += dt;
        if *swing >= motion::SWING {
            stage.swing = None;
        }
    }
    if wish.motion == Motion::Run {
        stage.gone += motion::RUN_SPEED * dt;
        // Far out the numbers grow coarse; back to the start in time.
        if stage.gone > 2_000.0 {
            stage.gone = 0.0;
        }
    }
    let along = Vec3::X * stage.gone;
    let moved = match stage.swing {
        Some(at) => motion::swing(at),
        None => wish.motion.at(stage.clock),
    };
    for (stand, mut transform) in &mut stands {
        let at = Transform::from_translation(stand.place + along) * moved;
        if *transform != at {
            *transform = at;
        }
    }
    for mut transform in &mut feet {
        transform.translation = BEARER + along;
    }
    for (slab, mut transform) in &mut slabs {
        if let Some((_, tile, _)) = slab.background.floor() {
            transform.translation.x = match slab.ahead {
                Some(ahead) => stage.gone + ahead,
                None => (stage.gone / tile).floor() * tile,
            };
        }
    }
}

/// Where the camera stands for `view` ([`Wish::view`]) round `middle`.
fn eye(view: [f32; 3], middle: Vec3) -> Transform {
    let [yaw, pitch, distance] = view;
    let out = Quat::from_rotation_y(yaw) * Vec3::new(0.0, pitch.sin(), pitch.cos());
    let mut at = middle + out * distance.max(0.05);
    // Never under the floor.
    at.y = at.y.max(0.05);
    Transform::from_translation(at).looking_at(middle, Vec3::Y)
}

fn look(
    wish: Res<Wish>,
    stage: Res<Stage>,
    stands: Query<&Stand>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    let middle = middle(stands.iter().count(), stage.reach.unwrap_or(UNKNOWN));
    let wanted = eye(wish.view, middle + Vec3::X * stage.gone);
    for mut camera in &mut cameras {
        camera.set_if_neq(wanted);
    }
}

/// Tells the page where each weapon of the rows stands in the picture, as
/// shares of its width and height, for their names.
fn label(
    wish: Res<Wish>,
    mut stage: ResMut<Stage>,
    stands: Query<&Stand>,
    cameras: Query<(&Camera, &GlobalTransform)>,
) {
    let mut names = Vec::new();
    let mut labels = Vec::new();
    if wish.all
        && let Ok((camera, at)) = cameras.single()
        && let Some(size) = camera.logical_viewport_size()
    {
        let low = stage.reach.unwrap_or(UNKNOWN)[0] - 0.05;
        for stand in &stands {
            let foot = stand.place + Vec3::new(stage.gone, low, 0.0);
            if let (Some(glow), Ok(p)) = (&stand.glow, camera.world_to_viewport(at, foot)) {
                names.push(glow.clone());
                labels.push((p / size).to_array());
            }
        }
    }
    if stage.labels != labels {
        let told: Vec<_> = names.iter().zip(&labels).collect();
        page::tell(&serde_json::json!({ "labels": told }));
        stage.labels = labels;
    }
}

#[cfg(test)]
mod tests;
