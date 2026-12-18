//! How the client spreads its loading out, from `assets/data/loading.toml`
//! (presentation only), and the GPU side of that: texture uploads capped per
//! frame and mesh buffers that grow in a few large steps.
//!
//! The user's report of 2026-12-17: their PC's audio crackled in every app
//! while the game loaded. LatencyMon put it on the GPU driver: tens of
//! thousands of deferred procedure calls from `nvlddmkm.sys` and
//! `dxgkrnl.sys`, the longest about a millisecond, starving their USB audio
//! interface. New GPU textures and buffers are that driver work, and Bevy
//! sends every texture that finished loading in a frame to the GPU in that
//! frame.
//!
//! Only textures are capped. Bevy 0.20's cap (`RenderAssetBytesPerFrame`)
//! also holds back meshes, and meshes it held back were never drawn: the
//! hub's floor, the player and the dummies vanished when it was tried on
//! 2026-12-11. Its mesh allocator writes every mesh's data to the GPU when
//! the mesh arrives anyway, so holding meshes back spread nothing. The cap
//! is therefore switched on just before textures are prepared and off again
//! before meshes.
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderSystems,
    mesh::{RenderMesh, allocator::MeshAllocatorSettings},
    render_asset::{ExtractedAssets, RenderAsset, RenderAssetBytesPerFrameLimiter, prepare_assets},
    slab_allocator::SlabAllocatorSettings,
    texture::GpuImage,
};

const LOADING_TOML: &str = include_str!("../../../assets/data/loading.toml");

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    hub_models_after_arena: bool,
    hub_models_at_once: usize,
    mip_budget_ms: u64,
    texture_upload_kib_per_frame: usize,
    mesh_slab_start_mib: u64,
    mesh_slab_growth: f64,
    pipeline_variants_per_frame: usize,
    pipeline_variant_rest_frames: u32,
}

impl Settings {
    fn parse(text: &str) -> Result<Self, String> {
        let settings: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        if !(settings.mesh_slab_growth > 1.0 && settings.mesh_slab_growth <= 4.0) {
            return Err(format!(
                "mesh_slab_growth must be over 1 and at most 4, not {}",
                settings.mesh_slab_growth
            ));
        }
        if settings.mip_budget_ms == 0 {
            return Err("mip_budget_ms must be at least 1".into());
        }
        if settings.pipeline_variant_rest_frames > 60 {
            return Err(format!(
                "pipeline_variant_rest_frames must be at most 60, not {}",
                settings.pipeline_variant_rest_frames
            ));
        }
        if !(1..=256).contains(&settings.mesh_slab_start_mib) {
            return Err(format!(
                "mesh_slab_start_mib must be 1 to 256, not {}",
                settings.mesh_slab_start_mib
            ));
        }
        Ok(settings)
    }

    /// The shipped settings.
    pub(crate) fn get() -> &'static Self {
        static SETTINGS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        SETTINGS
            .get_or_init(|| Self::parse(LOADING_TOML).expect("assets/data/loading.toml is valid"))
    }

    /// Whether hub models wait for the arena's loading screen to finish.
    pub(crate) fn hub_models_after_arena(&self) -> bool {
        self.hub_models_after_arena
    }

    /// Time a frame may spend making texture mips.
    pub(crate) fn mip_budget(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.mip_budget_ms)
    }

    /// Hub models loading at once (at least 1).
    pub(crate) fn hub_models_at_once(&self) -> usize {
        self.hub_models_at_once.max(1)
    }

    /// New mesh and material variants a loading screen lets appear in one
    /// frame, and the frames to rest after, or `None` to let all appear.
    pub(crate) fn variant_pacing(&self) -> Option<(usize, u32)> {
        (self.pipeline_variants_per_frame > 0).then_some((
            self.pipeline_variants_per_frame,
            self.pipeline_variant_rest_frames,
        ))
    }

    /// Texture bytes a frame may send to the GPU, or `None` for no limit.
    fn texture_bytes_per_frame(&self) -> Option<usize> {
        (self.texture_upload_kib_per_frame > 0)
            .then(|| self.texture_upload_kib_per_frame.saturating_mul(1024))
    }

    fn mesh_allocator(&self) -> MeshAllocatorSettings {
        MeshAllocatorSettings {
            slab_allocator_settings: SlabAllocatorSettings {
                min_slab_size: self.mesh_slab_start_mib * 1024 * 1024,
                growth_factor: self.mesh_slab_growth,
                ..default()
            },
            ..default()
        }
    }
}

