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
//!
//! That cap also lets one whole texture through however large it is, and the
//! spell effects' arrays are far larger than any other (about 40 and
//! 107 MiB). They are made empty and filled a mip level at a time instead,
//! through [`LayerQueue`], within the same cap.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderSystems,
    mesh::{RenderMesh, allocator::MeshAllocatorSettings},
    render_asset::{
        ExtractedAssets, RenderAsset, RenderAssetBytesPerFrameLimiter, RenderAssets, prepare_assets,
    },
    render_resource::{
        Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    },
    renderer::RenderQueue,
    slab_allocator::SlabAllocatorSettings,
    texture::GpuImage,
};

pub(crate) static LOADING: crate::live::Data<Settings> = crate::live::Data::new(
    "assets/data/loading.toml",
    include_str!("../../../assets/data/loading.toml"),
    Settings::parse,
);

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    hub_models_after_arena: bool,
    hub_models_at_once: usize,
    compressed_textures: bool,
    mip_budget_ms: u64,
    texture_upload_kib_per_frame: usize,
    sharpen_kib_per_frame: usize,
    sharpen_kib_per_frame_webgl2: usize,
    mesh_slab_start_mib: u64,
    mesh_slab_growth: f64,
    pipelines_at_once: u32,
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
        if settings.pipelines_at_once > 16 {
            return Err(format!(
                "pipelines_at_once must be at most 16, not {}",
                settings.pipelines_at_once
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
        LOADING.get()
    }

    /// Whether hub models wait for the arena's loading screen to finish.
    pub(crate) fn hub_models_after_arena(&self) -> bool {
        self.hub_models_after_arena
    }

    /// Whether to fetch the compressed copies of textures (`gpu_textures`).
    pub(crate) fn compressed_textures(&self) -> bool {
        self.compressed_textures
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

    /// Render pipelines the browser compiles beside the frames at once while
    /// a loading screen is up; 0 compiles each as it comes.
    pub(crate) fn pipelines_at_once(&self) -> u32 {
        self.pipelines_at_once
    }

    /// Texture bytes a frame may send to the GPU, or `None` for no limit.
    pub(crate) fn texture_bytes_per_frame(&self) -> Option<usize> {
        (self.texture_upload_kib_per_frame > 0)
            .then(|| self.texture_upload_kib_per_frame.saturating_mul(1024))
    }

    /// Bytes a frame may send of a texture sharpened while somebody plays
    /// (`sharpen`), or `None` for all of it at once.
    pub(crate) fn sharpen_bytes_per_frame(&self) -> Option<usize> {
        let kib = if crate::graphics::webgl2() {
            self.sharpen_kib_per_frame_webgl2
        } else {
            self.sharpen_kib_per_frame
        };
        (kib > 0).then(|| kib.saturating_mul(1024))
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

/// One layer of an array texture on its way to the GPU: square, RGBA8, its
/// mip levels one after the other from the largest.
struct Layer {
    /// Kept alive until the layer is in it.
    array: Handle<Image>,
    layer: u32,
    side: u32,
    levels: u32,
    data: Vec<u8>,
    /// The next level to write, and where in `data` it starts.
    level: u32,
    at: usize,
}

/// One mip level of one layer, as it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part {
    layer: u32,
    level: u32,
    side: u32,
}

/// Layers waiting to be written into array textures made without data,
/// oldest first; the main and the render world share it. A whole level goes
/// at a time, so the driver never has to clear a level written in part.
#[derive(Resource, Clone, Default)]
pub(crate) struct LayerQueue(Arc<Mutex<VecDeque<Layer>>>);

impl LayerQueue {
    fn get(&self) -> std::sync::MutexGuard<'_, VecDeque<Layer>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues `layer` of `array`, `side` texels across and `levels` deep.
    pub(crate) fn push(
        &self,
        array: &Handle<Image>,
        layer: u32,
        (side, levels): (u32, u32),
        data: Vec<u8>,
    ) {
        self.get().push_back(Layer {
            array: array.clone(),
            layer,
            side,
            levels,
            data,
            level: 0,
            at: 0,
        });
    }

    /// Whether a frame's worth or more waits: what makes layers rests until
    /// it does not, so they never pile up in memory.
    pub(crate) fn full(&self) -> bool {
        let waiting: usize = self.get().iter().map(|l| l.data.len() - l.at).sum();
        waiting
            >= Settings::get()
                .texture_bytes_per_frame()
                .unwrap_or(usize::MAX)
    }

    /// Whether any of `array` has yet to be written.
    pub(crate) fn waiting(&self, array: &Handle<Image>) -> bool {
        self.get().iter().any(|layer| layer.array == *array)
    }

    /// Hands `write` the next levels until the frame, having sent `spent`
    /// bytes already, would pass `cap`; a frame that has sent nothing sends
    /// one, however large. Stops at an array `write` finds not made yet
    /// (false). The bytes the frame has sent by then.
    fn send(
        &self,
        mut spent: usize,
        cap: Option<usize>,
        mut write: impl FnMut(&Handle<Image>, Part, &[u8]) -> bool,
    ) -> usize {
        let mut queue = self.get();
        while let Some(layer) = queue.front_mut() {
            let side = (layer.side >> layer.level).max(1);
            let size = side as usize * side as usize * 4;
            if spent > 0 && cap.is_some_and(|cap| spent + size > cap) {
                break;
            }
            let part = Part {
                layer: layer.layer,
                level: layer.level,
                side,
            };
            if !write(&layer.array, part, &layer.data[layer.at..][..size]) {
                break;
            }
            spent += size;
            layer.at += size;
            layer.level += 1;
            if layer.level == layer.levels {
                queue.pop_front();
            }
        }
        spent
    }
}

#[cfg(test)]
impl LayerQueue {
    /// Sends one frame's worth, as if the renderer had.
    pub(crate) fn send_a_frame(&self) -> usize {
        let cap = Settings::get().texture_bytes_per_frame();
        self.send(0, cap, |_, _, _| true)
    }

    /// Sends all there is, its texels to the end of `sent`.
    pub(crate) fn drain_for_tests(&self, sent: &mut Vec<u8>) {
        self.send(0, None, |_, _, texels| {
            sent.extend_from_slice(texels);
            true
        });
    }
}

/// Writes waiting layers with what the frame's other textures left of the
/// cap.
fn write_layers(
    cap: Res<TextureCap>,
    layers: Res<LayerQueue>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
    mut limiter: ResMut<RenderAssetBytesPerFrameLimiter>,
) {
    let spent = limiter.bytes_written.get_mut();
    *spent = layers.send(*spent, cap.0, |array, part, data| {
        let Some(image) = images.get(array) else {
            return false;
        };
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &image.texture,
                mip_level: part.level,
                origin: Origin3d {
                    z: part.layer,
                    ..default()
                },
                aspect: TextureAspect::All,
            },
            data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(part.side * 4),
                rows_per_image: Some(part.side),
            },
            Extent3d {
                width: part.side,
                height: part.side,
                depth_or_array_layers: 1,
            },
        );
        true
    });
}

