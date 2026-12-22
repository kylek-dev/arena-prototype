//! The hub fountain's water ([ADR 0170](../../../docs/decisions/0170-fountain-water.md)):
//! a pool in its basin and in each of its two bowls, sheets spilling from
//! the top bowl to the middle one and on into the basin, and the splash
//! where they land. One mesh drawn once by `water.wesl`, which moves it all;
//! nothing here runs from frame to frame. Presentation only: the rules know
//! the basin's floor (`arena_sim::hub::WATER_TOP`), so a player wades.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::palette;

/// A level surface between the stone at its middle and the stone round it,
/// with the radius the sheet from above lands at. Metres, measured from
/// `fountain.glb`; the mesh runs a little into the stone on both sides.
struct Pool {
    height: f32,
    inside: f32,
    outside: f32,
    lands: f32,
}

/// The basin, the middle bowl and the griffin's bowl. The basin's water
/// comes halfway up a player's shins from its floor.
const POOLS: [Pool; 3] = [
    Pool {
        height: 0.86,
        inside: 0.86,
        outside: 2.63,
        lands: 1.76,
    },
    Pool {
        height: 2.92,
        inside: 0.50,
        outside: 1.27,
        lands: 1.09,
    },
    Pool {
        height: 4.14,
        inside: 0.40,
        outside: 0.67,
        lands: 0.0,
    },
];
/// How far a pool's mesh runs into the stone.
const TUCK: f32 = 0.07;

/// Water going over a bowl's rim: from the pool across the rim's top to its
/// outer edge (radii), then down into the pool below.
struct Fall {
    rim: f32,
    from: f32,
    edge: f32,
    into: usize,
}
const FALLS: [Fall; 2] = [
    Fall {
        rim: 2.975,
        from: 1.24,
        edge: 1.53,
        into: 0,
    },
    Fall {
        rim: 4.225,
        from: 0.66,
        edge: 0.93,
        into: 1,
    },
];
const GRAVITY: f32 = 9.8;
/// Facets round a pool or sheet, and steps down a sheet.
const SIDES: u32 = 64;
const STEPS: u32 = 10;
/// How high drops are thrown where a sheet lands (m).
const SPLASH: f32 = 0.24;

/// `water.wesl`'s colours, linear.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct WaterUniform {
    shallow: Vec4,
    deep: Vec4,
    zenith: Vec4,
    horizon: Vec4,
    foam: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct WaterMaterial {
    #[uniform(0)]
    look: WaterUniform,
}

impl Default for WaterMaterial {
    /// The sky's blues over the fountain's own slate. No teal: that is an
    /// ally's colour.
    fn default() -> Self {
        let linear = |swatch| palette::color(swatch).to_linear().to_vec4();
        Self {
            look: WaterUniform {
                shallow: linear(palette::STONE_5).lerp(linear(palette::SKY_4), 0.35),
                deep: linear(palette::SKY_1).lerp(linear(palette::SKY_2), 0.45),
                zenith: linear(palette::SKY_5),
                horizon: linear(palette::SKY_7),
                foam: linear(palette::SKY_8),
            },
        }
    }
}

const SHADER: &str = "embedded://arena_client/water.wesl";

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Before every other see-through thing, so spells cast in the water
    /// show over it whichever way the camera looks.
    fn depth_bias(&self) -> f32 {
        -2.0e4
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
        // The sheets show from both sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default());
    }
}

/// The fountain's water, standing at the fountain's place.
pub(crate) fn fountain(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<WaterMaterial>,
) -> impl Bundle {
    (
        Name::new("Hub fountain water"),
        Mesh3d(meshes.add(mesh())),
        MeshMaterial3d(materials.add(WaterMaterial::default())),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        NoFrustumCulling,
    )
}

impl Fall {
    /// Metres round the edge it falls from.
    fn round(&self) -> f32 {
        self.edge * TAU
    }

    /// Where its streams run: each sheet its own.
    fn seed(&self) -> f32 {
        5.0 + 11.0 * self.into as f32
    }
}

/// A surface's `flow.x`: one value, or the metres gone round.
#[derive(Clone, Copy)]
enum Way {
    Same(f32),
    Round(f32),
}

