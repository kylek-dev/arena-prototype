//! Frost that grows out of a frozen blade's edges (ADR 0200): a painting of
//! ice feathers (scripts/vfx/pack_fringe.py) on see-through sheets that stand
//! on the blade's own outline, so they fit any blade. Two to an edge, a little
//! apart like an open book, so that they have depth and the blade seen from
//! its edge still has frost. High in some places and hardly there in others.
//! One draw a blade, light that adds and hides a little.
use bevy::{
    asset::RenderAssetUsages,
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{Part, gutter, unit};
use crate::spell_vfx::{fx::hash, glows::Rime};

/// How many places along the blade its outline is measured at.
const PLACES: usize = 240;
/// Where the frost begins and ends along the blade: bare at the guard.
const FROM: f32 = 0.1;
const TO: f32 = 0.995;
/// How far along the blade it takes to come up at the guard.
const COMES: f32 = 0.14;
/// In blade widths: the painting's height where the frost stands highest, and
/// its length.
const TALL: f32 = 0.38;
const LONG: f32 = 4.0;
/// How far either sheet leans out of the blade's plane (radians).
const OPEN: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct FrostUniform {
    /// x: how bright; the rest unused.
    look: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct Frost {
    #[uniform(0)]
    look: FrostUniform,
    #[texture(1)]
    #[sampler(2)]
    art: Handle<Image>,
}

impl Frost {
    pub(super) fn of(rime: &Rime, art: &Feathers) -> Self {
        Self {
            look: FrostUniform {
                look: Vec4::new(rime.frost, 0.0, 0.0, 0.0),
            },
            art: art.0.clone(),
        }
    }
}

impl Material for Frost {
    fn fragment_shader() -> ShaderRef {
        "embedded://arena_client/weapon_glow/fringe.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Seen from both its sides.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The painting.
#[derive(Resource, Default)]
pub(crate) struct Feathers(Handle<Image>);

pub(crate) fn fetch(server: Option<Res<AssetServer>>, mut art: ResMut<Feathers>) {
    let Some(server) = server else {
        return;
    };
    art.0 = server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 8,
                ..default()
            });
        })
        .load("textures/infusions/fringe.png");
}

/// The blade's two edges, in the weapon's space.
struct Outline {
    low: Vec<Option<Vec3>>,
    high: Vec<Option<Vec3>>,
}

impl Outline {
    /// Every triangle's sides cut at each station; the furthest cut out on
    /// each side is the edge there.
    fn measure(steel: &[Vec3], corners: &[u32], part: &Part) -> Self {
        let mut low = vec![None::<Vec3>; PLACES];
        let mut high = vec![None::<Vec3>; PLACES];
        let last = (PLACES - 1) as f32;
        for &[a, b, c] in corners.as_chunks::<3>().0 {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let (a, b) = (steel[a as usize], steel[b as usize]);
                let (from, to) = (part.along(a) * last, part.along(b) * last);
                let (a, b, from, to) = if from <= to {
                    (a, b, from, to)
                } else {
                    (b, a, to, from)
                };
                for k in from.ceil() as usize..=(to.floor() as usize).min(PLACES - 1) {
                    let p = a.lerp(b, (k as f32 - from) / (to - from).max(1e-6));
                    let wide = p[part.wide];
                    if low[k].is_none_or(|was| wide < was[part.wide]) {
                        low[k] = Some(p);
                    }
                    if high[k].is_none_or(|was| wide > was[part.wide]) {
                        high[k] = Some(p);
                    }
                }
            }
        }
        Self { low, high }
    }

    /// The edge at `along` on `side`, and the way straight out of it.
    fn at(&self, along: f32, side: f32, part: &Part) -> Option<(Vec3, Vec3)> {
        let edge = if side > 0.0 { &self.high } else { &self.low };
        let place = along.clamp(0.0, 1.0) * (PLACES - 1) as f32;
        let k = (place as usize).min(PLACES - 2);
        let p = edge[k]?.lerp(edge[k + 1]?, place - k as f32);
        // Over a few places, for a nick is not the edge's way.
        let run = edge[(k + 8).min(PLACES - 1)]? - edge[k.saturating_sub(7)]?;
        let mut out = Vec3::ZERO;
        out[part.wide] = side;
        Some((
            p,
            out.reject_from(run.normalize_or_zero()).normalize_or(out),
        ))
    }

    fn width(&self, along: f32, part: &Part) -> f32 {
        let k = (along * (PLACES - 1) as f32) as usize;
        match (self.low[k], self.high[k]) {
            (Some(low), Some(high)) => high[part.wide] - low[part.wide],
            _ => 0.0,
        }
    }
}

