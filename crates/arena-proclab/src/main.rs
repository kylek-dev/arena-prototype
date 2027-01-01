//! Procedural environment lab: a town corner built by the client's scenery
//! generators (`arena_client::scenery`) with full texture sets and the
//! lighting the research used, and offscreen stills of the game itself.
//! Look-development tooling, not shipped; see
//! docs/research/procedural-environments.md and ADRs 0065 and 0066.
//!
//! ```sh
//! python3 scripts/proclab/fetch_textures.py           # once: textures and sky
//! cargo run -p arena-proclab -- --out shot.png        # render a still
//! cargo run -p arena-proclab -- --window              # fly around (WASD, drag)
//! ```
//!
//! Options: `--scene town|compare`, `--look scan|painted`, `--light flat|shadows|sky|full`,
//! `--cam wide|gate|house|wall|tower|compare`, `--seed N`, `--size WxH`.
//!
//! `--client arena|hub` takes the still from the game client instead (after
//! `./scripts/build-web.sh` has prepared `web/public/assets`), with
//! `--eye x,y,z,x,y,z` for a camera position and target. `--views LIST` takes
//! many in one run, which saves loading the game for each: a line a still,
//! `name ex,ey,ez,tx,ty,tz [stand x,z,degrees] [look FILE] [exposure EV]`,
//! into the folder `--out` (the last two try the hub in another light).
//! `--client drowned-cathedral`, or any map of `assets/data/maps.json`
//! (`--map` says the same), shows that map; `look` then names a scene file
//! in place of its `assets/arenas/<map>/scene.json`.
//!
//! `--vfx-lab <class or look id>` runs the client's VFX lab (ADR 0130): in a
//! window that reloads assets/data/visuals/ and assets/vfx/effects.png
//! as they change (`]`/`[` step through the looks, Space holds one), or
//! with `--out sheet.png` offscreen into a contact sheet, one row a look
//! (`--size` sets each frame, 640x360 by default).
//!
//! `--vfx-lab <id> --film DIR` films one whole loop instead: numbered PNG
//! frames at a steady clock, and `strip.png` with `strip.txt`, the cast,
//! the impact and the aftermath four frames across. `--fps 30`, `--size
//! 1280x720`, `--from S` and `--to S` (seconds of the loop; the cast is
//! sent at 0.5), `--strip 4` (frames a part). `scripts/vfx/film_to_mp4.sh
//! DIR` makes it a video. For the lab in any form: `--camera
//! game|close|impact`, `--distance 9` (metres to the enemy), `--foe` (an
//! enemy casts it, at the viewer's ally in the same place) and `--back 12`
//! (metres everyone stands further back, onto the sunlit floor); `--run`
//! keeps the viewer's own caster running in a ring; `--female` gives it the
//! female kit, `--undead` an undead one, `--hair N` its kit's Nth hair
//! style (0 none), and `--female-struck` the one its spell strikes (to see an
//! effect on her body); `--ally` aims a spell on a friend or self at the
//! ally; `--camera front|side|back|face` goes along with it, `--camera blade` frames its hands and weapons close, and `--camera
//! across` looks at it from before, as far off as the game's camera. `--stances`
//! shows no spell but how the class stands, draws, runs, jumps and strikes
//! with its weapons, on one timetable of 42 s (ADR 0143); `--fight` its weapon
//! swings at an enemy in reach, standing and then running round it;
//! `--horde N` N of its summoned units rising, attacking and going (ADR 0230);
//! `--go left` (or ahead, back, right, ahead-left, back-right) moves the
//! caster that way through the cast, facing its enemy, and `--jump` has it
//! jump just before (ADR 0163); for a spell that raises a wall,
//! `--wall-turn DEGREES` and `--wall-length METERS` place it, `--walls`
//! gives the enemy one too, `--plain` leaves it unhurt and `--camera
//! wall|wall-end|wall-behind` looks at it; `--hits` has the enemy strike it a few
//! times while its spell lasts;
//! `--infusions` every weapon infusion in turn, held and then swung (ADR
//! 0180), and `--ground pale|dark` lays pale or dark stone under it. The assets
//! come from `ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh`.
//!
//! `--vfx-lab <id> --bench` times a 3v3 full of spell effects instead
//! (1920x1080 by default), with `--female` all six in the female kit.
//!
//! `--gpu nvidia|amd|software` picks what draws an offscreen lab; see
//! [`gpu`].

