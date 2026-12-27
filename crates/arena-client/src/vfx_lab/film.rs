//! Films one whole loop of each look the lab was given (`cargo run -p
//! arena-proclab -- --vfx-lab <id> --film DIR`): every frame at a steady
//! clock, however long it takes to draw, as numbered PNGs, and a strip of
//! the loop's moments with a legend. `scripts/vfx/film_to_mp4.sh` turns the
//! frames into a video.
//!
//! The lab first waits until every fighter wears its kit, then plays the
//! loop once unseen so that everything the look draws is loaded and
//! compiled, and films the next one.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::tasks::AsyncComputeTaskPool;
use bevy::time::TimeUpdateStrategy;

use super::{CAST_AT, Entry, Lab, Staging};
use crate::Practice;
use crate::appearance::KitInstance;
use crate::spell_vfx::registry::Registry;

/// What to film of each look's loop.
#[derive(Clone, Debug)]
pub struct Film {
    /// The folder the frames go in; with several looks, one folder each.
    pub dir: PathBuf,
    /// Frames a second of the filmed clock.
    pub fps: f32,
    /// The part of the loop filmed, in seconds from its start (the cast is
    /// sent at 0.5 s); the whole loop by default.
    pub from: f32,
    pub to: Option<f32>,
    /// Frames of the strip taken from each of the cast, the impact and the
    /// aftermath.
    pub strip: usize,
}

/// The clock while the loop plays unseen: few, long frames.
const REHEARSAL_STEP: Duration = Duration::from_millis(100);
/// Frames across the strip, and how wide each is drawn.
const ACROSS: usize = 4;
const STRIP_FRAME_WIDTH: u32 = 720;
/// How long after the impact the strip's middle part lasts, in seconds.
const IMPACT_SPAN: f32 = 0.45;
/// Real seconds the fighters' kits and the arena may take to load.
const PATIENCE: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Loading,
    Rehearsing,
    Filming,
    Developing,
}

/// One frame kept small for the strip.
struct Kept {
    at: f32,
    pixels: Option<Vec<u8>>,
}

#[derive(Resource)]
struct Reel {
    film: Film,
    size: UVec2,
    target: Handle<Image>,
    stage: Stage,
    began: Instant,
    filming_began: Instant,
    /// Looks filmed so far.
    looks: usize,
    /// The lab's loop count when the current stage began.
    loops: u32,
    frame: usize,
    /// The loop second the cast was released at, and the first impact.
    released: Option<f32>,
    struck: Option<f32>,
    kept: Vec<Kept>,
    captures: usize,
    writing: Arc<AtomicUsize>,
    failed: Arc<AtomicUsize>,
}

pub(super) fn run(mut app: App, film: Film, size: UVec2) -> AppExit {
    let target = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            size.x,
            size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )))
    .insert_resource(Reel {
        film,
        size,
        target,
        stage: Stage::Loading,
        began: Instant::now(),
        filming_began: Instant::now(),
        looks: 0,
        loops: 0,
        frame: 0,
        released: None,
        struck: None,
        kept: Vec::new(),
        captures: 0,
        writing: default(),
        failed: default(),
    })
    .add_systems(Update, retarget)
    .add_systems(Last, roll)
    .run()
}

#[derive(Component)]
struct Offscreen;

/// Points the game camera at the film, there being no window.
fn retarget(
    mut commands: Commands,
    reel: Res<Reel>,
    cameras: Query<Entity, (With<Camera3d>, Without<Offscreen>)>,
) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert((Offscreen, RenderTarget::Image(reel.target.clone().into())));
    }
}

