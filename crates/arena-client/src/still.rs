//! Offscreen stills of the real client, for look development on a machine
//! with no browser in the loop (`cargo run -p arena-proclab -- --client hub`).
//! Native only and never part of the web build. A still shows what this
//! renderer draws natively; it is not a substitute for the browser review
//! that rendering changes need.
use std::path::PathBuf;
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::asset::AssetMetaCheck;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

/// One still: where to write it and what to look at.
#[derive(Resource, Clone)]
pub struct Shot {
    pub out: PathBuf,
    pub size: UVec2,
    /// The folder the web build serves as `assets/`.
    pub assets: String,
    /// Show the hub's plaza in place of the arena.
    pub hub: bool,
    /// Camera position and what it looks at; the game's own camera otherwise.
    pub view: Option<(Vec3, Vec3)>,
}

#[derive(Resource, Default)]
struct Progress {
    target: Handle<Image>,
    frames: u32,
    settled: u32,
    taken: Option<u32>,
}

/// Frames to hold the chosen view before the picture is taken, so shadow
/// maps and newly visible meshes are in place.
const SETTLE_FRAMES: u32 = 12;
/// Take the picture anyway after this many frames.
const MAX_FRAMES: u32 = 1500;

pub fn run(shot: Shot) {
    // The fighters' looks, a roster as the page sends it (`appearance.ts`).
    if let Some(path) = std::env::var_os("ARENA_LOOKS") {
        let looks = std::fs::read_to_string(&path).expect("ARENA_LOOKS names a roster file");
        *crate::platform::APPEARANCE.lock().unwrap() = Some((1.0, looks));
    }
    let mut app = App::new();
    crate::build(
        &mut app,
        &shot.assets,
        DefaultPlugins
            .set(AssetPlugin {
                file_path: shot.assets.clone(),
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .build()
            .disable::<WinitPlugin>(),
    );
    if shot.hub {
        app.insert_resource(crate::hub::Hub::previewing());
    }
    // GPU time and pipeline statistics per pass (Vulkan and DX12 only), for
    // measuring render changes natively (ADR 0161).
    if std::env::var_os("ARENA_RENDER_DIAGNOSTICS").is_some() {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(1)))
        // A steady clock, however long the software renderer takes per frame.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .insert_resource(shot)
        .init_resource::<Progress>()
        .add_systems(Update, retarget)
        .add_systems(First, stand)
        .add_systems(
            PostUpdate,
            take.before(bevy::transform::TransformSystems::Propagate),
        )
        .run();
}

/// Puts the first two fighters where `ARENA_STAND=x,z,degrees` says (m), the
/// second at the first's left, both turned that way (0 looks to -z), so a
/// still can show them in the sun or in a shadow.
fn stand(mut practice: ResMut<crate::Practice>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let Ok(text) = std::env::var("ARENA_STAND") else {
        return;
    };
    let at: Vec<f32> = text.split(',').filter_map(|v| v.parse().ok()).collect();
    let [x, z, degrees] = at[..] else {
        panic!("ARENA_STAND is x,z,degrees");
    };
    let turned = degrees.to_radians();
    let layout = practice.arena.layout().clone();
    let mut fighters = practice.arena.fighters().to_vec();
    let left = Quat::from_rotation_y(turned) * Vec3::NEG_X * 1.2;
    for (index, fighter) in fighters.iter_mut().take(2).enumerate() {
        let place = Vec3::new(x, 0.0, z) + left * index as f32;
        fighter.position.x = (place.x * 1000.0) as i32;
        fighter.position.z = (place.z * 1000.0) as i32;
    }
    practice.arena = arena_sim::arena::Arena::restore(layout, 0, fighters, None)
        .expect("ARENA_STAND is open floor");
    practice.facing = turned;
    practice.facings = vec![turned; practice.arena.fighters().len()];
}

/// Points the game camera at an image, there being no window.
fn retarget(
    mut commands: Commands,
    shot: Res<Shot>,
    mut progress: ResMut<Progress>,
    mut images: ResMut<Assets<Image>>,
    cameras: Query<Entity, (With<Camera3d>, Without<Offscreen>)>,
) {
    for camera in &cameras {
        if progress.target == Handle::default() {
            progress.target = images.add(Image::new_target_texture(
                shot.size.x,
                shot.size.y,
                TextureFormat::Rgba8UnormSrgb,
                None,
            ));
        }
        commands.entity(camera).insert((
            Offscreen,
            RenderTarget::Image(progress.target.clone().into()),
        ));
    }
}

#[derive(Component)]
struct Offscreen;

fn take(
    mut commands: Commands,
    shot: Res<Shot>,
    startup: Res<crate::startup::State>,
    mut progress: ResMut<Progress>,
    mut cameras: Query<&mut Transform, With<Offscreen>>,
    mut exit: MessageWriter<AppExit>,
    census: Census,
) {
    progress.frames += 1;
    if let Some(taken) = progress.taken {
        if progress.frames > taken + 30 {
            error!("the still was never written");
            exit.write(AppExit::error());
        }
        return;
    }
    let ready = startup.ready() && startup.hub_ready();
    if !ready && progress.frames < MAX_FRAMES {
        return;
    }
    if progress.settled == 0 {
        if ready {
            // With what loading built: pipelines per warmup and the variants
            // the pacing showed (`gpu`).
            info!(
                "startup ready after {} frames: {}",
                progress.frames,
                startup.json()
            );
        } else {
            warn!("taking the still at the {MAX_FRAMES}-frame cap before startup was ready");
        }
    }
    if let Some((eye, target)) = shot.view {
        for mut transform in &mut cameras {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
    }
    progress.settled += 1;
    if progress.settled < SETTLE_FRAMES {
        return;
    }
    progress.taken = Some(progress.frames);
    // What the renderer drew for this view, for draw-count work without a
    // person reading the debug panel (ADR 0160).
    info!("draw counts: {}", census.json());
    // Each pass's GPU time and work, with ARENA_RENDER_DIAGNOSTICS (ADR 0161).
    census.measures.log();
    let mut save = save_to_disk(shot.out.clone());
    commands
        .spawn(Screenshot::image(progress.target.clone()))
        .observe(
            move |captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
                  mut exit: MessageWriter<AppExit>| {
                save(captured);
                exit.write(AppExit::Success);
            },
        );
}

/// The scene's size as the debug panel reports it, read when a still is
/// taken: entities, meshes, meshes that cast shadows, and last frame's
/// draws pass by pass (`render_counts`).
#[derive(bevy::ecs::system::SystemParam)]
struct Census<'w, 's> {
    entities: Query<'w, 's, ()>,
    meshes: Query<'w, 's, (), With<Mesh3d>>,
    casters: Query<'w, 's, (), (With<Mesh3d>, Without<bevy::light::NotShadowCaster>)>,
    draws: Option<Res<'w, crate::render_counts::DrawCounts>>,
    measures: Measures<'w>,
}

impl Census<'_, '_> {
    fn json(&self) -> String {
        format!(
            r#"{{"entities":{},"meshes":{},"casters":{},"passes":{}}}"#,
            self.entities.iter().count(),
            self.meshes.iter().count(),
            self.casters.iter().count(),
            self.draws
                .as_ref()
                .map_or_else(|| "null".to_owned(), |draws| draws.json()),
        )
    }
}

/// With `ARENA_RENDER_DIAGNOSTICS`, each render pass's GPU time and work,
/// logged when the still is taken (ADR 0161); the draws are the census's.
#[derive(bevy::ecs::system::SystemParam)]
struct Measures<'w> {
    diagnostics: Option<Res<'w, bevy::diagnostic::DiagnosticsStore>>,
}

impl Measures<'_> {
    fn log(&self) {
        for diagnostic in self.diagnostics.iter().flat_map(|store| store.iter()) {
            let path = diagnostic.path().as_str();
            if path.starts_with("render/")
                && let Some(value) = diagnostic.smoothed()
            {
                info!("render diagnostic {path} = {value:.3}");
            }
        }
    }
}
