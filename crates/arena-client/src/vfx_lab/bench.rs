//! Times what the spell effects cost a frame (`cargo run -p arena-proclab
//! -- --vfx-lab sundering-lance --bench`): a 3v3 of Riftcallers standing
//! still, one of them casting Sundering Lance, then all six casting
//! Sundering Lance, Rift Bolt and Fold Shut over and over with no
//! cooldowns, all on the same beat, which no match can reach. That last
//! fight plays again with the lights, the warps or every effect left
//! undrawn, so each one's share is the difference. The looks drawn on the
//! body are timed on their own, borne by one and by all six; `ARENA_BENCH`
//! names the scenes to time (`"no effects,six slagskins"`), all without it.
//!
//! Frames run one at a time, each waiting for the graphics card to finish,
//! on a steady 60 Hz clock: a frame's time is the rules and the client's
//! systems (`main`) and the renderer's CPU work (`render`). The card's own
//! time comes from timestamps written between its passes ([`Mark`]). It also
//! reports the texture data each loading frame sent to the card.
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use arena_sim::arena::{ActiveCastState, Arena, Position};
use arena_sim::auras::{Aura, Auras};
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use arena_sim::spells::SpellId;
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::{
    Core3d, Core3dSystems,
    core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
    upscaling::upscaling,
};
use bevy::log::LogPlugin;
use bevy::pbr::main_transmissive_pass_3d;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Buffer, BufferDescriptor, BufferUsages, MapMode, PollType, TextureFormat, WgpuFeatures,
};
use bevy::render::renderer::{RenderAdapterInfo, RenderContext, RenderDevice, RenderQueue};
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use wgpu::{QuerySet, QuerySetDescriptor, QueryType};

use super::Lab;
use crate::appearance::KitInstance;
use crate::spell_vfx::fx::{FxBatch, FxLight, WarpBatch};
use crate::{Orbit, Practice};

/// Fighters in the round: three a side.
pub(super) const FIGHTERS: usize = 6;
/// The spells, each cast as the one before is released.
const ROTATION: [&str; 3] = ["sundering_lance", "riftcaller_rift_bolt", "fold_shut"];
/// The clock: 60 frames a second.
const STEP: Duration = Duration::from_micros(16_667);
/// Rotations played before timing starts, and those timed. Each plays the
/// same frames, so a frame counts as the middle one of its times: other
/// work on the card lands on one of them at most.
const WARM_UP: u32 = 1;
const TIMED: u32 = 3;
/// Real seconds the fighters' kits and the arena may take to load.
const PATIENCE: Duration = Duration::from_secs(300);

/// Who casts, and what of their effects is drawn.
#[derive(Clone, Copy, Debug)]
struct Scene {
    name: &'static str,
    casters: usize,
    spells: usize,
    lights: bool,
    warps: bool,
    sprites: bool,
    /// How many bear the aura of a look drawn on the body, and whose: laid as
    /// a rotation starts and borne until just before it ends, so its start,
    /// its hold and its end are all timed.
    worn: usize,
    skin: &'static str,
    /// Which of its effects lays that aura.
    effect: u8,
    /// How many Ghouls run at the enemy and claw it.
    units: usize,
    /// How many raise a wall of bone 8 m wide as a rotation starts; it has
    /// fallen by the end of it. `Some(0)`: the same round without one.
    walls: Option<usize>,
}

const fn scene(name: &'static str, casters: usize, spells: usize) -> Scene {
    Scene {
        name,
        casters,
        spells,
        lights: true,
        warps: true,
        sprites: true,
        worn: 0,
        skin: "slagskin",
        effect: 0,
        units: 0,
        walls: None,
    }
}

