//! Fetches the block-compressed copy of a texture in place of its JPEG or
//! PNG, where the graphics card can read one (ADR 0176).
//!
//! The build puts `<image>.ktx2` beside each texture
//! (`crates/arena-textures/src/gpu.rs`), with its mips. A model or material
//! still names the image itself: [`Reader`] answers with the copy, and
//! [`Loader`] looks at the bytes, not at the name, to decode them. Where the
//! card has no block compression, or a copy is missing, both work with the
//! image as before and the client makes its mips itself (`textures`).
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};

use bevy::asset::io::{
    AssetReader, AssetReaderError, AssetSource, AssetSourceBuilder, AssetSourceId,
    ErasedAssetReader, PathStream, Reader as AssetBytes, VecReader,
};
use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages};
use bevy::image::{
    CompressedImageFormatSupport, CompressedImageFormats, ImageFormat, ImageFormatSetting,
    ImageLoader, ImageLoaderError, ImageLoaderSettings,
};
use bevy::prelude::*;

use crate::sharpen::{self, Parts};

/// How every KTX2 file begins.
const KTX2: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];

/// Whether the build makes a copy of the image at `path`: the same rule as
/// `arena_textures::gpu::wanted`.
fn has_copy(path: &Path) -> bool {
    let image = path
        .extension()
        .is_some_and(|e| e == "jpg" || e == "jpeg" || e == "png");
    let folder = ["arenas", "characters", "gear", "hub", "props", "textures"]
        .iter()
        .any(|folder| path.starts_with(folder));
    image
        && folder
        // Every sky (`sky.png`, `sky-….png`, in `textures` or an arena
        // map's own folder) is read here for its light.
        && !((path.starts_with("textures") || path.starts_with("arenas"))
            && path
                .file_stem()
                .is_some_and(|name| name == "sky" || name.to_string_lossy().starts_with("sky-")))
}

/// `a/b.jpg` to `a/b.jpg.ktx2`.
pub(crate) fn copy_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".ktx2");
    name.into()
}

/// Whether the card reads the copies: not known until the renderer has
/// started, and the first assets are asked for before that.
#[derive(Clone, Default)]
struct Support(Arc<Mutex<(Option<bool>, Vec<Waker>)>>);

impl Support {
    fn settle(&self, supported: bool) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.0 = Some(supported);
        for waker in state.1.drain(..) {
            waker.wake();
        }
    }

    async fn known(&self) -> bool {
        std::future::poll_fn(|context| {
            let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match state.0 {
                Some(supported) => Poll::Ready(supported),
                None => {
                    state.1.push(context.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }
}

/// The platform's own reader, but for textures that have a copy.
struct Reader {
    files: Box<dyn ErasedAssetReader>,
    support: Support,
    parts: Parts,
}

impl Reader {
    /// The copy's bytes. A development server may answer a missing file with
    /// its start page, so what comes back has to be a KTX2 file.
    async fn copy(&self, path: &Path) -> Option<Vec<u8>> {
        if !has_copy(path) || !self.support.known().await {
            return None;
        }
        let copy = copy_of(path);
        let mut file = self.files.read(&copy).await.ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).await.ok()?;
        if !bytes.starts_with(&KTX2) {
            return None;
        }
        // A large one is half the texture (ADR 0223).
        if self.parts.whole() && sharpen::mark(&bytes).is_some() {
            let mut top = Vec::new();
            if let Ok(mut file) = self.files.read(&sharpen::top_of(&copy)).await
                && file.read_to_end(&mut top).await.is_ok()
            {
                bytes = sharpen::join(bytes, &top);
            }
        }
        Some(bytes)
    }
}

impl AssetReader for Reader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl AssetBytes + 'a, AssetReaderError> {
        let file: Box<dyn AssetBytes + 'a> = match self.copy(path).await {
            Some(bytes) => Box::new(VecReader::new(bytes)),
            None => self.files.read(path).await?,
        };
        Ok(file)
    }

    async fn read_meta<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<impl AssetBytes + 'a, AssetReaderError> {
        self.files.read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        self.files.read_directory(path).await
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.files.is_directory(path).await
    }
}

