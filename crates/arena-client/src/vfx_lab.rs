//! The VFX lab (ADR 0130): loops one spell look, or every look of a
//! class, on a caster and its target in a practice round, so a look can be
//! judged and tuned in the real client. Open it with `?vfxlab=<class or
//! look id>` on the web build, or natively with `cargo run -p
//! arena-proclab -- --vfx-lab <id> --window` (which also reloads
//! assets/data/visuals.toml and the effect textures when they change on
//! disk, or the file `ARENA_VISUALS` names). `--out sheet.png` takes frames
//! of every look offscreen into a contact sheet instead, and `--film DIR` draws one whole loop of a look
//! frame by frame, with a strip of its moments ([`film`]). The native lab's
//! fighters wear the real character kits ([`kits`]) and its camera is the
//! game's own by default.
//!
//! Every loop seats a fresh round: the caster (actor 0) of the look's
//! class 9 m (or [`Staging::apart_mm`]) from an enemy at a quarter of its health (so an execute
//! lands), an ally beside it for spells on a friend, full resources, and
//! for a class that opens anchors, one of its own beside the enemy (a
//! Riftcaller's Tear). The cast goes through the practice round's own
//! inputs, so the look plays from the real events. `]` and `[` step
//! through the looks, Space holds the current one.
use arena_sim::anchors::{Anchor, AnchorKind};
use arena_sim::area::{Centre, Shape};
use arena_sim::arena::{Arena, Position};
use arena_sim::auras::{Aura, Auras};
use arena_sim::classes::Class;
use arena_sim::data::{CombatData, PassiveEffectData};
use arena_sim::spells::{SpellEffect, SpellId, SpellTarget, SpellType};
use bevy::prelude::*;

use crate::spell_vfx::{fx_data, registry::Registry};
use crate::{ActiveMap, Orbit, Practice};

#[cfg(not(target_arch = "wasm32"))]
mod bench;
#[cfg(not(target_arch = "wasm32"))]
mod film;
#[cfg(not(target_arch = "wasm32"))]
mod kits;

/// What the lab was asked to show: a class id or a look id.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct LabRequest(pub String);

/// One look the lab loops: the spell it plays on and that spell's class.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub look: String,
    pub spell: SpellId,
    pub class: Class,
    /// Seconds a loop lasts: the cast and what follows it.
    pub period: f32,
    /// Of those, the seconds after the cast is released ([`after`]).
    pub after: f32,
}

/// The lab's state while it runs.
#[derive(Resource, Clone, Debug)]
pub(crate) struct Lab {
    pub entries: Vec<Entry>,
    pub index: usize,
    /// Seconds into the current loop; below 0 before the first.
    pub clock: f32,
    pub cast_sent: bool,
    pub hold: bool,
    /// Loops completed, over every look.
    pub loops: u32,
}

/// Seconds after a loop's seating that its cast is sent.
pub(crate) const CAST_AT: f32 = 0.5;
/// Seconds each loop runs after the cast is released: at least three after
/// the slowest projectile lands, for a long aftermath.
const AFTER: f32 = 4.0;
/// Seconds a loop runs on once a look with an ending has ended.
const AFTER_END: f32 = 1.5;

/// Seconds `spell`'s loop runs after its release: [`AFTER`], or for a look
/// with an ending (ADR 0132) long enough to see it.
fn after(spell: SpellId) -> f32 {
    let look = Registry::embedded().look(spell);
    let ends = |burst: &fx_data::Burst| !burst.emit.is_empty();
    if !look
        .fx
        .as_ref()
        .is_some_and(|fx| ends(&fx.aura_end) || ends(&fx.ground_end))
    {
        return AFTER;
    }
    let rules = spell.spell();
    let auras = rules
        .leaves()
        .into_iter()
        .filter_map(SpellEffect::aura_duration);
    let zone = rules
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| zone.duration_ticks);
    let lasts = auras.chain(zone).max().unwrap_or(0);
    AFTER.max(lasts as f32 / arena_sim::TICKS_PER_SECOND as f32 + AFTER_END)
}

