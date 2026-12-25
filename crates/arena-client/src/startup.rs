//! Startup render warmup behind the loading screen. Presentation only: no
//! clocks or state enter the simulation.
//!
//! Bevy uploads meshes/images and compiles render pipelines lazily, for what a
//! camera actually draws, and on the web each new shader variant can stall a
//! frame. The loading overlay therefore stays up while the scene renders behind
//! it. Once assets are loaded the camera sweeps four headings around the player
//! (so scenery outside the first view is prepared too) and the Pulse lightning is
//! drawn. Readiness then needs a full sweep plus a settled home view in which no
//! GPU upload is pending and no new pipeline appears; any new work restarts it.
//!
//! Entering a hub world does the same once more behind the page's hub cover:
//! the town's models load (a few at a time once this warmup is done, too
//! many to hold the first screen for: `hub::load_models`) and a sweep
//! compiles their shaders, so turning the camera in the town does not stall
//! on them. Later visits wait only for the models, whose pipelines are
//! already built.
use std::{collections::HashSet, f32::consts::TAU};

use bevy::{
    light::Skybox,
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, RenderApp, mesh::RenderMesh, render_asset::RenderAssets,
        render_resource::PipelineCache, texture::GpuImage,
    },
};

/// Headings the camera visits, 45° apart: the view is about 72–77° wide
/// (45° tall), so four headings 90° apart left a wedge between each pair
/// never drawn, and turning into one stalled the first time (the user's
/// report of 2026-12-12).
const SWEEP_VIEWS: u32 = 8;
/// Long enough for a view's new pipelines to show up in the render report
/// (queued during one render frame, seen at the next extraction).
const FRAMES_PER_VIEW: u32 = 6;
const HOME_FRAMES: u32 = 10;
const SETTLE_SECONDS: f32 = 0.35;
/// Never trap the player behind the overlay: an asset that never reaches the
/// GPU, or a driver that keeps compiling, ends the warmup instead.
const MAX_WARMUP_SECONDS: f32 = 15.0;
/// Arena textures and sky are optional decoration; the character is not.
/// In a hub world, the town's models wait this long without one finishing:
/// they load a few at a time from when the arena is ready, so on a slow
/// connection the whole town takes far longer than this.
const MAX_SCENERY_SECONDS: f32 = 60.0;

/// What the render world saw at the last extraction.
#[derive(Resource, Default, Clone, Copy)]
pub(crate) struct Renderer {
    frame: u64,
    pending: usize,
    pipelines: usize,
    /// Uploads and new pipelines while a warmup watched (`?debug`).
    gpu: crate::loading::GpuLoad,
}

#[derive(Resource, Default)]
pub struct State {
    phase: &'static str,
    ready: bool,
    assets_done: bool,
    timed_out: bool,
    stable: u32,
    seconds: f32,
    elapsed: f32,
    warming: f32,
    last_frame: u64,
    last_pipelines: usize,
    pending: usize,
    hub: HubWarmup,
    /// What the loading screen's bar shows: assets loaded of all, then the
    /// longest quiet run the sweep has reached (never goes back).
    loaded: usize,
    total: usize,
    best: u32,
    /// Busy frames (uploads pending, a new pipeline, a stall) since the
    /// assets were done: the camera keeps turning through the headings on
    /// them, so work outstanding in one direction cannot hold it in another.
    busy: u32,
    /// What loading sent to the GPU, for `?debug` (the user's report of
    /// 2026-12-17: bursts of it starved their audio).
    gpu: crate::loading::GpuLoad,
    /// Pipelines Bevy had when the arena's warmup finished, and how many
    /// more when the hub's first did, for `?debug`.
    arena_pipelines: Option<usize>,
    hub_pipelines: Option<usize>,
}

/// Quiet frames a warmup needs: the four views of the sweep, then home.
const WARM_FRAMES: u32 = SWEEP_VIEWS * FRAMES_PER_VIEW + HOME_FRAMES;

