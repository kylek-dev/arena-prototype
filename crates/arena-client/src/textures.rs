//! Stylized surface textures for procedural geometry. Presentation only.
//!
//! Arena stone comes from prepared CC0 tiling PNGs (see assets/textures/README.md)
//! and is attached to its materials only after loading, so a missing file leaves
//! the original flat colour rather than invisible geometry. Character textures are
//! original "painted light" gradients generated here at startup.
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

pub const FLOOR_PATH: &str = "textures/stone-floor.png";
pub const BRICKS_PATH: &str = "textures/stone-bricks.png";
/// Original painted pillar granite (`arena-textures` granite painter).
pub const GRANITE_PATH: &str = "textures/stone-granite.png";
pub const STONE_WALL_PATH: &str = "textures/stone-wall.png";
pub const WOOD_PATH: &str = "textures/wood-planks.png";
pub const GRATE_PATH: &str = "textures/metal-grate.png";
pub const PANELS_PATH: &str = "textures/metal-panels.png";
pub const SAND_PATH: &str = "textures/ground-sand.png";
pub const SNOW_PATH: &str = "textures/ground-snow.png";
pub const GRASS_PATH: &str = "textures/ground-grass.png";
/// Metres covered by one repeat of each tiling texture.
pub const FLOOR_TILE: f32 = 4.0;
pub const BRICKS_TILE: f32 = 2.0;
/// Granite has no direction, so it tiles in world space like the rest.
pub const GRANITE_TILE: f32 = 2.0;

fn sampler(address_v: ImageAddressMode) -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: address_v,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        // wgpu clamps this to 1 where anisotropic filtering is unavailable.
        anisotropy_clamp: 8,
        ..default()
    })
}

/// A unit cube whose UVs follow world position, so scaled boxes tile at a
/// constant texel density and neighbouring boxes continue the same pattern.
/// The transform keeps its scale because camera collision reads it.
pub fn tiled_cube(transform: &Transform, tile: f32) -> Mesh {
    let mut mesh = Cuboid::from_size(Vec3::ONE).mesh().build();
    let uvs: Vec<[f32; 2]> = {
        let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(values)) => values,
            _ => unreachable!("cuboid meshes have float positions"),
        };
        let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(values)) => values,
            _ => unreachable!("cuboid meshes have float normals"),
        };
        positions
            .iter()
            .zip(normals)
            .map(|(p, n)| {
                let world = transform.translation + Vec3::from(*p) * transform.scale;
                let n = Vec3::from(*n);
                let uv = if n.y.abs() > 0.5 {
                    Vec2::new(world.x, world.z)
                } else if n.x.abs() > 0.5 {
                    // Walls keep courses horizontal: v runs down the face.
                    Vec2::new(world.z * n.x.signum(), -world.y)
                } else {
                    Vec2::new(-world.x * n.z.signum(), -world.y)
                };
                (uv / tile).to_array()
            })
            .collect()
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

