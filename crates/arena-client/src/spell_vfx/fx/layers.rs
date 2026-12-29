//! The painted layers and flipbook sheets as texture arrays, their mips made
//! a little each frame.
//!
//! Nothing of them is asked for while the hub loads: they come once it shows,
//! and before a match or practice starts (ADR 0221). The browser takes them a
//! layer at a time, as plain texels the web server sends packed: both PNGs are
//! 250 MB unpacked, and unpacking one on the page's thread would stop the game.

use std::collections::VecDeque;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages};
use bevy::image::{ImageArrayLayout, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::loading::LayerQueue;
use crate::spell_vfx::fx::{EitherBatch, FxMaterial, Shapes, WarpBatch};
use crate::spell_vfx::registry::Registry;

/// Rows of a mip level made between looks at the frame's budget.
const MIP_ROWS: usize = 64;
/// Layers of a stack asked for at once.
const LAYERS_AT_ONCE: usize = 3;
/// Milliseconds a frame may spend on mips while somebody plays; behind a
/// loading screen it is `mip_budget_ms`.
const MIPS_IN_PLAY: std::time::Duration = std::time::Duration::from_millis(2);

/// Mip levels of a flipbook sheet: an 8 × 8 sheet's 256 px cells go down
/// to 8 px, small enough for the farthest puff; on past that its cells
/// would be single pixels that bleed into each other. `fx.wesl` too.
pub(super) const SHEET_LEVELS: u32 = 6;

/// The painted layers and the flipbook sheets on their way, and the
/// mipmapped arrays built from them.
#[derive(Resource, Default)]
pub(crate) struct Layers {
    pub(super) layers: Stack,
    pub(super) sheets: Stack,
    /// Made at once, with clear arrays until the real ones are whole, so
    /// that their pipelines are built behind the first loading screen.
    pub materials: Option<[Handle<FxMaterial>; 2]>,
    /// Asked for ([`fetch`]).
    asked: bool,
}

impl Layers {
    /// Whether every array is in use: until then effects are not drawn, for
    /// they would be drawn wrong.
    pub(crate) fn whole(&self) -> bool {
        self.asked && self.layers.shown && self.sheets.shown
    }

    /// Layers there and layers in all, for the loading screen: the last one
    /// counts once the arrays are in use.
    pub(crate) fn progress(&self) -> (usize, usize) {
        let [painted, sheets] = [&self.layers, &self.sheets].map(|stack| {
            let made = stack.work.as_ref().map_or(0, |work| work.at.0);
            let all = stack.count.max(1);
            (if stack.shown { all } else { made.min(all - 1) }, all)
        });
        (painted.0 + sheets.0, painted.1 + sheets.1)
    }
}

/// One layer of a stack as the build cuts it (`gpu-textures`): square,
/// eight-bit RGBA, its largest level alone.
#[derive(Asset, TypePath)]
pub(crate) struct Texels(pub(super) Vec<u8>);

#[derive(Default, TypePath)]
pub(super) struct TexelsLoader;

impl AssetLoader for TexelsLoader {
    type Asset = Texels;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Texels, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Texels(bytes))
    }

    fn extensions(&self) -> &[&str] {
        &["rgba"]
    }
}

/// `vfx/sheets.png` to `vfx/sheets-03.rgba`: as `arena_textures::layers`.
pub(super) fn layer_path(stack: &str, layer: usize) -> String {
    let stem = stack.strip_suffix(".png").unwrap_or(stack);
    format!("{stem}-{layer:02}.rgba")
}

/// Where a stack's layers come from.
#[derive(Default)]
pub(super) enum Source {
    /// The file names none, or all of it is built.
    #[default]
    None,
    /// The stacked PNG itself, kept: the native labs reload it.
    Image(Handle<Image>),
    /// Cut into layers: the ones asked for, the next to be built first.
    Cut {
        path: String,
        next: usize,
        coming: VecDeque<Handle<Texels>>,
    },
}

/// A stack of layers on its way to a texture array.
#[derive(Default)]
pub(super) struct Stack {
    pub(super) source: Source,
    /// Layers it has, and texels across one.
    pub(super) count: usize,
    pub(super) side: u32,
    pub(super) work: Option<MipWork>,
    /// The array being filled: handed over once every layer is on the GPU.
    pub(super) array: Option<Handle<Image>>,
    pub(super) built: bool,
    /// Its array is in the materials.
    pub(super) shown: bool,
}