const SCENES: [Scene; 17] = [
    scene("no effects", 0, 0),
    Scene {
        worn: 1,
        ..scene("one slagskin", 0, 0)
    },
    Scene {
        worn: FIGHTERS,
        ..scene("six slagskins", 0, 0)
    },
    Scene {
        worn: FIGHTERS,
        sprites: false,
        ..scene("six skins alone", 0, 0)
    },
    Scene {
        worn: FIGHTERS,
        skin: "coagulant_skin",
        sprites: false,
        ..scene("six coagulant", 0, 0)
    },
    Scene {
        worn: FIGHTERS,
        skin: "long_shadow",
        ..scene("six long shadows", 0, 0)
    },
    Scene {
        worn: FIGHTERS,
        skin: "slagburn",
        ..scene("six slagburns", 0, 0)
    },
    Scene {
        units: FIGHTERS,
        ..scene("six ghouls", 0, 0)
    },
    Scene {
        walls: Some(0),
        ..scene("no walls", 0, 0)
    },
    Scene {
        walls: Some(2),
        ..scene("two walls", 0, 0)
    },
    Scene {
        walls: Some(FIGHTERS),
        ..scene("six walls", 0, 0)
    },
    scene("one lance", 1, 1),
    scene("all six", FIGHTERS, 3),
    Scene {
        lights: false,
        ..scene("all six, no lights", FIGHTERS, 3)
    },
    Scene {
        warps: false,
        ..scene("all six, no warps", FIGHTERS, 3)
    },
    Scene {
        sprites: false,
        ..scene("all six, no sprites", FIGHTERS, 3)
    },
    Scene {
        lights: false,
        warps: false,
        sprites: false,
        ..scene("all six, none drawn", FIGHTERS, 3)
    },
];

/// Where the card notes the time, in the order it draws a frame.
#[derive(Clone, Copy, Debug)]
enum Mark {
    Start,
    /// Solid things: what the effects' lights fall on.
    Opaque,
    /// The warps, with the copy of the scene made for them.
    Warps,
    /// The effects' sprites, particles and shapes.
    Sprites,
    /// Bloom and tone mapping.
    End,
}
const MARKS: usize = 5;

/// The marks' timestamps, read back as each frame ends.
#[derive(Resource)]
struct Stamps {
    set: QuerySet,
    resolved: Buffer,
    read: Buffer,
}

impl FromWorld for Stamps {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let buffer = |usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some("effect benchmark"),
                size: MARKS as u64 * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            resolved: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            read: buffer(BufferUsages::COPY_DST | BufferUsages::MAP_READ),
            set: device.wgpu_device().create_query_set(&QuerySetDescriptor {
                label: Some("effect benchmark"),
                ty: QueryType::Timestamp,
                count: MARKS as u32,
            }),
        }
    }
}

fn mark<const AT: usize>(stamps: Res<Stamps>, mut context: RenderContext) {
    let encoder = context.command_encoder();
    encoder.write_timestamp(&stamps.set, AT as u32);
    if AT + 1 == MARKS {
        encoder.resolve_query_set(&stamps.set, 0..MARKS as u32, &stamps.resolved, 0);
        encoder.copy_buffer_to_buffer(&stamps.resolved, 0, &stamps.read, 0, MARKS as u64 * 8);
    }
}

/// One frame's times in milliseconds, and what its effects drew.
#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    main: f32,
    render: f32,
    /// The card's, up to each mark from the one before (0 at the first).
    gpu: [f32; MARKS],
    particles: usize,
    lights: usize,
    warped: bool,
}

/// What the render world measures, read by the main one.
#[derive(Resource, Clone, Default)]
struct Timings(Arc<Mutex<Measured>>);

#[derive(Default)]
struct Measured {
    began: Option<Instant>,
    render: f32,
    gpu: [f32; MARKS],
    /// Texture bytes each loading frame sent, and how long it took.
    loading: Vec<(u64, f32)>,
}

