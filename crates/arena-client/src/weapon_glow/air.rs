//! Cards round a coated blade (ADR 0200), for small things with a place of
//! their own in the blade's space: the pieces of Thunder Vein's bolts, the
//! moons of Wandering Moons. Never a cloud or anything large: a picture that
//! turns to the camera looks like paper, so an infusion's air is particles let
//! go into the world (its `shed`). The mesh says only which card a corner is of
//! and where the blade lies; the infusion's own `air.wesl` sets each card where
//! and how large it wants it, or folds it away, and draws it. One draw a blade.
use bevy::{
    asset::RenderAssetUsages,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{
        Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexFormat,
    },
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
};

use super::{
    Part,
    coat::{self, Of},
};
use crate::spell_vfx::glows::{Coat, Plasma};

/// The blade's outline at eight places from heel to tip: where its middle is
/// off the line from heel to tip, then half its width there (m).
const MIDDLE: [MeshVertexAttribute; 2] = [
    MeshVertexAttribute::new("BladeMiddleA", 0x1f_a001, VertexFormat::Float32x4),
    MeshVertexAttribute::new("BladeMiddleB", 0x1f_a002, VertexFormat::Float32x4),
];
const HALF: [MeshVertexAttribute; 2] = [
    MeshVertexAttribute::new("BladeHalfA", 0x1f_a003, VertexFormat::Float32x4),
    MeshVertexAttribute::new("BladeHalfB", 0x1f_a004, VertexFormat::Float32x4),
];

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct AirUniform {
    /// How bright, how many cards; the rest unused.
    look: Vec4,
    /// The infusion's own numbers; its blade and edges read the same four.
    extra: Vec4,
    /// [`Plasma::uniform`].
    plasma: [Vec4; 7],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Which)]
pub(crate) struct Air {
    #[uniform(0)]
    look: AirUniform,
    #[texture(1)]
    #[sampler(2)]
    #[dependency]
    art: Handle<Image>,
    kind: u8,
}

/// The infusion whose shader a material is drawn with.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Which(pub u8);

impl From<&Air> for Which {
    fn from(air: &Air) -> Self {
        Self(air.kind)
    }
}

impl Air {
    pub(super) fn of(kind: u8, coat: &Coat, art: &coat::Art) -> Self {
        Self {
            look: AirUniform {
                look: Vec4::new(coat.air, f32::from(coat::cards(kind, coat)), 0.0, 0.0),
                extra: Vec4::from(coat.extra),
                plasma: Plasma::uniform(coat.plasma),
            },
            art: art.air.clone(),
            kind,
        }
    }

    /// The numbers of `coat` in place of those it has.
    pub(super) fn numbers(&mut self, kind: u8, coat: &Coat) {
        self.look = Self::of(kind, coat, &coat::Art::default()).look;
    }
}

impl Material for Air {
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(shader) = coat::shader(key.bind_group_data.0, Of::Air) {
            descriptor.vertex.shader = shader.clone();
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader = shader;
            }
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
            Mesh::ATTRIBUTE_TANGENT.at_shader_location(4),
            MIDDLE[0].at_shader_location(5),
            MIDDLE[1].at_shader_location(6),
            HALF[0].at_shader_location(7),
            HALF[1].at_shader_location(8),
        ])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// `cards` squares, all at the blade's heel: with each corner the way from
/// heel to tip (m), which corner it is (-1 to 1), which card and of how many,
/// and the way across to the blade's edge (half its width, m) with half its
/// thickness, and the blade's outline.
pub(super) fn mesh(part: &Part, cards: u16) -> Mesh {
    let mut across = Vec3::ZERO;
    let wide = part.widths.iter().map(|(low, high)| high - low);
    across[part.wide] = wide.fold(0.0_f32, f32::max) * 0.5;
    let (mut corners, mut which, mut indices) = (vec![], vec![], vec![]);
    for card in 0..u32::from(cards) {
        for corner in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0_f32]] {
            corners.push(corner);
            which.push([card as f32, f32::from(cards)]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| card * 4 + k));
    }
    let every = corners.len();
    let (mut middle, mut half) = ([[0.0; 4]; 2], [[0.0; 4]; 2]);
    for k in 0..8 {
        let along = k as f32 / 7.0;
        if let Some((low, high)) = part.width_at(along) {
            let line = part.heel.lerp(part.tip, along)[part.wide];
            middle[k / 4][k % 4] = (low + high) * 0.5 - line;
            half[k / 4][k % 4] = (high - low) * 0.5;
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![part.heel.to_array(); every])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![(part.tip - part.heel).to_array(); every],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, which)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_TANGENT,
        vec![across.extend(part.thick).to_array(); every],
    )
    .with_inserted_attribute(MIDDLE[0], vec![middle[0]; every])
    .with_inserted_attribute(MIDDLE[1], vec![middle[1]; every])
    .with_inserted_attribute(HALF[0], vec![half[0]; every])
    .with_inserted_attribute(HALF[1], vec![half[1]; every])
    .with_inserted_indices(Indices::U32(indices))
}