/// Where the lab stands its fighters and its camera.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Staging {
    /// Millimetres between the caster and its target.
    pub apart_mm: i32,
    pub view: View,
}

impl Default for Staging {
    fn default() -> Self {
        Self {
            apart_mm: 9_000,
            view: View::Game,
        }
    }
}

/// Which camera the lab looks through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The game's own boom at its default distance and pitch.
    #[default]
    Game,
    /// Low over the caster's shoulder, both fighters in view.
    Close,
    /// A few metres from the struck unit.
    Impact,
}

impl Lab {
    /// The looks `what` names: every look of class `what` (its abilities',
    /// passives that name one included), or the spells drawn in look
    /// `what`. `None` when it names neither.
    pub(crate) fn resolve(what: &str) -> Option<Self> {
        let data = CombatData::embedded();
        let mut entries = Vec::new();
        for class in data.classes() {
            let Some(kind) = Class::from_id(&class.id) else {
                continue;
            };
            let whole = class.id == what;
            for ability in &class.abilities {
                let Some(look) = ability.vfx_id.as_deref() else {
                    continue;
                };
                if !(whole || look == what) {
                    continue;
                }
                let Some(spell) = SpellId::from_key(&ability.id) else {
                    continue;
                };
                if entries.iter().any(|e: &Entry| e.look == look) {
                    continue;
                }
                entries.push(Entry {
                    look: look.to_owned(),
                    spell,
                    class: kind,
                    period: CAST_AT + ability.cast_time_ms as f32 / 1000.0 + after(spell),
                    after: after(spell),
                });
            }
            if !entries.is_empty() && whole {
                break;
            }
        }
        (!entries.is_empty()).then_some(Self {
            entries,
            index: 0,
            clock: -1.0,
            cast_sent: false,
            hold: false,
            loops: 0,
        })
    }

    pub(crate) fn current(&self) -> &Entry {
        &self.entries[self.index]
    }

    /// Moves `by` looks on (wrapping) and starts its loop.
    pub(crate) fn step(&mut self, by: isize) {
        let len = self.entries.len() as isize;
        self.index = (self.index as isize + by).rem_euclid(len) as usize;
        self.clock = -1.0;
    }
}

/// Runs the lab in the client it is added to.
pub struct LabPlugin;