/// Bevy's image loader for JPEG and PNG names that may hold a KTX2 file.
#[derive(TypePath)]
struct Loader(ImageLoader, Parts);

impl AssetLoader for Loader {
    type Asset = Image;
    type Settings = ImageLoaderSettings;
    type Error = ImageLoaderError;

    async fn load(
        &self,
        reader: &mut dyn AssetBytes,
        settings: &ImageLoaderSettings,
        context: &mut LoadContext<'_>,
    ) -> Result<Image, ImageLoaderError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let copy = bytes.starts_with(&KTX2);
        let half = copy.then(|| sharpen::mark(&bytes)).flatten();
        let mut settings = settings.clone();
        if copy {
            settings.format = ImageFormatSetting::Format(ImageFormat::Ktx2);
            // Nothing reads a compressed texture back: once it is on the GPU
            // the page keeps no second copy.
            settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
            // A cube's copy is one already (ADR 0224).
            settings.array_layout = None;
        }
        let mut bytes = VecReader::new(bytes);
        let mut image = self.0.load(&mut bytes, &settings, context).await?;
        if copy {
            crate::textures::anisotropic(&mut image.sampler);
        }
        if let Some(mark) = half {
            self.1.enlarge(context.path().path(), mark, &mut image);
        }
        Ok(image)
    }

    fn extensions(&self) -> &[&str] {
        &["jpg", "jpeg", "png"]
    }
}

/// Reads assets from `folder` with compressed textures. Goes in before
/// Bevy's own plugins, which else set up the plain reader.
pub(crate) fn read_from(app: &mut App, folder: &str) {
    let support = Support::default();
    let shared = support.clone();
    let parts = Parts::default();
    let for_reader = parts.clone();
    let mut files = AssetSource::get_default_reader(folder.to_owned());
    let source = AssetSourceBuilder::new(move || {
        Box::new(Reader {
            files: files(),
            support: shared.clone(),
            parts: for_reader.clone(),
        })
    });
    app.register_asset_source(AssetSourceId::Default, source)
        .insert_resource(Copies(support))
        .insert_resource(parts);
}

/// What [`GpuTexturesPlugin`] tells the reader through.
#[derive(Resource)]
struct Copies(Support);

/// Asks the renderer, once it has started, what the card can read. Goes in
/// after Bevy's own plugins.
pub(crate) struct GpuTexturesPlugin;

impl Plugin for GpuTexturesPlugin {
    fn build(&self, _: &mut App) {}

