//! An infusion's coat (ADR 0200): the blade under a painted strip, painted
//! sheets that stand on its edges and, for two of them, cards round it
//! ([`super::air`]: bolts, moons). The air of all the others is no part of the
//! coat but particles (`shed`). The three meshes are the same for all; each infusion has its own three shaders in
//! `weapon_glow/<infusion>/` and its own paintings,
//! `textures/infusions/<infusion>-{color,data,fringe,air}.png`, which load
//! when somebody first wears it. A liquid has ropes round it as well
//! ([`super::coil`]), with a shader of their own.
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
/// blade, the sheets on its edges and the cards in the air.
pub(crate) struct Kind {
    pub id: &'static str,
    pub texts: [Text; 3],
}

macro_rules! kinds {
    ($($id:literal)*) => {
        pub(crate) const KINDS: &[Kind] = &[$(Kind {
            id: $id,
            texts: [
                kinds!(@text $id, "/blade.wesl"),
                kinds!(@text $id, "/fringe.wesl"),
                kinds!(@text $id, "/air.wesl"),
            ],
        }),*];

        fn embed(app: &mut App) {
            $(
                bevy::asset::embedded_asset!(app, concat!($id, "/blade.wesl"));
                bevy::asset::embedded_asset!(app, concat!($id, "/fringe.wesl"));
                bevy::asset::embedded_asset!(app, concat!($id, "/air.wesl"));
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
    "hoarfrost-creep" "hollow-star" "pale-procession" "rime-whisper" "scrivened-steel"
    "starless-maw" "thunder-vein" "vigil-dawn" "wandering-moons" "whetstone-gleam"
);

macro_rules! coils {
    ($($id:literal)*) => {
        /// The shaders of those that have ropes of liquid, by infusion.
        pub(crate) const COILS: &[(&str, Text)] = &[$(($id, kinds!(@text $id, "/coil.wesl"))),*];

        fn embed_coils(app: &mut App) {
            $(bevy::asset::embedded_asset!(app, concat!($id, "/coil.wesl"));)*
        }
    };
}

coils!("adders-weep" "crimson-oath");

/// The infusion of the glow `id`, among [`KINDS`].
pub(crate) fn kind(id: &str) -> Option<u8> {
    let id = id.strip_prefix("glow-")?;
    KINDS.iter().position(|kind| kind.id == id).map(|k| k as u8)
}

/// The shaders, for the pipelines: a material names its infusion in its key.
static SHADERS: OnceLock<Vec<[Option<Handle<Shader>>; 4]>> = OnceLock::new();

/// Which of an infusion's shaders.
#[derive(Clone, Copy)]
pub(super) enum Of {
    Blade,
    Fringe,
    Air,
    Coil,
}

pub(super) fn shader(kind: u8, of: Of) -> Option<Handle<Shader>> {
    SHADERS.get()?.get(usize::from(kind))?[of as usize].clone()
}

pub(super) fn plugin(app: &mut App) {
    embed(app);
    embed_coils(app);
    bevy::shader::load_shader_library!(app, "light.wesl");
    app.add_plugins((
        MaterialPlugin::<Painted>::default(),
        MaterialPlugin::<Fringe>::default(),
        MaterialPlugin::<Air>::default(),
        MaterialPlugin::<Liquid>::default(),
    ))
    .init_resource::<Paint>()
    .add_systems(Startup, load_shaders);
}

fn load_shaders(server: Option<Res<AssetServer>>) {
    if let Some(server) = server {
        SHADERS.get_or_init(|| {
            KINDS
                .iter()
                .map(|kind| {
                    let [blade, fringe, air] =
                        [0, 1, 2].map(|k| Some(server.load(kind.texts[k].embedded)));
                    let coil = COILS.iter().find(|(id, _)| *id == kind.id);
                    let coil = coil.map(|(_, text)| server.load(text.embedded));
                    [blade, fringe, air, coil]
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
            (&mut art.air, "air", true, false, false, coat.cards > 0),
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
            for (part, wanted) in [
                ("color", true),
                ("data", true),
                ("fringe", coat.fringe > 0.0),
                ("air", coat.cards > 0),
            ] {
                let path = assets.join(format!("textures/infusions/{}-{part}.png", kind.id));
                assert!(!wanted || path.is_file(), "{}", path.display());
            }
        }
    }
}