impl Timings {
    fn get(&self) -> std::sync::MutexGuard<'_, Measured> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Resource)]
struct Bench {
    target: Handle<Image>,
    size: UVec2,
    began: Instant,
    main_began: Instant,
    /// The place in [`SCENES`]; `None` while loading.
    playing: Option<usize>,
    /// The rules' ticks and the frames since the scene was seated.
    ticks: u32,
    samples: Vec<Vec<Sample>>,
}

impl Bench {
    fn scene(&self) -> Scene {
        self.playing
            .map_or(SCENES[0], |playing| SCENES[playing.min(SCENES.len() - 1)])
    }
}

/// The next scene to time from the place `from` on: every one, or those
/// `ARENA_BENCH` names, with commas between. Past the last when none is left.
fn next_scene(from: usize) -> usize {
    let only = std::env::var("ARENA_BENCH").unwrap_or_default();
    let named = |scene: &Scene| only.is_empty() || only.split(',').any(|name| name == scene.name);
    (from..SCENES.len())
        .find(|&at| named(&SCENES[at]))
        .unwrap_or(SCENES.len())
}

/// The rules' ticks a whole rotation lasts.
fn rotation() -> u32 {
    ROTATION.iter().map(|key| cast_ticks(key)).sum()
}

fn cast_ticks(key: &str) -> u32 {
    SpellId::named(key).definition().cast_ticks.max(2)
}

pub(super) fn run(mut app: App, assets: AssetPlugin, size: UVec2) -> AppExit {
    let folder = assets.file_path.clone();
    crate::build(
        &mut app,
        &folder,
        DefaultPlugins
            .set(assets)
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            // wgpu's GL backend reports the sky's cube maps every frame.
            .set(LogPlugin {
                filter: "warn,wgpu_hal=off".into(),
                ..default()
            })
            .set(bevy::render::RenderPlugin {
                synchronous_pipeline_compilation: true,
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    features: WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
                        | WgpuFeatures::TIMESTAMP_QUERY
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS,
                    ..default()
                })),
                ..default()
            })
            .build()
            .disable::<WinitPlugin>()
            // A browser has one thread for both, so one runs after the other.
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>(),
    );
    let target = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            size.x,
            size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    let timings = Timings::default();
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(timings.clone())
        .insert_resource(Bench {
            target,
            size,
            began: Instant::now(),
            main_began: Instant::now(),
            playing: None,
            ticks: 0,
            samples: vec![Vec::new(); SCENES.len()],
        })
        .add_systems(First, |mut bench: ResMut<Bench>| {
            bench.main_began = Instant::now();
        })
        .add_systems(FixedUpdate, cast.before(crate::practice::simulate))
        .add_systems(Update, retarget)
        .add_systems(
            PostUpdate,
            undraw
                .after(crate::spell_vfx::draw)
                .after(crate::spell_vfx::fx::light)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(Last, step);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(timings).add_systems(
            Render,
            (
                (|timings: Res<Timings>| timings.get().began = Some(Instant::now()))
                    .before(RenderSystems::PrepareAssets)
                    .after(RenderSystems::ExtractCommands),
                finish.after(RenderSystems::Cleanup),
            ),
        );
        render.add_systems(
            Core3d,
            (
                mark::<{ Mark::Start as usize }>.before(main_opaque_pass_3d),
                mark::<{ Mark::Opaque as usize }>
                    .after(main_opaque_pass_3d)
                    .before(main_transmissive_pass_3d),
                mark::<{ Mark::Warps as usize }>
                    .after(main_transmissive_pass_3d)
                    .before(main_transparent_pass_3d),
                mark::<{ Mark::Sprites as usize }>
                    .after(main_transparent_pass_3d)
                    .before(Core3dSystems::PostProcess),
                mark::<{ Mark::End as usize }>.after(upscaling),
            ),
        );
    }
    // Once the renderer has its device.
    app.finish();
    app.cleanup();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.init_resource::<Stamps>();
    }
    app.run()
}

/// Waits for the card, which a browser never does, so that its time is this
/// frame's own.
fn finish(
    timings: Res<Timings>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    stamps: Res<Stamps>,
    uploads: Res<crate::loading::FrameUploads>,
) {
    let drawn = Instant::now();
    stamps.read.slice(..).map_async(MapMode::Read, |_| {});
    if let Err(problem) = device.poll(PollType::wait_indefinitely()) {
        error!("the card did not finish: {problem}");
        return;
    }
    let mut at = [0u64; MARKS];
    if let Ok(view) = stamps.read.slice(..).get_mapped_range() {
        for (at, bytes) in at.iter_mut().zip(view.as_chunks::<8>().0) {
            *at = u64::from_le_bytes(*bytes);
        }
    }
    stamps.read.unmap();
    let ms = |from: Instant, to: Instant| to.duration_since(from).as_secs_f32() * 1000.0;
    let mut timings = timings.get();
    let began = timings.began.unwrap_or(drawn);
    timings.render = ms(began, drawn);
    for i in 1..MARKS {
        let ticks = at[i].saturating_sub(at[i - 1]) as f32;
        timings.gpu[i] = ticks * queue.get_timestamp_period() / 1e6;
    }
    timings
        .loading
        .push((uploads.texture_bytes, ms(began, Instant::now())));
}

