//! Bevy presentation adapter for the shared arena rules. DOM integration is
//! isolated in `platform`; rules remain usable in native headless tests.
mod aiming;
mod anchor_markers;
mod animation;
mod animation_lod;
mod animation_masks;
mod appearance;
mod arena_scene;
mod audio;
mod bond_tether;
pub mod builder;
mod camera;
mod camera_shake;
mod cast_ends;
mod character;
mod character_animation;
mod character_light;
mod combat_log;
mod combat_text;
mod face;
mod field_of_view;
mod fire;
mod gpu_culling;
mod gpu_textures;
mod graphics;
mod ground_areas;
mod ground_reticle;
mod haze;
mod held_weapon;
mod heraldry;
mod hover;
mod hub;
mod humanoid;
mod infusion_lab;
mod leap;
mod lighting;
mod lightning;
mod live;
mod loading;
mod map_package;
#[cfg(test)]
mod masked_moves;
mod nameplates;
mod network;
mod occlusion;
mod outline;
mod palette;
mod pipeline_pacing;
mod prism;
mod props;
mod proving;
mod relay_thread;
mod render_counts;
pub mod scenery;
mod shade;
mod shadow_casters;
mod shoulders;
mod sky;
mod skylight;
mod spell_clips;
mod spell_vfx;
mod staff_carry;
mod stances;
mod startup;
mod stations;
mod stature;
#[cfg(not(target_arch = "wasm32"))]
pub mod still;
mod swing_clip;
mod target_marker;
mod textures;
mod vapour;
mod venue;
pub mod vfx_lab;
mod waist;
mod water;
mod weapon_glow;
mod weapon_hold;
mod worn_gear;

use arena_map::MapFile;
use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{
    ActiveCastState, ActorInput, Arena, ArenaEvent, Axes, BufferedCast, CastAction, Combatant,
    Position, Source, attack_cooldown, attack_damage, attack_range,
};
use arena_sim::classes::Class;
use arena_sim::spells::{Attack, GcdType, SpellId, SpellTarget};
use arena_sim::stats::StatPoints;
#[cfg(test)]
use arena_sim::{arena::ARENA_HASTE_PERCENTAGE, spells::calculate_gcd_ticks};
use bevy::{asset::AssetMetaCheck, core_pipeline::tonemapping::Tonemapping, prelude::*};

/// Fighters the client can draw at once: a hub world's roster (ADR 0057),
/// which is larger than a 3v3.
pub(crate) const MAX_ACTORS: usize = arena_protocol::MAX_WORLD_FIGHTERS;
/// Fighter visuals built at startup: a 3v3's. More are built only when a
/// hub world has more fighters (each is a whole procedural body the
/// animator poses every frame).
const STARTING_VISUALS: usize = 6;
/// How large a summon's placeholder body is drawn beside a player's (ADR
/// 0110), until summons have models of their own. Umbral Double's shade is
/// its owner's body at its full size (`shade`).
const SUMMON_SCALE: f32 = 0.75;

/// Builds fighter visuals for a hub world's extra fighters as they first
/// appear (up to [`MAX_ACTORS`]); they stay for later worlds. Hidden when
/// not in use, like the starting six.
fn grow_fighter_visuals(
    mut commands: Commands,
    practice: Res<Practice>,
    visuals: Query<&FighterVisual>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    character_meshes: Option<Res<graphics::CharacterMeshes>>,
    painted: Option<Res<textures::PaintedTextures>>,
) {
    let (Some(character_meshes), Some(painted)) = (character_meshes, painted) else {
        return;
    };
    let wanted = practice.arena.fighters().len().min(MAX_ACTORS);
    let built = visuals.iter().map(|visual| visual.0 + 1).max().unwrap_or(0);
    for index in built..wanted {
        let accent = material(
            &mut materials,
            palette::color(if index % 2 == 0 {
                palette::TEAL_4
            } else {
                palette::EMBER_4
            }),
        );
        let humanoid = humanoid::Humanoid::new(
            humanoid::Appearance::practice(index, accent),
            &mut materials,
            &painted,
        );
        commands
            .spawn((
                FighterVisual(index),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|parent| {
                parent
                    .spawn((
                        animation::Animator::new(index),
                        appearance::FighterBody(index),
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .with_children(|body| humanoid.spawn(body, &character_meshes, index));
            });
    }
}

#[derive(Resource)]
struct Practice {
    arena: Arena,
    /// The class the player plays in a practice round (ADR 0128): the
    /// class they chose when it is one practice offers, else the player
    /// default (slice 4.1); their teammates and opponents play the player
    /// default too, never the test class.
    player_class: Class,
    /// The player's stat points in practice (ADR 0168), kept across
    /// restarts; the arena's fighter plays them.
    player_stats: StatPoints,
    previous: Vec<Vec3>,
    movement: Vec2,
    facing: f32,
    /// Spawn headings: each unit starts facing the opposing team's spawns.
    facings: Vec<f32>,
    selected: Option<usize>,
    /// The target last frame and whether it stood: its death drops it,
    /// once (see [`Practice::drop_fallen_target`]).
    target_seen: Option<(usize, bool)>,
    cast: Option<SpellId>,
    /// The unit `cast` goes at instead of the selection (input field 26,
    /// rites): a rite names it, and the selection stays as it is.
    cast_target: Option<usize>,
    /// The attack input of a class with a weapon (ADR 0125): engage the
    /// selected enemy on the next tick (a caster's attack input is a
    /// `cast` of its basic spell).
    attack: bool,
    /// A ground spell to cast at a point on the next tick (ADR 0101).
    cast_at: Option<(SpellId, Position)>,
    /// The ground spell being aimed (ADR 0101).
    aim: aiming::Aim,
    /// Where the cursor meets the floor while aiming, and whether the aimed
    /// spell may be placed there (in range, open floor, in sight).
    aim_point: Option<(Position, bool)>,
    /// Aiming ended in a cast on the last frame: an Escape the page sent
    /// while its state still said "aiming" is not meant for that cast.
    aim_confirmed: bool,
    /// "Stop casting" was pressed: cancel the active cast on the next tick.
    stop_cast: bool,
    /// A buff the player cancels on the next tick (ADR 0146).
    cancel_aura: Option<SpellId>,
    /// The player's cast buffer in ticks (ADR 0058), from the settings.
    cast_buffer_ticks: u8,
    jump: bool,
    feedback: &'static str,
    /// Active spell lightning bolts currently on screen.
    zaps: Vec<lightning::Zap>,
    /// The spell visuals events started (ADR 0122).
    vfx: spell_vfx::Effects,
    frames: u32,
    combat_text: combat_text::CombatText,
    /// How each unit's timed cast just ended, for the frames' cast bars.
    cast_ends: cast_ends::CastEnds,
    /// The combat log's feed (ADR 0123).
    combat_log: combat_log::CombatLog,
    /// In a network match: interpolated authoritative positions to draw,
    /// replacing the local fixed-step interpolation.
    remote: Option<Vec<Vec3>>,
    /// In a network match: whether each local actor's player is attached.
    connected: Option<Vec<bool>>,
    /// In a network match: the stealthed enemies the server hides from this
    /// player (ADR 0112), in local actor order. Never drawn, picked or
    /// plated.
    hidden: Vec<bool>,
    /// In a network match: authoritative per-seat end-of-match totals in local actor order.
    scoreboard: Option<Vec<arena_protocol::FighterScore>>,
    /// Practice time the fixed-step loop lost while the tab was hidden.
    catch_up: CatchUp,
    /// A heading (radians) the rules turned the player to (a teleport
    /// behind its target faces it, ADR 0106), for the camera to follow
    /// on the next frame: steering would otherwise turn the player back.
    turned: Option<f32>,
    /// The Proving Ground's units, while it is open (ADR 0194).
    zone: Option<proving::Zone>,
    /// The player's last cast to go off in practice and how many have, for
    /// the panel's overlays.
    landed: Option<(SpellId, u32)>,
}
impl Default for Practice {
    /// The first practice round: everyone the player default class (slice
    /// 4.1) until the page names the chosen class.
    fn default() -> Self {
        Self::playing(
            &arena_map::colosseum(),
            1,
            Class::PLAYER_DEFAULT,
            StatPoints::default_build(),
        )
    }
}
impl Practice {
    /// A fresh round on `map`, which must already be valid, everyone
    /// playing the rules' default class (the test kit): tests play its
    /// spells. Players never get it ([`Self::playing`]).
    #[cfg(test)]
    fn new(map: &MapFile, size: usize) -> Self {
        Self::seated(map, vec![Class::DEFAULT; size * 2])
    }

    /// A fresh round on `map` in which the player (actor 0) plays
    /// `class` (ADR 0128) and everyone else the player default class. A
    /// class practice does not offer (in development, a test fixture, or
    /// kept for custom matches like the test class; slice 4.1) plays the
    /// player default instead. The player has the build `stats` (ADR 0168);
    /// everyone else has no points.
    fn playing(map: &MapFile, size: usize, class: Class, stats: StatPoints) -> Self {
        let mut classes = vec![Class::PLAYER_DEFAULT; size * 2];
        if let Some(player) = classes.first_mut() {
            *player = practice_class(class);
        }
        let mut practice = Self::seated(map, classes);
        practice.set_player_stats(stats);
        practice
    }

    /// Gives the player the build `stats` at once, this round and after a
    /// restart (ADR 0168); a build over the budget changes nothing.
    fn set_player_stats(&mut self, stats: StatPoints) {
        if self.arena.set_practice_stats(0, stats) {
            self.player_stats = stats;
        }
    }

    /// A fresh round on `map` seating `classes` (the player first).
    fn seated(map: &MapFile, classes: Vec<Class>) -> Self {
        let mut arena = Arena::seated(map.layout.clone(), &classes)
            .expect("validated map, practice size and offered class");
        arena.set_practice(true);
        let facings = spawn_facings(arena.fighters());
        Self {
            facing: facings[0],
            facings,
            ..Self::of(arena)
        }
    }

    /// Local play of `arena`, everyone facing as the rules have them.
    fn of(arena: Arena) -> Self {
        let player = &arena.fighters()[0];
        Self {
            player_class: player.class,
            facing: network::yaw(player.facing),
            facings: Vec::new(),
            previous: fighter_positions(&arena),
            arena,
            player_stats: StatPoints::NONE,
            movement: Vec2::ZERO,
            selected: None,
            target_seen: None,
            cast: None,
            cast_target: None,
            attack: false,
            cast_at: None,
            aim: aiming::Aim::default(),
            aim_point: None,
            aim_confirmed: false,
            stop_cast: false,
            cancel_aura: None,
            cast_buffer_ticks: 0,
            jump: false,
            feedback: "Select the opponent to begin",
            zaps: Vec::new(),
            vfx: spell_vfx::Effects::default(),
            frames: 0,
            combat_text: default(),
            cast_ends: default(),
            combat_log: default(),
            remote: None,
            connected: None,
            hidden: Vec::new(),
            scoreboard: None,
            catch_up: CatchUp::default(),
            turned: None,
            zone: None,
            landed: None,
        }
    }

    /// Drops the target the moment it dies (its health reaching 0), once:
    /// a fallen unit picked afterwards (to look at it) stays picked.
    fn drop_fallen_target(&mut self) {
        let standing = |actor: usize| {
            self.arena
                .fighters()
                .get(actor)
                .is_some_and(|fighter| fighter.health > 0)
        };
        let now = self.selected.map(|actor| (actor, standing(actor)));
        if let (Some((actor, false)), Some((seen, true))) = (now, self.target_seen)
            && actor == seen
        {
            self.selected = None;
            self.target_seen = None;
        } else {
            self.target_seen = now;
        }
    }

    /// Whether `actor` is hidden from this player in stealth (ADR 0112).
    fn hidden(&self, actor: usize) -> bool {
        self.hidden.get(actor).copied().unwrap_or(false)
    }

    /// Whether `actor` is drawn and listed: present, and not hidden.
    fn shows(&self, actor: usize) -> bool {
        actor_present(&self.arena, actor) && !self.hidden(actor)
    }

    /// Whether `actor` may be picked: selectable, and not hidden.
    fn can_pick(&self, actor: usize) -> bool {
        actor_selectable(&self.arena, actor) && !self.hidden(actor)
    }

    fn push_zap(&mut self, zap: lightning::Zap) {
        spell_vfx::push_zap(&mut self.zaps, zap);
    }

    /// Drops the bolts on screen whose caster or target slipped into
    /// hiding from this player (ADR 0112).
    fn drop_hidden_zaps(&mut self) {
        let mut zaps = std::mem::take(&mut self.zaps);
        zaps.retain(|zap| self.shows(zap.actor) && self.shows(zap.target));
        self.zaps = zaps;
    }
}

/// The network match in progress, if the browser runtime has one.
#[derive(Resource, Default)]
struct Net {
    session: Option<network::Session>,
    /// Seconds since start, read once per frame for the fixed tick.
    now: f64,
    last_status: Option<(f64, network::Phase)>,
    last_appearances_version: u64,
    /// The handles last published to the page.
    last_handles: Vec<Option<arena_protocol::Handle>>,
    /// The tags last published to the page.
    last_tags: Vec<arena_protocol::Tags>,
    /// The cosmetics last published to the page (ADR 0151).
    last_cosmetics: Vec<arena_protocol::Cosmetics>,
}
#[derive(Resource)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    /// Requested boom length (zoom input changes it in steps).
    distance: f32,
    /// Boom length actually shown, easing towards `distance`.
    shown: f32,
    eye: Option<Vec3>,
    /// What the camera looked at last frame (the eye itself for the free
    /// spectator camera), for how near a blow feels (`camera_shake`).
    focus: Vec3,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.65,
            distance: 13.0,
            shown: 13.0,
            eye: None,
            focus: Vec3::ZERO,
        }
    }
}

/// Free-camera and follow-a-player view state while spectating a match.
#[derive(Resource, Clone, Debug)]
struct SpectatorCamera {
    /// `None` = free camera; `Some(actor)` = orbit-follow fighter `actor`.
    follow: Option<usize>,
    /// Free-camera eye position in world metres.
    position: Vec3,
    yaw: f32,
    pitch: f32,
}
impl Default for SpectatorCamera {
    fn default() -> Self {
        Self {
            follow: None,
            position: Vec3::new(0.0, 12.0, 18.0),
            yaw: 0.0,
            pitch: 0.52,
        }
    }
}
impl SpectatorCamera {
    fn look_direction(&self) -> Vec3 {
        let forward = Vec3::new(0.0, -self.pitch.sin(), -self.pitch.cos());
        (Quat::from_rotation_y(self.yaw) * forward).normalize_or_zero()
    }
    fn fly(&mut self, x: f32, z: f32, rise: bool, zoom: f32, dt: f32, map: &MapFile) {
        let look = self.look_direction();
        let right = look.cross(Vec3::Y).normalize_or_zero();
        let speed = 16.0;
        let forward_input = (-z) - zoom * 0.06;
        let mut delta = look * forward_input + right * x;
        if rise {
            delta.y += 1.0;
        }
        if delta.length_squared() > 1e-6 {
            self.position += delta.clamp_length_max(1.5) * speed * dt;
        }
        let reach = map.venue.stands_depth();
        let max_x = (map.layout.half_x as f32 / 1000.0) + reach;
        let max_z = (map.layout.half_z as f32 / 1000.0) + reach;
        let max_y = (map.venue.outer_wall_height - 1.5).max(12.0);
        self.position.x = self.position.x.clamp(-max_x, max_x);
        self.position.z = self.position.z.clamp(-max_z, max_z);
        self.position.y = self.position.y.clamp(1.0, max_y);
    }
}
/// The map in play. Replacing it rebuilds the venue and starts a fresh round.
/// Beside it the hash of the built-in map it is or was edited from: its
/// identity, by which the scene loads and frees it (`map_package`).
#[derive(Resource)]
struct ActiveMap(MapFile, u64);
impl Default for ActiveMap {
    fn default() -> Self {
        Self::built_in(&arena_map::built_ins()[0])
    }
}
impl ActiveMap {
    fn built_in(map: &arena_map::BuiltIn) -> Self {
        Self(map.map.clone(), map.hash)
    }
    fn id(&self) -> u64 {
        self.1
    }
    /// The art of its own it has, if any; an edited map keeps its map's.
    fn scene(&self) -> Option<&'static arena_scene::Scene> {
        arena_scene::Scene::of(arena_map::built_in_by_hash(self.1)?.id)
    }
}
/// The last map revision received from the editor, if any.
#[derive(Resource, Default)]
struct MapEdits {
    revision: Option<f64>,
}
#[derive(Component)]
struct FighterVisual(usize);

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn run() {
    let mut app = App::new();
    // `?vfxlab=<class or look>` opens the VFX lab (ADR 0130).
    if let Some(what) = platform::lab_request() {
        // `?vfxlab=<class>:fight`: its weapon swings instead of its spells.
        let (what, fight) = match what.strip_suffix(":fight") {
            Some(class) => (class.to_owned(), true),
            None => (what, false),
        };
        if fight {
            app.insert_resource(vfx_lab::Staging {
                fight,
                ..Default::default()
            });
        }
        app.insert_resource(vfx_lab::LabRequest(what));
    }
    // The infusion lab is an app of its own (ADR 0206).
    let lab = infusion_lab::asked();
    let build = if lab { infusion_lab::build } else { build };
    build(
        &mut app,
        "assets",
        DefaultPlugins
            .set(AssetPlugin {
                // These static GLBs use default loader settings, with no .meta sidecars.
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena Prototype".into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            }),
    );
    // Saved data without a build (ADR 0210): never in the shipped game.
    #[cfg(feature = "live-data")]
    if !lab && live::asked() {
        app.add_plugins(infusion_lab::reload::ReloadPlugin::Game);
    }
    app.run();
}

/// The whole client but its window: resources, plugins and systems.
/// `assets` is the folder they are read from; `plugins` is Bevy's default group, set up for a browser canvas by `run`
/// or for an offscreen still by `still::run`.
fn build(app: &mut App, assets: &str, plugins: bevy::app::PluginGroupBuilder) {
    gpu_textures::read_from(app, assets);
    app.insert_resource(practice_window_settings(cfg!(target_arch = "wasm32")))
        .insert_resource(ClearColor(palette::color(palette::NIGHT_6)))
        .init_resource::<textures::MipQueue>()
        .insert_resource(graphics::shadow_map())
        .insert_resource(GlobalAmbientLight {
            brightness: 500.0,
            ..default()
        })
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
        .init_resource::<ActiveMap>()
        .init_resource::<MapEdits>()
        .init_resource::<props::PropModels>()
        .init_resource::<Practice>()
        .init_resource::<Net>()
        .init_resource::<hub::Hub>()
        .init_resource::<Orbit>()
        .init_resource::<SpectatorCamera>()
        .init_resource::<animation::Settings>()
        .init_resource::<appearance::Desired>()
        .init_resource::<appearance::Preview>()
        .init_resource::<stature::Statures>()
        .init_resource::<spell_vfx::palms::Palms>()
        .init_resource::<spell_vfx::flames::Limbs>()
        .init_resource::<held_weapon::Sheathed>()
        .init_resource::<staff_carry::Turned>()
        .init_resource::<worn_gear::Wearing>()
        .init_resource::<character::KitCache>()
        .init_resource::<occlusion::Baked>()
        .init_resource::<sky::Sky>()
        .init_resource::<hub::HealingShades>()
        .add_plugins(plugins)
        .add_plugins(gpu_textures::GpuTexturesPlugin)
        .add_plugins(startup::StartupPlugin)
        .add_plugins(loading::GpuPacingPlugin)
        .add_plugins(map_package::MapPackagePlugin)
        .add_plugins(pipeline_pacing::PipelinePacingPlugin)
        .add_plugins((
            spell_vfx::fx::FxPlugin,
            spell_vfx::skin::SkinPlugin,
            anchor_markers::RiftPlugin,
            shade::ShadePlugin,
            weapon_glow::WeaponGlowPlugin,
            water::WaterPlugin,
            stations::StationsPlugin,
            proving::ProvingPlugin,
            haze::HazePlugin,
            vapour::VapourPlugin,
            arena_scene::ArenaScenePlugin,
        ))
        .add_plugins(vfx_lab::LabPlugin)
        .add_plugins(character_light::CharacterLightPlugin)
        .add_plugins(camera_shake::CameraShakePlugin)
        .add_plugins(field_of_view::FieldOfViewPlugin)
        .add_plugins(audio::AudioPlugin)
        .add_plugins(render_counts::RenderCountsPlugin)
        .add_plugins(shadow_casters::ShadowCastersPlugin)
        .add_plugins(animation_lod::AnimationLodPlugin)
        .add_plugins(animation_masks::AnimationMasksPlugin)
        .add_systems(Startup, (setup, worn_gear::ask))
        .add_systems(
            PreUpdate,
            (
                (
                    graphics::apply,
                    lighting::read_settings.pipe(lighting::apply),
                )
                    .chain(),
                (
                    appearance::read,
                    // The admin panel's asks and the zone's clock (ADR 0194).
                    (proving::command, proving::clock).chain(),
                    // Before `network_receive`, so a frame that ends a match
                    // never replays a hidden gap into the fresh practice round.
                    practice_catch_up,
                    // The VFX lab plays its own practice rounds, never a
                    // match or the hub (ADR 0130): the feed stays unread.
                    (network_receive, proving::arrive)
                        .chain()
                        .run_if(not(resource_exists::<vfx_lab::Lab>)),
                    grow_fighter_visuals,
                    apply_map_edits,
                    (hub::venue, proving::make_ink, proving::stage).chain(),
                    hub::dress_training_dummies,
                    read_controls,
                )
                    .chain(),
            ),
        )
        .add_systems(FixedUpdate, simulate)
        .add_systems(
            Update,
            (
                (
                    map_package::drive,
                    rebuild_venue
                        .run_if(resource_changed::<ActiveMap>)
                        .run_if(resource_exists::<venue::VenueAssets>),
                    arena_scene::models::load,
                    arena_scene::show,
                )
                    .chain(),
                (character::resolve_assets, character::check_loading).chain(),
                appearance::lend,
                appearance::switch_kit,
                (appearance::apply, stature::update).chain(),
                held_weapon::read,
                // A held weapon's glow once its model is in (ADR 0150).
                (held_weapon::attach, weapon_glow::dress).chain(),
                // Armor on the body, a development switch (ADR 0208).
                (
                    worn_gear::attach,
                    worn_gear::fit,
                    worn_gear::dress,
                    worn_gear::tuck,
                )
                    .chain(),
                // One mip budget a frame: arena textures first, models
                // take what is left.
                (
                    textures::attach_arena_textures,
                    textures::mip_model_textures,
                )
                    .chain(),
                occlusion::apply,
                sky::attach,
                (
                    startup::update,
                    // The VFX lab never visits the hub.
                    hub::load_models.run_if(not(resource_exists::<vfx_lab::Lab>)),
                    map_package::report_loaded,
                )
                    .chain(),
                present,
                (
                    target_marker::place,
                    ground_reticle::place,
                    ground_areas::place,
                    anchor_markers::place,
                    relay_thread::place,
                    bond_tether::place,
                ),
                animation::animate,
                // Then the weapons, where this frame's arms have them.
                (character_animation::animate, held_weapon::place).chain(),
                lightning::tag_hands,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                fire::tag,
                spell_vfx::palms::find,
                spell_vfx::flames::find,
                map_package::list_model_textures,
            ),
        )
        .add_systems(
            PostUpdate,
            (
                // Before the render world sees this frame's new images.
                textures::hold_until_prepared.after(bevy::asset::AssetEventSystems),
                // Fingers close on a weapon over this frame's clips, the
                // shoulders follow the arms and the face takes its expression.
                (
                    (
                        (
                            (staff_carry::release, weapon_hold::close).chain(),
                            (waist::find, waist::turn).chain(),
                        ),
                        // Over the pose they made of the clips, before the
                        // shoulders follow the arms.
                        (leap::find, leap::follow).chain(),
                        (shoulders::find, shoulders::follow).chain(),
                        // Long weapons stand up in the hand of the whole pose.
                        staff_carry::steady,
                        (worn_gear::follow, worn_gear::hang),
                    )
                        .chain(),
                    (face::find, face::express).chain(),
                )
                    .after(bevy::app::AnimationSystems)
                    .before(bevy::transform::TransformSystems::Propagate),
                publish
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems),
                // This frame's animated hand, before visibility is resolved.
                lightning::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                // Effects follow this frame's drawn units (ADR 0122), their
                // blades and palms, and the trails of glowing ones (ADR 0150).
                (
                    spell_vfx::blades::follow,
                    weapon_glow::follow,
                    spell_vfx::palms::track,
                    spell_vfx::flames::track,
                    spell_vfx::flames::follow,
                    spell_vfx::draw,
                )
                    .chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                // The hub's fires face this frame's camera.
                fire::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            ),
        );
}

fn practice_window_settings(browser: bool) -> bevy::winit::WinitSettings {
    // The browser HUD can own DOM focus while the arena remains visible.
    // Canvas focus must not select Winit's event-driven 60 Hz low-power mode.
    // Hidden tabs still follow browser rAF throttling; input cancellation is separate.
    if browser {
        bevy::winit::WinitSettings::continuous()
    } else {
        bevy::winit::WinitSettings::game()
    }
}
/// Every unit starts facing the centre of the opposing team. Models look down
/// their local −Z, so a heading `f` faces `(−sin f, −cos f)` in plan.
fn spawn_facings(fighters: &[Combatant]) -> Vec<f32> {
    (0..fighters.len())
        .map(|actor| {
            let opponents: Vec<Vec3> = fighters
                .iter()
                .enumerate()
                .filter(|(other, _)| other % 2 != actor % 2)
                .map(|(_, fighter)| world(fighter.position))
                .collect();
            let centre = opponents.iter().sum::<Vec3>() / opponents.len().max(1) as f32;
            let toward = centre - world(fighters[actor].position);
            (-toward.x).atan2(-toward.z)
        })
        .collect()
}
/// The heading `actor` is drawn with. A unit summoned in a round of our own
/// has none yet (a server sends everyone's), so it takes the rules' facing.
fn drawn_facing(practice: &Practice, actor: usize) -> f32 {
    practice.facings.get(actor).copied().unwrap_or_else(|| {
        let turns = f32::from(practice.arena.fighters()[actor].facing) / 65536.0;
        turns * std::f32::consts::TAU
    })
}
/// Presentation yaw (radians about +Y, 0 facing −Z) to the rules' binary
/// angle: 65536 units per turn, wrapping.
fn binary_angle(yaw: f32) -> u16 {
    ((yaw / std::f32::consts::TAU).rem_euclid(1.0) * 65536.0).round() as u32 as u16
}
fn world(position: Position) -> Vec3 {
    Vec3::new(position.x as f32 / 1000.0, 0.0, position.z as f32 / 1000.0)
}
fn fighter_world(fighter: &Combatant) -> Vec3 {
    world(fighter.position) + Vec3::Y * (fighter.height as f32 / 1000.0)
}
fn material(materials: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.9,
        ..default()
    })
}
#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut images: ResMut<Assets<Image>>,
    practice: Res<Practice>,
) {
    let model_id = platform::character_model();
    // Kit-built clients start from the browser's saved appearance roster so the
    // player's first model loaded is already the right kit.
    let initial_roster = (model_id.as_deref() == Some(appearance::KITS_MODEL))
        .then(platform::read_appearance)
        .flatten()
        .and_then(|(_, json)| appearance::parse_roster(&json));
    let kit = initial_roster.as_ref().and_then(|roster| roster[0].clone());
    let mut character = character::CharacterModel::load(
        match &kit {
            Some(spec) => Some(appearance::kit_profile(&spec.kit)),
            None => model_id.and_then(|id| character::Profile::from_id(&id)),
        },
        &asset_server,
        &mut graphs,
    );
    character.kit = kit.is_some();
    let mut kit_cache = character::KitCache::default();
    if character.kit {
        kit_cache.insert_from_model(&character);
    }
    // The player's model is spawned once its file has loaded: a kit by
    // `appearance::switch_kit`, a single model by `character::resolve_assets`.
    commands.insert_resource(character);
    commands.insert_resource(kit_cache);
    // An arena map, its textures and its sky load only when one is needed
    // (`map_package`), and the hub's models after the loading screen, a few
    // at a time (`hub::load_models`).
    commands.insert_resource(hub::HubAssets::new());
    let teal = material(&mut materials, palette::color(palette::TEAL_4));
    let orange = material(&mut materials, palette::color(palette::EMBER_4));
    let character_meshes = graphics::CharacterMeshes::new(&mut meshes);
    let painted = textures::PaintedTextures::new(&mut images);
    // A 3v3's fighters now; a hub world's others as they arrive
    // (`grow_fighter_visuals`), so practice never builds and poses 64.
    for index in 0..STARTING_VISUALS {
        let accent = if index % 2 == 0 {
            teal.clone()
        } else {
            orange.clone()
        };
        let humanoid = humanoid::Humanoid::new(
            humanoid::Appearance::practice(index, accent),
            &mut materials,
            &painted,
        );
        commands
            .spawn((
                FighterVisual(index),
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|parent| {
                let mut body = parent.spawn((
                    animation::Animator::new(index),
                    appearance::FighterBody(index),
                    Transform::default(),
                    Visibility::default(),
                ));
                if index == 0 {
                    body.insert(appearance::PlayerBody);
                }
                body.with_children(|body| {
                    humanoid.spawn(body, &character_meshes, index);
                });
            });
    }
    commands.insert_resource(character_meshes);
    commands.insert_resource(painted);
    lightning::spawn(&mut commands, &mut meshes, &mut materials);
    spell_vfx::spawn(&mut commands, &mut meshes, &mut materials);
    target_marker::spawn(&mut commands, &mut meshes, &mut materials);
    ground_reticle::spawn(&mut commands, &mut meshes, &mut materials);
    commands.insert_resource(ground_areas::spawn(&mut meshes, &mut materials));
    commands.insert_resource(relay_thread::spawn(&mut meshes, &mut materials));
    commands.insert_resource(bond_tether::spawn(&mut meshes, &mut materials));
    commands.spawn((
        lighting::ArenaLight::Key,
        DirectionalLight {
            color: palette::color(palette::SAND_8),
            illuminance: 6500.0,
            // Switched by the Shadows graphics preference (`graphics::apply`).
            shadow_maps_enabled: false,
            ..default()
        },
        graphics::Shadows::High.cascades(),
        arena_scene::models::key_layers(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.55, 0.0)),
    ));
    if !graphics::one_directional_light() {
        commands.spawn((
            Name::new("Cool arena fill"),
            lighting::ArenaLight::Fill,
            DirectionalLight {
                color: palette::color(palette::SKY_7),
                illuminance: 3200.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, 2.3, 0.0)),
        ));
    }
    let focus = world(practice.arena.fighters()[0].position) + Vec3::Y;
    let mut camera = commands.spawn((
        Camera3d::default(),
        bevy::camera::Hdr,
        Tonemapping::Reinhard,
        bevy::render::view::ColorGrading::default(),
        graphics::arena_exposure(),
        platform::read_graphics().msaa(),
        haze::mist(false),
        graphics::light_grid(),
        Transform::from_translation(focus + Vec3::new(0.0, 7.8, 10.3)).looking_at(focus, Vec3::Y),
    ));
    if !graphics::webgl2() {
        // Spell effects that bend what is behind them read a copy of the
        // scene, made only while one shows. From the start, because every
        // mesh's pipeline depends on it.
        camera.insert(bevy::pbr::ScreenSpaceTransmission {
            steps: 1,
            quality: bevy::pbr::ScreenSpaceTransmissionQuality::Low,
        });
    }
}
/// Applies a map revision from the browser editor. A valid, different map
/// becomes active (rebuilding the venue); the round continues when every
/// fighter is still walkable and restarts otherwise. Problems are reported
/// back and the current map stays in play.
fn apply_map_edits(
    mut edits: ResMut<MapEdits>,
    mut map: ResMut<ActiveMap>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    net: Res<Net>,
) {
    // A network match plays on the server's map; edits wait until it ends.
    // So do they while the Proving Ground is open, on ground of its own.
    if net.session.is_some() || practice.zone.is_some() {
        return;
    }
    let Some((revision, json)) = platform::read_map() else {
        return;
    };
    if edits.revision == Some(revision) {
        return;
    }
    edits.revision = Some(revision);
    let errors = match arena_map::parse(&json) {
        Ok(next) => {
            if next != map.0 {
                // Keep the round (and the camera) while everyone still has
                // somewhere to stand, so editing previews in place.
                if !practice.arena.relayout(next.layout.clone()) {
                    let size = practice.arena.fighters().len() / 2;
                    restart(&mut practice, &mut orbit, &next, size);
                }
                map.0 = next;
            }
            Vec::new()
        }
        Err(errors) => errors,
    };
    platform::map_status(&map_status_json(revision, &errors));
}
fn map_status_json(revision: f64, errors: &[String]) -> String {
    format!(
        r#"{{"revision":{revision},"errors":{}}}"#,
        serde_json::to_string(errors).expect("strings serialize")
    )
}
/// Replaces the venue with one built from the active map.
#[allow(clippy::too_many_arguments)]
fn rebuild_venue(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<venue::VenueAssets>,
    server: Res<AssetServer>,
    (mut prop_models, mut scene_models): (
        ResMut<props::PropModels>,
        ResMut<arena_scene::models::Models>,
    ),
    map: Res<ActiveMap>,
    old: Query<Entity, With<venue::VenueEntity>>,
    mut orbit: ResMut<Orbit>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let scene = map.scene();
    venue::spawn(&mut commands, &mut meshes, &assets, &map.0, scene);
    if let (Some(scene), Some(built_in)) = (scene, arena_map::built_in_by_hash(map.id())) {
        arena_scene::models::spawn(&mut commands, &mut scene_models, built_in.id, scene);
    }
    props::spawn(&mut commands, &server, &mut prop_models, &map.0);
    // The previous eye may now be inside new geometry.
    orbit.eye = None;
}
/// The class a practice round gives the player for the chosen `class`:
/// that class when practice offers it, else the player default (ADR 0128,
/// slice 4.1): never a fixture or the test class, kept for custom matches.
fn practice_class(class: Class) -> Class {
    if arena_sim::data::CombatData::embedded().is_offered(class) {
        class
    } else {
        Class::PLAYER_DEFAULT
    }
}