mod gpu;
mod look;
mod scenes;

use std::f32::consts::PI;

use arena_client::vfx_lab::native::{Film, Ground, Staging, View};
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, GeneratedEnvironmentMapLight, Skybox,
};
use bevy::pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

use look::{Sky, Textures};

/// How much of the lighting is switched on, from the game's current setup
/// up to everything the lab uses.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Light {
    /// Flat ambient and two unshadowed directional lights, as the game does today.
    Flat,
    /// The same with shadow maps on the key light.
    Shadows,
    /// Sun with shadows, and ambient and reflections from the sky.
    Sky,
    /// Sky lighting plus ambient occlusion, haze, bloom and grading.
    Full,
}

#[derive(Resource, Clone)]
struct Options {
    scene: String,
    /// `scan` for the photographed textures, `painted` for their filtered variant.
    look: String,
    light: Light,
    camera: String,
    out: Option<String>,
    size: UVec2,
    seed: u32,
    /// `arena`, `hub` or a map's id: take the still from the game client itself.
    client: Option<String>,
    /// A camera position and target for a client still.
    view: Option<(Vec3, Vec3)>,
    /// A list of views to take in one client run, into the folder `--out`.
    views: Option<String>,
    /// A class or look id: run the client's VFX lab (ADR 0130).
    vfx_lab: Option<String>,
    /// Whether `--size` was given (the lab's frames default smaller).
    sized: bool,
    /// Film one loop of the lab's looks (`--film` and its options).
    film: Option<Film>,
    /// Time the effects instead (`--bench`).
    bench: bool,
    staging: Staging,
    gpu: Option<String>,
}