#[derive(Component)]
struct Offscreen;

fn retarget(
    mut commands: Commands,
    bench: Res<Bench>,
    cameras: Query<Entity, (With<Camera3d>, Without<Offscreen>)>,
) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert((Offscreen, RenderTarget::Image(bench.target.clone().into())));
    }
}

/// Three a side, 9 m apart, the player in the middle of the near side, with
/// the Ghouls of `scene`; Necromancers where walls are raised, which only
/// they know.
fn seat(practice: &mut Practice, orbit: &mut Orbit, map: &arena_map::MapFile, scene: Scene) {
    let units = scene.units;
    let class = if scene.walls.is_some() {
        Class::Necromancer
    } else {
        Class::Riftcaller
    };
    let mut fresh = Practice::seated(map, vec![class; FIGHTERS]);
    let mut fighters = fresh.arena.fighters().to_vec();
    for (i, fighter) in fighters.iter_mut().enumerate() {
        let side = if i % 2 == 0 { 1 } else { -1 };
        fighter.position = Position {
            x: [0, 2_600, -2_600][i / 2],
            z: side * 4_500,
        };
        fighter.motion = None;
    }
    // Their own lifetime outlasts the scene.
    let raised = super::horde::raise(&fighters, Class::TestMelee, units);
    fighters.extend(raised.into_iter().map(|mut one| {
        if let Some(unit) = one.unit.as_mut() {
            unit.expires = unit.born + u64::from(unit.kind.unit().lifetime_ticks);
        }
        one
    }));
    let facings = crate::spawn_facings(&fighters);
    for (fighter, facing) in fighters.iter_mut().zip(&facings) {
        fighter.facing = crate::binary_angle(*facing);
    }
    let Some(mut arena) = Arena::restore(fresh.arena.layout().clone(), 0, fighters, None) else {
        error!("the benchmark could not place its round");
        return;
    };
    arena.set_auto_attacks(units > 0);
    fresh.arena = arena;
    fresh.facing = facings[0];
    fresh.facings = facings;
    fresh.previous = crate::fighter_positions(&fresh.arena);
    fresh.selected = Some(1);
    fresh.player_class = class;
    *practice = fresh;
    *orbit = Orbit {
        yaw: practice.facing + 0.2,
        ..default()
    };
}