/// The folder `look`'s frames go in.
fn folder(film: &Film, lab: &Lab) -> PathBuf {
    if lab.entries.len() > 1 {
        film.dir.join(&lab.current().look)
    } else {
        film.dir.clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn roll(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    lab: Option<ResMut<Lab>>,
    practice: Res<Practice>,
    staging: Res<Staging>,
    startup: Res<crate::startup::State>,
    kits: Query<&KitInstance>,
    adapter: Res<RenderAdapterInfo>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut lab) = lab else {
        exit.write(AppExit::error());
        return;
    };
    let step = Duration::from_secs_f32(1.0 / reel.film.fps);
    match reel.stage {
        Stage::Loading => {
            lab.hold = true;
            let dressed = kits.iter().filter(|kit| kit.applied.is_some()).count();
            // A companion has no kit to wear.
            let players = practice.arena.fighters().iter();
            let fighters = players.filter(|fighter| fighter.unit.is_none()).count();
            if !startup.watching() && dressed >= fighters && lab.clock == 0.0 {
                info!(
                    "VFX lab: loaded in {:.1} s, drawing on {} ({}, {:?})",
                    reel.began.elapsed().as_secs_f32(),
                    adapter.name,
                    adapter.driver_info,
                    adapter.backend,
                );
                reel.stage = Stage::Rehearsing;
                reel.loops = lab.loops;
                *clock = TimeUpdateStrategy::ManualDuration(REHEARSAL_STEP);
            } else if !startup.watching() && dressed >= fighters && lab.clock > 0.0 {
                // Start again from a fresh seating.
                lab.clock = -1.0;
            } else if reel.began.elapsed() > PATIENCE {
                error!(
                    "VFX lab: gave up loading: {dressed} of {fighters} fighters wear their kit; {}",
                    startup.json()
                );
                exit.write(AppExit::error());
            }
        }
        Stage::Rehearsing => {
            // The loop after the rehearsal has just been seated; its first
            // frame is this one.
            if lab.loops > reel.loops && lab.clock == 0.0 {
                let dir = folder(&reel.film, &lab);
                if let Err(error) = prepare(&dir) {
                    error!("VFX lab: {}: {error}", dir.display());
                    exit.write(AppExit::error());
                    return;
                }
                reel.stage = Stage::Filming;
                reel.filming_began = Instant::now();
                reel.loops = lab.loops;
                reel.frame = 0;
                reel.released = None;
                reel.struck = None;
                reel.kept.clear();
                *clock = TimeUpdateStrategy::ManualDuration(step);
                // Its shake starts over too, so two films are alike.
                commands.insert_resource(crate::camera_shake::CameraShake::default());
                shoot(&mut commands, &mut reel, &lab);
            }
        }
        Stage::Filming => {
            if lab.loops > reel.loops {
                reel.stage = Stage::Developing;
                return;
            }
            let at = lab.clock;
            if lab.cast_sent {
                let casting = practice.arena.fighters()[staging.cast_by().0]
                    .active_cast
                    .is_some();
                let begun = at > CAST_AT + 2.0 / arena_sim::TICKS_PER_SECOND as f32;
                if begun && !casting && reel.released.is_none() {
                    reel.released = Some(at);
                }
                if !practice.vfx.impacts.is_empty() && reel.struck.is_none() {
                    reel.struck = Some(at);
                }
            }
            shoot(&mut commands, &mut reel, &lab);
        }
        Stage::Developing => {
            if reel.captures > 0 || reel.writing.load(Ordering::Acquire) > 0 {
                return;
            }
            let dir = folder(&reel.film, &lab);
            let strip = develop(&reel, &dir, lab.current(), *staging, &adapter);
            match strip {
                Ok(strip) => info!(
                    "VFX lab: {} frames in {}, {:.1} s; strip {}",
                    reel.kept.len(),
                    dir.display(),
                    reel.filming_began.elapsed().as_secs_f32(),
                    strip.display(),
                ),
                Err(error) => {
                    error!("VFX lab: {error}");
                    reel.failed.fetch_add(1, Ordering::AcqRel);
                }
            }
            reel.looks += 1;
            if reel.looks < lab.entries.len() {
                lab.step(1);
                reel.stage = Stage::Loading;
                return;
            }
            exit.write(if reel.failed.load(Ordering::Acquire) == 0 {
                AppExit::Success
            } else {
                AppExit::error()
            });
        }
    }
}

/// An empty folder for the frames: only an earlier film's are removed.
fn prepare(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        if name.is_some_and(|name| name.starts_with("frame_") && name.ends_with(".png")) {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Takes the frame being drawn, if it is in the part filmed.
fn shoot(commands: &mut Commands, reel: &mut Reel, lab: &Lab) {
    let at = lab.clock;
    // Half a frame of slack for the clock's rounding.
    let slack = 0.5 / reel.film.fps;
    if at < reel.film.from - slack || reel.film.to.is_some_and(|to| at > to + slack) {
        return;
    }
    let path = folder(&reel.film, lab).join(format!("frame_{:04}.png", reel.frame));
    let index = reel.kept.len();
    reel.frame += 1;
    reel.kept.push(Kept { at, pixels: None });
    reel.captures += 1;
    commands
        .spawn(Screenshot::image(reel.target.clone()))
        .observe(
            move |captured: On<ScreenshotCaptured>, mut reel: ResMut<Reel>| {
                reel.captures -= 1;
                let Ok(image) = captured.image.clone().try_into_dynamic() else {
                    error!("VFX lab: a frame could not be read");
                    reel.failed.fetch_add(1, Ordering::AcqRel);
                    return;
                };
                let image = image.into_rgb8();
                let (small, _) = shrink(image.as_raw(), reel.size, STRIP_FRAME_WIDTH);
                if let Some(kept) = reel.kept.get_mut(index) {
                    kept.pixels = Some(small);
                }
                // Compressing takes longer than drawing: off the main thread.
                let path = path.clone();
                let (writing, failed) = (reel.writing.clone(), reel.failed.clone());
                writing.fetch_add(1, Ordering::AcqRel);
                AsyncComputeTaskPool::get()
                    .spawn(async move {
                        if let Err(error) = image.save(&path) {
                            error!("VFX lab: {}: {error}", path.display());
                            failed.fetch_add(1, Ordering::AcqRel);
                        }
                        writing.fetch_sub(1, Ordering::AcqRel);
                    })
                    .detach();
            },
        );
}

/// `rgb` averaged down to `width` pixels across (never enlarged), and its
/// new size.
fn shrink(rgb: &[u8], size: UVec2, width: u32) -> (Vec<u8>, UVec2) {
    let width = width.min(size.x).max(1);
    let small = UVec2::new(width, (size.y * width / size.x).max(1));
    let mut out = Vec::with_capacity((small.x * small.y * 3) as usize);
    let span = |i: u32, from: u32, to: u32| (i * from / to, ((i + 1) * from).div_ceil(to));
    for y in 0..small.y {
        let (top, bottom) = span(y, size.y, small.y);
        for x in 0..small.x {
            let (left, right) = span(x, size.x, small.x);
            let mut sum = [0u32; 3];
            for row in top..bottom {
                for column in left..right {
                    let at = ((row * size.x + column) * 3) as usize;
                    for (sum, value) in sum.iter_mut().zip(&rgb[at..at + 3]) {
                        *sum += u32::from(*value);
                    }
                }
            }
            let count = (bottom - top) * (right - left);
            out.extend(sum.map(|sum| (sum / count) as u8));
        }
    }
    (out, small)
}

/// When a cast of `entry` is released and lands if the film did not see it
/// (a look without an impact).
fn expected(entry: &Entry, staging: Staging) -> (f32, f32) {
    let release = entry.period - entry.after;
    let flight = Registry::embedded()
        .look(entry.spell)
        .parts
        .projectile
        .map_or(0.0, |part| {
            (staging.apart_for(entry.spell) as f32 / 1000.0 / part.speed)
                .min(part.max_flight_ms as f32 / 1000.0)
        });
    (release, release + flight)
}

/// The frames of the strip: `each` evenly spaced across the cast, the
/// impact and the aftermath, as `(part, index)`. A projectile in the air
/// long enough to see takes the cast's last one.
fn choose(times: &[f32], each: usize, release: f32, impact: f32) -> Vec<(&'static str, usize)> {
    let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
        return Vec::new();
    };
    let flies = usize::from(each > 2 && impact - release > 0.1);
    let midway = (release + impact) * 0.5;
    let parts = [
        // An instant cast still shows the moment before it.
        ("cast", CAST_AT.min(release - 0.1), release, each - flies),
        ("flight", midway, midway, flies),
        ("impact", impact, impact + IMPACT_SPAN, each),
        ("aftermath", impact + IMPACT_SPAN, last, each),
    ];
    let mut chosen = Vec::new();
    for (part, from, to, each) in parts {
        let (from, to) = (from.max(first), to.min(last));
        if from > to {
            continue;
        }
        for i in 0..each {
            // The cast and the impact include their first moment, the
            // aftermath its last.
            let t = if part == "aftermath" {
                (i + 1) as f32 / each as f32
            } else {
                i as f32 / each.saturating_sub(1).max(1) as f32
            };
            let at = from + (to - from) * t;
            let nearest = (0..times.len())
                .min_by(|a, b| (times[*a] - at).abs().total_cmp(&(times[*b] - at).abs()))
                .unwrap_or(0);
            if !chosen.iter().any(|(_, index)| *index == nearest) {
                chosen.push((part, nearest));
            }
        }
    }
    chosen
}

/// Writes the strip and the legend of the look just filmed.
fn develop(
    reel: &Reel,
    dir: &Path,
    entry: &Entry,
    staging: Staging,
    adapter: &RenderAdapterInfo,
) -> Result<PathBuf, String> {
    let (release, impact) = expected(entry, staging);
    let release = reel.released.unwrap_or(release);
    let impact = reel.struck.unwrap_or(impact.max(release));
    let times: Vec<f32> = reel.kept.iter().map(|kept| kept.at).collect();
    let chosen = choose(&times, reel.film.strip, release, impact);
    if chosen.is_empty() {
        return Err("nothing was filmed: check --from and --to".into());
    }
    let frame = {
        let width = STRIP_FRAME_WIDTH.min(reel.size.x).max(1);
        UVec2::new(width, (reel.size.y * width / reel.size.x).max(1))
    };
    let rows = chosen.len().div_ceil(ACROSS);
    let (width, height) = (frame.x as usize * ACROSS, frame.y as usize * rows);
    let mut data = vec![0u8; width * height * 4];
    data.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    let ms = |at: f32| (at * 1000.0).round() as i64;
    let mut legend = format!(
        "{}: {} frames of {}x{} at {} a second, {} m apart, camera {:?}\n\
         drawn on {} ({}, {:?})\n\
         cast sent at {} ms, released at {} ms, {} at {} ms\n\n\
         strip, left to right, {ACROSS} across (the time is also in each frame's corner):\n",
        entry.look,
        reel.kept.len(),
        reel.size.x,
        reel.size.y,
        reel.film.fps,
        staging.apart_for(entry.spell) as f32 / 1000.0,
        staging.view,
        adapter.name,
        adapter.driver_info,
        adapter.backend,
        ms(CAST_AT),
        ms(release),
        if reel.struck.is_some() {
            "impact"
        } else {
            "no impact drawn, expected"
        },
        ms(impact),
    );
    for (cell, (part, index)) in chosen.iter().enumerate() {
        let kept = &reel.kept[*index];
        let Some(pixels) = &kept.pixels else {
            return Err(format!("frame {index} never arrived"));
        };
        let corner = (
            (cell % ACROSS) * frame.x as usize,
            (cell / ACROSS) * frame.y as usize,
        );
        for y in 0..frame.y as usize {
            for x in 0..frame.x as usize {
                let from = (y * frame.x as usize + x) * 3;
                let to = ((corner.1 + y) * width + corner.0 + x) * 4;
                data[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
            }
        }
        stamp(&mut data, width, corner, &ms(kept.at).to_string());
        legend += &format!(
            "  row {} column {}: {:>5} ms ({:+} ms from impact), {part}, frame_{index:04}.png\n",
            cell / ACROSS + 1,
            cell % ACROSS + 1,
            ms(kept.at),
            ms(kept.at) - ms(impact),
        );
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
    let path = dir.join("strip.png");
    image
        .try_into_dynamic()
        .map_err(|error| format!("the strip is no image: {error:?}"))?
        .to_rgb8()
        .save(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let text = dir.join("strip.txt");
    std::fs::write(&text, legend).map_err(|error| format!("{}: {error}", text.display()))?;
    Ok(path)
}

/// Digits 0 to 9, five rows of three bits each.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 3, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// Writes `digits` small in the top left of the strip's frame at `corner`.
fn stamp(data: &mut [u8], width: usize, corner: (usize, usize), digits: &str) {
    const DOT: usize = 3;
    let mut paint = |x: usize, y: usize, value: u8| {
        let at = (y * width + x) * 4;
        if let Some(pixel) = data.get_mut(at..at + 3) {
            pixel.fill(value);
        }
    };
    let columns = digits.len() * 4 + 1;
    for y in 0..7 * DOT {
        for x in 0..columns * DOT {
            paint(corner.0 + x, corner.1 + y, 0);
        }
    }
    for (place, digit) in digits.bytes().enumerate() {
        let Some(rows) = digit
            .checked_sub(b'0')
            .and_then(|d| DIGITS.get(usize::from(d)))
        else {
            continue;
        };
        for (row, bits) in rows.iter().enumerate() {
            for column in (0..3).filter(|column| bits & (4 >> column) != 0) {
                for y in 0..DOT {
                    for x in 0..DOT {
                        paint(
                            corner.0 + (place * 4 + 1 + column) * DOT + x,
                            corner.1 + (row + 1) * DOT + y,
                            255,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_covers_the_cast_the_impact_and_the_aftermath() {
        let times: Vec<f32> = (0..210).map(|i| i as f32 / 30.0).collect();
        let chosen = choose(&times, 4, 2.5, 2.9);
        assert_eq!(chosen.len(), 12);
        assert!(chosen.windows(2).all(|pair| pair[0].1 < pair[1].1));
        for (part, from, to, count) in [
            ("cast", CAST_AT, 2.5, 3),
            ("flight", 2.68, 2.72, 1),
            ("impact", 2.9, 2.9 + IMPACT_SPAN, 4),
            ("aftermath", 2.9 + IMPACT_SPAN, 7.0, 4),
        ] {
            let of: Vec<f32> = chosen
                .iter()
                .filter(|(p, _)| *p == part)
                .map(|(_, i)| times[*i])
                .collect();
            assert_eq!(of.len(), count, "{part}");
            assert!(of.iter().all(|t| (from - 0.02..=to + 0.02).contains(t)));
        }
        // Without a flight the cast has them all.
        let instant = choose(&times, 4, 0.5, 0.5);
        assert!(instant.iter().all(|(part, _)| *part != "flight"));
        // Only what was filmed, however little.
        assert!(choose(&[], 4, 2.5, 2.9).is_empty());
        assert!(
            choose(&[0.1, 0.2], 4, 2.5, 2.9)
                .iter()
                .all(|(_, index)| *index < 2)
        );
    }

    #[test]
    fn frames_shrink_to_their_average_and_never_grow() {
        let rgb = [0, 0, 0, 100, 100, 100, 200, 200, 200, 100, 100, 100];
        let (small, size) = shrink(&rgb, UVec2::new(2, 2), 1);
        assert_eq!((small, size), (vec![100; 3], UVec2::new(1, 1)));
        let (same, size) = shrink(&rgb, UVec2::new(2, 2), 720);
        assert_eq!((same.as_slice(), size), (&rgb[..], UVec2::new(2, 2)));
    }
}
