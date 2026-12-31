//! Large textures come at half their size and are sharpened later
//! ([ADR 0223](../../../docs/decisions/0223-large-textures-in-two-parts.md)).
//!
//! The build cuts such a texture's KTX2 file in two (`arena_textures::gpu::
//! split`): `a.jpg.ktx2`, the texture at half its size, and `a.jpg.ktx2.top`,
//! the largest level alone. The first is all a loading screen waits for. The
//! texture is made at its full size all the same, with the largest level
//! empty and a view that leaves it out. Once a second part is in, it is
//! written into that same texture, and the view takes it in.
//!
//! So nothing is replaced: the image keeps its handle, its sampler and its
//! texture, and no old texture has to be freed under somebody who still draws
//! with it. A material holds the view it was made with, though, and goes on
//! drawing the half until it is made again. [`follow`] does that, for every
//! material that has a texture; a test finds one that was forgotten.
//!
//! One texture at a time, the player's own body first, then the nearest;
//! never in a match, nor behind a loading screen. A second part that does
//! not come leaves the texture as it is.
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use bevy::asset::{UntypedAssetId, VisitAssetDependencies};
use bevy::camera::primitives::Aabb;
use bevy::image::ImageSampler;
use bevy::math::Vec3A;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderSystems,
    mesh::RenderMesh,
    render_asset::{
        ExtractedAssets, RenderAssetBytesPerFrameLimiter, RenderAssets, prepare_assets,
    },
    render_resource::{
        DefaultImageSampler, Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo,
        Texture, TextureAspect, TextureUsages, TextureViewDescriptor, TextureViewDimension,
    },
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
};

use crate::{Net, Practice, appearance, hub, map_package, startup};

/// The mark, the texture's number and the size of its largest level: what a
/// second part begins with, and the first says of it.
type Mark = [u8; 24];
const MARK: &[u8] = b"PITBTOP1";
/// How long after a loading screen the first texture waits: its cover fades.
const REST_SECONDS: f32 = 1.0;
/// The spells' effects come before any texture, unless they take this long.
const EFFECTS_SECONDS: f32 = 60.0;
/// A second part that takes longer than this lets the next one try: 11 MB, the
/// largest there is, at 0.3 Mbit/s.
const PATIENCE_SECONDS: f32 = 300.0;

fn word(file: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?))
}

/// What the KTX2 file `half` says of its second part, if it has one.
pub(crate) fn mark(half: &[u8]) -> Option<Mark> {
    let at = 80 + 24 * word(half, 40)? as usize;
    let mark: Mark = half.get(at..at + 24)?.try_into().ok()?;
    mark.starts_with(MARK).then_some(mark)
}

/// Where the second part of the KTX2 file at `half` lies.
pub(crate) fn top_of(half: &Path) -> PathBuf {
    let mut name = half.as_os_str().to_owned();
    name.push(".top");
    name.into()
}

/// The whole KTX2 file, of its two parts; the first alone if the second is
/// not its own.
pub(crate) fn join(mut half: Vec<u8>, top: &[u8]) -> Vec<u8> {
    let Some(mark) = mark(&half).filter(|mark| top.starts_with(mark)) else {
        return half;
    };
    let (levels, from) = (word(&half, 40).unwrap_or(0), half.len() as u64);
    for at in [20, 24] {
        let side = word(&half, at).unwrap_or(0) * 2;
        half[at..at + 4].copy_from_slice(&side.to_le_bytes());
    }
    half[40..44].copy_from_slice(&(levels + 1).to_le_bytes());
    half.copy_within(80..80 + 24 * levels as usize, 80 + 24);
    let size = &mark[16..];
    half[80..88].copy_from_slice(&from.to_le_bytes());
    half[88..96].copy_from_slice(size);
    half[96..104].copy_from_slice(size);
    half.extend(&top[mark.len()..]);
    half
}

/// What the asset reader and loader share with [`drive`].
#[derive(Resource, Clone)]
pub(crate) struct Parts(Arc<Shared>);

struct Shared {
    whole: AtomicBool,
    marks: Mutex<HashMap<PathBuf, Mark>>,
}

