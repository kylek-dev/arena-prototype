//! Materials, texture preparation and the sky light.
//!
//! Each named surface maps to one Poly Haven texture set (colour, normal,
//! packed occlusion/roughness/metal, height) and one `StandardMaterial`.
//! Textures are prepared on load: mip chains (Bevy builds none for JPEG),
//! and the height map turned into the depth map parallax mapping expects.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::pbr::ParallaxMappingMethod;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Map {
    Colour,
    Data,
    /// A height map, stored inverted as the depth parallax mapping reads.
    Depth,
}

struct Pending {
    image: Handle<Image>,
    map: Map,
    done: bool,
}

/// Textures still loading or waiting for their mip chains.
#[derive(Resource, Default)]
pub struct Textures {
    pending: Vec<Pending>,
}

impl Textures {
    pub fn ready(&self) -> bool {
        self.pending.iter().all(|pending| pending.done)
    }

    fn load(&mut self, server: &AssetServer, path: String, map: Map) -> Handle<Image> {
        let image = server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.is_srgb = map == Map::Colour;
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 16,
                    ..default()
                });
            })
            .load(path);
        self.pending.push(Pending {
            image: image.clone(),
            map,
            done: false,
        });
        image
    }
}

/// What a surface is made of: its texture set and how the material reads it.
struct Recipe {
    set: Option<&'static str>,
    tint: [f32; 3],
    /// Parallax depth as a fraction of the tile; zero for none.
    parallax: f32,
    roughness: f32,
    metallic: f32,
    maps: bool,
}

/// The lab's own look for a named surface: full texture sets with parallax,
/// tinted for the photographed textures. (The game's look is the client's
/// `Surface::material`.)
fn recipe(name: &str) -> Recipe {
    let textured = |set, tint, parallax| Recipe {
        set: Some(set),
        tint,
        parallax,
        roughness: 1.0,
        metallic: 0.0,
        maps: true,
    };
    match name {
        // Stones carry their own palette colour per vertex; this lifts it
        // over the photographed rock's brown.
        "stone" => textured("rock_08", [4.6, 5.2, 6.4], 0.0),
        "masonry" => textured("medieval_blocks_03", [1.25, 1.25, 1.3], 0.022),
        "masonry-no-parallax" => textured("medieval_blocks_03", [1.25, 1.25, 1.3], 0.0),
        "masonry-colour-only" => Recipe {
            maps: false,
            roughness: 0.9,
            ..textured("medieval_blocks_03", [1.25, 1.25, 1.3], 0.0)
        },
        "flagstones" => textured("stone_tiles_02", [1.25, 1.22, 1.15], 0.012),
        "cobbles" => textured("cobblestone_color", [1.05, 1.03, 1.0], 0.03),
        "roof-tiles" => textured("clay_roof_tiles_02", [1.05, 0.95, 0.9], 0.03),
        "slate" => textured("roof_slates_03", [0.85, 1.15, 1.85], 0.012),
        "plaster" => textured("painted_plaster_wall", [1.9, 1.86, 1.55], 0.0),
        "timber" => textured("rough_wood", [0.7, 0.48, 0.35], 0.0),
        "planks" => textured("weathered_brown_planks", [1.7, 1.65, 1.6], 0.0),
        "iron" => Recipe {
            roughness: 0.55,
            metallic: 0.75,
            maps: false,
            ..textured("rust_coarse_01", [0.3, 0.28, 0.29], 0.0)
        },
        "glass" => Recipe {
            set: None,
            tint: [0.03, 0.05, 0.07],
            parallax: 0.0,
            roughness: 0.06,
            metallic: 0.0,
            maps: false,
        },
        _ => Recipe {
            set: None,
            tint: [1.0, 1.0, 1.0],
            parallax: 0.0,
            roughness: 0.82,
            metallic: 0.0,
            maps: false,
        },
    }
}

/// `root` is the texture folder: the photographed sets or their painted
/// variant.
pub fn material(
    name: &str,
    root: &str,
    server: &AssetServer,
    textures: &mut Textures,
) -> StandardMaterial {
    let recipe = recipe(name);
    let [r, g, b] = recipe.tint;
    let mut material = StandardMaterial {
        base_color: Color::linear_rgb(r, g, b),
        perceptual_roughness: recipe.roughness,
        metallic: recipe.metallic,
        reflectance: if name == "glass" { 0.6 } else { 0.4 },
        ..default()
    };
    let Some(set) = recipe.set else {
        return material;
    };
    let mut load = |name: &str, map| textures.load(server, format!("{root}/{set}/{name}.jpg"), map);
    material.base_color_texture = Some(load("diff", Map::Colour));
    if name == "iron" {
        material.normal_map_texture = Some(load("nor", Map::Data));
    }
    if recipe.maps {
        material.normal_map_texture = Some(load("nor", Map::Data));
        // Poly Haven packs occlusion, roughness and metal as R, G and B,
        // the layout Bevy reads from these two slots.
        let packed = load("arm", Map::Data);
        material.occlusion_texture = Some(packed.clone());
        material.metallic_roughness_texture = Some(packed);
        material.metallic = 1.0;
        if recipe.parallax > 0.0 {
            material.depth_map = Some(load("disp", Map::Depth));
            material.parallax_depth_scale = recipe.parallax;
            material.parallax_mapping_method = ParallaxMappingMethod::Relief { max_steps: 4 };
            material.max_parallax_layer_count = 24.0;
        }
    }
    material
}