/// The second warmup, for the hub world's town.
#[derive(Default)]
struct HubWarmup {
    /// While in a hub world: its own warmup, run after the arena's.
    warmup: Option<Box<State>>,
    /// A sweep has finished once; later visits only wait for the models.
    warmed: bool,
    /// Models finished when the warmup last saw a change: each one that
    /// finishes restarts its wait for the rest.
    progressed: usize,
    loaded: usize,
    total: usize,
}

impl State {
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// Ends the arena's warmup at once, for tests of what waits on it.
    #[cfg(test)]
    pub(crate) fn finish_for_tests(&mut self) {
        self.ready = true;
        self.phase = "ready";
    }

    /// Whether a hub world's town has loaded and warmed (true outside one).
    pub fn hub_ready(&self) -> bool {
        self.hub.warmup.as_ref().is_none_or(|warmup| warmup.ready)
    }

    /// How far the sweep has got, 0 to 1, for the loading bar.
    fn warm(&self) -> f32 {
        if self.ready {
            1.0
        } else {
            (self.best as f32 / WARM_FRAMES as f32).min(1.0)
        }
    }

    /// Whether either warmup still needs the render world's report (a
    /// loading screen is up).
    pub(crate) fn watching(&self) -> bool {
        !self.ready || !self.hub_ready()
    }

    /// Camera yaw offset while warming up behind the overlay, else `None`.
    pub fn sweep(&self) -> Option<f32> {
        self.own_sweep().or_else(|| {
            self.hub
                .warmup
                .as_ref()
                .and_then(|warmup| warmup.own_sweep())
        })
    }

    fn own_sweep(&self) -> Option<f32> {
        (self.assets_done && !self.ready).then(|| {
            let view = if self.stable > 0 {
                self.stable / FRAMES_PER_VIEW
            } else {
                (self.busy / FRAMES_PER_VIEW) % SWEEP_VIEWS
            };
            if view < SWEEP_VIEWS {
                view as f32 * TAU / SWEEP_VIEWS as f32
            } else {
                0.0
            }
        })
    }

    pub fn json(&self) -> String {
        format!(
            r#"{{"phase":"{}","ready":{},"pending":{},"timedOut":{},"loaded":{},"total":{},"warm":{:.2},"hub":{{"ready":{},"loaded":{},"total":{},"warm":{:.2},"pending":{},"timedOut":{}}},"gpu":{}}}"#,
            if self.phase.is_empty() {
                "assets"
            } else {
                self.phase
            },
            self.ready,
            self.pending,
            self.timed_out,
            self.loaded,
            self.total,
            self.warm(),
            self.hub_ready(),
            self.hub.loaded,
            self.hub.total,
            self.hub.warmup.as_ref().map_or(1.0, |warmup| warmup.warm()),
            // For `?debug`: what the hub's warmup waits on, and whether it
            // gave up waiting.
            self.hub.warmup.as_ref().map_or(0, |warmup| warmup.pending),
            self.hub
                .warmup
                .as_ref()
                .is_some_and(|warmup| warmup.timed_out),
            self.gpu.json(),
        )
    }

    /// Notes how many pipelines Bevy had (`pipelines`) when each warmup first
    /// finished; the hub's counts from the arena's.
    fn count_pipelines(&mut self, pipelines: usize) {
        if self.ready && self.arena_pipelines.is_none() {
            self.arena_pipelines = Some(pipelines);
        }
        if self.hub.warmed && self.hub_pipelines.is_none() {
            self.hub_pipelines = Some(pipelines.saturating_sub(self.arena_pipelines.unwrap_or(0)));
        }
    }

