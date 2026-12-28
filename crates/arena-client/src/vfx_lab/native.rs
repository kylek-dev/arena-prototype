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
pub use super::{Ground, Staging, View};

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
    let staging = run.staging;
    let mut female = vec![
        staging.female.then_some(0),
        staging.female_struck.then_some(staging.cast_by().1),
    ];
    if run.bench && staging.female {
        female.extend((0..fighters).map(Some));
    }
    match kits::roster(
        run.assets.as_ref(),
        fighters,
        &female,
        (staging.undead, staging.hair),
    ) {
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
            &run.assets,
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
        &run.assets,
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
    let columns =
        "columns: mid-cast (or before it), then 0.08, 0.22, 0.45, 0.9 and 1.8 s after release\n";
    let _ = std::fs::write(
        sheet.out.with_extension("txt"),
        format!("{columns}{legend}"),
    );
}