/// Before each tick: every caster begins the next spell as the last one
/// ends, at the enemy across from it, whatever its cooldowns and health.
fn cast(mut practice: ResMut<Practice>, mut bench: ResMut<Bench>) {
    if bench.playing.is_none() {
        return;
    }
    let scene = bench.scene();
    let mut at = bench.ticks % rotation();
    let started = at == 0;
    // Its ending lasts 1.2 s.
    let burns = at + arena_sim::TICKS_PER_SECOND as u32 * 5 / 4 < rotation();
    bench.ticks += 1;
    let now = practice.arena.tick();
    let mut begins = None;
    for key in ROTATION {
        if at == 0 {
            begins = Some(key);
            break;
        }
        let Some(left) = at.checked_sub(cast_ticks(key)) else {
            break;
        };
        at = left;
    }
    let begins = begins.filter(|key| ROTATION[..scene.spells].contains(key));
    let mut fighters = practice.arena.fighters().to_vec();
    for (i, fighter) in fighters.iter_mut().enumerate() {
        // Low enough for Fold Shut while it is cast, and never struck down.
        let casting = fighter
            .active_cast
            .map_or(begins, |cast| Some(cast.spell.key()));
        if i >= FIGHTERS {
            if fighter.health > 0 {
                fighter.health = fighter.max_health();
            }
            continue;
        }
        fighter.health = fighter.max_health();
        if casting == Some(ROTATION[2]) {
            fighter.health = fighter.health * 29 / 100;
        }
        let class = CombatData::embedded().class_of(fighter.class);
        let pools = class.map_or(&[][..], |class| &class.resources);
        for (value, pool) in fighter.resources.as_mut_slice().iter_mut().zip(pools) {
            // Below what lights Brimming, whose aura is none of these.
            *value = pool.max.min(79);
        }
        fighter.cooldowns.fill(0);
        fighter.gcd_remaining = 0;
        fighter.ledger = default();
        if scene.walls.is_some_and(|walls| i < walls) && started {
            let spell = SpellId::named("ossuary");
            let solid_at = now + u64::from(arena_sim::walls::rule_of(spell).unwrap().rise_ticks);
            fighter.wall = Some(arena_sim::walls::Wall {
                spell,
                centre: Position {
                    x: [-4_500, 4_500][i % 2],
                    z: [0, -7_000, -11_000][i / 2],
                },
                aim: 0,
                half_length: 4_000,
                solid_at,
                ends_at: now + u64::from(rotation()) - 38,
                health: [6_000, 3_000][i / 2 % 2],
            });
        }
        if scene.worn > 0 {
            let aura = Aura {
                spell: SpellId::named(scene.skin),
                effect: scene.effect,
                caster: i,
                remaining_ticks: 100,
                amount: 0,
            };
            let borne = if burns && i < scene.worn {
                &[aura][..]
            } else {
                &[]
            };
            fighter.auras = Auras::from_list(borne).unwrap_or_default();
        }
        if i < scene.casters
            && let Some(key) = begins
        {
            fighter.active_cast = Some(ActiveCastState {
                spell: SpellId::named(key),
                target: Some(i ^ 1),
                point: None,
                remaining_ticks: cast_ticks(key),
                total_ticks: cast_ticks(key),
            });
        }
    }
    let tick = practice.arena.tick();
    if !practice.arena.restore_in_place(tick, &fighters, None) {
        error!("the benchmark's round was refused");
    }
    if started {
        for i in 0..scene.worn {
            crate::spell_vfx::on_applied(&mut practice, i, i, SpellId::named(scene.skin), Some(0));
        }
    }
}

