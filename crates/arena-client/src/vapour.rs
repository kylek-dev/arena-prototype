//! What hangs in the hub's air ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)):
//! smoke over every fire, low mist on the ground, and the glow of damp air
//! round lamps, fires and windows. All of it is drawn by one shader without
//! reading depth (`vapour.wesl`), so WebGPU and WebGL2 show the same; every
//! plume shares one mesh and one material, the mist is one mesh. How thick
//! each is stands in `assets/hub/look.json`. Presentation only.
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, VisibilityRange},
    light::NotShadowCaster,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

/// `look.json`'s `vapour`.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Air {
    /// The one wind everything drifts with (m/s, east and south).
    pub wind: [f32; 2],
    /// Smoke's own colour, the flame's light on its foot, its cover.
    pub smoke_color: [f32; 3],
    pub smoke_lit: [f32; 3],
    pub smoke: f32,
    /// The ground mist's colour and thickness.
    pub mist_color: [f32; 3],
    pub mist: f32,
    /// How bright the air glows round a warm and round a cold light.
    pub warm: f32,
    pub cold: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct VapourUniform {
    colour: Vec4,
    lit: Vec4,
    wind: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct VapourMaterial {
    #[uniform(0)]
    look: VapourUniform,
}

const SHADER: &str = "embedded://arena_client/vapour.wesl";

impl Material for VapourMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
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

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Which of the three a mesh is, as the shader numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Smoke,
    Mist,
    Warm,
    Cold,
}

impl VapourMaterial {
    fn new(kind: Kind) -> Self {
        let air = crate::hub::Look::get().vapour;
        let (colour, amount, lit, number) = match kind {
            Kind::Smoke => (air.smoke_color, air.smoke, air.smoke_lit, 0.0),
            Kind::Mist => (air.mist_color, air.mist, [0.0; 3], 1.0),
            Kind::Warm => ([1.0, 0.55, 0.2], air.warm, [0.0; 3], 2.0),
            Kind::Cold => ([0.55, 0.75, 1.0], air.cold, [0.0; 3], 2.0),
        };
        Self {
            look: VapourUniform {
                colour: Vec3::from(colour).extend(amount),
                lit: Vec3::from(lit).extend(0.0),
                wind: Vec4::new(air.wind[0], air.wind[1], 0.0, number),
            },
        }
    }
}

/// The meshes and materials everything here shares.
#[derive(Resource)]
pub(crate) struct Vapours {
    plume: Handle<Mesh>,
    disc: Handle<Mesh>,
    smoke: Handle<VapourMaterial>,
    warm: Handle<VapourMaterial>,
    cold: Handle<VapourMaterial>,
}

impl FromWorld for Vapours {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let (plume, disc) = (meshes.add(plume()), meshes.add(disc()));
        let mut materials = world.resource_mut::<Assets<VapourMaterial>>();
        let mut add = |kind| materials.add(VapourMaterial::new(kind));
        Self {
            plume,
            disc,
            smoke: add(Kind::Smoke),
            warm: add(Kind::Warm),
            cold: add(Kind::Cold),
        }
    }
}

/// From how far smoke is seen, a candle's and a fire's (m).
const THREAD_REACH: f32 = 9.0;
const PLUME_REACH: f32 = 70.0;

impl Vapours {
    /// The smoke of a fire, a candle or a chimney: a child of its node, whose
    /// scale is its size.
    pub(crate) fn smoke(&self, candle: bool) -> impl Bundle + use<> {
        let reach = if candle { THREAD_REACH } else { PLUME_REACH };
        (
            Name::new("Hub smoke"),
            self.part(&self.plume, &self.smoke),
            VisibilityRange::abrupt(0.0, reach),
        )
    }

    /// The glow of the air round a light, a child of its node.
    pub(crate) fn glow(&self, cold: bool) -> impl Bundle + use<> {
        let material = if cold { &self.cold } else { &self.warm };
        (Name::new("Hub glow"), self.part(&self.disc, material))
    }

    fn part(&self, mesh: &Handle<Mesh>, material: &Handle<VapourMaterial>) -> impl Bundle + use<> {
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            NotShadowCaster,
            // The vertex shader spreads it.
            NoFrustumCulling,
        )
    }
}

pub(crate) struct VapourPlugin;

impl Plugin for VapourPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vapour.wesl");
        app.add_plugins(MaterialPlugin::<VapourMaterial>::default())
            .init_resource::<Vapours>();
    }
}

fn soft(positions: Vec<[f32; 3]>, corners: Vec<[f32; 2]>, numbers: Vec<[f32; 4]>) -> Mesh {
    // Strips of quads: each four corners are left, right, left, right.
    let quads = positions.len() as u32 / 4;
    let indices = (0..quads)
        .flat_map(|quad| [0, 1, 2, 1, 3, 2].map(|at| 4 * quad + at))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, numbers)
    .with_inserted_indices(Indices::U32(indices))
}

