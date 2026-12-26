//! Crystals that grow on an infused blade as real geometry (ADR 0200):
//! `assets/vfx/ice.glb`, six single crystals (scripts/vfx/build_ice_crystals.py),
//! set along any weapon's edge as `[glows.<id>.crystals]` says and joined
//! into one mesh a model, so a weapon's crystals are one draw. They turn with
//! the weapon and hide what is behind them, and Bevy's own light and shadows
//! fall on them: [`Ice`] extends `StandardMaterial` with what the eye sees
//! inside them (`ice.wesl`).
use bevy::{
    asset::RenderAssetUsages,
    gltf::{Gltf, GltfMesh},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{Part, unit};
use crate::spell_vfx::{
    fx::hash,
    glows::{Cluster, Crystals, Glow},
};

const MODEL: &str = "vfx/ice.glb";
/// Its crystals: first those a cluster's great one is, then its small ones.
const SHAPES: [&str; 6] = [
    "ice_great",
    "ice_spear",
    "ice_blade",
    "ice_snapped",
    "ice_stub",
    "ice_needle",
];
const GREAT: usize = 3;
/// How thick each is for its length, about, for the light inside it.
const THICK: [f32; 6] = [0.15, 0.115, 0.17, 0.19, 0.3, 0.08];
/// The length (m) of the blade the sizes are written for.
const DAGGER: f32 = 0.3;

pub(crate) type Ice = ExtendedMaterial<StandardMaterial, Inside>;

/// What is seen in the ice; colours linear.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct InsideUniform {
    /// The light in it; w: how strong.
    light: Vec4,
    /// Its brightest; w: how strongly its edges shine.
    core: Vec4,
    /// Its depths.
    deep: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct Inside {
    #[uniform(100)]
    look: InsideUniform,
}

impl MaterialExtension for Inside {
    fn fragment_shader() -> ShaderRef {
        "embedded://arena_client/weapon_glow/ice.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// A crystal hides the ones behind it, though a little shows through.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

/// The material of `glow`'s crystals.
pub(super) fn material(glow: &Glow, crystals: &Crystals) -> Ice {
    let [core, light, _] = glow.colors;
    let deep = super::vivid(glow.outer, 1.4);
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::linear_rgb(0.03, 0.12, 0.19),
            perceptual_roughness: 0.14,
            reflectance: 0.55,
            alpha_mode: AlphaMode::Blend,
            ..default()
        },
        extension: Inside {
            look: InsideUniform {
                light: super::vivid(light, 1.6)
                    .lerp(deep, 0.6)
                    .extend(crystals.light),
                core: core.extend(crystals.edge),
                deep: deep.extend(0.0),
            },
        },
    }
}

/// The crystals' file, and its shapes once they are here.
#[derive(Resource, Default)]
pub(crate) struct Quarry {
    file: Handle<Gltf>,
    shapes: Option<[Mesh; 6]>,
}

pub(crate) fn fetch(server: Option<Res<AssetServer>>, mut quarry: ResMut<Quarry>) {
    if let Some(server) = server {
        quarry.file = server.load(MODEL);
    }
}

pub(crate) fn arrive(
    mut quarry: ResMut<Quarry>,
    files: Option<Res<Assets<Gltf>>>,
    parts: Option<Res<Assets<GltfMesh>>>,
    meshes: Option<Res<Assets<Mesh>>>,
) {
    if quarry.shapes.is_some() {
        return;
    }
    let (Some(files), Some(parts), Some(meshes)) = (files, parts, meshes) else {
        return;
    };
    let Some(file) = files.get(&quarry.file) else {
        return;
    };
    let shape = |name: &str| {
        let part = parts.get(file.named_meshes.get(name)?)?;
        meshes.get(&part.primitives.first()?.mesh).cloned()
    };
    let found = SHAPES.map(shape);
    if found.iter().all(Option::is_some) {
        quarry.shapes = Some(found.map(|mesh| mesh.expect("checked")));
    }
}

impl Quarry {
    pub(super) fn ready(&self) -> bool {
        self.shapes.is_some()
    }

    /// `part`'s crystals in one mesh, in the weapon's space.
    pub(super) fn mesh(&self, part: &Part, crystals: &Crystals) -> Option<Mesh> {
        Some(join(self.shapes.as_ref()?, &grow(part, crystals)))
    }
}

/// One crystal: which, and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grown {
    shape: usize,
    at: Transform,
    seed: f32,
}

/// Around 0, most within 1.
fn about(seed: u32, n: u32) -> f32 {
    unit(seed, n) + unit(seed, n + 100) + unit(seed, n + 200) - 1.5
}