fn srgb_to_linear(value: u8) -> f32 {
    let c = f32::from(value) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// Appends a box-filtered mip chain to an RGBA8 image, averaging colour in
/// linear light. Returns false for formats it leaves alone.
pub fn add_mips(image: &mut Image) -> bool {
    let srgb = match image.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb => true,
        TextureFormat::Rgba8Unorm => false,
        _ => return false,
    };
    if image.texture_descriptor.mip_level_count != 1 {
        return false;
    }
    let Some(base) = image.data.take() else {
        return false;
    };
    let decode: [f32; 256] = std::array::from_fn(|i| {
        if srgb {
            srgb_to_linear(i as u8)
        } else {
            i as f32 / 255.0
        }
    });
    let (mut width, mut height) = (image.width() as usize, image.height() as usize);
    let mut level: Vec<f32> = base.iter().map(|&value| decode[value as usize]).collect();
    let mut data = base;
    let mut levels = 1;
    while width > 1 || height > 1 {
        let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
        let mut next = vec![0.0; next_width * next_height * 4];
        for y in 0..next_height {
            for x in 0..next_width {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let from =
                        ((y * 2 + dy).min(height - 1) * width + (x * 2 + dx).min(width - 1)) * 4;
                    let to = (y * next_width + x) * 4;
                    for channel in 0..4 {
                        next[to + channel] += level[from + channel] * 0.25;
                    }
                }
            }
        }
        data.extend(next.iter().enumerate().map(|(i, &value)| {
            if srgb && i % 4 != 3 {
                linear_to_srgb(value)
            } else {
                (value.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        }));
        level = next;
        (width, height) = (next_width, next_height);
        levels += 1;
    }
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    true
}

/// Finishes textures as they arrive: depth from height, then mips.
pub fn prepare_textures(mut textures: ResMut<Textures>, mut images: ResMut<Assets<Image>>) {
    for pending in textures.pending.iter_mut().filter(|pending| !pending.done) {
        let Some(mut image) = images.get_mut(&pending.image) else {
            continue;
        };
        if pending.map == Map::Depth
            && let Some(data) = image.data.as_mut()
        {
            for texel in data.as_chunks_mut::<4>().0 {
                for channel in &mut texel[..3] {
                    *channel = 255 - *channel;
                }
            }
        }
        add_mips(&mut image);
        pending.done = true;
    }
}

/// The sky: an equirectangular HDR photograph, turned into a cubemap that
/// is both the visible sky and the scene's ambient and reflected light.
#[derive(Resource)]
pub struct Sky {
    source: Handle<Image>,
    pub cube: Option<Handle<Image>>,
    /// Turn about the vertical that puts the photograph's sun on the scene's.
    pub turn: f32,
    /// Direction to the sun, found in the photograph and then turned.
    pub sun: Vec3,
}

impl Sky {
    pub fn load(server: &AssetServer, turn: f32) -> Self {
        Self {
            source: server.load("sky/sky.hdr"),
            cube: None,
            turn,
            sun: Vec3::new(0.4, 0.75, 0.5).normalize(),
        }
    }

    pub fn ready(&self) -> bool {
        self.cube.is_some()
    }
}

const SKY_FACE: usize = 512;
/// Radiance above this is the sun's disc, which the directional light
/// stands in for; clamping it keeps the ambient light free of fireflies.
const SKY_CLAMP: f32 = 14.0;

fn half_float(value: f32) -> u16 {
    let bits = value.clamp(0.0, 65_000.0).to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = (bits >> 13) & 0x3ff;
    if exponent <= 0 {
        0
    } else {
        ((exponent as u32) << 10 | mantissa) as u16
    }
}

fn face_direction(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Builds the sky cubemap once the photograph has loaded.
pub fn prepare_sky(mut sky: ResMut<Sky>, mut images: ResMut<Assets<Image>>) {
    if sky.cube.is_some() {
        return;
    }
    let Some(source) = images.get(&sky.source) else {
        return;
    };
    let (width, height) = (source.width() as usize, source.height() as usize);
    let Some(data) = source.data.as_ref() else {
        return;
    };
    let texels: Vec<[f32; 3]> = data
        .as_chunks::<16>()
        .0
        .iter()
        .map(|t| {
            let channel = |i: usize| f32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
            [channel(0), channel(4), channel(8)]
        })
        .collect();
    if texels.len() != width * height {
        warn!("sky photograph is not RGBA32F; leaving the sky unlit");
        return;
    }
    // The brightest texel is the sun.
    let brightest = texels
        .iter()
        .enumerate()
        .max_by(|a, b| (a.1[0] + a.1[1] + a.1[2]).total_cmp(&(b.1[0] + b.1[1] + b.1[2])))
        .map_or(0, |(index, _)| index);
    let longitude = ((brightest % width) as f32 + 0.5) / width as f32 * std::f32::consts::TAU;
    let latitude =
        (0.5 - ((brightest / width) as f32 + 0.5) / height as f32) * std::f32::consts::PI;
    let turn = sky.turn - longitude;
    sky.sun = Vec3::new(
        latitude.cos() * sky.turn.cos(),
        latitude.sin(),
        latitude.cos() * sky.turn.sin(),
    );
    let sample = |direction: Vec3| {
        let longitude = (direction.z.atan2(direction.x) - turn).rem_euclid(std::f32::consts::TAU);
        let latitude = direction.y.clamp(-1.0, 1.0).asin();
        let x = longitude / std::f32::consts::TAU * width as f32 - 0.5;
        let y = (0.5 - latitude / std::f32::consts::PI) * height as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |dx: i64, dy: i64| {
            let column = (x0 as i64 + dx).rem_euclid(width as i64) as usize;
            let row = (y0 as i64 + dy).clamp(0, height as i64 - 1) as usize;
            Vec3::from(texels[row * width + column])
        };
        let colour = at(0, 0)
            .lerp(at(1, 0), fx)
            .lerp(at(0, 1).lerp(at(1, 1), fx), fy);
        let peak = colour.max_element();
        if peak > SKY_CLAMP {
            colour * (SKY_CLAMP / peak)
        } else {
            colour
        }
    };
    let mut cube = Vec::with_capacity(SKY_FACE * SKY_FACE * 6 * 8);
    for face in 0..6 {
        for row in 0..SKY_FACE {
            for column in 0..SKY_FACE {
                let u = (column as f32 + 0.5) / SKY_FACE as f32 * 2.0 - 1.0;
                let v = (row as f32 + 0.5) / SKY_FACE as f32 * 2.0 - 1.0;
                let colour = sample(face_direction(face, u, v));
                for value in [colour.x, colour.y, colour.z, 1.0] {
                    cube.extend(half_float(value).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SKY_FACE as u32,
            height: SKY_FACE as u32,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        cube,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    sky.cube = Some(images.add(image));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(format: TextureFormat, texels: &[[u8; 4]], width: u32) -> Image {
        Image::new(
            Extent3d {
                width,
                height: texels.len() as u32 / width,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            texels.concat(),
            format,
            RenderAssetUsages::default(),
        )
    }

    #[test]
    fn mips_halve_to_one_texel_and_average_colour_in_linear_light() {
        let black_white = [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
        ];
        let mut colour = image(TextureFormat::Rgba8UnormSrgb, &black_white, 2);
        assert!(add_mips(&mut colour));
        assert_eq!(colour.texture_descriptor.mip_level_count, 2);
        let data = colour.data.as_ref().unwrap();
        // Half black and half white is 50% light, which sRGB stores as 188.
        assert_eq!(&data[16..20], &[188, 188, 188, 255]);
        let mut data_map = image(TextureFormat::Rgba8Unorm, &black_white, 2);
        assert!(add_mips(&mut data_map));
        assert_eq!(
            &data_map.data.as_ref().unwrap()[16..20],
            &[128, 128, 128, 255]
        );
        assert!(!add_mips(&mut data_map), "already has mips");
    }

    #[test]
    fn half_floats_round_trip_sky_radiance() {
        for value in [0.0, 0.25, 1.0, 3.5, 14.0] {
            let bits = half_float(value);
            let exponent = i32::from((bits >> 10) & 0x1f) - 15;
            let back = if bits == 0 {
                0.0
            } else {
                (1.0 + f32::from(bits & 0x3ff) / 1024.0) * 2f32.powi(exponent)
            };
            assert!(
                (back - value).abs() <= value * 0.001,
                "{value} became {back}"
            );
        }
    }

    #[test]
    fn cube_faces_point_along_their_axes() {
        let axes = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ];
        for (face, axis) in axes.into_iter().enumerate() {
            assert!(face_direction(face, 0.0, 0.0).distance(axis) < 1e-6);
        }
    }
}