    /// Advance the hub's warmup: `in_hub` while the scene is a hub world,
    /// with `loaded` of its `total` models loaded (or failed). It starts
    /// once the arena's own warmup is done, so the two sweeps never fight.
    fn advance_hub(
        &mut self,
        in_hub: bool,
        (loaded, total): (usize, usize),
        render: Renderer,
        dt: f32,
    ) {
        self.hub.loaded = loaded;
        self.hub.total = total;
        if !in_hub {
            self.hub.warmup = None;
            return;
        }
        let warmup = self.hub.warmup.get_or_insert_default();
        if !self.ready || warmup.ready {
            return;
        }
        let models_done = loaded >= total;
        // The models' time limit counts from the last one to finish, not
        // from entering: a town still arriving a few at a time is not stuck.
        if loaded != self.hub.progressed {
            self.hub.progressed = loaded;
            warmup.elapsed = 0.0;
        }
        if self.hub.warmed {
            // Pipelines and uploads stay from the first visit.
            if models_done {
                warmup.ready = true;
                warmup.phase = "ready";
            }
            return;
        }
        warmup.advance(true, models_done, render, dt);
        if warmup.ready {
            self.hub.warmed = true;
        }
    }

    fn advance(&mut self, character_done: bool, scenery_done: bool, render: Renderer, dt: f32) {
        if self.ready {
            return;
        }
        // A frame longer than 0.1 s is never a settled one, but its time
        // still counts toward the limits below, capped at 0.1 s so a tab
        // hidden and shown again adds only that. Otherwise a machine that
        // manages only a few frames a second would wait behind the overlay
        // for ever.
        let counted = if dt.is_finite() && dt > 0.0 {
            dt.min(0.1)
        } else {
            0.0
        };
        let dt = if dt.is_finite() && (0.0..=0.1).contains(&dt) {
            dt
        } else {
            0.0
        };
        self.elapsed += counted;
        self.pending = render.pending;
        let fresh = render.frame != self.last_frame;
        let compiled = render.pipelines != self.last_pipelines;
        self.last_frame = render.frame;
        self.last_pipelines = render.pipelines;
        self.assets_done = character_done && (scenery_done || self.elapsed > MAX_SCENERY_SECONDS);
        if !self.assets_done {
            self.phase = "assets";
            self.stable = 0;
            self.seconds = 0.0;
            return;
        }
        self.warming += counted;
        if self.warming > MAX_WARMUP_SECONDS {
            self.ready = true;
            self.timed_out = true;
            self.phase = "ready";
            return;
        }
        if !fresh {
            return;
        }
        if render.pending > 0 || compiled || render.pipelines == 0 || dt == 0.0 {
            self.busy += 1;
            self.stable = 0;
            self.seconds = 0.0;
            self.phase = "render";
            return;
        }
        self.phase = "warming";
        self.stable += 1;
        self.best = self.best.max(self.stable);
        self.seconds += dt;
        if self.stable >= WARM_FRAMES && self.seconds >= SETTLE_SECONDS {
            self.ready = true;
            self.phase = "ready";
        }
    }
}