impl Plugin for LabPlugin {
    fn build(&self, app: &mut App) {
        let Some(request) = app.world().get_resource::<LabRequest>().cloned() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        reload::begin();
        let Some(lab) = Lab::resolve(&request.0) else {
            error!("the VFX lab knows no class or look `{}`", request.0);
            return;
        };
        info!(
            "VFX lab: {} looks ({})",
            lab.entries.len(),
            lab.entries
                .iter()
                .map(|e| e.look.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        crate::platform::lab_picker(
            &lab.entries
                .iter()
                .map(|e| e.look.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        );
        // The plain rules tick (a match would pace it to its server).
        app.insert_resource(lab)
            .init_resource::<Staging>()
            .insert_resource(Time::<Fixed>::from_seconds(
                1.0 / arena_sim::TICKS_PER_SECOND as f64,
            ))
            .add_systems(Update, (keys, drive).chain())
            .add_systems(
                PostUpdate,
                frame_view.before(bevy::transform::TransformSystems::Propagate),
            );
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(Update, reload::watch);
    }
}

/// The picker on the page chooses a look; `]` and `[` step through them,
/// Space holds the current one.
fn keys(keys: Option<Res<ButtonInput<KeyCode>>>, mut lab: ResMut<Lab>) {
    if let Some(index) = crate::platform::lab_pick()
        && index < lab.entries.len()
    {
        lab.index = index;
        lab.clock = -1.0;
    }
    let Some(keys) = keys else {
        return;
    };
    if keys.just_pressed(KeyCode::BracketRight) {
        lab.step(1);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        lab.step(-1);
    }
    if keys.just_pressed(KeyCode::Space) {
        lab.hold = !lab.hold;
    }
}

/// Seats each loop and sends its cast.
#[allow(clippy::too_many_arguments)]
fn drive(
    mut lab: ResMut<Lab>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    map: Res<ActiveMap>,
    staging: Res<Staging>,
    startup: Res<crate::startup::State>,
    time: Res<Time>,
    mut windows: Query<&mut Window>,
) {
    if !startup.ready() {
        return;
    }
    if lab.clock < 0.0 || lab.clock >= lab.current().period {
        if lab.clock >= 0.0 {
            lab.loops += 1;
            if !lab.hold {
                lab.step(1);
            }
        }
        let entry = lab.current().clone();
        seat(&mut practice, &mut orbit, &map.0, &entry, staging.apart_mm);
        crate::platform::lab_show(lab.index);
        for mut window in &mut windows {
            let title = format!(
                "VFX lab: {} ({} of {}){}",
                entry.look,
                lab.index + 1,
                lab.entries.len(),
                if lab.hold { ", held" } else { "" }
            );
            if window.title != title {
                window.title = title;
            }
        }
        lab.clock = 0.0;
        lab.cast_sent = false;
        return;
    }
    lab.clock += time.delta_secs();
    if !lab.cast_sent && lab.clock >= CAST_AT {
        lab.cast_sent = true;
        let entry = lab.current().clone();
        cast(&mut practice, &entry);
    }
}

/// A fresh round for `entry`: the caster, its enemy and an ally placed
/// for the look, with full resources.
pub(crate) fn seat(
    practice: &mut Practice,
    orbit: &mut Orbit,
    map: &arena_map::MapFile,
    entry: &Entry,
    apart_mm: i32,
) {
    let classes = vec![
        entry.class,
        Class::PLAYER_DEFAULT,
        Class::PLAYER_DEFAULT,
        Class::PLAYER_DEFAULT,
    ];
    let mut fresh = Practice::seated(map, classes);
    let mut fighters = fresh.arena.fighters().to_vec();
    let half = apart_mm / 2;
    // An area round the caster reaches its enemy, or it hits nobody and
    // draws nothing (Repulse Seam).
    let enemy_z = match reach_round_caster(entry.spell) {
        Some(reach) => half - (reach * 2 / 3).max(1_500) as i32,
        None => -half,
    };
    let places = [
        Position { x: 0, z: half },
        Position { x: 0, z: enemy_z },
        Position {
            x: 2_200,
            z: half - 1_200,
        },
        // The second enemy waits well out of the way.
        Position {
            x: -14_000,
            z: -14_000,
        },
    ];
    for (fighter, place) in fighters.iter_mut().zip(places) {
        fighter.position = place;
        fighter.motion = None;
    }
    // Full resources, but below any threshold that would light another
    // look in every loop (Brimming) unless that look is the one shown;
    // and the enemy low enough for an execute.
    let data = CombatData::embedded();
    if let Some(class) = data.class_of(entry.class) {
        for (value, resource) in fighters[0]
            .resources
            .as_mut_slice()
            .iter_mut()
            .zip(&class.resources)
        {
            let below = class
                .passives
                .iter()
                .flat_map(|passive| &passive.effects)
                .filter_map(|effect| match effect {
                    PassiveEffectData::Threshold {
                        resource: of,
                        at_least,
                        ability,
                    } if *of == resource.id && ability != entry.spell.key() => Some(*at_least),
                    _ => None,
                })
                .min();
            *value = below.map_or(resource.max, |at| resource.max.min(at.saturating_sub(1)));
        }
    }
    fighters[1].health = fighters[1].max_health() / 4;
    // A heal finds its caster wounded, and a purge a Magic buff to take (a
    // Warp Mantle the enemy laid on itself), or neither would show.
    let spell = entry.spell.spell();
    let effects = spell.leaves();
    if effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Heal { .. }))
    {
        fighters[0].health = fighters[0].max_health() / 2;
    }
    if effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Purge { .. }))
        && let Some(mantle) = SpellId::from_key("warp_mantle")
        && let Some(auras) = Auras::from_list(&[Aura {
            spell: mantle,
            effect: 0,
            caster: 1,
            remaining_ticks: 100,
            amount: 0,
        }])
    {
        fighters[1].auras = auras;
    }
    // A spell that uses an anchor finds one of the caster's own beside the
    // enemy; the others are shown without its glow next to theirs.
    if entry.spell.definition().anchor.is_some()
        && let Some(tear) = AnchorKind::named("tear")
    {
        fighters[0].anchors = vec![Anchor {
            kind: tear,
            centre: Position {
                x: 3_000,
                z: -half + 1_000,
            },
            remaining_ticks: tear.kit().lifetime_ticks,
            flare: None,
        }];
    }
    let facings = crate::spawn_facings(&fighters);
    for (fighter, facing) in fighters.iter_mut().zip(&facings) {
        fighter.facing = crate::binary_angle(*facing);
    }
    match Arena::restore(fresh.arena.layout().clone(), 0, fighters, None) {
        Some(mut arena) => {
            arena.set_auto_attacks(false);
            fresh.arena = arena;
        }
        None => warn!("the VFX lab could not place its round"),
    }
    fresh.facing = facings[0];
    fresh.facings = facings;
    fresh.previous = crate::fighter_positions(&fresh.arena);
    fresh.selected = Some(1);
    fresh.player_class = entry.class;
    *practice = fresh;
    // The distance and pitch a round starts with, turned a little so the
    // caster does not stand in front of its target.
    // A far enemy is out of that view: it looks up at it, as players do.
    let start = Orbit::default();
    *orbit = Orbit {
        yaw: practice.facing + 0.2,
        pitch: if apart_mm > 13_000 { 0.42 } else { start.pitch },
        ..start
    };
}

