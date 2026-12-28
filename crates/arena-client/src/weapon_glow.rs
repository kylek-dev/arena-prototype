//! Weapon glows (ADR 0150): a cosmetic light on a held weapon's blade, an
//! enchantment a player owns and wears, chosen per hand.
//!
//! Where it glows is the weapon model's own say: every weapon marks the
//! part that glows (the whole blade, a staff's head) as mesh nodes named
//! `Glow` or `Glow.<name>` (scripts/weapons/mark_glow.py, the user's
//! decision of 2026-12-21). Nothing here works out where a blade is; a
//! model with no such part shows no glow, and says so once.
//!
//! The weapon itself is never touched. How an infusion looks is its `coat`
//! ([`coat`], ADR 0200), and all sixteen have one: a painted blade, sheets on
//! its edges, ropes for a liquid. The body of air round it is what the blade
//! sheds (below, [`shed`]): particles let go into the world, so they are whole
//! from every side and stay behind a swing. Only small things with a fixed
//! place at the blade, Thunder Vein's bolts and Wandering Moons' moons, are
//! cards of a shader ([`air`]).
//!
//! Without a coat a glow is drawn the old way, which no infusion uses now.
//! Each mesh of its glowing part gets a twin, a child drawing a copy of that
//! mesh in a [`GlowMaterial`] (`weapon_glow.wesl`): the shell, the blade
//! turned to the infusion's own rough matter, with light breaking out of it (ADR 0196). The weapon gets
//! one aura: a quad that turns to the camera, the soft light in the air
//! round the part, which has nothing of the blade's outline (ADR 0180; a
//! glow whose `halo` is 0 has none). More than light may stand there
//! (the glow's `air.form`): clots and ropes of blood, forked bolts,
//! ice, a hole. The first three wear a skin, drawn from textures of their own
//! ([`Glows::art`]) over the steel and out past its edge.
//! The copy is made once per model; its vertices carry where on the part
//! they are, measured along the part's own longest extent, so one material
//! fits every weapon. While its hand strikes (`Controller::strikes`; a run
//! never does) and the tip is fast enough, a swing leaves a brief torn trail,
//! drawn by the effects' ribbons like a swing's wake (ADR 0144), in the
//! glow's colours, sized by the part. One draw a glowing mesh and one a weapon, one shared
//! effects mesh, and nothing allocated in steady play.
//!
//! Players call them infusions (the code keeps "glow"). Beyond the shell
//! and aura a glow may throw a light (a spot light without shadows at the
//! part, in its colour, away from its bearer and on the floor), shed particles
//! along the part's line (as `fog`, the infusion's whole body of air), hold
//! pieces on its edges (crystals), keep orbs or broken lumps circling it and
//! now and then strike the ground from its tip: all of it the effects' own
//! particles, sprites, meshes and ribbons, run from the part as measured, all of it data (`[glows.<id>]`).
//!
//! Which glow a fighter wears comes with its look (`appearance::Spec`); the
//! player's own may be tried on with `?glow=<id>[,<id>]` on the page or
//! `--glow` in the VFX lab ([`Trying`]). A unit in shadow (the Veil, a
//! mirror) or hidden shows none. Presentation only: no combat rules.
mod air;
mod blade;
mod carved;
pub(crate) mod coat;
mod coil;
mod dress;
mod fringe;
mod motion;
mod part;
mod slime;
#[cfg(test)]
mod tests;

use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Face, ShaderType},
    shader::ShaderRef,
};

use crate::spell_vfx::glows::Glow;
pub(crate) use dress::{Glows, dress};
use dress::{Grown, vivid};
pub(crate) use motion::{GlowWake, Trail, follow, shed};
use motion::{Lag, gutter, unit};
pub(crate) use part::Part;
/// The name of a weapon model's glowing part, or the start of it
/// (`Glow.001`, `Glow.Dawn swept blade`).
pub(crate) const GLOW: &str = "Glow";
/// Glowing weapons drawn in one frame (every fighter's two hands); the
/// effects' wakes hold a few trail emitters each.
pub(crate) const TRAILS: usize = 24;

/// The glows the player tries on: by hand (right, left), from the page's
/// `?glow=` or the VFX lab's `--glow`. They win over the look's own.
#[derive(Resource, Default, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trying(pub [Option<String>; 2]);

impl Trying {
    /// `id` on both hands, or `right,left`.
    pub(crate) fn parse(text: &str) -> Self {
        let mut ids = text
            .split(',')
            .map(str::trim)
            .map(|id| (!id.is_empty()).then(|| id.to_owned()));
        let right = ids.next().flatten();
        let left = match ids.next() {
            Some(left) => left,
            None => right.clone(),
        };
        Self([right, left])
    }
}

/// How a [`GlowMaterial`] shines (`weapon_glow.wesl`'s `Glow`); colours
/// linear.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct GlowUniform {
    core: Vec4,
    glow: Vec4,
    light: Vec4,
    moves: Vec4,
    mode: Vec4,
    more: Vec4,
    accent: Vec4,
    outer: Vec4,
    room: Vec4,
    place: Vec4,
}

/// Which of a glow's draws a [`GlowMaterial`] is, as the shader numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Draw {
    Shell,
    Aura,
}

