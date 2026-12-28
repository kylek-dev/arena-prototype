//! The painted layers and flipbook sheets as texture arrays, their mips made
//! a little each frame.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::loading::LayerQueue;
use crate::spell_vfx::fx::{EitherBatch, FxMaterial, WarpBatch};
/// Rows of a mip level made between looks at the frame's budget.
const MIP_ROWS: usize = 64;

/// Mip levels of a flipbook sheet: an 8 × 8 sheet's 256 px cells go down
/// to 8 px, small enough for the farthest puff; on past that its cells
/// would be single pixels that bleed into each other. `fx.wesl` too.
pub(super) const SHEET_LEVELS: u32 = 6;

/// The painted layers and the flipbook sheets: the stacked PNGs as
/// served, and the mipmapped arrays built from them once they load.
#[derive(Resource, Default)]
pub(crate) struct Layers {
    pub(super) layers: Stack,
    pub(super) sheets: Stack,
    /// Made once the layers' array exists: a material bound to a
    /// placeholder would bind a 2D image where the shader wants an array.
    pub materials: Option<[Handle<FxMaterial>; 2]>,
    /// The sheets' array, once it is whole.
    flipbooks: Option<Handle<Image>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Layers {
    /// Whether both arrays are in use.
    pub(crate) fn whole(&self) -> bool {
        self.materials.is_some() && self.flipbooks.is_some()
    }
}

/// One stacked PNG on its way to a texture array.
#[derive(Default)]
pub(super) struct Stack {
    /// `None` when the file names none, or once built in a browser, where
    /// nothing reloads it and its pixels are better freed.
    pub(super) source: Option<Handle<Image>>,
    pub(super) work: Option<MipWork>,
    /// The array being filled: handed over once every layer is on the GPU.
    pub(super) array: Option<Handle<Image>>,
    pub(super) built: bool,
}

impl Stack {
    /// Builds on the array's layers within `over`'s budget, anew whenever
    /// its PNG loads or changes (the lab's reload), and queues each for the
    /// GPU as it is made, resting while enough of them wait; the array, once
    /// all of it is there.
    pub(super) fn advance(
        &mut self,
        changed: &[AssetId<Image>],
        images: &mut Assets<Image>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> Option<Handle<Image>> {
        if let Some(source) = self.source.as_ref().map(Handle::id) {
            if changed.contains(&source) {
                self.work = None;
                self.array = None;
                self.built = false;
            }
            if !self.built && self.make(source, images, queue, levels, over) {
                self.built = true;
                self.work = None;
                if cfg!(target_arch = "wasm32") {
                    self.source = None;
                }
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
        source: AssetId<Image>,
        images: &mut Assets<Image>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> bool {
        if self.work.is_none() {
            let Some(image) = images.get(source) else {
                return false;
            };
            let Some(work) = MipWork::new(image, levels) else {
                warn!("spell effects: a stacked image could not be made an array");
                return true;
            };
            // Empty: its layers follow, each written as it is made.
            self.array = Some(images.add(work.array(None)));
            self.work = Some(work);
        }
        let data = images.get(source).and_then(|image| image.data.as_ref());
        let (Some(work), Some(array), Some(data)) = (&mut self.work, &self.array, data) else {
            return false;
        };
        while !queue.full() {
            if let Some((layer, texels)) = work.step(data) {
                queue.push(array, layer, (work.side as u32, work.levels), texels);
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
        self.source.is_none() && self.array.is_none()
    }
}

/// Builds the mipmapped arrays from the stacked PNGs once they have loaded
/// (and again whenever they change: the lab's reload), a few rows at a
/// time within the frame's mip budget: a browser has one thread for it.
/// Their layers reach the GPU through [`LayerQueue`], a few a frame, and the
/// effects draw with an array only once all of it is there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_layers(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Image>>,
    mut layers: ResMut<Layers>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FxMaterial>>,
    queue: Res<LayerQueue>,
    batches: Query<(Entity, Has<WarpBatch>), EitherBatch>,
    mut changed: Local<Vec<AssetId<Image>>>,
) {
    changed.clear();
    changed.extend(events.read().filter_map(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => Some(*id),
        _ => None,
    }));
    if layers.layers.idle() && layers.sheets.idle() {
        return;
    }
    let start = bevy::platform::time::Instant::now();
    let budget = crate::loading::Settings::get().mip_budget();
    let over = || start.elapsed() > budget;
    let state = &mut *layers;
    let painted = state
        .layers
        .advance(&changed, &mut images, &queue, None, &over);
    let sheets = state
        .sheets
        .advance(&changed, &mut images, &queue, Some(SHEET_LEVELS), &over);
    if sheets.is_some() {
        state.flipbooks.clone_from(&sheets);
    }
    match &state.materials {
        Some(made) if painted.is_some() || sheets.is_some() => {
            for material in made {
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
        Some(_) => {}
        None => {
            let Some(painted) = painted else {
                return;
            };
            // Until the sheets are whole, what draws them draws nothing.
            let sheets = state
                .flipbooks
                .clone()
                .unwrap_or_else(|| images.add(empty_array()));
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
            state.materials = Some(made);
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

    /// Makes the next few rows, and gives a layer when they were its last;
    /// the layers past the stack's are clear.
    pub(super) fn step(&mut self, source: &[u8]) -> Option<(u32, Vec<u8>)> {
        let (layer, level, row) = self.at;
        if self.done() {
            return None;
        }
        if (level, row) == (0, 0) {
            self.data = vec![0; self.layer_bytes];
        }
        if layer >= self.layers {
            self.at = (layer + 1, 0, 0);
            return Some((layer as u32, std::mem::take(&mut self.data)));
        }
        let side = self.side >> level;
        let to = (row + MIP_ROWS).min(side);
        let out = &mut self.data[..];
        let stride = side * 4;
        if level == 0 {
            let from = &source[layer * stride * side..][row * stride..to * stride];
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