/// Sets `crystals` on `part`: in every cluster a great one and small ones
/// round it that lean away from it, along the blade and out of its plane.
fn grow(part: &Part, crystals: &Crystals) -> Vec<Grown> {
    let size = (part.length() / DAGGER).sqrt().clamp(0.75, 1.9);
    let up = (part.tip - part.heel).normalize_or(Vec3::Y);
    let mut out = Vec::new();
    for (c, cluster) in crystals.clusters.iter().enumerate() {
        let Cluster {
            side: edge_side,
            at,
            long,
            count,
            spread,
        } = *cluster;
        for k in 0..count {
            let seed = hash(0x1ce + c as u32, k);
            let great = k == 0;
            let away = if great { 0.0 } else { about(seed, 1) };
            let along = (at + away * spread).clamp(0.02, 0.97);
            let (edge, side) = part.edge_point(along, edge_side);
            let long = long
                * size
                * if great {
                    1.0
                } else {
                    // Mostly small, now and then one near the great one's size.
                    0.18 + 0.55 * unit(seed, 2).powi(2)
                };
            let through = up.cross(side).normalize_or(Vec3::Z);
            // Leaning to the point, the small ones outward from the great one.
            let lean = crystals.lean
                + if great {
                    0.0
                } else {
                    away * 0.9 + 0.25 * about(seed, 3)
                };
            let fan = if great {
                0.12 * about(seed, 4)
            } else {
                // Every other one to the one face of the blade, the rest to the other.
                let face = if k % 2 == 0 { 1.0 } else { -1.0 };
                face * (0.25 + 0.65 * unit(seed, 4))
            };
            let way = (side + up * lean + through * fan).normalize_or(side);
            let turn = Quat::from_rotation_arc(Vec3::Y, way)
                * Quat::from_rotation_y(unit(seed, 5) * std::f32::consts::TAU);
            let shape =
                (unit(seed, 6) * GREAT as f32) as usize % GREAT + if great { 0 } else { GREAT };
            let stout = 0.85 + 0.5 * unit(seed, 7);
            out.push(Grown {
                shape,
                at: Transform {
                    // Sunk a little into the steel.
                    translation: edge - side * 0.004 * size
                        + through * fan.clamp(-1.0, 1.0) * part.thick * 0.6,
                    rotation: turn,
                    scale: Vec3::new(long * stout, long, long * stout),
                },
                seed: unit(seed, 8),
            });
        }
    }
    out
}

/// `grown` as one mesh. The second coordinates: how thick the crystal is (m)
/// and its own number, 0 to 1.
fn join(shapes: &[Mesh; 6], grown: &[Grown]) -> Mesh {
    let (mut at, mut normals, mut uvs, mut own) = (vec![], vec![], vec![], vec![]);
    let mut indices: Vec<u32> = Vec::new();
    for one in grown {
        let mesh = &shapes[one.shape];
        let read = |attribute| {
            mesh.attribute(attribute)
                .and_then(|values| values.as_float3())
        };
        let (Some(points), Some(ways)) =
            (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL))
        else {
            continue;
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            continue;
        };
        let first = at.len() as u32;
        let matrix = one.at.to_matrix();
        let bent = matrix.inverse().transpose();
        at.extend(
            points
                .iter()
                .map(|p| matrix.transform_point3(Vec3::from(*p)).to_array()),
        );
        normals.extend(ways.iter().map(|n| {
            bent.transform_vector3(Vec3::from(*n))
                .normalize_or(Vec3::Y)
                .to_array()
        }));
        uvs.extend_from_slice(uv);
        own.extend(std::iter::repeat_n(
            [THICK[one.shape] * one.at.scale.x, one.seed],
            points.len(),
        ));
        match mesh.indices() {
            Some(list) => indices.extend(list.iter().map(|i| first + i as u32)),
            None => indices.extend(first..first + points.len() as u32),
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, own)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(length: f32) -> Part {
        let blade = Mesh::from(Cuboid::new(0.01, length, 0.04))
            .translated_by(Vec3::Y * (0.1 + length * 0.5));
        Part::measure([(&blade, Mat4::IDENTITY)]).unwrap()
    }

    fn crystals() -> Crystals {
        Crystals {
            lean: 0.5,
            light: 1.0,
            edge: 1.0,
            clusters: vec![Cluster {
                side: 1.0,
                at: 0.3,
                long: 0.12,
                count: 7,
                spread: 0.12,
            }],
        }
    }

    #[test]
    fn they_stand_on_the_edge_and_point_out_of_it() {
        for length in [0.3, 1.0] {
            let part = part(length);
            let grown = grow(&part, &crystals());
            assert_eq!(grown.len(), 7);
            for one in &grown {
                let foot = one.at.translation;
                assert!((foot.z - 0.02).abs() < 0.01, "{foot}");
                assert!(foot.y > 0.1 && foot.y < 0.1 + length, "{foot}");
                assert!((one.at.rotation * Vec3::Y).z > 0.3);
                assert!(one.shape < SHAPES.len());
            }
            // The great one is the longest.
            assert!(
                grown[1..]
                    .iter()
                    .all(|one| one.at.scale.y < grown[0].at.scale.y)
            );
            // They fan out to both faces of the blade: it is no flat row.
            let fan = |sign: f32| {
                grown
                    .iter()
                    .any(|one| (one.at.rotation * Vec3::Y).x * sign > 0.15)
            };
            assert!(fan(1.0) && fan(-1.0));
        }
    }

    #[test]
    fn they_become_one_mesh_with_every_triangle() {
        let one = Mesh::from(Cuboid::new(0.2, 1.0, 0.2));
        let shapes = std::array::from_fn(|_| one.clone());
        let mesh = join(&shapes, &grow(&part(0.3), &crystals()));
        assert_eq!(mesh.indices().unwrap().len(), 7 * 36);
        assert_eq!(mesh.count_vertices(), 7 * 24);
    }
}
