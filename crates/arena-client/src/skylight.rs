//! Light from the painted sky ([ADR 0065](../../../docs/decisions/0065-shadows-and-sky-light.md)).
//!
//! The sky cubemap is blurred into the two cubemaps Bevy's `EnvironmentMapLight`
//! reads: a diffuse one (the light a surface facing each way gathers) and a
//! specular one whose mips grow blurrier as a surface grows rougher. Surfaces
//! then take their ambient colour from the sky they face: cool from above,
//! warm from the lit ground below.
//!
//! Bevy can filter these on the GPU, but only with compute shaders, which
//! WebGL2 lacks; filtering here on the CPU, once at startup, works
//! everywhere. Presentation only.
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

/// Face size of the diffuse cubemap; the light it holds varies slowly.
const DIFFUSE: usize = 16;
/// Face size of the specular cubemap's sharpest mip.
const SPECULAR: usize = 64;
/// The sky is averaged down to faces this size before it is blurred.
const BLUR_SOURCE: usize = 16;
/// How far below the horizon (as a direction's height) the sky has fully
/// given way to the ground's bounced light.
const HORIZON_BLEND: f32 = 0.22;

/// Six square faces of linear colour, in the cubemap order +X, -X, +Y, -Y,
/// +Z, -Z, each row by row from its top-left texel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cube {
    size: usize,
    texels: Vec<Vec3>,
}