impl Default for Parts {
    /// A native build has its files at hand and takes textures whole: its
    /// stills must not depend on when they are taken.
    fn default() -> Self {
        Self(Arc::new(Shared {
            whole: AtomicBool::new(!cfg!(target_arch = "wasm32")),
            marks: Mutex::default(),
        }))
    }
}

impl Parts {
    /// Whether a texture asked for now comes whole at once.
    pub(crate) fn whole(&self) -> bool {
        self.0.whole.load(Ordering::Relaxed)
    }

    pub(crate) fn set_whole(&self, whole: bool) {
        self.0.whole.store(whole, Ordering::Relaxed);
    }

    fn marks(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, Mark>> {
        self.0.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `image`, decoded from the first part at `path`, as the full texture
    /// it will be: its largest level has no data yet, and its view begins
    /// with the next one.
    pub(crate) fn enlarge(&self, path: &Path, mark: Mark, image: &mut Image) {
        let descriptor = &mut image.texture_descriptor;
        descriptor.size.width *= 2;
        descriptor.size.height *= 2;
        descriptor.mip_level_count += 1;
        descriptor.usage |= TextureUsages::COPY_DST;
        let view = image.texture_view_descriptor.get_or_insert_default();
        view.base_mip_level = 1;
        self.marks().insert(path.to_owned(), mark);
    }
}

/// How the whole texture is viewed that was `half` until now: a cube stays
/// one, everything else needs no view of its own.
fn whole_view(
    half: Option<&TextureViewDescriptor<'static>>,
) -> Option<TextureViewDescriptor<'static>> {
    let dimension = half?.dimension?;
    (dimension != TextureViewDimension::D2).then(|| TextureViewDescriptor {
        dimension: Some(dimension),
        ..default()
    })
}

/// Whether `image` lacks its largest level.
fn is_half(image: &Image) -> bool {
    (image.texture_view_descriptor.as_ref()).is_some_and(|view| view.base_mip_level == 1)
}

/// A second part on its way, or in. It stays with the browser, which fetches
/// it off the page's thread, and is copied out only as it goes to the card:
/// 16 MB taken over at once was a frame of 30 to 47 ms.
struct Top(u32);

impl Top {
    fn ask(texture: &Path) -> Self {
        let half = crate::gpu_textures::copy_of(texture);
        let url = format!("{}/{}", crate::ASSETS, top_of(&half).display());
        Self(crate::platform::ask_top(&url))
    }

    /// Its bytes once it is in, `Some(None)` if it will never be.
    fn size(&self) -> Option<Option<usize>> {
        crate::platform::top_size(self.0)
    }

    fn read(&self, from: usize, into: &mut [u8]) {
        crate::platform::read_top(self.0, from, into);
    }

    /// Whether it is the second part `image` was promised.
    fn fits(&self, size: usize, mark: Mark, image: &Image) -> bool {
        let (_, _, bytes) = level_bytes(image, 0);
        let bytes = bytes * image.texture_descriptor.size.depth_or_array_layers as usize;
        if !is_half(image) || size != mark.len() + bytes {
            return false;
        }
        let mut found = Mark::default();
        self.read(0, &mut found);
        found == mark
    }
}

impl Drop for Top {
    fn drop(&mut self) {
        crate::platform::drop_top(self.0);
    }
}

/// A texture has just been sharpened: whatever draws with it is made again.
#[derive(Message, Clone, Copy)]
pub(crate) struct Sharpened(AssetId<Image>);

/// How the textures of a material `M` are found.
trait Textures<M>: Send + Sync + 'static {
    fn visit(material: &M, visit: &mut impl FnMut(UntypedAssetId));
}

/// By `#[dependency]` on each of its textures.
struct Own;
impl<M: Asset> Textures<M> for Own {
    fn visit(material: &M, visit: &mut impl FnMut(UntypedAssetId)) {
        material.visit_dependencies(visit);
    }
}