/// Places the camera for the views that are not the game's own, over what
/// `present` chose this frame.
fn frame_view(
    staging: Res<Staging>,
    startup: Res<crate::startup::State>,
    practice: Res<Practice>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if staging.view == View::Game || startup.sweep().is_some() {
        return;
    }
    let [caster, target, ..] = practice.arena.fighters() else {
        return;
    };
    let placed = view(
        staging.view,
        crate::world(caster.position),
        crate::world(target.position),
    );
    for mut transform in &mut cameras {
        *transform = placed;
    }
}

/// The camera of `view` for fighters standing at `caster` and `target`.
fn view(view: View, caster: Vec3, target: Vec3) -> Transform {
    let ahead = (target - caster).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    match view {
        View::Game | View::Close => {
            let eye = caster - ahead * 3.2 + right * 2.5 + Vec3::Y * 1.9;
            let toward = Quat::from_rotation_y(0.35) * ahead - Vec3::Y * 0.09;
            Transform::from_translation(eye).looking_to(toward, Vec3::Y)
        }
        View::Impact => {
            let eye = target - ahead * 4.0 + right * 2.6 + Vec3::Y * 1.9;
            Transform::from_translation(eye).looking_at(target + Vec3::Y * 1.2, Vec3::Y)
        }
    }
}

/// How far an area centred on its caster reaches, if `spell` has one.
fn reach_round_caster(spell: SpellId) -> Option<u32> {
    match spell.definition().area?.shape {
        Shape::Circle {
            centre: Centre::Caster,
            radius,
        }
        | Shape::Cone { radius, .. } => Some(radius),
        Shape::Line { length, .. } => Some(length),
        _ => None,
    }
}

/// Sends `entry`'s cast through the practice round's own inputs.
fn cast(practice: &mut Practice, entry: &Entry) {
    // A passive's look shows from its state alone (Brimming).
    if entry.spell.spell().spell_type == SpellType::Passive {
        return;
    }
    match entry.spell.definition().target {
        SpellTarget::Ground => {
            let at = practice.arena.fighters()[1].position;
            practice.cast_at = Some((entry.spell, at));
        }
        SpellTarget::FriendlyNotSelf => {
            practice.selected = Some(2);
            practice.cast = Some(entry.spell);
        }
        SpellTarget::Friendly | SpellTarget::SelfTarget => {
            practice.selected = Some(0);
            practice.cast = Some(entry.spell);
        }
        SpellTarget::NoTarget => {}
        _ => {
            practice.selected = Some(1);
            practice.cast = Some(entry.spell);
        }
    }
}

