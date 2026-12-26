//! A blade under frosted ice (ADR 0200): a painted strip of it, colour and
//! relief (scripts/vfx/pack_rime.py), over the weapon's own steel, its frosted
//! edges on the blade's edges whatever the blade's shape. It is Bevy's own
//! material, so the arena's light and shadows fall on it, and `rime.wesl` adds
//! the depth of the ice and the light in it. One opaque draw a blade.
use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    mesh::VertexAttributeValues,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::Part;
use crate::spell_vfx::glows::Rime;

/// The strip's length over its width, and how much longer it is drawn so
/// that it repeats less on a slim blade.
const STRIP: f32 = 2400.0 / 768.0;
const DRAWN_OUT: f32 = 1.9;
/// How far the ice stands off the steel (m).
const OFF: f32 = 0.0009;

pub(crate) type Frozen = ExtendedMaterial<StandardMaterial, Inside>;

/// `rime.wesl`'s numbers.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct InsideUniform {
    /// How bright the depths are, how bright the edges, how high the frost
    /// stands and how deep the ice is (both 1: as painted).
    look: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct Inside {
    #[uniform(100)]
    look: InsideUniform,
}

impl From<&Rime> for Inside {
    fn from(rime: &Rime) -> Self {
        Self {
            look: InsideUniform {
                look: Vec4::new(rime.light, rime.edge, rime.relief, rime.depth),
            },
        }
    }
}

impl MaterialExtension for Inside {
    fn fragment_shader() -> ShaderRef {
        "embedded://arena_client/weapon_glow/rime.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The strip: its colour, and its height, light and frost.
#[derive(Resource, Default)]
pub(crate) struct Strip {
    color: Handle<Image>,
    data: Handle<Image>,
}

pub(crate) fn fetch(server: Option<Res<AssetServer>>, mut strip: ResMut<Strip>) {
    let Some(server) = server else {
        return;
    };
    let load = |path: &'static str, srgb: bool| {
        server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.is_srgb = srgb;
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::ClampToEdge,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..default()
                });
            })
            .load(path)
    };
    strip.color = load("textures/infusions/rime-color.png", true);
    strip.data = load("textures/infusions/rime-data.png", false);
}

impl Strip {
    /// The two are in slots the material has anyway: WebGL2 allows no more
    /// textures. The shader reads the second as data; it gives no light.
    pub(super) fn material(&self, rime: &Rime) -> Frozen {
        ExtendedMaterial {
            base: StandardMaterial {
                base_color_texture: Some(self.color.clone()),
                emissive_texture: Some(self.data.clone()),
                emissive: LinearRgba::BLACK,
                ..default()
            },
            extension: rime.into(),
        }
    }
}

/// `blade`, a mesh [`super::blade_mesh`] made of `part`, a hair off the steel
/// and with the strip laid on it: first where on the strip, then how far along
/// the blade and on which side of its middle.
pub(super) fn mesh(mut blade: Mesh, part: &Part) -> Option<Mesh> {
    let wide = part
        .widths
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0_f32, f32::max)
        .max(0.01);
    let run = (part.length() / (wide * STRIP * DRAWN_OUT)).max(0.1);
    let normals = blade
        .attribute(Mesh::ATTRIBUTE_NORMAL)?
        .as_float3()?
        .to_vec();
    let along = pairs(&blade, Mesh::ATTRIBUTE_UV_0)?;
    let sides = pairs(&blade, Mesh::ATTRIBUTE_UV_1)?;
    let on_strip: Vec<[f32; 2]> = along
        .iter()
        .zip(&sides)
        .map(|(along, side)| [side[1] * 0.5 + 0.5, along[0] * run])
        .collect();
    let on_blade: Vec<[f32; 2]> = along
        .iter()
        .zip(&sides)
        .map(|(along, side)| [along[0], side[1]])
        .collect();
    let Some(VertexAttributeValues::Float32x3(at)) = blade.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    for (p, n) in at.iter_mut().zip(&normals) {
        *p = (Vec3::from(*p) + Vec3::from(*n) * OFF).to_array();
    }
    blade.insert_attribute(Mesh::ATTRIBUTE_UV_0, on_strip);
    blade.insert_attribute(Mesh::ATTRIBUTE_UV_1, on_blade);
    Some(blade)
}

fn pairs(mesh: &Mesh, attribute: bevy::mesh::MeshVertexAttribute) -> Option<Vec<[f32; 2]>> {
    match mesh.attribute(attribute)? {
        VertexAttributeValues::Float32x2(values) => Some(values.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strips_edges_lie_on_the_blades_and_it_stands_off_the_steel() {
        let steel = Mesh::from(Cuboid::new(0.01, 0.3, 0.04)).translated_by(Vec3::Y * 0.25);
        let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
        let blade = super::super::blade_mesh(&steel, Mat4::IDENTITY, &part).unwrap();
        let ice = mesh(blade, &part).unwrap();
        let at = ice
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let strip = pairs(&ice, Mesh::ATTRIBUTE_UV_0).unwrap();
        for (p, uv) in at.iter().zip(&strip) {
            assert!((uv[0] - if p[2] > 0.0 { 1.0 } else { 0.0 }).abs() < 1e-4);
            assert!(p[0].abs() > 0.005 && p[0].abs() < 0.006);
        }
        let long = strip.iter().map(|uv| uv[1]).fold(0.0, f32::max);
        assert!(
            (long - 0.3 / (0.04 * STRIP * DRAWN_OUT)).abs() < 1e-3,
            "{long}"
        );
    }
}
