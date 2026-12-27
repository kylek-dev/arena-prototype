//! Offscreen stills of the real client, for look development on a machine
//! with no browser in the loop (`cargo run -p arena-proclab -- --client hub`).
//! Native only and never part of the web build. A still shows what this
//! renderer draws natively; it is not a substitute for the browser review
//! that rendering changes need.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// One run of the client and the stills it takes, one after another.
#[derive(Resource, Clone)]
pub struct Shot {
    pub views: Vec<View>,
    pub size: UVec2,
    /// The folder the web build serves as `assets/`.
    pub assets: String,
    /// Show the hub's plaza in place of the arena.
    pub hub: bool,
    /// The built-in map to show in place of the Colosseum ([`map_id`]).
    pub map: Option<&'static str>,
}

/// The built-in map of this id (`assets/data/maps.json`).
pub fn map_id(id: &str) -> Option<&'static str> {
    arena_map::built_in(id).map(|map| map.id)
}

/// One still: where to write it and what to look at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub out: PathBuf,
    /// Camera position and what it looks at; the game's own camera otherwise.
    pub camera: Option<(Vec3, Vec3)>,
    /// Where the first two fighters stand: x and z (m), and the way they
    /// face in degrees (0 looks to -z).
    pub stand: Option<[f32; 3]>,
    /// A look file for the hub in place of `assets/hub/look.json`, or a scene
    /// file for a map in place of its `assets/arenas/<map>/scene.json`.
    pub look: Option<PathBuf>,
    /// The hub's or the map's exposure (EV100) in place of its own.
    pub exposure: Option<f32>,
}

/// The views of a list, one a line, saved as `dir/<name>.png`:
/// `name ex,ey,ez,tx,ty,tz [stand x,z,degrees] [look FILE] [exposure EV]`.
/// `#` starts a comment.
pub fn views(list: &str, dir: &Path) -> Result<Vec<View>, String> {
    fn numbers<const N: usize>(text: &str) -> Option<[f32; N]> {
        let all: Result<Vec<f32>, _> = text.split(',').map(str::parse).collect();
        all.ok()?.try_into().ok()
    }
    let lines = list
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim());
    lines
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next().unwrap_or_default();
            let [ex, ey, ez, tx, ty, tz] = words
                .next()
                .and_then(numbers)
                .ok_or_else(|| format!("no camera `ex,ey,ez,tx,ty,tz` in `{line}`"))?;
            let mut view = View {
                out: dir.join(name).with_extension("png"),
                camera: Some((Vec3::new(ex, ey, ez), Vec3::new(tx, ty, tz))),
                ..default()
            };
            while let Some(key) = words.next() {
                let value = words.next().unwrap_or_default();
                match key {
                    "stand" => view.stand = numbers(value),
                    "look" => view.look = Some(value.into()),
                    "exposure" => view.exposure = value.parse().ok(),
                    _ => return Err(format!("unknown `{key}` in `{line}`")),
                }
                if (key == "stand" && view.stand.is_none())
                    || (key == "exposure" && view.exposure.is_none())
                    || value.is_empty()
                {
                    return Err(format!("no value for `{key}` in `{line}`"));
                }
            }
            Ok(view)
        })
        .collect()
}

impl Shot {
    /// Whether a view has another look than the one before it.
    fn look_changes(&self, at: usize) -> bool {
        let look = |at: usize| (&self.views[at].look, self.views[at].exposure);
        at > 0 && look(at) != look(at - 1)
    }
}

#[derive(Resource, Default)]
struct Progress {
    target: Handle<Image>,
    frames: u32,
    settled: u32,
    taken: Option<u32>,
    /// The view being taken, and whether its scene has been set.
    at: usize,
    set: bool,
    written: Arc<AtomicBool>,
}

/// Frames to hold the chosen view before the picture is taken, so shadow
/// maps and newly visible meshes are in place.
const SETTLE_FRAMES: u32 = 12;
/// The same after fighters have been moved, who then take up their stance.
const STAND_FRAMES: u32 = 90;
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
    if let Some(map) = shot.map.and_then(arena_map::built_in) {
        app.insert_resource(crate::Practice::playing(
            &map.map,
            1,
            arena_sim::classes::Class::PLAYER_DEFAULT,
            crate::StatPoints::default_build(),
        ))
        .insert_resource(crate::ActiveMap::built_in(map));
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
        .add_systems(First, set_scene)
        .add_systems(
            PostUpdate,
            take.before(bevy::transform::TransformSystems::Propagate),
        )
        .run();
}