impl GlowUniform {
    fn of(glow: &Glow, draw: Draw) -> Self {
        let [core, light, accent] = glow.colors;
        Self {
            core: core.extend(glow.edge),
            glow: vivid(light, 1.5).extend(glow.body),
            light: Vec4::new(glow.rim, glow.halo, glow.halo_width, glow.cover),
            moves: Vec4::new(glow.pulse[0], glow.pulse[1], glow.flow, glow.torn),
            mode: Vec4::new(
                f32::from(draw as u8),
                glow.pattern.id(),
                glow.pattern_scale,
                glow.pattern_speed,
            ),
            more: Vec4::new(glow.dark, glow.grime, glow.drift, glow.heart),
            accent: accent.extend(glow.rag),
            outer: vivid(glow.outer, 1.5).extend(glow.veil),
            room: Vec4::from_array(glow.air.room()),
            place: Vec4::from_array(glow.air.place()),
        }
    }
}

/// One glow's shell or aura.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct GlowMaterial {
    #[uniform(0)]
    look: GlowUniform,
    /// Its skin and what else it is made of ([`Glows::art`]), where it has
    /// them.
    #[texture(1)]
    #[sampler(2)]
    skin: Option<Handle<Image>>,
    #[texture(3)]
    #[sampler(4)]
    parts: Option<Handle<Image>>,
}

/// The aura's own: the way across its blade and half its thickness, and
/// where either edge is at each of [`STATIONS`] along it (m).
const ATTRIBUTE_ACROSS: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowAcross", 0x61_0e_01, VertexFormat::Float32x4);
const ATTRIBUTE_LOW: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowLow", 0x61_0e_02, VertexFormat::Float32x4);
const ATTRIBUTE_HIGH: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowHigh", 0x61_0e_03, VertexFormat::Float32x4);

const SHADER: &str = "embedded://arena_client/weapon_glow.wesl";

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// Light that adds, covering a little of what is behind it.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// The blade over its own aura, though both are as far away.
    fn depth_bias(&self) -> f32 {
        if self.look.mode.x == 0.0 { 0.1 } else { -0.1 }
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
        let mut attributes = vec![
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
        ];
        if layout.0.contains(ATTRIBUTE_ACROSS) {
            attributes.extend([
                ATTRIBUTE_ACROSS.at_shader_location(4),
                ATTRIBUTE_LOW.at_shader_location(5),
                ATTRIBUTE_HIGH.at_shader_location(6),
            ]);
            descriptor.vertex.shader_defs.push("AURA".into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push("AURA".into());
            }
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&attributes)?];
        // Only its near side: the far one would double it.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

pub(crate) struct WeaponGlowPlugin;

impl Plugin for WeaponGlowPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "weapon_glow.wesl");
        app.add_plugins(MaterialPlugin::<GlowMaterial>::default())
            .add_plugins(coat::plugin)
            .init_resource::<Trying>()
            .init_resource::<Glows>()
            .add_systems(Startup, (ask, fetch));
    }
}

/// The glows the page (or the environment, natively) asks to try on.
fn ask(mut trying: ResMut<Trying>) {
    if let Some(text) = crate::platform::glow_request() {
        *trying = Trying::parse(&text);
    }
}

/// The textures infusions are made of (`scripts/vfx/pack_infusions.py`).
const ART: [&str; 5] = [
    "textures/infusions/blood-data.png",
    "textures/infusions/drops-data.png",
    "textures/infusions/storm-data.png",
    "textures/infusions/bolts-data.png",
    "textures/infusions/ice-data.png",
];

/// Asks for them with the rest of the game's textures, so an infusion met
/// later is there at once. Linear data; a skin runs on along the blade.
fn fetch(server: Option<Res<AssetServer>>, mut glows: ResMut<Glows>) {
    let Some(server) = server else {
        return;
    };
    glows.art = ART.map(|path| {
        server
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
                settings.is_srgb = false;
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::ClampToEdge,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    ..default()
                });
            })
            .load(path)
    });
}

/// On a held weapon that wears a glow: which, its twins, and its trail.
#[derive(Component, Debug)]
pub(crate) struct Glowing {
    glow: u16,
    /// Its glowing part as measured in the weapon's space, once dressed
    /// (none for a model that marks no part), and the seed its twins
    /// breathe by.
    part: Option<Part>,
    seed: u32,
    twins: Vec<Entity>,
    /// Its light, if its glow throws one.
    light: Option<Entity>,
    dressed: bool,
    /// What its coat was made from when it was dressed ([`grown`]).
    grown: Option<Grown>,
    trail: Trail,
    /// Its aura, if it has one, and how far its matter lags behind it.
    aura: Option<Entity>,
    lag: Lag,
}

/// The glow of a weapon that is nobody's, whatever its fighter wears: the
/// infusion lab's (ADR 0206).
#[derive(Component)]
pub(crate) struct OwnGlow(pub Option<String>);

/// A twin drawing a mesh of a weapon's glowing part, or the aura round it,
/// in a [`GlowMaterial`].
#[derive(Component)]
pub(crate) struct GlowTwin;

/// A glowing weapon's light, at its part and without shadows: a wide cone
/// turned away from its bearer ([`lamp_way`]).
#[derive(Component)]
pub(crate) struct GlowLamp;

/// What a glowing blade draws beside the weapon: its twins and its light.
type Drawn = Or<(With<GlowTwin>, With<GlowLamp>)>;
