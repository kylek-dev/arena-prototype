//! An infusion's coat (ADR 0200): the blade under a painted strip, painted
//! sheets that stand on its edges and, for two of them, cards round it
//! ([`super::air`]: bolts, moons). The air of all the others is no part of the
//! coat but particles (`shed`). The meshes are the same for all; each infusion
//! has its own shaders in `weapon_glow/<infusion>/` and its own paintings,
//! `textures/infusions/<infusion>-{color,data,fringe}.png` (`-air.png` for
//! cards), which load when somebody first wears it. A liquid has ropes round
//! it as well ([`super::coil`]), with a shader of their own.
use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    prelude::*,
    shader::Shader,
};

use super::{air::Air, blade::Painted, coil::Liquid, fringe::Fringe};
use crate::spell_vfx::glows::Coat;

/// One shader of an infusion: where the engine reads it, and its text.
pub(crate) struct Text {
    pub embedded: &'static str,
    pub built: &'static str,
}

/// An infusion's name (its glow's without `glow-`) and its shaders: for the
/// blade and the sheets on its edges.
pub(crate) struct Kind {
    pub id: &'static str,
    pub texts: [Text; 2],
}

macro_rules! kinds {
    ($($id:literal)*) => {
        pub(crate) const KINDS: &[Kind] = &[$(Kind {
            id: $id,
            texts: [
                kinds!(@text $id, "/blade.wesl"),
                kinds!(@text $id, "/fringe.wesl"),
            ],
        }),*];

        fn embed(app: &mut App) {
            $(
                bevy::asset::embedded_asset!(app, concat!($id, "/blade.wesl"));
                bevy::asset::embedded_asset!(app, concat!($id, "/fringe.wesl"));
            )*
        }
    };
    (@text $id:literal, $file:literal) => {
        Text {
            embedded: concat!("embedded://arena_client/weapon_glow/", $id, $file),
            built: include_str!(concat!($id, $file)),
        }
    };
}

kinds!(
    "adders-weep" "ashen-shroud" "cinder-fissure" "crimson-oath" "ember-temper" "geodeheart"
    "hoarfrost-creep" "hollow-star" "levin-edge" "pale-procession" "rime-whisper" "scrivened-steel"
    "starless-maw" "thunder-vein" "vigil-dawn" "wandering-moons" "whetstone-gleam"
);