impl Options {
    fn parse() -> Self {
        let mut options = Self {
            scene: "town".into(),
            look: "scan".into(),
            light: Light::Full,
            camera: String::new(),
            out: Some("proclab.png".into()),
            size: UVec2::new(1600, 900),
            seed: 7,
            client: None,
            view: None,
            views: None,
            vfx_lab: None,
            sized: false,
            film: None,
            bench: false,
            staging: Staging::default(),
            gpu: None,
        };
        let mut film = Film {
            dir: default(),
            fps: 30.0,
            from: 0.0,
            to: None,
            strip: 4,
        };
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let mut value = || args.next().unwrap_or_default();
            match flag.as_str() {
                "--scene" => options.scene = value(),
                "--look" => options.look = value(),
                "--cam" => options.camera = value(),
                "--out" => options.out = Some(value()),
                "--window" => options.out = None,
                "--client" | "--map" => options.client = Some(value()),
                "--vfx-lab" => options.vfx_lab = Some(value()),
                "--film" => film.dir = value().into(),
                "--bench" => options.bench = true,
                "--back" => {
                    options.staging.back_mm =
                        (number(&flag, &value()).clamp(0.0, 20.0) * 1000.0) as i32;
                }
                "--foe" => options.staging.foe = true,
                "--run" => options.staging.run = true,
                "--jump" => options.staging.jump = true,
                "--go" => {
                    options.staging.go = Some(match value().as_str() {
                        "ahead" => Vec2::NEG_Y,
                        "back" => Vec2::Y,
                        "left" => Vec2::NEG_X,
                        "right" => Vec2::X,
                        "ahead-left" => Vec2::NEG_ONE,
                        "back-right" => Vec2::ONE,
                        other => usage(&format!(
                            "--go ahead|back|left|right|ahead-left|back-right, not `{other}`"
                        )),
                    });
                }
                "--stances" => options.staging.stances = true,
                "--horde" => {
                    options.staging.horde = number(&flag, &value()).clamp(1.0, 6.0) as usize;
                }
                "--fight" => options.staging.fight = true,
                "--infusions" => options.staging.infusions = true,
                "--ground" => {
                    options.staging.ground = match value().as_str() {
                        "pale" => Some(Ground::Pale),
                        "dark" => Some(Ground::Dark),
                        other => usage(&format!("--ground pale|dark, not `{other}`")),
                    }
                }
                "--female" => options.staging.female = true,
                "--undead" => options.staging.undead = true,
                "--hair" => options.staging.hair = Some(number(&flag, &value()) as usize),
                "--female-struck" => options.staging.female_struck = true,
                "--ally" => options.staging.ally = true,
                "--plain" => options.staging.plain = true,
                "--wall-turn" => options.staging.wall.turn = number(&flag, &value()),
                "--wall-length" => {
                    options.staging.wall.length_mm =
                        Some((number(&flag, &value()).clamp(3.0, 8.0) * 1000.0) as u32);
                }
                "--walls" => options.staging.wall.two = true,
                "--hits" => options.staging.hits = true,
                "--fps" => film.fps = number(&flag, &value()).clamp(1.0, 240.0),
                "--from" => film.from = number(&flag, &value()),
                "--to" => film.to = Some(number(&flag, &value())),
                "--strip" => film.strip = number(&flag, &value()).clamp(1.0, 16.0) as usize,
                "--distance" => {
                    options.staging.apart_mm =
                        (number(&flag, &value()).clamp(2.0, 30.0) * 1000.0) as i32;
                }
                "--camera" => {
                    options.staging.view = match value().as_str() {
                        "game" => View::Game,
                        "close" => View::Close,
                        "impact" => View::Impact,
                        "around" => View::Around,
                        "orbit" => View::Orbit,
                        "wall" => View::Wall,
                        "wall-end" => View::WallEnd,
                        "wall-behind" => View::WallBehind,
                        "orbit-caster" => View::OrbitCaster,
                        "orbit-ally" => View::OrbitAlly,
                        "front" => View::Front,
                        "side" => View::Side,
                        "back" => View::Back,
                        "face" => View::Face,
                        "blade" => View::Blade,
                        "across" => View::Across,
                        other => usage(&format!(
                            "--camera game|close|impact|around|orbit|orbit-caster|orbit-ally|front|side|back|face|blade|across|wall|wall-end|wall-behind, not `{other}`"
                        )),
                    }
                }
                "--gpu" => options.gpu = Some(value()),
                "--eye" => {
                    let numbers: Vec<f32> =
                        value().split(',').filter_map(|n| n.parse().ok()).collect();
                    if let [ex, ey, ez, tx, ty, tz] = numbers[..] {
                        options.view = Some((Vec3::new(ex, ey, ez), Vec3::new(tx, ty, tz)));
                    }
                }
                "--views" => options.views = Some(value()),
                "--seed" => options.seed = value().parse().unwrap_or(7),
                "--light" => {
                    options.light = match value().as_str() {
                        "flat" => Light::Flat,
                        "shadows" => Light::Shadows,
                        "sky" => Light::Sky,
                        _ => Light::Full,
                    }
                }
                "--size" => {
                    let text = value();
                    if let Some((w, h)) = text.split_once('x')
                        && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
                    {
                        options.size = UVec2::new(w, h);
                        options.sized = true;
                    }
                }
                other => eprintln!("unknown option {other}"),
            }
        }
        if !film.dir.as_os_str().is_empty() {
            options.film = Some(film);
        }
        if options.camera.is_empty() {
            options.camera = if options.scene == "compare" {
                "compare"
            } else {
                "wide"
            }
            .into();
        }
        options
    }
}

/// The number given to `flag`; a wrong one ends the run rather than
/// filming something else.
fn number(flag: &str, text: &str) -> f32 {
    match text.parse::<f32>() {
        Ok(value) if value.is_finite() => value,
        _ => usage(&format!("{flag} takes a number, not `{text}`")),
    }
}

fn usage(problem: &str) -> ! {
    eprintln!("{problem}");
    std::process::exit(2);
}

/// Still renders are drawn at twice the size and averaged down, which
/// antialiases geometry and texture detail alike.
const SUPERSAMPLE: u32 = 2;

#[derive(Resource, Default)]
struct Capture {
    target: Handle<Image>,
    settled: u32,
    taken: bool,
}

#[derive(Component)]
struct LabCamera;