/// The direction through a face's texel centre.
fn direction(face: usize, x: usize, y: usize, size: usize) -> Vec3 {
    let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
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

/// A texel's share of the sphere, up to a constant: texels toward a face's
/// corners cover less of it.
fn solid_angle(x: usize, y: usize, size: usize) -> f32 {
    let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    (1.0 + u * u + v * v).powf(-1.5)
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

impl Cube {
    /// Averages six stacked `from`² sRGB RGBA8 faces down to `size`² each.
    fn from_srgb(data: &[u8], from: usize, size: usize) -> Option<Self> {
        if size == 0 || !from.is_multiple_of(size) || data.len() != from * from * 6 * 4 {
            return None;
        }
        let decode: [f32; 256] = std::array::from_fn(|i| srgb_to_linear(i as u8));
        let block = from / size;
        let mut texels = vec![Vec3::ZERO; size * size * 6];
        for face in 0..6 {
            for y in 0..from {
                let row = (face * from + y) * from * 4;
                let out = (face * size + y / block) * size;
                for x in 0..from {
                    let at = row + x * 4;
                    texels[out + x / block] += Vec3::new(
                        decode[data[at] as usize],
                        decode[data[at + 1] as usize],
                        decode[data[at + 2] as usize],
                    );
                }
            }
        }
        let scale = 1.0 / (block * block) as f32;
        texels.iter_mut().for_each(|texel| *texel *= scale);
        Some(Self { size, texels })
    }

    /// Averages each `factor`² block of texels into one.
    fn shrunk(&self, size: usize) -> Self {
        let block = self.size / size;
        let mut texels = vec![Vec3::ZERO; size * size * 6];
        for face in 0..6 {
            for y in 0..self.size {
                for x in 0..self.size {
                    texels[(face * size + y / block) * size + x / block] +=
                        self.texels[(face * self.size + y) * self.size + x];
                }
            }
        }
        let scale = 1.0 / (block * block) as f32;
        texels.iter_mut().for_each(|texel| *texel *= scale);
        Self { size, texels }
    }

    /// Below the horizon the painted sky gives way to `ground`: the light
    /// the lit floor throws back up at walls and undersides.
    fn grounded(mut self, ground: Vec3) -> Self {
        for face in 0..6 {
            for y in 0..self.size {
                for x in 0..self.size {
                    let height = direction(face, x, y, self.size).y;
                    let t = (-height / HORIZON_BLEND).clamp(0.0, 1.0);
                    let texel = &mut self.texels[(face * self.size + y) * self.size + x];
                    *texel = texel.lerp(ground, t * t * (3.0 - 2.0 * t));
                }
            }
        }
        self
    }

    /// For each direction, the average of this cube over a lobe around it:
    /// `cosine^exponent`. An exponent of 1 is the light a matte surface
    /// facing that way gathers; larger exponents give narrower blurs.
    fn blurred(&self, size: usize, exponent: f32) -> Self {
        let lobes: Vec<(Vec3, f32)> = (0..6)
            .flat_map(|face| {
                (0..self.size * self.size).map(move |i| (face, i % self.size, i / self.size))
            })
            .map(|(face, x, y)| {
                (
                    direction(face, x, y, self.size),
                    solid_angle(x, y, self.size),
                )
            })
            .collect();
        let mut texels = Vec::with_capacity(size * size * 6);
        for face in 0..6 {
            for y in 0..size {
                for x in 0..size {
                    let toward = direction(face, x, y, size);
                    let mut sum = Vec3::ZERO;
                    let mut total = 0.0;
                    for (&(from, share), &colour) in lobes.iter().zip(&self.texels) {
                        let cosine = toward.dot(from);
                        if cosine > 0.0 {
                            let weight = cosine.powf(exponent) * share;
                            sum += colour * weight;
                            total += weight;
                        }
                    }
                    texels.push(if total > 0.0 { sum / total } else { Vec3::ZERO });
                }
            }
        }
        Self { size, texels }
    }
}

/// How narrow a lobe a surface of this roughness reflects (the Phong
/// exponent matching a GGX lobe of `roughness`²), never wider than matte.
fn exponent(roughness: f32) -> f32 {
    let alpha = (roughness * roughness).max(1e-3);
    (2.0 / (alpha * alpha) - 2.0).max(1.0)
}

/// A cubemap image from mip chains of cubes: `levels[mip]`, each half the
/// size of the one before. Stored face by face, each face's mips in turn.
fn image(levels: &[Cube]) -> Image {
    let size = levels[0].size as u32;
    let mut data = Vec::new();
    for face in 0..6 {
        for level in levels {
            let texels = level.size * level.size;
            for texel in &level.texels[face * texels..(face + 1) * texels] {
                data.extend([
                    linear_to_srgb(texel.x),
                    linear_to_srgb(texel.y),
                    linear_to_srgb(texel.z),
                    255,
                ]);
            }
        }
    }
    // `Image::new` checks its data against one mip; this one carries them all.
    let mut image = Image::new_uninit(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data = Some(data);
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}

/// The diffuse and specular cubemaps for a sky of six stacked square sRGB
/// RGBA8 faces, or `None` if `sky` is not such an image.
pub(crate) fn bake(sky: &Image, ground: Vec3) -> Option<(Image, Image)> {
    let from = sky.width() as usize;
    if sky.height() as usize != from
        || sky.texture_descriptor.size.depth_or_array_layers != 6
        || sky.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb
        || !from.is_multiple_of(SPECULAR)
    {
        return None;
    }
    let sharp = Cube::from_srgb(sky.data.as_ref()?, from, SPECULAR)?.grounded(ground);
    let source = sharp.shrunk(BLUR_SOURCE);
    let diffuse = source.blurred(DIFFUSE, 1.0);
    // Mips from a mirror (0) to fully rough (the last): the first two are
    // sharper than the blur source resolves, so they are plain averages.
    let mips = SPECULAR.trailing_zeros() as usize + 1;
    let half = sharp.shrunk(SPECULAR / 2);
    let mut levels = vec![sharp, half];
    for mip in 2..mips {
        let roughness = mip as f32 / (mips - 1) as f32;
        levels.push(source.blurred(SPECULAR >> mip, exponent(roughness)));
    }
    Some((image(&[diffuse]), image(&levels)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sky whose upper half is `above` and lower half `below`.
    fn sky(size: usize, above: [u8; 3], below: [u8; 3]) -> Image {
        let mut data = Vec::new();
        for face in 0..6 {
            for y in 0..size {
                for x in 0..size {
                    let colour = if direction(face, x, y, size).y >= 0.0 {
                        above
                    } else {
                        below
                    };
                    data.extend([colour[0], colour[1], colour[2], 255]);
                }
            }
        }
        Image::new(
            Extent3d {
                width: size as u32,
                height: size as u32,
                depth_or_array_layers: 6,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    /// The middle texel of a face's sharpest mip. Faces are stored one after
    /// another, each with all of its mips.
    fn face_centre(image: &Image, face: usize, size: usize) -> [u8; 3] {
        let data = image.data.as_ref().unwrap();
        let at = face * (data.len() / 6) + (size / 2 * size + size / 2) * 4;
        [data[at], data[at + 1], data[at + 2]]
    }

    #[test]
    fn faces_point_along_their_axes_and_cover_the_sphere_evenly() {
        let axes = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ];
        let size = 8;
        let mut mean = Vec3::ZERO;
        for (face, axis) in axes.into_iter().enumerate() {
            let mut centre = Vec3::ZERO;
            for y in 0..size {
                for x in 0..size {
                    let weighted = direction(face, x, y, size) * solid_angle(x, y, size);
                    centre += weighted;
                    mean += weighted;
                }
            }
            assert!(centre.normalize().distance(axis) < 1e-5);
        }
        // Weighted by solid angle, the directions cancel out.
        assert!(mean.length() < 1e-3);
    }

    #[test]
    fn a_uniform_sky_lights_every_direction_the_same() {
        let colour = [120u8, 160, 200];
        let ground = Vec3::from(colour.map(srgb_to_linear));
        let (diffuse, specular) = bake(&sky(64, colour, colour), ground).unwrap();
        for image in [diffuse, specular] {
            for texel in image.data.unwrap().as_chunks::<4>().0 {
                assert!(
                    texel[..3]
                        .iter()
                        .zip(colour)
                        .all(|(a, b)| a.abs_diff(b) <= 1)
                );
                assert_eq!(texel[3], 255);
            }
        }
    }

    #[test]
    fn surfaces_take_sky_from_above_and_ground_bounce_from_below() {
        let ground = Vec3::new(0.5, 0.35, 0.2);
        let (diffuse, specular) = bake(&sky(64, [90, 140, 230], [0, 0, 0]), ground).unwrap();
        assert_eq!(diffuse.texture_descriptor.mip_level_count, 1);
        assert_eq!(specular.texture_descriptor.mip_level_count, 7);
        let up = face_centre(&diffuse, 2, DIFFUSE);
        let down = face_centre(&diffuse, 3, DIFFUSE);
        let side = face_centre(&diffuse, 0, DIFFUSE);
        // Facing up: blue sky. Facing down: the warm ground. Sideways: both.
        assert!(up[2] > up[0] + 40);
        assert!(down[0] > down[2] + 40);
        assert!(side[0] > up[0] && side[0] < down[0]);
        assert!(side[2] < up[2] && side[2] > down[2]);
        // A cubemap with full mips: 6 faces of 64² down to 1².
        let texels: usize = (0..7).map(|mip| (64usize >> mip).pow(2)).sum();
        assert_eq!(specular.data.as_ref().unwrap().len(), texels * 6 * 4);
        // The sharpest mip still shows the sky itself overhead.
        let mirror = face_centre(&specular, 2, SPECULAR);
        assert!(mirror[2].abs_diff(230) <= 2 && mirror[0].abs_diff(90) <= 2);
    }

    #[test]
    fn rougher_surfaces_reflect_a_wider_blur() {
        assert!(exponent(0.33) > exponent(0.5));
        assert!(exponent(0.5) > exponent(0.83));
        assert_eq!(exponent(1.0), 1.0);
        // The roughest mip is close to the diffuse light.
        let ground = Vec3::new(0.5, 0.35, 0.2);
        let (diffuse, specular) = bake(&sky(64, [90, 140, 230], [0, 0, 0]), ground).unwrap();
        let data = specular.data.as_ref().unwrap();
        let per_face: usize = (0..7).map(|mip| (64usize >> mip).pow(2)).sum::<usize>() * 4;
        let last = &data[2 * per_face + per_face - 4..][..3];
        let up = face_centre(&diffuse, 2, DIFFUSE);
        assert!(last.iter().zip(up).all(|(a, b)| a.abs_diff(b) <= 30));
    }

    #[test]
    fn only_a_stacked_cube_sky_is_baked() {
        let mut flat = sky(64, [1, 2, 3], [1, 2, 3]);
        flat.texture_descriptor.size.depth_or_array_layers = 1;
        assert!(bake(&flat, Vec3::ZERO).is_none());
        assert!(bake(&sky(48, [1, 2, 3], [1, 2, 3]), Vec3::ZERO).is_none());
    }
}