macro_rules! some {
    ($(#[$doc:meta])* $all:ident, $embed:ident, $file:literal: $($id:literal)*) => {
        $(#[$doc])*
        pub(crate) const $all: &[(&str, Text)] = &[$(($id, kinds!(@text $id, $file))),*];

        fn $embed(app: &mut App) {
            $(bevy::asset::embedded_asset!(app, concat!($id, $file));)*
        }
    };
}

some!(
    /// The shaders of those that have ropes of liquid, by infusion.
    COILS, embed_coils, "/coil.wesl": "adders-weep" "crimson-oath"
);
some!(
    /// The shaders of those that may have cards ([`super::air`]), by infusion.
    /// (Hoarfrost Creep's draws none today: its coat has no `cards`.)
    AIRS, embed_airs, "/air.wesl": "hoarfrost-creep" "levin-edge" "thunder-vein" "wandering-moons"
);

some!(
    /// The shaders of those that can be set into a weapon's carving
    /// ([`super::carved`]), by infusion.
    CARVED, embed_carved, "/carved.wesl":
    "adders-weep" "ashen-shroud" "cinder-fissure" "crimson-oath" "ember-temper" "geodeheart"
    "hoarfrost-creep" "hollow-star" "levin-edge" "pale-procession" "rime-whisper" "scrivened-steel"
    "starless-maw" "thunder-vein" "vigil-dawn" "wandering-moons" "whetstone-gleam"
);

/// The infusion of the glow `id`, among [`KINDS`].
pub(crate) fn kind(id: &str) -> Option<u8> {
    let id = id.strip_prefix("glow-")?;
    KINDS.iter().position(|kind| kind.id == id).map(|k| k as u8)
}

/// The shaders, for the pipelines: a material names its infusion in its key.
static SHADERS: OnceLock<Vec<[Option<Handle<Shader>>; 5]>> = OnceLock::new();

/// Which of an infusion's shaders.
#[derive(Clone, Copy)]
pub(super) enum Of {
    Blade,
    Fringe,
    Air,
    Coil,
    Carved,
}

/// How many cards `coat` has of the infusion `kind`: none without a shader to
/// set them out.
pub(super) fn cards(kind: u8, coat: &Coat) -> u16 {
    let id = KINDS[usize::from(kind)].id;
    if AIRS.iter().any(|(each, _)| *each == id) {
        // A plasma's box has six sides, and an arc 23 pieces (its `air.wesl`).
        coat.plasma.map_or(u16::from(coat.cards), |plasma| {
            6 + 23 * u16::from(plasma.arcs)
        })
    } else {
        0
    }
}

pub(super) fn shader(kind: u8, of: Of) -> Option<Handle<Shader>> {
    SHADERS.get()?.get(usize::from(kind))?[of as usize].clone()
}

pub(super) fn plugin(app: &mut App) {
    embed(app);
    embed_coils(app);
    embed_airs(app);
    embed_carved(app);
    bevy::shader::load_shader_library!(app, "light.wesl");
    bevy::shader::load_shader_library!(app, "carving.wesl");
    app.add_plugins((
        MaterialPlugin::<Painted>::default(),
        MaterialPlugin::<Fringe>::default(),
        MaterialPlugin::<Air>::default(),
        MaterialPlugin::<Liquid>::default(),
    ))
    .add_plugins((
        crate::sharpen::follow_extended::<StandardMaterial, super::blade::Surface>,
        crate::sharpen::follow_extended::<StandardMaterial, super::coil::Flow>,
        crate::sharpen::follow::<Fringe>,
        crate::sharpen::follow::<Air>,
    ))
    .init_resource::<Paint>()
    .add_systems(Startup, load_shaders);
    // Code taken while the game runs (ADR 0216) comes with statics of its
    // own, empty again.
    #[cfg(feature = "live-code")]
    app.add_systems(First, load_shaders);
}

fn load_shaders(server: Option<Res<AssetServer>>) {
    if let Some(server) = server {
        SHADERS.get_or_init(|| {
            KINDS
                .iter()
                .map(|kind| {
                    let [blade, fringe] = [0, 1].map(|k| Some(server.load(kind.texts[k].embedded)));
                    let [air, coil, carved] = [AIRS, COILS, CARVED].map(|all| {
                        let own = all.iter().find(|(id, _)| *id == kind.id);
                        own.map(|(_, text)| server.load(text.embedded))
                    });
                    [blade, fringe, air, coil, carved]
                })
                .collect()
        });
    }
}

/// An infusion's paintings.
#[derive(Clone, Default)]
pub(super) struct Art {
    pub color: Handle<Image>,
    pub data: Handle<Image>,
    pub fringe: Handle<Image>,
    pub air: Handle<Image>,
}

/// The paintings asked for so far.
#[derive(Resource, Default)]
pub(crate) struct Paint(HashMap<u8, Art>);

impl Paint {
    /// Those of `kind`; asks for what `coat` needs of them. Until they are
    /// there nothing of the coat is drawn, and the blade is bare.
    pub(super) fn of(&mut self, kind: u8, coat: &Coat, server: &AssetServer) -> Art {
        let art = self.0.entry(kind).or_default();
        let id = KINDS[usize::from(kind)].id;
        let default = Handle::default();
        // (The painting's part, colour rather than data, whether across it
        // goes round, whether down it does.)
        for (handle, part, srgb, across, down, wanted) in [
            (&mut art.color, "color", true, false, true, true),
            (&mut art.data, "data", false, false, true, true),
            (
                &mut art.fringe,
                "fringe",
                true,
                true,
                false,
                coat.fringe > 0.0,
            ),
            (
                &mut art.air,
                "air",
                // (A plasma's is numbers that go round both ways.)
                coat.plasma.is_none(),
                coat.plasma.is_some(),
                coat.plasma.is_some(),
                cards(kind, coat) > 0,
            ),
        ] {
            if wanted && *handle == default {
                *handle = load(server, id, part, srgb, across, down);
            }
        }
        art.clone()
    }
}

fn load(
    server: &AssetServer,
    id: &str,
    part: &str,
    srgb: bool,
    across: bool,
    down: bool,
) -> Handle<Image> {
    let mode = |round: bool| {
        if round {
            ImageAddressMode::Repeat
        } else {
            ImageAddressMode::ClampToEdge
        }
    };
    server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = srgb;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: mode(across),
                address_mode_v: mode(down),
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 8,
                ..default()
            });
        })
        .load(format!("textures/infusions/{id}-{part}.png"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::registry::Registry;

    #[test]
    fn every_infusion_has_shaders_and_a_coat_its_paintings() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let glows = Registry::embedded().glows();
        assert_eq!(glows.len(), KINDS.len());
        for glow in glows {
            let kind = &KINDS[usize::from(kind(&glow.id).unwrap())];
            let Some(coat) = &glow.coat else { continue };
            assert!(coat.coil.is_none() || COILS.iter().any(|(id, _)| *id == kind.id));
            assert!(
                (coat.cards == 0 && coat.plasma.is_none())
                    || AIRS.iter().any(|(id, _)| *id == kind.id)
            );
            for (part, wanted) in [
                ("color", true),
                ("data", true),
                ("fringe", coat.fringe > 0.0),
                ("air", coat.cards > 0 || coat.plasma.is_some()),
            ] {
                let path = assets.join(format!("textures/infusions/{}-{part}.png", kind.id));
                assert!(!wanted || path.is_file(), "{}", path.display());
            }
        }
    }
}