/// A ribbon the shader bends with the wind.
fn plume() -> Mesh {
    const PIECES: u32 = 7;
    let corners: Vec<[f32; 2]> = (0..PIECES)
        .flat_map(|piece| {
            let [low, high] = [piece, piece + 1].map(|at| at as f32 / PIECES as f32);
            [[-1.0, low], [1.0, low], [-1.0, high], [1.0, high]]
        })
        .collect();
    let positions = corners.iter().map(|&[x, y]| [x, y, 0.0]).collect();
    let numbers = vec![[0.0; 4]; corners.len()];
    soft(positions, corners, numbers)
}

fn disc() -> Mesh {
    let corners = vec![[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
    let positions = corners.iter().map(|&[x, y]| [x, y, 0.0]).collect();
    soft(positions, corners, vec![[0.0; 4]; 4])
}

/// A bank of mist: its middle and half its size on the ground (m), the
/// heights of its layers, and how thick it is.
struct Bank {
    at: [f32; 2],
    half: [f32; 2],
    layers: &'static [f32],
    thick: f32,
}

const LOW: &[f32] = &[0.12, 0.34, 0.62];

const fn bank(x: f32, z: f32, half_x: f32, half_z: f32, thick: f32) -> Bank {
    Bank {
        at: [x, z],
        half: [half_x, half_z],
        layers: LOW,
        thick,
    }
}

/// Over the terraces' edges, in the yard, round the fountain; and under them
/// all the cloud the crag stands in.
const BANKS: [Bank; 10] = [
    bank(0.0, -2.0, 9.5, 8.5, 0.5),
    bank(0.0, 14.5, 7.0, 8.0, 0.5),
    bank(-28.0, 5.0, 12.5, 11.0, 0.9),
    bank(-14.5, 19.5, 9.0, 5.5, 1.0),
    bank(14.5, 19.5, 9.0, 5.5, 1.0),
    bank(29.0, 6.0, 8.5, 10.5, 0.9),
    bank(-8.0, 28.0, 4.5, 8.0, 0.9),
    bank(8.0, 28.0, 4.5, 8.0, 0.9),
    bank(0.0, -17.0, 19.0, 4.5, 0.6),
    Bank {
        at: [-3.0, 2.0],
        half: [78.0, 74.0],
        layers: &[-13.0, -9.5, -6.5],
        thick: 5.0,
    },
];

/// The mist on the ground, one mesh.
pub(crate) fn ground_mist(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<VapourMaterial>,
) -> impl Bundle {
    let (mut positions, mut corners, mut numbers) = (Vec::new(), Vec::new(), Vec::new());
    for (which, bank) in BANKS.iter().enumerate() {
        for (layer, &height) in bank.layers.iter().enumerate() {
            for [u, v] in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
                positions.push([
                    bank.at[0] + u * bank.half[0],
                    height,
                    bank.at[1] + v * bank.half[1],
                ]);
                corners.push([u, v]);
                // Thinner as it rises.
                let share = 1.0 - layer as f32 * 0.28;
                // The cloud under the close (mockup of the hub's peaks): soft
                // and round, so it melts into the painted sea of fog.
                let under = if height < 0.0 { 1.0 } else { 0.0 };
                numbers.push([
                    bank.thick * share,
                    (which * 7 + layer * 3) as f32,
                    under,
                    0.0,
                ]);
            }
        }
    }
    (
        Name::new("Hub ground mist"),
        Mesh3d(meshes.add(soft(positions, corners, numbers))),
        MeshMaterial3d(materials.add(VapourMaterial::new(Kind::Mist))),
        Transform::default(),
        NotShadowCaster,
        NoFrustumCulling,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mist_lies_low_and_fighters_stand_clear_of_it() {
        for bank in &BANKS {
            // No layer reaches a body's waist.
            assert!(bank.layers.iter().all(|&height| height < 0.9));
        }
        let air = crate::hub::Look::get().vapour;
        // Thin enough to see feet through: every layer of the thickest bank
        // seen from the game's camera, at its densest.
        let slant = 0.35 / 0.4;
        let most: f32 = [1.0, 0.72, 0.44].iter().sum::<f32>() * slant * air.mist;
        assert!(1.0 - (-most).exp() < 0.6, "{most}");
    }

    #[test]
    fn a_plume_is_one_ribbon_up_from_its_fire() {
        let mesh = plume();
        let corners = mesh.count_vertices();
        assert_eq!(corners % 4, 0);
        assert_eq!(mesh.indices().unwrap().len(), corners / 4 * 6);
    }
}