pub struct StartupPlugin;
impl Plugin for StartupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<State>().init_resource::<Renderer>();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, inspect_renderer);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update(
    mut state: ResMut<State>,
    render: Res<Renderer>,
    time: Res<Time>,
    character: Res<crate::character::CharacterModel>,
    textures: Res<crate::textures::ArenaTextures>,
    sky: Res<crate::sky::Sky>,
    hub: Option<Res<crate::hub::Hub>>,
    hub_assets: Option<Res<crate::hub::HubAssets>>,
    server: Res<AssetServer>,
    mips: Option<Res<crate::textures::MipQueue>>,
    gate: Option<Res<crate::pipeline_pacing::PipelineGate>>,
) {
    let (textures_loaded, textures_total) = textures.progress();
    let character_done = character.status() != "loading";
    state.loaded = textures_loaded + usize::from(sky.ready()) + usize::from(character_done);
    state.total = textures_total + 2;
    state.advance(
        character_done,
        textures.ready() && sky.ready(),
        *render,
        time.delta_secs(),
    );
    let (loaded, total) = hub_assets.map_or((0, 0), |assets| {
        let (loaded, total) = assets.progress(&server);
        // And the hub's own sky.
        (loaded + usize::from(sky.dusk_ready()), total + 1)
    });
    // A model still waiting for mips is not done: they upload again after.
    let progress = if mips.is_none_or(|mips| mips.is_empty()) {
        (loaded, total)
    } else {
        (loaded.min(total.saturating_sub(1)), total)
    };
    state.advance_hub(
        hub.is_some_and(|hub| hub.active()),
        progress,
        *render,
        time.delta_secs(),
    );
    state.count_pipelines(render.pipelines);
    state.gpu = render.gpu;
    state.gpu.arena_pipelines = state.arena_pipelines.unwrap_or(0) as u64;
    state.gpu.hub_pipelines = state.hub_pipelines.unwrap_or(0) as u64;
    if let Some(gate) = gate {
        (state.gpu.variants, state.gpu.max_frame_variants) = gate.variants();
    }
}