/// Hot reload of the looks and the effect textures (native only).
#[cfg(not(target_arch = "wasm32"))]
mod reload {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use bevy::prelude::*;

    use crate::spell_vfx::registry::Registry;

    /// The source files the lab watches, and when each last changed.
    #[derive(Default)]
    pub(super) struct Watched {
        times: Vec<(PathBuf, Option<SystemTime>)>,
        next: f32,
    }

    /// The looks the lab reads: assets/data/visuals.toml, or the file
    /// `ARENA_VISUALS` names, to try looks without editing the shipped
    /// ones.
    fn visuals() -> PathBuf {
        std::env::var_os("ARENA_VISUALS").map_or_else(
            || {
                PathBuf::from(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../assets/data/visuals.toml"
                ))
            },
            PathBuf::from,
        )
    }

    /// Reads the looks as they are on disk now, over those built in, so a
    /// tuning edit needs no rebuild.
    pub(super) fn begin() {
        let path = visuals();
        if let Ok(text) = std::fs::read_to_string(&path) {
            replace(&path, &text);
        }
    }

    /// Makes `text` the registry; an invalid one is reported and ignored.
    fn replace(path: &std::path::Path, text: &str) -> bool {
        match Registry::parse(text, arena_sim::data::CombatData::embedded()) {
            Ok(registry) => {
                Registry::replace(registry);
                info!("VFX lab: looks from {}", path.display());
                true
            }
            Err(errors) => {
                error!(
                    "VFX lab: {} is invalid:\n{}",
                    path.display(),
                    errors.join("\n")
                );
                false
            }
        }
    }

    fn sources() -> [PathBuf; 3] {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        [
            visuals(),
            root.join("assets/vfx/effects.png"),
            root.join("assets/vfx/sheets.png"),
        ]
    }

    fn modified(path: &PathBuf) -> Option<SystemTime> {
        std::fs::metadata(path).and_then(|m| m.modified()).ok()
    }

    /// Twice a second: an edited visuals.toml replaces the registry (an
    /// invalid one is reported and ignored); an edited effects.png or
    /// sheets.png is copied where the client serves it from and reloaded.
    /// The files `[fx_assets]` names and their sizes are read once, as the
    /// lab starts.
    pub(super) fn watch(
        mut watched: Local<Watched>,
        time: Res<Time>,
        server: Res<AssetServer>,
        mut practice: ResMut<crate::Practice>,
    ) {
        watched.next -= time.delta_secs();
        if watched.next > 0.0 {
            return;
        }
        watched.next = 0.5;
        if watched.times.is_empty() {
            watched.times = sources()
                .into_iter()
                .map(|p| {
                    let t = modified(&p);
                    (p, t)
                })
                .collect();
            return;
        }
        for i in 0..watched.times.len() {
            let path = watched.times[i].0.clone();
            let now = modified(&path);
            if now == watched.times[i].1 {
                continue;
            }
            watched.times[i].1 = now;
            if path.extension().is_some_and(|e| e == "toml") {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if replace(&path, &text) {
                    // Effects in flight refer to the old emitters.
                    practice.vfx.fx.clear();
                }
            } else {
                let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                let served = format!(
                    "{}/../../web/public/assets/vfx/{name}",
                    env!("CARGO_MANIFEST_DIR")
                );
                if std::fs::copy(&path, &served).is_ok() {
                    server.reload(format!("vfx/{name}"));
                    info!("VFX lab: reloaded {}", path.display());
                }
            }
        }
    }
}