/// Starts a fresh round on `map`, keeping the player's class and stat
/// points, with the camera behind the player's spawn heading.
fn restart(practice: &mut Practice, orbit: &mut Orbit, map: &MapFile, size: usize) {
    let (class, stats) = (practice.player_class, practice.player_stats);
    *practice = Practice::playing(map, size, class, stats);
    *orbit = Orbit {
        yaw: practice.facing,
        ..default()
    };
}
#[allow(clippy::too_many_arguments)]
fn read_controls(
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    mut spec_cam: ResMut<SpectatorCamera>,
    map: Res<ActiveMap>,
    time: Res<Time>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    (preview, statures): (Res<appearance::Preview>, Res<stature::Statures>),
    net: Res<Net>,
    mut cached_blockers: Local<Option<Vec<prism::Prism>>>,
    (lab, mut panel, hub): (
        Option<Res<vfx_lab::Lab>>,
        ResMut<proving::Panel>,
        Res<hub::Hub>,
    ),
) {
    let mut input = platform::read_input();
    // The rules (or the server's snapshot) just felled the target.
    practice.drop_fallen_target();
    // The VFX lab seats its own rounds (ADR 0130).
    if lab.is_some() {
        input.reset = false;
        input.team_size = None;
        input.practice_class = None;
        input.practice_stats = None;
    }
    let spectating = net
        .session
        .as_ref()
        .is_some_and(network::Session::is_spectator);
    // The server owns the round in a network match: no local reset or
    // practice size change.
    if net.session.is_some() {
        input.reset = false;
        input.team_size = None;
        input.practice_class = None;
        input.practice_stats = None;
    }
    // Choosing another class restarts the practice round with it (ADR
    // 0128); a choice it cannot offer plays the default class.
    if let Some(class) = input.practice_class.map(practice_class)
        && class != practice.player_class
    {
        practice.player_class = class;
        // In the Proving Ground the player changes where it stands.
        if practice.zone.is_none() {
            input.reset = true;
        } else if let Some(events) = practice.arena.change_class(0, class) {
            let stats = practice.player_stats;
            practice.set_player_stats(stats);
            apply_practice_events(&mut practice, events);
        }
    }
    // Other stat points apply at once, the round going on (ADR 0168).
    if let Some(stats) = input.practice_stats
        && stats != practice.player_stats
    {
        practice.set_player_stats(stats);
    }
    if spectating {
        let actor_count = practice.arena.fighters().len();
        if let Some(cmd) = input.spectator_cmd {
            if cmd < 0 {
                if spec_cam.follow.is_some()
                    && let Some(eye) = orbit.eye
                {
                    spec_cam.position = eye;
                    spec_cam.yaw = orbit.yaw;
                    spec_cam.pitch = orbit.pitch;
                }
                spec_cam.follow = None;
            } else if (cmd as usize) < actor_count {
                spec_cam.follow = Some(cmd as usize);
                orbit.eye = None;
            }
        }
        if spec_cam.follow.is_some_and(|actor| actor >= actor_count) {
            spec_cam.follow = None;
        }
        if spec_cam.follow.is_some() {
            orbit.yaw -= input.orbit_x * 0.005;
            orbit.pitch = camera::pitch(orbit.pitch, input.orbit_y * 0.004);
            orbit.distance = camera::zoom(orbit.distance, input.zoom * 0.01);
        } else {
            spec_cam.yaw -= input.orbit_x * 0.005;
            spec_cam.pitch = camera::pitch(spec_cam.pitch, input.orbit_y * 0.004);
            spec_cam.fly(
                input.x,
                input.z,
                input.jump,
                input.zoom,
                time.delta_secs(),
                &map.0,
            );
        }
        practice.selected = None;
        practice.cast = None;
        practice.cast_target = None;
        practice.attack = false;
        practice.cast_at = None;
        practice.aim.end();
        practice.aim_point = None;
        practice.stop_cast = false;
        practice.cancel_aura = None;
        practice.jump = false;
        practice.movement = Vec2::ZERO;
        return;
    }
    if preview.open {
        // The character stands still for the close-up; only a reset or mode
        // change from the menu, or stopping a cast begun before it, applies.
        // Aiming ends.
        practice.aim.end();
        practice.aim_point = None;
        input = Input {
            team_size: input.team_size,
            reset: input.reset,
            stop_cast: input.stop_cast,
            ..default()
        };
    }
    if input.reset && practice.zone.is_some() && input.team_size.is_none() {
        proving::enter(&mut practice, &mut orbit);
    } else if input.reset || input.team_size.is_some() {
        let size = input
            .team_size
            .unwrap_or(practice.arena.fighters().len() / 2);
        restart(&mut practice, &mut orbit, &map.0, size);
    }
    if map.is_changed() {
        *cached_blockers = None;
    }
    orbit.yaw -= input.orbit_x * 0.005;
    orbit.pitch = camera::pitch(orbit.pitch, input.orbit_y * 0.004);
    orbit.distance = camera::zoom(orbit.distance, input.zoom * 0.01);
    // The rules turned the player: the camera swings behind it, so
    // steering keeps the new heading.
    if let Some(heading) = practice.turned.take() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    update_movement(&mut practice, &orbit, &input);
    update_selection(&mut practice, &input);
    // Ground aiming (ADR 0101) takes the clicks, Escape and spell presses
    // it needs before they select, focus or cast as usual.
    let floor_at = |cursor: Vec2| {
        cameras
            .single()
            .ok()
            .and_then(|(camera, view)| camera.viewport_to_world(view, cursor).ok())
            .and_then(aiming::floor_point)
    };
    // A click puts down what the admin panel is placing (ADR 0194).
    if panel.places(&practice)
        && let Some(point) = input.click.and_then(floor_at)
    {
        input.click = None;
        proving::placed(&mut panel, &mut practice, &mut orbit, point);
    }
    update_aim(&mut practice, &mut input, floor_at, platform::read_hover());
    if input.click.is_some() || input.focus_click.is_some() {
        let in_world = !practice.arena.slots().is_empty();
        // The arena's pillars hide units in a match; the plaza is open.
        let open: Vec<prism::Prism> = Vec::new();
        let blockers = if practice.arena.slots().is_empty() {
            cached_blockers.get_or_insert_with(|| hover::pillar_blockers(&map.0))
        } else {
            &open
        };
        let actor_count = practice.arena.fighters().len();
        let present: Vec<bool> = (0..actor_count)
            .map(|actor| practice.can_pick(actor))
            .collect();
        let pick = |cursor| {
            cameras.single().ok().and_then(|(camera, view)| {
                camera.viewport_to_world(view, cursor).ok().and_then(|ray| {
                    hover::pick(
                        ray,
                        visuals
                            .iter()
                            .filter(|(unit, _)| present.get(unit.0).copied().unwrap_or(false))
                            .map(|(unit, transform)| {
                                (unit.0, transform.translation(), statures.factor(unit.0))
                            }),
                        blockers,
                    )
                })
            })
        };
        // A right click on a station uses it (ADR 0193), or hears from the
        // page that it is too far. A unit before it takes the click, but
        // for the player's own body, which stands between them and what
        // they walk up to.
        let at = fighter_world(&practice.arena.fighters()[0]);
        let station = input
            .focus_click
            .filter(|cursor| in_world && pick(*cursor).is_none_or(|unit| unit == 0))
            .and_then(|cursor| {
                let (camera, view) = cameras.single().ok()?;
                stations::clicked(&hub, camera.viewport_to_world(view, cursor).ok()?, at)
            });
        if let Some(id) = station {
            input.focus_click = None;
            platform::interact_station(id);
        }
        if let Some(unit) = update_world_clicks(&mut practice, &input, pick) {
            let tags = unit_tags(&practice.arena);
            if let Some(tag) = tags.get(unit).filter(|tag| !tag.is_empty()) {
                platform::interact_unit(tag);
            }
        }
    }
    practice.stop_cast |= input.stop_cast;
    if let Some(spell) = input.cancel_aura {
        practice.cancel_aura = Some(spell);
    }
    practice.jump |= input.jump;
    if let Some(ticks) = input.cast_buffer_ticks {
        practice.cast_buffer_ticks = ticks;
    }
}
/// Ground aiming (ADR 0101, `aiming`): while a ground spell is aimed, a
/// left click casts it at the clicked point, and a right click or Escape
/// (the page's stop-cast press) ends aiming instead of focusing or stopping
/// a cast; those inputs are taken from `input`. Then the spell press: a
/// ground spell aims (or casts at the cursor), any other casts as usual.
/// Last, the floor point under `hover` and whether the aimed spell may be
/// placed there, for the reticle. `floor_at` maps a cursor to the floor.
fn update_aim(
    practice: &mut Practice,
    input: &mut Input,
    floor_at: impl Fn(Vec2) -> Option<Position>,
    hover: Option<Vec2>,
) {
    // An Escape that arrives the frame after a confirm was sent while the
    // page still saw the aim: it ended the aim, not the cast just started.
    if std::mem::take(&mut practice.aim_confirmed) && practice.aim.spell().is_none() {
        input.stop_cast = false;
    }
    // The defeated, a finished round, and a class that no longer has the
    // spell, stop aiming.
    let player = &practice.arena.fighters()[0];
    let over = practice.arena.result().is_some();
    if practice
        .aim
        .spell()
        .is_some_and(|spell| over || player.health == 0 || !player.knows(spell))
    {
        practice.aim.end();
    }
    if practice.aim.spell().is_some() {
        if input.focus_click.take().is_some() || std::mem::take(&mut input.stop_cast) {
            practice.aim.end();
        } else if let Some(cursor) = input.click.take()
            && let Some(spell) = practice.aim.click()
        {
            cast_at_point(practice, spell, floor_at(cursor));
        }
    }
    // The attack input (ADR 0125): a caster presses its basic spell, a
    // weapon engages the selected enemy with no cast.
    let attack = input
        .attack
        .then(|| practice.arena.fighters()[0].class_kit().attack)
        .flatten();
    if input.cast.is_none() && attack == Some(Attack::Weapon) {
        // Like a unit spell's key, it ends ground aiming.
        practice.aim.end();
        practice.attack = true;
    }
    let basic = match attack {
        Some(Attack::Spell(spell)) => Some(spell),
        _ => None,
    };
    if let Some(spell) = input.cast.or(basic) {
        match practice.aim.press(spell, input.ground_at_cursor) {
            aiming::Press::Cast(spell) => {
                practice.cast = Some(spell);
                // Only the page's own cast names a unit (rites); the
                // attack input's basic spell aims as usual.
                practice.cast_target = input.cast_target.filter(|_| input.cast == Some(spell));
            }
            aiming::Press::AtCursor(spell) => {
                let point = hover.and_then(&floor_at);
                cast_at_point(practice, spell, point);
            }
            aiming::Press::Aiming => {}
        }
    }
    practice.aim_point = practice.aim.spell().and_then(|spell| {
        let point = hover.and_then(&floor_at)?;
        Some((point, placeable(&practice.arena, spell, point)))
    });
}

/// Sends `spell` at `point` on the next tick and ends aiming; with no point
/// (the cursor off the floor) the player is told and keeps aiming.
fn cast_at_point(practice: &mut Practice, spell: SpellId, point: Option<Position>) {
    match point {
        Some(point) => {
            practice.aim_confirmed = practice.aim.end();
            practice.cast = None;
            practice.cast_target = None;
            practice.cast_at = Some((spell, point));
        }
        None => practice.feedback = NO_POINT_FEEDBACK,
    }
}

/// Whether the player may place the ground `spell` at `point` as far as
/// the point goes (range, minimum range, open floor, sight; ADR 0101,
/// ADR 0106), for the reticle's
/// colour. Timers and costs are the action bar's business.
fn placeable(arena: &Arena, spell: SpellId, point: Position) -> bool {
    !matches!(
        arena.can_cast_at(0, spell, point),
        Err(arena_sim::arena::Rejection::OutOfRange
            | arena_sim::arena::Rejection::TooClose
            | arena_sim::arena::Rejection::InvalidPoint
            | arena_sim::arena::Rejection::LineOfSight)
    )
}

// Both buttons use the same rendered-unit/pillar picker. A right-click on a
// unit is the page's interact (ADR 0146: target it, and attack an enemy);
// a right-click miss does nothing.
fn update_world_clicks(
    practice: &mut Practice,
    input: &Input,
    pick: impl Fn(Vec2) -> Option<usize>,
) -> Option<usize> {
    if let Some(cursor) = input.click {
        practice.selected = pick(cursor);
        practice.feedback = match practice.selected {
            Some(0) => "Player selected",
            Some(1) => "Opponent selected",
            _ => "Target cleared",
        };
    }
    if input.reset {
        None
    } else {
        input.focus_click.and_then(pick)
    }
}
// Explicit frame intents resolve opponent, player, then clear; canvas picking
// follows them. Selection is presentation intent, never permission to deal damage.
fn update_selection(practice: &mut Practice, input: &Input) {
    if input.select {
        practice.selected = Some(1);
        practice.feedback = "Opponent selected";
    }
    if input.select_player {
        practice.selected = Some(0);
        practice.feedback = "Player selected";
    }
    if let Some(actor) = input
        .select_actor
        .filter(|actor| *actor < practice.arena.fighters().len() && practice.can_pick(*actor))
    {
        practice.selected = Some(actor);
    }
    if input.clear {
        practice.selected = None;
        practice.feedback = "Target cleared";
    }
}
fn update_movement(practice: &mut Practice, orbit: &Orbit, input: &Input) {
    if input.steer {
        practice.facing = orbit.yaw;
    }
    // WASD always uses character heading: A/D strafe and S backs up without
    // turning. Camera-only orbit never changes movement, even after stopping.
    let rotation = Quat::from_rotation_y(practice.facing);
    let movement = rotation * Vec3::new(input.x, 0.0, input.z).clamp_length_max(1.0);
    practice.movement = Vec2::new(movement.x, movement.z);
}

/// Whether `actor` is in combat (ADR 0112), as the page may show it (ADR
/// 0202): `null` for a unit hidden from this player in stealth. Its hidden
/// form still carries the combat timer (resources are predicted from it),
/// but no frame says of an unseen enemy whether it is fighting.
fn combat_state_json(practice: &Practice, actor: usize) -> &'static str {
    match practice.arena.fighters().get(actor) {
        Some(fighter) if !practice.hidden(actor) => {
            if fighter.tempo.in_combat() {
                "true"
            } else {
                "false"
            }
        }
        _ => "null",
    }
}

/// The snapshot's tick and frame count, and the player's object up to its
/// `"resources"` key: the local player (actor 0), with `inCombat` from
/// the rules' combat timer (ADR 0112) for the page's rites.
fn write_player_head_json(json: &mut String, arena: &Arena, frames: u32) {
    use std::fmt::Write;
    let player = &arena.fighters()[0];
    let _ = write!(
        json,
        r#","tick":{},"frames":{},"player":{{"class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"inCombat":{},"resources":"#,
        arena.tick(),
        frames,
        player.class.index(),
        player.position.x,
        player.position.z,
        player.health,
        primary_resource(player),
        player.gcd_remaining,
        player.lockouts.longest(),
        lockout_school_json(player),
        player.tempo.in_combat(),
    );
}

fn resolve_cast_target(arena: &Arena, spell: SpellId, selected: Option<usize>) -> Option<usize> {
    // A spell at the bond partner (ADR 0113) goes where the rules aim it,
    // whoever is selected.
    if spell.definition().bond_partner {
        return Some(0);
    }
    match spell.definition().target {
        // Friendly spells auto-self-cast when targeting an enemy or nobody:
        // friends are the player's team (actor parity in a match, the
        // slot's team in a hub world).
        SpellTarget::Friendly => match selected {
            Some(actor) if arena.team(actor).is_some() && arena.team(actor) == arena.team(0) => {
                Some(actor)
            }
            _ => Some(0),
        },
        // "Friendly (not self)" (ADR 0100) goes to a selected friend; with
        // none it is sent at the player, so the server's refusal names why.
        SpellTarget::FriendlyNotSelf => match selected {
            Some(actor)
                if actor != 0
                    && arena.team(actor).is_some()
                    && arena.team(actor) == arena.team(0) =>
            {
                Some(actor)
            }
            _ => Some(0),
        },
        // Self buffs (Quicken, Fervor) go to the player whoever is
        // selected; the rules aim them at the caster anyway. `None` would
        // read as "no target" and the press would never be sent.
        SpellTarget::SelfTarget | SpellTarget::NoTarget => Some(0),
        SpellTarget::Enemy | SpellTarget::EnemyOrFriendly => selected,
        // Either side but the player (ADR 0106): with the player selected
        // it is sent anyway, so the server's refusal names why.
        SpellTarget::EnemyOrFriendlyNotSelf => selected,
        // Ground spells are cast at a point (ADR 0101), never at a unit.
        SpellTarget::Ground => None,
    }
}

/// Where a cast that names `actor` goes (input field 26, rites), the
/// selection left alone: a spell at the bond partner, a self-only spell
/// and a ground spell are aimed as [`resolve_cast_target`] aims them (the
/// rules aim the first two; a ground spell is cast at a point), every
/// other spell at exactly `actor`, whatever its side: the rules refuse a
/// wrong one and the refusal is reported.
fn resolve_explicit_target(arena: &Arena, spell: SpellId, actor: usize) -> Option<usize> {
    let definition = spell.definition();
    if definition.bond_partner
        || matches!(
            definition.target,
            SpellTarget::SelfTarget | SpellTarget::NoTarget | SpellTarget::Ground
        )
    {
        return resolve_cast_target(arena, spell, None);
    }
    Some(actor)
}

/// The unit this tick's cast press goes at: the one it names (rites), or
/// as the selection aims it.
fn cast_press_target(practice: &Practice, spell: SpellId, named: Option<usize>) -> Option<usize> {
    match named {
        Some(actor) => resolve_explicit_target(&practice.arena, spell, actor),
        None => resolve_cast_target(&practice.arena, spell, practice.selected),
    }
}

fn simulate(mut practice: ResMut<Practice>, mut net: ResMut<Net>) {
    let now = net.now;
    if let Some(session) = net.session.as_mut() {
        // Only intent leaves the client; the server's snapshots come back
        // through `network_receive`.
        let jump = std::mem::take(&mut practice.jump);
        let mut action = take_stop_cast(&mut practice);
        if let Some(attack) = take_attack(&mut practice) {
            action = Some(attack);
        }
        let named = practice.cast_target.take();
        if let Some(spell) = std::mem::take(&mut practice.cast) {
            if let Some(target) = cast_press_target(&practice, spell, named) {
                action = Some(CastAction::Cast {
                    spell,
                    target: Some(target),
                });
            } else {
                practice.feedback = "Select a target";
            }
        }
        if let Some((spell, point)) = practice.cast_at.take() {
            action = Some(CastAction::CastAt { spell, point });
        }
        let movement = [
            (practice.movement.x * 1000.0) as i16,
            (practice.movement.y * 1000.0) as i16,
        ];
        session.set_cast_buffer(practice.cast_buffer_ticks);
        // Nothing is predicted: the server's snapshot drops the buff.
        if let Some(spell) = practice.cancel_aura.take() {
            session.cancel_aura(spell);
        }
        if let Some(frame) = session.input_action(
            movement,
            binary_angle(practice.facing),
            jump,
            action,
            practice.selected,
            now,
        ) {
            platform::send_network(&frame);
        }
        return;
    }
    practice.previous = fighter_positions(&practice.arena);
    // Slot 0 is the local player's whole intent for this tick; the other
    // practice actors stay idle.
    let mut input = ActorInput {
        movement: Some(Axes {
            x: (practice.movement.x * 1000.0) as i16,
            z: (practice.movement.y * 1000.0) as i16,
        }),
        facing: Some(binary_angle(practice.facing)),
        jump: std::mem::take(&mut practice.jump),
        action: take_stop_cast(&mut practice),
        rewind_ticks: 0,
        cast_buffer_ticks: practice.cast_buffer_ticks,
        selected: Some(practice.selected),
        cancel_aura: practice.cancel_aura.take(),
    };
    if let Some(attack) = take_attack(&mut practice) {
        input.action = Some(attack);
    }
    let named = practice.cast_target.take();
    if let Some(spell) = std::mem::take(&mut practice.cast) {
        if let Some(target) = cast_press_target(&practice, spell, named) {
            input.action = Some(CastAction::Cast {
                spell,
                target: Some(target),
            });
        } else {
            practice.feedback = "Select a target";
        }
    }
    if let Some((spell, point)) = practice.cast_at.take() {
        input.action = Some(CastAction::CastAt { spell, point });
    }
    let mut inputs = vec![input];
    let Practice { arena, zone, .. } = &mut *practice;
    if let Some(zone) = zone {
        zone.steer(arena, &mut inputs);
    }
    let events = arena.advance(&inputs);
    if let Some(zone) = zone {
        zone.settle(arena);
    }
    apply_practice_events(&mut practice, events);
}

/// A pending weapon attack press (ADR 0125) as this tick's intent at the
/// selected enemy; with none selected the player is told. A spell pressed
/// on the same tick replaces it (one combat action per tick).
fn take_attack(practice: &mut Practice) -> Option<CastAction> {
    if !std::mem::take(&mut practice.attack) {
        return None;
    }
    // The rules judge the side; the player is never its own target.
    let target = practice.selected.filter(|&target| target != 0);
    if target.is_none() {
        practice.feedback = "Select an enemy first";
    }
    target.map(|target| CastAction::Attack { target })
}

/// A pending "Stop casting" press as this tick's cancel intent. A spell
/// pressed on the same tick replaces it (one combat action per tick).
fn take_stop_cast(practice: &mut Practice) -> Option<CastAction> {
    std::mem::take(&mut practice.stop_cast).then_some(CastAction::Cancel)
}

/// Most practice ticks replayed at once after the tab was hidden: one minute
/// (ADR 0051). Lost time beyond this is dropped.
const PRACTICE_CATCH_UP_MAX_TICKS: u32 = 60 * TICKS_PER_SECOND as u32;

/// Real time the practice round lost to `Time<Virtual>`'s per-frame clamp
/// (browsers stop or throttle frames in hidden tabs), not yet replayed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CatchUp {
    debt_secs: f64,
}
impl CatchUp {
    /// Adds `lost_secs` of unsimulated real time and returns how many whole
    /// `tick_secs` ticks to replay now, at most [`PRACTICE_CATCH_UP_MAX_TICKS`].
    /// The sub-tick remainder is kept; debt beyond the cap is dropped.
    fn take_ticks(&mut self, lost_secs: f64, tick_secs: f64) -> u32 {
        if lost_secs.is_finite() && lost_secs > 0.0 {
            self.debt_secs += lost_secs;
        }
        if !(tick_secs.is_finite() && tick_secs > 0.0) {
            self.debt_secs = 0.0;
            return 0;
        }
        let whole = (self.debt_secs / tick_secs).floor();
        if whole < 1.0 {
            return 0;
        }
        let cap = f64::from(PRACTICE_CATCH_UP_MAX_TICKS);
        if whole >= cap {
            self.debt_secs = 0.0;
            return PRACTICE_CATCH_UP_MAX_TICKS;
        }
        self.debt_secs -= whole * tick_secs;
        whole as u32
    }
}

/// Keeps the practice round on real time when the browser withheld frames
/// (ADR 0051): replays the ticks `FixedUpdate` could not run, with the local
/// player idle, so resource and cooldowns recover as they would online.
fn practice_catch_up(
    mut practice: ResMut<Practice>,
    net: Res<Net>,
    real: Res<Time<Real>>,
    virt: Res<Time<Virtual>>,
    fixed: Res<Time<Fixed>>,
    startup: Option<Res<startup::State>>,
) {
    // The server owns the clock in a match; slow loading frames behind the
    // startup overlay are not time the player spent away.
    if net.session.is_some() || startup.is_some_and(|state| state.watching()) {
        practice.catch_up = CatchUp::default();
        return;
    }
    if virt.was_paused() {
        return;
    }
    // `effective_speed` already includes the clamp, so compare against the
    // requested speed: the difference is real time the fixed loop never saw.
    let lost = real.delta_secs_f64() * virt.relative_speed_f64() - virt.delta_secs_f64();
    let ticks = practice
        .catch_up
        .take_ticks(lost, fixed.timestep().as_secs_f64());
    if ticks == 0 {
        return;
    }
    let idle = ActorInput {
        facing: Some(binary_angle(practice.facing)),
        ..default()
    };
    for _ in 0..ticks {
        if practice.arena.result().is_some() {
            break;
        }
        let events = practice.arena.advance(&[idle]);
        apply_practice_events(&mut practice, events);
    }
    // Draw from where the round now stands rather than sliding from before.
    practice.previous = fighter_positions(&practice.arena);
}

/// Every fighter's world position, for fixed-step interpolation.
fn fighter_positions(arena: &Arena) -> Vec<Vec3> {
    arena.fighters().iter().map(fighter_world).collect()
}

/// Turns one practice tick's events into combat text, bolts and feedback.
fn apply_practice_events(practice: &mut Practice, events: Vec<ArenaEvent>) {
    // The events happened on the tick before the one the arena is at now.
    let tick = practice.arena.tick().saturating_sub(1);
    for event in events {
        practice
            .combat_log
            .record_event(tick, event, practice.arena.fighters());
        match event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } => show_hit(practice, actor, target, damage, source, critical),
            ArenaEvent::Absorbed {
                actor,
                target,
                amount,
                source,
                ..
            } => practice.combat_text.absorb(actor, target, amount, source),
            ArenaEvent::Immune {
                actor,
                target,
                source,
            } => practice
                .combat_text
                .avoid(actor, target, source, combat_text::Avoided::Immune),
            ArenaEvent::Parried {
                actor,
                target,
                source,
            } => {
                practice
                    .combat_text
                    .avoid(actor, target, source, combat_text::Avoided::Parry);
                spell_vfx::on_parried(practice, actor, target, source);
            }
            ArenaEvent::Healed {
                actor,
                target,
                amount,
                source,
                critical,
            } => show_heal(practice, actor, target, amount, source, critical),
            ArenaEvent::CastCompleted {
                actor,
                spell,
                target,
            } => {
                practice
                    .cast_ends
                    .record(actor, spell, cast_ends::Outcome::Completed);
                if actor == 0 {
                    let count = practice.landed.map_or(0, |(_, count)| count);
                    practice.landed = Some((spell, count + 1));
                }
                spell_vfx::on_completed(practice, actor, target, spell);
            }
            // A summon's rising and eating draw their looks (ADR 0127).
            ArenaEvent::Summoned { unit, .. } => spell_vfx::on_summoned(practice, unit),
            ArenaEvent::Anchor {
                actor,
                change: arena_sim::arena::AnchorChange::Opened(spell),
                ..
            } => spell_vfx::on_opened(practice, actor, spell),
            ArenaEvent::Despawned { actor, why } => spell_vfx::on_despawned(practice, actor, why),
            // An aura started over draws as one laid, unless a claw did it
            // (ADR 0127).
            ArenaEvent::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                ..
            } => spell_vfx::on_refreshed(practice, actor, target, spell, Some(effect)),
            // An aura or control landing draws its spell (ADR 0122).
            ArenaEvent::AuraApplied {
                actor,
                target,
                spell,
                effect,
                ..
            } => spell_vfx::on_applied(practice, actor, target, spell, Some(effect)),
            ArenaEvent::ControlApplied {
                actor,
                target,
                spell,
                ..
            } => spell_vfx::on_applied(practice, actor, target, spell, None),
            // A purge lays nothing: what it took off its enemy draws it; so
            // does what a cleanse moved onto its caster (Shoulder the Wound).
            ArenaEvent::Dispelled {
                actor,
                target,
                spell,
                aura_caster,
                aura,
            } => spell_vfx::on_dispelled(practice, (actor, target), spell, (aura_caster, aura)),
            // A strain's jump draws its thread (ADR 0127: Catching Fever).
            ArenaEvent::Spread {
                actor,
                from,
                to,
                spell,
            } => spell_vfx::on_spread(practice, actor, (from, to), spell),
            // A link moving health pulses along it (ADR 0113, 0127:
            // Kinbond, Communion of Blood, Exchanged Hearts).
            ArenaEvent::Transferred { from, to, link, .. } => {
                spell_vfx::on_transferred(practice, (from, to), link);
            }
            ArenaEvent::Displaced {
                actor,
                target,
                spell,
                kind,
                from,
                to,
            } => {
                let teleport = kind == arena_sim::arena::Displacement::Teleport;
                // A teleport behind the target faces it (ADR 0106): the
                // player's heading takes the turn, or the next tick's
                // input would turn it straight back.
                if teleport && target == 0 && spell.teleport_faces_target() {
                    let heading = network::yaw(practice.arena.fighters()[0].facing);
                    practice.facing = heading;
                    practice.turned = Some(heading);
                }
                spell_vfx::on_displaced(practice, Some(actor), target, spell, teleport, (from, to));
            }
            ArenaEvent::CastInterrupted {
                actor,
                spell,
                reason,
                by,
            } => {
                practice
                    .cast_ends
                    .record(actor, spell, cast_ends::Outcome::interrupted(reason));
                if actor == 0 {
                    practice.feedback = interrupt_feedback(reason);
                }
                if let Some(by) = by {
                    spell_vfx::on_interrupt(practice, by, actor);
                }
            }
            ArenaEvent::Finished(arena_sim::arena::RoundResult::TimeLimitDraw) => {
                practice.feedback = "Time's up · draw · reset to play again";
            }
            ArenaEvent::Finished(_) => {
                practice.feedback = "Round complete";
            }
            // A second jump press in flight or cancelling while idle is harmless.
            ArenaEvent::Rejected {
                reason:
                    arena_sim::arena::Rejection::Airborne | arena_sim::arena::Rejection::NotCasting,
                ..
            } => (),
            ArenaEvent::Rejected { actor: 0, reason } => {
                practice.feedback = if reason == arena_sim::arena::Rejection::MatchOver
                    && practice.arena.result() == Some(arena_sim::arena::RoundResult::TimeLimitDraw)
                {
                    "Time's up · draw · reset to play again"
                } else {
                    rejection_feedback(reason)
                };
            }
            _ => (),
        }
    }
    // Each fighter's health as the next tick begins, for its deaths.
    practice
        .combat_log
        .end_tick(tick, practice.arena.fighters());
}
/// The action bar's status for the local player (actor 0) casting `spell`.
fn spell_status(arena: &Arena, spell: SpellId, target: Option<usize>) -> &'static str {
    // A ground spell (ADR 0101) is judged as if cast where the player
    // stands: "Ready" means everything but the point, which aiming shows.
    let check = if spell.targets_ground() {
        arena.can_cast_at(0, spell, arena.fighters()[0].position)
    } else {
        let resolved = resolve_cast_target(arena, spell, target);
        let Some(target) = resolved else {
            return "Select a target";
        };
        arena.can_cast(0, spell, Some(target))
    };
    match check {
        Ok(()) => "Ready",
        Err(arena_sim::arena::Rejection::OutOfRange) => "Out of range",
        Err(arena_sim::arena::Rejection::Cooldown) => "On cooldown",
        Err(arena_sim::arena::Rejection::GlobalCooldown) => "Global cooldown",
        Err(arena_sim::arena::Rejection::AlreadyCasting) => "Casting",
        Err(arena_sim::arena::Rejection::NotEnoughResource) => "Not enough resource",
        Err(arena_sim::arena::Rejection::Silenced) => "Locked out",
        Err(arena_sim::arena::Rejection::Stunned) => "Crowd controlled",
        Err(arena_sim::arena::Rejection::Disarmed) => "Disarmed",
        Err(arena_sim::arena::Rejection::NotInKit) => "Not your class's spell",
        Err(arena_sim::arena::Rejection::Moving) => "Stand still to cast",
        Err(arena_sim::arena::Rejection::LineOfSight) => "Line of sight blocked",
        Err(arena_sim::arena::Rejection::NotFacing) => FACING_FEEDBACK,
        Err(arena_sim::arena::Rejection::InvalidPoint) => INVALID_POINT_FEEDBACK,
        Err(arena_sim::arena::Rejection::InvalidTarget) => "Invalid target",
        Err(arena_sim::arena::Rejection::Untargetable) => "Cannot be targeted",
        Err(arena_sim::arena::Rejection::CannotAct) => "Can't act now",
        Err(arena_sim::arena::Rejection::Rooted) => "Rooted",
        // A ground spell's point is the reticle's business, judged where
        // the player stands here: never too close on the bar.
        Err(arena_sim::arena::Rejection::TooClose) if spell.targets_ground() => "Ready",
        Err(arena_sim::arena::Rejection::TooClose) => "Too close",
        // A spell that needs the caster's summons (ADR 0110).
        Err(arena_sim::arena::Rejection::NoSummons) => "No summons",
        // A spell relayed through the caster's companion (ADR 0111).
        Err(arena_sim::arena::Rejection::NoCompanion) => "No companion",
        Err(arena_sim::arena::Rejection::NoBond) => "No bond",
        // A spell that needs one of the caster's ground anchors (ADR 0117).
        Err(arena_sim::arena::Rejection::NoAnchor) => "No Tear in reach",
        // Before the round only friendly spells (ADR 0119).
        Err(arena_sim::arena::Rejection::Preparation) => "After the gates open",
        Err(arena_sim::arena::Rejection::NoSwings) => "No weapon attacks here",
        // The player is down while teammates may fight on: not the round's end.
        Err(arena_sim::arena::Rejection::InvalidActor) => "You are defeated",
        Err(_) => "Round complete",
    }
}