/// Read render state during extraction, when MainWorld is accessible: GPU
/// meshes for every spawned mesh, GPU images for every material/sky texture,
/// and the pipeline cache, including pipelines still waiting to compile.
fn inspect_renderer(
    mut main: ResMut<MainWorld>,
    pipelines: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    meshes: Res<RenderAssets<RenderMesh>>,
    uploads: Option<Res<crate::loading::FrameUploads>>,
    mut watched: Local<bool>,
) {
    if !main.get_resource::<State>().is_some_and(State::watching) {
        *watched = false;
        return;
    }
    let mut mesh_query = main.query::<&Mesh3d>();
    let required_meshes: HashSet<_> = mesh_query.iter(&main).map(|m| m.0.id()).collect();
    let mut required_images = HashSet::new();
    for (_, material) in main.resource::<Assets<StandardMaterial>>().iter() {
        for handle in [
            &material.base_color_texture,
            &material.normal_map_texture,
            &material.metallic_roughness_texture,
            &material.occlusion_texture,
            &material.emissive_texture,
        ]
        .into_iter()
        .flatten()
        {
            required_images.insert(handle.id());
        }
    }
    let mut sky_query = main.query::<&Skybox>();
    for sky in sky_query.iter(&main) {
        if let Some(image) = &sky.image {
            required_images.insert(image.id());
        }
    }
    // Meshes the pipeline pacing still holds off screen.
    let held = main
        .get_resource::<crate::pipeline_pacing::PipelineGate>()
        .map_or(0, |gate| gate.held());
    let pending = held
        + pipelines.waiting_pipelines().count()
        + required_meshes
            .iter()
            .filter(|id| meshes.get(**id).is_none())
            .count()
        + required_images
            .iter()
            .filter(|id| images.get(**id).is_none())
            .count();
    let mut report = main.resource_mut::<Renderer>();
    report.frame += 1;
    report.pending = pending;
    // The last render frame's: pipelines are created all at once in it. Not
    // after frames nobody watched (between the arena and the hub).
    let count = pipelines.pipelines().count();
    let created = crate::loading::new_pipelines(watched.then_some(report.pipelines), count);
    *watched = true;
    report.pipelines = count;
    report
        .gpu
        .add(uploads.as_deref().copied().unwrap_or_default(), created);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(state: &mut State, render: &mut Renderer, frames: u32) {
        for _ in 0..frames {
            render.frame += 1;
            state.advance(true, true, *render, DT);
        }
    }

    #[test]
    fn waits_for_assets_gpu_uploads_and_a_full_quiet_sweep() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            ..default()
        };
        for _ in 0..100 {
            render.frame += 1;
            state.advance(false, true, render, DT);
        }
        assert!(!state.ready());
        assert_eq!(state.sweep(), None, "no sweep before the character loads");
        render.pending = 1;
        run(&mut state, &mut render, 100);
        assert!(!state.ready());
        render.pending = 0;
        // The sweep visits four headings, then settles on the home view.
        let mut headings = Vec::new();
        while !state.ready() {
            headings.push(state.sweep().unwrap());
            run(&mut state, &mut render, 1);
        }
        assert_eq!(state.sweep(), None);
        let mut distinct = headings.clone();
        distinct.dedup();
        let mut expected: Vec<f32> = (0..SWEEP_VIEWS)
            .map(|view| view as f32 * TAU / SWEEP_VIEWS as f32)
            .collect();
        expected.push(0.0);
        assert_eq!(distinct, expected);
        assert!(state.json().contains(r#""ready":true"#));
        assert!(state.json().contains(r#""warm":1.00"#), "{}", state.json());
        // What loading sent to the GPU rides along for `?debug`.
        let json: serde_json::Value = serde_json::from_str(&state.json()).unwrap();
        assert_eq!(json["gpu"]["maxFrameBytes"], 0);
        assert_eq!(json["gpu"]["maxFramePipelines"], 0);
        assert!(!state.timed_out);
        state.advance(false, false, Renderer::default(), DT);
        assert!(
            state.ready(),
            "later graphics changes must not re-lock startup"
        );
    }

    #[test]
    fn counts_the_pipelines_each_warmup_left() {
        let mut state = State::default();
        state.count_pipelines(10);
        assert_eq!(state.arena_pipelines, None, "not before the arena is ready");
        state.finish_for_tests();
        state.count_pipelines(40);
        state.count_pipelines(55);
        assert_eq!(state.arena_pipelines, Some(40));
        assert_eq!(state.hub_pipelines, None);
        state.hub.warmed = true;
        state.count_pipelines(52);
        state.count_pipelines(70);
        assert_eq!(state.hub_pipelines, Some(12), "the hub's own, once");
    }

    #[test]
    fn the_hub_waits_for_its_models_and_a_sweep_once_then_only_for_models() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            ..default()
        };
        let hub = |state: &mut State, render: &mut Renderer, progress, frames: u32| {
            for _ in 0..frames {
                render.frame += 1;
                state.advance(true, true, *render, DT);
                state.advance_hub(true, progress, *render, DT);
            }
        };
        assert!(
            state.hub_ready(),
            "outside a hub world there is nothing to wait for"
        );
        // Entered before the arena's own warmup ends: that one sweeps first.
        hub(&mut state, &mut render, (3, 10), 1);
        assert!(!state.ready() && !state.hub_ready());
        hub(&mut state, &mut render, (3, 10), 200);
        assert!(state.ready());
        assert!(!state.hub_ready(), "models still loading");
        assert_eq!(state.sweep(), None, "no sweep before the models load");
        assert!(
            state
                .json()
                .contains(r#""hub":{"ready":false,"loaded":3,"total":10,"warm":0.00,"pending":0,"timedOut":false}"#)
        );
        // Loaded: the town is swept like the arena, then ready.
        hub(&mut state, &mut render, (10, 10), 1);
        assert!(state.sweep().is_some());
        hub(&mut state, &mut render, (10, 10), 200);
        assert!(state.hub_ready());
        assert_eq!(state.sweep(), None);
        // Leaving and coming back waits only for the models, without a sweep.
        state.advance_hub(false, (10, 10), render, DT);
        hub(&mut state, &mut render, (9, 10), 50);
        assert!(!state.hub_ready());
        assert_eq!(state.sweep(), None);
        hub(&mut state, &mut render, (10, 10), 1);
        assert!(state.hub_ready());
    }

    #[test]
    fn a_town_arriving_slowly_holds_the_cover_but_a_stalled_one_does_not() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            ..default()
        };
        let mut hub = |state: &mut State, progress, seconds: f32| {
            for _ in 0..(seconds / DT) as u32 {
                render.frame += 1;
                state.advance(true, true, render, DT);
                state.advance_hub(true, progress, render, DT);
            }
        };
        hub(&mut state, (0, 10), 10.0);
        assert!(state.ready());
        // One model every 50 s: far past the 60 s limit in all, but never
        // 60 s without progress, so the cover waits and nothing is swept.
        for loaded in 1..10 {
            hub(&mut state, (loaded, 10), 50.0);
            assert!(!state.hub_ready(), "{loaded} of 10");
            assert_eq!(state.hub.warmup.as_ref().unwrap().phase, "assets");
        }
        hub(&mut state, (10, 10), 30.0);
        assert!(state.hub_ready());
        assert!(!state.hub.warmup.as_ref().unwrap().timed_out);
        // A model that never finishes does not trap the player: 60 s with
        // no progress and the town is swept with what has arrived.
        let mut state = State::default();
        hub(&mut state, (0, 10), 10.0);
        hub(&mut state, (4, 10), 59.0);
        assert_eq!(state.hub.warmup.as_ref().unwrap().phase, "assets");
        hub(&mut state, (4, 10), 30.0);
        assert!(state.hub_ready());
    }

    #[test]
    fn a_new_pipeline_restarts_the_sweep_and_stale_reports_do_not_count() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            ..default()
        };
        run(&mut state, &mut render, 2 * FRAMES_PER_VIEW + 1);
        assert_eq!(state.sweep(), Some(2.0 * TAU / SWEEP_VIEWS as f32));
        // A view revealed a new shader variant: start over from the first view.
        render.pipelines += 1;
        run(&mut state, &mut render, 1);
        assert_eq!(state.sweep(), Some(0.0));
        assert_eq!(state.stable, 0);
        // Repeated reports of the same render frame cannot advance readiness.
        for _ in 0..200 {
            state.advance(true, true, render, DT);
        }
        assert!(!state.ready());
        assert_eq!(state.stable, 0);
    }

    #[test]
    fn the_camera_keeps_turning_through_every_heading_while_work_is_pending() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            pending: 1,
            ..default()
        };
        let mut seen = HashSet::new();
        for _ in 0..SWEEP_VIEWS * FRAMES_PER_VIEW {
            seen.insert(state.sweep().map(f32::to_bits));
            run(&mut state, &mut render, 1);
        }
        seen.remove(&None);
        assert_eq!(seen.len(), SWEEP_VIEWS as usize, "every heading drawn");
        assert!(!state.ready());
    }

    #[test]
    fn stuck_gpu_work_or_missing_scenery_cannot_trap_the_player() {
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            pending: 1,
            ..default()
        };
        let frames = (MAX_WARMUP_SECONDS / DT) as u32 + 2;
        run(&mut state, &mut render, frames);
        assert!(state.ready());
        assert!(state.json().contains(r#""timedOut":true"#));
        // Scenery that never loads stops blocking after its own limit.
        let mut state = State::default();
        let mut render = Renderer {
            pipelines: 3,
            ..default()
        };
        for _ in 0..((MAX_SCENERY_SECONDS / 0.1) as u32 + 2) {
            render.frame += 1;
            state.advance(true, false, render, 0.1);
        }
        assert!(state.sweep().is_some());
        // Frames too slow to count as settled still reach the limit.
        let mut state = State::default();
        for frame in 0..((MAX_WARMUP_SECONDS / 0.1) as u32 + 2) {
            render.frame += 1;
            state.advance(true, true, render, 0.3);
            assert!(frame > 100 || !state.ready(), "slow frames never settle");
        }
        assert!(state.ready());
        assert!(state.json().contains(r#""timedOut":true"#));
        // The character, unlike scenery, is always waited for.
        let mut state = State::default();
        for _ in 0..2000 {
            render.frame += 1;
            state.advance(false, true, render, 0.1);
        }
        assert!(!state.ready());
    }
}
