//! A blade under frosted ice (ADR 0200): a painted strip of it, colour and
//! relief (scripts/vfx/pack_rime.py), over the weapon's own steel, its frosted
//! edges on the blade's edges whatever the blade's shape. It is Bevy's own
//! material, so the arena's light and shadows fall on it, and `rime.wesl` adds
//! the depth of the ice and the light in it. One opaque draw a blade.
use std::collections::HashMap;

use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    mesh::{Indices, VertexAttributeValues},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{Part, needles};
use crate::spell_vfx::glows::Rime;

/// The strip's length over its width, and how much longer it is drawn so
/// that it repeats less on a slim blade.
const STRIP: f32 = 2400.0 / 768.0;
const DRAWN_OUT: f32 = 1.9;
/// How far the ice stands off the steel (m).
const OFF: f32 = 0.0009;
/// How far the ice runs on down into the guard (m), and how much of the blade
/// from the heel up its foot can take: the guard's own surface then cuts it in
/// a clean line, whatever the triangles there are like.
const SINK: f32 = 0.006;
const FOOT: f32 = 0.12;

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

/// `blade`, a mesh [`super::blade_mesh`] made of `part` with the same
/// `to_weapon`, a hair off the steel
/// and with the strip laid on it: first where on the strip, then how far along
/// the blade and on which side of its middle. Its open foot goes on into the
/// guard, and `rime`'s needles stand on its edges: on their second coordinates
/// the side is 2 at the foot to 3 at the tip, or as much below 0.
pub(super) fn mesh(mut blade: Mesh, to_weapon: Mat4, part: &Part, rime: &Rime) -> Option<Mesh> {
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
    let mut on_strip: Vec<[f32; 2]> = along
        .iter()
        .zip(&sides)
        .map(|(along, side)| [side[1] * 0.5 + 0.5, along[0] * run])
        .collect();
    let mut on_blade: Vec<[f32; 2]> = along
        .iter()
        .zip(&sides)
        .map(|(along, side)| [along[0], side[1]])
        .collect();
    let steel = blade
        .attribute(Mesh::ATTRIBUTE_POSITION)?
        .as_float3()?
        .to_vec();
    let mut corners: Vec<u32> = blade.indices()?.iter().map(|k| k as u32).collect();
    let mut normals = normals;
    let mut at: Vec<[f32; 3]> = steel
        .iter()
        .zip(&normals)
        .map(|(p, n)| (Vec3::from(*p) + Vec3::from(*n) * OFF).to_array())
        .collect();
    let from_weapon = to_weapon.inverse();
    let down = from_weapon.transform_vector3(part.way() * -SINK);
    let on_weapon: Vec<Vec3> = at
        .iter()
        .map(|p| to_weapon.transform_point3(Vec3::from(*p)))
        .collect();
    let grown = needles::grow(&on_weapon, &corners, part, rime);
    for [a, b] in foot(&steel, &corners, &on_blade) {
        let first = at.len() as u32;
        for k in [a, b] {
            let k = k as usize;
            at.push((Vec3::from(at[k]) + down).to_array());
            normals.push(normals[k]);
            on_strip.push([
                on_strip[k][0],
                on_strip[k][1] - run * SINK / part.length().max(SINK),
            ]);
            on_blade.push(on_blade[k]);
        }
        corners.extend([b, a, first, b, first, first + 1]);
    }
    for (k, needle) in grown.iter().enumerate() {
        for face in needles::faces(needle, k as u32) {
            let [a, b, c] = face.map(|(p, _)| from_weapon.transform_point3(p));
            let normal = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
            for (p, (_, up)) in [a, b, c].into_iter().zip(face) {
                corners.push(at.len() as u32);
                at.push(p.to_array());
                normals.push(normal);
                on_strip.push([needle.side * 0.48 + 0.5, needle.along * run]);
                on_blade.push([needle.along, needle.side * (2.0 + up)]);
            }
        }
    }
    blade.insert_attribute(Mesh::ATTRIBUTE_POSITION, at);
    blade.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    blade.insert_indices(Indices::U32(corners));
    blade.insert_attribute(Mesh::ATTRIBUTE_UV_0, on_strip);
    blade.insert_attribute(Mesh::ATTRIBUTE_UV_1, on_blade);
    Some(blade)
}

/// The blade's open edges by its heel, each the way its one face goes round.
/// By where they lie: a mesh's corners are split at its texture's seams.
fn foot(steel: &[[f32; 3]], corners: &[u32], on_blade: &[[f32; 2]]) -> Vec<[u32; 2]> {
    let place = |k: u32| steel[k as usize].map(|x| (x * 10_000.0).round() as i32);
    let mut faces: HashMap<[[i32; 3]; 2], u32> = HashMap::new();
    let mut edges = Vec::new();
    for &[a, b, c] in corners.as_chunks::<3>().0 {
        for edge in [[a, b], [b, c], [c, a]] {
            let mut ends = edge.map(place);
            ends.sort_unstable();
            *faces.entry(ends).or_default() += 1;
            edges.push((edge, ends));
        }
    }
    edges
        .into_iter()
        .filter(|(edge, ends)| {
            faces[ends] == 1 && edge.iter().all(|k| on_blade[*k as usize][0] < FOOT)
        })
        .map(|(edge, _)| edge)
        .collect()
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

    const BARE: Rime = Rime {
        light: 1.0,
        edge: 1.0,
        relief: 1.0,
        depth: 1.0,
        needles: 0.0,
        long: 1.0,
    };

    #[test]
    fn the_strips_edges_lie_on_the_blades_and_it_stands_off_the_steel() {
        let steel = Mesh::from(Cuboid::new(0.01, 0.3, 0.04)).translated_by(Vec3::Y * 0.25);
        let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
        let blade = super::super::blade_mesh(&steel, Mat4::IDENTITY, &part).unwrap();
        let ice = mesh(blade, Mat4::IDENTITY, &part, &BARE).unwrap();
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

    #[test]
    fn an_open_foot_runs_on_into_the_guard_and_a_closed_one_does_not() {
        // A flat blade of two faces: open all round, its foot 0.1 m up.
        let at = vec![
            [-0.02, 0.1, 0.0],
            [0.02, 0.1, 0.0],
            [0.02, 0.5, 0.0],
            [-0.02, 0.5, 0.0],
        ];
        let open = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let closed = Mesh::from(Cuboid::new(0.01, 0.4, 0.04)).translated_by(Vec3::Y * 0.3);
        for (steel, lowest, more) in [(open, 0.1 - SINK, 2), (closed, 0.1, 0)] {
            let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
            let blade = super::super::blade_mesh(&steel, Mat4::IDENTITY, &part).unwrap();
            let before = blade.indices().unwrap().len();
            let ice = mesh(blade, Mat4::IDENTITY, &part, &BARE).unwrap();
            let at = ice
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let low = at.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            assert!((low - lowest).abs() < 0.001, "{low} for {lowest}");
            assert_eq!(ice.indices().unwrap().len(), before + more * 3);
        }
    }
}