#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    flows: Vec<[f32; 2]>,
    parts: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    /// Rings of (radius, height, flow) joined into a surface round the
    /// fountain's axis.
    fn turned(&mut self, rings: &[(f32, f32, f32)], way: Way, part: [f32; 4]) {
        let first = self.positions.len() as u32;
        for &(radius, height, along) in rings {
            for side in 0..=SIDES {
                let share = side as f32 / SIDES as f32;
                let angle = share * TAU;
                self.positions
                    .push([radius * angle.cos(), height, radius * angle.sin()]);
                self.flows.push([
                    match way {
                        Way::Same(value) => value,
                        Way::Round(metres) => share * metres,
                    },
                    along,
                ]);
                self.parts.push(part);
            }
        }
        let across = SIDES + 1;
        for ring in 0..rings.len() as u32 - 1 {
            for side in 0..SIDES {
                let a = first + ring * across + side;
                let (b, c, d) = (a + 1, a + across, a + across + 1);
                self.indices.extend([a, b, c, b, d, c]);
            }
        }
    }
}

/// Everything in one mesh, in the order it is drawn: the pools from the
/// lowest up, then what falls between them, over both.
fn mesh() -> Mesh {
    let mut water = Builder::default();
    for (level, pool) in POOLS.iter().enumerate() {
        // The sheet landing here, so its foam lies under its streams.
        let above = FALLS.iter().find(|fall| fall.into == level);
        let (round, seed) = above.map_or((0.0, 0.0), |fall| (fall.round(), fall.seed()));
        water.turned(
            &[
                (pool.inside - TUCK, pool.height, seed),
                (pool.outside + TUCK, pool.height, seed),
            ],
            Way::Same(round),
            [0.0, pool.lands, pool.inside, pool.outside],
        );
    }
    for fall in &FALLS {
        let pool = &POOLS[fall.into];
        let drop = fall.rim - pool.height;
        let seconds = (2.0 * drop / GRAVITY).sqrt();
        let mut rings = vec![(fall.from, fall.rim, 0.0), (fall.edge, fall.rim, 0.02)];
        rings.extend((1..=STEPS).map(|step| {
            // Even in time, so each step falls farther than the last.
            let t = step as f32 / STEPS as f32;
            (
                fall.edge + (pool.lands - fall.edge) * t,
                fall.rim - drop * t * t,
                t.max(0.02),
            )
        }));
        let (round, seed) = (fall.round(), fall.seed());
        water.turned(&rings, Way::Round(round), [1.0, seconds, seed, round]);
        let height = SPLASH * (drop / 2.1).min(1.0);
        water.turned(
            &[
                (pool.lands, pool.height, 0.0),
                (pool.lands + 0.05, pool.height + height * 0.6, 0.6),
                (pool.lands + 0.12, pool.height + height, 1.0),
            ],
            Way::Round(round),
            [2.0, 0.0, seed, round],
        );
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, water.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, water.flows)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, water.parts)
    .with_inserted_indices(Indices::U32(water.indices))
}

#[cfg(test)]
mod tests {
    use arena_sim::hub as rules;

    use super::*;

    #[test]
    fn the_basin_is_deep_enough_to_wade_in_and_does_not_brim_over() {
        let metres = |mm: i32| mm as f32 / 1000.0;
        let basin = &POOLS[0];
        let depth = basin.height - metres(rules::WATER_TOP);
        assert!((0.3..0.5).contains(&depth), "{depth}");
        assert!(basin.height < metres(rules::RIM_TOP) - 0.1);
        assert!((basin.outside - metres(rules::RIM_INNER)).abs() < 0.05);
    }

    #[test]
    fn each_sheet_leaves_a_rim_and_lands_in_open_water() {
        for fall in &FALLS {
            let (below, above) = (&POOLS[fall.into], &POOLS[fall.into + 1]);
            // Out of the pool it spills from, over the rim round it.
            assert!(fall.from < above.outside && above.outside < fall.edge);
            assert!((0.0..0.12).contains(&(fall.rim - above.height)));
            assert!(fall.edge < below.lands);
            assert!(below.inside < below.lands && below.lands < below.outside);
        }
    }

    #[test]
    fn the_water_is_one_small_mesh_kept_within_the_fountain() {
        let mesh = mesh();
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|values| values.as_float3())
            .unwrap();
        assert!(mesh.indices().unwrap().len() / 3 < 5_000);
        for &[x, y, z] in positions {
            assert!(x.hypot(z) < 0.001 + rules::RIM_OUTER as f32 / 1000.0);
            assert!((POOLS[0].height - 0.001..4.3).contains(&y), "{y}");
        }
    }

    #[test]
    fn the_shader_tells_time_only_in_whole_cells() {
        // Its noise is made of integers: made of floats, the streams tore
        // apart once the hub had been open for minutes.
        let shader = include_str!("water.wesl");
        let hash = shader.split("fn hash").nth(1).unwrap();
        let hash = &hash[..hash.find("\n}").unwrap()];
        assert!(hash.contains("vec2<i32>") && !hash.contains("fract"));
    }
}