impl Stack {
    /// Builds on the array's layers within `over`'s budget, anew whenever
    /// its PNG loads or changes (the lab's reload), and queues each for the
    /// GPU as it is made, resting while enough of them wait; the array, once
    /// all of it is there.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance(
        &mut self,
        changed: &[AssetId<Image>],
        images: &mut Assets<Image>,
        texels: &mut Assets<Texels>,
        server: Option<&AssetServer>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> Option<Handle<Image>> {
        if let Source::Image(source) = &self.source
            && changed.contains(&source.id())
        {
            self.work = None;
            self.array = None;
            self.built = false;
        }
        if !self.built && self.make(images, texels, server, queue, levels, over) {
            self.built = true;
            self.work = None;
            if matches!(self.source, Source::Cut { .. }) {
                self.source = Source::None;
            }
        }
        if !self.built || queue.waiting(self.array.as_ref()?) {
            return None;
        }
        self.array.take()
    }

    /// Makes and queues layers; true once there are none left to make.
    fn make(
        &mut self,
        images: &mut Assets<Image>,
        texels: &mut Assets<Texels>,
        server: Option<&AssetServer>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> bool {
        if self.work.is_none() {
            let work = match &self.source {
                Source::None => return false,
                Source::Image(source) => {
                    let Some(image) = images.get(source) else {
                        return false;
                    };
                    MipWork::new(image, levels)
                }
                Source::Cut { .. } => MipWork::of(self.side, self.count as u32, levels),
            };
            let Some(work) = work else {
                warn!("spell effects: a stacked image could not be made an array");
                return true;
            };
            // Empty: its layers follow, each written as it is made.
            self.array = Some(images.add(work.array(None)));
            self.work = Some(work);
        }
        let (Some(work), Some(array)) = (&mut self.work, &self.array) else {
            return false;
        };
        while !queue.full() {
            let layer = work.at.0;
            let bytes = level_bytes(work.side, 0);
            let from: &[u8] = match &mut self.source {
                // Past the stack's own: a clear one.
                _ if layer >= work.layers => &[],
                Source::None => return false,
                Source::Image(source) => {
                    let data = images.get(&*source).and_then(|image| image.data.as_ref());
                    let Some(data) = data else {
                        return false;
                    };
                    &data[layer * bytes..][..bytes]
                }
                Source::Cut { path, next, coming } => {
                    while let Some(server) = server
                        && *next < work.layers
                        && coming.len() < LAYERS_AT_ONCE
                    {
                        coming.push_back(server.load(layer_path(path, *next)));
                        *next += 1;
                    }
                    let Some(first) = coming.front() else {
                        return false;
                    };
                    let failed = server
                        .and_then(|server| server.get_load_state(first.id()))
                        .is_some_and(|state| state.is_failed());
                    match texels.get(first) {
                        Some(Texels(data)) if data.len() == bytes => data,
                        Some(_) => {
                            warn!("spell effects: layer {layer} of {path} is not {bytes} bytes");
                            &[]
                        }
                        None if failed => {
                            warn!("spell effects: layer {layer} of {path} did not load");
                            &[]
                        }
                        None => return false,
                    }
                }
            };
            if let Some((made, texels)) = work.step(from) {
                queue.push(array, made, (work.side as u32, work.levels), texels);
            }
            if work.at.0 > layer
                && let Source::Cut { coming, .. } = &mut self.source
                && let Some(done) = coming.pop_front()
            {
                texels.remove(&done);
            }
            if work.done() {
                return true;
            }
            if over() {
                break;
            }
        }
        false
    }

    /// Whether nothing is left to do, nor can be.
    pub(super) fn idle(&self) -> bool {
        matches!(self.source, Source::None) && self.array.is_none()
    }
}

/// Asks for the effects' art, once: when the hub shows, or before a match or
/// practice does. The native labs and stills want them from the start.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fetch(
    server: Res<AssetServer>,
    mut layers: ResMut<Layers>,
    mut shapes: ResMut<Shapes>,
    startup: Option<Res<crate::startup::State>>,
    hub: Option<Res<crate::hub::Hub>>,
    package: Option<Res<crate::map_package::Package>>,
    practice: Option<Res<crate::Practice>>,
    preview: Option<Res<crate::appearance::Preview>>,
) {
    if layers.asked {
        return;
    }
    let in_hub = hub.is_some_and(|hub| hub.active())
        && startup.is_some_and(|startup| startup.ready() && startup.hub_ready());
    // Behind the character maker stands a map too, where nobody casts.
    let on_a_map = package.is_some_and(|package| package.wanted())
        && preview.is_none_or(|preview| !preview.open);
    let proving = practice.is_some_and(|practice| practice.zone.is_some());
    if cfg!(target_arch = "wasm32") && !(in_hub || on_a_map || proving) {
        return;
    }
    let Some(assets) = Registry::embedded().fx_assets() else {
        return;
    };
    layers.asked = true;
    let stack = |path: &String, size: u32, count: usize| Stack {
        source: if cfg!(target_arch = "wasm32") {
            Source::Cut {
                path: path.clone(),
                next: 0,
                coming: VecDeque::new(),
            }
        } else {
            Source::Image(
                server
                    .load_builder()
                    .with_settings(move |settings: &mut ImageLoaderSettings| {
                        // Data, not colour: heat, erosion and coverage as authored.
                        settings.is_srgb = false;
                        settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
                        settings.array_layout = Some(ImageArrayLayout::RowHeight { pixels: size });
                    })
                    .load(path.clone()),
            )
        },
        count,
        side: size,
        ..default()
    };
    layers.layers = stack(&assets.texture, assets.layer_size, assets.layers.len());
    layers.sheets = match &assets.sheets {
        Some(sheets) => stack(sheets, assets.sheet_size, assets.sheet_layers.len()),
        None => Stack {
            shown: true,
            ..default()
        },
    };
    shapes.gltf = server.load(assets.shapes.clone());
}