/// A unit hexagonal prism (corners on ±X, flat faces on ±Z, matching the
/// rules' pillar) inscribed in the unit cube that `transform` scales, with
/// world-aligned UVs like `tiled_cube`: each side runs along its own face,
/// rows follow world height, and the caps follow world position.
pub fn tiled_hexagon(transform: &Transform, tile: f32) -> Mesh {
    let world = |p: Vec3| transform.translation + p * transform.scale;
    let corners = crate::prism::hexagon_corners(Vec3::ZERO, 0.5, 0.5);
    let (mut positions, mut normals, mut uvs, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut face = |points: &[Vec3], normal: Vec3, uv: &dyn Fn(Vec3) -> Vec2| {
        let first = positions.len() as u32;
        for &p in points {
            positions.push(p.to_array());
            normals.push(normal.to_array());
            uvs.push((uv(world(p)) / tile).to_array());
        }
        // A fan, wound so its front faces outward.
        let winding = (points[1] - points[0])
            .cross(points[2] - points[0])
            .dot(normal);
        for i in 1..points.len() as u32 - 1 {
            if winding > 0.0 {
                indices.extend([first, first + i, first + i + 1]);
            } else {
                indices.extend([first, first + i + 1, first + i]);
            }
        }
    };
    for i in 0..6 {
        let (a, b) = (corners[i], corners[(i + 1) % 6]);
        // Local normal (Bevy applies the inverse-transpose for scale); the UV
        // runs along the face as it stands in the world.
        let edge = b - a;
        let normal = Vec3::new(edge.z, 0.0, -edge.x).normalize();
        let along = (world(b) - world(a)).normalize();
        let quad = [
            a - Vec3::Y * 0.5,
            b - Vec3::Y * 0.5,
            b + Vec3::Y * 0.5,
            a + Vec3::Y * 0.5,
        ];
        face(&quad, normal, &|w| Vec2::new(w.dot(along), -w.y));
    }
    let cap = |y: f32| corners.map(|c| c + Vec3::Y * y);
    face(&cap(0.5), Vec3::Y, &|w| Vec2::new(w.x, w.z));
    face(&cap(-0.5), Vec3::NEG_Y, &|w| Vec2::new(w.x, w.z));
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

fn to_linear(value: u8) -> f32 {
    let c = f32::from(value) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Whether an asset path belongs to a character model: the kits and the
/// weapons classes hold (ADR 0127), not the unequipped ones.
fn is_character_asset(path: &bevy::asset::AssetPath) -> bool {
    path.path().starts_with("characters")
        || path
            .path()
            .to_str()
            .is_some_and(|path| crate::spell_vfx::registry::Registry::embedded().holds(path))
}

/// Whether an asset path belongs to a hub model (`hub/models/*.glb`) or to
/// an arena map's own art (`arenas/<map>/`) or armor (`gear/`), made and seen in the same way.
fn is_scenery_model(path: &bevy::asset::AssetPath) -> bool {
    ["hub/models", "arenas", "gear"]
        .iter()
        .any(|folder| path.path().starts_with(folder))
}

/// Give textures of character and hub glTFs the same mip chain as arena
/// textures. glTF images load without mips, so distant models shimmer and
/// sample neighbouring UV islands as specks. Character colour textures get
/// mips; hub models get them for their normal maps too, which are seen from
/// much farther away. Runs a few milliseconds' worth a frame: the town's
/// textures arrive in bursts, and doing them all at once held the page's
/// only thread for seconds. [`hold_until_prepared`] queues them.
pub fn mip_model_textures(mut images: ResMut<Assets<Image>>, mut mips: ResMut<MipQueue>) {
    // What `attach_arena_textures` left of the frame's budget.
    let Some(budget) = models_share(std::mem::take(&mut mips.spent)) else {
        return;
    };
    let start = bevy::platform::time::Instant::now();
    let over = || start.elapsed() > budget;
    let MipQueue { waiting, held, .. } = &mut *mips;
    budgeted(
        std::iter::from_fn(|| waiting.pop_front()),
        over,
        |(id, linear_too)| {
            if let Some(mut image) = images.get_mut(id) {
                if mip_chain(&mut image, linear_too) {
                    anisotropic(&mut image.sampler);
                }
                release(&mut image, held, id);
            }
        },
    );
}

/// Keeps images out of the render world while this client still has to
/// change them: model and arena textures until they have their mips, the
/// sky until it is viewed as a cube. Bevy sends an image to the GPU in the
/// frame it is added, and again whole after each change, so every such
/// texture was uploaded twice: the town's about 1.1 GB more than it needed
/// on the user's GPU while they loaded (their report of 2026-12-17: driver
/// work starved their audio). Runs right after the frame's asset events,
/// before the render world sees them; [`release`] lets each one go.
pub fn hold_until_prepared(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut mips: ResMut<MipQueue>,
    arena: Option<Res<ArenaTextures>>,
    sky: Option<Res<crate::sky::Sky>>,
) {
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let id = *id;
        let model = server.get_path(id).and_then(|path| model_mips(&path));
        let arena_normal = arena.as_ref().and_then(|arena| arena.waiting(id));
        let Some(image) = images.get(id) else {
            continue;
        };
        let model = model.filter(|&linear_too| wants_mips(image, linear_too));
        let changes = model.is_some()
            || arena_normal.is_some_and(|normal| wants_mips(image, normal))
            || sky.as_ref().is_some_and(|sky| sky.waiting(id, &images));
        if let Some(linear_too) = model {
            mips.waiting.push_back((id, linear_too));
        }
        if changes && let Some(mut image) = images.get_mut(id) {
            hold(&mut image, &mut mips.held, id);
        }
    }
}

/// The same for an infusion's texture loaded again after an edit (the
/// infusion lab, ADR 0206): Bevy tells of it as a change, not a new image.
pub(crate) fn hold_changed_infusions(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut mips: ResMut<MipQueue>,
) {
    for event in events.read() {
        let AssetEvent::Modified { id } = event else {
            continue;
        };
        let id = *id;
        let ours = server
            .get_path(id)
            .is_some_and(|path| path.path().starts_with("textures/infusions"));
        // Once it has its mips, the change was ours.
        if ours
            && !mips.held.contains_key(&id)
            && images.get(id).is_some_and(|image| wants_mips(image, true))
            && let Some(mut image) = images.get_mut(id)
        {
            hold(&mut image, &mut mips.held, id);
            mips.waiting.push_back((id, true));
        }
    }
}

/// Takes an image out of the render world, remembering its usage.
fn hold(image: &mut Image, held: &mut HeldImages, id: AssetId<Image>) {
    if image.asset_usage.contains(RenderAssetUsages::RENDER_WORLD) {
        held.insert(id, image.asset_usage);
        image.asset_usage.remove(RenderAssetUsages::RENDER_WORLD);
    }
}

/// Gives a held image back to the render world, which sends it to the GPU
/// once, as it now is.
pub(crate) fn release(image: &mut Image, held: &mut HeldImages, id: AssetId<Image>) {
    if let Some(usage) = held.remove(&id) {
        image.asset_usage = usage;
    }
}

/// Images held from the render world and the usage each gets back.
pub(crate) type HeldImages = std::collections::HashMap<AssetId<Image>, RenderAssetUsages>;

/// Whether a model's texture gets mips, and for linear data too: `None`
/// for images that are not a character's, the hub's or an infusion's.
fn model_mips(path: &bevy::asset::AssetPath) -> Option<bool> {
    let wall = |path: &str| path.starts_with("textures/scenery/bone-wall");
    if is_scenery_model(path)
        || path.path().starts_with("textures/infusions")
        || path.path().to_str().is_some_and(wall)
    {
        Some(true)
    } else if is_character_asset(path) {
        Some(false)
    } else {
        None
    }
}

/// What is left of the frame's mip budget after arena textures `spent`
/// some, or `None` when they used it all (model mips then wait a frame).
fn models_share(spent: std::time::Duration) -> Option<std::time::Duration> {
    mip_budget()
        .checked_sub(spent)
        .filter(|left| !left.is_zero())
}

/// Does `work` on items from `items` until `over` says the frame's budget
/// is spent, always at least one item; the rest wait for the next frame.
/// The iterator is only advanced for items that are worked.
pub(crate) fn budgeted<T>(
    items: impl IntoIterator<Item = T>,
    over: impl Fn() -> bool,
    mut work: impl FnMut(T),
) -> usize {
    let mut done = 0;
    for item in items {
        work(item);
        done += 1;
        if over() {
            break;
        }
    }
    done
}

/// Model textures still waiting for their mips (and whether linear data
/// gets them too); the hub cover waits for it to empty.
#[derive(Resource, Default)]
pub struct MipQueue {
    waiting: std::collections::VecDeque<(AssetId<Image>, bool)>,
    /// What arena textures spent of this frame's budget, before the
    /// models' share (`attach_arena_textures` runs first).
    spent: std::time::Duration,
    /// Images kept from the GPU until they are ready ([`hold_until_prepared`]),
    /// with the usage they get back.
    held: HeldImages,
}

impl MipQueue {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Forgets the textures of a map that has gone.
    pub(crate) fn forget(&mut self, images: &std::collections::HashSet<AssetId<Image>>) {
        self.waiting.retain(|(id, _)| !images.contains(id));
        self.held.retain(|id, _| !images.contains(id));
    }

    /// Gives a held image back to the render world.
    pub(crate) fn release(&mut self, image: &mut Image, id: AssetId<Image>) {
        release(image, &mut self.held, id);
    }
}

/// Time a frame may spend on texture mips, arena and model textures
/// together, before the rest wait a frame (`mip_budget_ms` in
/// `assets/data/loading.toml`). GPU uploads have their own cap
/// (`crate::loading`).
fn mip_budget() -> std::time::Duration {
    crate::loading::Settings::get().mip_budget()
}

/// Trilinear and 8× anisotropic filtering, as the arena's own textures have.
/// glTF samplers ask for neither, so roof tiles, cobbles and timber seen at a
/// glancing angle blur into smears. Only for images that now have mips: the
/// filter needs them.
pub(crate) fn anisotropic(sampler: &mut ImageSampler) {
    let mut descriptor = match sampler {
        ImageSampler::Descriptor(descriptor) => descriptor.clone(),
        ImageSampler::Default => ImageSamplerDescriptor::default(),
    };
    descriptor.mag_filter = ImageFilterMode::Linear;
    descriptor.min_filter = ImageFilterMode::Linear;
    descriptor.mipmap_filter = ImageFilterMode::Linear;
    // wgpu clamps this to 1 where anisotropic filtering is unavailable.
    descriptor.anisotropy_clamp = 8;
    *sampler = ImageSampler::Descriptor(descriptor);
}

/// Append a gamma-correct box-filtered mip chain to an sRGB RGBA8 image.
/// Bevy 0.20 does not generate mips for PNGs; without them the painted
/// detail shimmers at camera distance. Returns false if left unchanged.
pub fn add_mips(image: &mut Image) -> bool {
    mip_chain(image, false)
}

/// `add_mips`, and with `linear_too` also for linear RGBA8 data such as
/// normal maps, averaged as stored rather than through the sRGB curve.
///
/// In 16-bit integers through lookup tables, not floats: the hub's 215
/// textures took 2.9 s natively in floats (several times that in the
/// browser, on its one thread), about four times their JPEG decoding.
fn mip_chain(image: &mut Image, linear_too: bool) -> bool {
    if !wants_mips(image, linear_too) {
        return false;
    }
    let srgb = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let Some(base) = image.data.as_ref() else {
        return false;
    };
    let tables = srgb_tables();
    // Colour channels in 16-bit linear light (or as stored), alpha as stored.
    let decode = |value: u8| {
        if srgb {
            tables.to_linear[value as usize]
        } else {
            u16::from(value) * 257
        }
    };
    let as_stored = |value: u16| ((u32::from(value) * 255 + 32_767) / 65_535) as u8;
    let encode = |value: u16| {
        if srgb {
            tables.to_srgb[value as usize]
        } else {
            as_stored(value)
        }
    };
    let (mut width, mut height) = (image.width(), image.height());
    // The base level as 16-bit values, read straight from the bytes; each
    // level below is averaged from the one above.
    let mut level: Vec<u16> = Vec::new();
    let mut next: Vec<u16> = Vec::new();
    let mut out: Vec<u8> = Vec::with_capacity(base.len() / 3 + 16);
    let mut levels = 1;
    while width > 1 || height > 1 {
        let (next_w, next_h) = ((width / 2).max(1), (height / 2).max(1));
        next.clear();
        next.resize((next_w * next_h * 4) as usize, 0);
        let first = levels == 1;
        let at = |i: usize, c: usize| -> u32 {
            if first {
                let v = base[i];
                u32::from(if c == 3 {
                    u16::from(v) * 257
                } else {
                    decode(v)
                })
            } else {
                u32::from(level[i])
            }
        };
        if width >= 2 && height >= 2 {
            let row_stride = (width * 4) as usize;
            for y in 0..next_h {
                let row0 = (y * 2) as usize * row_stride;
                let row1 = row0 + row_stride;
                let dst_row = (y * next_w * 4) as usize;
                for x in 0..next_w {
                    let c0 = (x * 8) as usize;
                    let dst = dst_row + (x * 4) as usize;
                    for c in 0..4 {
                        let sum = at(row0 + c0 + c, c)
                            + at(row0 + c0 + 4 + c, c)
                            + at(row1 + c0 + c, c)
                            + at(row1 + c0 + 4 + c, c);
                        next[dst + c] = ((sum + 2) >> 2) as u16;
                    }
                }
            }
        } else {
            // A one-texel-wide or -tall level: its edge texel counts twice.
            let texel = |x: u32, y: u32, c: usize| {
                at(
                    ((y.min(height - 1) * width + x.min(width - 1)) * 4) as usize + c,
                    c,
                )
            };
            for y in 0..next_h {
                for x in 0..next_w {
                    let to = ((y * next_w + x) * 4) as usize;
                    for c in 0..4 {
                        let sum = texel(x * 2, y * 2, c)
                            + texel(x * 2 + 1, y * 2, c)
                            + texel(x * 2, y * 2 + 1, c)
                            + texel(x * 2 + 1, y * 2 + 1, c);
                        next[to + c] = ((sum + 2) >> 2) as u16;
                    }
                }
            }
        }
        for p in next.as_chunks::<4>().0 {
            out.extend_from_slice(&[encode(p[0]), encode(p[1]), encode(p[2]), as_stored(p[3])]);
        }
        std::mem::swap(&mut level, &mut next);
        (width, height) = (next_w, next_h);
        levels += 1;
    }
    let mut data = image.data.take().unwrap_or_default();
    data.extend_from_slice(&out);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    true
}

/// Whether [`mip_chain`] would give this image mips: a single-layer RGBA8
/// image with data and none yet (linear data only with `linear_too`).
fn wants_mips(image: &Image, linear_too: bool) -> bool {
    let format = match image.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb => true,
        TextureFormat::Rgba8Unorm => linear_too,
        _ => false,
    };
    format
        && image.texture_descriptor.mip_level_count == 1
        && image.texture_descriptor.size.depth_or_array_layers == 1
        && image.data.is_some()
}

/// sRGB bytes to 16-bit linear light and back, built once.
struct SrgbTables {
    to_linear: [u16; 256],
    to_srgb: Box<[u8]>,
}

fn srgb_tables() -> &'static SrgbTables {
    static TABLES: std::sync::OnceLock<SrgbTables> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| SrgbTables {
        to_linear: std::array::from_fn(|i| (to_linear(i as u8) * 65_535.0).round() as u16),
        to_srgb: (0..=u16::MAX)
            .map(|v| to_srgb(f32::from(v) / 65_535.0))
            .collect(),
    })
}