    fn finish(&self, app: &mut App) {
        let formats = app
            .world()
            .get_resource::<CompressedImageFormatSupport>()
            .map_or(CompressedImageFormats::NONE, |support| support.0);
        // Before the first image is asked for, or it would find Bevy's.
        let parts = app.world().resource::<Parts>().clone();
        app.register_asset_loader(Loader(ImageLoader::new(formats), parts));
        let wanted = crate::loading::Settings::get().compressed_textures();
        let supported = wanted && formats.contains(CompressedImageFormats::BC);
        info!("Compressed textures: {supported}");
        if let Some(copies) = app.world().get_resource::<Copies>() {
            copies.0.settle(supported);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::io::memory::{Dir, MemoryAssetReader};
    use bevy::tasks::block_on;

    /// A 4 x 4 BC4 texture of one level, as the build writes them.
    fn ktx2() -> Vec<u8> {
        let mut file = KTX2.to_vec();
        // Format, type size, width, height, depth, layers, faces, levels,
        // supercompression; then where the descriptor (44 bytes) lies.
        for word in [139, 1, 4, 4, 0, 0, 1, 1, 0, 104, 44, 0, 0, 0, 0, 0, 0] {
            file.extend(u32::to_le_bytes(word));
        }
        for wide in [152u64, 8, 8] {
            file.extend(wide.to_le_bytes());
        }
        for word in [
            44u32,
            0,
            2 | 40 << 16,
            131 | 1 << 8 | 1 << 16,
            3 | 3 << 8,
            8,
            0,
        ] {
            file.extend(word.to_le_bytes());
        }
        for word in [63u32 << 16, 0, 0, u32::MAX] {
            file.extend(word.to_le_bytes());
        }
        file.resize(152, 0);
        file.extend([255, 0, 0, 0, 0, 0, 0, 0]);
        file
    }

    /// The two parts the build makes of an 8 x 8 texture (`gpu::split`), and
    /// the file they are of. The levels' blocks are all 1, 2, 3 and 4.
    fn parts() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let small = ktx2();
        let descriptor = &small[104..148];
        let head = |side: u32, levels: u32, list: &[u8]| {
            let mut file = small[..80].to_vec();
            for (at, word) in [(20, side), (24, side), (40, levels), (48, 152)] {
                file[at..at + 4].copy_from_slice(&word.to_le_bytes());
            }
            file.extend(list);
            file.extend(descriptor);
            file.resize(200, 0);
            file
        };
        let level = |from: u64, size: u64| [from, size, size].map(u64::to_le_bytes).concat();
        let mut whole = head(
            8,
            3,
            &[level(216, 32), level(208, 8), level(200, 8)].concat(),
        );
        whole.extend([3; 8]);
        whole.extend([2; 8]);
        whole.extend([1; 32]);
        let mark = [&b"PITBTOP1"[..], &[7; 8], &32u64.to_le_bytes()].concat();
        let mut half = head(4, 2, &[&level(208, 8)[..], &level(200, 8), &mark].concat());
        half.extend([3; 8]);
        half.extend([2; 8]);
        (half, [&mark[..], &[1; 32]].concat(), whole)
    }

    #[test]
    fn two_parts_are_the_texture_again_and_a_stranger_leaves_the_half() {
        let (half, top, whole) = parts();
        let mark = sharpen::mark(&half).unwrap();
        assert!(sharpen::mark(&whole).is_none() && top.starts_with(&mark));
        let joined = sharpen::join(half.clone(), &top);
        assert_eq!(joined, whole);
        let mut other = top.clone();
        other[8] = 9;
        assert_eq!(sharpen::join(half.clone(), &other), half);
        // The reader asks for both only while textures are wanted whole.
        let files: [(&str, &[u8]); 3] = [
            ("hub/a.jpg.ktx2", &half),
            ("hub/a.jpg.ktx2.top", &top),
            ("hub/b.jpg.ktx2", &half),
        ];
        let reader = reader(&files);
        reader.support.settle(true);
        for (at_once, a) in [(false, &half), (true, &whole)] {
            reader.parts.set_whole(at_once);
            assert_eq!(&bytes(&reader, "hub/a.jpg"), a);
            assert_eq!(bytes(&reader, "hub/b.jpg"), half, "its other part is gone");
        }
    }

    /// Everything about it but the largest level is the whole texture's, so
    /// that nothing changes when that one comes: its size, and how a model
    /// says it repeats.
    #[test]
    fn a_half_is_made_as_the_whole_texture_without_its_largest_level() {
        let (half, ..) = parts();
        let mut app = App::new();
        let root = Dir::default();
        root.insert_asset(Path::new("hub/a.jpg"), half);
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() })),
        )
        .add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .register_asset_loader(Loader(
            ImageLoader::new(CompressedImageFormats::BC),
            Parts::default(),
        ));
        let repeat = |settings: &mut ImageLoaderSettings| {
            let mut sampler = bevy::image::ImageSamplerDescriptor::linear();
            sampler.set_address_mode(bevy::image::ImageAddressMode::Repeat);
            settings.sampler = bevy::image::ImageSampler::Descriptor(sampler);
        };
        let image: Handle<Image> = (app.world().resource::<AssetServer>())
            .load_builder()
            .with_settings(repeat)
            .load("hub/a.jpg");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app
            .world()
            .resource::<Assets<Image>>()
            .get(&image)
            .is_none()
        {
            assert!(std::time::Instant::now() < end, "it never came");
            app.update();
        }
        let image = app.world().resource::<Assets<Image>>().get(&image).unwrap();
        let descriptor = &image.texture_descriptor;
        assert_eq!((descriptor.size.width, descriptor.size.height), (8, 8));
        assert_eq!(descriptor.mip_level_count, 3);
        assert_eq!(image.data.as_ref().unwrap()[..], [[2; 8], [3; 8]].concat());
        let view = image.texture_view_descriptor.as_ref().unwrap();
        assert_eq!(view.base_mip_level, 1);
        let bevy::image::ImageSampler::Descriptor(sampler) = &image.sampler else {
            panic!("the model's sampler is gone");
        };
        let repeats = bevy::image::ImageAddressMode::Repeat;
        assert_eq!(sampler.address_mode_u, repeats);
        assert_eq!(sampler.address_mode_v, repeats);
    }

    fn reader(files: &[(&str, &[u8])]) -> Reader {
        let root = Dir::default();
        for (path, bytes) in files {
            root.insert_asset(Path::new(path), bytes.to_vec());
        }
        Reader {
            files: Box::new(MemoryAssetReader { root }),
            support: Support::default(),
            parts: Parts::default(),
        }
    }

    fn bytes(reader: &Reader, path: &str) -> Vec<u8> {
        block_on(async {
            let mut bytes = Vec::new();
            let mut file = AssetReader::read(reader, Path::new(path)).await.unwrap();
            file.read_to_end(&mut bytes).await.unwrap();
            bytes
        })
    }

    #[test]
    fn a_texture_comes_as_its_copy_only_where_the_card_reads_one() {
        let copy = ktx2();
        let files: [(&str, &[u8]); 6] = [
            ("hub/a.jpg", b"jpeg"),
            ("hub/a.jpg.ktx2", &copy),
            ("hub/b.jpg", b"no copy"),
            ("hub/c.jpg", b"start page"),
            ("hub/c.jpg.ktx2", b"<!doctype html>"),
            ("hub/a.glb", b"glTF"),
        ];
        for supported in [true, false] {
            let reader = reader(&files);
            reader.support.settle(supported);
            let a: &[u8] = if supported { &copy } else { b"jpeg" };
            assert_eq!(bytes(&reader, "hub/a.jpg"), a);
            assert_eq!(bytes(&reader, "hub/b.jpg"), b"no copy");
            assert_eq!(bytes(&reader, "hub/c.jpg"), b"start page");
            assert_eq!(bytes(&reader, "hub/a.glb"), b"glTF");
        }
    }

    #[test]
    fn a_texture_asked_for_early_waits_for_the_renderer() {
        let copy = ktx2();
        let reader = reader(&[("hub/a.jpg", b"jpeg"), ("hub/a.jpg.ktx2", &copy)]);
        let support = reader.support.clone();
        let asked = std::thread::spawn(move || bytes(&reader, "hub/a.jpg"));
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!asked.is_finished());
        support.settle(true);
        assert_eq!(asked.join().unwrap(), copy);
    }

    /// The name still says JPEG: a model names its images that way.
    #[test]
    fn a_copy_is_decoded_by_what_it_is_and_leaves_the_page_once_sent() {
        let mut app = App::new();
        let root = Dir::default();
        root.insert_asset(Path::new("hub/a.jpg"), ktx2());
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() })),
        )
        .add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .register_asset_loader(Loader(
            ImageLoader::new(CompressedImageFormats::BC),
            Parts::default(),
        ));
        let image: Handle<Image> = app.world().resource::<AssetServer>().load("hub/a.jpg");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            app.update();
            if let Some(image) = app.world().resource::<Assets<Image>>().get(&image) {
                let format = bevy::render::render_resource::TextureFormat::Bc4RUnorm;
                assert_eq!(image.texture_descriptor.format, format);
                assert_eq!(image.asset_usage, RenderAssetUsages::RENDER_WORLD);
                return;
            }
            let state = app
                .world()
                .resource::<AssetServer>()
                .get_load_state(image.id());
            assert!(!state.is_some_and(|state| state.is_failed()), "it failed");
            assert!(std::time::Instant::now() < end, "it never came");
        }
    }

    #[test]
    fn the_sky_and_the_spell_sheets_have_no_copy() {
        for (path, copy) in [
            ("hub/models/textures/a.jpg", true),
            ("arenas/a/models/textures/a.jpg", true),
            ("textures/sky-storm.png", false),
            ("arenas/a/textures/sky.png", false),
            ("characters/kits/images/b.png", true),
            ("textures/sky.png", false),
            ("vfx/sheets.png", false),
            ("hub/models/a.glb", false),
        ] {
            assert_eq!(has_copy(Path::new(path)), copy, "{path}");
        }
    }
}