/// Builds the mipmapped arrays from the layers as they load (and again
/// whenever a PNG changes: the lab's reload), a few rows at a time within the
/// frame's budget: a browser has one thread for it. Their layers reach the
/// GPU through [`LayerQueue`], a few a frame, and the effects draw with an
/// array only once all of it is there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_layers(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Image>>,
    mut layers: ResMut<Layers>,
    mut images: ResMut<Assets<Image>>,
    mut texels: ResMut<Assets<Texels>>,
    mut materials: ResMut<Assets<FxMaterial>>,
    server: Option<Res<AssetServer>>,
    startup: Option<Res<crate::startup::State>>,
    queue: Res<LayerQueue>,
    batches: Query<(Entity, Has<WarpBatch>), EitherBatch>,
    mut changed: Local<Vec<AssetId<Image>>>,
) {
    changed.clear();
    changed.extend(events.read().filter_map(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => Some(*id),
        _ => None,
    }));
    if layers.materials.is_none() {
        let [painted, sheets] = [(); 2].map(|()| images.add(empty_array()));
        let made = [false, true].map(|warp| {
            materials.add(FxMaterial {
                layers: painted.clone(),
                sheets: sheets.clone(),
                warp,
            })
        });
        for (batch, warp) in &batches {
            commands
                .entity(batch)
                .insert(MeshMaterial3d(made[usize::from(warp)].clone()));
        }
        layers.materials = Some(made);
    }
    if layers.layers.idle() && layers.sheets.idle() {
        return;
    }
    let start = bevy::platform::time::Instant::now();
    let budget = if startup.is_none_or(|startup| startup.watching()) {
        crate::loading::Settings::get().mip_budget()
    } else {
        MIPS_IN_PLAY
    };
    let over = || start.elapsed() > budget;
    let state = &mut *layers;
    let mut advance = |stack: &mut Stack, levels| {
        let array = stack.advance(
            &changed,
            &mut images,
            &mut texels,
            server.as_deref(),
            &queue,
            levels,
            &over,
        );
        stack.shown |= array.is_some();
        array
    };
    let painted = advance(&mut state.layers, None);
    let sheets = advance(&mut state.sheets, Some(SHEET_LEVELS));
    if painted.is_none() && sheets.is_none() {
        return;
    }
    for material in state.materials.iter().flatten() {
        if let Some(mut material) = materials.get_mut(material) {
            if let Some(painted) = &painted {
                material.layers = painted.clone();
            }
            if let Some(sheets) = &sheets {
                material.sheets = sheets.clone();
            }
        }
    }
}

/// Layers an array of `layers` is made with: on WebGL2 wgpu tells a
/// texture's kind by its shape (wgpu-hal 30's gles `get_info_from_desc`),
/// taking a single layer for a plain image and square layers by the six for
/// a cube map, so there such an array gets an empty layer more.
pub(super) fn padded(layers: u32, webgl2: bool) -> u32 {
    if webgl2 && (layers == 1 || layers.is_multiple_of(6)) {
        layers + 1
    } else {
        layers
    }
}

/// Where an array's sheets would be, while there are none: clear, so
/// nothing shows.
pub(super) fn empty_array() -> Image {
    array_of(1, 2, 1, Some(vec![0; 8]))
}

/// A mipmapped array in the making, a layer at a time, from a stack of
/// square layers: each level box filtered from the one above, which keeps a
/// power-of-two flipbook cell's pixels its own.
pub(super) struct MipWork {
    pub(super) side: usize,
    /// Layers of the stack, and of the array ([`padded`]).
    pub(super) layers: usize,
    pub(super) made: usize,
    pub(super) levels: u32,
    /// Bytes of one layer, every level.
    layer_bytes: usize,
    /// The layer being made.
    pub(super) data: Vec<u8>,
    /// The layer, level and row next to make.
    pub(super) at: (usize, u32, usize),
}