/// By its two halves: Bevy's extended material names no dependency itself.
struct Extended;
impl<B: Material, E: MaterialExtension> Textures<ExtendedMaterial<B, E>> for Extended {
    fn visit(material: &ExtendedMaterial<B, E>, visit: &mut impl FnMut(UntypedAssetId)) {
        material.base.visit_dependencies(visit);
        material.extension.visit_dependencies(visit);
    }
}

/// Makes every `M` that draws with a texture just sharpened again, so that it
/// takes the texture's new view. Each material that has a texture needs this
/// beside its `MaterialPlugin`, and `#[dependency]` on the texture.
pub(crate) fn follow<M: Asset>(app: &mut App) {
    follow_by::<M, Own>(app);
}

/// The same for a material built on another.
pub(crate) fn follow_extended<B: Material, E: MaterialExtension>(app: &mut App) {
    follow_by::<ExtendedMaterial<B, E>, Extended>(app);
}

fn follow_by<M: Asset, T: Textures<M>>(app: &mut App) {
    app.add_message::<Sharpened>()
        .add_systems(Update, remake::<M, T>.after(drive));
}

fn remake<M: Asset, T: Textures<M>>(
    mut sharpened: MessageReader<Sharpened>,
    mut materials: ResMut<Assets<M>>,
) {
    if sharpened.is_empty() {
        return;
    }
    let sharpened: HashSet<_> = sharpened.read().map(|image| image.0.untyped()).collect();
    let users: Vec<_> = materials
        .iter()
        .filter(|(_, material)| {
            let mut uses = false;
            T::visit(material, &mut |id| uses |= sharpened.contains(&id));
            uses
        })
        .map(|(id, _)| id)
        .collect();
    for id in users {
        if let Some(material) = materials.get_mut(id) {
            // Nothing in it changes; the renderer only has to look again.
            material.into_inner();
        }
    }
}

/// The largest level on its way into its texture.
struct Job {
    image: AssetId<Image>,
    top: Top,
    /// The next row of blocks, counted on through the layers.
    row: u32,
}

/// The render world's end of [`drive`].
#[derive(Resource, Clone, Default)]
struct Link(Arc<Mutex<Work>>);

#[derive(Default)]
struct Work {
    job: Option<Job>,
    sent: Option<AssetId<Image>>,
}

impl Link {
    fn get(&self) -> std::sync::MutexGuard<'_, Work> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    Fetching(AssetId<Image>, Top, f32),
    Sending(AssetId<Image>),
}

/// Textures at half their size, and what became of the others: `?debug`.
#[derive(Resource, Default)]
pub(crate) struct Sharpening {
    waiting: Vec<AssetId<Image>>,
    step: Step,
    /// Seconds since the last loading screen.
    rested: f32,
    done: usize,
    failed: usize,
}

impl Sharpening {
    pub(crate) fn json(&self) -> String {
        let step = match self.step {
            Step::Idle => "idle",
            Step::Fetching(..) => "fetching",
            Step::Sending(_) => "sending",
        };
        format!(
            r#"{{"waiting":{},"done":{},"failed":{},"step":"{step}"}}"#,
            self.waiting.len(),
            self.done,
            self.failed
        )
    }
}

/// Whose textures may be sharpened now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Nobodys,
    /// The page's launcher and the character maker show only the player.
    Own,
    Everyones,
}

/// The scene, as far as it says whose turn it is.
#[derive(bevy::ecs::system::SystemParam)]
struct Scene<'w> {
    startup: Res<'w, startup::State>,
    net: Option<Res<'w, Net>>,
    hub: Option<Res<'w, hub::Hub>>,
    practice: Option<Res<'w, Practice>>,
    package: Option<Res<'w, map_package::Package>>,
    preview: Option<Res<'w, appearance::Preview>>,
    effects: Option<Res<'w, crate::spell_vfx::fx::Layers>>,
}