/// The frost of a blade whose surface is `steel`, in the weapon's space: on
/// its first coordinates where on the painting, on its second how far it has
/// come up at the guard and the point.
pub(super) fn mesh(steel: &[Vec3], corners: &[u32], part: &Part, rime: &Rime) -> Option<Mesh> {
    if rime.frost <= 0.0 || rime.reach <= 0.0 {
        return None;
    }
    let outline = Outline::measure(steel, corners, part);
    let wide = outline.width(0.5, part).max(0.01);
    let up = part.way();
    let run = part.length() / wide;
    let steps = ((run * 24.0) as u32).clamp(48, 400);
    let (mut at, mut normals, mut uvs, mut shown) = (vec![], vec![], vec![], vec![]);
    let mut indices: Vec<u32> = Vec::new();
    for (sheet, (side, lean)) in [(-1.0, OPEN), (-1.0, -OPEN), (1.0, OPEN), (1.0, -OPEN)]
        .into_iter()
        .enumerate()
    {
        let seed = hash(0xf205, sheet as u32);
        // Both sheets of an edge are high in the same places.
        let place = hash(0x4157, u32::from(side > 0.0));
        let first = at.len() as u32;
        let mut rows = 0;
        for k in 0..=steps {
            let along = FROM + (TO - FROM) * k as f32 / steps as f32;
            let Some((edge, out)) = outline.at(along, side, part) else {
                continue;
            };
            let far = along * run;
            let high = gutter(far * 2.3 + 7.0, place);
            let ragged = gutter(far * 9.0 + 3.0, seed) - 0.5;
            let slim = (outline.width(along, part) / (wide * 0.7)).clamp(0.35, 1.0);
            let tall = (0.14 + 1.15 * high.powf(1.7) + 0.25 * ragged).clamp(0.1, 1.15)
                * wide
                * TALL
                * rime.reach
                * slim;
            let through = up.cross(out).normalize_or_zero();
            let way = out * lean.cos() + through * lean.sin();
            // From a little inside the ice, so that no gap shows.
            let root = edge - out * wide * 0.012;
            let comes = ((along - FROM) / COMES)
                .min((TO - along) / 0.03)
                .clamp(0.0, 1.0);
            let u = far / LONG + unit(seed, 3);
            for (p, v) in [(root, 1.0), (root + way * tall, 0.0)] {
                at.push(p.to_array());
                normals.push(through.to_array());
                uvs.push([u, v]);
                shown.push([comes, v]);
            }
            rows += 1;
        }
        for k in 1..rows {
            let k = first + 2 * k;
            indices.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
        }
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, shown)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_grows_out_of_both_edges_high_and_low() {
        for (length, wide) in [(0.34, 0.05), (0.93, 0.1)] {
            let steel = Mesh::from(Cuboid::new(0.01, length, wide))
                .translated_by(Vec3::Y * (0.1 + length * 0.5));
            let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
            let points = |mesh: &Mesh| -> Vec<Vec3> {
                let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
                at.as_float3()
                    .unwrap()
                    .iter()
                    .map(|p| Vec3::from(*p))
                    .collect()
            };
            let corners: Vec<u32> = steel.indices().unwrap().iter().map(|k| k as u32).collect();
            let mut rime = Rime {
                light: 1.0,
                edge: 1.0,
                relief: 1.0,
                depth: 1.0,
                frost: 1.0,
                reach: 1.0,
            };
            let frost = mesh(&points(&steel), &corners, &part, &rime).unwrap();
            let at = points(&frost);
            let mut heights = Vec::new();
            for pair in at.as_chunks::<2>().0 {
                let [root, tip] = *pair;
                assert!((root.z.abs() - wide * 0.488).abs() < 1e-3, "{root}");
                assert!(tip.z.abs() > root.z.abs(), "{root} {tip}");
                assert!(root.y > 0.1 + length * 0.09);
                heights.push(root.distance(tip) / wide);
            }
            let most = heights.iter().copied().fold(0.0, f32::max);
            let least = heights.iter().copied().fold(1.0, f32::min);
            assert!(most < 0.45 && most > 0.2, "{most}");
            assert!(least < most * 0.3, "{least} of {most}");
            for side in [-1.0, 1.0] {
                assert!(at.iter().any(|p| p.z * side > wide * 0.5));
            }
            rime.frost = 0.0;
            assert!(mesh(&points(&steel), &corners, &part, &rime).is_none());
        }
    }
}