/// Hides what the scene leaves out, after the effects have done all their
/// work on the CPU.
#[allow(clippy::type_complexity)]
fn undraw(
    bench: Res<Bench>,
    mut parts: Query<
        (&mut Visibility, Has<FxLight>, Has<WarpBatch>),
        Or<(With<FxLight>, With<WarpBatch>, With<FxBatch>)>,
    >,
) {
    let scene = bench.scene();
    for (mut visibility, light, warp) in &mut parts {
        let drawn = if light {
            scene.lights
        } else if warp {
            scene.warps
        } else {
            scene.sprites
        };
        if !drawn {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step(
    mut bench: ResMut<Bench>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    lab: Option<ResMut<Lab>>,
    map: Res<crate::ActiveMap>,
    (startup, layers): (
        Res<crate::startup::State>,
        Res<crate::spell_vfx::fx::Layers>,
    ),
    kits: Query<&KitInstance>,
    warps: Query<&Visibility, With<WarpBatch>>,
    timings: Res<Timings>,
    adapter: Res<RenderAdapterInfo>,
    mut exit: MessageWriter<AppExit>,
) {
    // Its round is this benchmark's: the lab never seats one over it.
    if let Some(mut lab) = lab {
        lab.hold = true;
        lab.clock = 1.0;
        lab.cast_sent = true;
    }
    let main = bench.main_began.elapsed().as_secs_f32() * 1000.0;
    let Some(playing) = bench.playing else {
        if practice.arena.fighters().len() != FIGHTERS {
            seat(&mut practice, &mut orbit, &map.0, SCENES[0]);
        }
        let dressed = kits.iter().filter(|kit| kit.applied.is_some()).count();
        if !startup.watching() && dressed >= FIGHTERS && layers.whole() {
            println!(
                "drawing {}x{} on {} ({}, {:?})",
                bench.size.x, bench.size.y, adapter.name, adapter.driver_info, adapter.backend
            );
            report_loading(&timings.get().loading);
            let first = next_scene(0);
            let scene = SCENES.get(first).copied().unwrap_or(SCENES[0]);
            seat(&mut practice, &mut orbit, &map.0, scene);
            bench.playing = Some(first);
            bench.ticks = 0;
        } else if bench.began.elapsed() > PATIENCE {
            error!("gave up loading: {dressed} dressed; {}", startup.json());
            exit.write(AppExit::error());
        }
        return;
    };
    if bench.ticks > WARM_UP * rotation() {
        // The render times are the last frame's: this one is not drawn yet.
        let (render, gpu) = {
            let timings = timings.get();
            (timings.render, timings.gpu)
        };
        let sample = Sample {
            main,
            render,
            gpu,
            particles: practice.vfx.fx.particle_count(),
            lights: practice.vfx.fx.lights().len(),
            warped: warps.iter().any(|v| *v != Visibility::Hidden),
        };
        bench.samples[playing].push(sample);
    }
    if bench.ticks >= (WARM_UP + TIMED) * rotation() {
        let next = next_scene(playing + 1);
        let scene = SCENES.get(next).copied().unwrap_or(SCENES[0]);
        seat(&mut practice, &mut orbit, &map.0, scene);
        bench.ticks = 0;
        bench.playing = Some(next);
        if next == SCENES.len() {
            report(&bench);
            exit.write(AppExit::Success);
        }
    }
}

/// The frames that sent the most texture data while everything loaded.
fn report_loading(frames: &[(u64, f32)]) {
    let mib = |bytes: u64| bytes as f64 / f64::from(1 << 20);
    let total: u64 = frames.iter().map(|(bytes, _)| bytes).sum();
    let mut sorted = frames.to_vec();
    sorted.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
    println!(
        "loading: {:.0} MiB of textures over {} frames",
        mib(total),
        frames.iter().filter(|(bytes, _)| *bytes > 0).count()
    );
    for (bytes, ms) in sorted.iter().take(8) {
        println!("  {:7.1} MiB in one frame of {ms:.1} ms", mib(*bytes));
    }
}

/// Each frame of the rotation's time by `of`: the middle one of its plays.
fn middles(samples: &[Sample], of: fn(&Sample) -> f32) -> Vec<f32> {
    let frames = samples.len() / TIMED as usize;
    (0..frames)
        .map(|frame| {
            let plays = samples.iter().skip(frame).step_by(frames);
            let mut plays: Vec<f32> = plays.take(TIMED as usize).map(of).collect();
            plays.sort_by(f32::total_cmp);
            plays[plays.len() / 2]
        })
        .collect()
}

/// A column of the report: its name and the time it shows.
type Column = (&'static str, fn(&Sample) -> f32);

fn report(bench: &Bench) {
    let columns: [Column; 7] = [
        ("main", |s| s.main),
        ("render", |s| s.render),
        ("card, all", |s| s.gpu.iter().sum()),
        ("solid, lit", |s| s.gpu[Mark::Opaque as usize]),
        ("warps", |s| s.gpu[Mark::Warps as usize]),
        ("sprites", |s| s.gpu[Mark::Sprites as usize]),
        ("bloom, tone", |s| s.gpu[Mark::End as usize]),
    ];
    print!("{:<21}", "ms: mean/95%/worst");
    for (name, _) in columns {
        print!(" {name:>15}");
    }
    println!("  drawn at most");
    let timed = SCENES.iter().zip(&bench.samples);
    for (scene, samples) in timed.filter(|(_, samples)| !samples.is_empty()) {
        print!("{:<21}", scene.name);
        let count = samples.len().max(1);
        for (_, of) in columns {
            let mut all = middles(samples, of);
            all.sort_by(f32::total_cmp);
            let mean = all.iter().sum::<f32>() / all.len().max(1) as f32;
            let at = |of_100: usize| {
                let last = all.len().saturating_sub(1);
                all.get(last * of_100 / 100).copied().unwrap_or_default()
            };
            let cell = format!("{mean:.2}/{:.2}/{:.2}", at(95), at(100));
            print!(" {cell:>15}");
        }
        println!(
            "  {} particles, {} lights, warps in {}% of {} frames",
            samples.iter().map(|s| s.particles).max().unwrap_or(0),
            samples.iter().map(|s| s.lights).max().unwrap_or(0),
            100 * samples.iter().filter(|s| s.warped).count() / count,
            samples.len(),
        );
    }
}