fn main() -> AppExit {
    let options = Options::parse();
    if let Some(what) = &options.vfx_lab {
        let offscreen = options.bench
            || options.film.is_some()
            || options.out.as_ref().is_some_and(|out| out != "proclab.png");
        if let Some(code) = gpu::relaunch(options.gpu.as_deref(), offscreen) {
            std::process::exit(code);
        }
        // The client's VFX lab: a window that reloads the looks and the
        // effect textures as they change, or a contact sheet with `--out`.
        return arena_client::vfx_lab::native::run(arena_client::vfx_lab::native::Run {
            what: what.clone(),
            assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/public/assets").into(),
            out: options
                .out
                .clone()
                .filter(|out| out != "proclab.png")
                .map(Into::into),
            size: match (options.sized, &options.film) {
                (true, _) => options.size,
                (false, _) if options.bench => UVec2::new(1920, 1080),
                (false, Some(_)) => UVec2::new(1280, 720),
                (false, None) => UVec2::new(640, 360),
            },
            film: options.film.clone(),
            bench: options.bench,
            staging: options.staging,
        });
    }
    if let Some(scene) = &options.client {
        if let Some(code) = gpu::relaunch(options.gpu.as_deref(), true) {
            std::process::exit(code);
        }
        let map = arena_client::still::map_id(scene);
        if map.is_none() && scene != "arena" && scene != "hub" {
            usage(&format!("--client arena, hub or a map's id, not `{scene}`"));
        }
        let out = options.out.as_deref().unwrap_or("client.png");
        let views = match &options.views {
            Some(list) => std::fs::read_to_string(list)
                .map_err(|error| format!("{list}: {error}"))
                .and_then(|text| arena_client::still::views(&text, out.as_ref()))
                .unwrap_or_else(|problem| usage(&problem)),
            None => vec![arena_client::still::View {
                out: out.into(),
                camera: options.view,
                stand: std::env::var("ARENA_STAND").ok().map(|text| {
                    let at: Vec<f32> = text.split(',').filter_map(|v| v.parse().ok()).collect();
                    at.try_into()
                        .unwrap_or_else(|_| usage("ARENA_STAND is x,z,degrees"))
                }),
                ..default()
            }],
        };
        if views.is_empty() {
            usage("--views names a list with no view in it");
        }
        // The game itself, lit and drawn by the client's own code.
        arena_client::still::run(arena_client::still::Shot {
            views,
            size: options.size,
            assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/public/assets").into(),
            hub: scene == "hub",
            map,
        });
        return AppExit::Success;
    }
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/proclab");
    let mut app = App::new();
    let plugins = DefaultPlugins.set(AssetPlugin {
        file_path: assets.into(),
        ..default()
    });
    if options.out.is_some() {
        app.add_plugins(plugins.build().disable::<WinitPlugin>().set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        }))
        .add_plugins(ScheduleRunnerPlugin::run_loop(
            std::time::Duration::from_millis(2),
        ));
    } else {
        app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Procedural environment lab".into(),
                resolution: (options.size.x, options.size.y).into(),
                ..default()
            }),
            ..default()
        }));
    }
    app.insert_resource(options)
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .init_resource::<Textures>()
        .init_resource::<Capture>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                look::prepare_textures,
                look::prepare_sky,
                light_scene,
                capture,
                fly,
            )
                .chain(),
        )
        .run()
}