/// Sets the scene for the view at hand: its fighters, and the hub's or the
/// map's light.
fn set_scene(
    shot: Res<Shot>,
    mut progress: ResMut<Progress>,
    mut practice: ResMut<crate::Practice>,
    mut map: ResMut<crate::ActiveMap>,
    mut start: Local<Option<(arena_sim::arena::Arena, f32, Vec<f32>)>>,
) {
    if std::mem::replace(&mut progress.set, true) {
        return;
    }
    let view = &shot.views[progress.at];
    if let Some(id) = shot.map {
        crate::arena_scene::Scene::try_out(id, view.look.as_deref(), view.exposure);
        // Built again with the other scene's models and lamps.
        if shot.look_changes(progress.at) {
            map.set_changed();
        }
    } else {
        crate::hub::Look::try_out(view.look.as_deref());
        *crate::platform::HUB_EXPOSURE.lock().unwrap() = view.exposure;
    }
    // Without places of their own the fighters stand where they began.
    let (arena, facing, facings) = start.get_or_insert_with(|| {
        (
            practice.arena.clone(),
            practice.facing,
            practice.facings.clone(),
        )
    });
    practice.arena = arena.clone();
    practice.facing = *facing;
    practice.facings = facings.clone();
    let Some([x, z, degrees]) = view.stand else {
        return;
    };
    // The second at the first's left, both turned that way, so a still can
    // show them in the sun or in a shadow.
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
        .expect("the stand is open floor");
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
    mut cameras: Query<(Entity, &mut Transform, Option<&mut bevy::light::Skybox>), With<Offscreen>>,
    mut exit: MessageWriter<AppExit>,
    census: Census,
) {
    progress.frames += 1;
    let view = &shot.views[progress.at];
    if let Some(taken) = progress.taken {
        if progress.written.swap(false, Ordering::Relaxed) {
            if progress.at + 1 == shot.views.len() {
                exit.write(AppExit::Success);
                return;
            }
            // The next view's scene is set as the next frame begins.
            progress.at += 1;
            progress.set = false;
            progress.settled = 0;
            progress.taken = None;
        } else if progress.frames <= taken + 1000 {
            // The picture is encoded on another thread: a fast card would
            // run out of frames before it.
            std::thread::sleep(Duration::from_millis(10));
        } else {
            error!("{} was never written", view.out.display());
            exit.write(AppExit::error());
        }
        return;
    }
    let ready = !startup.watching();
    if !ready && progress.frames < MAX_FRAMES {
        return;
    }
    if progress.settled == 0 && progress.at == 0 {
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
    for (camera, mut transform, sky) in &mut cameras {
        if let Some((eye, target)) = view.camera {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        // Lights and exposure follow the look by themselves. The sky and the
        // mist are put up once, so another look's are put up here; only the
        // shafts keep the first look's colour.
        if shot.hub && progress.settled == 0 && progress.at > 0 {
            if let Some(mut sky) = sky {
                sky.brightness = crate::hub::Look::get().sky_brightness;
            }
            commands.entity(camera).insert(crate::haze::mist(true));
        }
    }
    progress.settled += 1;
    // Only a move within the run needs long: loading outlasts the first.
    let moved = progress.at > 0
        && (view.stand.is_some() || shot.views[progress.at - 1].stand.is_some())
        || shot.map.is_some() && shot.look_changes(progress.at);
    let settle = if moved { STAND_FRAMES } else { SETTLE_FRAMES };
    if progress.settled < settle {
        return;
    }
    progress.taken = Some(progress.frames);
    // What the renderer drew for this view, for draw-count work without a
    // person reading the debug panel (ADR 0160).
    info!("draw counts: {}", census.json());
    // Each pass's GPU time and work, with ARENA_RENDER_DIAGNOSTICS (ADR 0161).
    census.measures.log();
    let written = progress.written.clone();
    let mut save = save_to_disk(view.out.clone());
    commands
        .spawn(Screenshot::image(progress.target.clone()))
        .observe(
            move |captured: On<bevy::render::view::screenshot::ScreenshotCaptured>| {
                save(captured);
                written.store(true, Ordering::Relaxed);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_names_a_still_a_line_with_its_own_scene() {
        let list = "# the close\narrival 0,2,28,0,1,15\n\n\
                    shade 1,2,3,4,5,6 stand -20,-30,125 look b.json exposure 8.2 # dark";
        let views = views(list, Path::new("out")).unwrap();
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].out, Path::new("out/arrival.png"));
        assert_eq!(
            views[0].camera,
            Some((Vec3::new(0.0, 2.0, 28.0), Vec3::new(0.0, 1.0, 15.0)))
        );
        assert_eq!((views[0].stand, &views[0].look), (None, &None));
        assert_eq!(views[1].stand, Some([-20.0, -30.0, 125.0]));
        assert_eq!(views[1].look.as_deref(), Some(Path::new("b.json")));
        assert_eq!(views[1].exposure, Some(8.2));
    }

    #[test]
    fn a_line_that_cannot_be_read_is_refused() {
        for list in [
            "a",
            "a 1,2,3",
            "a 1,2,3,4,5,6 stand 1,2",
            "a 1,2,3,4,5,6 sit 1",
        ] {
            assert!(views(list, Path::new("")).is_err(), "{list}");
        }
    }
}