struct Pending {
    image: Handle<Image>,
    materials: Vec<Handle<StandardMaterial>>,
    done: bool,
    /// A normal map, for the material's normal slot.
    normal: bool,
}

/// Arena textures waiting to be attached once loaded (and mipmapped);
/// none without a map (`map_package`).
#[derive(Resource, Default)]
pub struct ArenaTextures {
    pending: Vec<Pending>,
}

impl ArenaTextures {
    pub(crate) fn images(&self) -> impl Iterator<Item = AssetId<Image>> + '_ {
        self.pending.iter().map(|p| p.image.id())
    }
    /// Whether `id` is a texture still to be attached, and a normal map.
    fn waiting(&self, id: AssetId<Image>) -> Option<bool> {
        self.pending
            .iter()
            .find(|p| !p.done && p.image.id() == id)
            .map(|p| p.normal)
    }
    /// How many of the textures are attached, of how many.
    pub(crate) fn progress(&self) -> (usize, usize) {
        (
            self.pending.iter().filter(|p| p.done).count(),
            self.pending.len(),
        )
    }
    /// Loads each tiling texture and remembers which materials it belongs to.
    /// `normals` are normal maps: loaded as data, not colour, and attached
    /// to the material's normal slot.
    pub fn load(
        server: &AssetServer,
        sets: impl IntoIterator<Item = (&'static str, Vec<Handle<StandardMaterial>>)>,
        normals: impl IntoIterator<Item = (&'static str, Vec<Handle<StandardMaterial>>)>,
    ) -> Self {
        let pending = |normal: bool| {
            move |(path, materials): (&'static str, Vec<Handle<StandardMaterial>>)| Pending {
                image: server
                    .load_builder()
                    .with_settings(move |settings: &mut ImageLoaderSettings| {
                        settings.is_srgb = !normal;
                        settings.sampler = sampler(ImageAddressMode::Repeat);
                    })
                    .load(path),
                materials,
                done: false,
                normal,
            }
        };
        Self {
            pending: sets
                .into_iter()
                .map(pending(false))
                .chain(normals.into_iter().map(pending(true)))
                .collect(),
        }
    }
}

pub fn attach_arena_textures(
    server: Res<AssetServer>,
    mut textures: ResMut<ArenaTextures>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mips: ResMut<MipQueue>,
) {
    for pending in textures.pending.iter_mut().filter(|p| !p.done) {
        if server
            .get_load_state(pending.image.id())
            .is_some_and(|state| state.is_failed())
        {
            warn!("Arena texture failed to load; keeping flat colours");
            pending.done = true;
        }
    }
    // Mips for loaded textures within the frame's budget, shared with the
    // models' (all at once held the page's only thread while the loading
    // screen was up: the user's report of 2026-12-14).
    let start = bevy::platform::time::Instant::now();
    let over = || start.elapsed() > mip_budget();
    let loaded: Vec<usize> = (0..textures.pending.len())
        .filter(|&i| !textures.pending[i].done && images.contains(textures.pending[i].image.id()))
        .collect();
    budgeted(loaded, over, |i| {
        let pending = &mut textures.pending[i];
        // Changed only when there is something to do: a compressed texture
        // lives on the GPU alone, and sent again from here would be blank.
        let id = pending.image.id();
        let changes = mips.held.contains_key(&id)
            || images
                .get(id)
                .is_some_and(|image| wants_mips(image, pending.normal));
        if changes {
            let Some(mut image) = images.get_mut(id) else {
                return;
            };
            mip_chain(&mut image, pending.normal);
            release(&mut image, &mut mips.held, id);
        }
        for handle in &pending.materials {
            if let Some(mut material) = materials.get_mut(handle.id()) {
                if pending.normal {
                    material.normal_map_texture = Some(pending.image.clone());
                } else {
                    material.base_color_texture = Some(pending.image.clone());
                }
            }
        }
        pending.done = true;
    });
    mips.spent = start.elapsed();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Skin,
    Cloth,
    Leather,
    Hair,
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft, wrap-around brush variation in roughly -1..1 (periodic in u).
fn mottle(u: f32, v: f32, seed: f32) -> f32 {
    (f32::sin(TAU * 3.0 * u + 5.0 * v + seed)
        + 0.6 * f32::sin(TAU * 5.0 * u - 9.0 * v + 1.7 + seed)
        + 0.4 * f32::sin(TAU * 8.0 * u + 13.0 * v + 2.0 * seed))
        / 2.0
}

/// Linear albedo multiplier for sphere/capsule UVs (u around, v top→bottom).
/// Light is painted in: warm tops fall to cool, hue-shifted undersides.
pub fn paint(kind: Paint, u: f32, v: f32) -> Vec3 {
    let shade = smoothstep(0.15, 1.0, v);
    let (light, shadow, variation) = match kind {
        Paint::Skin => (
            Vec3::new(1.0, 0.97, 0.93),
            Vec3::new(0.78, 0.68, 0.76),
            0.025,
        ),
        Paint::Cloth => (
            Vec3::new(0.97, 0.95, 0.90),
            Vec3::new(0.58, 0.60, 0.75),
            0.05,
        ),
        Paint::Leather => (
            Vec3::new(1.0, 0.95, 0.88),
            Vec3::new(0.52, 0.52, 0.64),
            0.07,
        ),
        Paint::Hair => (Vec3::new(1.0, 0.97, 0.92), Vec3::new(0.56, 0.52, 0.64), 0.0),
    };
    let mut color = light.lerp(shadow, shade) * (1.0 + variation * mottle(u, v, 0.4));
    match kind {
        Paint::Skin => {}
        Paint::Cloth => {
            // A darker hem with a dashed light stitch above it.
            let hem = smoothstep(0.79, 0.81, v) * (1.0 - smoothstep(0.89, 0.91, v));
            color *= 1.0 - 0.28 * hem;
            let stitch = (1.0 - smoothstep(0.004, 0.010, (v - 0.775).abs()))
                * f32::from(u8::from((u * 40.0).fract() < 0.55));
            color = color.lerp(Vec3::new(1.0, 0.97, 0.90), stitch * 0.85);
        }
        Paint::Leather => {
            let scuff = smoothstep(0.55, 0.9, mottle(u * 2.0 % 1.0, v * 1.7, 2.3));
            color = color.lerp(Vec3::splat(1.0), 0.10 * scuff);
        }
        Paint::Hair => {
            // Strands radiate from the crown pole; a sheen band catches the light.
            let s = (u * 36.0 + 0.08 * f32::sin(TAU * 4.0 * u)).fract();
            let strand = 0.78 + 0.22 * (1.0 - (2.0 * s - 1.0).powi(2));
            let sheen = (-((v - 0.32) / 0.07).powi(2)).exp() * (0.4 + 0.6 * strand);
            color = color * strand + Vec3::splat(0.22 * sheen);
        }
    }
    color.min(Vec3::ONE).max(Vec3::ZERO)
}

/// Shared character textures, created once; materials reference them.
#[derive(Resource, Clone, Default)]
pub struct PaintedTextures {
    pub skin: Handle<Image>,
    pub cloth: Handle<Image>,
    pub leather: Handle<Image>,
    pub hair: Handle<Image>,
}

pub fn painted_image(kind: Paint) -> Image {
    let (width, height) = if kind == Paint::Hair {
        (256, 64)
    } else {
        (128, 64)
    };
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let color = paint(
                kind,
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            );
            data.extend([to_srgb(color.x), to_srgb(color.y), to_srgb(color.z), 255]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = sampler(ImageAddressMode::ClampToEdge);
    add_mips(&mut image);
    image
}

impl PaintedTextures {
    pub fn new(images: &mut Assets<Image>) -> Self {
        Self {
            skin: images.add(painted_image(Paint::Skin)),
            cloth: images.add(painted_image(Paint::Cloth)),
            leather: images.add(painted_image(Paint::Leather)),
            hair: images.add(painted_image(Paint::Hair)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgeted_work_stops_when_the_frame_is_spent_but_always_does_one() {
        use std::cell::Cell;
        // A clock that spends 4 ms per item against a 6 ms budget: two items
        // fit, the rest stay queued for the next frame.
        let spent = Cell::new(0);
        let mut queue: std::collections::VecDeque<u32> = (1..=5).collect();
        let mut worked = Vec::new();
        let done = budgeted(
            std::iter::from_fn(|| queue.pop_front()),
            || spent.get() > 6,
            |item| {
                spent.set(spent.get() + 4);
                worked.push(item);
            },
        );
        assert_eq!((done, worked.clone()), (2, vec![1, 2]));
        assert_eq!(queue, [3, 4, 5]);
        // Already over budget: still one item, so work always advances.
        let mut worked = Vec::new();
        assert_eq!(budgeted([7, 8], || true, |item| worked.push(item)), 1);
        assert_eq!(worked, vec![7]);
        assert_eq!(budgeted(Vec::<u32>::new(), || false, |_| {}), 0);
    }

    #[test]
    fn arena_and_model_mips_share_one_budget_a_frame() {
        use std::time::Duration;
        let budget = mip_budget();
        assert!(budget >= Duration::from_millis(5), "the test spends 4 ms");
        assert_eq!(models_share(Duration::ZERO), Some(budget));
        assert_eq!(
            models_share(Duration::from_millis(4)),
            Some(budget - Duration::from_millis(4))
        );
        // Arena textures spent it all (or more, doing their one): models wait.
        assert_eq!(models_share(budget), None);
        assert_eq!(models_share(budget * 3), None);
    }

    #[test]
    fn textures_still_to_change_stay_off_the_gpu_until_they_have_their_mips() {
        use bevy::asset::{AssetEventSystems, AssetPlugin};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_resource::<MipQueue>()
            .add_systems(PostUpdate, hold_until_prepared.after(AssetEventSystems));
        let image = |mips: u32| {
            let mut image = Image::new_fill(
                Extent3d {
                    width: 8,
                    height: 8,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                &[200, 100, 50, 255],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            image.texture_descriptor.mip_level_count = mips;
            image
        };
        let (arena, other, mipped) = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            (
                images.add(image(1)),
                images.add(image(1)),
                images.add(image(4)),
            )
        };
        let pending = |image: &Handle<Image>| Pending {
            image: image.clone(),
            materials: Vec::new(),
            done: false,
            normal: false,
        };
        app.insert_resource(ArenaTextures {
            pending: vec![pending(&arena), pending(&mipped)],
        });
        app.update();
        let usage = |app: &App, handle: &Handle<Image>| {
            app.world()
                .resource::<Assets<Image>>()
                .get(handle)
                .unwrap()
                .asset_usage
        };
        // Added this frame: the arena texture is held from the render world
        // until it has mips; an image nothing changes, or one that already
        // has mips, goes to the GPU at once.
        assert_eq!(usage(&app, &arena), RenderAssetUsages::MAIN_WORLD);
        assert_eq!(usage(&app, &other), RenderAssetUsages::default());
        assert_eq!(usage(&app, &mipped), RenderAssetUsages::default());
        // Its mips made and attached, it goes, once, with them.
        app.add_systems(Update, attach_arena_textures);
        app.world_mut()
            .resource_mut::<Messages<AssetEvent<Image>>>()
            .clear();
        app.update();
        // One that has its mips is not touched: changed, it would be sent to
        // the GPU again, and a compressed one has nothing left to send.
        let changed: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<AssetEvent<Image>>>()
            .drain()
            .filter_map(|event| match event {
                AssetEvent::Modified { id } => Some(id),
                _ => None,
            })
            .collect();
        assert!(changed.contains(&arena.id()) && !changed.contains(&mipped.id()));
        let images = app.world().resource::<Assets<Image>>();
        let attached = images.get(&arena).unwrap();
        assert_eq!(attached.texture_descriptor.mip_level_count, 4);
        assert_eq!(attached.asset_usage, RenderAssetUsages::default());
        assert!(app.world().resource::<MipQueue>().held.is_empty());
    }

    #[test]
    fn hexagon_prism_faces_outward_and_fits_its_box() {
        let transform = Transform::from_xyz(2.0, 5.0, -3.0).with_scale(Vec3::new(9.0, 10.0, 9.0));
        let mesh = tiled_hexagon(&transform, 2.0);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            unreachable!()
        };
        let Some(bevy::mesh::Indices::U32(indices)) = mesh.indices() else {
            unreachable!()
        };
        // Six quads and two six-corner caps, in the unit cube the transform
        // scales (the venue keeps the scaled transform on the entity).
        assert_eq!(positions.len(), 6 * 4 + 2 * 6);
        assert_eq!(indices.len(), (6 * 2 + 2 * 4) * 3);
        for p in positions {
            assert!(Vec3::from(*p).abs().max_element() <= 0.5 + 1e-6);
        }
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            unreachable!()
        };
        // Side UVs span the real 10 m height at the 2 m tile.
        let v: Vec<f32> = uvs.iter().take(24).map(|uv| uv[1]).collect();
        let span =
            v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
        assert!((span - 5.0).abs() < 1e-4);
        for triangle in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[triangle[k] as usize]));
            let facing = (b - a).cross(c - a);
            let normal = Vec3::from(normals[triangle[0] as usize]);
            assert!(facing.dot(normal) > 0.0, "inward triangle {triangle:?}");
            // Every face points away from the prism's axis.
            assert!(((a + b + c) / 3.0).dot(normal) > 0.0);
        }
    }

    #[test]
    fn tiled_cube_uvs_follow_world_scale_and_continue_across_neighbours() {
        let uv_range = |transform: Transform, axis: Vec3| {
            let mesh = tiled_cube(&transform, 2.0);
            let Some(VertexAttributeValues::Float32x3(normals)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                unreachable!()
            };
            let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                unreachable!()
            };
            let face: Vec<Vec2> = normals
                .iter()
                .zip(uvs)
                .filter(|(n, _)| Vec3::from(**n).abs_diff_eq(axis, 0.01))
                .map(|(_, uv)| Vec2::from(*uv))
                .collect();
            let min = face.iter().copied().reduce(Vec2::min).unwrap();
            let max = face.iter().copied().reduce(Vec2::max).unwrap();
            (min, max)
        };
        // A 10 m × 4 m floor top spans 5 × 2 repeats of a 2 m tile.
        let floor = Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(10.0, 0.2, 4.0));
        let (min, max) = uv_range(floor, Vec3::Y);
        assert!((max - min).abs_diff_eq(Vec2::new(5.0, 2.0), 1e-4));
        // A 4 m-tall pillar face spans two repeats vertically, courses level.
        let pillar = Transform::from_xyz(3.0, 2.0, 0.0).with_scale(Vec3::new(1.0, 4.0, 1.0));
        let (min, max) = uv_range(pillar, Vec3::Z);
        assert!((max - min).abs_diff_eq(Vec2::new(0.5, 2.0), 1e-4));
        // Adjacent boxes share the seam's UV, so the pattern continues.
        let left = Transform::from_xyz(-1.0, 0.0, 0.0).with_scale(Vec3::new(2.0, 1.0, 1.0));
        let right = Transform::from_xyz(1.0, 0.0, 0.0).with_scale(Vec3::new(2.0, 1.0, 1.0));
        assert!((uv_range(left, Vec3::Y).1.x - uv_range(right, Vec3::Y).0.x).abs() < 1e-4);
    }

    #[test]
    fn only_character_assets_get_glb_mips() {
        use bevy::asset::AssetPath;
        assert!(is_character_asset(&AssetPath::parse(
            "characters/kits/human-male.glb#Texture0"
        )));
        assert!(!is_character_asset(&AssetPath::parse(
            "textures/stone-floor.png"
        )));
        assert!(!is_character_asset(&AssetPath::parse(
            "weapons/glaive.glb#Texture0"
        )));
        // The weapons the classes hold get them too.
        for held in [
            "gladiator-greatsword",
            "moonlit-voidblade",
            "sunwarden-hammer",
        ] {
            assert!(is_character_asset(&AssetPath::parse(&format!(
                "weapons/{held}.glb#Texture0"
            ))));
        }
    }

    #[test]
    fn mips_halve_to_one_pixel_and_preserve_average_brightness() {
        let mut image = Image::new(
            Extent3d {
                width: 8,
                height: 4,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            (0..32)
                .flat_map(|i| {
                    if i % 2 == 0 {
                        [255, 255, 255, 255]
                    } else {
                        [0, 0, 0, 255]
                    }
                })
                .collect(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        assert!(add_mips(&mut image));
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), (32 + 8 + 2 + 1) * 4);
        // Black/white columns average to linear 0.5, not sRGB mid-grey 128.
        assert_eq!(&data[data.len() - 4..], &[188, 188, 188, 255]);
        // Already-mipped or non-sRGB images are left alone.
        assert!(!add_mips(&mut image));
    }

    #[test]
    fn hub_normal_maps_get_linear_mips() {
        use bevy::asset::AssetPath;
        assert!(is_scenery_model(&AssetPath::parse(
            "hub/models/fountain.glb#Texture1"
        )));
        assert!(!is_scenery_model(&AssetPath::parse(
            "hub/textures/flagstone.jpg"
        )));
        let mut image = Image::new(
            Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            [
                [255, 128, 0, 255],
                [0, 128, 255, 255],
                [255, 128, 0, 255],
                [0, 128, 255, 255],
            ]
            .concat(),
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        assert!(!add_mips(&mut image), "colour-only path skips linear data");
        assert!(mip_chain(&mut image, true));
        let data = image.data.as_ref().unwrap();
        // Averaged as stored: 255 and 0 give 128, not the sRGB-weighted 188.
        assert_eq!(&data[16..], &[128, 128, 128, 255]);
    }

    #[test]
    fn model_textures_filter_like_arena_textures_and_keep_their_wrapping() {
        let mut sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            mag_filter: ImageFilterMode::Nearest,
            ..default()
        });
        anisotropic(&mut sampler);
        let ImageSampler::Descriptor(descriptor) = &sampler else {
            panic!("a descriptor");
        };
        assert_eq!(descriptor.anisotropy_clamp, 8);
        assert_eq!(descriptor.address_mode_u, ImageAddressMode::Repeat);
        // wgpu rejects anisotropy unless every filter is linear.
        for filter in [
            descriptor.mag_filter,
            descriptor.min_filter,
            descriptor.mipmap_filter,
        ] {
            assert_eq!(filter, ImageFilterMode::Linear);
        }
        let mut default = ImageSampler::Default;
        anisotropic(&mut default);
        assert!(matches!(default, ImageSampler::Descriptor(d) if d.anisotropy_clamp == 8));
    }

    #[test]
    fn painted_light_falls_from_warm_tops_to_cool_undersides_and_wraps() {
        for kind in [Paint::Skin, Paint::Cloth, Paint::Leather, Paint::Hair] {
            let top = paint(kind, 0.3, 0.05);
            let bottom = paint(kind, 0.3, 0.97);
            assert!(top.element_sum() > bottom.element_sum(), "{kind:?}");
            // Shadows shift cooler than their highlights (more blue per red).
            assert!(
                bottom.z / bottom.x > top.z / top.x + 0.03,
                "{kind:?} hue shift"
            );
            for v in [0.1, 0.5, 0.8] {
                assert!(
                    paint(kind, 0.0, v).abs_diff_eq(paint(kind, 1.0, v), 0.02),
                    "{kind:?} seam"
                );
            }
            let image = painted_image(kind);
            assert!(image.texture_descriptor.mip_level_count > 1);
        }
        // The cloth hem is darker than the cloth just above it.
        assert!(paint(Paint::Cloth, 0.3, 0.85).x < paint(Paint::Cloth, 0.3, 0.74).x);
    }
}