impl MipWork {
    /// The work `image` needs, `levels` levels deep or all the way down;
    /// `None` for an image that is not square eight-bit RGBA layers.
    pub(super) fn new(image: &Image, levels: Option<u32>) -> Option<Self> {
        use bevy::render::render_resource::TextureFormat;
        let size = image.texture_descriptor.size;
        let (side, layers) = (size.width, size.depth_or_array_layers.max(1));
        let bytes = side as usize * side as usize * 4 * layers as usize;
        if image.texture_descriptor.format != TextureFormat::Rgba8Unorm
            || side != size.height
            || !side.is_power_of_two()
            || image.data.as_ref().is_none_or(|data| data.len() < bytes)
        {
            return None;
        }
        Self::of(side, layers, levels)
    }

    /// The work of `layers` layers, `side` texels across.
    pub(super) fn of(side: u32, layers: u32, levels: Option<u32>) -> Option<Self> {
        if !side.is_power_of_two() {
            return None;
        }
        let full = side.ilog2() + 1;
        let levels = levels.map_or(full, |levels| levels.min(full));
        let layer_bytes = (0..levels)
            .map(|level| level_bytes(side as usize, level))
            .sum();
        // The native lab may draw through GL too (Mesa under WSL), with the
        // same guess; an empty layer costs it nothing that matters.
        let by_shape = crate::graphics::webgl2() || cfg!(not(target_arch = "wasm32"));
        let made = padded(layers, by_shape) as usize;
        Some(Self {
            side: side as usize,
            layers: layers as usize,
            made,
            levels,
            layer_bytes,
            data: Vec::new(),
            at: (0, 0, 0),
        })
    }

    /// Whether every layer has been made.
    pub(super) fn done(&self) -> bool {
        self.at.0 == self.made
    }

    /// Makes the next few rows, and gives a layer when they were its last.
    /// `source` is the layer's largest level, or empty for a clear one, as
    /// those past the stack's are.
    pub(super) fn step(&mut self, source: &[u8]) -> Option<(u32, Vec<u8>)> {
        let (layer, level, row) = self.at;
        if self.done() {
            return None;
        }
        if (level, row) == (0, 0) {
            self.data = vec![0; self.layer_bytes];
        }
        if source.is_empty() {
            self.at = (layer + 1, 0, 0);
            return Some((layer as u32, std::mem::take(&mut self.data)));
        }
        let side = self.side >> level;
        let to = (row + MIP_ROWS).min(side);
        let out = &mut self.data[..];
        let stride = side * 4;
        if level == 0 {
            let from = &source[row * stride..to * stride];
            out[row * stride..to * stride].copy_from_slice(from);
        } else {
            let start: usize = (0..level).map(|l| level_bytes(self.side, l)).sum();
            let (above, here) = out.split_at_mut(start);
            let above = &above[start - level_bytes(self.side, level - 1)..];
            let rows = here[row * stride..to * stride].chunks_exact_mut(stride);
            for (pair, row) in above[row * stride * 4..].chunks_exact(stride * 4).zip(rows) {
                let (top, bottom) = pair.split_at(stride * 2);
                let (above, below) = (top.as_chunks::<8>().0, bottom.as_chunks::<8>().0);
                let texels = above.iter().zip(below);
                for (texel, (a, b)) in row.as_chunks_mut::<4>().0.iter_mut().zip(texels) {
                    for c in 0..4 {
                        let sum = [a[c], a[c + 4], b[c], b[c + 4]].map(u32::from);
                        texel[c] = ((sum.iter().sum::<u32>() + 2) / 4) as u8;
                    }
                }
            }
        }
        self.at = if to < side {
            (layer, level, to)
        } else if level + 1 < self.levels {
            (layer, level + 1, 0)
        } else {
            (layer + 1, 0, 0)
        };
        (self.at.0 > layer).then(|| (layer as u32, std::mem::take(&mut self.data)))
    }

    /// The whole array, of `data` or for its layers to be written into.
    pub(super) fn array(&self, data: Option<Vec<u8>>) -> Image {
        array_of(self.side as u32, self.made as u32, self.levels, data)
    }
}

/// Bytes of `level` of a layer `side` texels across.
pub(super) fn level_bytes(side: usize, level: u32) -> usize {
    (side >> level).pow(2) * 4
}

/// A linear RGBA array texture, sampled with repeat and trilinear
/// filtering.
pub(super) fn array_of(side: u32, layers: u32, levels: u32, data: Option<Vec<u8>>) -> Image {
    use bevy::render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    };
    let mut array = Image::new_uninit(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    array.data = data;
    array.texture_descriptor.mip_level_count = levels;
    array.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    array.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    array
}