/// The lab run natively: in a window, or offscreen into a contact sheet or
/// a film.
#[cfg(not(target_arch = "wasm32"))]
pub mod native {
    use std::path::PathBuf;
    use std::time::Duration;

    use bevy::app::ScheduleRunnerPlugin;
    use bevy::asset::{AssetMetaCheck, RenderAssetUsages};
    use bevy::camera::RenderTarget;
    use bevy::image::Image;
    use bevy::prelude::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::ExitCondition;
    use bevy::winit::WinitPlugin;

    pub use super::film::Film;
    use super::{CAST_AT, Lab, LabRequest, bench, film, kits};
    pub use super::{Staging, View};

    /// How to run the lab natively.
    #[derive(Clone, Debug)]
    pub struct Run {
        /// A class id or a look id.
        pub what: String,
        /// The folder the web build serves as `assets/`.
        pub assets: String,
        /// Write a contact sheet here (with a `.txt` legend beside it)
        /// instead of opening a window.
        pub out: Option<PathBuf>,
        /// Film one loop of each look instead (see [`Film`]).
        pub film: Option<Film>,
        /// Time what the effects cost a frame instead (`bench`).
        pub bench: bool,
        /// Each frame of the sheet or the film, in pixels.
        pub size: UVec2,
        pub staging: Staging,
    }

    /// Seconds after the cast is released that each column of the sheet
    /// is taken; a timed cast adds a column partway through it.
    const AFTER_RELEASE: [f32; 5] = [0.08, 0.22, 0.45, 0.9, 1.8];