/// What the render world sent to the GPU in its last frame, for the
/// loading report (`startup::inspect_renderer`).
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FrameUploads {
    /// Texture data written (or, with no limit, about to be).
    pub(crate) texture_bytes: u64,
    /// Vertex and index data of the meshes that arrived.
    pub(crate) mesh_bytes: u64,
}

/// The cap for this frame's textures, from the settings.
#[derive(Resource, Clone, Copy)]
struct TextureCap(Option<usize>);

pub(crate) struct GpuPacingPlugin;

impl Plugin for GpuPacingPlugin {
    fn build(&self, app: &mut App) {
        let settings = *Settings::get();
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            // Replaces Bevy's defaults: its allocator reads these each frame.
            .insert_resource(settings.mesh_allocator())
            .insert_resource(TextureCap(settings.texture_bytes_per_frame()))
            .init_resource::<FrameUploads>()
            .add_systems(
                Render,
                (
                    cap_textures
                        .in_set(RenderSystems::PrepareAssets)
                        .before(prepare_assets::<GpuImage>),
                    uncap_before_meshes
                        .in_set(RenderSystems::PrepareAssets)
                        .after(prepare_assets::<GpuImage>)
                        .before(prepare_assets::<RenderMesh>),
                ),
            );
    }
}

/// Starts this frame's texture budget. The main world's
/// `RenderAssetBytesPerFrame` stays unset, so Bevy's own reset at the end of
/// the frame does nothing and this one counts.
fn cap_textures(cap: Res<TextureCap>, mut limiter: ResMut<RenderAssetBytesPerFrameLimiter>) {
    // With no limit, still count (for the report) but never run out.
    limiter.max_bytes = Some(cap.0.unwrap_or(usize::MAX));
    *limiter.bytes_written.get_mut() = 0;
}

/// Records what the textures sent and what the arriving meshes hold, then
/// lifts the cap so meshes are never held back.
fn uncap_before_meshes(
    mut limiter: ResMut<RenderAssetBytesPerFrameLimiter>,
    meshes: Res<ExtractedAssets<RenderMesh>>,
    mut uploads: ResMut<FrameUploads>,
) {
    *uploads = FrameUploads {
        texture_bytes: *limiter.bytes_written.get_mut() as u64,
        mesh_bytes: meshes
            .extracted
            .iter()
            .filter_map(|(_, mesh)| RenderMesh::byte_len(mesh))
            .sum::<usize>() as u64,
    };
    limiter.max_bytes = None;
}

/// The most and the total sent to the GPU while a loading screen was up, and
/// the most pipelines created in one frame: `?debug`'s `loading.gpu`. With
/// them, the pipelines Bevy had when each loading screen finished (the hub's
/// counted from the arena's) and the new mesh and material variants the
/// pacing showed, with the most in one frame (`pipeline_pacing`).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GpuLoad {
    pub(crate) max_frame_bytes: u64,
    pub(crate) total_bytes: u64,
    pub(crate) max_frame_pipelines: u64,
    pub(crate) arena_pipelines: u64,
    pub(crate) hub_pipelines: u64,
    pub(crate) variants: u64,
    pub(crate) max_frame_variants: u64,
}

impl GpuLoad {
    /// Adds one render frame's uploads and newly created pipelines.
    pub(crate) fn add(&mut self, uploads: FrameUploads, new_pipelines: u64) {
        let bytes = uploads.texture_bytes + uploads.mesh_bytes;
        self.max_frame_bytes = self.max_frame_bytes.max(bytes);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.max_frame_pipelines = self.max_frame_pipelines.max(new_pipelines);
    }

