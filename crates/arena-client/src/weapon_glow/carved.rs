//! An infusion set into a weapon's own carving (the user's decision of
//! 2026-12-27): for a head that is no blade, as a hammer's or a staff's. The
//! weapon keeps its steel, and a map of its own says where the infusion lies
//! (`textures/infusions/carved-<weapon>.png`, scripts/weapons/carve_map.py):
//! R how deep a place is carved, G how far it is from the carving (1: 0.25 m
//! or more), B how far from the nearest crack (1: 12 mm).
//! A weapon has one when `[weapons.<name>] carved = true`, and an infusion a
//! `carved.wesl` when it can fill one; else the coat is drawn as on a blade.
use bevy::{
    image::{ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    mesh::VertexAttributeValues,
    prelude::*,
};

use super::{
    Part,
    blade::{OFF, Painted, Surface, SurfaceUniform},
};
use crate::spell_vfx::glows::{Carved, Coat, Glow};

/// The map of the weapon model at `path`.
pub(super) fn map(server: &AssetServer, path: &str) -> Handle<Image> {
    server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.is_srgb = false;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 8,
                ..default()
            });
        })
        .load(map_path(path))
}

pub(crate) fn map_path(model: &str) -> String {
    let name = model
        .trim_start_matches("weapons/")
        .trim_end_matches(".glb");
    format!("textures/infusions/carved-{name}.png")
}

/// The weapon's own `steel` with the infusion `kind` in it. The map is in the
/// slot of the light it gives, for WebGL2 allows no more textures; the shader
/// reads it as data.
pub(super) fn material(
    kind: u8,
    look: &Carved,
    steel: &StandardMaterial,
    map: Handle<Image>,
) -> Painted {
    Painted {
        base: StandardMaterial {
            emissive_texture: Some(map),
            emissive: LinearRgba::BLACK,
            ..steel.clone()
        },
        extension: surface(kind, look),
    }
}

/// What the shader reads of `look`.
pub(super) fn surface(kind: u8, look: &Carved) -> Surface {
    let numbers = SurfaceUniform::plain(
        Vec4::new(look.light, look.edge, look.relief, look.depth),
        Vec4::from(look.extra),
    );
    Surface::carved(kind, numbers)
}

/// The coat of `look` with what flies round a carved weapon as its cards.
pub(super) fn air(look: &Glow) -> Option<Coat> {
    let air = look.carved.as_ref()?.air?;
    Some(Coat {
        cards: air.cards,
        air: air.light,
        extra: air.extra,
        ..look.coat?
    })
}

/// `steel`, a mesh of `part` a hair larger, each corner knowing how far along
/// and across the part it is, and as its color where it is in the weapon's
/// space (m), and which kind of place it is carved in.
pub(super) fn mesh(steel: &Mesh, to_weapon: Mat4, part: &Part) -> Option<Mesh> {
    let at = steel
        .attribute(Mesh::ATTRIBUTE_POSITION)?
        .as_float3()?
        .to_vec();
    let normals = steel.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let off: Vec<[f32; 3]> = at
        .iter()
        .zip(normals)
        .map(|(p, n)| (Vec3::from(*p) + Vec3::from(*n) * OFF).to_array())
        .collect();
    // The shader's `Place::broad` is what this lacks of 1.
    // Below 0 it is covered from head to foot (`held` in carving.wesl).
    let whole = match (part.shape.whole, part.shape.broad) {
        (true, _) => -1.0,
        (false, true) => 0.0,
        (false, false) => 1.0,
    };
    let placed = at
        .iter()
        .map(|p| to_weapon.transform_point3(Vec3::from(*p)));
    let (on_part, here): (Vec<[f32; 2]>, Vec<[f32; 4]>) = placed
        .map(|p| ([part.along(p), part.side(p)], [p.x, p.y, p.z, whole]))
        .unzip();
    let mut mesh = steel.clone();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, off);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, on_part);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        VertexAttributeValues::Float32x4(here),
    );
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::registry::Registry;
    use crate::weapon_glow::coat::{CARVED, KINDS};

    #[test]
    fn a_carved_weapon_has_its_map_and_a_carved_infusion_its_shader() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let registry = Registry::embedded();
        assert!(registry.is_carved("weapons/sunwarden-hammer.glb"));
        assert!(!registry.is_carved("weapons/gladiator-greatsword.glb"));
        assert!(!registry.is_carved("weapons/moonlit-voidblade.glb"));
        for model in registry.carved_weapons() {
            let map = assets.join(map_path(&model));
            assert!(map.is_file(), "{}", map.display());
        }
        for glow in registry.glows() {
            let id = glow.id.trim_start_matches("glow-");
            assert!(KINDS.iter().any(|kind| kind.id == id));
            assert_eq!(
                glow.carved.is_some(),
                CARVED.iter().any(|(each, _)| *each == id),
                "{id}"
            );
        }
    }

    #[test]
    fn a_mesh_tells_the_shader_which_kind_of_place_it_is_carved_in() {
        let steel = Mesh::from(Cuboid::new(0.1, 0.4, 0.2));
        let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
        for (broad, whole, kind) in [(false, false, 1.0), (true, false, 0.0), (false, true, -1.0)] {
            let part = part.shaped(crate::spell_vfx::weapon_tint::GlowShape {
                broad,
                whole,
                ..default()
            });
            let made = mesh(&steel, Mat4::IDENTITY, &part).unwrap();
            let Some(VertexAttributeValues::Float32x4(here)) =
                made.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("no places");
            };
            assert!(here.iter().all(|here| here[3] == kind));
        }
    }

    #[test]
    fn the_steel_keeps_its_own_picture_and_each_corner_its_place() {
        let steel = Mesh::from(Cuboid::new(0.18, 0.35, 0.34)).translated_by(Vec3::Y * 0.4);
        let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
        let made = mesh(&steel, Mat4::IDENTITY, &part).unwrap();
        assert_eq!(
            format!("{:?}", made.attribute(Mesh::ATTRIBUTE_UV_0)),
            format!("{:?}", steel.attribute(Mesh::ATTRIBUTE_UV_0))
        );
        let Some(VertexAttributeValues::Float32x4(here)) = made.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no places");
        };
        let at = steel.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        for (here, at) in here.iter().zip(at.as_float3().unwrap()) {
            assert_eq!(here[..3], at[..]);
        }
    }
}