/// The action bar's status for the local player (actor 0) attacking
/// `target` (ADR 0125): its basic spell's status for a caster, the
/// engagement's for a weapon.
fn attack_status(arena: &Arena, target: usize) -> &'static str {
    match arena.fighters()[0].class_kit().attack {
        Some(Attack::Spell(spell)) => spell_status(arena, spell, Some(target)),
        Some(Attack::Weapon) => match arena.can_attack(0, target) {
            Ok(()) => "Ready",
            Err(arena_sim::arena::Rejection::InvalidTarget) => "Select an enemy",
            Err(arena_sim::arena::Rejection::Untargetable) => "Cannot be targeted",
            Err(arena_sim::arena::Rejection::Preparation) => "After the gates open",
            Err(arena_sim::arena::Rejection::NoSwings) => "No weapon attacks here",
            Err(arena_sim::arena::Rejection::InvalidActor) => "You are defeated",
            Err(_) => "Round complete",
        },
        None => "Not your class's spell",
    }
}

/// Feedback when a defeated player tries to act while the round goes on.
const DEFEATED_FEEDBACK: &str = "You are defeated";

/// Feedback when a melee blow needs its enemy in front (ADR 0167).
const FACING_FEEDBACK: &str = "You are facing the wrong way";

/// Feedback when the server refuses a ground cast's point (ADR 0101).
const INVALID_POINT_FEEDBACK: &str = "Can't target that location";

/// Feedback when a ground cast is confirmed with the cursor off the floor.
const NO_POINT_FEEDBACK: &str = "Aim at the ground";

/// A hit as the player sees it (ADR 0096): a floating number naming its
/// spell, the player's own feedback line, and the spell's visual (its
/// `vfx_id` look, ADR 0122).
fn show_hit(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    damage: u32,
    source: Source,
    critical: bool,
) {
    practice
        .combat_text
        .hit(actor, target, damage, source, critical);
    if actor == 0 {
        practice.feedback = source_feedback(source, false);
    }
    if !matches!(source, Source::Periodic(_)) {
        spell_vfx::on_struck(practice, actor, target, source);
    }
    spell_vfx::on_blow(practice, actor, target, source);
}

/// A heal as the player sees it: a floating number naming its spell, the
/// player's own feedback line, and the spell's visual (ADR 0122).
fn show_heal(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    amount: u32,
    source: Source,
    critical: bool,
) {
    practice
        .combat_text
        .record(actor, target, i64::from(amount), source, critical);
    if actor == 0 {
        practice.feedback = source_feedback(source, true);
    }
    spell_vfx::on_blow(practice, actor, target, source);
}

/// The player's feedback line for a hit or heal from `source`, named from
/// the combat data (`Rift Bolt hit`, `Mend healed`), made once per spell.
fn source_feedback(source: Source, heal: bool) -> &'static str {
    static LINES: std::sync::OnceLock<Vec<[String; 2]>> = std::sync::OnceLock::new();
    let lines = LINES.get_or_init(|| {
        SpellId::all()
            .iter()
            .map(|spell| {
                let name = &spell.spell().name;
                [format!("{name} hit"), format!("{name} healed")]
            })
            .collect()
    });
    match source.spell() {
        Some(spell) => lines[spell.index()][usize::from(heal)].as_str(),
        None if heal => "Healed",
        None => "Hit",
    }
}

fn interrupt_feedback(reason: arena_sim::arena::InterruptReason) -> &'static str {
    match reason {
        arena_sim::arena::InterruptReason::Interrupted => "Cast interrupted",
        arena_sim::arena::InterruptReason::Moved => "Cast cancelled by movement",
        arena_sim::arena::InterruptReason::OutOfRange => "Out of range",
        arena_sim::arena::InterruptReason::LineOfSight => "Line of sight blocked",
        arena_sim::arena::InterruptReason::NotFacing => FACING_FEEDBACK,
        _ => "Cast cancelled",
    }
}

fn rejection_feedback(reason: arena_sim::arena::Rejection) -> &'static str {
    match reason {
        arena_sim::arena::Rejection::OutOfRange => "Out of range",
        arena_sim::arena::Rejection::Cooldown => "On cooldown",
        arena_sim::arena::Rejection::GlobalCooldown => "Global cooldown",
        arena_sim::arena::Rejection::AlreadyCasting => "Already casting",
        arena_sim::arena::Rejection::NotEnoughResource => "Not enough resource",
        arena_sim::arena::Rejection::Moving => "Stand still to cast",
        arena_sim::arena::Rejection::Silenced => "Locked out",
        arena_sim::arena::Rejection::Stunned => "You can't act while crowd controlled",
        arena_sim::arena::Rejection::Disarmed => "You are disarmed",
        arena_sim::arena::Rejection::NotInKit => "Your class does not have that spell",
        arena_sim::arena::Rejection::LineOfSight => "Line of sight blocked",
        arena_sim::arena::Rejection::NotFacing => FACING_FEEDBACK,
        // A ground cast's point off the open floor (ADR 0101).
        arena_sim::arena::Rejection::InvalidPoint => INVALID_POINT_FEEDBACK,
        // An immunity (ADR 0104): the target's, or the player's own.
        arena_sim::arena::Rejection::Untargetable => "That target can't be targeted now",
        arena_sim::arena::Rejection::CannotAct => "You can't act now",
        // A charge or leap while rooted (ADR 0106).
        arena_sim::arena::Rejection::Rooted => "Rooted",
        // A charge or a leap needs a run-up (ADR 0106).
        arena_sim::arena::Rejection::TooClose => "Too close",
        // Too few of the caster's summons (ADR 0110).
        arena_sim::arena::Rejection::NoSummons => "No summons",
        // A companion down or out of control (ADR 0111).
        arena_sim::arena::Rejection::NoCompanion => "Your companion can't do that now",
        arena_sim::arena::Rejection::NoBond => "You have no bond",
        // None of the caster's ground anchors in reach (ADR 0117).
        arena_sim::arena::Rejection::NoAnchor => "Nothing of yours in reach for that",
        // Before the round only friendly spells (ADR 0119).
        arena_sim::arena::Rejection::Preparation => "Only friendly spells until the gates open",
        // A weapon's attack where auto attacks are off (ADR 0125).
        arena_sim::arena::Rejection::NoSwings => "Weapons don't swing here",
        arena_sim::arena::Rejection::MatchOver => "Round complete",
        // The player's own fighter is down; in a team match the round goes on.
        arena_sim::arena::Rejection::InvalidActor => DEFEATED_FEEDBACK,
        _ => "Not possible now",
    }
}