    pub(crate) fn json(&self) -> String {
        format!(
            r#"{{"maxFrameBytes":{},"totalBytes":{},"maxFramePipelines":{},"arenaPipelines":{},"hubPipelines":{},"variants":{},"maxFrameVariants":{}}}"#,
            self.max_frame_bytes,
            self.total_bytes,
            self.max_frame_pipelines,
            self.arena_pipelines,
            self.hub_pipelines,
            self.variants,
            self.max_frame_variants,
        )
    }
}

/// Pipelines created since the last report, from the pipeline cache's count
/// then (`None` when no report was made in the frame before: the frames
/// between are not one frame's) and now.
pub(crate) fn new_pipelines(before: Option<usize>, now: usize) -> u64 {
    before.map_or(0, |before| now.saturating_sub(before) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn the_shipped_settings_spread_textures_and_grow_mesh_buffers_in_few_steps() {
        let settings = Settings::get();
        assert!((1..=8).contains(&settings.hub_models_at_once()));
        // The 2026-12-14 limits are data. Relaxing them (2026-12-17: the hub
        // alongside the arena, four models at once) brought the crackle
        // back near the end of the hub's load, so the hub waits again; the
        // mip budget stays a slice of a frame.
        assert!(settings.hub_models_after_arena());
        let mip = settings.mip_budget().as_millis();
        assert!((1..=16).contains(&mip), "{mip}");
        // One new pipeline variant a frame while loading, with a short rest:
        // the trace put one colour-pass pipeline at about 200 ms.
        assert_eq!(settings.variant_pacing(), Some((1, 2)));
        // A few MiB a frame: a handful of textures, never the whole town's.
        let cap = settings.texture_bytes_per_frame().expect("a texture cap");
        assert!((1 << 20..=64 << 20).contains(&cap), "{cap}");
        let mesh = settings.mesh_allocator();
        assert!(mesh.min_slab_size > MeshAllocatorSettings::default().min_slab_size);
        assert!(mesh.growth_factor > MeshAllocatorSettings::default().growth_factor);
        // The town's largest vertex layout, about 77 MiB, grows in five steps
        // or fewer, not Bevy's eleven.
        let steps = |start: f64, growth: f64| {
            let (mut size, mut steps) = (start, 0);
            while size < 77.0 * 1024.0 * 1024.0 {
                size *= growth;
                steps += 1;
            }
            steps
        };
        let default = MeshAllocatorSettings::default();
        assert_eq!(
            steps(default.min_slab_size as f64, default.growth_factor),
            11
        );
        assert!(steps(mesh.min_slab_size as f64, mesh.growth_factor) <= 5);
    }

    #[test]
    fn loading_data_is_checked() {
        let text = |growth: &str, start: &str, kib: &str| {
            format!(
                "hub_models_after_arena = true\nhub_models_at_once = 2\nmip_budget_ms = 6\n\
                 texture_upload_kib_per_frame = {kib}\n\
                 mesh_slab_start_mib = {start}\nmesh_slab_growth = {growth}\n\
                 pipeline_variants_per_frame = 1\npipeline_variant_rest_frames = 2\n"
            )
        };
        assert!(Settings::parse(&text("2.0", "4", "8192")).is_ok());
        // Growth of 1 or less never grows; a zero start is Bevy's error.
        assert!(Settings::parse(&text("1.0", "4", "8192")).is_err());
        assert!(Settings::parse(&text("2.0", "0", "8192")).is_err());
        let no_mips = text("2.0", "4", "8192").replace("mip_budget_ms = 6", "mip_budget_ms = 0");
        assert!(Settings::parse(&no_mips).is_err());
        assert!(Settings::parse(&format!("{}extra = 1\n", text("2.0", "4", "8192"))).is_err());
        let restless = text("2.0", "4", "8192").replace(
            "pipeline_variant_rest_frames = 2",
            "pipeline_variant_rest_frames = 61",
        );
        assert!(Settings::parse(&restless).is_err());
        // 0 variants a frame means no pipeline pacing.
        let unpaced = text("2.0", "4", "8192").replace(
            "pipeline_variants_per_frame = 1",
            "pipeline_variants_per_frame = 0",
        );
        assert_eq!(Settings::parse(&unpaced).unwrap().variant_pacing(), None);
        // 0 KiB means no texture limit.
        let unlimited = Settings::parse(&text("2.0", "4", "0")).unwrap();
        assert_eq!(unlimited.texture_bytes_per_frame(), None);
    }

    #[test]
    fn the_load_report_keeps_the_largest_frame_and_the_total() {
        let mut load = GpuLoad::default();
        let frame = |texture_bytes, mesh_bytes| FrameUploads {
            texture_bytes,
            mesh_bytes,
        };
        load.add(frame(4, 1), 3);
        load.add(frame(10, 2), 1);
        load.add(frame(0, 0), 0);
        assert_eq!(
            load,
            GpuLoad {
                max_frame_bytes: 12,
                total_bytes: 17,
                max_frame_pipelines: 3,
                ..default()
            }
        );
        load.arena_pipelines = 40;
        load.hub_pipelines = 9;
        load.variants = 12;
        load.max_frame_variants = 1;
        assert_eq!(
            load.json(),
            r#"{"maxFrameBytes":12,"totalBytes":17,"maxFramePipelines":3,"arenaPipelines":40,"hubPipelines":9,"variants":12,"maxFrameVariants":1}"#
        );
        // Pipelines made in frames nobody watched (between the two loading
        // screens) are not one frame's.
        assert_eq!(new_pipelines(Some(40), 43), 3);
        assert_eq!(new_pipelines(None, 60), 0);
        assert_eq!(new_pipelines(Some(5), 3), 0);
    }

    #[test]
    fn the_cap_covers_textures_only_and_restarts_each_frame() {
        use bevy::ecs::system::RunSystemOnce;
        use std::sync::atomic::Ordering::Relaxed;
        let mut world = World::new();
        world.insert_resource(TextureCap(Some(100)));
        world.init_resource::<RenderAssetBytesPerFrameLimiter>();
        world.init_resource::<FrameUploads>();
        world.init_resource::<ExtractedAssets<RenderMesh>>();
        world.run_system_once(cap_textures).unwrap();
        {
            let limiter = world.resource::<RenderAssetBytesPerFrameLimiter>();
            assert_eq!(limiter.max_bytes, Some(100));
            // Bevy's `prepare_assets` writes textures while the budget is
            // not spent, so one always goes; here two 4 x 4 ones did.
            let image = Image::new_fill(
                Extent3d {
                    width: 4,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                &[0, 0, 0, 255],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            let bytes = GpuImage::byte_len(&image).unwrap();
            assert_eq!(bytes, 64);
            limiter.bytes_written.fetch_add(2 * bytes, Relaxed);
        }
        // Arriving meshes are counted, and the cap is lifted before them.
        let mesh = Mesh::from(Cuboid::default());
        let mesh_bytes = RenderMesh::byte_len(&mesh).unwrap() as u64;
        world
            .resource_mut::<ExtractedAssets<RenderMesh>>()
            .extracted
            .push((AssetId::default(), mesh));
        world.run_system_once(uncap_before_meshes).unwrap();
        assert_eq!(
            *world.resource::<FrameUploads>(),
            FrameUploads {
                texture_bytes: 128,
                mesh_bytes,
            }
        );
        assert_eq!(
            world
                .resource::<RenderAssetBytesPerFrameLimiter>()
                .max_bytes,
            None
        );
        // The next frame starts a fresh budget.
        world.run_system_once(cap_textures).unwrap();
        let limiter = world.resource::<RenderAssetBytesPerFrameLimiter>();
        assert_eq!(limiter.bytes_written.load(Relaxed), 0);
        // No limit still counts, and never runs out.
        world.insert_resource(TextureCap(None));
        world.run_system_once(cap_textures).unwrap();
        assert_eq!(
            world
                .resource::<RenderAssetBytesPerFrameLimiter>()
                .max_bytes,
            Some(usize::MAX)
        );
    }
}
