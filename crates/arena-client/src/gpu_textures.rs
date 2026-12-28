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
        // Every sky (`textures/sky.png`, `textures/sky-….png`) is read here
        // for its light.
        && !(path.starts_with("textures")
            && path
                .file_stem()
                .is_some_and(|name| name == "sky" || name.to_string_lossy().starts_with("sky-")))
}

/// `a/b.jpg` to `a/b.jpg.ktx2`.
fn copy_of(path: &Path) -> PathBuf {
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
        bytes.starts_with(&KTX2).then_some(bytes)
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
struct Loader(ImageLoader);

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
        let mut settings = settings.clone();
        if copy {
            settings.format = ImageFormatSetting::Format(ImageFormat::Ktx2);
            // Nothing reads a compressed texture back: once it is on the GPU
            // the page keeps no second copy.
            settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
        let mut bytes = VecReader::new(bytes);
        let mut image = self.0.load(&mut bytes, &settings, context).await?;
        if copy {
            crate::textures::anisotropic(&mut image.sampler);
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
    let mut files = AssetSource::get_default_reader(folder.to_owned());
    let source = AssetSourceBuilder::new(move || {
        Box::new(Reader {
            files: files(),
            support: shared.clone(),
        })
    });
    app.register_asset_source(AssetSourceId::Default, source)
        .insert_resource(Copies(support));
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
        app.register_asset_loader(Loader(ImageLoader::new(formats)));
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

    fn reader(files: &[(&str, &[u8])]) -> Reader {
        let root = Dir::default();
        for (path, bytes) in files {
            root.insert_asset(Path::new(path), bytes.to_vec());
        }
        Reader {
            files: Box::new(MemoryAssetReader { root }),
            support: Support::default(),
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
        .register_asset_loader(Loader(ImageLoader::new(CompressedImageFormats::BC)));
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
            ("characters/kits/images/b.png", true),
            ("textures/sky.png", false),
            ("vfx/sheets.png", false),
            ("hub/models/a.glb", false),
        ] {
            assert_eq!(has_copy(Path::new(path)), copy, "{path}");
        }
    }
}