impl Scene<'_> {
    fn maker(&self) -> bool {
        self.preview.as_ref().is_some_and(|preview| preview.open)
    }

    fn turn(&self) -> Turn {
        let session = self.net.as_ref().and_then(|net| net.session.as_ref());
        let proving = (self.practice.as_ref()).is_some_and(|practice| practice.zone.is_some());
        turn(Now {
            maker: self.maker(),
            loading: self.startup.watching(),
            hub: proving
                || session.is_some_and(crate::network::Session::is_hub)
                || self.hub.as_ref().is_some_and(|hub| hub.active()),
            fight: session.is_some()
                || (self.package.as_ref()).is_some_and(|package| package.wanted()),
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Now {
    maker: bool,
    loading: bool,
    /// The hub or the Proving Ground.
    hub: bool,
    /// A match or a practice round, unless it is one of those.
    fight: bool,
}

fn turn(now: Now) -> Turn {
    match now {
        Now { maker: true, .. } => Turn::Own,
        Now { loading: true, .. } => Turn::Nobodys,
        Now { hub: true, .. } => Turn::Everyones,
        Now { fight: true, .. } => Turn::Nobodys,
        _ => Turn::Own,
    }
}

/// Metres from `point` to the nearest of the box `aabb` as `place` puts it.
fn distance(point: Vec3, place: &GlobalTransform, aabb: Option<&Aabb>) -> f32 {
    let Some(aabb) = aabb else {
        return place.translation().distance(point);
    };
    let local = Vec3A::from(place.affine().inverse().transform_point3(point));
    let nearest = local.clamp(aabb.min(), aabb.max());
    place.transform_point(nearest.into()).distance(point)
}

/// What is drawn, to find the texture whose turn it is.
#[derive(bevy::ecs::system::SystemParam)]
#[allow(clippy::type_complexity)]
struct Drawn<'w, 's> {
    materials: Res<'w, Assets<StandardMaterial>>,
    meshes: Query<
        'w,
        's,
        (
            &'static MeshMaterial3d<StandardMaterial>,
            &'static GlobalTransform,
            Option<&'static Aabb>,
            &'static InheritedVisibility,
        ),
    >,
    kits: Query<'w, 's, (Entity, &'static appearance::KitInstance)>,
    children: Query<'w, 's, &'static Children>,
    cameras: Query<'w, 's, &'static GlobalTransform, With<Camera3d>>,
}

impl Drawn<'_, '_> {
    /// The next of `waiting`: the player's own first, then by how near it is
    /// drawn, last what no plain material shows.
    fn next(&self, waiting: &[AssetId<Image>], turn: Turn) -> Option<AssetId<Image>> {
        let mut near: HashMap<AssetId<Image>, f32> = HashMap::new();
        let mut note = |material: AssetId<StandardMaterial>, metres: f32| {
            let Some(material) = self.materials.get(material) else {
                return;
            };
            material.visit_dependencies(&mut |id| {
                if let Ok(id) = id.try_typed::<Image>()
                    && waiting.contains(&id)
                {
                    let known = near.entry(id).or_insert(f32::INFINITY);
                    *known = known.min(metres);
                }
            });
        };
        for (root, kit) in &self.kits {
            if kit.actor != 0 {
                continue;
            }
            for part in self.children.iter_descendants(root) {
                if let Ok((material, _, _, visible)) = self.meshes.get(part)
                    && (visible.get() || turn == Turn::Own)
                {
                    note(material.id(), -1.0);
                }
            }
        }
        if turn == Turn::Everyones {
            let eye = self.cameras.iter().next().map(GlobalTransform::translation);
            for (material, place, aabb, visible) in &self.meshes {
                if visible.get() {
                    let metres = eye.map_or(0.0, |eye| distance(eye, place, aabb));
                    note(material.id(), metres);
                }
            }
        }
        let far = |id| near.get(id).copied().unwrap_or(f32::INFINITY);
        waiting
            .iter()
            .filter(|id| turn == Turn::Everyones || near.contains_key(id))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .copied()
    }
}

/// Fetches one second part at a time and hands it to the renderer.
#[allow(clippy::too_many_arguments)]
fn drive(
    mut events: MessageReader<AssetEvent<Image>>,
    mut sharpening: ResMut<Sharpening>,
    mut sharpened: MessageWriter<Sharpened>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    parts: Res<Parts>,
    link: Res<Link>,
    time: Res<Time>,
    scene: Scene,
    drawn: Drawn,
) {
    let now = &mut *sharpening;
    for event in events.read() {
        match event {
            AssetEvent::Added { id } if images.get(*id).is_some_and(is_half) => {
                now.waiting.push(*id);
            }
            AssetEvent::Removed { id } => now.waiting.retain(|waiting| waiting != id),
            _ => {}
        }
    }
    if cfg!(target_arch = "wasm32") {
        // A face seen from up close is never half its size.
        parts.set_whole(scene.maker());
    }
    let turn = scene.turn();
    let dt = time.delta_secs().min(0.1);
    now.rested = if scene.startup.watching() {
        0.0
    } else {
        now.rested + dt
    };
    let rest = match &scene.effects {
        Some(effects) if !effects.whole() => EFFECTS_SECONDS,
        _ => REST_SECONDS,
    };
    let may_send = turn == Turn::Own || (turn == Turn::Everyones && now.rested >= rest);
    match &mut now.step {
        Step::Idle if may_send => {
            let Some(id) = drawn.next(&now.waiting, turn) else {
                return;
            };
            let Some(path) = server.get_path(id) else {
                now.waiting.retain(|waiting| *waiting != id);
                return;
            };
            now.step = Step::Fetching(id, Top::ask(path.path()), 0.0);
        }
        Step::Idle => {}
        Step::Fetching(id, top, seconds) => {
            let id = *id;
            *seconds += dt;
            let size = match top.size() {
                // It waits for a fight or a loading screen to end.
                Some(Some(_)) if !may_send && images.contains(id) => return,
                None if *seconds < PATIENCE_SECONDS && images.contains(id) => return,
                size => size.flatten(),
            };
            let path = server.get_path(id);
            let mark = path.and_then(|path| parts.marks().remove(path.path()));
            let fits = (size.zip(mark).zip(images.get(id)))
                .is_some_and(|((size, mark), image)| top.fits(size, mark, image));
            now.waiting.retain(|waiting| *waiting != id);
            let step = std::mem::take(&mut now.step);
            if let (true, Step::Fetching(_, top, _)) = (fits, step) {
                link.get().job = Some(Job {
                    image: id,
                    top,
                    row: 0,
                });
                now.step = Step::Sending(id);
            } else {
                now.failed += usize::from(images.contains(id));
            }
        }
        Step::Sending(id) => {
            let mut work = link.get();
            if work.sent == Some(*id) {
                work.sent = None;
                // As the renderer has it now. No event: it need not be told.
                if let Some(image) = images.get_mut_untracked(*id) {
                    image.texture_view_descriptor =
                        whole_view(image.texture_view_descriptor.as_ref());
                }
                sharpened.write(Sharpened(*id));
                now.done += 1;
                now.step = Step::Idle;
            } else if !images.contains(*id) {
                *work = Work::default();
                now.step = Step::Idle;
            }
        }
    }
}

/// Bytes across a row of blocks, rows of blocks, and bytes in one layer of
/// `level`.
fn level_bytes(image: &Image, level: u32) -> (u32, u32, usize) {
    let descriptor = &image.texture_descriptor;
    let (wide, high) = descriptor.format.block_dimensions();
    let block = descriptor.format.block_copy_size(None).unwrap_or(4);
    let across = (descriptor.size.width >> level).max(1).div_ceil(wide) * block;
    let down = (descriptor.size.height >> level).max(1).div_ceil(high);
    (across, down, across as usize * down as usize)
}

/// Writes `rows` rows of blocks, from row `from`, into a level of one layer
/// of `texture`.
fn write_rows(
    queue: &RenderQueue,
    texture: &Texture,
    (layer, level, across): (u32, u32, u32),
    (from, rows): (u32, u32),
    data: &[u8],
) {
    let format = texture.format();
    let (wide, high) = format.block_dimensions();
    let block = format.block_copy_size(None).unwrap_or(4);
    queue.write_texture(
        TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: Origin3d {
                x: 0,
                y: from * high,
                z: layer,
            },
            aspect: TextureAspect::All,
        },
        data,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(across),
            rows_per_image: Some(rows),
        },
        Extent3d {
            width: across / block * wide,
            height: rows * high,
            depth_or_array_layers: 1,
        },
    );
}

/// Half textures on their way to the card, oldest first.
#[derive(Resource, Default)]
struct Halves(VecDeque<(AssetId<Image>, Image)>);

/// Keeps Bevy from making the halves: it takes data for every level or none.
fn take_halves(mut extracted: ResMut<ExtractedAssets<GpuImage>>, mut halves: ResMut<Halves>) {
    let removed = &extracted.removed;
    halves.0.retain(|(id, _)| !removed.contains(id));
    let taken = extracted
        .extracted
        .extract_if(.., |(_, image)| is_half(image) && image.data.is_some());
    halves.0.extend(taken);
}

/// Makes the halves within what the frame's other textures left of the cap
/// (`loading.rs`).
fn make_halves(
    mut halves: ResMut<Halves>,
    mut images: ResMut<RenderAssets<GpuImage>>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    default_sampler: Res<DefaultImageSampler>,
    mut limiter: ResMut<RenderAssetBytesPerFrameLimiter>,
) {
    let cap = limiter.max_bytes.unwrap_or(usize::MAX);
    let written = limiter.bytes_written.get_mut();
    while *written < cap
        && let Some((id, image)) = halves.0.pop_front()
    {
        let data = image.data.as_deref().unwrap_or_default();
        let texture = device.create_texture(&image.texture_descriptor);
        let mut at = 0;
        for level in 1..image.texture_descriptor.mip_level_count {
            let (across, down, bytes) = level_bytes(&image, level);
            for layer in 0..image.texture_descriptor.size.depth_or_array_layers {
                let Some(texels) = data.get(at..at + bytes) else {
                    break;
                };
                let place = (layer, level, across);
                write_rows(&queue, &texture, place, (0, down), texels);
                at += bytes;
            }
        }
        *written += data.len();
        let view = image.texture_view_descriptor.as_ref();
        let texture_view = texture.create_view(view.unwrap_or(&TextureViewDescriptor::default()));
        let sampler = match &image.sampler {
            ImageSampler::Default => (**default_sampler).clone(),
            ImageSampler::Descriptor(descriptor) => device.create_sampler(&descriptor.as_wgpu()),
        };
        images.insert(
            id,
            GpuImage {
                texture,
                texture_view,
                sampler,
                texture_descriptor: image.texture_descriptor,
                texture_view_descriptor: image.texture_view_descriptor,
                had_data: true,
            },
        );
    }
}

/// How many rows of `across` bytes a frame may still write of `left`.
fn rows_now(left: u32, across: u32, cap: Option<usize>) -> u32 {
    cap.map_or(left, |cap| {
        let rows = u32::try_from(cap / across as usize).unwrap_or(u32::MAX);
        rows.max(1).min(left)
    })
}

/// Writes the waiting level, a frame's share at a time where that is
/// smoother, and lets the texture's view take it in when it is whole.
fn write_top(
    link: Res<Link>,
    mut images: ResMut<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
    mut texels: Local<Vec<u8>>,
) {
    let mut work = link.get();
    let Some(job) = &mut work.job else {
        return;
    };
    let id = job.image;
    let Some(image) = images.get_mut(id) else {
        return;
    };
    let size = image.texture_descriptor.size;
    let format = image.texture_descriptor.format;
    let (wide, high) = format.block_dimensions();
    let across = size.width.div_ceil(wide) * format.block_copy_size(None).unwrap_or(4);
    let down = size.height.div_ceil(high);
    let cap = crate::loading::Settings::get().sharpen_bytes_per_frame();
    // A cube's faces follow one another; a write stays within one.
    let (layer, row) = (job.row / down, job.row % down);
    let rows = rows_now(down - row, across, cap);
    let from = size_of::<Mark>() + job.row as usize * across as usize;
    texels.resize(rows as usize * across as usize, 0);
    job.top.read(from, &mut texels);
    write_rows(
        &queue,
        &image.texture,
        (layer, 0, across),
        (row, rows),
        &texels,
    );
    job.row += rows;
    if job.row == down * size.depth_or_array_layers {
        image.texture_view_descriptor = whole_view(image.texture_view_descriptor.as_ref());
        let view = image.texture_view_descriptor.clone().unwrap_or_default();
        image.texture_view = image.texture.create_view(&view);
        work.job = None;
        work.sent = Some(id);
    }
}

/// Goes in after `gpu_textures::read_from`, whose [`Parts`] it takes.
pub(crate) struct SharpenPlugin;

impl Plugin for SharpenPlugin {
    fn build(&self, app: &mut App) {
        let link = Link::default();
        app.init_resource::<Parts>()
            .insert_resource(link.clone())
            .init_resource::<Sharpening>()
            .add_message::<Sharpened>()
            .add_systems(Update, drive.after(startup::update));
        follow::<StandardMaterial>(app);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(link)
                .init_resource::<Halves>()
                .add_systems(
                    Render,
                    (
                        take_halves.before(prepare_assets::<GpuImage>),
                        (make_halves, write_top)
                            .chain()
                            .after(prepare_assets::<GpuImage>)
                            .before(prepare_assets::<RenderMesh>)
                            .before(crate::loading::uncap_before_meshes),
                    )
                        .in_set(RenderSystems::PrepareAssets),
                );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(folder: &Path, into: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|end| end == "rs")
                && !path.ends_with("sharpen.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                into.push((path, text));
            }
        }
    }

    /// A material made without either would go on drawing the blurred half,
    /// for as long as it lives. Array textures are the client's own, filled
    /// by itself, and never come in two parts.
    #[test]
    fn every_material_with_a_texture_is_made_again_when_it_is_sharpened() {
        let mut files = Vec::new();
        sources(
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut files,
        );
        let (mut textured, mut extended) = (Vec::new(), 0);
        for (path, text) in &files {
            for part in text.split("#[derive(").skip(1) {
                let Some((derived, rest)) = part.split_once(")]") else {
                    continue;
                };
                if !derived.contains("AsBindGroup") {
                    continue;
                }
                let body = &rest[..rest.find("\n}").unwrap()];
                let name = body.split("struct ").nth(1).unwrap();
                let name = name.split([' ', '{', '<']).next().unwrap();
                let fields: Vec<&str> = body.split("#[texture(").skip(1).collect();
                let single: Vec<&&str> = fields
                    .iter()
                    .filter(|field| !field.split(')').next().unwrap().contains("dimension"))
                    .collect();
                for field in &single {
                    let field = &field[..field.find("Handle<").unwrap()];
                    let place = path.display();
                    assert!(field.contains("#[dependency]"), "{place}: {name}: {field}");
                }
                if !single.is_empty() {
                    textured.push(name.to_owned());
                }
            }
            // One built on Bevy's has that one's textures.
            for part in text.split("ExtendedMaterial<StandardMaterial, ").skip(1) {
                let name = part.split('>').next().unwrap();
                let follows = |text: &str| {
                    text.split("follow_extended::<StandardMaterial, ")
                        .skip(1)
                        .any(|part| part.split('>').next().unwrap().ends_with(name))
                };
                assert!(files.iter().any(|(_, text)| follows(text)), "{name}");
                extended += 1;
            }
        }
        // Two materials may have one name: as many follow as there are.
        for name in &textured {
            let follows = format!("sharpen::follow::<{name}>");
            let follows = files.iter().map(|(_, text)| text.matches(&follows).count());
            let there = textured.iter().filter(|other| *other == name).count();
            assert_eq!(follows.sum::<usize>(), there, "{name}");
        }
        assert!(extended >= 2, "a weapon's coat and its liquid not seen");
        for name in ["GlowMaterial", "ShadeMaterial", "Fringe", "Air"] {
            assert!(
                textured.iter().any(|found| found == name),
                "{name} not seen"
            );
        }
    }

    /// Bevy draws no sky that is not viewed as a cube.
    #[test]
    fn a_cube_stays_one_as_it_is_sharpened() {
        let mut sky = Image {
            texture_view_descriptor: Some(TextureViewDescriptor {
                dimension: Some(TextureViewDimension::Cube),
                ..default()
            }),
            ..default()
        };
        let mut wall = Image::default();
        for (image, dimension) in [
            (&mut sky, Some(TextureViewDimension::Cube)),
            (&mut wall, None),
        ] {
            Parts::default().enlarge(Path::new("hub/a.png"), Mark::default(), image);
            assert!(is_half(image));
            let half = image.texture_view_descriptor.as_ref();
            assert_eq!(half.and_then(|view| view.dimension), dimension);
            let whole = whole_view(half);
            assert_eq!(whole.as_ref().and_then(|view| view.dimension), dimension);
            assert!(whole.is_none_or(|view| view.base_mip_level == 0));
        }
    }

    #[test]
    fn whoever_draws_with_a_sharpened_texture_is_made_again_and_nobody_else() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .add_message::<Sharpened>()
            .add_systems(Update, remake::<StandardMaterial, Own>);
        let [wall, floor] =
            [1, 2].map(|n| Handle::Uuid(bevy::asset::uuid::Uuid::from_u128(n), default()));
        let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        let mut add = |color, relief| {
            materials.add(StandardMaterial {
                base_color_texture: color,
                normal_map_texture: relief,
                ..default()
            })
        };
        let users = [
            add(Some(wall.clone()), None),
            add(Some(floor.clone()), Some(wall.clone())),
        ];
        let _other = add(Some(floor), None);
        app.update();
        app.update();
        app.world_mut()
            .resource_mut::<Messages<AssetEvent<StandardMaterial>>>()
            .clear();
        app.world_mut().write_message(Sharpened(wall.id()));
        app.update();
        let messages = app
            .world()
            .resource::<Messages<AssetEvent<StandardMaterial>>>();
        let mut made: Vec<_> = messages
            .get_cursor()
            .read(messages)
            .filter_map(|event| match event {
                AssetEvent::Modified { id } => Some(*id),
                _ => None,
            })
            .collect();
        made.sort();
        let mut users: Vec<_> = users.iter().map(Handle::id).collect();
        users.sort();
        assert_eq!(made, users);
    }

    #[test]
    fn a_fight_and_a_loading_screen_are_left_alone_and_the_maker_shows_one_body() {
        let hub = Now {
            hub: true,
            fight: true,
            ..default()
        };
        assert_eq!(turn(hub), Turn::Everyones);
        assert_eq!(
            turn(Now {
                loading: true,
                ..hub
            }),
            Turn::Nobodys
        );
        let fight = Now {
            fight: true,
            ..default()
        };
        assert_eq!(turn(fight), Turn::Nobodys);
        assert_eq!(turn(Now::default()), Turn::Own);
        let maker = Now {
            maker: true,
            loading: true,
            ..default()
        };
        assert_eq!(turn(maker), Turn::Own);
    }

    #[test]
    fn a_frame_writes_its_share_and_always_one_row() {
        assert_eq!(rows_now(1024, 16384, None), 1024);
        assert_eq!(rows_now(1024, 16384, Some(1024 * 1024)), 64);
        assert_eq!(rows_now(10, 16384, Some(1024 * 1024)), 10);
        assert_eq!(rows_now(10, 16384, Some(1)), 1);
    }

    #[test]
    fn near_is_to_the_wall_not_to_the_middle_of_the_building() {
        let hall = Aabb::from_min_max(Vec3::splat(-10.0), Vec3::splat(10.0));
        let place = GlobalTransform::from(Transform::from_xyz(100.0, 0.0, 0.0));
        let from = |x| distance(Vec3::new(x, 0.0, 0.0), &place, Some(&hall));
        assert!((from(80.0) - 10.0).abs() < 1e-3);
        assert!(from(95.0) < 1e-3);
        assert!((distance(Vec3::ZERO, &place, None) - 100.0).abs() < 1e-3);
    }
}
