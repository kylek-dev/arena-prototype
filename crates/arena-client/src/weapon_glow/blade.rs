//! A blade under a painted strip (ADR 0200), colour and relief
//! (scripts/vfx/pack_rime.py for frosted ice), over the weapon's own steel,
//! its painted edges on the blade's edges whatever the blade's shape. It is
//! Bevy's own material, so the arena's light and shadows fall on it, and the
//! infusion's `blade.wesl` adds what is in it. One opaque draw a blade.
use std::collections::HashMap;

use bevy::{
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, VertexAttributeValues},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
};

use super::{
    Part,
    air::Which,
    coat::{self, Of},
};
use crate::spell_vfx::glows::{Coat, Plasma};

/// The strip's length over its width, and how much longer it is drawn so
/// that it repeats less on a slim blade.
const STRIP: f32 = 2400.0 / 768.0;
const DRAWN_OUT: f32 = 1.9;
/// How far the ice stands off the steel (m).
pub(super) const OFF: f32 = 0.0009;
/// How far the ice runs on down into the guard (m), and how much of the blade
/// from the heel up its foot can take: the guard's own surface then cuts it in
/// a clean line, whatever the triangles there are like.
const SINK: f32 = 0.006;
const FOOT: f32 = 0.12;

pub(crate) type Painted = ExtendedMaterial<StandardMaterial, Surface>;

/// `blade.wesl`'s numbers.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct SurfaceUniform {
    /// How bright the light in it, how bright its edges, how high its relief
    /// stands and how deep it looks (all 1: as painted).
    look: Vec4,
    /// The infusion's own numbers.
    extra: Vec4,
    /// [`Plasma::uniform`].
    plasma: [Vec4; 7],
}

impl SurfaceUniform {
    pub(super) fn plain(look: Vec4, extra: Vec4) -> Self {
        Self {
            look,
            extra,
            plasma: Plasma::uniform(None),
        }
    }
}

/// On a [`Surface`]'s kind: set into a weapon's carving ([`super::carved`]).
const CARVED: u8 = 0x80;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Which)]
pub(crate) struct Surface {
    #[uniform(100)]
    look: SurfaceUniform,
    kind: u8,
}

impl Surface {
    pub(super) fn carved(kind: u8, look: SurfaceUniform) -> Self {
        Self {
            look,
            kind: kind | CARVED,
        }
    }
}

impl From<&Surface> for Which {
    fn from(surface: &Surface) -> Self {
        Self(surface.kind)
    }
}

impl MaterialExtension for Surface {
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let kind = key.bind_group_data.0;
        let of = if kind & CARVED == 0 {
            Of::Blade
        } else {
            Of::Carved
        };
        if let (Some(fragment), Some(shader)) =
            (&mut descriptor.fragment, coat::shader(kind & !CARVED, of))
        {
            fragment.shader = shader;
        }
        Ok(())
    }
}

/// The two paintings are in slots the material has anyway: WebGL2 allows no
/// more textures. The shader reads the second as data; it gives no light.
pub(super) fn material(kind: u8, coat: &Coat, art: &coat::Art) -> Painted {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color_texture: Some(art.color.clone()),
            emissive_texture: Some(art.data.clone()),
            emissive: LinearRgba::BLACK,
            ..default()
        },
        extension: Surface {
            look: SurfaceUniform {
                look: Vec4::new(coat.light, coat.edge, coat.relief, coat.depth),
                extra: Vec4::from(coat.extra),
                plasma: Plasma::uniform(coat.plasma),
            },
            kind,
        },
    }
}

/// `blade`, a mesh [`super::blade_mesh`] made of `part` with the same
/// `to_weapon`, a hair off the steel
/// and with the strip laid on it: first where on the strip, then how far along
/// the blade and on which side of its middle. Its open foot goes on into the
/// guard.
pub(super) fn mesh(mut blade: Mesh, to_weapon: Mat4, part: &Part) -> Option<Mesh> {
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
    let down = to_weapon.inverse().transform_vector3(part.way() * -SINK);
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

    #[test]
    fn the_strips_edges_lie_on_the_blades_and_it_stands_off_the_steel() {
        let steel = Mesh::from(Cuboid::new(0.01, 0.3, 0.04)).translated_by(Vec3::Y * 0.25);
        let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
        let blade = crate::weapon_glow::part::blade_mesh(&steel, Mat4::IDENTITY, &part).unwrap();
        let ice = mesh(blade, Mat4::IDENTITY, &part).unwrap();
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
            let blade =
                crate::weapon_glow::part::blade_mesh(&steel, Mat4::IDENTITY, &part).unwrap();
            let before = blade.indices().unwrap().len();
            let ice = mesh(blade, Mat4::IDENTITY, &part).unwrap();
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
