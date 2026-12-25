//! The hub's water ([ADR 0170](../../../docs/decisions/0170-fountain-water.md),
//! [ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)): the
//! fountain's pool in its basin and in its small bowl, the sheet spilling
//! from one into the other and the splash where it lands; and the spring that
//! runs out from under the minster and falls off the crag into the mist. Each is one mesh drawn once by `water.wesl`, which moves it all;
//! nothing here runs from frame to frame. Presentation only: the rules know
//! the basin's floor (`arena_sim::hub::BASIN_FLOOR`), so a player wades.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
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
/// `rose-fountain.glb`; the mesh runs a little into the stone on both sides.
struct Pool {
    height: f32,
    inside: f32,
    outside: f32,
    lands: f32,
}

/// The basin and the bowl. The basin's water comes halfway up a player's
/// shins from its floor.
const POOLS: [Pool; 2] = [
    Pool {
        height: 0.41,
        inside: 0.36,
        outside: 2.5,
        lands: 1.12,
    },
    Pool {
        height: 1.005,
        inside: 0.15,
        outside: 0.63,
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
const FALLS: [Fall; 1] = [Fall {
    rim: 1.062,
    from: 0.6,
    edge: 0.785,
    into: 0,
}];

/// The spring's bed below the minster (`close_designs.py`'s `crag`): out of
/// its culvert eastward, then south to the lip it falls from. Metres:
/// height, then min x, min z, max x, max z.
const BED_Y: f32 = -3.87;
const CULVERT: [f32; 4] = [20.35, -30.2, 31.75, -28.15];
const LIP: [f32; 4] = [28.3, -28.15, 31.75, -23.68];
/// The way out of the lip (m/s), and how far down the mist has it whole.
const LEAVES: f32 = 1.5;
const FALLS_TO: f32 = -44.0;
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
    /// Dark water under a dusk sky. No teal: that is an ally's colour.
    fn default() -> Self {
        let linear = |swatch| palette::color(swatch).to_linear().to_vec4();
        Self {
            look: WaterUniform {
                shallow: linear(palette::NIGHT_6).lerp(linear(palette::STONE_1), 0.3),
                deep: linear(palette::NIGHT_1).lerp(linear(palette::SKY_1), 0.25),
                zenith: linear(palette::NIGHT_8),
                horizon: linear(palette::SAND_4).lerp(linear(palette::STONE_4), 0.5),
                foam: linear(palette::STONE_6),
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
        Transform::from_translation(crate::hub::world(arena_sim::hub::FOUNTAIN.center)),
        NotShadowCaster,
        NoFrustumCulling,
    )
}

/// The spring under the minster and its fall into the mist.
pub(crate) fn cataract(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<WaterMaterial>,
) -> impl Bundle {
    (
        Name::new("Hub waterfall"),
        Mesh3d(meshes.add(cataract_mesh())),
        MeshMaterial3d(materials.add(WaterMaterial::default())),
        Transform::default(),
        NotShadowCaster,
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

impl Builder {
    /// A strip of quads: pairs of points (left, right) with the way gone.
    fn strip(&mut self, rows: &[([Vec3; 2], f32)], across: f32, part: [f32; 4]) {
        let first = self.positions.len() as u32;
        for ([left, right], along) in rows {
            self.positions.extend([left.to_array(), right.to_array()]);
            self.flows.extend([[0.0, *along], [across, *along]]);
            self.parts.extend([part; 2]);
        }
        for row in 0..rows.len() as u32 - 1 {
            let a = first + row * 2;
            self.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }

    fn build(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.flows)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.parts)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// The spring's two reaches and three veils of falling water, one behind
/// the other, each leaving the lip a little faster than the last.
fn cataract_mesh() -> Mesh {
    let mut water = Builder::default();
    let at = |x: f32, z: f32| Vec3::new(x, BED_Y, z);
    let [x0, z0, x1, z1] = CULVERT;
    // The water turns the corner under its own foam; each reach's metres
    // run on from the one before.
    water.strip(
        &[
            ([at(x0, z0), at(x0, z1)], 0.0),
            ([at(x1, z0), at(x1, z1)], x1 - x0),
        ],
        z1 - z0,
        [4.0, 0.0, 3.0, z1 - z0],
    );
    let [x0, z0, x1, z1] = LIP;
    water.strip(
        &[
            ([at(x1, z0), at(x0, z0)], 9.0),
            ([at(x1, z1), at(x0, z1)], 9.0 + z1 - z0),
        ],
        x1 - x0,
        [4.0, 0.0, 8.0, x1 - x0],
    );
    let seconds = (2.0 * (BED_Y - FALLS_TO) / GRAVITY).sqrt();
    for (veil, faster) in [1.0, 1.35, 1.8].into_iter().enumerate() {
        let narrower = 0.25 * veil as f32;
        let rows: Vec<_> = (0..=2 * STEPS)
            .map(|step| {
                let t = step as f32 / (2 * STEPS) as f32;
                let fallen = t * seconds;
                let y = BED_Y - 0.5 * GRAVITY * fallen * fallen;
                let z = z1 + LEAVES * faster * fallen;
                // It spreads as it falls.
                let spread = 0.9 * t - narrower;
                (
                    [Vec3::new(x1 + spread, y, z), Vec3::new(x0 - spread, y, z)],
                    t,
                )
            })
            .collect();
        water.strip(
            &rows,
            x1 - x0,
            [3.0, seconds, 20.0 + 13.0 * veil as f32, x1 - x0],
        );
    }
    water.build()
}

/// The fountain's in one mesh, in the order it is drawn: the pools from the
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
    water.build()
}

#[cfg(test)]
mod tests {
    use arena_sim::hub as rules;

    use super::*;

    #[test]
    fn the_basin_is_deep_enough_to_wade_in_and_does_not_brim_over() {
        let metres = |mm: i32| mm as f32 / 1000.0;
        let basin = &POOLS[0];
        let depth = basin.height - metres(rules::BASIN_FLOOR);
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
            assert!(x.hypot(z) < 0.001 + rules::FOUNTAIN.radius as f32 / 1000.0);
            assert!((POOLS[0].height - 0.001..1.3).contains(&y), "{y}");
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

    /// It leaves the lip, only ever goes down and away from the rock, and
    /// ends far under the lowest place a camera looks from.
    #[test]
    fn the_spring_falls_clear_of_the_crag_into_the_mist() {
        let mesh = cataract_mesh();
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|values| values.as_float3())
            .unwrap();
        assert!(mesh.indices().unwrap().len() / 3 < 200);
        let lowest = positions.iter().map(|p| p[1]).fold(0.0, f32::min);
        assert!((lowest - FALLS_TO).abs() < 0.01);
        for &[x, y, z] in positions {
            assert!(y <= BED_Y);
            assert!(y == BED_Y || z >= LIP[3]);
            assert!((20.0..34.0).contains(&x));
        }
    }
}