    pub fn run(run: Run) -> AppExit {
        let mut app = App::new();
        app.insert_resource(LabRequest(run.what.clone()))
            .insert_resource(run.staging);
        // The page is what picks a browser player's character kit.
        let fighters = match run.bench {
            true => bench::FIGHTERS,
            false => kits::LOOKS.len(),
        };
        match kits::roster(run.assets.as_ref(), fighters) {
            Ok(json) => *crate::platform::APPEARANCE.lock().unwrap() = Some((1.0, json)),
            Err(error) => {
                eprintln!(
                    "The VFX lab has no character kits ({error}).\n\
                     Prepare the assets first: ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh"
                );
                std::process::exit(1);
            }
        }
        let assets = AssetPlugin {
            file_path: run.assets.clone(),
            meta_check: AssetMetaCheck::Never,
            ..default()
        };
        if run.bench {
            return bench::run(app, assets, run.size);
        }
        if run.out.is_none() && run.film.is_none() {
            crate::build(
                &mut app,
                DefaultPlugins.set(assets).set(WindowPlugin {
                    primary_window: Some(Window {
                        title: format!("Pitborn VFX lab: {}", run.what),
                        resolution: (1600, 900).into(),
                        ..default()
                    }),
                    ..default()
                }),
            );
            return app.run();
        }
        crate::build(
            &mut app,
            DefaultPlugins
                .set(assets)
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(bevy::render::RenderPlugin {
                    // A frame never goes out without an effect whose
                    // pipeline is still compiling.
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .build()
                .disable::<WinitPlugin>(),
        );
        app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(1)));
        if let Some(film) = run.film {
            return film::run(app, film, run.size);
        }
        let Some(out) = run.out else {
            unreachable!("a window was opened above");
        };
        app
            // A steady clock, however long a frame takes to draw.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .insert_resource(Sheet {
                out,
                size: run.size,
                ..default()
            })
            .add_systems(Update, retarget)
            .add_systems(Last, capture)
            .run()
    }

    #[derive(Resource, Default)]
    struct Sheet {
        out: PathBuf,
        size: UVec2,
        target: Handle<Image>,
        /// Columns taken of the current loop, and the loop they belong to.
        taken: usize,
        loop_index: Option<(u32, usize)>,
        /// Each look's frames, RGBA8, in order.
        rows: Vec<(String, Vec<Option<Vec<u8>>>)>,
        pending: usize,
        done: bool,
        frames: u32,
    }

    #[derive(Component)]
    struct Offscreen;

    fn retarget(
        mut commands: Commands,
        mut sheet: ResMut<Sheet>,
        mut images: ResMut<Assets<Image>>,
        cameras: Query<Entity, (With<Camera3d>, Without<Offscreen>)>,
    ) {
        for camera in &cameras {
            if sheet.target == Handle::default() {
                sheet.target = images.add(Image::new_target_texture(
                    sheet.size.x,
                    sheet.size.y,
                    TextureFormat::Rgba8UnormSrgb,
                    None,
                ));
            }
            commands
                .entity(camera)
                .insert((Offscreen, RenderTarget::Image(sheet.target.clone().into())));
        }
    }

    /// The columns of `lab`'s current look: when, in loop seconds.
    fn columns(lab: &Lab) -> Vec<f32> {
        let entry = lab.current();
        let cast = entry.period - CAST_AT - entry.after;
        let release = CAST_AT + cast;
        let mut times = Vec::new();
        if cast > 0.0 {
            times.push(CAST_AT + cast * 0.7);
        } else {
            times.push(CAST_AT - 0.2);
        }
        times.extend(AFTER_RELEASE.iter().map(|t| release + t));
        times
    }

    fn capture(
        mut commands: Commands,
        mut sheet: ResMut<Sheet>,
        lab: Option<Res<Lab>>,
        mut exit: MessageWriter<AppExit>,
    ) {
        sheet.frames += 1;
        let Some(lab) = lab else {
            if sheet.frames > 600 {
                error!("the VFX lab never started");
                exit.write(AppExit::error());
            }
            return;
        };
        if sheet.done {
            if sheet.pending == 0 {
                write(&sheet);
                exit.write(AppExit::Success);
            }
            return;
        }
        if sheet.rows.is_empty() {
            sheet.rows = lab
                .entries
                .iter()
                .map(|e| (e.look.clone(), vec![None; AFTER_RELEASE.len() + 1]))
                .collect();
        }
        if lab.clock < 0.0 {
            return;
        }
        // Every look looped once: the sheet is complete.
        if lab.loops >= lab.entries.len() as u32 {
            sheet.done = true;
            return;
        }
        if sheet.loop_index != Some((lab.loops, lab.index)) {
            sheet.loop_index = Some((lab.loops, lab.index));
            sheet.taken = 0;
        }
        let times = columns(&lab);
        let Some(&when) = times.get(sheet.taken) else {
            return;
        };
        if lab.clock < when {
            return;
        }
        let (row, column) = (lab.index, sheet.taken);
        sheet.taken += 1;
        sheet.pending += 1;
        commands
            .spawn(Screenshot::image(sheet.target.clone()))
            .observe(
                move |captured: On<ScreenshotCaptured>, mut sheet: ResMut<Sheet>| {
                    sheet.pending -= 1;
                    let Ok(image) = captured.image.clone().try_into_dynamic() else {
                        error!("a lab frame could not be read");
                        return;
                    };
                    sheet.rows[row].1[column] = Some(image.to_rgba8().into_raw());
                },
            );
    }

    /// The sheet: one row a look, one column a moment; and its legend.
    fn write(sheet: &Sheet) {
        let (w, h) = (sheet.size.x as usize, sheet.size.y as usize);
        let columns = AFTER_RELEASE.len() + 1;
        let (width, height) = (w * columns, h * sheet.rows.len());
        let mut data = vec![0u8; width * height * 4];
        for (r, (_, frames)) in sheet.rows.iter().enumerate() {
            for (c, frame) in frames.iter().enumerate() {
                let Some(frame) = frame else { continue };
                if frame.len() < w * h * 4 {
                    continue;
                }
                for y in 0..h {
                    let from = &frame[y * w * 4..(y + 1) * w * 4];
                    let at = ((r * h + y) * width + c * w) * 4;
                    data[at..at + w * 4].copy_from_slice(from);
                }
            }
        }
        let image = Image::new(
            Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD,
        );
        match image.try_into_dynamic() {
            Ok(dynamic) => {
                if let Err(error) = dynamic.to_rgb8().save(&sheet.out) {
                    error!("could not write {}: {error}", sheet.out.display());
                } else {
                    info!("VFX lab sheet: {}", sheet.out.display());
                }
            }
            Err(error) => error!("could not make the sheet an image: {error:?}"),
        }
        let legend: String = sheet
            .rows
            .iter()
            .enumerate()
            .map(|(i, (look, _))| format!("row {}: {look}\n", i + 1))
            .collect();
        let columns = "columns: mid-cast (or before it), then 0.08, 0.22, 0.45, 0.9 and 1.8 s after release\n";
        let _ = std::fs::write(
            sheet.out.with_extension("txt"),
            format!("{columns}{legend}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_or_a_look_names_what_the_lab_loops() {
        let class = Lab::resolve("riftcaller").unwrap();
        assert_eq!(class.entries.len(), 23);
        assert!(class.entries.iter().all(|e| e.class == Class::Riftcaller));
        // A timed cast loops longer than an instant one.
        let period = |look: &str| {
            class
                .entries
                .iter()
                .find(|e| e.look == look)
                .unwrap()
                .period
        };
        assert!(period("sundering-lance") > period("unthread") + 1.5);
        // A look with an ending loops until it has been seen, from what its
        // rules last; every other look films as long as it always did.
        for entry in &class.entries {
            let lasts = match entry.look.as_str() {
                "interstice" => 4.0,
                "bent-haven" => 6.0,
                "warp-mantle" => 8.0,
                _ => AFTER - AFTER_END,
            };
            let look = &entry.look;
            assert_eq!(entry.after, AFTER.max(lasts + AFTER_END), "{look}");
        }
        let one = Lab::resolve("misplace").unwrap();
        assert_eq!(one.entries.len(), 1);
        assert!(Lab::resolve("no-such-look").is_none());
    }

    #[test]
    fn every_loop_seats_its_round_as_placed() {
        let map = arena_map::colosseum();
        for entry in Lab::resolve("riftcaller").unwrap().entries {
            let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
            let mut orbit = Orbit::default();
            seat(&mut practice, &mut orbit, &map, &entry, 9_000);
            let fighters = practice.arena.fighters();
            assert_eq!(fighters.len(), 4, "{}", entry.look);
            assert_eq!(fighters[0].class, Class::Riftcaller);
            let gap = fighters[0].position.z - fighters[1].position.z;
            if entry.look == "repulse-seam" {
                assert!(gap < 6_000, "{gap}");
            } else {
                assert_eq!(gap, 9_000);
            }
            // Brimming lights only in its own loop.
            let flux = fighters[0].resources.as_slice()[0];
            assert_eq!(
                flux >= 80,
                entry.look == "brimming",
                "{} {flux}",
                entry.look
            );
            // A Tear only for the spells that use one (and Sundering Lance
            // does not): its glow would sit beside their impact.
            let uses = entry.spell.definition().anchor.is_some();
            assert_eq!(
                fighters[0].anchors.len(),
                usize::from(uses),
                "{}",
                entry.look
            );
            match entry.look.as_str() {
                "seam-collapse" | "misplace" => assert!(uses),
                "sundering-lance" | "rift-bolt" => assert!(!uses),
                _ => {}
            }
            assert!(fighters[1].health < fighters[1].max_health() / 3);
            // A wound for the heal to close, and a buff for the purge.
            let wounded = fighters[0].health < fighters[0].max_health();
            assert_eq!(wounded, entry.look == "reknit", "{}", entry.look);
            let buffed = fighters[1].auras.iter().count() > 0;
            assert_eq!(buffed, entry.look == "pare-away", "{}", entry.look);
            assert_eq!(
                (orbit.distance, orbit.pitch),
                (Orbit::default().distance, Orbit::default().pitch)
            );
            // A far enemy is looked up at.
            seat(&mut practice, &mut orbit, &map, &entry, 20_000);
            assert!(orbit.pitch < Orbit::default().pitch);
        }
    }
}