/// The cap for this frame's textures, from the settings.
#[derive(Resource, Clone, Copy)]
struct TextureCap(Option<usize>);

pub(crate) struct GpuPacingPlugin;

impl Plugin for GpuPacingPlugin {
    fn build(&self, app: &mut App) {
        let settings = *Settings::get();
        let layers = LayerQueue::default();
        app.insert_resource(layers.clone());
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            // Replaces Bevy's defaults: its allocator reads these each frame.
            .insert_resource(settings.mesh_allocator())
            .insert_resource(TextureCap(settings.texture_bytes_per_frame()))
            .insert_resource(layers)
            .init_resource::<FrameUploads>()
            .add_systems(
                Render,
                (
                    cap_textures
                        .in_set(RenderSystems::PrepareAssets)
                        .before(prepare_assets::<GpuImage>),
                    write_layers
                        .in_set(RenderSystems::PrepareAssets)
                        .after(prepare_assets::<GpuImage>),
                    uncap_before_meshes
                        .in_set(RenderSystems::PrepareAssets)
                        .after(write_layers)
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
pub(crate) fn uncap_before_meshes(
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
                 compressed_textures = true\n\
                 texture_upload_kib_per_frame = {kib}\nsharpen_kib_per_frame = 4096\nsharpen_kib_per_frame_webgl2 = 1024\n\
                 mesh_slab_start_mib = {start}\nmesh_slab_growth = {growth}\n\
                 pipelines_at_once = 2\npipeline_variants_per_frame = 1\npipeline_variant_rest_frames = 2\n"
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
        // 0 pipelines beside the frames is the switch; a crowd is a mistake.
        for (count, fine) in [(0, true), (16, true), (17, false)] {
            let data = text("2.0", "4", "8192").replace(
                "pipelines_at_once = 2",
                &format!("pipelines_at_once = {count}"),
            );
            assert_eq!(Settings::parse(&data).is_ok(), fine, "{count}");
        }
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
    fn array_layers_go_a_level_at_a_time_within_the_cap() {
        let queue = LayerQueue::default();
        let mut images = Assets::<Image>::default();
        let (first, second) = (images.add(Image::default()), images.add(Image::default()));
        // Two layers of 8 x 8 texels, two levels deep: 256 and 64 bytes.
        for layer in 0..2 {
            queue.push(&first, layer, (8, 2), vec![layer as u8; 320]);
        }
        queue.push(&second, 0, (2, 1), vec![7; 16]);
        let frame = |spent: usize, cap: Option<usize>| {
            let mut sent = Vec::new();
            let spent = queue.send(spent, cap, |_, part, data| {
                assert_eq!(data.len(), (part.side * part.side * 4) as usize);
                sent.push((part.layer, part.level, data[0]));
                true
            });
            (spent, sent)
        };
        // A frame that sent other textures leaves what does not fit; one
        // that sent none sends a level, even past the cap.
        assert_eq!(frame(50, Some(300)), (50, vec![]));
        assert_eq!(frame(0, Some(100)), (256, vec![(0, 0, 0)]));
        assert!(queue.waiting(&first) && queue.waiting(&second));
        assert_eq!(
            frame(0, Some(320)),
            (320, vec![(0, 1, 0), (1, 0, 1)]),
            "levels and layers share a frame while they fit"
        );
        // An array the renderer has not made yet waits, and loses nothing.
        assert_eq!(queue.send(0, None, |_, _, _| false), 0);
        assert!(queue.waiting(&first));
        assert_eq!(frame(0, None), (80, vec![(1, 1, 1), (0, 0, 7)]));
        assert!(!queue.waiting(&first) && !queue.waiting(&second));
        assert_eq!(frame(0, None), (0, vec![]));
    }

    #[test]
    fn a_frames_worth_of_layers_is_enough_to_wait() {
        let queue = LayerQueue::default();
        assert!(!queue.full());
        let cap = Settings::get().texture_bytes_per_frame().unwrap();
        queue.push(&Handle::default(), 0, (2048, 1), vec![0; 2048 * 2048 * 4]);
        assert!(2048 * 2048 * 4 >= cap && queue.full());
        queue.send(0, Some(cap), |_, _, _| true);
        assert!(!queue.full());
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
