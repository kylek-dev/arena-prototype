//! What grows out of a coated blade's edges (ADR 0200), frost first: a
//! painting (scripts/vfx/pack_fringe.py) on see-through sheets that stand
//! on the blade's own outline, so they fit any blade. Two to an edge, a little
//! apart like an open book, so that they have depth and the blade seen from
//! its edge still has them. High in some places and hardly there in others.
//! One draw a blade, light that adds and hides a little. The infusion's own
//! `fringe.wesl` draws it.
use bevy::{
    asset::RenderAssetUsages,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
};

use super::{
    Part,
    air::Which,
    coat::{self, Of},
    gutter, unit,
};
use crate::spell_vfx::{fx::hash, glows::Coat};

/// How many places along the blade its outline is measured at.
const PLACES: usize = 240;
/// Where it ends along the blade; where it begins is the coat's `from`.
const TO: f32 = 0.995;
/// How far along the blade it takes to come up at the guard.
const COMES: f32 = 0.14;
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct FringeUniform {
    /// How bright and how far it reaches; the rest unused.
    look: Vec4,
    /// The infusion's own numbers, the same four as its blade's and cards'
    /// (Ember Temper's flame: which edge, how many loops a second).
    extra: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Which)]
pub(crate) struct Fringe {
    #[uniform(0)]
    look: FringeUniform,
    #[texture(1)]
    #[sampler(2)]
    #[dependency]
    art: Handle<Image>,
    kind: u8,
}

impl From<&Fringe> for Which {
    fn from(fringe: &Fringe) -> Self {
        Self(fringe.kind)
    }
}

impl Fringe {
    pub(super) fn of(kind: u8, coat: &Coat, art: &coat::Art) -> Self {
        Self {
            look: FringeUniform {
                look: Vec4::new(coat.fringe, coat.reach, 0.0, 0.0),
                extra: Vec4::from(coat.extra),
            },
            art: art.fringe.clone(),
            kind,
        }
    }
}

impl Material for Fringe {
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let (Some(fragment), Some(shader)) = (
            &mut descriptor.fragment,
            coat::shader(key.bind_group_data.0, Of::Fringe),
        ) {
            fragment.shader = shader;
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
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
/// come up at the guard and the point, and how high above the edge in blade
/// widths, below 0 on the one edge and above on the other.
pub(super) fn mesh(steel: &[Vec3], corners: &[u32], part: &Part, coat: &Coat) -> Option<Mesh> {
    if coat.fringe <= 0.0 || coat.reach <= 0.0 {
        return None;
    }
    let (from, open) = (coat.from, coat.open);
    let outline = Outline::measure(steel, corners, part);
    let wide = outline.width(0.5, part).max(0.01);
    let up = part.way();
    let run = part.length() / wide;
    let steps = ((run * 24.0) as u32).clamp(48, 400);
    let (mut at, mut normals, mut uvs, mut shown) = (vec![], vec![], vec![], vec![]);
    let mut indices: Vec<u32> = Vec::new();
    for (sheet, (side, lean)) in [(-1.0, open), (-1.0, -open), (1.0, open), (1.0, -open)]
        .into_iter()
        .enumerate()
    {
        let seed = hash(0xf205, sheet as u32);
        // Both sheets of an edge are high in the same places.
        let place = hash(0x4157, u32::from(side > 0.0));
        let first = at.len() as u32;
        let mut rows = 0;
        for k in 0..=steps {
            let along = from + (TO - from) * k as f32 / steps as f32;
            let Some((edge, out)) = outline.at(along, side, part) else {
                continue;
            };
            let far = along * run;
            let high = gutter(far * 2.3 + 7.0, place);
            let ragged = gutter(far * 9.0 + 3.0, seed) - 0.5;
            let slim = (outline.width(along, part) / (wide * 0.7)).clamp(0.35, 1.0);
            let tall = (0.1 + 1.25 * high.powf(2.8) + 0.2 * ragged).clamp(0.07, 1.1)
                * wide
                * coat.tall
                * coat.reach
                * slim;
            let through = up.cross(out).normalize_or_zero();
            let way = out * lean.cos() + through * lean.sin();
            // From a little inside the ice, so that no gap shows.
            let root = edge - out * wide * 0.012;
            let comes = ((along - from) / COMES)
                .min((TO - along) / 0.03)
                .clamp(0.0, 1.0);
            let u = far / coat.long + unit(seed, 3);
            for (p, v, high) in [(root, 1.0, 1e-4), (root + way * tall, 0.0, tall / wide)] {
                at.push(p.to_array());
                normals.push(through.to_array());
                uvs.push([u, v]);
                shown.push([comes, high * part.counts(side)]);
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
            let glows = crate::spell_vfx::registry::Registry::embedded().glows();
            let mut coat = glows
                .iter()
                .find(|glow| glow.id == "glow-hoarfrost-creep")
                .and_then(|glow| glow.coat)
                .unwrap();
            let frost = mesh(&points(&steel), &corners, &part, &coat).unwrap();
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
            coat.fringe = 0.0;
            assert!(mesh(&points(&steel), &corners, &part, &coat).is_none());
        }
    }
}