/// Exchanges frames with the browser's socket and shows the server's state.
/// Without a match from the runtime this does nothing, and leaving one
/// returns to a fresh local practice round.
fn network_receive(
    mut net: ResMut<Net>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    mut spec_cam: ResMut<SpectatorCamera>,
    mut map: ResMut<ActiveMap>,
    time: Res<Time<Real>>,
    mut fixed: ResMut<Time<Fixed>>,
) {
    let now = time.elapsed_secs_f64();
    net.now = now;
    // In a match inputs follow the server's ticks as measured on this
    // clock, paced to keep this player's queue on the server near one input;
    // otherwise it is the plain rules tick.
    let (pace, rate) = net
        .session
        .as_ref()
        .map_or((1.0, TICKS_PER_SECOND as f64), |session| {
            (session.pace(), session.tick_rate())
        });
    let timestep = std::time::Duration::from_secs_f64(pace / rate);
    if fixed.timestep() != timestep {
        fixed.set_timestep(timestep);
    }
    let Some(feed) = platform::read_network() else {
        if net.session.take().is_some() {
            net.last_status = None;
            net.last_appearances_version = 0;
            net.last_handles.clear();
            net.last_tags.clear();
            net.last_cosmetics.clear();
            *spec_cam = SpectatorCamera::default();
            platform::network_appearances("null");
            platform::network_handles("null");
            platform::network_tags("null");
            platform::network_cosmetics("null");
            // A Proving Ground the server's world never replaced stays.
            if practice.zone.is_none() {
                // Practice is on the queue's map, not one a match left behind.
                let home = ActiveMap::default();
                if map.id() != home.id() {
                    *map = home;
                }
                restart(&mut practice, &mut orbit, &map.0, 1);
                practice.feedback = "Left the match · practice round";
            }
        }
        return;
    };
    if net.session.is_none() {
        practice.feedback = "Connecting to the match…";
    }
    // A match plays on the server's map, which its `Welcome` names by the
    // file's hash; one this build does not have ends the session below.
    if let Some(named) = network::welcomed_map(&feed).and_then(arena_map::built_in_by_hash)
        && (map.id() != named.hash || map.0 != named.map)
    {
        *map = ActiveMap::built_in(named);
    }
    let Net {
        session,
        last_status,
        last_appearances_version,
        last_handles,
        last_tags,
        last_cosmetics,
        ..
    } = &mut *net;
    let session = session.get_or_insert_default();
    let rejections = session.receive(&feed, now, &map.0.layout);
    // The Proving Ground closes in the frame the match or the hub world
    // stands, so the arena is not drawn between them.
    if practice.zone.is_some() && session.stands() {
        restart(&mut practice, &mut orbit, &map.0, 1);
    }
    let appearances_version = session.appearances_version();
    if appearances_version != *last_appearances_version {
        let json = session.appearances_json();
        platform::network_appearances(&json);
        *last_appearances_version = appearances_version;
    }
    if session.handles() != last_handles.as_slice() {
        *last_handles = session.handles().to_vec();
        platform::network_handles(&network::handles_json(last_handles));
    }
    if session.tags() != last_tags.as_slice() {
        *last_tags = session.tags().to_vec();
        platform::network_tags(&network::tags_json(last_tags));
    }
    if session.cosmetics() != last_cosmetics.as_slice() {
        *last_cosmetics = session.cosmetics().to_vec();
        platform::network_cosmetics(&network::cosmetics_json(last_cosmetics));
    }
    // A new match starts facing where the server placed this player: out of
    // its starting room. The camera starts behind it.
    if let Some(heading) = session.take_initial_heading() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    // A teleport behind its target turned the player to face it (ADR
    // 0106): the heading it sends from now on keeps the turn.
    if let Some(heading) = session.take_turn() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    if let Some(frame) = session.ping(now) {
        platform::send_network(&frame);
    }
    if session.map_differs() == Some(true) && session.is_hub() {
        practice.feedback = "This build's map differs from the server's";
    }
    for reason in rejections {
        // A second jump press in flight or cancelling while idle is harmless.
        if !matches!(
            reason,
            arena_sim::arena::Rejection::Airborne | arena_sim::arena::Rejection::NotCasting
        ) {
            practice.feedback = rejection_feedback(reason);
        }
    }
    if let Some(mut view) = session.view(time.delta_secs_f64(), now) {
        // The HUD's range and sight checks use where the player sees itself,
        // while combat authority (health, resources, casts, cooldowns) stays
        // strictly server-owned.
        if let Some(predicted) = session.predicted() {
            view.fighters[0].position = predicted.position;
            view.fighters[0].height = predicted.height;
            view.fighters[0].vertical_velocity = predicted.vertical_velocity;
            view.fighters[0].momentum = predicted.momentum;
            view.fighters[0].facing = predicted.facing;
        }
        // The free casts this player spent (ADR 0114): the wire carries no
        // ledger, so the rebuilt fighter takes the session's record, and
        // the action bar shows a spent one cooling down as the server has.
        if !session.is_spectator() && !view.fighters.is_empty() {
            // Only units still on the roster (a summon there may be gone).
            let len = view.fighters.len();
            let own = &mut view.fighters[0];
            own.ledger.entries = session
                .spent_free_casts(view.tick)
                .into_iter()
                .filter(|entry| entry.other < len)
                .collect();
        }
        if let Some((slots, next_id)) = view.world.clone() {
            // A hub world (ADR 0057): its own rules and plaza.
            if practice.arena.tick() != view.tick
                || practice.arena.slots() != slots.as_slice()
                || practice.arena.fighters() != view.fighters.as_slice()
            {
                // The session keeps only rosters the rules accept; keep the
                // last world if one ever is not.
                if let Some(world) =
                    Arena::restore_hub(view.tick, slots, view.fighters.clone(), next_id)
                {
                    // A target whose slot someone else now holds is not
                    // kept: the newcomer was never picked.
                    let held = |arena: &Arena, actor: usize| arena.slots().get(actor).map(|s| s.id);
                    if practice
                        .selected
                        .is_some_and(|actor| held(&practice.arena, actor) != held(&world, actor))
                    {
                        practice.selected = None;
                    }
                    // Effects and clips of another world, or of a slot's
                    // former holder, are not this one's (ADR 0127).
                    if world.tick() < practice.arena.tick()
                        || practice.arena.rules() != world.rules()
                    {
                        practice.vfx = spell_vfx::Effects::default();
                    } else {
                        let slots = world.slots().len().max(practice.arena.slots().len());
                        for actor in 0..slots {
                            if held(&practice.arena, actor) != held(&world, actor) {
                                practice.vfx.forget(actor);
                            }
                        }
                    }
                    practice.arena = world;
                }
            }
        } else if practice.arena.tick() != view.tick
            || practice.arena.rules() != arena_sim::arena::Rules::Match
            || practice.arena.max_round_ticks() != session.round_ticks()
            || practice.arena.preparation_ticks() != session.preparation_ticks()
            || practice.arena.fighters() != view.fighters.as_slice()
            || practice.arena.result() != view.result
        {
            // A new match: the last world's effects and clips are not its.
            if view.tick < practice.arena.tick()
                || practice.arena.rules() != arena_sim::arena::Rules::Match
            {
                practice.vfx = spell_vfx::Effects::default();
            }
            practice.arena =
                Arena::restore(map.0.layout.clone(), view.tick, view.fighters, view.result)
                    .and_then(|arena| arena.with_round_limit(session.round_ticks()))
                    .and_then(|arena| arena.with_preparation(session.preparation_ticks()))
                    .expect("the session only keeps complete rosters and valid round limits");
        }
        // Nothing opened or ended between an old connection and this one.
        practice.vfx.edges.settle(session.settling());
        // A target that slips into hiding (ADR 0112) is dropped too.
        practice.hidden = view.hidden.clone();
        if practice
            .selected
            .is_some_and(|actor| !practice.can_pick(actor))
        {
            practice.selected = None;
        }
        let count = view.positions.len();
        if session.is_spectator() {
            practice.selected = None;
            practice.facings.resize(count, 0.0);
            practice.facings.copy_from_slice(&view.facings);
        } else {
            if practice.selected.is_some_and(|actor| actor >= count) {
                practice.selected = None;
            }
            practice.facings.resize(count, 0.0);
            // The player's own heading stays local for responsive turning.
            practice.facings[1..].copy_from_slice(&view.facings[1..]);
        }
        practice.previous = view.positions.clone();
        practice.remote = Some(view.positions);
        practice.connected = Some(view.connected);
        practice.scoreboard = view.scoreboard;
        for (tick, logged) in view.logged {
            practice.combat_log.record(tick, logged);
        }
        for shown in view.shown {
            match shown {
                network::Shown::Hit {
                    actor,
                    target,
                    damage,
                    source,
                    critical,
                } => show_hit(&mut practice, actor, target, damage, source, critical),
                network::Shown::Absorbed {
                    actor,
                    target,
                    amount,
                    source,
                } => practice.combat_text.absorb(actor, target, amount, source),
                // A summon's rising and eating draw their looks (ADR 0127).
                network::Shown::Summoned { unit } => spell_vfx::on_summoned(&mut practice, unit),
                network::Shown::Opened { actor, spell } => {
                    spell_vfx::on_opened(&mut practice, actor, spell);
                }
                network::Shown::Despawned { actor, why } => {
                    spell_vfx::on_despawned(&mut practice, actor, why);
                }
                network::Shown::Avoided {
                    actor,
                    target,
                    source,
                    parried,
                } => {
                    practice.combat_text.avoid(
                        actor,
                        target,
                        source,
                        if parried {
                            combat_text::Avoided::Parry
                        } else {
                            combat_text::Avoided::Immune
                        },
                    );
                    if parried {
                        spell_vfx::on_parried(&mut practice, actor, target, source);
                    }
                }
                network::Shown::Healed {
                    actor,
                    target,
                    amount,
                    source,
                    critical,
                } => show_heal(&mut practice, actor, target, amount, source, critical),
                network::Shown::CastCompleted {
                    actor,
                    spell,
                    target,
                } => {
                    practice
                        .cast_ends
                        .record(actor, spell, cast_ends::Outcome::Completed);
                    spell_vfx::on_completed(&mut practice, actor, target, spell);
                }
                network::Shown::CastInterrupted {
                    actor,
                    spell,
                    reason,
                    by,
                } => {
                    practice.cast_ends.record(
                        actor,
                        spell,
                        cast_ends::Outcome::interrupted(reason),
                    );
                    if actor == 0 {
                        practice.feedback = interrupt_feedback(reason);
                    }
                    if let Some(by) = by {
                        spell_vfx::on_interrupt(&mut practice, by, actor);
                    }
                }
                network::Shown::Applied {
                    actor,
                    target,
                    spell,
                    effect,
                    refreshed: false,
                } => spell_vfx::on_applied(&mut practice, actor, target, spell, effect),
                network::Shown::Applied {
                    actor,
                    target,
                    spell,
                    effect,
                    refreshed: true,
                } => spell_vfx::on_refreshed(&mut practice, actor, target, spell, effect),
                network::Shown::Spread {
                    actor,
                    from,
                    to,
                    spell,
                } => spell_vfx::on_spread(&mut practice, actor, (from, to), spell),
                network::Shown::Dispelled {
                    actor,
                    target,
                    spell,
                    aura_caster,
                    aura,
                } => match aura_caster {
                    Some(aura_caster) => spell_vfx::on_dispelled(
                        &mut practice,
                        (actor, target),
                        spell,
                        (aura_caster, aura),
                    ),
                    None => spell_vfx::on_applied(&mut practice, actor, target, spell, None),
                },
                network::Shown::Transferred { from, to, link } => {
                    spell_vfx::on_transferred(&mut practice, (from, to), link);
                }
                network::Shown::Finished { outcome } => {
                    practice.feedback = match outcome {
                        network::Outcome::Won => "Victory · the match closes shortly",
                        network::Outcome::Lost => "Defeat · the match closes shortly",
                        network::Outcome::Draw => "Draw · the match closes shortly",
                        network::Outcome::TimeLimitDraw => {
                            "Time's up · draw · the match closes shortly"
                        }
                    };
                }
                // The veil drops every enemy's target on its bearer, near
                // or far (ADR 0112).
                network::Shown::Veiled { target } => {
                    if practice.selected == Some(target)
                        && arena_sim::arena::enemies(practice.arena.slots(), 0, target)
                    {
                        practice.selected = None;
                    }
                }
                network::Shown::Displaced {
                    actor,
                    target,
                    spell,
                    teleport,
                    from,
                    to,
                } => spell_vfx::on_displaced(
                    &mut practice,
                    actor,
                    target,
                    spell,
                    teleport,
                    (from, to),
                ),
                network::Shown::Jumped { .. } | network::Shown::CastStarted { .. } => {}
            }
        }
    }
    // Tell the runtime about phase changes at once, and stats 4 times a second.
    let phase = session.phase;
    if last_status.is_none_or(|(at, previous)| previous != phase || now - at >= 0.25) {
        let status = session.status_json();
        platform::network_status(&status);
        *last_status = Some((now, phase));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn present(
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    spec_cam: Res<SpectatorCamera>,
    startup: Res<startup::State>,
    (preview, statures): (Res<appearance::Preview>, Res<stature::Statures>),
    obstacles: Query<(
        &camera::Obstacle,
        Has<hub::PlazaObstacle>,
        Has<proving::ZoneEntity>,
    )>,
    added_obstacles: Query<(), Added<camera::Obstacle>>,
    mut removed_obstacles: RemovedComponents<camera::Obstacle>,
    mut cached_obstacles: Local<Vec<camera::Obstacle>>,
    mut cached_for: Local<(bool, bool)>,
    fixed: Res<Time<Fixed>>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    mut fighters: Query<(&FighterVisual, &mut Transform, &mut Visibility), Without<Camera>>,
    mut cameras: Query<&mut Transform, (With<Camera>, Without<FighterVisual>)>,
    net: Option<Res<Net>>,
    hub: Option<Res<hub::Hub>>,
) {
    let spectating = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(network::Session::is_spectator);
    let mut positions = [Vec3::ZERO; MAX_ACTORS];
    let count = match &practice.remote {
        // In a network match the player's own fighter is predicted, drawn
        // part-way through the current fixed tick like local practice.
        Some(remote) => {
            let count = remote.len().min(positions.len());
            positions[..count].copy_from_slice(&remote[..count]);
            let own = net
                .as_ref()
                .and_then(|net| net.session.as_ref())
                .and_then(network::Session::own);
            if let Some(own) = own
                && count > 0
            {
                positions[0] = own.at(fixed.overstep_fraction());
            }
            count
        }
        None => {
            let fighters = practice.arena.fighters();
            let count = fighters.len().min(positions.len());
            let overstep = fixed.overstep_fraction();
            for i in 0..count {
                // One summoned since the last tick has no place before this.
                let now = fighter_world(&fighters[i]);
                let before = practice.previous.get(i).copied().unwrap_or(now);
                positions[i] = before.lerp(now, overstep);
            }
            count
        }
    };
    let positions = &positions[..count];
    let obstacles_changed =
        !added_obstacles.is_empty() || removed_obstacles.read().next().is_some();
    // In a hub world the boom meets only the plaza, never the hidden arena.
    // Nor the arena in the Proving Ground.
    let scene = (
        hub.as_ref().is_some_and(|hub| hub.active()),
        practice.zone.is_some(),
    );
    if obstacles_changed
        || *cached_for != scene
        || (cached_obstacles.is_empty() && !obstacles.is_empty())
    {
        *cached_for = scene;
        cached_obstacles.clear();
        cached_obstacles.extend(
            obstacles
                .iter()
                .filter(|(_, plaza, zone)| (*plaza, *zone) == scene)
                .map(|(obstacle, ..)| *obstacle),
        );
    }
    // Time may be slowed or stopped in the Proving Ground; the camera is not.
    let camera_secs = match real {
        Some(real) if practice.zone.is_some() => real.delta_secs().min(0.25),
        _ => time.delta_secs(),
    };
    practice.combat_text.advance(time.delta_secs());
    practice.cast_ends.advance(time.delta_secs());
    practice.combat_log.advance(time.delta_secs());
    let mut hidden_actor: Option<usize> = None;
    if let Ok(mut camera) = cameras.single_mut()
        && preview.open
        && !spectating
        && startup.sweep().is_none()
    {
        *camera = preview_camera(
            positions[0],
            practice.facing,
            (&preview, statures.factor(0)),
            &cached_obstacles,
        );
        // The ordinary boom snaps back from where it was when closed.
        orbit.eye = None;
        orbit.focus = positions[0];
    } else if let Ok(mut camera) = cameras.single_mut() {
        if spectating && spec_cam.follow.is_none() && startup.sweep().is_none() {
            let look = spec_cam.look_direction();
            *camera = Transform::from_translation(spec_cam.position).looking_to(look, Vec3::Y);
            orbit.eye = Some(spec_cam.position);
            orbit.focus = spec_cam.position;
        } else {
            let follow_actor = if spectating {
                spec_cam
                    .follow
                    .filter(|&a| a < positions.len())
                    .unwrap_or(0)
            } else {
                0
            };
            // Behind the loading overlay the camera sweeps around the player so
            // every direction is drawn (and its GPU work done) before play. The
            // eye snaps there and back rather than easing into the first view.
            let sweep = startup.sweep();
            orbit.shown = if sweep.is_some() {
                orbit.distance
            } else {
                camera::ease_zoom(orbit.shown, orbit.distance, camera_secs)
            };
            // The eyes and chest of the body followed, however tall it is.
            let focus = positions[follow_actor]
                + Vec3::Y * camera::focus_height(orbit.shown, statures.height(follow_actor));
            orbit.focus = focus;
            let direction = Quat::from_rotation_y(orbit.yaw + sweep.unwrap_or(0.0))
                * Vec3::new(0.0, orbit.pitch.sin(), orbit.pitch.cos());
            // First person sits at the eyes and looks along the boom; there is no
            // boom to collide, and a near-zero offset would give a noisy view.
            let first_person = sweep.is_none() && camera::first_person(orbit.shown);
            let eye = if first_person {
                focus
            } else {
                camera::resolve_eye(
                    focus,
                    direction,
                    orbit.shown,
                    orbit.eye.filter(|_| sweep.is_none()),
                    camera_secs,
                    &cached_obstacles,
                )
            };
            orbit.eye = sweep.is_none().then_some(eye);
            // Never render the focused model from inside it.
            if camera::hides_player(focus, eye) {
                hidden_actor = Some(follow_actor);
            }
            // Keep a valid view direction even if the focus is inside an obstacle.
            let view = (focus - eye)
                .try_normalize()
                .filter(|_| !first_person)
                .unwrap_or(-direction);
            *camera = Transform::from_translation(eye).looking_to(view, Vec3::Y);
        }
    }
    for (fighter, mut transform, mut visibility) in &mut fighters {
        *visibility = if fighter.0 < positions.len()
            && hidden_actor != Some(fighter.0)
            && practice.shows(fighter.0)
        {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if fighter.0 >= positions.len() {
            continue;
        }
        transform.translation = positions[fighter.0];
        // A summon (ADR 0110) is drawn as a smaller body of its team's
        // colour until it has a model of its own; a mirror is its owner's
        // shadow, as large as its owner.
        transform.scale = Vec3::splat(
            if practice
                .arena
                .fighters()
                .get(fighter.0)
                .is_some_and(|unit| unit.unit.is_some() && shade::caster_of(unit).is_none())
            {
                SUMMON_SCALE
            } else {
                1.0
            },
        );
        transform.rotation = Quat::from_rotation_y(if fighter.0 == 0 && !spectating {
            practice.facing
        } else {
            drawn_facing(&practice, fighter.0)
        });
    }
    practice.frames = practice.frames.saturating_add(1);
}
/// Close-up framing for the customization screen: in front of the player,
/// turned by the preview yaw and raised or lowered by its pitch as the
/// ordinary orbit is (the floor shortens the boom from below), with the
/// character left of centre so the
/// options panel on the right does not cover it.
fn preview_camera(
    feet: Vec3,
    facing: f32,
    (preview, stature): (&appearance::Preview, f32),
    obstacles: &[camera::Obstacle],
) -> Transform {
    let (height, distance) = preview.framing(stature);
    let focus = feet + Vec3::Y * height;
    let forward = Quat::from_rotation_y(facing) * Vec3::NEG_Z;
    let (lift, level) = preview.pitch.sin_cos();
    let direction =
        (Quat::from_rotation_y(preview.yaw) * forward * level + Vec3::Y * lift).normalize();
    // Walls still shorten the boom (a starting room is small), but never
    // below arm's length of the face.
    let eye = camera::resolve_eye(focus, direction, distance, None, 0.0, obstacles);
    let eye = if eye.distance(focus) < 0.6 {
        focus + direction * 0.6
    } else {
        eye
    };
    let view = (focus - eye).normalize();
    let right = view.cross(Vec3::Y).normalize_or_zero();
    let aim = focus + right * eye.distance(focus) * 0.22;
    Transform::from_translation(eye).looking_at(aim, Vec3::Y)
}
#[allow(clippy::too_many_arguments)]
fn publish(
    practice: Res<Practice>,
    startup: Res<startup::State>,
    map: Res<ActiveMap>,
    orbit: Res<Orbit>,
    spec_cam: Res<SpectatorCamera>,
    net: Option<Res<Net>>,
    (character, statures): (Res<character::CharacterModel>, Res<stature::Statures>),
    cameras: Query<(&Camera, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    bodies: Query<&character_animation::Controller>,
    mut cached_blockers: Local<Option<Vec<prism::Prism>>>,
    mut json: Local<String>,
    mut spells: Local<SpellsJson>,
    counts: EngineCounts,
    sensed: Option<Res<stations::Sensed>>,
) {
    use std::fmt::Write;
    let spectating = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(network::Session::is_spectator);
    let fighters = practice.arena.fighters();
    // A hub world (ADR 0057): tags by team, vacant slots left out.
    let in_world = !practice.arena.slots().is_empty();
    let tags = unit_tags(&practice.arena);
    let player = &fighters[0];
    let target = &fighters[1];
    let selected_target = &fighters[practice.selected.unwrap_or(1)];
    let distance =
        (player.position.distance_squared(selected_target.position) as f64).sqrt() / 1000.0;
    let rate = page_tick_rate(net.as_ref().and_then(|net| net.session.as_ref()));
    let cooldown = player
        .cooldown_remaining(SpellId::attack())
        .max(player.gcd_remaining) as f64
        / rate;
    let attack_status = attack_status(&practice.arena, practice.selected.unwrap_or(1));
    let camera_view = cameras.single().ok();
    let screen = camera_view
        .and_then(|(camera, transform)| {
            camera
                .world_to_viewport(transform, world(target.position) + Vec3::Y)
                .ok()
        })
        .unwrap_or(Vec2::splat(-1.0));
    let mut visual_positions = [None::<Vec3>; MAX_ACTORS];
    for (unit, transform) in &visuals {
        if unit.0 < fighters.len() && unit.0 < visual_positions.len() && practice.shows(unit.0) {
            visual_positions[unit.0] = Some(transform.translation());
        }
    }
    if map.is_changed() {
        *cached_blockers = None;
    }
    let hovered = platform::read_hover()
        .and_then(|cursor| {
            camera_view
                .and_then(|(camera, transform)| camera.viewport_to_world(transform, cursor).ok())
        })
        .and_then(|ray| {
            let open: Vec<prism::Prism> = Vec::new();
            let blockers: &[prism::Prism] = if in_world {
                &open
            } else {
                cached_blockers.get_or_insert_with(|| hover::pillar_blockers(&map.0))
            };
            hover::pick(
                ray,
                visual_positions
                    .iter()
                    .enumerate()
                    .filter_map(|(id, pos)| pos.map(|p| (id, p, statures.factor(id)))),
                blockers,
            )
        });

    json.clear();
    let _ = write!(
        json,
        r#"{{"startup":{},"spectating":{},"hub":{},"spectatorFollow":"#,
        startup.json(),
        spectating,
        in_world,
    );
    match spec_cam
        .follow
        .filter(|&a| spectating && a < fighters.len())
    {
        Some(actor) => {
            let _ = write!(json, "{actor}");
        }
        None => json.push_str("null"),
    }
    // A world has no team size; the page lays its frames out as for 3v3.
    let _ = write!(
        json,
        r#","teamSize":{},"selectedActor":"#,
        // Players only: summons follow them (ADR 0110).
        if in_world {
            3
        } else {
            arena_sim::arena::seats_of(fighters) / 2
        },
    );
    match practice.selected {
        Some(actor) => {
            let _ = write!(json, "{actor}");
        }
        None => json.push_str("null"),
    }
    write_aiming_json(&mut json, &practice);
    json.push_str(r#","roster":["#);
    let mut first_unit = true;
    for (actor, fighter) in fighters.iter().enumerate() {
        // Players only: summons have their own list (ADR 0111).
        if tags[actor].is_empty() || fighter.unit.is_some() {
            continue;
        }
        if !first_unit {
            json.push(',');
        }
        first_unit = false;
        let _ = write!(
            json,
            r#"{{"actor":{},"tag":"{}","class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"resources":"#,
            actor,
            tags[actor],
            // The page sizes and checks each unit by its own class (ADR 0095).
            fighter.class.index(),
            // Ground position (mm), for the page's tab targeting cone.
            fighter.position.x,
            fighter.position.z,
            fighter.health,
            primary_resource(fighter),
            fighter.gcd_remaining,
            fighter.lockouts.longest(),
            lockout_school_json(fighter),
        );
        write_resources_json(&mut json, fighter);
        json.push_str(r#","cast":"#);
        write_active_cast_json(&mut json, fighter.active_cast);
        write_cast_target_json(&mut json, fighter.active_cast);
        json.push_str(r#","dr":"#);
        write_dr_json(&mut json, &fighter.diminishing, rate);
        json.push_str(r#","auras":"#);
        write_auras_json(&mut json, &fighter.auras, &tags);
        let _ = write!(
            json,
            r#","inCombat":{}"#,
            combat_state_json(&practice, actor)
        );
        // Network matches say whether each player is attached.
        if let Some(connected) = practice
            .connected
            .as_ref()
            .and_then(|connected| connected.get(actor))
        {
            let _ = write!(json, r#","connected":{connected}"#);
        }
        // A hub world's healing dummy (ADR 0075 amended): friendly, named
        // apart from the players.
        if practice
            .arena
            .slots()
            .get(actor)
            .is_some_and(|slot| slot.occupant == arena_sim::arena::Occupant::HealingDummy)
        {
            json.push_str(r#","healingDummy":true"#);
        }
        // A hub world's tank dummy (the user's request of 2026-12-21): a
        // training enemy that hits back, named apart from the others.
        if practice
            .arena
            .slots()
            .get(actor)
            .is_some_and(|slot| slot.occupant == arena_sim::arena::Occupant::TankDummy)
        {
            json.push_str(r#","tankDummy":true"#);
        }
        // The Proving Ground's own names (ADR 0194).
        if let Some(name) = practice.zone.as_ref().and_then(|zone| zone.name(actor)) {
            let _ = write!(json, r#","label":"{name}""#);
        }
        if practice.zone.as_ref().is_some_and(|zone| zone.quiet(actor)) {
            json.push_str(r#","quiet":true"#);
        }
        // Stealth (ADR 0112): a unit hidden from this player (no plate, no
        // place: its frame shows it unseen), and a stealthed one it sees.
        if practice.hidden(actor) {
            json.push_str(r#","hidden":true"#);
        } else if arena_sim::stealth::is_stealthed(&fighter.auras) {
            json.push_str(r#","stealthed":true"#);
        }
        json.push('}');
    }
    json.push(']');
    // A hub world's pets too (ADR 0110 amended, 2026-12-15).
    write_summons_json(&mut json, &practice.arena, &tags);
    write_player_head_json(&mut json, &practice.arena, practice.frames);
    write_resources_json(&mut json, player);
    json.push_str(r#","cast":"#);
    write_active_cast_json(&mut json, player.active_cast);
    json.push_str(r#","auras":"#);
    write_auras_json(&mut json, &player.auras, &tags);
    json.push_str(r#","buffered":"#);
    write_buffered_cast_json(&mut json, player.buffered_cast);
    let _ = write!(
        json,
        r#","yaw":{}}},"target":{{"class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"resources":"#,
        practice.facing,
        target.class.index(),
        target.position.x,
        target.position.z,
        target.health,
        primary_resource(target),
        target.gcd_remaining,
        target.lockouts.longest(),
        lockout_school_json(target),
    );
    write_resources_json(&mut json, target);
    json.push_str(r#","cast":"#);
    write_active_cast_json(&mut json, target.active_cast);
    json.push_str(r#","auras":"#);
    write_auras_json(&mut json, &target.auras, &tags);
    let _ = write!(
        json,
        r#","screenX":{},"screenY":{}}},"selected":{},"selectedPlayer":{},"hoveredUnit":"#,
        screen.x,
        screen.y,
        practice.selected.is_some(),
        practice.selected == Some(0),
    );
    match hovered {
        Some(actor) if !tags[actor].is_empty() => {
            let _ = write!(json, r#""{}""#, tags[actor]);
        }
        _ => json.push_str("null"),
    }
    if let Some(sensed) = sensed.filter(|_| in_world) {
        let _ = write!(
            json,
            r#","station":{}"#,
            sensed.json(hovered.is_some_and(|unit| unit != 0), camera_view)
        );
    }
    let _ = write!(
        json,
        r#","facingAway":{},"distance":{:.2},"range":{},"cooldown":{:.3},"attackStatus":"{}","feedback":"{}","won":{},"roundResult":{},"scoreboard":"#,
        practice.arena.swing_faces_away(0),
        distance,
        attack_range() / 1000,
        cooldown,
        attack_status,
        practice.feedback,
        practice.arena.result().is_some(),
        round_result_json(practice.arena.result()),
    );
    write_scoreboard_json(&mut json, practice.scoreboard.as_deref());
    // Where the player stands and how it is drawn (ADR 0141): rule height
    // and the surface under it (mm), the drawn feet (m), the clip.
    let _ = write!(
        json,
        r#","feet":{{"height":{},"velocity":{},"ground":{},"predicted":{},"drawnY":{},"clip":"{:?}"}}"#,
        player.height,
        player.vertical_velocity,
        practice.arena.ground_under(0),
        net.as_ref()
            .and_then(|net| net.session.as_ref())
            .and_then(network::Session::predicted)
            .map_or(-1, |own| own.height),
        visual_positions[0].map_or(-1.0, |at| at.y),
        bodies
            .iter()
            .find(|body| body.actor() == 0)
            .and_then(character_animation::Controller::clip),
    );
    let _ = write!(
        json,
        r#","maxRoundTicks":{},"preparationTicks":{},"tickRate":{},"camera":{{"yaw":{},"pitch":{},"distance":{}}},"character":{{"status":"{}","meshes":{},"animated":true}},"maxHealth":{},"maxResource":{},"resourceKinds":{},"pulse":{{"damage":{},"range":{},"cooldown":{}}},"spells":{{"#,
        practice.arena.max_round_ticks(),
        practice.arena.preparation_ticks(),
        rate,
        orbit.yaw,
        orbit.pitch,
        orbit.distance,
        character.status(),
        character.meshes,
        // The page's bars are sized for the player's own class (ADR 0095).
        player.max_health(),
        primary_resource_max(player.class),
        resource_kinds_json(player.class),
        attack_damage(),
        attack_range() / 1000,
        attack_cooldown() as f64 / TICKS_PER_SECOND as f64,
    );
    spells.write(&mut json, &practice.arena, practice.selected, rate);
    json.push_str(r#"},"nameplates":["#);
    // In player mode actor 0 is the local player and excluded; spectators see all fighters.
    if let Some((camera, view)) = camera_view {
        let mut first = true;
        let skip = usize::from(!spectating);
        for (actor, pos) in visual_positions.iter().enumerate().skip(skip) {
            let Some(pos) = *pos else {
                continue;
            };
            // No plate for a unit the page has no tag for (a summon).
            if tags[actor].is_empty() {
                continue;
            }
            let Some(point) = nameplates::anchor(camera, view, pos, statures.factor(actor)) else {
                continue;
            };
            let metre = nameplates::metre(camera, view, pos, statures.factor(actor)).unwrap_or(0.0);
            if !first {
                json.push(',');
            }
            first = false;
            let _ = write!(
                json,
                r#"{{"tag":"{}","x":{},"y":{},"metre":{}}}"#,
                tags[actor], point.x, point.y, metre
            );
        }
    }
    // Where the player's own name would stand over its head (ADR 0151,
    // "Show my own name"): the plate anchor of actor 0, which has no plate.
    json.push_str(r#"],"ownPlate":"#);
    match camera_view
        .filter(|_| !spectating)
        .zip(visual_positions[0])
        .and_then(|((camera, view), pos)| {
            let point = nameplates::anchor(camera, view, pos, statures.factor(0))?;
            let metre = nameplates::metre(camera, view, pos, statures.factor(0)).unwrap_or(0.0);
            Some((point, metre))
        }) {
        Some((point, metre)) => {
            let _ = write!(
                json,
                r#"{{"x":{},"y":{},"metre":{}}}"#,
                point.x, point.y, metre
            );
        }
        None => json.push_str("null"),
    }
    json.push_str(r#","combatText":["#);
    if let Some((camera, view)) = camera_view {
        let mut first = true;
        for entry in &practice.combat_text.entries {
            let Some(pos) = visual_positions.get(entry.target).copied().flatten() else {
                continue;
            };
            if tags.get(entry.target).is_none_or(String::is_empty) {
                continue;
            }
            let Some(point) = nameplates::anchor(
                camera,
                view,
                pos + Vec3::Y * (0.25 + entry.age * 0.7),
                statures.factor(entry.target),
            ) else {
                continue;
            };
            if !first {
                json.push(',');
            }
            first = false;
            // The spell by its data id (the page's generated tables name
            // it), or null for a source without one.
            let spell = entry.source.spell().map_or_else(
                || "null".to_owned(),
                |spell| format!(r#""{}""#, spell.key()),
            );
            let _ = write!(
                json,
                r#"{{"id":{},"source":"Player","target":"{}","delta":{},"absorbed":{},"avoided":{},"spell":{},"periodic":{},"critical":{},"x":{},"y":{},"progress":{}}}"#,
                entry.id,
                tags.get(entry.target).map_or("", String::as_str),
                entry.delta,
                entry.absorbed,
                entry.avoided.map_or_else(
                    || "null".to_owned(),
                    |avoided| format!(r#""{}""#, avoided.as_str())
                ),
                spell,
                entry.source.is_periodic(),
                entry.critical,
                point.x,
                point.y,
                entry.age / 1.2
            );
        }
    }
    json.push_str(r#"],"castEnds":["#);
    write_cast_ends_json(&mut json, &practice.cast_ends, &tags);
    json.push_str(r#"],"combatLog":["#);
    combat_log::write_json(&mut json, &practice.combat_log);
    // What the engine holds, for the debug overlay: a count that keeps
    // growing over a session shows what is piling up.
    let _ = write!(
        json,
        r#"],"counts":{{"entities":{},"meshes":{},"materials":{},"images":{}"#,
        counts.entities.count_spawned(),
        counts.meshes.len(),
        counts.materials.len(),
        counts.images.len(),
    );
    if let Some(draws) = &counts.draws {
        let _ = write!(json, r#","draws":{}"#, draws.json());
    }
    if let Some(resident) = &counts.resident {
        let _ = write!(json, r#","resident":{}"#, resident.json());
    }
    json.push('}');
    if practice.zone.is_some() {
        json.push_str(r#","proving":true"#);
    }
    json.push('}');
    platform::publish(&json);
}

/// The engine's entity and asset counts, published for the debug overlay.
#[derive(bevy::ecs::system::SystemParam)]
struct EngineCounts<'w> {
    entities: &'w bevy::ecs::entity::Entities,
    meshes: Res<'w, Assets<Mesh>>,
    materials: Res<'w, Assets<StandardMaterial>>,
    images: Res<'w, Assets<Image>>,
    /// Last frame's meshes and draw calls per render pass.
    draws: Option<Res<'w, render_counts::DrawCounts>>,
    /// Textures and meshes on the graphics card, by owner.
    resident: Option<Res<'w, map_package::Resident>>,
}

/// The recent cast endings of units the page shows (a vacant world slot
/// has no tag), oldest first: `{"id","actor","spell","outcome"}`.
fn write_cast_ends_json(json: &mut String, ends: &cast_ends::CastEnds, tags: &[String]) {
    use std::fmt::Write;
    let mut first = true;
    for entry in &ends.entries {
        if tags.get(entry.actor).is_none_or(String::is_empty) {
            continue;
        }
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"id":{},"actor":{},"spell":"{}","outcome":"{}"}}"#,
            entry.id,
            entry.actor,
            entry.spell.key(),
            entry.outcome.as_str(),
        );
    }
}

fn round_result_json(result: Option<arena_sim::arena::RoundResult>) -> &'static str {
    match result {
        None => "null",
        Some(arena_sim::arena::RoundResult::Won { team: 0 }) => "\"won\"",
        Some(arena_sim::arena::RoundResult::Won { .. }) => "\"lost\"",
        Some(arena_sim::arena::RoundResult::Draw) => "\"draw\"",
        Some(arena_sim::arena::RoundResult::TimeLimitDraw) => "\"time_limit_draw\"",
    }
}

fn write_scoreboard_json(json: &mut String, scoreboard: Option<&[arena_protocol::FighterScore]>) {
    use std::fmt::Write;
    let Some(scores) = scoreboard else {
        json.push_str("null");
        return;
    };
    json.push('[');
    for (actor, score) in scores.iter().enumerate() {
        if actor > 0 {
            json.push(',');
        }
        let _ = write!(
            json,
            r#"{{"actor":{},"tag":"{}","damageDone":{},"damageTaken":{},"healingDone":{},"healingReceived":{},"killingBlows":{}}}"#,
            actor,
            unit_tag_str(actor),
            score.damage_done,
            score.damage_taken,
            score.healing_done,
            score.healing_received,
            score.killing_blows,
        );
    }
    json.push(']');
}

/// Remaining and full duration of the timer gating `spell` on the action bar.
/// While the global cooldown outlasts the spell's own cooldown, the GCD is the
/// timer shown, so its full length (not the spell's cooldown) scales the sweep;
/// otherwise every button would sweep a different fraction of the same GCD.
/// A `free` cast (ADR 0114: Shadeslip to the unit under the player's Shade
/// Pact) neither waits for its cooldown nor starts it, so none shows: the
/// slot is ready (the user's report of 2026-12-16).
fn effective_cooldown(
    player: &Combatant,
    spell: SpellId,
    spell_cooldown_ticks: u32,
    uses_gcd: bool,
    free: bool,
) -> (u32, u32) {
    let raw_cd = if free {
        0
    } else {
        player.cooldown_remaining(spell)
    };
    if uses_gcd && player.gcd_remaining > raw_cd {
        // With the player's own stat points (ADR 0168).
        let gcd_ticks = player.gcd_ticks();
        (player.gcd_remaining, gcd_ticks.max(player.gcd_remaining))
    } else {
        (raw_cd, spell_cooldown_ticks)
    }
}

/// The ticks until the next charge of `spell` comes back and one charge's
/// cooldown (ADR 0114), while any is still coming back; `None` for a spell
/// without charges or with all of them held.
fn recharge_ticks(player: &Combatant, spell: SpellId) -> Option<(u32, u32)> {
    let def = player.spell(spell);
    let per = spell.spell().cooldown_ticks.max(1);
    let debt = player.cooldowns_owed(spell);
    (def.charges > 0 && debt > 0).then(|| match debt % per {
        0 => (per, per),
        next => (next, per),
    })
}

/// Server ticks per second on this client's clock, to a tenth, for every
/// timer the page shows (cooldowns, auras, casts, the round clock): the
/// measured rate in a network session, otherwise the rules rate. A server
/// whose clock runs slow hands out fewer ticks a second (a WSL virtual
/// machine was measured 10% slow on 2026-12-05); converting at the nominal
/// rate then made the page count down faster than the server, and each
/// cooldown hung at 0.1 s until the server caught up. Tenths keep the
/// page's immediate deliveries (which fire on a rate change) rare.
fn page_tick_rate(session: Option<&network::Session>) -> f64 {
    session.map_or(TICKS_PER_SECOND as f64, |session| {
        (session.tick_rate() * 10.0).round() / 10.0
    })
}

/// `rate` converts the live timers (remaining and full cooldowns) to real
/// seconds; a spell's own cast time stays in rules seconds, as its tooltip
/// describes the spell.
/// The ground spell being aimed for the page (ADR 0101), so Escape ends
/// aiming before it opens anything: `,"aiming":{"spell":"key","placeable":
/// true}` (`placeable` null with the cursor off the floor), or null.
fn write_aiming_json(json: &mut String, practice: &Practice) {
    use std::fmt::Write;
    json.push_str(r#","aiming":"#);
    match practice.aim.spell() {
        Some(spell) => {
            let placeable = practice
                .aim_point
                .map_or("null", |(_, ok)| if ok { "true" } else { "false" });
            let _ = write!(
                json,
                r#"{{"spell":"{}","placeable":{placeable}}}"#,
                spell.key()
            );
        }
        None => json.push_str("null"),
    }
}

/// The action bar's spells as last published, and the state they were
/// worked out from. Their statuses run every cast check, so they are worked
/// out again only when that state changes (a sim tick, a new target or tick
/// rate), not on every drawn frame.
#[derive(Default)]
struct SpellsJson {
    from: Option<(Arena, Option<usize>, u64)>,
    json: String,
}

impl SpellsJson {
    /// Appends the spells for `arena`, `selected` and `rate` to `out`,
    /// writing them afresh only when one of those changed since last time.
    fn write(&mut self, out: &mut String, arena: &Arena, selected: Option<usize>, rate: f64) {
        let current = self.from.as_ref().is_some_and(|(from, picked, bits)| {
            *picked == selected && *bits == rate.to_bits() && from == arena
        });
        if !current {
            self.json.clear();
            write_spells_json(&mut self.json, arena, selected, rate);
            self.from = Some((arena.clone(), selected, rate.to_bits()));
        }
        out.push_str(&self.json);
    }
}

/// The player's own spells for the action bar and spellbook (ADR 0109):
/// those of its kit, keyed by data id. A spell the kit lacks is left out;
/// the page reads its absence as "Not your class's spell".
fn write_spells_json(json: &mut String, arena: &Arena, selected: Option<usize>, rate: f64) {
    use std::fmt::Write;
    let player = &arena.fighters()[0];
    let tps = TICKS_PER_SECOND as f64;
    for (idx, &spell) in player.kit().iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        // As the player casts it now (ADR 0114): its modifiers change its
        // cost, cast time and cooldown, and so do its stat points the cast
        // time (ADR 0168, `Combatant::cast_ticks`).
        let def = player.spell(spell);
        let modified = arena_sim::procs::modifiers_of(&player.auras, spell)
            .next()
            .is_some();
        // A proc ready to spend (the user's request of 2026-12-21): a
        // modifier its next cast uses up (`consume`, the only kind a proc
        // may give, ADR 0114 amended), so the slot glows.
        let proc_ready =
            arena_sim::procs::modifiers_of(&player.auras, spell).any(|modify| modify.consume);
        let cost: u32 = def.resource_costs.iter().map(|cost| cost.amount).sum();
        // Free at the target it would go to (ADR 0114), as the rules say.
        let free = !spell.targets_ground()
            && arena.is_free_cast(0, spell, resolve_cast_target(arena, spell, selected));
        let (effective_cd, max_cd_ticks) = effective_cooldown(
            player,
            spell,
            def.cooldown_ticks,
            !matches!(def.gcd, GcdType::OffGcd),
            free,
        );
        let status = spell_status(arena, spell, selected);
        // A toggle in its own stealth (ADR 0146): a press leaves the
        // stealth, so its slot shows no cooldown, only whether the stealth
        // has lasted long enough (`status`). The page marks the slot from
        // the player's auras.
        let effective_cd = if player.toggles_off(0, spell) {
            0
        } else {
            effective_cd
        };
        // Out of it, a toggle only ever waits its toggle cooldown (ADR 0146
        // amended), so its sweep is drawn against that, not its usual
        // cooldown (the Veil's is 0 out of combat: the sweep stayed dark).
        let max_cd_ticks = match def.toggle {
            Some(toggle) if effective_cd > 0 && effective_cd <= toggle.cooldown_ticks => {
                toggle.cooldown_ticks
            }
            _ => max_cd_ticks,
        };
        // The lock on the spell's school, if one stops it (ADR 0107): the
        // action bar greys the school's spells with this timer.
        let lockout = player.lockouts.against(&def);
        let _ = write!(
            json,
            r#""{}":{{"cooldown":{:.3},"maxCooldown":{:.3},"lockout":{:.3},"status":"{}","cost":{},"range":{},"castTime":{:.2},"power":{}}}"#,
            spell.key(),
            effective_cd as f64 / rate,
            max_cd_ticks as f64 / rate,
            lockout as f64 / rate,
            status,
            cost,
            def.range / 1000,
            player.cast_ticks(spell) as f64 / tps,
            spell_power(&def),
        );
        // Charges held (ADR 0114), and a modifier at work, only when so.
        json.pop();
        if def.charges > 0 {
            let held = player.charges(spell);
            let _ = write!(json, r#","charges":{},"maxCharges":{}"#, held, def.charges);
            // A charge coming back while one is still held (the user's
            // request of 2026-12-21): the time to the next, against one
            // charge's cooldown, so the slot sweeps while still usable.
            if let Some((next, per)) = recharge_ticks(player, spell)
                && held > 0
            {
                let _ = write!(
                    json,
                    r#","recharge":{:.3},"maxRecharge":{:.3}"#,
                    next as f64 / rate,
                    per as f64 / rate
                );
            }
        }
        if modified {
            json.push_str(r#","modified":true"#);
        }
        if proc_ready {
            json.push_str(r#","proc":true"#);
        }
        json.push('}');
    }
}

/// The damage or healing a spell deals in all (over time included), for the
/// action bar's tooltip; `0` for spells that do neither. A `Conditional`
/// counts its larger branch, a scaled amount its cap (ADR 0098).
fn spell_power(def: &arena_sim::spells::Spell) -> u32 {
    def.power()
}

/// A fighter's resources for the page (ADR 0094): one value per resource of
/// its class, in the order of [`resource_kinds_json`].
/// The school of a unit's longest lockout as a JSON string, `null` when
/// none is locked: unit frames and nameplates name it (ADR 0107).
fn lockout_school_json(fighter: &arena_sim::arena::Combatant) -> String {
    fighter.lockouts.longest_school().map_or_else(
        || "null".to_owned(),
        |school| format!(r#""{}""#, school.key()),
    )
}

fn write_resources_json(json: &mut String, fighter: &arena_sim::arena::Combatant) {
    use std::fmt::Write;
    json.push('[');
    for (index, value) in fighter.resources.as_slice().iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        let _ = write!(json, "{value}");
    }
    json.push(']');
}

/// A fighter's primary resource, the one its unit frame's bar shows: the
/// first its class file lists (ADR 0121; none is assumed by name). 0 for a
/// class without resources.
fn primary_resource(fighter: &arena_sim::arena::Combatant) -> u32 {
    fighter.resources.as_slice().first().copied().unwrap_or(0)
}

/// The maximum of a class's primary resource (see [`primary_resource`]).
fn primary_resource_max(class: arena_sim::classes::Class) -> u32 {
    arena_sim::spells::class_kit(class)
        .resources
        .first()
        .map_or(0, |kit| kit.max)
}

/// `class`'s resources for the page, in a fighter's order: each resource's
/// data id and maximum (`[{"id":"Mana","max":100},...]`). Made once per
/// class.
fn resource_kinds_json(class: arena_sim::classes::Class) -> &'static str {
    static JSON: [std::sync::OnceLock<String>; arena_sim::classes::Class::ALL.len()] =
        [const { std::sync::OnceLock::new() }; arena_sim::classes::Class::ALL.len()];
    JSON[usize::from(class.index())].get_or_init(|| {
        let kinds: Vec<String> = arena_sim::spells::class_kit(class)
            .resources
            .iter()
            .map(|kit| format!(r#"{{"id":"{}","max":{}}}"#, kit.resource.name(), kit.max))
            .collect();
        format!("[{}]", kinds.join(","))
    })
}

fn write_active_cast_json(json: &mut String, cast: Option<ActiveCastState>) {
    use std::fmt::Write;
    match cast {
        None => json.push_str("null"),
        Some(cast) => {
            let _ = write!(
                json,
                r#"{{"spell":"{}","remainingTicks":{},"totalTicks":{}}}"#,
                cast.spell.key(),
                cast.remaining_ticks,
                cast.total_ticks,
            );
        }
    }
}

/// Who a unit's cast is aimed at, for the arena frames' cast bar (the
/// user's request of 2026-12-21): `,"castTarget":<actor>`, -1 with no cast
/// or a cast with no unit target (a ground spell, a self cast with none).
fn write_cast_target_json(json: &mut String, cast: Option<ActiveCastState>) {
    use std::fmt::Write;
    match cast.and_then(|cast| cast.target) {
        Some(actor) => {
            let _ = write!(json, r#","castTarget":{actor}"#);
        }
        None => json.push_str(r#","castTarget":-1"#),
    }
}

/// The page's name for a diminishing-returns kind (ADR 0098).
fn dr_kind_json(kind: arena_sim::diminishing::DrKind) -> &'static str {
    use arena_sim::diminishing::DrKind;
    match kind {
        DrKind::Stun => "stun",
        DrKind::Incapacitate => "incapacitate",
        DrKind::Fear => "fear",
        DrKind::Silence => "silence",
        DrKind::Root => "root",
        DrKind::Disarm => "disarm",
        DrKind::Displacement => "displacement",
    }
}

/// A unit's diminished kinds for its arena frame (ADR 0098; the user's
/// request of 2026-12-21), in kind order, only kinds with a running window:
/// `[{"category":"stun","next":50,"ms":12345,"windowMs":20000}]`. `next` is
/// the percentage of its full duration the next one would last (0: immune),
/// `ms` the real time until the window resets at `rate` ticks a second, and
/// `windowMs` the whole window's.
fn write_dr_json(json: &mut String, dr: &arena_sim::diminishing::Diminishing, rate: f64) {
    use arena_sim::diminishing::DrOutcome;
    use std::fmt::Write;
    let rules = &arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns;
    json.push('[');
    for (index, (kind, entry)) in dr.active().enumerate() {
        if index > 0 {
            json.push(',');
        }
        let next = match dr.outcome(kind, rules) {
            DrOutcome::Lands(percent) => percent,
            DrOutcome::Immune => 0,
        };
        let ms = if rate > 0.0 {
            (f64::from(entry.ticks_left) * 1000.0 / rate).round() as u64
        } else {
            0
        };
        // The whole window, for the frame's sweep: every landing restarts it.
        let window = if rate > 0.0 {
            (f64::from(arena_sim::data::ticks(rules.reset_window_ms)) * 1000.0 / rate).round()
                as u64
        } else {
            0
        };
        let _ = write!(
            json,
            r#"{{"category":"{}","next":{next},"ms":{ms},"windowMs":{window}}}"#,
            dr_kind_json(kind),
        );
    }
    json.push(']');
}

/// A unit's buffs and debuffs for the page (ADR 0064), in the order they
/// landed: the spell, what kind of effect it is (and which crowd control),
/// whether it is a debuff, the ticks it has left (it acts this many ticks
/// more after the current one) and its full duration, who cast it (their
/// unit tag, `null` when nobody holds that slot now), and its dispel type
/// from the data (ADR 0105; `null` if the data names none).
///
/// The page's contract is strict (`web/src/domain/units/auras.ts`): only a
/// shield publishes its `amount` (what it still absorbs); every other aura
/// publishes 0, whatever the rules keep there (a scaled or ambush damage
/// over time's pulse, a leashed link's ticks apart, a threshold control's
/// grace mark or damage count). An aura never has more time left than its
/// published duration: one lengthened past its data duration (a finisher's
/// stepped control, ADR 0108; a control held through a move, ADR 0106)
/// publishes its time left as its duration.
fn write_auras_json(json: &mut String, auras: &arena_sim::auras::Auras, tags: &[String]) {
    use arena_sim::spells::Polarity;
    use std::fmt::Write;
    json.push('[');
    let mut first = true;
    for aura in auras.iter() {
        let Some(spec) = aura.spec() else {
            continue;
        };
        let (kind, control) = combat_log::aura_kind(spec.effect);
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"spell":"{}","kind":"{}","control":"#,
            aura.spell.key(),
            kind
        );
        match control {
            Some(control) => {
                let _ = write!(json, r#""{control}""#);
            }
            None => json.push_str("null"),
        }
        let _ = write!(
            json,
            r#","debuff":{},"remainingTicks":{},"durationTicks":{},"amount":{},"caster":"#,
            spec.polarity == Polarity::Debuff,
            aura.remaining_ticks,
            // A stealth holds the duration it was put on with (ADR 0112):
            // its own time, not the amount a shield holds.
            if kind == "stealth" {
                aura.amount.max(aura.remaining_ticks).max(1)
            } else {
                spec.duration_ticks.max(aura.remaining_ticks)
            },
            if kind == "shield" { aura.amount } else { 0 },
        );
        match tags.get(aura.caster).filter(|tag| !tag.is_empty()) {
            Some(tag) => {
                let _ = write!(json, r#""{tag}""#);
            }
            None => json.push_str("null"),
        }
        json.push_str(r#","dispel":"#);
        match arena_sim::dispel::dispel_type(aura) {
            Some(kind) => {
                let _ = write!(json, r#""{}""#, kind.name());
            }
            None => json.push_str("null"),
        }
        // A link lasting until broken (ADR 0113) has no clock worth showing.
        if kind == "link" && spec.duration_ticks >= arena_sim::links::UNTIL_BROKEN_TICKS {
            json.push_str(r#","untimed":true"#);
        }
        json.push('}');
    }
    json.push(']');
}

fn write_buffered_cast_json(json: &mut String, buffered: Option<BufferedCast>) {
    match buffered {
        None => json.push_str("null"),
        Some(buffered) => {
            json.push('"');
            json.push_str(buffered.spell.key());
            json.push('"');
        }
    }
}

/// The cast buffer a shell sends in milliseconds, as whole ticks within the
/// rules' cap (ADR 0058). `None` for a missing or invalid value.
#[cfg(any(target_arch = "wasm32", test))]
fn cast_buffer_ticks(ms: Option<f64>) -> Option<u8> {
    let ms = ms.filter(|ms| ms.is_finite() && *ms >= 0.0)?;
    let ticks = (ms * TICKS_PER_SECOND as f64 / 1000.0).round();
    Some(ticks.min(f64::from(arena_sim::arena::max_cast_buffer_ticks())) as u8)
}

/// Whether `actor` is someone to draw and list: always in a match; in a hub
/// world, unless the slot is vacant.
fn actor_present(arena: &Arena, actor: usize) -> bool {
    // A summon that is gone (ADR 0110) leaves no body.
    let gone = arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| fighter.unit.is_some() && fighter.health == 0);
    !gone
        && arena
            .slots()
            .get(actor)
            .is_none_or(|slot| slot.occupant != arena_sim::arena::Occupant::Vacant)
}

/// Whether `actor` may be picked, by a click or the page: present. A
/// standing summon or companion may be (ADR 0111: it has a tag, a plate
/// and a frame); a cast at an untargetable one (a shade) is still refused.
fn actor_selectable(arena: &Arena, actor: usize) -> bool {
    actor_present(arena, actor) && actor < arena.fighters().len()
}

/// A match's or hub world's summons for the page (ADR 0110, ADR 0111),
/// after the roster:
/// each standing one (and each companion waiting to regrow, with the time
/// left) with its tag, kind, owner, place, health, order and auras, so the
/// page can plate, list and target it.
fn write_summons_json(json: &mut String, arena: &Arena, tags: &[String]) {
    use arena_sim::summons::Order;
    use std::fmt::Write;
    json.push_str(r#","summons":["#);
    let mut first = true;
    for (actor, fighter) in arena.fighters().iter().enumerate() {
        let Some(unit) = fighter.unit else {
            continue;
        };
        let waiting = unit.awaits_regrowth(fighter.health);
        if fighter.health == 0 && !waiting {
            continue;
        }
        let def = unit.kind.unit();
        let companion = def.is_companion();
        // A companion's free order is Heel and its attack Harry (ADR 0111).
        let order = match (unit.order_at(arena.tick()), companion) {
            (Order::Free, true) => "Heel",
            (Order::Free, false) => "Free",
            (Order::Attack { .. }, true) => "Harry",
            (Order::Attack { .. }, false) => "Attack",
            (Order::Guard { .. }, _) => "Guard",
            (Order::Hold { .. }, _) => "Hold",
        };
        let regrow_ms = if waiting {
            unit.expires.saturating_sub(arena.tick()) * 1000 / TICKS_PER_SECOND
        } else {
            0
        };
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"actor":{actor},"tag":"Summon{actor}","kind":"{}","name":"{}","owner":{},"x":{},"z":{},"health":{},"maxHealth":{},"order":"{order}","companion":{companion},"regrowMs":{regrow_ms},"untargetable":{},"auras":"#,
            arena_sim::data::CombatData::embedded().units()[unit.kind.index()].id,
            arena_sim::data::CombatData::embedded().units()[unit.kind.index()].name,
            unit.owner,
            fighter.position.x,
            fighter.position.z,
            fighter.health,
            def.max_health,
            def.untargetable,
        );
        write_auras_json(json, &fighter.auras, tags);
        json.push('}');
    }
    json.push(']');
}

/// Each local actor's unit tag for the page: in a match by parity (local
/// `2k` is `Team{k}`, `2k + 1` is `Opponent{k + 1}`); in a hub world by
/// team, counting the players and healing dummies (`Team1`, `Team2`, …)
/// and the training enemies (`Opponent1`, …) in local order, pets as
/// `Summon{actor}`, and empty for a vacant slot or a gone pet.
fn unit_tags(arena: &Arena) -> Vec<String> {
    if arena.slots().is_empty() {
        // A match's summons are `Summon{actor}` (ADR 0111): the page lists
        // them apart from the players, and one gone has no tag.
        return arena
            .fighters()
            .iter()
            .enumerate()
            .map(|(actor, fighter)| match fighter.unit {
                Some(_) if fighter.health == 0 => String::new(),
                Some(_) => format!("Summon{actor}"),
                None => unit_tag_string(actor),
            })
            .collect();
    }
    let (mut friends, mut enemies) = (0, 0);
    (0..arena.fighters().len())
        .map(|actor| match (actor, arena.team(actor)) {
            (0, _) => "Player".to_owned(),
            // A hub world's pets (ADR 0110 amended) are tagged as a
            // match's: the page lists them apart from the players.
            (_, Some(_)) if arena.slots()[actor].occupant == arena_sim::arena::Occupant::Summon => {
                if actor_present(arena, actor) {
                    format!("Summon{actor}")
                } else {
                    String::new()
                }
            }
            (_, Some(0)) => {
                friends += 1;
                format!("Team{friends}")
            }
            (_, Some(_)) => {
                enemies += 1;
                format!("Opponent{enemies}")
            }
            (_, None) => String::new(),
        })
        .collect()
}

fn unit_tag_string(actor: usize) -> String {
    if actor == 0 {
        "Player".into()
    } else if actor.is_multiple_of(2) {
        format!("Team{}", actor / 2)
    } else {
        format!("Opponent{}", actor / 2 + 1)
    }
}

fn unit_tag_str(actor: usize) -> &'static str {
    match actor {
        0 => "Player",
        1 => "Opponent1",
        2 => "Team1",
        3 => "Opponent2",
        4 => "Team2",
        5 => "Opponent3",
        _ => "Opponent3",
    }
}

#[derive(Default)]
struct Input {
    team_size: Option<usize>,
    select_actor: Option<usize>,
    x: f32,
    z: f32,
    attack: bool,
    cast: Option<SpellId>,
    jump: bool,
    select: bool,
    select_player: bool,
    clear: bool,
    reset: bool,
    orbit_x: f32,
    orbit_y: f32,
    zoom: f32,
    click: Option<Vec2>,
    focus_click: Option<Vec2>,
    steer: bool,
    /// Spectator camera command: `-1` = free camera, `0..=5` = follow actor.
    spectator_cmd: Option<i8>,
    /// "Stop casting" pressed (Esc while casting, or its own binding).
    stop_cast: bool,
    /// The cast buffer setting in ticks; `None` from shells without field 22.
    cast_buffer_ticks: Option<u8>,
    /// "Cast ground spells at the cursor" (field 23, ADR 0101): a ground
    /// spell's key casts at once instead of aiming.
    ground_at_cursor: bool,
    /// The class the player chose (field 24, ADR 0128), for practice;
    /// `None` from shells without the field.
    practice_class: Option<Class>,
    /// The chosen class's stat points (fields 27 to 30, ADR 0168), for
    /// practice; `None` from shells without the fields.
    practice_stats: Option<StatPoints>,
    /// A buff the player right-clicked off (field 25, ADR 0146): its
    /// spell; `None` from shells without the field.
    cancel_aura: Option<SpellId>,
    /// The unit `cast` goes at instead of the selection (field 26, rites):
    /// an actor index; `None` from shells without the field.
    cast_target: Option<usize>,
}
#[cfg(target_arch = "wasm32")]
mod platform {
    use super::Input;
    use bevy::prelude::Vec2;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(
        inline_js = "export function arena_character() { const id = globalThis.arenaShell.characterModel; return typeof id === 'string' ? id : undefined; } export function arena_input() { return globalThis.arenaShell.readInput(); } export function arena_hover() { return globalThis.arenaShell.readHover?.() ?? []; } export function arena_graphics() { return globalThis.arenaShell.readGraphics?.() ?? []; } export function arena_sheathed() { return globalThis.arenaShell.readSheathed?.() === true; } export function arena_lighting() { return globalThis.arenaShell.readLighting?.() ?? []; } export function arena_interact(tag) { globalThis.arenaShell.onInteractUnit?.(tag); } export function arena_interact_station(id) { globalThis.arenaShell.onInteractStation?.(id); } export function arena_state(json) { globalThis.arenaShell.onState(JSON.parse(json)); } export function arena_wants_map() { return globalThis.arenaShell.wantsArena?.() !== false; } export function arena_map() { return globalThis.arenaShell.readMap?.() ?? []; } export function arena_map_status(json) { globalThis.arenaShell.onMapStatus?.(JSON.parse(json)); } export function arena_appearance() { return globalThis.arenaShell.readAppearance?.() ?? []; } export function arena_preview() { return globalThis.arenaShell.readPreview?.() ?? []; } export function arena_network() { return globalThis.arenaShell.readNetwork?.() ?? []; } export function arena_network_send(frame) { globalThis.arenaShell.sendNetwork?.(frame.slice()); } export function arena_network_status(json) { globalThis.arenaShell.onNetwork?.(JSON.parse(json)); } export function arena_network_appearances(json) { globalThis.arenaShell.onAppearances?.(JSON.parse(json)); } export function arena_network_handles(json) { globalThis.arenaShell.onHandles?.(JSON.parse(json)); } export function arena_network_tags(json) { globalThis.arenaShell.onTags?.(JSON.parse(json)); } export function arena_network_cosmetics(json) { globalThis.arenaShell.onCosmetics?.(JSON.parse(json)); } export function arena_vfx_lab() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('vfxlab'); return typeof what === 'string' ? what : undefined; } export function arena_vfx_lab_picker(looks) { const select = document.createElement('select'); select.id = 'vfx-lab-picker'; select.setAttribute('aria-label', 'VFX lab look'); select.style.position = 'fixed'; select.style.top = '8px'; select.style.left = '50%'; select.style.transform = 'translateX(-50%)'; select.style.zIndex = '1000'; looks.split('\\n').forEach((look, index) => { const option = document.createElement('option'); option.value = String(index); option.textContent = look; select.appendChild(option); }); select.addEventListener('change', () => { globalThis.arenaVfxLabPick = Number(select.value); }); document.body.appendChild(select); } export function arena_vfx_lab_pick() { const pick = globalThis.arenaVfxLabPick; globalThis.arenaVfxLabPick = undefined; return typeof pick === 'number' ? pick : undefined; } export function arena_vfx_lab_show(index) { const select = document.getElementById('vfx-lab-picker'); if (select) select.value = String(index); }"
    )]
    extern "C" {
        fn arena_character() -> Option<String>;
        fn arena_input() -> js_sys::Array;
        fn arena_hover() -> js_sys::Array;
        fn arena_graphics() -> js_sys::Array;
        fn arena_sheathed() -> bool;
        fn arena_lighting() -> js_sys::Array;
        fn arena_state(json: &str);
        fn arena_interact(tag: &str);
        fn arena_interact_station(id: &str);
        fn arena_map() -> js_sys::Array;
        fn arena_wants_map() -> bool;
        fn arena_map_status(json: &str);
        fn arena_appearance() -> js_sys::Array;
        fn arena_preview() -> js_sys::Array;
        fn arena_network() -> js_sys::Array;
        fn arena_network_send(frame: &[u8]);
        fn arena_network_status(json: &str);
        fn arena_network_appearances(json: &str);
        fn arena_network_handles(json: &str);
        fn arena_network_tags(json: &str);
        fn arena_network_cosmetics(json: &str);
        fn arena_vfx_lab() -> Option<String>;
        fn arena_vfx_lab_picker(looks: &str);
        fn arena_vfx_lab_pick() -> Option<u32>;
        fn arena_vfx_lab_show(index: u32);
    }
    #[wasm_bindgen(
        inline_js = "export function arena_glow() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('glow'); return typeof what === 'string' ? what : undefined; }"
    )]
    extern "C" {
        fn arena_glow() -> Option<String>;
    }
    /// The page's `?glow=<id>[,<id>]`: weapon glows the player tries on
    /// (ADR 0150), a development switch.
    pub fn glow_request() -> Option<String> {
        arena_glow().filter(|what| !what.is_empty())
    }
    #[wasm_bindgen(
        inline_js = "export function arena_gear() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('gear'); return typeof what === 'string' ? what : undefined; }"
    )]
    extern "C" {
        fn arena_gear() -> Option<String>;
    }
    /// The page's `?gear=gladiator[,-<slot>]`: armor every fighter wears
    /// (`worn_gear`), a development switch.
    pub fn gear_request() -> Option<String> {
        arena_gear().filter(|what| !what.is_empty())
    }
    /// The VFX lab's picker on the page: a list of `looks` (one per line).
    pub fn lab_picker(looks: &str) {
        arena_vfx_lab_picker(looks);
    }
    /// The look chosen in the picker since the last call, if any.
    pub fn lab_pick() -> Option<usize> {
        arena_vfx_lab_pick().map(|index| index as usize)
    }
    /// Shows look `index` as the picker's choice.
    pub fn lab_show(index: usize) {
        arena_vfx_lab_show(index as u32);
    }
    /// The VFX lab's `?vfxlab=` parameter, if the page has one (ADR 0130).
    pub fn lab_request() -> Option<String> {
        arena_vfx_lab().filter(|what| !what.is_empty())
    }
    /// The runtime's match feed as `[generation, ...frames]`; `None` when
    /// there is no match (older shells send nothing).
    pub fn read_network() -> Option<super::network::Feed> {
        let values = arena_network();
        let generation = values
            .get(0)
            .as_f64()
            .filter(|g| g.is_finite() && *g >= 0.0 && *g <= f64::from(u32::MAX))?
            as u32;
        let frames = (1..values.length())
            .filter_map(|i| values.get(i).dyn_into::<js_sys::Uint8Array>().ok())
            .map(|frame| frame.to_vec())
            .collect();
        Some(super::network::Feed { generation, frames })
    }
    pub fn send_network(frame: &[u8]) {
        arena_network_send(frame);
    }
    pub fn network_status(json: &str) {
        arena_network_status(json);
    }
    pub fn network_appearances(json: &str) {
        arena_network_appearances(json);
    }
    pub fn network_handles(json: &str) {
        arena_network_handles(json);
    }
    pub fn network_cosmetics(json: &str) {
        arena_network_cosmetics(json);
    }
    pub fn network_tags(json: &str) {
        arena_network_tags(json);
    }
    /// The player's appearance spec as `[revision, json]`; older shells send none.
    pub fn read_appearance() -> Option<(f64, String)> {
        let values = arena_appearance();
        let revision = values.get(0).as_f64().filter(|r| r.is_finite())?;
        Some((revision, values.get(1).as_string()?))
    }
    pub fn read_preview() -> super::appearance::Preview {
        let values = arena_preview();
        super::appearance::Preview::from_values(
            values.get(0).as_f64(),
            values.get(1).as_f64(),
            values.get(2).as_f64(),
            values.get(3).as_f64(),
        )
    }
    /// The editor's current map as `[revision, json]`; older shells send none.
    pub fn read_map() -> Option<(f64, String)> {
        let values = arena_map();
        let revision = values.get(0).as_f64().filter(|r| r.is_finite())?;
        Some((revision, values.get(1).as_string()?))
    }
    /// Whether the page shows an arena without a match: practice, or the
    /// character maker over it. Not in the hub or behind the launcher.
    pub fn wants_arena() -> bool {
        arena_wants_map()
    }
    pub fn map_status(json: &str) {
        arena_map_status(json);
    }
    pub fn character_model() -> Option<String> {
        arena_character()
    }
    pub fn read_graphics() -> super::graphics::Settings {
        let values = arena_graphics();
        super::graphics::Settings::from_values(std::array::from_fn(|index| {
            values.get(index as u32).as_f64()
        }))
    }
    /// The "Camera shake" setting, the graphics channel's last value.
    pub fn read_camera_shake() -> f32 {
        let at = super::graphics::VALUE_COUNT as u32;
        super::camera_shake::strength(arena_graphics().get(at).as_f64())
    }
    /// The "Field of view" setting, after the camera shake: degrees across
    /// a 16:9 screen, or nothing from an older shell.
    pub fn read_field_of_view() -> Option<f64> {
        let at = super::graphics::VALUE_COUNT as u32 + 1;
        arena_graphics().get(at).as_f64()
    }
    /// The "Weather" setting, after the field of view.
    pub fn read_weather() -> super::graphics::Weather {
        let at = super::graphics::Weather::AT as u32;
        super::graphics::Weather::from_value(arena_graphics().get(at).as_f64())
    }
    /// The local player's sheath keybind state.
    pub fn read_sheathed() -> bool {
        arena_sheathed()
    }
    pub fn read_lighting() -> super::lighting::Settings {
        let values = arena_lighting();
        super::lighting::Settings::from_values::<{ super::lighting::VALUE_COUNT }>(
            std::array::from_fn(|i| values.get(i as u32).as_f64()),
        )
    }
    pub fn read_hover() -> Option<Vec2> {
        let a = arena_hover();
        let x = a.get(0).as_f64()? as f32;
        let y = a.get(1).as_f64()? as f32;
        (x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0).then_some(Vec2::new(x, y))
    }
    pub fn read_input() -> Input {
        let a = arena_input();
        let number = |i| a.get(i).as_f64().unwrap_or(0.0) as f32;
        Input {
            team_size: a
                .get(18)
                .as_f64()
                .filter(|n| [1.0, 2.0, 3.0].contains(n))
                .map(|n| n as usize),
            select_actor: a
                .get(17)
                .as_f64()
                .filter(|n| {
                    n.is_finite() && *n >= 0.0 && *n < super::MAX_ACTORS as f64 && n.fract() == 0.0
                })
                .map(|n| n as usize),
            x: number(0),
            z: number(1),
            attack: number(2) != 0.0,
            // Cast codes are spell indices from 1 (`CAST_CODES` in
            // web/input.js, from the generated spell table, ADR 0093); 0 is
            // no cast.
            cast: a
                .get(19)
                .as_f64()
                .filter(|n| n.fract() == 0.0 && *n >= 1.0)
                .and_then(|n| arena_sim::spells::SpellId::from_index(n as usize - 1)),
            jump: number(14) == 1.0,
            select: number(3) != 0.0,
            select_player: number(13) == 1.0,
            clear: number(4) != 0.0,
            reset: number(5) != 0.0,
            orbit_x: number(6),
            orbit_y: number(7),
            zoom: number(8),
            steer: number(11) != 0.0,
            click: if number(9) >= 0.0 {
                Some(Vec2::new(number(9), number(10)))
            } else {
                None
            },
            // Older shells have no appended focus-click fields. Missing,
            // negative or nonfinite coordinates mean no click, never (0, 0).
            focus_click: a
                .get(15)
                .as_f64()
                .zip(a.get(16).as_f64())
                .and_then(|(x, y)| super::focus_cursor(x as f32, y as f32)),
            spectator_cmd: a
                .get(20)
                .as_f64()
                .filter(|n| n.is_finite() && *n >= -1.0 && *n < 6.0 && n.fract() == 0.0)
                .map(|n| n as i8),
            // Older shells have no field 21: never a stop.
            stop_cast: a.get(21).as_f64() == Some(1.0),
            // Field 22: the cast buffer in milliseconds (ADR 0058).
            cast_buffer_ticks: super::cast_buffer_ticks(a.get(22).as_f64()),
            // Field 23: cast ground spells at the cursor (ADR 0101); older
            // shells send nothing, which aims.
            ground_at_cursor: a.get(23).as_f64() == Some(1.0),
            // Field 24: the chosen class's wire index plus one (0: none).
            practice_class: super::practice_class_field(a.get(24).as_f64()),
            // Field 25: a buff to cancel (ADR 0146), its cast code (spell
            // index plus one; 0 or missing: none).
            cancel_aura: a
                .get(25)
                .as_f64()
                .filter(|n| n.fract() == 0.0 && *n >= 1.0)
                .and_then(|n| arena_sim::spells::SpellId::from_index(n as usize - 1)),
            // Field 26: the unit a cast goes at (rites); -1 or missing:
            // the selection.
            cast_target: super::cast_target_field(a.get(26).as_f64()),
            // Fields 27 to 30: the chosen class's stat points (ADR 0168).
            practice_stats: super::practice_stats_fields(
                [27, 28, 29, 30].map(|field| a.get(field).as_f64()),
            ),
        }
    }
    /// A right-click on a unit's body (ADR 0146): the page interacts
    /// with it by its reaction to the player.
    pub fn interact_unit(tag: &str) {
        arena_interact(tag);
    }
    /// A right click on a station of the hub (ADR 0193).
    pub fn interact_station(id: &str) {
        arena_interact_station(id);
    }
    pub fn publish(json: &str) {
        arena_state(json);
    }
    #[wasm_bindgen(
        inline_js = "export function arena_admin() { return globalThis.arenaShell.readAdmin?.(); } export function arena_admin_state(json) { globalThis.arenaShell.onAdmin?.(JSON.parse(json)); }"
    )]
    extern "C" {
        fn arena_admin() -> Option<String>;
        fn arena_admin_state(json: &str);
    }
    /// What the admin panel asked since the last call, as a JSON list of
    /// commands (ADR 0194); almost always nothing.
    pub fn read_admin() -> Option<String> {
        arena_admin()
    }
    pub fn admin_state(json: &str) {
        arena_admin_state(json);
    }
}

/// Input field 24 (ADR 0128): a class's wire index plus one; anything
/// else (0, missing, fractional, past the last class) is no choice.
#[cfg(any(target_arch = "wasm32", test))]
fn practice_class_field(value: Option<f64>) -> Option<Class> {
    value
        .filter(|n| n.fract() == 0.0 && *n >= 1.0 && *n <= f64::from(u8::MAX))
        .and_then(|n| Class::from_index(n as u8 - 1))
}

/// Input field 26 (rites): the actor a cast goes at; anything else
/// (-1, missing, fractional, past the last actor) is none.
#[cfg(any(target_arch = "wasm32", test))]
fn cast_target_field(value: Option<f64>) -> Option<usize> {
    value
        .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n < MAX_ACTORS as f64)
        .map(|n| n as usize)
}

/// Input fields 27 to 30 (ADR 0168): the points in cast speed, critical
/// strikes, defense and Ruin. Anything but four whole numbers within the budget
/// (missing, -1, over it) is no choice.
#[cfg(any(target_arch = "wasm32", test))]
fn practice_stats_fields(values: [Option<f64>; 4]) -> Option<StatPoints> {
    let points = |value: Option<f64>| {
        value
            .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u8::MAX)).contains(n))
            .map(|n| n as u8)
    };
    let stats = StatPoints {
        cast_speed: points(values[0])?,
        crit: points(values[1])?,
        defense: points(values[2])?,
        ruin: points(values[3])?,
    };
    stats.is_valid().then_some(stats)
}

#[cfg(any(target_arch = "wasm32", test))]
fn focus_cursor(x: f32, y: f32) -> Option<Vec2> {
    (x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0).then_some(Vec2::new(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The default class's basic spell (its attack input, ADR 0125).
    const PULSE: &str = "pulse";
    use arena_sim::spells::SpellId;

    #[test]
    fn page_timers_follow_the_measured_server_rate() {
        assert_eq!(page_tick_rate(None), TICKS_PER_SECOND as f64);
        let session = network::Session::default();
        assert_eq!(page_tick_rate(Some(&session)), session.tick_rate());
        // A server handing out 27 ticks a real second: a 12 s cooldown
        // (360 ticks) takes 13.333 real seconds, and the page is told so.
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("quicken"),
            target: Some(0),
        }]);
        let ticks = arena.fighters()[0].cooldown_remaining(SpellId::named("quicken"));
        assert!(ticks > 0, "Quicken went on cooldown");
        let mut json = String::new();
        write_spells_json(&mut json, &arena, Some(1), 27.0);
        let quicken = format!(
            r#""quicken":{{"cooldown":{:.3},"maxCooldown":{:.3},"#,
            ticks as f64 / 27.0,
            SpellId::named("quicken").definition().cooldown_ticks as f64 / 27.0,
        );
        assert!(json.contains(&quicken), "{json}");
    }

    /// The arena frames' diminishing-returns row (the user's request of
    /// 2026-12-21): a stun that lands puts stun at half with its reset time
    /// running; stuns until immune publish 0; the reset clears it.
    #[test]
    fn diminished_kinds_are_published_until_they_reset() {
        use arena_sim::diminishing::{Diminishing, DrKind};
        let rules = arena_sim::data::CombatData::embedded().rules();
        let steps = &rules.diminishing_returns.steps_percent;
        let mut dr = Diminishing::EMPTY;
        let mut json = String::new();
        write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
        assert_eq!(json, "[]");
        assert!(
            dr.apply(DrKind::Stun, 60, rules).is_some(),
            "the stun lands"
        );
        json.clear();
        write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
        let window = dr.entry(DrKind::Stun).ticks_left;
        assert!(window > 0);
        let ms = (f64::from(window) * 1000.0 / TICKS_PER_SECOND as f64).round() as u64;
        assert!(ms > 0);
        assert_eq!(steps[1], 50, "the second stun lasts half");
        assert_eq!(
            json,
            format!(r#"[{{"category":"stun","next":50,"ms":{ms},"windowMs":{ms}}}]"#)
        );
        // A root alongside, published in kind order after the stun.
        assert!(dr.apply(DrKind::Root, 60, rules).is_some());
        json.clear();
        write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
        assert!(json.starts_with(r#"[{"category":"stun""#), "{json}");
        assert!(json.contains(r#"{"category":"root","next":50,"#), "{json}");
        // Stun until immune: the last step publishes 0.
        while dr.apply(DrKind::Stun, 60, rules).is_some() {}
        json.clear();
        write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
        assert!(json.contains(r#"{"category":"stun","next":0,"#), "{json}");
        // The windows run out: nothing left to show.
        for _ in 0..=window {
            dr.decay();
        }
        json.clear();
        write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
        assert_eq!(json, "[]");
    }

    /// The reset time follows the measured server rate, as cooldowns do.
    #[test]
    fn diminishing_reset_time_follows_the_page_rate() {
        use arena_sim::diminishing::{Diminishing, DrKind};
        let rules = arena_sim::data::CombatData::embedded().rules();
        let mut dr = Diminishing::EMPTY;
        dr.apply(DrKind::Fear, 60, rules).unwrap();
        let window = dr.entry(DrKind::Fear).ticks_left;
        let mut json = String::new();
        write_dr_json(&mut json, &dr, 15.0);
        let ms = (f64::from(window) * 1000.0 / 15.0).round() as u64;
        assert!(
            json.contains(&format!(r#""ms":{ms},"windowMs":{ms}}}"#)),
            "{json}"
        );
    }

    /// The cast bar names who a cast is aimed at: the aimed actor, -1 for
    /// no cast or one with no unit target.
    #[test]
    fn a_cast_publishes_its_target() {
        let cast = |target| ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target,
            point: None,
            remaining_ticks: 10,
            total_ticks: 30,
        };
        let mut json = String::new();
        write_cast_target_json(&mut json, Some(cast(Some(0))));
        assert_eq!(json, r#","castTarget":0"#);
        json.clear();
        write_cast_target_json(&mut json, Some(cast(Some(4))));
        assert_eq!(json, r#","castTarget":4"#);
        json.clear();
        write_cast_target_json(&mut json, Some(cast(None)));
        assert_eq!(json, r#","castTarget":-1"#);
        json.clear();
        write_cast_target_json(&mut json, None);
        assert_eq!(json, r#","castTarget":-1"#);
    }

    /// A lockout of a school greys that school's spells with its timer
    /// (ADR 0107); other schools' spells show none.
    #[test]
    fn a_school_lockout_is_published_on_that_schools_spells() {
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut fighters = arena.fighters().to_vec();
        let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
        fighters[0].lockouts.lock(bolt, 60);
        arena = Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap();
        let mut json = String::new();
        write_spells_json(&mut json, &arena, Some(1), TICKS_PER_SECOND as f64);
        let max =
            |key: &str| SpellId::named(key).spell().cooldown_ticks as f64 / TICKS_PER_SECOND as f64;
        let bolt_json = format!(
            r#""rift_bolt":{{"cooldown":0.000,"maxCooldown":{:.3},"lockout":2.000,"#,
            max("rift_bolt")
        );
        assert!(json.contains(&bolt_json), "{json}");
        let mend = format!(
            r#""mend":{{"cooldown":0.000,"maxCooldown":{:.3},"lockout":0.000,"#,
            max("mend")
        );
        assert!(json.contains(&mend), "{json}");
        // Unit frames name the longest lock's school.
        assert_eq!(lockout_school_json(&arena.fighters()[0]), r#""Alchemy""#);
        assert_eq!(lockout_school_json(&arena.fighters()[1]), "null");
    }

    /// A proc ready to spend (the user's request of 2026-12-21): Arterial
    /// Surge's beat marks Vein Hook `proc` (its slot glows) until a cast
    /// spends it; no other spell is marked.
    #[test]
    fn a_ready_proc_marks_its_spell() {
        let classes = [arena_sim::classes::Class::Bloodbinder, Class::Test];
        let mut arena = Arena::seated(arena_map::colosseum().layout, &classes).unwrap();
        let hook = SpellId::named("vein_hook");
        let marked = |arena: &Arena| {
            let mut json = String::new();
            write_spells_json(&mut json, arena, Some(1), TICKS_PER_SECOND as f64);
            let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
            parsed
                .as_object()
                .unwrap()
                .iter()
                .filter(|(_, spell)| spell.get("proc") == Some(&serde_json::Value::Bool(true)))
                .map(|(key, _)| key.clone())
                .collect::<Vec<_>>()
        };
        assert!(marked(&arena).is_empty());
        // Within one beat (10 s and a tick) the clock readies it.
        for _ in 0..=10 * TICKS_PER_SECOND + 1 {
            arena.step(&[]);
        }
        assert_eq!(marked(&arena), [hook.key().to_owned()]);
    }

    /// A charge spent with another held (the user's request of
    /// 2026-12-21): the spell is still ready (no cooldown) and publishes
    /// the time to the next charge against one charge's cooldown.
    #[test]
    fn a_charge_coming_back_publishes_its_recharge() {
        let classes = [arena_sim::classes::Class::Bloodbinder, Class::Test];
        let mut arena = Arena::seated(arena_map::colosseum().layout, &classes).unwrap();
        let skin = SpellId::named("coagulant_skin");
        let entry = |arena: &Arena| {
            let mut json = String::new();
            write_spells_json(&mut json, arena, Some(1), TICKS_PER_SECOND as f64);
            let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
            parsed[skin.key()].clone()
        };
        assert!(entry(&arena).get("recharge").is_none(), "all charges held");
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: skin,
            target: Some(0),
        }]);
        arena.step(&[]);
        let spent = entry(&arena);
        assert_eq!(spent["charges"], 1);
        assert_eq!(spent["cooldown"], 0.0, "{spent}");
        let per = f64::from(skin.spell().cooldown_ticks) / TICKS_PER_SECOND as f64;
        let recharge = spent["recharge"].as_f64().unwrap();
        assert!(recharge > 0.0 && recharge < per, "{spent}");
        assert!((spent["maxRecharge"].as_f64().unwrap() - per).abs() < 1e-3);
    }

    #[test]
    fn only_the_players_kit_is_published() {
        let arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut json = String::new();
        write_spells_json(&mut json, &arena, Some(1), TICKS_PER_SECOND as f64);
        let kit = arena.fighters()[0].kit();
        assert!(!kit.is_empty());
        assert!(
            kit.len() < SpellId::all().len(),
            "the test needs spells outside the kit"
        );
        for &spell in SpellId::all() {
            let published = json.contains(&format!(r#""{}":{{"#, spell.key()));
            assert_eq!(published, kit.contains(&spell), "{}: {json}", spell.key());
        }
        // One object per kit spell, nothing else.
        let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
        assert_eq!(parsed.as_object().unwrap().len(), kit.len());
        // Blight's power is its damage over time, from the data.
        let blight = SpellId::named("blight").spell();
        assert!(
            json.contains(&format!(
                r#""blight":{{"cooldown":0.000,"maxCooldown":0.000,"lockout":0.000,"status":"Out of range","cost":{},"range":12,"castTime":0.00,"power":{}}}"#,
                blight.cost(arena_sim::classes::Resource::Mana),
                spell_power(blight)
            )),
            "Blight: {json}"
        );
    }

    /// The spells are worked out again only when what they depend on
    /// changes: the sim's state, the target or the tick rate.
    #[test]
    fn published_spells_follow_the_state_they_depend_on() {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout.clone(), 1).unwrap();
        let rate = TICKS_PER_SECOND as f64;
        let fresh = |arena: &Arena, selected: Option<usize>, rate: f64| {
            let mut json = String::new();
            write_spells_json(&mut json, arena, selected, rate);
            json
        };
        let mut cache = SpellsJson::default();
        let mut out = String::new();
        cache.write(&mut out, &arena, Some(1), rate);
        assert_eq!(out, fresh(&arena, Some(1), rate));
        // Unchanged state: the same text again.
        out.clear();
        cache.write(&mut out, &arena, Some(1), rate);
        assert_eq!(out, fresh(&arena, Some(1), rate));
        // A new target, a new tick rate and a changed fighter each show.
        out.clear();
        cache.write(&mut out, &arena, None, rate);
        assert_eq!(out, fresh(&arena, None, rate));
        assert_ne!(
            out,
            fresh(&arena, Some(1), rate),
            "no target reads differently"
        );
        out.clear();
        cache.write(&mut out, &arena, None, rate * 2.0);
        assert_eq!(out, fresh(&arena, None, rate * 2.0));
        let mut fighters = arena.fighters().to_vec();
        let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
        fighters[0].lockouts.lock(bolt, 60);
        let locked = Arena::restore(layout, 0, fighters, None).unwrap();
        out.clear();
        cache.write(&mut out, &locked, None, rate);
        assert_eq!(out, fresh(&locked, None, rate));
        assert_ne!(out, fresh(&arena, None, rate), "the lockout shows");
    }

    #[test]
    fn auras_are_published_with_their_kind_polarity_timer_and_caster() {
        use arena_sim::auras::{Aura, Auras};
        let auras = Auras::from_list(&[
            Aura {
                spell: SpellId::named("clout"),
                effect: 0,
                caster: 1,
                remaining_ticks: 40,
                amount: 0,
            },
            Aura {
                spell: SpellId::named("quicken"),
                effect: 0,
                caster: 0,
                remaining_ticks: 3,
                amount: 0,
            },
            Aura {
                spell: SpellId::named("test_ward"),
                effect: 0,
                caster: 0,
                remaining_ticks: 200,
                amount: 4_500,
            },
        ])
        .unwrap();
        let mut json = String::new();
        write_auras_json(&mut json, &auras, &["Player".into(), String::new()]);
        assert_eq!(
            json,
            concat!(
                r#"[{"spell":"clout","kind":"control","control":"stun","debuff":true,"#,
                r#""remainingTicks":40,"durationTicks":60,"amount":0,"caster":null,"#,
                // Its dispel type from the data (ADR 0105): a physical stun.
                r#""dispel":"None"},"#,
                r#"{"spell":"quicken","kind":"movement","control":null,"debuff":false,"#,
                r#""remainingTicks":3,"durationTicks":180,"amount":0,"caster":"Player","#,
                r#""dispel":"Magic"},"#,
                // A shield says what it still holds (ADR 0103).
                r#"{"spell":"test_ward","kind":"shield","control":null,"debuff":false,"#,
                r#""remainingTicks":200,"durationTicks":240,"amount":4500,"caster":"Player","#,
                r#""dispel":"Magic"}]"#
            )
        );
        json.clear();
        write_auras_json(&mut json, &Auras::EMPTY, &[]);
        assert_eq!(json, "[]");
        // A bond lasting until broken is untimed (ADR 0113); a timed link
        // is not.
        let link = |spell: &str| Aura {
            spell: SpellId::named(spell),
            effect: 0,
            caster: 0,
            remaining_ticks: 90,
            amount: 0,
        };
        let auras = Auras::from_list(&[link("test_kinbond"), link("test_shade_pact")]).unwrap();
        json.clear();
        write_auras_json(&mut json, &auras, &["Player".into()]);
        assert_eq!(json.matches(r#""kind":"link""#).count(), 2, "{json}");
        assert_eq!(json.matches(r#""untimed":true"#).count(), 1, "{json}");
        assert!(json.contains(r#""spell":"test_kinbond""#), "{json}");
        let bond_end = json.find("test_shade_pact").unwrap();
        assert!(json[..bond_end].contains(r#""untimed":true"#), "{json}");
    }

    /// The auras the rules keep with an `amount` or time the page refuses
    /// (`isValidAura`: an amount only on a shield, time left within the
    /// duration) publish within its contract. The page's own test
    /// (`tests/domain/aura-contract.test.ts`) validates the same fixture.
    #[test]
    fn auras_publish_within_the_page_contract() {
        use arena_sim::auras::{Aura, Auras, GRACE_MARK};
        let aura = |spell: &str, caster: usize, remaining_ticks: u32, amount: u32| Aura {
            spell: SpellId::named(spell),
            effect: 0,
            caster,
            remaining_ticks,
            amount,
        };
        let auras = Auras::from_list(&[
            // Hollow Rend spent Dread (or came from ambush): the rules keep
            // its pulse in `amount` (ADR 0108, ADR 0112).
            aura("hollow_rend", 0, 300, 3_000),
            // A leashed link counts the ticks its ends are apart (ADR 0113).
            aura("test_kinbond", 1, 90, 30),
            // A fear or root breaking past a threshold marks its grace
            // (ADR 0118); this root, held through a pull (ADR 0106), has
            // more left than its 1 s duration.
            // (Its root is its second effect, after the pull.)
            Aura {
                effect: 1,
                ..aura("test_haul", 0, 40, GRACE_MARK | 25)
            },
            // Hiltfall at 100 Dread: 3 s stepped up to 5 s (ADR 0108).
            aura("hiltfall", 0, 150, 0),
            // A shield still says what it holds (ADR 0103).
            aura("test_ward", 1, 200, 4_500),
        ])
        .unwrap();
        assert!(auras.is_valid(2), "auras the rules can hold");
        let mut json = String::new();
        write_auras_json(&mut json, &auras, &["Player".into(), "Opponent1".into()]);
        let written: serde_json::Value = serde_json::from_str(&json).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/domain/fixtures/aura-contract.json"
        ))
        .unwrap();
        assert_eq!(written, fixture, "{json}");
    }

    #[test]
    fn gcd_sweep_uses_the_gcd_duration_for_every_spell() {
        let gcd = calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE, 100);
        let mut player = Combatant::new(Position { x: 0, z: 0 }, 0);
        player.gcd_remaining = gcd - 5;
        // Each GCD spell reports the same remaining/full pair, so their sweeps match.
        for (spell, own) in [
            (
                SpellId::named(PULSE),
                SpellId::named(PULSE).spell().cooldown_ticks,
            ),
            (
                SpellId::named("rift_bolt"),
                SpellId::named("rift_bolt").spell().cooldown_ticks,
            ),
            (
                SpellId::named("mend"),
                SpellId::named("mend").spell().cooldown_ticks,
            ),
        ] {
            assert_eq!(
                effective_cooldown(&player, spell, own, true, false),
                (gcd - 5, gcd)
            );
        }
        // Off-GCD spells ignore it.
        assert_eq!(
            effective_cooldown(
                &player,
                SpellId::named("quell"),
                SpellId::named("quell").spell().cooldown_ticks,
                false,
                false
            ),
            (0, SpellId::named("quell").spell().cooldown_ticks)
        );
        // A personal cooldown longer than the GCD keeps its own full length.
        player.cooldowns[SpellId::named("mend").index()] =
            SpellId::named("mend").spell().cooldown_ticks - 1;
        assert_eq!(
            effective_cooldown(
                &player,
                SpellId::named("mend"),
                SpellId::named("mend").spell().cooldown_ticks,
                true,
                false
            ),
            (
                SpellId::named("mend").spell().cooldown_ticks - 1,
                SpellId::named("mend").spell().cooldown_ticks
            )
        );
    }

    /// The user's report of 2026-12-16: Shadeslip at the healing dummy under
    /// their Shade Pact showed its cooldown. In a network hub session the
    /// slot shows no cooldown and is ready while the free cast is there
    /// (ADR 0114), and shows it again once the free cast is spent, which
    /// the client tells from the server's events (no ledger on the wire).
    #[test]
    fn a_free_shadeslip_shows_ready_until_spent_in_a_network_hub() {
        use arena_protocol::{ServerMessage, Snapshot, TickEvent, Welcome, WireEvent};
        use arena_sim::arena::{ActorInput, CastAction, Position};
        let slip = SpellId::named("shadeslip");
        let pact = SpellId::named("shade_pact");
        let dummy = arena_sim::hub::TRAINING_POSTS.len();
        let (post, _) = arena_sim::hub::HEALING_POSTS[0];
        let mut world = Arena::hub();
        let me = world.join().unwrap();
        world
            .change_class(me, arena_sim::classes::Class::Nightblade)
            .unwrap();
        let mut fighters = world.fighters().to_vec();
        fighters[me].position = Position {
            x: post.x,
            z: post.z + 3_000,
        };
        let mut world = Arena::restore_hub(
            world.tick(),
            world.slots().to_vec(),
            fighters,
            world.next_id(),
        )
        .unwrap();
        let order = network::world_order(me, world.fighters().len());
        let local_of = |server: usize| order.iter().position(|&a| a == server).unwrap();
        let mut session = network::Session::default();
        let welcome = ServerMessage::Welcome(Welcome {
            protocol: arena_protocol::PROTOCOL_VERSION,
            actor: me as u8,
            team_size: 0,
            tick: 0,
            tick_rate: 30,
            round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
            preparation_ticks: 0,
            rules: arena_protocol::RULES_VERSION,
            data: arena_protocol::data_version(),
            map: 7,
            spectator: false,
            hub: true,
        })
        .encode();
        let layout = arena_map::colosseum().layout;
        let mut frames = vec![welcome];
        let mut now = 0.0;
        // One server tick, `spell` cast at the dummy (if any), sent.
        let mut step =
            |world: &mut Arena, session: &mut network::Session, spell: Option<SpellId>| {
                let mut inputs = vec![ActorInput::default(); world.fighters().len()];
                inputs[me].action = spell.map(|spell| CastAction::Cast {
                    spell,
                    target: Some(dummy),
                });
                let events = world.advance(&inputs);
                let wire: Vec<TickEvent> = events
                    .iter()
                    .filter_map(|event| WireEvent::for_recipient(event, me))
                    .map(|event| TickEvent {
                        tick: world.tick(),
                        event,
                    })
                    .collect();
                let connected = vec![true; world.fighters().len()];
                frames.push(
                    ServerMessage::Snapshot(Snapshot::capture(world, 0, wire, &connected)).encode(),
                );
                now += 1.0 / 30.0;
                session.receive(
                    &network::Feed {
                        generation: 1,
                        frames: std::mem::take(&mut frames),
                    },
                    now,
                    &layout,
                );
            };
        // The bar as the client builds it: the world in local order, the
        // player's spent free casts on its rebuilt fighter.
        let bar = |world: &Arena, session: &network::Session| {
            let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
            let mut fighters: Vec<Combatant> = order
                .iter()
                .map(|&slot| {
                    let mut fighter = world.fighters()[slot].clone();
                    fighter.ledger = Default::default();
                    fighter.auras.remap_casters(&local_of);
                    fighter
                })
                .collect();
            fighters[0].ledger.entries = session.spent_free_casts(world.tick());
            let local = Arena::restore_hub(world.tick(), slots, fighters, world.next_id()).unwrap();
            let mut json = String::from("{");
            write_spells_json(&mut json, &local, Some(local_of(dummy)), 30.0);
            json.push('}');
            let value: serde_json::Value = serde_json::from_str(&json).unwrap();
            (
                value["shadeslip"]["cooldown"].as_f64().unwrap(),
                value["shadeslip"]["status"].as_str().unwrap().to_owned(),
            )
        };
        // Shadeslip at the dummy with no pact: it cools down.
        step(&mut world, &mut session, Some(slip));
        let (cooldown, status) = bar(&world, &session);
        assert!(cooldown > 0.0);
        assert_eq!(status, "On cooldown");
        // Shade Pact on the dummy: Shadeslip to it is free, so ready.
        step(&mut world, &mut session, Some(pact));
        assert!(world.fighters()[me].cooldown_remaining(slip) > 0);
        assert_eq!(bar(&world, &session), (0.0, "Ready".to_owned()));
        // The free one spent: the cooldown shows again, as the server
        // would refuse the next.
        step(&mut world, &mut session, Some(slip));
        assert!(!world.is_free_cast(me, slip, Some(dummy)));
        let (cooldown, status) = bar(&world, &session);
        assert!(cooldown > 0.0);
        assert_eq!(status, "On cooldown");
    }

    /// The user, 2026-12-18: "Cooldowns are reset on refresh." The server
    /// keeps them, but a page refreshed mid match knew nothing of a free
    /// Shadeslip it had spent (ADR 0114: the ledger is in no snapshot), and
    /// showed it ready under the pact while the server still held its
    /// cooldown. The server now says so as the page joins, and the bar of a
    /// page that joins again agrees with the rules on every tick.
    #[test]
    fn a_refreshed_page_shows_a_spent_free_shadeslip_cooling_down() {
        use arena_protocol::{ServerMessage, Snapshot, Welcome};
        use arena_sim::classes::Class;
        let (slip, pact) = (SpellId::named("shadeslip"), SpellId::named("shade_pact"));
        // The player sits in seat 1; its ally is server actor 3, local 2.
        let (me, ally) = (1, 3);
        let mut classes = [Class::TestMelee; 4];
        classes[me] = Class::Nightblade;
        let layout = arena_map::colosseum().layout;
        let mut server = Arena::seated(layout.clone(), &classes).unwrap();
        let cast = |spell| arena_sim::arena::ArenaCommand::Cast {
            actor: me,
            spell,
            target: Some(ally),
        };
        // Shadeslip on cooldown from before, then a pact and its free one.
        server.step(&[cast(slip)]);
        server.step(&[cast(pact)]);
        server.step(&[cast(slip)]);
        assert!(server.fighters()[me].cooldown_remaining(slip) > 0);
        assert!(!server.is_free_cast(me, slip, Some(ally)), "spent");

        // The refreshed page: a session that has seen nothing.
        let mut session = network::Session::default();
        let order = network::seat_order(me, 4);
        let local = |actor: usize| order.iter().position(|&a| a == actor).unwrap();
        let mut frames = vec![
            ServerMessage::Welcome(Welcome {
                protocol: arena_protocol::PROTOCOL_VERSION,
                actor: me as u8,
                team_size: 2,
                tick: server.tick(),
                tick_rate: 30,
                round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
                preparation_ticks: 0,
                rules: arena_protocol::RULES_VERSION,
                data: arena_protocol::data_version(),
                map: ActiveMap::default().id(),
                spectator: false,
                hub: false,
            })
            .encode(),
            ServerMessage::free_casts_spent(&server.fighters()[me], &[])
                .expect("one to tell of")
                .encode(),
        ];
        let pacted = |server: &Arena| {
            server.fighters()[ally]
                .auras
                .iter()
                .any(|aura| aura.spell == pact && aura.remaining_ticks > 0)
        };
        let mut ticks = 0;
        while pacted(&server) {
            let snapshot = Snapshot::capture(&server, 0, Vec::new(), &[true; 4]).view(Some(me));
            frames.push(ServerMessage::Snapshot(snapshot).encode());
            session.receive(
                &network::Feed {
                    generation: 1,
                    frames: std::mem::take(&mut frames),
                },
                f64::from(ticks) / 30.0,
                &layout,
            );
            // The bar as the client builds it: the match in local order,
            // the spent free casts on the player's rebuilt fighter.
            let mut fighters: Vec<Combatant> = order
                .iter()
                .map(|&actor| {
                    let mut fighter = server.fighters()[actor].clone();
                    fighter.ledger = Default::default();
                    fighter.engaged = None;
                    fighter.auras.remap_casters(&local);
                    fighter
                })
                .collect();
            fighters[0].ledger.entries = session.spent_free_casts(server.tick());
            let shown = Arena::restore(layout.clone(), server.tick(), fighters, None).unwrap();
            assert!(
                !shown.is_free_cast(0, slip, Some(local(ally))),
                "tick {ticks}: shown free, held by the server"
            );
            let mut json = String::from("{");
            write_spells_json(&mut json, &shown, Some(local(ally)), 30.0);
            json.push('}');
            let value: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert!(value["shadeslip"]["cooldown"].as_f64().unwrap() > 0.0);
            assert_eq!(value["shadeslip"]["status"], "On cooldown", "tick {ticks}");
            server.step(&[]);
            ticks += 1;
        }
        assert!(ticks > 100, "the pact ran on: {ticks}");
    }

    #[test]
    fn the_cast_buffer_setting_becomes_capped_ticks_and_holds_a_practice_cast() {
        assert_eq!(cast_buffer_ticks(Some(400.0)), Some(12));
        assert_eq!(
            cast_buffer_ticks(Some(150.0)),
            Some(5),
            "4.5 ticks round up"
        );
        assert_eq!(cast_buffer_ticks(Some(0.0)), Some(0));
        assert_eq!(
            cast_buffer_ticks(Some(5_000.0)),
            Some(arena_sim::arena::max_cast_buffer_ticks())
        );
        for bad in [None, Some(-1.0), Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(cast_buffer_ticks(bad), None);
        }
        let mut json = String::new();
        write_buffered_cast_json(&mut json, None);
        write_buffered_cast_json(
            &mut json,
            Some(BufferedCast {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                point: None,
            }),
        );
        assert_eq!(json, r#"null"rift_bolt""#);

        // Practice: a second Mend on self pressed 12 ticks before the first
        // lands is held, not rejected.
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.cast_buffer_ticks = 12;
            practice.cast = Some(SpellId::named("mend"));
        }
        app.world_mut().run_schedule(FixedUpdate);
        while app.world().resource::<Practice>().arena.fighters()[0]
            .active_cast
            .unwrap()
            .remaining_ticks
            > 13
        {
            app.world_mut().run_schedule(FixedUpdate);
        }
        app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named("mend"));
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert_eq!(
            practice.arena.fighters()[0].buffered_cast,
            Some(BufferedCast {
                spell: SpellId::named("mend"),
                target: Some(0),
                point: None,
            })
        );
    }

    #[test]
    fn stop_casting_cancels_the_active_cast_and_is_harmless_when_idle() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        // Mend on self (no target needed); the pool is not spent at start.
        app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named("mend"));
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert!(practice.arena.fighters()[0].active_cast.is_some());
        let pool = practice.arena.fighters()[0].resources;

        app.world_mut().resource_mut::<Practice>().stop_cast = true;
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert!(practice.arena.fighters()[0].active_cast.is_none());
        assert_eq!(practice.arena.fighters()[0].resources, pool);
        assert_eq!(practice.feedback, "Cast cancelled");
        assert!(!practice.stop_cast, "the press is consumed");

        // Stopping while idle is a quiet no-op.
        app.world_mut().resource_mut::<Practice>().stop_cast = true;
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.feedback, "Cast cancelled");
        assert!(!practice.stop_cast);

        // A spell pressed on the same tick wins over the stop.
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.stop_cast = true;
            practice.cast = Some(SpellId::named("mend"));
        }
        for _ in 0..30 {
            app.world_mut().run_schedule(FixedUpdate);
            if app.world().resource::<Practice>().arena.fighters()[0]
                .active_cast
                .is_some()
            {
                break;
            }
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.stop_cast = true;
            practice.cast = Some(SpellId::named("mend"));
        }
        assert!(
            app.world().resource::<Practice>().arena.fighters()[0]
                .active_cast
                .is_some()
        );
    }

    #[test]
    fn catch_up_repays_whole_ticks_keeps_the_remainder_and_caps_long_gaps() {
        let tick = 1.0 / TICKS_PER_SECOND as f64;
        let mut debt = CatchUp::default();
        // Normal frames lose nothing.
        assert_eq!(debt.take_ticks(0.0, tick), 0);
        // Half a tick waits; the next half completes it.
        assert_eq!(debt.take_ticks(tick * 0.5, tick), 0);
        assert_eq!(debt.take_ticks(tick * 0.6, tick), 1);
        assert!(debt.debt_secs > 0.0 && debt.debt_secs < tick);
        // Ten seconds hidden: 300 ticks.
        let mut debt = CatchUp::default();
        assert_eq!(debt.take_ticks(10.0 + tick * 0.01, tick), 300);
        // An hour hidden is capped at one minute and leaves no debt behind.
        let mut debt = CatchUp::default();
        assert_eq!(debt.take_ticks(3_600.0, tick), PRACTICE_CATCH_UP_MAX_TICKS);
        assert_eq!(debt.debt_secs, 0.0);
        // Nonsense inputs never schedule work.
        let mut debt = CatchUp::default();
        assert_eq!(debt.take_ticks(f64::NAN, tick), 0);
        assert_eq!(debt.take_ticks(-5.0, tick), 0);
        assert_eq!(debt.take_ticks(f64::INFINITY, tick), 0);
        assert_eq!(debt.take_ticks(1.0, 0.0), 0);
        assert_eq!(debt.debt_secs, 0.0);
    }

    #[test]
    fn practice_regenerates_through_a_hidden_tab_gap_but_matches_do_not_catch_up() {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;
        let build = || {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(Practice::new(&arena_map::colosseum(), 1))
                .init_resource::<Net>()
                .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    20,
                )))
                .add_systems(PreUpdate, practice_catch_up)
                .add_systems(FixedUpdate, simulate);
            {
                let mut practice = app.world_mut().resource_mut::<Practice>();
                let mut fighters = practice.arena.fighters().to_vec();
                fighters[0].set_resource(arena_sim::classes::Resource::Mana, 0);
                let layout = practice.arena.layout().clone();
                practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
            }
            app.update();
            app
        };

        let mut app = build();
        let before = app.world().resource::<Practice>().arena.tick();
        // The browser withholds frames for ten seconds, then resumes.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
        app.update();
        let practice = app.world().resource::<Practice>();
        let advanced = practice.arena.tick() - before;
        // 9.75 s replayed by catch-up plus 0.25 s through the clamped fixed loop.
        assert!(
            (TICKS_PER_SECOND * 10 - 1..=TICKS_PER_SECOND * 10).contains(&advanced),
            "{advanced}"
        );
        // Ten seconds of regeneration (capped at the pool), give or take a
        // tick's worth.
        let regen = arena_sim::spells::class_kit(arena_sim::classes::Class::DEFAULT)
            .resource(arena_sim::classes::Resource::Mana)
            .and_then(|kit| kit.regen)
            .unwrap();
        let ten_seconds = (u64::from(regen.amount) * TICKS_PER_SECOND * 10 / regen.every_ticks)
            .min(u64::from(arena_sim::spells::max_resource(
                arena_sim::classes::Class::DEFAULT,
                arena_sim::classes::Resource::Mana,
            )));
        assert!(
            u64::from(practice.arena.fighters()[0].resource(arena_sim::classes::Resource::Mana))
                >= ten_seconds * 95 / 100
        );
        assert!(practice.catch_up.debt_secs < 1.0 / TICKS_PER_SECOND as f64);

        // Slow frames behind the loading overlay are not time away.
        let mut app = build();
        app.init_resource::<startup::State>();
        let before = app.world().resource::<Practice>().arena.tick();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
        app.update();
        let advanced = app.world().resource::<Practice>().arena.tick() - before;
        assert!(advanced <= 8, "only the clamped 250 ms ran: {advanced}");
        assert_eq!(
            app.world().resource::<Practice>().catch_up,
            CatchUp::default()
        );

        // A match's clock belongs to the server: nothing is replayed locally.
        let mut app = build();
        app.world_mut().resource_mut::<Net>().session = Some(network::Session::default());
        let before = app.world().resource::<Practice>().arena.tick();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
        app.update();
        assert_eq!(app.world().resource::<Practice>().arena.tick(), before);
    }
    use arena_sim::arena::ArenaCommand;

    #[test]
    fn a_defeated_player_is_told_so_while_the_round_goes_on() {
        // 2v2: the local player (actor 0) is down; everyone else stands.
        let layout = arena_map::colosseum().layout;
        let start = Arena::practice(layout.clone(), 2).unwrap();
        let mut fighters = start.fighters().to_vec();
        fighters[0].health = 0;
        let arena = Arena::restore(layout.clone(), 1, fighters.clone(), None).unwrap();
        assert_eq!(arena.result(), None);
        assert_eq!(attack_status(&arena, 1), "You are defeated");
        assert_eq!(
            rejection_feedback(arena_sim::arena::Rejection::InvalidActor),
            "You are defeated"
        );
        // Once the server decides the round, it is the round that is over.
        let over = Arena::restore(
            layout,
            1,
            fighters,
            Some(arena_sim::arena::RoundResult::Won { team: 1 }),
        )
        .unwrap();
        assert_eq!(attack_status(&over, 1), "Round complete");
        assert_eq!(round_result_json(None), "null");
        assert_eq!(
            round_result_json(Some(arena_sim::arena::RoundResult::Won { team: 0 })),
            "\"won\""
        );
        assert_eq!(
            round_result_json(Some(arena_sim::arena::RoundResult::Won { team: 1 })),
            "\"lost\""
        );
        assert_eq!(
            round_result_json(Some(arena_sim::arena::RoundResult::Draw)),
            "\"draw\""
        );
        assert_eq!(
            round_result_json(Some(arena_sim::arena::RoundResult::TimeLimitDraw)),
            "\"time_limit_draw\""
        );
        // Local practice keeps TimeLimitDraw feedback on subsequent idle ticks.
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.arena = practice.arena.clone().with_round_limit(1).unwrap();
        }
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<Practice>().feedback,
            "Time's up · draw · reset to play again"
        );
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<Practice>().feedback,
            "Time's up · draw · reset to play again"
        );
    }

    #[test]
    fn browser_hud_focus_does_not_enable_event_driven_low_power_updates() {
        use bevy::winit::UpdateMode;
        let settings = practice_window_settings(true);
        for focused in [true, false] {
            assert!(matches!(
                settings.update_mode(focused),
                UpdateMode::Continuous
            ));
        }
        assert!(matches!(
            practice_window_settings(false).unfocused_mode,
            UpdateMode::Reactive { .. }
        ));
    }

    #[test]
    fn fighter_visuals_grow_only_when_a_world_has_more_fighters() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .add_systems(Update, grow_fighter_visuals);
        let meshes = {
            let mut assets = app.world_mut().resource_mut::<Assets<Mesh>>();
            graphics::CharacterMeshes::new(&mut assets)
        };
        let painted = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            textures::PaintedTextures::new(&mut images)
        };
        app.insert_resource(meshes).insert_resource(painted);
        for index in 0..STARTING_VISUALS {
            app.world_mut()
                .spawn((FighterVisual(index), Transform::default()));
        }
        let count = |app: &mut App| {
            app.world_mut()
                .query::<&FighterVisual>()
                .iter(app.world())
                .count()
        };
        // Practice (a 1v1) builds nothing more.
        app.update();
        assert_eq!(count(&mut app), STARTING_VISUALS);
        // A world of four training enemies, four healing dummies, the tank
        // dummy and six players needs fifteen.
        let mut world = Arena::hub();
        for _ in 0..6 {
            world.join().unwrap();
        }
        app.world_mut().resource_mut::<Practice>().arena = world;
        app.update();
        assert_eq!(count(&mut app), 15);
        app.update();
        assert_eq!(count(&mut app), 15, "built once");
    }

    #[test]
    fn self_buffs_are_ready_and_cast_on_oneself_with_any_target_or_none() {
        let mut practice = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        for spell in [SpellId::named("quicken"), SpellId::named("fervor")] {
            for selected in [None, Some(0), Some(1)] {
                assert_eq!(resolve_cast_target(&practice, spell, selected), Some(0));
                assert_eq!(
                    spell_status(&practice, spell, selected),
                    "Ready",
                    "{spell:?}"
                );
            }
        }
        let target = resolve_cast_target(&practice, SpellId::named("quicken"), Some(1));
        let events = practice.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("quicken"),
            target,
        }]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        assert!(
            practice.fighters()[0]
                .auras
                .iter()
                .any(|aura| aura.spell == SpellId::named("quicken"))
        );
    }

    #[test]
    fn mend_goes_to_friends_by_team_and_otherwise_to_oneself() {
        // A match: even actors are friends.
        let practice = Arena::practice(arena_map::colosseum().layout, 3).unwrap();
        assert_eq!(
            resolve_cast_target(&practice, SpellId::named("mend"), Some(2)),
            Some(2)
        );
        assert_eq!(
            resolve_cast_target(&practice, SpellId::named("mend"), Some(1)),
            Some(0)
        );
        assert_eq!(
            resolve_cast_target(&practice, SpellId::named(PULSE), Some(1)),
            Some(1)
        );
        // A hub world: other players at odd locals are friends too, and a
        // training enemy at an even one is not.
        let mut world = Arena::hub();
        let me = world.join().unwrap();
        // A player between, so the other lands at an odd local index.
        world.join().unwrap();
        let other = world.join().unwrap();
        let order = network::world_order(me, world.fighters().len());
        let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
        let fighters: Vec<_> = order
            .iter()
            .map(|&slot| world.fighters()[slot].clone())
            .collect();
        let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
        let friend = order.iter().position(|&slot| slot == other).unwrap();
        assert_eq!(friend % 2, 1, "an odd local index");
        assert_eq!(
            resolve_cast_target(&local, SpellId::named("mend"), Some(friend)),
            Some(friend)
        );
        assert_eq!(
            resolve_cast_target(&local, SpellId::named("mend"), Some(2)),
            Some(0)
        );
    }

    #[test]
    fn hub_worlds_tag_units_by_team_and_hide_vacant_slots() {
        let mut world = Arena::hub();
        let me = world.join().unwrap();
        let other = world.join().unwrap();
        let gone = world.join().unwrap();
        world.leave(gone).unwrap();
        // Local order puts this player first; the rest by slot.
        let order = network::world_order(me, world.fighters().len());
        let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
        let fighters: Vec<_> = order
            .iter()
            .map(|&slot| world.fighters()[slot].clone())
            .collect();
        let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
        let tags = unit_tags(&local);
        assert_eq!(tags[0], "Player");
        // Training enemies are the opponents; healing dummies (ADR 0075
        // amended) and other players the team.
        assert_eq!(
            &tags[1..9],
            &[
                "Opponent1",
                "Opponent2",
                "Opponent3",
                "Opponent4",
                "Team1",
                "Team2",
                "Team3",
                "Team4"
            ]
        );
        let at = |slot: usize| order.iter().position(|&s| s == slot).unwrap();
        assert_eq!(tags[at(other)], "Team5");
        assert_eq!(tags[at(gone)], "", "a vacant slot has no tag");
        assert!(!actor_present(&local, at(gone)));
        assert!(actor_present(&local, at(other)));
    }

    #[test]
    fn a_hub_worlds_pets_are_tagged_and_listed_by_their_slot() {
        // A Wildkeeper's hound rises beside it at the next tick (ADR 0110
        // amended 2026-12-15).
        let mut world = Arena::hub();
        let me = world.join().unwrap();
        world.change_class(me, Class::Wildkeeper).unwrap();
        world.advance(&[]);
        let pet = (0..world.fighters().len())
            .find(|&slot| {
                world.fighters()[slot]
                    .unit
                    .is_some_and(|unit| unit.owner == me)
            })
            .expect("the hound rose");
        let order = network::world_order(me, world.fighters().len());
        let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
        let fighters: Vec<_> = order
            .iter()
            .map(|&slot| {
                // As `receive_world` remaps it: a fresh hound has no order
                // or focus, only its owner.
                let mut fighter = world.fighters()[slot].clone();
                if let Some(unit) = fighter.unit.as_mut() {
                    unit.owner = order.iter().position(|&s| s == unit.owner).unwrap();
                }
                fighter
            })
            .collect();
        let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
        let at = order.iter().position(|&slot| slot == pet).unwrap();
        let tags = unit_tags(&local);
        assert_eq!(tags[at], format!("Summon{at}"));
        let mut json = String::new();
        write_summons_json(&mut json, &local, &tags);
        assert!(
            json.contains(&format!(r#""actor":{at},"tag":"Summon{at}""#)),
            "{json}"
        );
        assert!(
            json.contains(r#""owner":0"#),
            "owned by the local player: {json}"
        );
    }

    #[test]
    fn practice_rosters_present_all_active_actors_and_hide_unused_models() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Orbit>()
            .init_resource::<SpectatorCamera>()
            .init_resource::<appearance::Preview>()
            .init_resource::<stature::Statures>()
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<startup::State>()
            .add_systems(Update, (present, animation::animate).chain())
            .init_resource::<animation::Settings>();
        let visuals: Vec<_> = (0..6)
            .map(|actor| {
                app.world_mut()
                    .spawn((
                        FighterVisual(actor),
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .id()
            })
            .collect();
        for size in [1, 2, 3, 1] {
            *app.world_mut().resource_mut::<Practice>() =
                Practice::new(&arena_map::colosseum(), size);
            for actor in 0..size * 2 {
                update_selection(
                    &mut app.world_mut().resource_mut::<Practice>(),
                    &Input {
                        select_actor: Some(actor),
                        ..default()
                    },
                );
                assert_eq!(app.world().resource::<Practice>().selected, Some(actor));
            }
            update_selection(
                &mut app.world_mut().resource_mut::<Practice>(),
                &Input {
                    select_actor: Some(6),
                    ..default()
                },
            );
            assert_eq!(
                app.world().resource::<Practice>().selected,
                Some(size * 2 - 1)
            );
            app.world_mut().run_schedule(Update);
            for (actor, entity) in visuals.iter().enumerate() {
                assert_eq!(
                    *app.world().get::<Visibility>(*entity).unwrap(),
                    if actor < size * 2 {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    }
                );
                if actor < size * 2 {
                    assert_eq!(
                        app.world().get::<Transform>(*entity).unwrap().translation,
                        fighter_world(&app.world().resource::<Practice>().arena.fighters()[actor])
                    );
                }
            }
            assert_eq!(unit_tag_string(0), "Player");
            for actor in 1..size * 2 {
                assert_eq!(
                    unit_tag_string(actor),
                    if actor.is_multiple_of(2) {
                        format!("Team{}", actor / 2)
                    } else {
                        format!("Opponent{}", actor / 2 + 1)
                    }
                );
            }
        }
    }

    #[test]
    fn network_matches_show_the_servers_state_from_this_seat_and_send_only_intent() {
        use arena_protocol::{ClientMessage, ServerMessage, Snapshot, Welcome};
        let _alone = platform::NETWORK_TESTS.lock();
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .init_resource::<Orbit>()
            .init_resource::<SpectatorCamera>()
            .init_resource::<ActiveMap>()
            .insert_resource(Time::<Real>::default())
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
            .add_systems(PreUpdate, network_receive)
            .add_systems(FixedUpdate, simulate);
        let sent = || std::mem::take(&mut *platform::SENT.lock().unwrap());
        sent();
        let feed = |frames| {
            *platform::NETWORK.lock().unwrap() = Some(network::Feed {
                generation: 1,
                frames,
            });
        };
        // The runtime greets the server itself; the engine sends nothing
        // until it is welcomed.
        feed(vec![]);
        app.world_mut().run_schedule(PreUpdate);
        assert!(sent().is_empty());
        // The server's 1v1, seen from seat 1, while seat 0 walks.
        let mut server = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut frames = vec![
            ServerMessage::Welcome(Welcome {
                protocol: arena_protocol::PROTOCOL_VERSION,
                actor: 1,
                team_size: 1,
                tick: 0,
                tick_rate: 30,
                round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
                preparation_ticks: 0,
                rules: arena_protocol::RULES_VERSION,
                data: arena_protocol::data_version(),
                map: ActiveMap::default().id(),
                spectator: false,
                hub: false,
            })
            .encode(),
        ];
        let mut history = Vec::new();
        for _ in 0..6 {
            server.step(&[ArenaCommand::Move {
                actor: 0,
                x: 0,
                z: -1000,
            }]);
            history.push(server.clone());
            frames.push(
                ServerMessage::Snapshot(Snapshot::capture(&server, 0, vec![], &[false, true]))
                    .encode(),
            );
        }
        feed(frames);
        app.world_mut().run_schedule(PreUpdate);
        {
            let practice = app.world().resource::<Practice>();
            // The view trails the newest tick (6) by three ticks.
            let shown = &history[2];
            assert_eq!(practice.arena.tick(), 3);
            assert_eq!(
                practice.arena.fighters()[0],
                shown.fighters()[1],
                "local 0 is seat 1"
            );
            assert_eq!(practice.arena.fighters()[1], shown.fighters()[0]);
            assert_eq!(practice.connected, Some(vec![true, false]));
            assert_eq!(
                practice.remote.as_ref().unwrap()[1],
                fighter_world(&shown.fighters()[0])
            );
        }
        // Attacking the selected enemy sends intent naming server actor 0
        // and never advances the rules locally.
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.selected = Some(1);
            practice.cast = Some(SpellId::named(PULSE));
        }
        app.world_mut().run_schedule(FixedUpdate);
        let inputs: Vec<_> = sent()
            .iter()
            .filter_map(|frame| match ClientMessage::decode(frame) {
                Ok(ClientMessage::Input(input)) => Some(input),
                _ => None,
            })
            .collect();
        let [input] = inputs[..] else {
            panic!("expected one input, got {inputs:?}");
        };
        assert_eq!(
            (input.seq, input.action),
            (1, arena_protocol::InputFrame::pulse(0))
        );
        assert_eq!(app.world().resource::<Practice>().arena.tick(), 3);
        assert!(platform::NETWORK_STATUS.lock().unwrap().is_some());
        // A step behind its target turns this player (ADR 0106): the heading
        // and the camera take the server's turn, and so does the next input.
        app.world_mut().resource_mut::<Practice>().facing = 0.3;
        app.world_mut().resource_mut::<Orbit>().yaw = 0.3;
        server.step(&[]);
        let turned = server.fighters()[1].facing;
        feed(vec![
            ServerMessage::Snapshot(Snapshot::capture(
                &server,
                1,
                vec![arena_protocol::TickEvent {
                    tick: server.tick() - 1,
                    event: arena_protocol::WireEvent::Displaced {
                        actor: 1,
                        target: 1,
                        spell: arena_protocol::WireSpell::named("test_shadestep"),
                        kind: arena_protocol::WireDisplacement::Teleport,
                        from: [0, 0],
                        to: [0, 1_500],
                    },
                }],
                &[false, true],
            ))
            .encode(),
        ]);
        app.world_mut().run_schedule(PreUpdate);
        let heading = network::yaw(turned);
        assert!((app.world().resource::<Practice>().facing - heading).abs() < 1e-6);
        assert!((app.world().resource::<Orbit>().yaw - heading).abs() < 1e-6);
        app.world_mut().run_schedule(FixedUpdate);
        let facings: Vec<_> = sent()
            .iter()
            .filter_map(|frame| match ClientMessage::decode(frame) {
                Ok(ClientMessage::Input(input)) => Some(input.facing),
                _ => None,
            })
            .collect();
        assert_eq!(facings.last(), Some(&turned), "{facings:?}");
        // When the runtime ends the match, a fresh local practice round starts.
        *platform::NETWORK.lock().unwrap() = None;
        app.world_mut().run_schedule(PreUpdate);
        let practice = app.world().resource::<Practice>();
        assert!(app.world().resource::<Net>().session.is_none());
        assert_eq!(
            (
                practice.arena.tick(),
                practice.remote.is_none(),
                practice.scoreboard.is_none()
            ),
            (0, true, true)
        );
    }

    #[test]
    fn scoreboard_json_serializes_null_and_local_actor_entries() {
        use arena_protocol::FighterScore;

        let mut none_json = String::new();
        write_scoreboard_json(&mut none_json, None);
        assert_eq!(none_json, "null");

        let scores = [
            FighterScore {
                damage_done: 140,
                damage_taken: 50,
                healing_done: 30,
                healing_received: 30,
                killing_blows: 1,
            },
            FighterScore {
                damage_done: 50,
                damage_taken: 140,
                healing_done: 0,
                healing_received: 0,
                killing_blows: 0,
            },
        ];
        let mut json = String::new();
        write_scoreboard_json(&mut json, Some(&scores));
        assert_eq!(
            json,
            r#"[{"actor":0,"tag":"Player","damageDone":140,"damageTaken":50,"healingDone":30,"healingReceived":30,"killingBlows":1},{"actor":1,"tag":"Opponent1","damageDone":50,"damageTaken":140,"healingDone":0,"healingReceived":0,"killingBlows":0}]"#
        );
    }

    #[test]
    fn a_step_behind_the_target_keeps_the_player_facing_it() {
        // Shadeslip lands behind the target facing it (ADR 0106). The
        // player's heading takes the turn, so the next tick's input (which
        // carries that heading) leaves the Nightblade facing the target.
        let mut practice = Practice::playing(
            &arena_map::colosseum(),
            1,
            Class::Nightblade,
            StatPoints::NONE,
        );
        assert_eq!(practice.player_class, Class::Nightblade);
        let shadeslip = SpellId::named("shadeslip");
        assert!(shadeslip.teleport_faces_target());
        assert!(!SpellId::named("test_blink").teleport_faces_target());
        let toward = |practice: &Practice| {
            let (me, it) = (&practice.arena.fighters()[0], &practice.arena.fighters()[1]);
            let forward = Quat::from_rotation_y(network::yaw(me.facing)) * Vec3::NEG_Z;
            let toward = (world(it.position) - world(me.position)).normalize();
            forward.dot(toward)
        };
        let step = |practice: &mut Practice, action| {
            let input = ActorInput {
                movement: Some(Axes { x: 0, z: 0 }),
                facing: Some(binary_angle(practice.facing)),
                action,
                ..default()
            };
            let events = practice.arena.advance(&[input]);
            apply_practice_events(practice, events);
        };
        // Walk into range of the target.
        let gap = |practice: &Practice| {
            let fighters = practice.arena.fighters();
            fighters[0].position.distance_squared(fighters[1].position)
        };
        while gap(&practice) > 20_000i64.pow(2) && practice.arena.tick() < 1_200 {
            let input = ActorInput {
                movement: Some(Axes { x: 0, z: -1_000 }),
                facing: Some(binary_angle(practice.facing)),
                ..default()
            };
            practice.arena.advance(&[input]);
        }
        assert!(gap(&practice) <= 20_000i64.pow(2), "in range");
        // Turned away from the target.
        practice.facing += std::f32::consts::PI;
        step(&mut practice, None);
        assert!(toward(&practice) < -0.9, "{}", toward(&practice));
        step(
            &mut practice,
            Some(CastAction::Cast {
                spell: shadeslip,
                target: Some(1),
            }),
        );
        assert!(toward(&practice) > 0.99, "turned: {}", toward(&practice));
        let heading = practice.turned.expect("the camera follows the turn");
        assert!((heading - practice.facing).abs() < 1e-6);
        step(&mut practice, None);
        assert!(toward(&practice) > 0.99, "kept: {}", toward(&practice));
    }

    #[test]
    fn simulate_sends_the_player_heading_as_authoritative_facing() {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        assert_eq!(binary_angle(0.0), 0);
        assert_eq!(binary_angle(FRAC_PI_2), 0x4000);
        assert_eq!(binary_angle(PI), 0x8000);
        assert_eq!(binary_angle(-FRAC_PI_2), 0xC000);
        assert_eq!(binary_angle(TAU), 0);
        assert_eq!(
            binary_angle(-0.000_001),
            0,
            "rounding wraps, never saturates"
        );
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        app.world_mut().resource_mut::<Practice>().facing = -FRAC_PI_2;
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.arena.fighters()[0].facing, 0xC000);
        // Opponents keep their rule-owned spawn heading.
        assert_eq!(practice.arena.fighters()[1].facing, 0x8000);
    }

    #[test]
    fn lightning_fires_only_for_direct_hits_of_spells_whose_look_asks_for_it() {
        let lightning = |spell: SpellId| {
            spell_vfx::registry::Registry::embedded()
                .look(spell)
                .parts
                .beam
                .is_some()
        };
        let all = SpellId::all();
        assert!(
            all.iter().any(|&spell| lightning(spell)),
            "some spell draws the lightning"
        );
        for &spell in all {
            for source in [Source::Spell(spell), Source::Periodic(spell)] {
                let mut practice = Practice::new(&arena_map::colosseum(), 1);
                apply_practice_events(
                    &mut practice,
                    vec![ArenaEvent::Hit {
                        actor: 0,
                        target: 1,
                        damage: 7,
                        source,
                        critical: false,
                    }],
                );
                let drawn = source == Source::Spell(spell) && lightning(spell);
                assert_eq!(practice.zaps.len(), usize::from(drawn), "{source:?}");
                // The line and the number name the spell, whatever the amount.
                assert_eq!(practice.feedback, format!("{} hit", spell.spell().name));
                let entry = &practice.combat_text.entries[0];
                assert_eq!((entry.delta, entry.source), (-7, source));
            }
        }
        // No spell, no bolt, and a plain line.
        for source in [Source::AutoAttack, Source::Environment] {
            let mut practice = Practice::new(&arena_map::colosseum(), 1);
            apply_practice_events(
                &mut practice,
                vec![
                    ArenaEvent::Hit {
                        actor: 0,
                        target: 1,
                        damage: 7,
                        source,
                        critical: false,
                    },
                    ArenaEvent::Healed {
                        actor: 0,
                        target: 1,
                        amount: 3,
                        source,
                        critical: false,
                    },
                ],
            );
            assert!(practice.zaps.is_empty());
            assert_eq!(practice.feedback, "Healed");
        }
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        apply_practice_events(
            &mut practice,
            vec![ArenaEvent::Healed {
                actor: 0,
                target: 1,
                amount: 3,
                source: Source::Periodic(SpellId::named("wellspring")),
                critical: false,
            }],
        );
        assert_eq!(
            practice.feedback,
            format!("{} healed", SpellId::named("wellspring").spell().name)
        );
    }

    #[test]
    fn every_units_cast_endings_reach_the_page_and_only_the_players_set_feedback() {
        use arena_sim::arena::InterruptReason;
        let mut practice = Practice::new(&arena_map::colosseum(), 2);
        let feedback = practice.feedback;
        apply_practice_events(
            &mut practice,
            vec![
                ArenaEvent::CastCompleted {
                    actor: 1,
                    spell: SpellId::named("rift_bolt"),
                    target: Some(0),
                },
                // An instant interrupt reports CastCompleted: no cast bar.
                ArenaEvent::CastCompleted {
                    actor: 0,
                    spell: SpellId::named("quell"),
                    target: Some(3),
                },
                ArenaEvent::CastInterrupted {
                    actor: 3,
                    spell: SpellId::named("mend"),
                    reason: InterruptReason::Interrupted,
                    by: Some(arena_sim::arena::Interrupter {
                        actor: 0,
                        spell: SpellId::named("quell"),
                        lockout_ticks: SpellId::named("quell").spell().interrupt_lockout_ticks(),
                    }),
                },
                ArenaEvent::CastInterrupted {
                    actor: 2,
                    spell: SpellId::named("rift_bolt"),
                    reason: InterruptReason::Moved,
                    by: None,
                },
            ],
        );
        // Another unit's interrupt is not the player's feedback.
        assert_eq!(practice.feedback, feedback);
        let mut json = String::new();
        write_cast_ends_json(&mut json, &practice.cast_ends, &unit_tags(&practice.arena));
        assert_eq!(
            json,
            concat!(
                r#"{"id":1,"actor":1,"spell":"rift_bolt","outcome":"completed"},"#,
                r#"{"id":2,"actor":3,"spell":"mend","outcome":"interrupted"},"#,
                r#"{"id":3,"actor":2,"spell":"rift_bolt","outcome":"cancelled"}"#,
            )
        );
        apply_practice_events(
            &mut practice,
            vec![ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Moved,
                by: None,
            }],
        );
        assert_eq!(practice.feedback, "Cast cancelled by movement");
        // A vacant world slot has no tag and no ending on the page.
        json.clear();
        write_cast_ends_json(
            &mut json,
            &practice.cast_ends,
            &["Player".to_owned(), String::new()],
        );
        assert_eq!(
            json,
            r#"{"id":4,"actor":0,"spell":"rift_bolt","outcome":"cancelled"}"#
        );
    }

    #[test]
    fn combat_numbers_come_from_successful_hits_not_attempts_and_reset_clears_them() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.selected = Some(1);
            practice.cast = Some(SpellId::named(PULSE));
        }
        app.world_mut().run_schedule(FixedUpdate);
        assert!(
            app.world()
                .resource::<Practice>()
                .combat_text
                .entries
                .is_empty()
        );
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            let fighters = practice.arena.fighters();
            let gap = fighters[0].position.z - fighters[1].position.z;
            for _ in 0..(gap - attack_range()) / arena_sim::arena::MOVE_PER_TICK + 1 {
                practice.arena.step(&[ArenaCommand::Move {
                    actor: 0,
                    x: 0,
                    z: -1000,
                }]);
            }
            practice.cast = Some(SpellId::named(PULSE));
        }
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<Practice>().combat_text.entries[0].delta,
            -i64::from(arena_sim::arena::attack_damage())
        );
        app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named(PULSE));
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<Practice>().combat_text.entries.len(),
            1
        );
        *app.world_mut().resource_mut::<Practice>() = Practice::new(&arena_map::colosseum(), 1);
        assert!(
            app.world()
                .resource::<Practice>()
                .combat_text
                .entries
                .is_empty()
        );
    }

    #[test]
    fn a_target_that_dies_is_dropped_once_and_a_fallen_one_picked_later_stays() {
        let mut practice = Practice::new(&arena_map::colosseum(), 2);
        let fell = |practice: &mut Practice, actor: usize| {
            let mut fighters = practice.arena.fighters().to_vec();
            fighters[actor].health = 0;
            practice.arena =
                Arena::restore(practice.arena.layout().clone(), 1, fighters, None).unwrap();
        };
        practice.selected = Some(1);
        practice.drop_fallen_target();
        assert_eq!(practice.selected, Some(1));
        // Actor 1 falls: the target goes, once.
        fell(&mut practice, 1);
        practice.drop_fallen_target();
        assert_eq!(practice.selected, None);
        // Picked again on purpose, the fallen unit stays the target.
        practice.selected = Some(1);
        for _ in 0..3 {
            practice.drop_fallen_target();
            assert_eq!(practice.selected, Some(1));
        }
        // Switching from a standing target to a fallen one keeps it too.
        practice.selected = Some(0);
        practice.drop_fallen_target();
        practice.selected = Some(1);
        practice.drop_fallen_target();
        assert_eq!(practice.selected, Some(1));
        // A standing target that falls later is dropped.
        practice.selected = Some(3);
        practice.drop_fallen_target();
        fell(&mut practice, 3);
        practice.drop_fallen_target();
        assert_eq!(practice.selected, None);
    }

    #[test]
    fn right_model_click_focus_is_independent_of_target_and_misses_or_reset_do_nothing() {
        let mut practice = Practice {
            selected: Some(1),
            ..default()
        };
        let mut input = Input {
            focus_click: Some(Vec2::ZERO),
            ..default()
        };
        for unit in [0, 1] {
            assert_eq!(
                update_world_clicks(&mut practice, &input, |_| Some(unit)),
                Some(unit)
            );
            assert_eq!(practice.selected, Some(1));
        }
        assert_eq!(update_world_clicks(&mut practice, &input, |_| None), None);
        assert_eq!(practice.selected, Some(1));
        input.reset = true;
        assert_eq!(
            update_world_clicks(&mut practice, &input, |_| Some(0)),
            None
        );
        input.reset = false;
        input.focus_click = None;
        input.click = Some(Vec2::ZERO);
        assert_eq!(
            update_world_clicks(&mut practice, &input, |_| Some(0)),
            None
        );
        assert_eq!(practice.selected, Some(0));
        update_world_clicks(&mut practice, &input, |_| None);
        assert_eq!(practice.selected, None);
    }

    /// A practice round whose player plays the melee fixture, which has
    /// the ground spells (ADR 0101).
    fn ground_practice() -> Practice {
        Practice {
            arena: Arena::seated(
                arena_map::colosseum().layout,
                &[
                    arena_sim::classes::Class::TestMelee,
                    arena_sim::classes::Class::Test,
                ],
            )
            .unwrap(),
            ..default()
        }
    }

    #[test]
    fn ground_aiming_takes_the_key_the_click_and_escape() {
        let blast = SpellId::named("test_ground_blast");
        let player = ground_practice().arena.fighters()[0].position;
        let point = Position {
            x: player.x + 4_000,
            z: player.z,
        };
        let floor = |_: Vec2| Some(point);
        let hover = Some(Vec2::new(10.0, 20.0));
        // The key aims: nothing is cast yet, the reticle has its point.
        let mut practice = ground_practice();
        let mut input = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut input, floor, hover);
        assert_eq!(practice.aim.spell(), Some(blast));
        assert_eq!((practice.cast, practice.cast_at), (None, None));
        assert_eq!(practice.aim_point, Some((point, true)));
        // A left click casts at the clicked point and is not a selection.
        let mut click = Input {
            click: Some(Vec2::new(5.0, 5.0)),
            ..default()
        };
        update_aim(&mut practice, &mut click, floor, hover);
        assert_eq!(practice.cast_at, Some((blast, point)));
        assert_eq!(practice.aim.spell(), None);
        assert_eq!(click.click, None, "the click is taken");
        // The same key twice casts at the cursor.
        let mut practice = ground_practice();
        for _ in 0..2 {
            let mut input = Input {
                cast: Some(blast),
                ..default()
            };
            update_aim(&mut practice, &mut input, floor, hover);
        }
        assert_eq!(practice.cast_at, Some((blast, point)));
        assert_eq!(practice.aim.spell(), None);
        // A right click or Escape ends aiming and does nothing else.
        for cancel in [
            Input {
                focus_click: Some(Vec2::ZERO),
                ..default()
            },
            Input {
                stop_cast: true,
                ..default()
            },
        ] {
            let mut practice = ground_practice();
            let mut press = Input {
                cast: Some(blast),
                ..default()
            };
            update_aim(&mut practice, &mut press, floor, hover);
            let mut cancel = cancel;
            update_aim(&mut practice, &mut cancel, floor, hover);
            assert_eq!(practice.aim.spell(), None);
            assert_eq!(practice.aim_point, None);
            assert_eq!(practice.cast_at, None);
            assert_eq!((cancel.focus_click, cancel.stop_cast), (None, false));
        }
        // Without aiming, clicks and Escape pass through untouched.
        let mut practice = ground_practice();
        let mut idle = Input {
            click: Some(Vec2::ZERO),
            focus_click: Some(Vec2::ZERO),
            stop_cast: true,
            ..default()
        };
        update_aim(&mut practice, &mut idle, floor, hover);
        assert!(idle.click.is_some() && idle.focus_click.is_some() && idle.stop_cast);
        // A unit spell's key ends aiming and casts as usual.
        let mut practice = ground_practice();
        let mut press = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut press, floor, hover);
        // The melee fixture's attack key (ADR 0125) engages with its weapon:
        // no cast, aiming ended.
        let mut swing = Input {
            attack: true,
            ..default()
        };
        assert_eq!(practice.aim.spell(), Some(blast));
        update_aim(&mut practice, &mut swing, floor, hover);
        assert_eq!(practice.aim.spell(), None);
        assert!(practice.attack);
        assert_ne!(practice.cast, Some(SpellId::attack()));
        // A caster's attack key presses its basic spell.
        let mut caster = Practice {
            selected: Some(1),
            ..Practice::new(&arena_map::colosseum(), 1)
        };
        let mut pulse = Input {
            attack: true,
            ..default()
        };
        update_aim(&mut caster, &mut pulse, floor, hover);
        assert_eq!(caster.cast, Some(SpellId::attack()));
        assert!(!caster.attack);
    }

    #[test]
    fn an_escape_sent_while_the_page_saw_the_aim_spares_the_cast_just_confirmed() {
        let blast = SpellId::named("test_ground_blast");
        let player = ground_practice().arena.fighters()[0].position;
        let point = Position {
            x: player.x + 4_000,
            z: player.z,
        };
        let floor = |_: Vec2| Some(point);
        let mut practice = ground_practice();
        for press in [
            Input {
                cast: Some(blast),
                ..default()
            },
            Input {
                click: Some(Vec2::ZERO),
                ..default()
            },
        ] {
            let mut press = press;
            update_aim(&mut practice, &mut press, floor, Some(Vec2::ZERO));
        }
        assert_eq!(practice.cast_at, Some((blast, point)));
        // The page's Escape, sent while it still saw the aim, arrives next
        // frame: swallowed. One more frame on, Escape stops casts again.
        for swallowed in [true, false] {
            let mut escape = Input {
                stop_cast: true,
                ..default()
            };
            update_aim(&mut practice, &mut escape, floor, Some(Vec2::ZERO));
            assert_eq!(escape.stop_cast, !swallowed);
        }
        // Cancelling (not confirming) does not swallow the next Escape.
        let mut practice = ground_practice();
        for press in [
            Input {
                cast: Some(blast),
                ..default()
            },
            Input {
                focus_click: Some(Vec2::ZERO),
                ..default()
            },
        ] {
            let mut press = press;
            update_aim(&mut practice, &mut press, floor, Some(Vec2::ZERO));
        }
        let mut escape = Input {
            stop_cast: true,
            ..default()
        };
        update_aim(&mut practice, &mut escape, floor, Some(Vec2::ZERO));
        assert!(escape.stop_cast);
    }

    #[test]
    fn a_finished_round_ends_aiming() {
        let blast = SpellId::named("test_ground_blast");
        let mut practice = ground_practice();
        practice.aim.press(blast, false);
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[1].health = 0;
        practice.arena =
            Arena::restore(practice.arena.layout().clone(), 0, fighters, None).unwrap();
        practice.arena.advance(&[]);
        assert!(practice.arena.result().is_some());
        update_aim(&mut practice, &mut Input::default(), |_| None, None);
        assert_eq!(practice.aim.spell(), None);
    }

    #[test]
    fn ground_aiming_needs_the_floor_and_colours_the_placement() {
        let blast = SpellId::named("test_ground_blast");
        let player = ground_practice().arena.fighters()[0].position;
        let far = Position {
            x: player.x,
            z: player.z + i32::from(blast.spell().range) + 1_000,
        };
        // Out of range: the reticle says so; the cast still goes to the
        // server, which names the refusal.
        let mut practice = ground_practice();
        let mut press = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut press, |_| Some(far), Some(Vec2::ZERO));
        assert_eq!(practice.aim_point, Some((far, false)));
        // Inside a leap's minimum range too (ADR 0106); past it, placeable.
        // The action bar still calls it ready: the point is the reticle's.
        let vault = SpellId::named("test_vault");
        let min = i32::from(vault.spell().min_range);
        // Toward the middle of the arena, from the player's spawn.
        let inward = if player.z > 0 { -1 } else { 1 };
        for (z, placeable) in [(min - 1_000, false), (min + 1_000, true)] {
            let point = Position {
                x: player.x,
                z: player.z + inward * z,
            };
            let mut practice = ground_practice();
            let mut press = Input {
                cast: Some(vault),
                ..default()
            };
            update_aim(&mut practice, &mut press, |_| Some(point), Some(Vec2::ZERO));
            assert_eq!(practice.aim_point, Some((point, placeable)));
            assert_eq!(spell_status(&practice.arena, vault, None), "Ready");
        }
        // The cursor off the floor: told to aim at the ground, still aiming.
        let mut confirm = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut confirm, |_| None, Some(Vec2::ZERO));
        assert_eq!(practice.cast_at, None);
        assert_eq!(practice.aim.spell(), Some(blast));
        assert_eq!(practice.feedback, NO_POINT_FEEDBACK);
        assert_eq!(practice.aim_point, None);
        // Quick casting: the key casts at the cursor without aiming.
        let mut practice = ground_practice();
        let near = Position {
            x: player.x,
            z: player.z + 2_000,
        };
        let mut quick = Input {
            cast: Some(blast),
            ground_at_cursor: true,
            ..default()
        };
        update_aim(&mut practice, &mut quick, |_| Some(near), Some(Vec2::ZERO));
        assert_eq!(practice.cast_at, Some((blast, near)));
        assert_eq!(practice.aim.spell(), None);
        // A class without the spell stops aiming it.
        let mut practice = ground_practice();
        practice.aim.press(blast, false);
        practice.arena = Practice::new(&arena_map::colosseum(), 1).arena;
        update_aim(&mut practice, &mut Input::default(), |_| Some(near), None);
        assert_eq!(practice.aim.spell(), None);
    }

    #[test]
    fn a_ground_cast_resolves_in_practice_and_its_refusals_are_named() {
        let mut app = App::new();
        app.insert_resource(ground_practice())
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        let blast = SpellId::named("test_ground_blast");
        let player = app.world().resource::<Practice>().arena.fighters()[0].position;
        // The action bar reads a ground spell as ready: only the point is
        // left to judge.
        let mut json = String::new();
        write_spells_json(
            &mut json,
            &app.world().resource::<Practice>().arena,
            None,
            TICKS_PER_SECOND as f64,
        );
        assert!(
            json.contains(r#""test_ground_blast":{"cooldown":0.000"#)
                && json.contains(r#""status":"Ready","cost":0,"range":30"#),
            "{json}"
        );
        // Beyond the spell's range: the rules refuse and the player is
        // told why.
        app.world_mut().resource_mut::<Practice>().cast_at = Some((
            blast,
            Position {
                x: player.x,
                z: player.z + 100_000,
            },
        ));
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<Practice>().feedback, "Out of range");
        // Beside the player's spawn room, past its side wall: in range,
        // not open floor.
        let wall = Position {
            x: player.x + 6_000,
            z: player.z,
        };
        assert!(
            !app.world()
                .resource::<Practice>()
                .arena
                .layout()
                .walkable(wall)
        );
        app.world_mut().resource_mut::<Practice>().cast_at = Some((blast, wall));
        let distance = player.distance_squared(wall);
        assert!(
            distance <= i64::from(blast.spell().range).pow(2),
            "{distance}"
        );
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<Practice>().feedback,
            INVALID_POINT_FEEDBACK
        );
        // On the floor near the player: the cast lands and cools down.
        app.world_mut().resource_mut::<Practice>().cast_at = Some((
            blast,
            Position {
                x: player.x,
                z: player.z + 2_000,
            },
        ));
        for _ in 0..40 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.cast_at, None);
        assert!(practice.arena.fighters()[0].cooldown_remaining(blast) > 0);
        // The page hears what is aimed.
        let mut practice = ground_practice();
        let mut json = String::new();
        write_aiming_json(&mut json, &practice);
        assert_eq!(json, r#","aiming":null"#);
        practice.aim.press(blast, false);
        json.clear();
        write_aiming_json(&mut json, &practice);
        assert_eq!(
            json,
            r#","aiming":{"spell":"test_ground_blast","placeable":null}"#
        );
        practice.aim_point = Some((player, true));
        json.clear();
        write_aiming_json(&mut json, &practice);
        assert_eq!(
            json,
            r#","aiming":{"spell":"test_ground_blast","placeable":true}"#
        );
    }

    #[test]
    fn focus_click_coordinates_must_be_finite_and_nonnegative() {
        assert_eq!(focus_cursor(25.0, 40.0), Some(Vec2::new(25.0, 40.0)));
        for (x, y) in [
            (-1.0, 0.0),
            (0.0, -1.0),
            (f32::NAN, 1.0),
            (1.0, f32::INFINITY),
        ] {
            assert_eq!(focus_cursor(x, y), None);
        }
    }

    #[test]
    fn preview_camera_faces_the_character_and_zooms_to_the_face() {
        let feet = Vec3::new(2.0, 0.0, -3.0);
        let mut preview = appearance::Preview::from_values(Some(1.0), Some(0.0), Some(0.0), None);
        let body = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
        // Facing 0 looks down -Z, so the front view sits on -Z of the player.
        assert!(body.translation.z < feet.z - 3.0);
        assert!(body.forward().z > 0.9);
        preview.shown_zoom = 1.0;
        let face = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
        assert!(face.translation.distance(feet) < body.translation.distance(feet));
        assert!(face.translation.y > body.translation.y);
        // Turning the preview walks the eye around the player.
        preview.yaw = std::f32::consts::PI;
        let back = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
        assert!(back.translation.z > feet.z);
        // Pitch raises the eye above the focus to look down, or lowers it.
        preview.yaw = 0.0;
        let focus = feet + Vec3::Y * preview.framing(1.0).0;
        preview.pitch = 1.0;
        let above = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
        // (Zoomed to the face: a 0.95 m boom, lifted by sin 1.0 of it.)
        assert!(above.translation.y > focus.y + 0.7 && above.forward().y < -0.5);
        preview.pitch = -0.5;
        let below = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
        assert!(below.translation.y < focus.y && below.forward().y > 0.2);
        preview.pitch = appearance::Preview::LEVEL_PITCH;
        // A wall right in front still leaves an arm's length to the face.
        let (_, wall) = camera::solid_wall(
            Transform::from_translation(feet + Vec3::new(0.0, 1.0, -0.8))
                .with_scale(Vec3::new(4.0, 4.0, 0.2)),
        );
        preview.yaw = 0.0;
        let close = preview_camera(feet, 0.0, (&preview, 1.0), &[wall]);
        assert!(
            (close
                .translation
                .distance(feet + Vec3::Y * preview.framing(1.0).0)
                - 0.6)
                .abs()
                < 1e-3
        );
    }

    #[test]
    fn presentation_retracts_and_recovers_without_changing_requested_zoom() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .init_resource::<SpectatorCamera>()
            .insert_resource(Orbit {
                pitch: 0.0,
                ..default()
            })
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<startup::State>()
            .init_resource::<appearance::Preview>()
            .init_resource::<stature::Statures>()
            .add_systems(Update, present);
        let focus = app.world().resource::<Practice>().previous[0] + Vec3::Y;
        let camera = app
            .world_mut()
            .spawn((Camera::default(), Transform::default()))
            .id();
        let blocker = app
            .world_mut()
            .spawn(camera::solid_box(
                Transform::from_translation(focus + Vec3::Z * 13.0)
                    .with_scale(Vec3::new(3.0, 4.0, 3.0)),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        app.world_mut().run_schedule(Update);
        let eye = app.world().get::<Transform>(camera).unwrap();
        assert!((eye.translation.distance(focus) - 11.19).abs() < 1e-5);
        assert_eq!(app.world().resource::<Orbit>().distance, 13.0);

        app.world_mut().despawn(blocker);
        app.world_mut().run_schedule(Update);
        let recovering = app
            .world()
            .get::<Transform>(camera)
            .unwrap()
            .translation
            .distance(focus);
        assert!(recovering > 11.19 && recovering < 13.0);
        for _ in 0..180 {
            app.world_mut().run_schedule(Update);
        }
        assert!(
            (app.world()
                .get::<Transform>(camera)
                .unwrap()
                .translation
                .distance(focus)
                - 13.0)
                .abs()
                < 0.001
        );
        assert_eq!(app.world().resource::<Orbit>().distance, 13.0);
    }

    #[test]
    fn a_shade_stands_as_tall_as_its_owner_and_other_summons_are_drawn_smaller() {
        use arena_sim::spells::SummonId;
        for (unit, size) in [
            ("umbral_shade", 1.0),
            ("ghoul", SUMMON_SCALE),
            ("rootbound_hound", SUMMON_SCALE),
        ] {
            let mut practice = Practice::new(&arena_map::colosseum(), 1);
            let mut fighters = practice.arena.fighters().to_vec();
            fighters.push(Combatant::summoned(
                SummonId::named(unit).unwrap(),
                0,
                fighters[0].class,
                (fighters[1].position, 0),
                0,
            ));
            let layout = practice.arena.layout().clone();
            practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
            let mut app = App::new();
            app.insert_resource(practice)
                .init_resource::<Net>()
                .init_resource::<SpectatorCamera>()
                .init_resource::<Orbit>()
                .init_resource::<Time>()
                .init_resource::<Time<Fixed>>()
                .init_resource::<startup::State>()
                .init_resource::<appearance::Preview>()
                .init_resource::<stature::Statures>()
                .add_systems(Update, present);
            let drawn = app
                .world_mut()
                .spawn((FighterVisual(2), Transform::default(), Visibility::Hidden))
                .id();
            app.world_mut().run_schedule(Update);
            let at = app.world().get::<Transform>(drawn).unwrap();
            assert_eq!(at.scale, Vec3::splat(size), "{unit}");
            assert_eq!(
                app.world().get::<Visibility>(drawn),
                Some(&Visibility::Inherited)
            );
        }
    }

    #[test]
    fn first_person_sits_at_eye_level_hides_the_player_and_looks_along_the_boom() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .init_resource::<SpectatorCamera>()
            .insert_resource(Orbit {
                pitch: -0.4,
                distance: camera::zoom(6.0, -10.0),
                ..default()
            })
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<startup::State>()
            .init_resource::<appearance::Preview>()
            .init_resource::<stature::Statures>()
            .add_systems(Update, present);
        app.world_mut()
            .resource_mut::<stature::Statures>()
            .set(0, Some(1.73));
        let feet = app.world().resource::<Practice>().previous[0];
        let camera = app
            .world_mut()
            .spawn((Camera::default(), Transform::default()))
            .id();
        let player = app
            .world_mut()
            .spawn((
                FighterVisual(0),
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        app.world_mut().run_schedule(Update);
        let eye = *app.world().get::<Transform>(camera).unwrap();
        assert!(
            (eye.translation - (feet + Vec3::Y * camera::focus_height(0.0, 1.73))).length() < 1e-5
        );
        // The eyes of the body followed: a woman's, 1.73 m tall.
        assert!((eye.translation.y - feet.y - 1.73 * 0.92).abs() < 1e-4);
        let direction = Vec3::new(0.0, (-0.4f32).sin(), (-0.4f32).cos());
        assert!(eye.forward().dot(-direction) > 0.9999);
        assert_eq!(
            app.world().get::<Visibility>(player),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn editor_maps_rebuild_the_venue_keep_or_restart_rounds_and_report_problems() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_resource::<ActiveMap>()
            .init_resource::<MapEdits>()
            .init_resource::<props::PropModels>()
            .init_resource::<arena_scene::models::Models>()
            .init_asset::<WorldAsset>()
            .insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .init_resource::<Orbit>()
            .init_resource::<SpectatorCamera>()
            .init_resource::<appearance::Preview>()
            .add_systems(
                Update,
                (
                    apply_map_edits,
                    rebuild_venue.run_if(resource_changed::<ActiveMap>),
                )
                    .chain(),
            );
        let assets = {
            let world = app.world_mut();
            let (mut meshes, mut materials, mut images) = (
                world.remove_resource::<Assets<Mesh>>().unwrap(),
                world.remove_resource::<Assets<StandardMaterial>>().unwrap(),
                world.remove_resource::<Assets<Image>>().unwrap(),
            );
            let assets = venue::VenueAssets::new(
                &mut meshes,
                &mut materials,
                &mut images,
                &arena_map::colosseum(),
            );
            world.insert_resource(meshes);
            world.insert_resource(materials);
            world.insert_resource(images);
            assets
        };
        app.insert_resource(assets);
        app.update();
        let count = |app: &mut App| {
            app.world_mut()
                .query_filtered::<(), With<venue::VenueEntity>>()
                .iter(app.world())
                .count()
        };
        let initial = count(&mut app);
        assert!(initial > 100);
        // A valid edit: one pillar fewer and a wider floor.
        let mut value: serde_json::Value = serde_json::from_str(arena_map::COLOSSEUM_JSON).unwrap();
        value["pillars"].as_array_mut().unwrap().pop();
        value["floor"]["width"] = 120.into();
        value["ground"] = "sand".into();
        value["props"] = serde_json::json!([
            { "model": "Barrel", "x": 3, "z": 4 },
            { "model": "Barrel", "x": -3, "z": 4, "rotation": 45 },
            { "model": "Bench", "x": 0, "z": -6 }
        ]);
        app.world_mut()
            .resource_mut::<Practice>()
            .arena
            .step(&[ArenaCommand::Move {
                actor: 0,
                x: 1000,
                z: 0,
            }]);
        *platform::MAP.lock().unwrap() = Some((1.0, value.to_string()));
        app.update();
        let status = platform::STATUS.lock().unwrap().clone().unwrap();
        assert_eq!(status, r#"{"revision":1,"errors":[]}"#);
        assert_eq!(app.world().resource::<ActiveMap>().0.layout.half_x, 60_000);
        assert_eq!(
            app.world().resource::<ActiveMap>().0.layout.pillars.len(),
            3
        );
        // Everyone can still stand where they are, so the round continues.
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.arena.tick(), 1);
        assert_eq!(practice.arena.layout().half_x, 60_000);
        let player = practice.arena.fighters()[0].position;
        assert_ne!(player, practice.arena.layout().spawns(0)[0]);
        assert_ne!(count(&mut app), initial);
        let mut props = app
            .world_mut()
            .query_filtered::<&Name, (With<venue::VenueEntity>, With<WorldAssetRoot>)>();
        assert_eq!(props.iter(app.world()).count(), 3);
        // Two barrels share one loaded model.
        assert_eq!(app.world().resource::<props::PropModels>().len(), 2);
        // Sliding the player's starting room away leaves them inside the
        // stands, so the round restarts at the map's spawns.
        assert!(
            player.z > 42_000,
            "the player is still in the starting room"
        );
        value["rooms"][0]["offset"] = 20.into();
        *platform::MAP.lock().unwrap() = Some((1.5, value.to_string()));
        app.update();
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.arena.tick(), 0);
        assert_eq!(
            practice.arena.fighters()[0].position,
            practice.arena.layout().spawns(0)[0]
        );
        // An invalid edit is reported and leaves the current map in play.
        value["rooms"][0]["ceiling"] = 4.into();
        *platform::MAP.lock().unwrap() = Some((2.0, value.to_string()));
        app.update();
        let status = platform::STATUS.lock().unwrap().clone().unwrap();
        assert!(status.contains(r#""revision":2"#) && status.contains("three character heights"));
        assert_eq!(
            app.world().resource::<ActiveMap>().0.layout.pillars.len(),
            3
        );
        // The same revision is not re-applied every frame.
        *platform::STATUS.lock().unwrap() = None;
        app.update();
        assert!(platform::STATUS.lock().unwrap().is_none());
        *platform::MAP.lock().unwrap() = None;
    }

    #[test]
    fn every_team_size_spawns_both_teams_facing_each_other() {
        for size in 1..=3 {
            let practice = Practice::new(&arena_map::colosseum(), size);
            let fighters = practice.arena.fighters();
            assert_eq!(practice.facing, practice.facings[0]);
            for (actor, fighter) in fighters.iter().enumerate() {
                // Models look down their local −Z.
                let forward = Quat::from_rotation_y(practice.facings[actor]) * Vec3::NEG_Z;
                for (other, opponent) in fighters.iter().enumerate() {
                    if other % 2 != actor % 2 {
                        let toward = world(opponent.position) - world(fighter.position);
                        assert!(forward.dot(toward.normalize()) > 0.8, "{actor}->{other}");
                    }
                }
            }
        }
    }

    #[test]
    fn practice_plays_the_chosen_class_and_the_default_class_otherwise() {
        // The player (actor 0) plays the chosen class; everyone else, the
        // practice opponents included, the player default (ADR 0128, slice
        // 4.1).
        for size in 1..=3 {
            let practice = Practice::playing(
                &arena_map::colosseum(),
                size,
                Class::Nightblade,
                StatPoints::NONE,
            );
            let classes: Vec<Class> = practice.arena.fighters().iter().map(|f| f.class).collect();
            assert_eq!(classes[0], Class::Nightblade);
            assert!(
                classes[1..]
                    .iter()
                    .all(|&class| class == Class::PLAYER_DEFAULT)
            );
            assert_eq!(practice.player_class, Class::Nightblade);
        }
        // A class practice does not offer (a test fixture, the test class
        // kept for custom matches, or one in development) falls back to
        // the player default.
        let fixture = Practice::playing(
            &arena_map::colosseum(),
            1,
            Class::TestMelee,
            StatPoints::NONE,
        );
        assert_eq!(fixture.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
        assert!(
            Practice::default()
                .arena
                .fighters()
                .iter()
                .all(|f| f.class == Class::PLAYER_DEFAULT)
        );
        let test = Practice::playing(&arena_map::colosseum(), 1, Class::Test, StatPoints::NONE);
        assert_eq!(test.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
        assert!(test.arena.fighters().iter().all(|f| f.class != Class::Test));
        if let Some(unplayable) = Class::ALL
            .into_iter()
            .find(|&class| !arena_sim::spells::class_kit(class).playable)
        {
            let practice =
                Practice::playing(&arena_map::colosseum(), 1, unplayable, StatPoints::NONE);
            assert_eq!(practice.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
        }
        // A restart keeps the round's class.
        let mut practice = Practice::playing(
            &arena_map::colosseum(),
            1,
            Class::Gladiator,
            StatPoints::NONE,
        );
        let mut orbit = Orbit::default();
        restart(&mut practice, &mut orbit, &arena_map::colosseum(), 2);
        assert_eq!(practice.arena.fighters()[0].class, Class::Gladiator);
        assert_eq!(practice.arena.fighters().len(), 4);
    }

    #[test]
    fn practice_plays_the_chosen_stat_points_at_once_and_keeps_them() {
        let stats = StatPoints {
            cast_speed: 20,
            crit: 4,
            defense: 6,
            ruin: 0,
        };
        let map = arena_map::colosseum();
        let seats = |practice: &Practice| -> Vec<StatPoints> {
            practice.arena.fighters().iter().map(|f| f.stats).collect()
        };
        // Until the page names a build, the default one; the opponents have
        // no points.
        let mut practice = Practice::default();
        assert_eq!(
            seats(&practice),
            [StatPoints::default_build(), StatPoints::NONE]
        );
        // Mid-round, without restarting it.
        practice.arena.advance(&[ActorInput::default(); 2]);
        let tick = practice.arena.tick();
        practice.set_player_stats(stats);
        assert_eq!(practice.arena.tick(), tick);
        assert_eq!(seats(&practice), [stats, StatPoints::NONE]);
        // One over the budget changes nothing.
        practice.set_player_stats(StatPoints {
            cast_speed: u8::MAX,
            ..StatPoints::NONE
        });
        assert_eq!(practice.player_stats, stats);
        assert_eq!(seats(&practice)[0], stats);
        // A restart, another class or size included, keeps them.
        practice.player_class = Class::Nightblade;
        restart(&mut practice, &mut Orbit::default(), &map, 2);
        assert_eq!(practice.arena.fighters()[0].class, Class::Nightblade);
        assert_eq!(seats(&practice)[0], stats);
        assert!(seats(&practice)[1..].iter().all(|&s| s == StatPoints::NONE));
    }

    #[test]
    fn the_practice_stats_fields_are_four_whole_numbers_within_the_budget() {
        let fields =
            |a: f64, b: f64, c: f64| practice_stats_fields([Some(a), Some(b), Some(c), Some(4.0)]);
        assert_eq!(
            fields(1.0, 2.0, 3.0),
            Some(StatPoints {
                cast_speed: 1,
                crit: 2,
                defense: 3,
                ruin: 4
            })
        );
        assert_eq!(
            practice_stats_fields([Some(0.0); 4]),
            Some(StatPoints::NONE)
        );
        // An older shell sends none; a page without a choice sends -1.
        assert_eq!(practice_stats_fields([None; 4]), None);
        assert_eq!(
            practice_stats_fields([Some(1.0), Some(1.0), Some(1.0), None]),
            None
        );
        for (a, b, c) in [
            (-1.0, -1.0, -1.0),
            (1.5, 0.0, 0.0),
            (f64::NAN, 0.0, 0.0),
            (256.0, 0.0, 0.0),
            (255.0, 255.0, 255.0),
        ] {
            assert_eq!(fields(a, b, c), None);
        }
    }

    /// The GCD sweep and the cast time the page shows are the player's own
    /// with its stat points (ADR 0168).
    #[test]
    fn the_page_shows_the_gcd_and_cast_time_of_the_players_stat_points() {
        let spell = SpellId::named("rift_bolt");
        let shown = |stats: StatPoints| {
            let mut practice = Practice::new(&arena_map::colosseum(), 1);
            practice.set_player_stats(stats);
            let mut json = String::from("{");
            write_spells_json(&mut json, &practice.arena, Some(1), 30.0);
            json.push('}');
            let page: serde_json::Value = serde_json::from_str(&json).unwrap();
            let cast = page[spell.key()]["castTime"].as_f64().unwrap();
            let mut player = practice.arena.fighters()[0].clone();
            player.gcd_remaining = 1;
            let (_, gcd) = effective_cooldown(&player, spell, 0, true, false);
            (cast, gcd)
        };
        let base = f64::from(spell.spell().cast_ticks);
        let (cast, gcd) = shown(StatPoints::NONE);
        assert!((cast - base / 30.0).abs() < 0.006, "{cast}");
        assert_eq!(gcd, calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE, 100));

        let points = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
        let fast = StatPoints {
            cast_speed: points,
            ..StatPoints::NONE
        };
        let rules = arena_sim::data::CombatData::embedded().rules();
        let speed = f64::from(1000 + fast.cast_speed_permille(rules)) / 1000.0;
        let (hasted, hasted_gcd) = shown(fast);
        let expected = (base / speed).ceil() / 30.0;
        assert!((hasted - expected).abs() < 0.006, "{hasted} for {expected}");
        assert!(hasted < cast && hasted_gcd < gcd);
    }

    #[test]
    fn the_practice_class_field_is_a_class_index_plus_one() {
        let gladiator = f64::from(Class::Gladiator.index()) + 1.0;
        assert_eq!(
            practice_class_field(Some(gladiator)),
            Some(Class::Gladiator)
        );
        let last = Class::ALL.len() as f64;
        assert_eq!(
            practice_class_field(Some(last)),
            Some(Class::ALL[Class::ALL.len() - 1])
        );
        for value in [
            None,
            Some(0.0),
            Some(-1.0),
            Some(1.5),
            Some(last + 1.0),
            Some(f64::NAN),
        ] {
            assert_eq!(practice_class_field(value), None, "{value:?}");
        }
    }

    #[test]
    fn queued_jump_drains_once_and_presentation_uses_rule_height() {
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.movement = Vec2::new(0.0, -1.0);
            practice.jump = true;
        }
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert!(!practice.jump);
        let fighter = practice.arena.fighters()[0].clone();
        assert_eq!(fighter.height, arena_sim::arena::JUMP_SPEED);
        assert_eq!(fighter_world(&fighter).y, fighter.height as f32 / 1000.0);
        assert_eq!(practice.previous[0].y, 0.0);
        app.world_mut().resource_mut::<Practice>().movement = Vec2::ZERO;
        app.world_mut().run_schedule(FixedUpdate);
        let practice = app.world().resource::<Practice>();
        assert_eq!(
            practice.arena.fighters()[0].position.z,
            fighter.position.z - arena_sim::arena::MOVE_PER_TICK
        );
        assert!(practice.previous[0].y > 0.0);
    }

    #[test]
    fn frame_selection_supports_self_without_authorizing_self_damage() {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        update_selection(
            &mut practice,
            &Input {
                select_player: true,
                ..default()
            },
        );
        assert_eq!(practice.selected, Some(0));
        assert_eq!(
            practice.arena.can_attack(0, 0),
            Err(arena_sim::arena::Rejection::InvalidTarget)
        );
        let before = practice.arena.fighters().to_vec();
        assert!(matches!(
            practice.arena.step(&[ArenaCommand::Attack {
                actor: 0,
                target: 0
            }])[0],
            ArenaEvent::Rejected {
                actor: 0,
                reason: arena_sim::arena::Rejection::InvalidTarget
            }
        ));
        assert_eq!(practice.arena.fighters(), before);
        update_selection(
            &mut practice,
            &Input {
                select: true,
                ..default()
            },
        );
        assert_eq!(practice.selected, Some(1));
        update_selection(
            &mut practice,
            &Input {
                select: true,
                select_player: true,
                clear: true,
                ..default()
            },
        );
        assert_eq!(practice.selected, None);
    }

    #[test]
    fn pulse_presentation_metadata_matches_the_practice_rules() {
        let health = arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT);
        // 20 Pulses fell a fighter since the user cut Pulse to 1,500
        // (2026-12-13; 4 at 7,500).
        assert_eq!(health.div_ceil(attack_damage()), 20);
        assert_eq!(attack_range() / 1000, 6);
        assert_eq!(attack_cooldown() as f64 / TICKS_PER_SECOND as f64, 1.0);
    }

    #[test]
    fn releasing_free_look_preserves_walking_heading_and_view() {
        let mut practice = Practice {
            facing: 0.7,
            ..default()
        };
        let mut orbit = Orbit {
            yaw: -1.2,
            ..default()
        };
        let input = Input {
            z: -1.0,
            ..default()
        };
        update_movement(&mut practice, &orbit, &input);
        let movement = practice.movement;
        orbit.yaw = -2.0;
        update_movement(&mut practice, &orbit, &input);
        for _ in 0..3 {
            update_movement(&mut practice, &orbit, &input);
            assert_eq!(practice.facing, 0.7);
            assert_eq!(practice.movement, movement);
            assert_eq!(orbit.yaw, -2.0);
        }
    }

    #[test]
    fn movement_after_camera_orbit_and_stopping_uses_character_heading() {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let orbit = Orbit {
            yaw: 1.0,
            ..default()
        };
        let mut input = Input {
            z: -1.0,
            ..default()
        };
        update_movement(&mut practice, &orbit, &input);
        input.z = 0.0;
        update_movement(&mut practice, &orbit, &input);
        assert_eq!(practice.movement, Vec2::ZERO);
        assert_eq!(practice.facing, 0.0);
        input.z = -1.0;
        update_movement(&mut practice, &orbit, &input);
        assert_eq!(practice.facing, 0.0);
        assert_eq!(practice.movement, Vec2::new(0.0, -1.0));
    }

    #[test]
    fn steering_turns_character_and_subsequent_movement() {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let orbit = Orbit {
            yaw: 1.0,
            ..default()
        };
        let mut input = Input {
            z: -1.0,
            ..default()
        };
        update_movement(&mut practice, &orbit, &input);
        input.steer = true;
        update_movement(&mut practice, &orbit, &input);
        assert_eq!(practice.facing, orbit.yaw);
        input.steer = false;
        update_movement(&mut practice, &orbit, &input);
        assert!((practice.facing - orbit.yaw).abs() < 0.0001);
    }

    #[test]
    fn wasd_strafes_and_backs_up_without_turning_at_any_heading() {
        for facing in [0.0, 0.7, -2.0] {
            for (x, z) in [
                (-1.0, 0.0),
                (1.0, 0.0),
                (0.0, -1.0),
                (0.0, 1.0),
                (1.0, -1.0),
            ] {
                let mut practice = Practice {
                    facing,
                    ..default()
                };
                let orbit = Orbit {
                    yaw: 2.5,
                    ..default()
                };
                let input = Input { x, z, ..default() };
                let expected =
                    Quat::from_rotation_y(facing) * Vec3::new(x, 0.0, z).clamp_length_max(1.0);
                for _ in 0..3 {
                    update_movement(&mut practice, &orbit, &input);
                    assert_eq!(practice.facing, facing);
                    assert_eq!(practice.movement, Vec2::new(expected.x, expected.z));
                    assert!(practice.movement.length() <= 1.0001);
                }
            }
        }
    }

    #[test]
    fn spectator_free_camera_clamps_inside_venue_bounds() {
        let map = arena_map::colosseum();
        let mut cam = SpectatorCamera::default();
        let reach = map.venue.stands_depth();
        let limit_x = (map.layout.half_x as f32 / 1000.0) + reach;
        let limit_z = (map.layout.half_z as f32 / 1000.0) + reach;
        let max_y = (map.venue.outer_wall_height - 1.5).max(12.0);
        // Extreme horizontal + vertical flight stays safely inside the colosseum stands.
        cam.fly(1.0, -1.0, true, 0.0, 100.0, &map);
        assert!(cam.position.x.abs() <= limit_x + 1e-4);
        assert!(cam.position.z.abs() <= limit_z + 1e-4);
        assert!(cam.position.y >= 1.0 && cam.position.y <= max_y + 1e-4);

        cam.fly(-1.0, 1.0, false, 5000.0, 100.0, &map);
        assert!(cam.position.x.abs() <= limit_x + 1e-4);
        assert!(cam.position.z.abs() <= limit_z + 1e-4);
        assert!(cam.position.y >= 1.0 && cam.position.y <= max_y + 1e-4);
    }

    /// A 2v2 practice (actors 0 and 2 the player's side) with enemy 3
    /// moved close (in range) in front of the player and enemy 1 left far away.
    fn rites_practice() -> Practice {
        let mut practice = Practice::new(&arena_map::colosseum(), 2);
        let mut fighters = practice.arena.fighters().to_vec();
        let (player, far) = (fighters[0].position, fighters[1].position);
        fighters[3].position = Position {
            x: player.x + (far.x - player.x) / 20,
            z: player.z + (far.z - player.z) / 20,
        };
        practice.arena =
            Arena::restore(practice.arena.layout().clone(), 1, fighters, None).unwrap();
        practice.selected = Some(1);
        practice
    }

    fn cast_once(practice: Practice, spell: &str, named: Option<usize>) -> App {
        let mut app = App::new();
        app.insert_resource(practice)
            .init_resource::<Net>()
            .add_systems(FixedUpdate, simulate);
        let mut input = Input {
            cast: Some(SpellId::named(spell)),
            cast_target: named,
            ..default()
        };
        update_aim(
            &mut app.world_mut().resource_mut::<Practice>(),
            &mut input,
            |_| None,
            None,
        );
        app.world_mut().run_schedule(FixedUpdate);
        app
    }

    #[test]
    fn input_field_26_names_an_actor_or_nothing() {
        assert_eq!(cast_target_field(Some(3.0)), Some(3));
        assert_eq!(cast_target_field(Some(0.0)), Some(0));
        // Older shells, none, and nonsense: the selection.
        assert_eq!(cast_target_field(None), None);
        assert_eq!(cast_target_field(Some(-1.0)), None);
        assert_eq!(cast_target_field(Some(1.5)), None);
        assert_eq!(cast_target_field(Some(f64::NAN)), None);
        assert_eq!(cast_target_field(Some(MAX_ACTORS as f64)), None);
    }

    #[test]
    fn a_named_cast_goes_at_its_unit_but_self_bond_and_ground_spells_aim_as_usual() {
        let practice = rites_practice();
        let arena = &practice.arena;
        let named =
            |spell: &str, actor| resolve_explicit_target(arena, SpellId::named(spell), actor);
        assert_eq!(named(PULSE, 3), Some(3));
        assert_eq!(named("mend", 2), Some(2));
        // A friendly spell at an enemy is sent as named: the rules refuse it.
        assert_eq!(named("mend", 1), Some(1));
        assert_eq!(named("quicken", 1), Some(0));
        assert_eq!(named("test_ground_blast", 1), None);
    }

    #[test]
    fn a_named_enemy_spell_overrides_the_selection_and_keeps_it() {
        let app = cast_once(rites_practice(), "rift_bolt", Some(3));
        let practice = app.world().resource::<Practice>();
        let cast = practice.arena.fighters()[0].active_cast.expect("casting");
        assert_eq!(cast.target, Some(3));
        assert_eq!(practice.selected, Some(1));
        assert_eq!(practice.cast_target, None, "drained with the cast");
        // A unit that is not there: the rules refuse the cast, nothing breaks.
        let app = cast_once(rites_practice(), PULSE, Some(MAX_ACTORS - 1));
        let practice = app.world().resource::<Practice>();
        assert_eq!(practice.arena.fighters()[0].active_cast, None);
        assert_eq!(practice.selected, Some(1));
    }

    #[test]
    fn a_named_friendly_spell_overrides_the_selection_and_a_plain_one_aims_as_before() {
        let app = cast_once(rites_practice(), "mend", Some(2));
        let practice = app.world().resource::<Practice>();
        assert_eq!(
            practice.arena.fighters()[0]
                .active_cast
                .map(|cast| cast.target),
            Some(Some(2))
        );
        assert_eq!(practice.selected, Some(1));
        // No field 26 (an older shell): an enemy selected, mend goes to
        // the player as it always has.
        let app = cast_once(rites_practice(), "mend", None);
        let practice = app.world().resource::<Practice>();
        assert_eq!(
            practice.arena.fighters()[0]
                .active_cast
                .map(|cast| cast.target),
            Some(Some(0))
        );
        assert_eq!(practice.selected, Some(1));
    }

    #[test]
    fn the_attack_input_and_a_ground_spell_never_take_the_named_unit() {
        let mut practice = rites_practice();
        let mut input = Input {
            attack: true,
            cast_target: Some(3),
            ..default()
        };
        update_aim(&mut practice, &mut input, |_| None, None);
        assert_eq!(practice.cast_target, None);
        let mut practice = ground_practice();
        let blast = SpellId::named("test_ground_blast");
        let mut input = Input {
            cast: Some(blast),
            cast_target: Some(1),
            ..default()
        };
        update_aim(&mut practice, &mut input, |_| None, None);
        assert_eq!(practice.aim.spell(), Some(blast));
        assert_eq!((practice.cast, practice.cast_target), (None, None));
    }

    #[test]
    fn the_snapshot_says_whether_the_player_is_in_combat() {
        let head = |practice: &Practice| {
            let mut json = String::new();
            write_player_head_json(&mut json, &practice.arena, practice.frames);
            json
        };
        let practice = rites_practice();
        assert!(head(&practice).contains(r#""inCombat":false,"#));
        let app = cast_once(practice, PULSE, Some(3));
        let practice = app.world().resource::<Practice>();
        assert!(practice.arena.fighters()[3].health < practice.arena.fighters()[3].max_health());
        assert!(head(practice).contains(r#""inCombat":true,"#));
    }

    #[test]
    fn every_unit_says_whether_it_is_in_combat_unless_it_is_hidden() {
        let states = |practice: &Practice| {
            (0..4)
                .map(|actor| combat_state_json(practice, actor))
                .collect::<Vec<_>>()
        };
        assert_eq!(states(&rites_practice()), ["false"; 4]);
        // The player strikes the far enemy (actor 3): both fight, their
        // teammates do not.
        let mut app = cast_once(rites_practice(), PULSE, Some(3));
        let mut practice = app.world_mut().resource_mut::<Practice>();
        assert_eq!(states(&practice), ["true", "false", "false", "true"]);
        // Hidden in stealth (ADR 0112), it says nothing, fighting or not.
        practice.hidden = vec![false, true, false, true];
        assert!(practice.arena.fighters()[3].tempo.in_combat());
        assert_eq!(states(&practice), ["true", "null", "false", "null"]);
        // Nor does an actor there is not.
        assert_eq!(combat_state_json(&practice, 99), "null");
    }
}
#[cfg(not(target_arch = "wasm32"))]
mod platform {
    /// The glows to try on natively: `ARENA_GLOW=<id>[,<id>]` (the VFX
    /// lab's `--glow` sets them itself).
    pub fn glow_request() -> Option<String> {
        std::env::var("ARENA_GLOW")
            .ok()
            .filter(|text| !text.is_empty())
    }
    /// The armor to wear natively: `ARENA_GEAR=gladiator[,-<slot>][,@<fighter>]`
    /// (`worn_gear::Wearing`).
    pub fn gear_request() -> Option<String> {
        std::env::var("ARENA_GEAR")
            .ok()
            .filter(|text| !text.is_empty())
    }
    /// Numbers from an environment variable, as the browser shell's
    /// callbacks would supply them: `"4,1,1,0"`, or `"3=80,29=700"` to set
    /// single positions. Offscreen stills use these to compare settings.
    fn overrides<const N: usize>(variable: &str) -> [Option<f64>; N] {
        let mut values = [None; N];
        let text = std::env::var(variable).unwrap_or_default();
        for (position, entry) in text.split(',').enumerate() {
            let (index, value) = match entry.split_once('=') {
                Some((index, value)) => (index.trim().parse().ok(), value),
                None => (Some(position), entry),
            };
            if let (Some(index), Ok(value)) = (index, value.trim().parse())
                && index < N
            {
                values[index] = Some(value);
            }
        }
        values
    }
    pub fn read_lighting() -> super::lighting::Settings {
        let mut settings = super::lighting::Settings::from_values(overrides::<
            { super::lighting::VALUE_COUNT },
        >("ARENA_LIGHTING"));
        if let Some(exposure) = *HUB_EXPOSURE.lock().unwrap() {
            settings.hub_exposure = exposure;
        }
        settings
    }
    /// The hub's exposure a still tries in place of the preset's.
    pub static HUB_EXPOSURE: std::sync::Mutex<Option<f32>> = std::sync::Mutex::new(None);
    pub fn read_sheathed() -> bool {
        false
    }
    pub fn read_graphics() -> super::graphics::Settings {
        // With nothing set, the same defaults as an older browser shell with
        // no callback.
        super::graphics::Settings::from_values(overrides::<{ super::graphics::VALUE_COUNT }>(
            "ARENA_GRAPHICS",
        ))
    }
    /// Full unless `ARENA_GRAPHICS` sets its position (`7=0` for none).
    pub fn read_camera_shake() -> f32 {
        const AT: usize = super::graphics::VALUE_COUNT;
        super::camera_shake::strength(overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT])
    }
    /// The default unless `ARENA_GRAPHICS` sets its position (`8=75`).
    pub fn read_field_of_view() -> Option<f64> {
        const AT: usize = super::graphics::VALUE_COUNT + 1;
        overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT]
    }
    /// Full unless `ARENA_GRAPHICS` says otherwise (`9=0` for reduced).
    pub fn read_weather() -> super::graphics::Weather {
        const AT: usize = super::graphics::Weather::AT;
        super::graphics::Weather::from_value(overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT])
    }
    pub fn read_hover() -> Option<bevy::prelude::Vec2> {
        None
    }
    pub fn character_model() -> Option<String> {
        // The VFX lab's kits, or a prepared character for an offscreen
        // still (`still::run`).
        if APPEARANCE.lock().unwrap().is_some() {
            return Some(super::appearance::KITS_MODEL.to_owned());
        }
        std::env::var("ARENA_CHARACTER").ok()
    }
    /// The fighters' looks, set by the native VFX lab: there is no page to
    /// resolve them.
    pub static APPEARANCE: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);
    pub fn read_appearance() -> Option<(f64, String)> {
        APPEARANCE.lock().unwrap().clone()
    }
    pub fn read_preview() -> super::appearance::Preview {
        PREVIEW.lock().unwrap().unwrap_or_default()
    }
    pub static PREVIEW: std::sync::Mutex<Option<super::appearance::Preview>> =
        std::sync::Mutex::new(None);
    pub fn read_input() -> super::Input {
        super::Input::default()
    }
    pub fn publish(_: &str) {}
    /// There is no admin panel natively; `ARENA_PROVING` opens the Proving
    /// Ground there, for offscreen stills.
    pub fn read_admin() -> Option<String> {
        static ASKED: std::sync::Once = std::sync::Once::new();
        let mut asked = None;
        ASKED.call_once(|| asked = std::env::var("ARENA_PROVING").ok());
        asked
    }
    pub fn admin_state(_: &str) {}
    pub fn interact_unit(_: &str) {}
    pub fn interact_station(_: &str) {}
    /// The VFX lab is opened natively through `vfx_lab::native::run`,
    /// whose picker is the keyboard and the window's title.
    pub fn lab_request() -> Option<String> {
        None
    }
    pub fn lab_picker(_: &str) {}
    pub fn lab_pick() -> Option<usize> {
        None
    }
    pub fn lab_show(_: usize) {}
    /// Tests stand in for the browser's socket through these: the feed's
    /// frames are consumed when read.
    /// Held by each test that feeds the network: they share one feed.
    #[cfg(test)]
    pub static NETWORK_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    pub static NETWORK: std::sync::Mutex<Option<super::network::Feed>> =
        std::sync::Mutex::new(None);
    pub static SENT: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());
    pub static NETWORK_STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    pub static NETWORK_APPEARANCES: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    pub static NETWORK_HANDLES: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    pub static NETWORK_TAGS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    pub static NETWORK_COSMETICS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    pub fn read_network() -> Option<super::network::Feed> {
        NETWORK
            .lock()
            .unwrap()
            .as_mut()
            .map(|feed| super::network::Feed {
                generation: feed.generation,
                frames: std::mem::take(&mut feed.frames),
            })
    }
    pub fn send_network(frame: &[u8]) {
        SENT.lock().unwrap().push(frame.to_vec());
    }
    pub fn network_status(json: &str) {
        *NETWORK_STATUS.lock().unwrap() = Some(json.to_owned());
    }
    pub fn network_appearances(json: &str) {
        *NETWORK_APPEARANCES.lock().unwrap() = Some(json.to_owned());
    }
    pub fn network_handles(json: &str) {
        *NETWORK_HANDLES.lock().unwrap() = Some(json.to_owned());
    }
    pub fn network_cosmetics(json: &str) {
        *NETWORK_COSMETICS.lock().unwrap() = Some(json.to_owned());
    }
    pub fn network_tags(json: &str) {
        *NETWORK_TAGS.lock().unwrap() = Some(json.to_owned());
    }
    pub fn read_map() -> Option<(f64, String)> {
        MAP.lock().unwrap().clone()
    }
    /// Natively there is no launcher: the arena shows from the start.
    pub fn wants_arena() -> bool {
        true
    }
    pub fn map_status(json: &str) {
        *STATUS.lock().unwrap() = Some(json.to_owned());
    }
    /// Tests stand in for the browser editor through these. Systems run on
    /// worker threads, so these are process-wide rather than thread-local.
    pub static MAP: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);
    pub static STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
}