fn view(name: &str) -> (Vec3, Vec3, f32) {
    match name {
        "gate" => (Vec3::new(-6.5, 1.9, 2.5), Vec3::new(-0.3, 4.3, -13.0), 50.0),
        "house" => (Vec3::new(3.6, 2.1, 4.6), Vec3::new(12.2, 4.3, -6.0), 50.0),
        "wall" => (
            Vec3::new(-10.5, 1.8, -7.6),
            Vec3::new(-14.5, 2.5, -14.0),
            45.0,
        ),
        "tower" => (
            Vec3::new(-9.0, 1.9, 1.0),
            Vec3::new(-22.0, 8.2, -14.0),
            50.0,
        ),
        "door" => (Vec3::new(8.4, 1.6, -1.4), Vec3::new(10.4, 1.5, -5.4), 45.0),
        "compare" => (
            Vec3::new(-0.15, 2.5, 12.6),
            Vec3::new(-0.15, 1.9, 0.0),
            50.0,
        ),
        "compare-close" => (Vec3::new(2.4, 1.7, 3.4), Vec3::new(4.3, 1.5, 0.0), 40.0),
        _ => (Vec3::new(-2.0, 7.0, 27.0), Vec3::new(0.5, 4.6, -10.0), 46.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    options: Res<Options>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<Textures>,
    mut capture: ResMut<Capture>,
) {
    let scene = if options.scene == "compare" {
        scenes::comparison(options.seed)
    } else {
        scenes::town(options.seed)
    };
    let root = if options.look == "painted" {
        "textures_painted"
    } else {
        "textures"
    };
    let mut triangles = 0;
    let mut draws = 0;
    for (name, builder) in scene {
        if builder.is_empty() {
            continue;
        }
        triangles += builder.triangle_count();
        draws += 1;
        commands.spawn((
            Mesh3d(meshes.add(builder.build())),
            MeshMaterial3d(materials.add(look::material(&name, root, &server, &mut textures))),
            Name::new(name),
        ));
    }
    info!("scene: {triangles} triangles in {draws} meshes");

    let (eye, target, fov) = view(&options.camera);
    let mut camera = commands.spawn((
        LabCamera,
        Camera3d::default(),
        Hdr,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: fov * PI / 180.0,
            far: 600.0,
            ..default()
        }),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    ));
    if options.out.is_some() {
        let size = options.size * SUPERSAMPLE;
        let target = images.add(Image::new_target_texture(
            size.x,
            size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        camera.insert(RenderTarget::Image(target.clone().into()));
        capture.target = target;
    }
    // The sun stands to the south-east so its light rakes across the walls.
    commands.insert_resource(Sky::load(&server, 0.52));
}

#[derive(Component)]
struct Lit;

/// Lights the scene once the sky is ready, at the level `--light` asks for.
fn light_scene(
    mut commands: Commands,
    options: Res<Options>,
    sky: Option<Res<Sky>>,
    cameras: Query<Entity, (With<LabCamera>, Without<Lit>)>,
) {
    let (Some(sky), Ok(camera)) = (sky, cameras.single()) else {
        return;
    };
    let Some(cube) = sky.cube.clone() else {
        return;
    };
    let light = options.light;
    commands.entity(camera).insert(Lit);
    let toward_sun = Transform::default().looking_to(-sky.sun, Vec3::Y);
    if light <= Light::Shadows {
        // The game's lighting.json: flat ambient, a key and a fill light.
        commands.insert_resource(GlobalAmbientLight {
            brightness: 500.0,
            ..default()
        });
        commands.spawn((
            DirectionalLight {
                color: Color::linear_rgb(1.0, 0.89, 0.75),
                illuminance: 6500.0,
                shadow_maps_enabled: light == Light::Shadows,
                ..default()
            },
            toward_sun,
            cascades(),
        ));
        commands.spawn((
            DirectionalLight {
                color: Color::linear_rgb(0.75, 0.85, 1.0),
                illuminance: 200.0,
                ..default()
            },
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, 2.3, 0.0)),
        ));
        commands.entity(camera).insert((
            Exposure { ev100: 8.5 },
            Tonemapping::Reinhard,
            Skybox {
                image: Some(cube),
                brightness: 60.0,
                ..default()
            },
        ));
        return;
    }
    commands.insert_resource(GlobalAmbientLight {
        brightness: 0.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(1.0, 0.9, 0.76),
            illuminance: 72_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.04,
            shadow_normal_bias: 2.2,
            ..default()
        },
        toward_sun,
        cascades(),
    ));
    commands.entity(camera).insert((
        Exposure { ev100: 13.5 },
        Tonemapping::AcesFitted,
        bevy::core_pipeline::tonemapping::DebandDither::Enabled,
        Skybox {
            image: Some(cube.clone()),
            brightness: 11_000.0,
            ..default()
        },
        GeneratedEnvironmentMapLight {
            environment_map: cube,
            intensity: 11_000.0,
            ..default()
        },
    ));
    if light == Light::Full {
        commands.entity(camera).insert((
            ScreenSpaceAmbientOcclusion {
                radius: 0.9,
                constant_object_thickness: 0.35,
                ..default()
            },
            DistanceFog {
                color: Color::linear_rgba(0.5, 0.63, 0.82, 1.0),
                directional_light_color: Color::linear_rgba(1.0, 0.86, 0.65, 0.6),
                directional_light_exponent: 12.0,
                falloff: FogFalloff::from_visibility_colors(
                    420.0,
                    Color::linear_rgb(0.35, 0.5, 0.66),
                    Color::linear_rgb(0.6, 0.72, 0.9),
                ),
            },
            Bloom {
                intensity: 0.1,
                ..Bloom::NATURAL
            },
            ColorGrading {
                global: ColorGradingGlobal {
                    post_saturation: if options.look == "painted" {
                        1.28
                    } else {
                        1.12
                    },
                    ..default()
                },
                shadows: ColorGradingSection {
                    contrast: 1.04,
                    ..default()
                },
                ..default()
            },
        ));
    }
}

fn cascades() -> bevy::light::CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: 4,
        minimum_distance: 0.5,
        maximum_distance: 110.0,
        first_cascade_far_bound: 12.0,
        overlap_proportion: 0.15,
    }
    .build()
}

/// Saves the still once everything has loaded and the renderer has settled
/// (pipelines compiled, the sky's light filtered), then exits.
fn capture(
    mut commands: Commands,
    options: Res<Options>,
    textures: Res<Textures>,
    sky: Option<Res<Sky>>,
    mut capture: ResMut<Capture>,
) {
    let Some(path) = options.out.clone() else {
        return;
    };
    if capture.taken || !textures.ready() || !sky.is_some_and(|sky| sky.ready()) {
        return;
    }
    capture.settled += 1;
    if capture.settled < 40 {
        return;
    }
    capture.taken = true;
    let size = options.size;
    commands
        .spawn(Screenshot::image(capture.target.clone()))
        .observe(
            move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                let saved = downsample(&captured.image, size).and_then(|image| {
                    image
                        .try_into_dynamic()
                        .ok()
                        .and_then(|image| image.to_rgb8().save(&path).ok())
                });
                match saved {
                    Some(()) => info!("saved {path}"),
                    None => error!("could not save {path}"),
                }
                exit.write(AppExit::Success);
            },
        );
}

/// Averages `SUPERSAMPLE`² texels into each output texel, in linear light.
fn downsample(image: &Image, size: UVec2) -> Option<Image> {
    let data = image.data.as_ref()?;
    let wide = (size.x * SUPERSAMPLE) as usize;
    let decode: Vec<f32> = (0..=255u8)
        .map(|v| {
            let c = f32::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    let mut out = Vec::with_capacity((size.x * size.y * 4) as usize);
    let step = SUPERSAMPLE as usize;
    for y in 0..size.y as usize {
        for x in 0..size.x as usize {
            let mut sum = [0.0f32; 3];
            for dy in 0..step {
                for dx in 0..step {
                    let at = ((y * step + dy) * wide + x * step + dx) * 4;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += decode[*data.get(at + channel)? as usize];
                    }
                }
            }
            for total in sum {
                let c = total / (step * step) as f32;
                let c = if c <= 0.003_130_8 {
                    c * 12.92
                } else {
                    1.055 * c.powf(1.0 / 2.4) - 0.055
                };
                out.push((c * 255.0).round() as u8);
            }
            out.push(255);
        }
    }
    Some(Image::new(
        bevy::render::render_resource::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        out,
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    ))
}

/// Window mode: WASD and Q/E to move, Shift to go faster, drag to look.
fn fly(
    time: Res<Time>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    motion: Option<Res<AccumulatedMouseMotion>>,
    mut cameras: Query<&mut Transform, With<LabCamera>>,
) {
    let (Some(keys), Some(buttons), Some(motion)) = (keys, buttons, motion) else {
        return;
    };
    let Ok(mut transform) = cameras.single_mut() else {
        return;
    };
    if buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right) {
        let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
        let yaw = yaw - motion.delta.x * 0.004;
        let pitch = (pitch - motion.delta.y * 0.004).clamp(-1.5, 1.5);
        transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    }
    let mut step = Vec3::ZERO;
    for (key, direction) in [
        (KeyCode::KeyW, Vec3::NEG_Z),
        (KeyCode::KeyS, Vec3::Z),
        (KeyCode::KeyA, Vec3::NEG_X),
        (KeyCode::KeyD, Vec3::X),
        (KeyCode::KeyE, Vec3::Y),
        (KeyCode::KeyQ, Vec3::NEG_Y),
    ] {
        if keys.pressed(key) {
            step += direction;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) {
        18.0
    } else {
        6.0
    };
    let step = transform.rotation * step * speed * time.delta_secs();
    transform.translation += step;
}
