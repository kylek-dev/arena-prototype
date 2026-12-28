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
mod fringe;
mod slime;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use arena_sim::classes::Class;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    light::{NotShadowCaster, NotShadowReceiver, SpotLight},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{
        Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
        VertexFormat,
    },
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Face, ShaderType},
    shader::ShaderRef,
};

use crate::{
    FighterVisual, Practice,
    appearance::Desired,
    character_animation::Controller,
    held_weapon::{Hand, HeldWeapon},
    spell_vfx::{
        blades::LONGEST,
        fx::{Ctx, Edge, Fx, LUMENS, Run, hash},
        glows::{AirForm, Carved, Coat, Glow, MAX_ORBS, MAX_STUDS, REFERENCE_LENGTH},
        registry::Registry,
        weapon_tint::GlowShape,
    },
};

/// Edges a trail keeps, and the least time between two (s), as a swing's.
const EDGES: usize = 24;
const APART: f32 = 1.0 / 90.0;
/// The length (m) of the blade a trail's `speed` is written for.
const DAGGER: f32 = 0.3;
/// How many times more a blade sheds while it swings.
const SWUNG: f32 = 6.0;
/// And how many times more fog, which is to be one smear along its way.
const SMEARED: f32 = 3.5;
/// How fast (m/s) a blade is carried at a run, when well over half as much
/// fog again comes off it.
const CARRIED: f32 = 6.0;
/// The name of a weapon model's glowing part, or the start of it
/// (`Glow.001`, `Glow.Dawn swept blade`).
pub(crate) const GLOW: &str = "Glow";
/// Bands up the blade the cutting edge is measured in.
const BANDS: usize = 32;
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

/// `c`, a linear colour, deeper: its lesser channels pulled down against its
/// greatest, by the power `by` (1: as it is). Light needs more saturation
/// than paint: the scene has no tone mapping, so where it adds up it whitens.
fn vivid(c: Vec3, by: f32) -> Vec3 {
    let most = c.max_element().max(1e-4);
    (c / most).powf(by) * most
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
/// Where along a blade its aura knows its edges (`weapon_glow.wesl` too).
const STATIONS: [f32; 4] = [0.04, 0.34, 0.66, 0.9];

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

/// The glow materials and meshes made so far: each glow's shell and aura
/// (made again when a reloaded file changes them), each model's glowing
/// part as measured and each of its meshes made ready to glow, and the
/// models found without one.
#[derive(Resource, Default)]
pub(crate) struct Glows {
    materials: HashMap<(u16, Draw), (GlowUniform, Handle<GlowMaterial>)>,
    /// [`ART`], in its order.
    art: [Handle<Image>; 5],
    parts: HashMap<String, Part>,
    blades: HashMap<(String, AssetId<Mesh>), Handle<Mesh>>,
    auras: HashMap<String, Handle<Mesh>>,
    /// The blades again, laid out for a coat, with its sheets and cards: of
    /// each weapon's meshes, by the coat's numbers they are made from. And
    /// the coats' materials by glow.
    coated: HashMap<(String, AssetId<Mesh>, Grown), CoatMeshes>,
    coats: HashMap<u16, (Coat, CoatMaterials)>,
    /// Those set into a weapon's carving, by glow and weapon model, and the
    /// weapon's meshes made ready for them.
    carved: HashMap<(u16, String), (Carved, Handle<blade::Painted>)>,
    carvings: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    /// The cards round such a weapon, by glow; laid out by weapon model and
    /// how many cards they are.
    flying: HashMap<u16, (Coat, Handle<air::Air>)>,
    flown: HashMap<(String, u16), Handle<Mesh>>,
    unmarked: HashSet<String>,
}

impl Glows {
    fn material(
        &mut self,
        index: u16,
        glow: &Glow,
        draw: Draw,
        made: &mut Assets<GlowMaterial>,
    ) -> Handle<GlowMaterial> {
        let look = GlowUniform::of(glow, draw);
        let art = |k: usize| Some(self.art[k].clone());
        let (skin, parts) = match glow.air.form {
            AirForm::Haze | AirForm::Maw => (None, None),
            AirForm::Clots => (art(0), art(1)),
            AirForm::Arcs => (art(2), art(3)),
            AirForm::Shards => (art(4), None),
        };
        match self.materials.get(&(index, draw)) {
            Some((was, handle)) if *was == look => handle.clone(),
            Some((_, handle)) => {
                if let Some(mut material) = made.get_mut(handle) {
                    *material = GlowMaterial { look, skin, parts };
                }
                let handle = handle.clone();
                self.materials.insert((index, draw), (look, handle.clone()));
                handle
            }
            None => {
                let handle = made.add(GlowMaterial { look, skin, parts });
                self.materials.insert((index, draw), (look, handle.clone()));
                handle
            }
        }
    }

    /// The materials of the coat of the glow `index`, as its numbers are now.
    fn coat(
        &mut self,
        index: u16,
        coat: &Coat,
        art: impl FnOnce() -> (u8, coat::Art),
        made: &mut CoatAssets,
    ) -> CoatMaterials {
        if let Some((was, materials)) = self.coats.get(&index)
            && was == coat
        {
            return materials.clone();
        }
        let (kind, art) = art();
        let surface = blade::material(kind, coat, &art);
        let fringe = fringe::Fringe::of(kind, coat, &art);
        let air = air::Air::of(kind, coat, &art);
        let liquid = coil::material(kind, coat);
        let materials = match self.coats.remove(&index) {
            Some((_, materials)) => {
                if let Some(mut material) = made.surfaces.get_mut(&materials.0) {
                    *material = surface;
                }
                if let Some(mut material) = made.fringes.get_mut(&materials.1) {
                    *material = fringe;
                }
                if let Some(mut material) = made.airs.get_mut(&materials.2) {
                    *material = air;
                }
                if let Some(mut material) = made.liquids.get_mut(&materials.3) {
                    *material = liquid;
                }
                materials
            }
            None => (
                made.surfaces.add(surface),
                made.fringes.add(fringe),
                made.airs.add(air),
                made.liquids.add(liquid),
            ),
        };
        self.coats.insert(index, (*coat, materials.clone()));
        materials
    }
}

/// `mesh`'s corners in the weapon's space, and its triangles.
fn on_weapon(mesh: &Mesh, to_weapon: Mat4) -> Option<(Vec<Vec3>, Vec<u32>)> {
    let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let at = at
        .iter()
        .map(|p| to_weapon.transform_point3(Vec3::from(*p)));
    let corners = mesh.indices()?.iter().map(|k| k as u32);
    Some((at.collect(), corners.collect()))
}

/// The meshes of a coat: the blade's, and its sheets', cards' and ropes' if
/// any.
type CoatMeshes = (Handle<Mesh>, [Option<Handle<Mesh>>; 3]);
/// Their materials.
type CoatMaterials = (
    Handle<blade::Painted>,
    Handle<fringe::Fringe>,
    Handle<air::Air>,
    Handle<coil::Liquid>,
);

/// Where coats' materials and paintings are kept; without a renderer there
/// are none.
#[derive(SystemParam)]
pub(crate) struct Coats<'w> {
    paint: Option<ResMut<'w, coat::Paint>>,
    server: Option<Res<'w, AssetServer>>,
    surfaces: Option<ResMut<'w, Assets<blade::Painted>>>,
    fringes: Option<ResMut<'w, Assets<fringe::Fringe>>>,
    airs: Option<ResMut<'w, Assets<air::Air>>>,
    liquids: Option<ResMut<'w, Assets<coil::Liquid>>>,
    steels: Option<Res<'w, Assets<StandardMaterial>>>,
}

struct CoatAssets<'a> {
    surfaces: &'a mut Assets<blade::Painted>,
    fringes: &'a mut Assets<fringe::Fringe>,
    airs: &'a mut Assets<air::Air>,
    liquids: &'a mut Assets<coil::Liquid>,
}

impl Coats<'_> {
    /// The materials of `look`'s coat, if it has one and they can be made.
    fn of(&mut self, glows: &mut Glows, index: u16, look: &Glow) -> Option<(Coat, CoatMaterials)> {
        let coat = look.coat?;
        let (paint, server) = (self.paint.as_mut()?, self.server.as_ref()?);
        let kind = coat::kind(&look.id)?;
        let mut made = CoatAssets {
            surfaces: self.surfaces.as_mut()?,
            fringes: self.fringes.as_mut()?,
            airs: self.airs.as_mut()?,
            liquids: self.liquids.as_mut()?,
        };
        let art = || (kind, paint.of(kind, &coat, server));
        Some((coat, glows.coat(index, &coat, art, &mut made)))
    }

    /// The material of `look` set into the carving of the weapon `model` of
    /// this `steel`, if both can. As its numbers are now; the steel is only
    /// needed the first time.
    fn carved(
        &mut self,
        glows: &mut Glows,
        (index, look): (u16, &Glow),
        model: &str,
        steel: Option<&Handle<StandardMaterial>>,
    ) -> Option<Handle<blade::Painted>> {
        let carved = look.carved.as_ref()?;
        if !Registry::embedded().is_carved(model) {
            return None;
        }
        let key = (index, model.to_owned());
        let surfaces = self.surfaces.as_mut()?;
        if let Some((was, handle)) = glows.carved.get_mut(&key) {
            if was != carved
                && let Some(mut material) = surfaces.get_mut(&*handle)
            {
                material.extension = carved::surface(coat::kind(&look.id)?, carved);
                *was = carved.clone();
            }
            return Some(handle.clone());
        }
        let steel = self.steels.as_ref()?.get(steel?)?;
        let map = carved::map(self.server.as_ref()?, model);
        let handle = surfaces.add(carved::material(coat::kind(&look.id)?, carved, steel, map));
        glows.carved.insert(key, (carved.clone(), handle.clone()));
        Some(handle)
    }

    /// The cards that `look` has round a carved weapon, as its numbers are
    /// now: how many cards, and their material.
    fn flying(
        &mut self,
        glows: &mut Glows,
        (index, look): (u16, &Glow),
    ) -> Option<(u16, Handle<air::Air>)> {
        let coat = carved::air(look)?;
        let kind = coat::kind(&look.id)?;
        let count = coat::cards(kind, &coat);
        if count == 0 {
            return None;
        }
        let airs = self.airs.as_mut()?;
        if let Some((was, handle)) = glows.flying.get_mut(&index) {
            if *was != coat
                && let Some(mut material) = airs.get_mut(&*handle)
            {
                material.numbers(kind, &coat);
                *was = coat;
            }
            return Some((count, handle.clone()));
        }
        let art = self.paint.as_mut()?.of(kind, &coat, self.server.as_ref()?);
        let handle = airs.add(air::Air::of(kind, &coat, &art));
        glows.flying.insert(index, (coat, handle.clone()));
        Some((count, handle))
    }
}

/// What a coat's meshes depend on.
type Grown = [u32; 19];

fn bits(coat: &Coat) -> Grown {
    let coil = coat.coil.map_or([0.0; 11], |coil| {
        std::array::from_fn(|k| coil.numbers()[k].1)
    });
    let [a, b, c, d, e, f, g, h, i, j, k] = coil;
    [
        f32::from(u8::from(coat.fringe > 0.0)),
        coat.reach,
        coat.tall,
        coat.long,
        coat.open,
        coat.from,
        f32::from(coat.cards) + coat.plasma.map_or(0.0, |plasma| f32::from(plasma.arcs)),
        a,
        b,
        c,
        d,
        e,
        f,
        g,
        h,
        i,
        j,
        k,
        0.0,
    ]
    .map(f32::to_bits)
}

/// [`bits`] of a glow with a coat, and how many cards round a
/// carving: with others, its weapon is dressed anew.
fn grown(look: &Glow) -> Option<Grown> {
    let mut bits = bits(look.coat.as_ref()?);
    let air = look.carved.as_ref().and_then(|carved| carved.air);
    bits[18] = air.map_or(0, |air| u32::from(air.cards));
    Some(bits)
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

/// The glow `actor` wears in `side`'s hand: the one tried on (the player's
/// own) or its look's, by index into the registry's glows.
fn wanted(
    registry: &Registry,
    trying: &Trying,
    desired: &Desired,
    practice: &Practice,
    actor: usize,
    side: Hand,
) -> Option<u16> {
    let off = side == Hand::Left;
    let tried = (actor == 0)
        .then(|| trying.0[usize::from(off)].as_deref())
        .flatten();
    let class = practice
        .arena
        .fighters()
        .get(actor)
        .map_or(Class::DEFAULT, |fighter| fighter.class);
    let worn = desired
        .spec_for(actor)
        .and_then(|spec| spec.glow(class, off));
    registry.glow_named(tried.or(worn)?)
}

/// Gives each held weapon the glow its fighter wears: twins on the meshes
/// of its `Glow` part once its model has spawned, none when it wears none
/// or its model marks no part.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn dress(
    mut commands: Commands,
    trying: Res<Trying>,
    desired: Res<Desired>,
    practice: Res<Practice>,
    mut glows: ResMut<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: ResMut<Assets<GlowMaterial>>,
    mut coats: Coats,
    mut weapons: Query<(Entity, &HeldWeapon, Option<&mut Glowing>, Option<&OwnGlow>)>,
    children: Query<&Children>,
    parts: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    placed: Query<(&Transform, Option<&ChildOf>)>,
    names: Query<&Name>,
) {
    let registry = Registry::embedded();
    for (entity, weapon, glowing, own) in &mut weapons {
        let worn = || {
            let (actor, side) = (weapon.actor(), weapon.side());
            wanted(registry, &trying, &desired, &practice, actor, side)
        };
        let wanted = own.map_or_else(worn, |own| registry.glow_named(own.0.as_deref()?));
        let mut glowing = match (glowing, wanted) {
            (Some(glowing), Some(glow))
                if glowing.glow == glow
                    && glowing.dressed
                    && glowing.grown == grown(&registry.glows()[usize::from(glow)]) =>
            {
                // A reloaded file may have changed how it shines.
                let look = &registry.glows()[usize::from(glow)];
                glows.material(glow, look, Draw::Shell, &mut made);
                glows.material(glow, look, Draw::Aura, &mut made);
                coats.of(&mut glows, glow, look);
                if coats
                    .carved(&mut glows, (glow, look), weapon.model(), None)
                    .is_some()
                {
                    coats.flying(&mut glows, (glow, look));
                }
                continue;
            }
            (Some(glowing), None) => {
                for &twin in glowing.twins.iter().chain(&glowing.light) {
                    commands.entity(twin).try_despawn();
                }
                commands.entity(entity).remove::<Glowing>();
                continue;
            }
            (None, None) => continue,
            (Some(mut glowing), Some(glow)) => {
                let lamp = glowing.light.take();
                for twin in glowing.twins.drain(..).chain(lamp) {
                    commands.entity(twin).try_despawn();
                }
                glowing.glow = glow;
                glowing.dressed = false;
                glowing.aura = None;
                glowing
            }
            (None, Some(glow)) => {
                let seed = hash(weapon.actor() as u32, weapon.side() as u32 + 0x61_0e);
                commands.entity(entity).insert(Glowing {
                    glow,
                    part: None,
                    seed,
                    twins: Vec::new(),
                    light: None,
                    dressed: false,
                    grown: None,
                    trail: Trail::default(),
                    aura: None,
                    lag: Lag::default(),
                });
                // Dressed next frame, once the component is in.
                continue;
            }
        };
        let look = &registry.glows()[usize::from(glowing.glow)];
        glowing.grown = grown(look);
        let found: Vec<(Entity, Handle<Mesh>)> = children
            .iter_descendants(entity)
            .filter_map(|part| Some((part, parts.get(part).ok()?.0.0.clone())))
            .collect();
        // Its model has not spawned yet, or its meshes not loaded.
        if found.is_empty() || found.iter().any(|(_, mesh)| meshes.get(mesh).is_none()) {
            continue;
        }
        // Of a weapon that an infusion covers whole, what is not its head.
        let model = weapon.model();
        let rest: Vec<(Entity, Handle<Mesh>)> = found
            .iter()
            .filter(|(part, _)| {
                registry.glow_shape(model).whole && !is_marked(*part, entity, &names, &placed)
            })
            .cloned()
            .collect();
        let marked: Vec<(Entity, Handle<Mesh>, Mat4)> = found
            .into_iter()
            .filter(|(part, _)| is_marked(*part, entity, &names, &placed))
            .map(|(part, mesh)| (part, mesh, from_part(part, entity, &placed)))
            .collect();
        if !glows.parts.contains_key(model) {
            let measured = marked
                .iter()
                .filter_map(|(_, mesh, to_weapon)| Some((meshes.get(mesh)?, *to_weapon)));
            match Part::measure(measured) {
                Some(part) => {
                    let part = part.shaped(registry.glow_shape(model));
                    glows.parts.insert(model.to_owned(), part);
                }
                None => {
                    if glows.unmarked.insert(model.to_owned()) {
                        warn!(
                            "{model} marks no `{GLOW}` part, so it shows no glow \
                             (scripts/weapons/mark_glow.py)"
                        );
                    }
                    glowing.dressed = true;
                    continue;
                }
            }
        }
        let part = glows.parts[model];
        glowing.part = Some(part);
        if let Some(light) = look.light {
            let lamp = commands
                .spawn((
                    Name::new("Glow light"),
                    GlowLamp,
                    ChildOf(entity),
                    SpotLight {
                        color: lamp_color(look),
                        intensity: 0.0,
                        range: light.range,
                        shadow_maps_enabled: false,
                        inner_angle: LAMP_INNER,
                        outer_angle: LAMP_OUTER,
                        ..default()
                    },
                    Transform::from_translation(part.heel.lerp(part.tip, light.at)),
                    Visibility::Inherited,
                ))
                .id();
            glowing.light = Some(lamp);
        }
        let shell = glows.material(glowing.glow, look, Draw::Shell, &mut made);
        // What is worn whole is set in; a coat stays on the head.
        let rest = rest
            .into_iter()
            .filter(|_| look.carved.is_some())
            .map(|(part, mesh)| (part, mesh, from_part(part, entity, &placed)));
        for (node, source, to_weapon) in marked.into_iter().chain(rest) {
            let steel = parts.get(node).ok().map(|(_, steel)| &steel.0);
            if let Some(material) = coats.carved(&mut glows, (glowing.glow, look), model, steel)
                && let Some(mesh) = glows.carvings.get(&source.id()).cloned().or_else(|| {
                    let made = carved::mesh(meshes.get(&source)?, to_weapon, &part)?;
                    let made = meshes.add(made);
                    glows.carvings.insert(source.id(), made.clone());
                    Some(made)
                })
            {
                let twin = (
                    Name::new("Glow twin"),
                    GlowTwin,
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    MeshTag::new(glowing.seed & 1023),
                    Transform::default(),
                    Visibility::Inherited,
                    NotShadowCaster,
                    ChildOf(node),
                );
                let first = glowing.twins.is_empty();
                glowing.twins.push(commands.spawn(twin).id());
                if first
                    && let Some((count, flying)) = coats.flying(&mut glows, (glowing.glow, look))
                {
                    let mesh = glows
                        .flown
                        .entry((model.to_owned(), count))
                        .or_insert_with(|| meshes.add(air::mesh(&part, count)))
                        .clone();
                    let flying = (
                        Name::new("Glow twin"),
                        GlowTwin,
                        Mesh3d(mesh),
                        MeshMaterial3d(flying),
                        MeshTag::new(glowing.seed & 1023),
                        Transform::default(),
                        Visibility::Inherited,
                        NotShadowCaster,
                        // Laid out by their shader, past their bounds.
                        NoFrustumCulling,
                        ChildOf(entity),
                    );
                    glowing.twins.push(commands.spawn(flying).id());
                }
                continue;
            }
            let key = (model.to_owned(), source.id());
            if let Some((coat, (surface, sheets, cards, liquid))) =
                coats.of(&mut glows, glowing.glow, look)
            {
                let key = (key.0, key.1, bits(&coat));
                let count = coat::kind(&look.id).map_or(0, |kind| coat::cards(kind, &coat));
                let Some((mesh, [fringe, air, coil])) =
                    glows.coated.get(&key).cloned().or_else(|| {
                        let blade = blade_mesh(meshes.get(&source)?, to_weapon, &part)?;
                        let blade = blade::mesh(blade, to_weapon, &part)?;
                        let fringe = on_weapon(meshes.get(&source)?, to_weapon)
                            .and_then(|(at, corners)| fringe::mesh(&at, &corners, &part, &coat));
                        let made = (
                            meshes.add(blade),
                            [
                                fringe.map(|fringe| meshes.add(fringe)),
                                (count > 0).then(|| meshes.add(air::mesh(&part, count))),
                                coil::mesh(&part, &coat).map(|coil| meshes.add(coil)),
                            ],
                        );
                        // Not one kept for every number a slider went through.
                        let glow = glowing.grown;
                        glows.coated.retain(|(model, part, grown), _| {
                            (model, *part) != (&key.0, key.1) || Some(*grown) == glow
                        });
                        glows.coated.insert(key, made.clone());
                        Some(made)
                    })
                else {
                    continue;
                };
                let layer = |mesh| {
                    (
                        Name::new("Glow twin"),
                        GlowTwin,
                        Mesh3d(mesh),
                        MeshTag::new(glowing.seed & 1023),
                        Transform::default(),
                        Visibility::Inherited,
                        NotShadowCaster,
                    )
                };
                let blade = (layer(mesh), ChildOf(node), MeshMaterial3d(surface));
                let mut twins = vec![commands.spawn(blade).id()];
                // These in the weapon's own space, as they were measured; the
                // cards once, however many meshes the blade is made of.
                if let Some(fringe) = fringe {
                    let fringe = (layer(fringe), ChildOf(entity), MeshMaterial3d(sheets));
                    twins.push(commands.spawn(fringe).id());
                }
                if let Some(air) = air.filter(|_| glowing.twins.is_empty()) {
                    let air = (layer(air), ChildOf(entity), MeshMaterial3d(cards));
                    // Laid out by their shader, past their bounds.
                    twins.push(commands.spawn((air, NoFrustumCulling)).id());
                }
                if let Some(coil) = coil.filter(|_| glowing.twins.is_empty()) {
                    let coil = (layer(coil), ChildOf(entity), MeshMaterial3d(liquid));
                    twins.push(commands.spawn((coil, NoFrustumCulling)).id());
                }
                glowing.twins.extend(twins);
                continue;
            }
            let blade = match glows.blades.get(&key) {
                Some(blade) => blade.clone(),
                None => {
                    let Some(mesh) = meshes
                        .get(&source)
                        .and_then(|mesh| blade_mesh(mesh, to_weapon, &part))
                    else {
                        continue;
                    };
                    let handle = meshes.add(mesh);
                    glows.blades.insert(key, handle.clone());
                    handle
                }
            };
            let twin = twin(&mut commands, node, blade, shell.clone(), glowing.seed);
            glowing.twins.push(twin);
        }
        if look.halo > 0.0 {
            let quad = glows
                .auras
                .entry(model.to_owned())
                .or_insert_with(|| meshes.add(aura_mesh(&part)))
                .clone();
            let aura = glows.material(glowing.glow, look, Draw::Aura, &mut made);
            let twin = twin(&mut commands, entity, quad, aura, glowing.seed);
            glowing.twins.push(twin);
            glowing.aura = Some(twin);
        }
        glowing.dressed = true;
    }
}

/// Spawns a twin on `parent` drawing `mesh` in `material`, breathing by
/// `seed`.
fn twin(
    commands: &mut Commands,
    parent: Entity,
    mesh: Handle<Mesh>,
    material: Handle<GlowMaterial>,
    seed: u32,
) -> Entity {
    commands
        .spawn((
            Name::new("Glow twin"),
            GlowTwin,
            ChildOf(parent),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            MeshTag::new(seed & 1023),
            Transform::default(),
            Visibility::Inherited,
            NotShadowCaster,
            NotShadowReceiver,
            // The aura's quad is laid out by its shader, past its bounds.
            NoFrustumCulling,
        ))
        .id()
}

/// The transform from `part`'s mesh to the weapon `root` it is part of,
/// by the local transforms between them.
fn from_part(part: Entity, root: Entity, placed: &Query<(&Transform, Option<&ChildOf>)>) -> Mat4 {
    let mut to_root = Mat4::IDENTITY;
    let mut at = part;
    while at != root {
        let Ok((transform, parent)) = placed.get(at) else {
            break;
        };
        to_root = transform.to_matrix() * to_root;
        match parent {
            Some(parent) => at = parent.parent(),
            None => break,
        }
    }
    to_root
}

/// Whether a node named `name` is (part of) a weapon model's glowing part:
/// `Glow`, or `Glow.` and anything (`Glow.001`, `Glow.Dawn swept blade`).
pub(crate) fn is_glow(name: &str) -> bool {
    name.strip_prefix(GLOW)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Whether the mesh at `part` belongs to its weapon's glowing part: some
/// node from it up to the weapon `root` is named as one.
fn is_marked(
    part: Entity,
    root: Entity,
    names: &Query<&Name>,
    placed: &Query<(&Transform, Option<&ChildOf>)>,
) -> bool {
    let mut at = part;
    while at != root {
        if names.get(at).is_ok_and(|name| is_glow(name.as_str())) {
            return true;
        }
        match placed.get(at) {
            Ok((_, Some(parent))) => at = parent.parent(),
            _ => break,
        }
    }
    false
}

/// A weapon model's glowing part as its own geometry lays it out, in the
/// weapon's space: along its longest extent, from the end nearer the grip
/// (the heel, `along` 0) to the far one (the tip, 1), and across its
/// second longest (the cutting edge, for a blade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    /// The axis it is longest along, and the one it is next widest across.
    long: usize,
    wide: usize,
    /// Its nearest and furthest reach from the grip along `long` (m).
    near: f32,
    far: f32,
    /// Which way along `long` the tip is from the grip.
    sign: f32,
    pub heel: Vec3,
    pub tip: Vec3,
    /// Where its line begins: the heel, or for a double blade the other tip.
    end: Vec3,
    /// Half its extent the third way, through it (m).
    thick: f32,
    /// How wide it is across `wide` in each band from heel to tip.
    widths: [(f32, f32); BANDS],
    /// How near its middle there is steel in each band (0 to 1 of its half
    /// width): over 0 between two prongs.
    inner: [f32; BANDS],
    shape: GlowShape,
}

impl Part {
    /// Measures the meshes of a glowing part, each with the transform that
    /// takes it into the weapon's space. `None` for no meshes, or none with
    /// positions.
    pub(crate) fn measure<'a>(meshes: impl IntoIterator<Item = (&'a Mesh, Mat4)>) -> Option<Self> {
        let mut points: Vec<Vec3> = Vec::new();
        let mut lines: Vec<(Vec3, Vec3)> = Vec::new();
        for (mesh, to_weapon) in meshes {
            let Some(positions) = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|positions| positions.as_float3())
            else {
                continue;
            };
            let place = |k: usize| to_weapon.transform_point3(Vec3::from(positions[k]));
            points.extend((0..positions.len()).map(place));
            let corners: Vec<usize> = match mesh.indices() {
                Some(indices) => indices.iter().collect(),
                None => (0..positions.len()).collect(),
            };
            for &[a, b, c] in corners.as_chunks::<3>().0 {
                lines.extend([(a, b), (b, c), (c, a)].map(|(a, b)| (place(a), place(b))));
            }
        }
        let (low, high) = points.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(low, high), p| (low.min(*p), high.max(*p)),
        );
        if points.is_empty() {
            return None;
        }
        let size = high - low;
        let mut axes = [0, 1, 2];
        axes.sort_by(|a, b| size[*b].total_cmp(&size[*a]));
        let [long, wide, through] = axes;
        // From the grip (the weapon's origin) out along the part: a blade
        // above the hand, a staff's head, or each blade of a double one.
        let reach = |p: Vec3| p[long].abs();
        let (near, far) = points
            .iter()
            .fold((f32::INFINITY, 0.0_f32), |(near, far), p| {
                (near.min(reach(*p)), far.max(reach(*p)))
            });
        let sign = if high[long].abs() >= low[long].abs() {
            1.0
        } else {
            -1.0
        };
        let middle = (low + high) * 0.5;
        let mut heel = middle;
        heel[long] = sign * near;
        let mut tip = middle;
        tip[long] = sign * far;
        let mut end = heel;
        if low[long] < 0.0 && high[long] > 0.0 && near > 0.0 {
            end[long] = if sign > 0.0 { low[long] } else { high[long] };
        }
        let mut part = Self {
            long,
            wide,
            near,
            far,
            sign,
            heel,
            tip,
            end,
            thick: size[through] * 0.5,
            widths: [(f32::INFINITY, f32::NEG_INFINITY); BANDS],
            inner: [1.0; BANDS],
            shape: GlowShape::default(),
        };
        // Along every edge of every face, not only at its corners: a long
        // face with no corner in a band is as wide there all the same.
        for (a, b) in &lines {
            for p in part.stations(*a, *b) {
                let (low, high) = &mut part.widths[part.band(p)];
                *low = low.min(p[wide]);
                *high = high.max(p[wide]);
            }
        }
        for (a, b) in &lines {
            let crosses = part.across(*a) * part.across(*b) <= 0.0;
            for p in part.stations(*a, *b) {
                let near = if crosses { 0.0 } else { part.across(p).abs() };
                let inner = &mut part.inner[part.band(p)];
                *inner = inner.min(near);
            }
        }
        Some(part)
    }

    /// Places on the line from `a` to `b`, some in every band it crosses.
    fn stations(&self, a: Vec3, b: Vec3) -> impl Iterator<Item = Vec3> + use<> {
        let steps = ((self.along(b) - self.along(a)).abs() * BANDS as f32 * 4.0).ceil();
        (0..=steps as usize).map(move |k| a.lerp(b, k as f32 / steps.max(1.0)))
    }

    /// The same part, of a weapon of this `shape`.
    fn shaped(self, shape: GlowShape) -> Self {
        Self { shape, ..self }
    }

    /// The side across that its cutting edge is on.
    fn cutting(&self) -> f32 {
        if self.shape.low_edge { -1.0 } else { 1.0 }
    }

    /// What the edge on `side` counts as: 1 the cutting one, -1 its back.
    /// Both outer edges of two prongs cut.
    fn counts(&self, side: f32) -> f32 {
        if self.shape.prongs {
            1.0
        } else {
            side * self.cutting()
        }
    }

    /// The line that what it sheds is born on, if it names one: of each end
    /// how far along it is, and how far across and through it (m).
    fn vent(&self) -> Option<[Vec3; 2]> {
        let through = {
            let mut across = Vec3::ZERO;
            across[self.wide] = 1.0;
            self.way().cross(across)
        };
        Some(self.shape.vent?.map(|end| {
            let from = Vec3::from(end) - self.heel;
            Vec3::new(
                from.dot(self.way()) / self.length(),
                from[self.wide],
                from.dot(through),
            )
        }))
    }

    /// Its length from heel to tip (m).
    pub(crate) fn length(&self) -> f32 {
        (self.far - self.near).max(1e-3)
    }

    /// Half its width where it is widest (m).
    fn half_width(&self) -> f32 {
        let wide = |(low, high): &(f32, f32)| (high - low) * 0.5;
        self.widths.iter().map(wide).fold(0.0, f32::max)
    }

    /// The way along it from the grip to the tip.
    fn way(&self) -> Vec3 {
        let mut way = Vec3::ZERO;
        way[self.long] = self.sign;
        way
    }

    /// How far along it `p` is, from the heel's 0 to the tip's 1.
    fn along(&self, p: Vec3) -> f32 {
        ((p[self.long].abs() - self.near) / self.length()).clamp(0.0, 1.0)
    }

    fn band(&self, p: Vec3) -> usize {
        ((self.along(p) * BANDS as f32) as usize).min(BANDS - 1)
    }

    /// How near its edge `p` is across it: 0 in the middle, 1 on the edge.
    fn edge(&self, p: Vec3) -> f32 {
        self.side(p).abs()
    }

    /// Where `p` is across it: -1 on its back, 0 in the middle, 1 on its
    /// cutting edge; across its own prong where there are two.
    fn side(&self, p: Vec3) -> f32 {
        let across = self.across(p);
        if self.shape.prongs {
            let inner = self.inner[self.band(p)].min(0.9);
            ((across.abs() - inner) / (1.0 - inner) * 2.0 - 1.0).clamp(-1.0, 1.0)
        } else {
            across * self.cutting()
        }
    }

    /// Where `p` is across it: -1 on its low edge, 1 on its high one.
    fn across(&self, p: Vec3) -> f32 {
        let (low, high) = self.width_at(self.along(p)).unwrap_or_default();
        if high > low {
            ((p[self.wide] - (low + high) * 0.5) / ((high - low) * 0.5)).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// The point on its edge `along` it (0 the heel, 1 the tip) on `side`
    /// (+1 or -1), and the way straight out of that edge, in the weapon's
    /// space: as wide as the part is there.
    pub(crate) fn edge_point(&self, along: f32, side: f32) -> (Vec3, Vec3) {
        let along = along.clamp(0.0, 1.0);
        let mut p = self.heel.lerp(self.tip, along);
        if let Some((low, high)) = self.width_at(along) {
            p[self.wide] = if side >= 0.0 { high } else { low };
        }
        let mut out = Vec3::ZERO;
        out[self.wide] = side.signum();
        (p, out)
    }

    /// Its extent across at `along`, between the nearest measured bands
    /// below and above: a long face with no vertex in a band still has a
    /// width there. `None` when no band holds a vertex.
    fn width_at(&self, along: f32) -> Option<(f32, f32)> {
        let filled = |band: usize| {
            let (low, high) = self.widths[band];
            (high >= low).then_some((band, low, high))
        };
        let centre = |band: usize| (band as f32 + 0.5) / BANDS as f32;
        let at = ((along * BANDS as f32) as usize).min(BANDS - 1);
        let below = (0..=at).rev().find_map(filled);
        let above = (at..BANDS).find_map(filled);
        match (below, above) {
            (Some((a, al, ah)), Some((b, bl, bh))) if a != b => {
                let t = ((along - centre(a)) / (centre(b) - centre(a))).clamp(0.0, 1.0);
                Some((al + (bl - al) * t, ah + (bh - ah) * t))
            }
            (Some((_, low, high)), _) | (None, Some((_, low, high))) => Some((low, high)),
            (None, None) => None,
        }
    }
}

/// `mesh`, a mesh of a weapon's glowing `part` (`to_weapon` takes it into
/// the weapon's space), made ready to glow: every triangle kept, its
/// normals smoothed over seams, each vertex
/// knowing how far along the part it is (0 to 1) and how near its edge
/// (0 in the middle, 1 on the edge), the part's length, and which side of
/// the middle it is (-1 to 1, for patterns that are not mirrored). `None` for a
/// mesh with no triangles.
pub(crate) fn blade_mesh(mesh: &Mesh, to_weapon: Mat4, part: &Part) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|normals| normals.as_float3());
    let indices: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    if indices.len() < 3 {
        return None;
    }
    // Normals averaged over every vertex at the same place (to 0.1 mm).
    let place = |p: [f32; 3]| p.map(|x| (x * 10_000.0).round() as i32);
    let mut summed: HashMap<[i32; 3], Vec3> = HashMap::new();
    let mut face_normal = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[triangle[k] as usize]));
        let n = (b - a).cross(c - a);
        for &k in triangle {
            face_normal[k as usize] += n;
        }
    }
    for (k, p) in positions.iter().enumerate() {
        let n = normals.map_or(face_normal[k], |normals| Vec3::from(normals[k]));
        *summed.entry(place(*p)).or_default() += n.normalize_or_zero();
    }
    let mut out_normals = Vec::with_capacity(positions.len());
    let mut out_blade = Vec::with_capacity(positions.len());
    let mut sizes = Vec::with_capacity(positions.len());
    for p in positions {
        out_normals.push(summed[&place(*p)].normalize_or(Vec3::Y).to_array());
        let at = to_weapon.transform_point3(Vec3::from(*p));
        out_blade.push([part.along(at), part.edge(at)]);
        sizes.push([part.length(), part.side(at)]);
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out_normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, out_blade)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sizes)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// How many slices the aura is drawn in, one behind another, each with its
/// share of the light, so what stands in it cuts it softly (ADR 0180).
const AURA_SLICES: u16 = 6;

/// The quad `part`'s aura is drawn on, in the weapon's space: every corner
/// at the line's beginning, its normal the way to the tip, its first
/// coordinates which corner it is, its second the slice's share and depth
/// (0 behind the blade to 1 at it), the furthest first. The shader turns it
/// to the camera.
fn aura_mesh(part: &Part) -> Mesh {
    // Through the middle of the blade where it begins and ends, for a
    // curved one's point is not over the middle of its guard.
    let middle = |mut p: Vec3, along| {
        if let Some((low, high)) = part.width_at(along) {
            p[part.wide] = (low + high) * 0.5;
        }
        p
    };
    let tip = middle(part.tip, 1.0);
    let end = middle(part.end, if part.end == part.heel { 0.0 } else { 1.0 });
    let line = tip - end;
    // Its edges, from that line: a double blade's line runs from tip to tip,
    // so along it the blade narrows both ways.
    let double = part.end != part.heel;
    let edge = |t: f32, high: bool| {
        let along = if double { (2.0 * t - 1.0).abs() } else { t };
        let (from, to) = part.width_at(along).unwrap_or_default();
        let on_line = (end + line * t)[part.wide];
        (if high { to } else { from }) - on_line
    };
    let low = STATIONS.map(|t| edge(t, false));
    let high = STATIONS.map(|t| edge(t, true));
    let mut across = Vec3::ZERO;
    across[part.wide] = 1.0;
    let corners = 4 * usize::from(AURA_SLICES);
    let share = 1.0 / f32::from(AURA_SLICES);
    let slices: Vec<[f32; 2]> = (0..AURA_SLICES)
        .flat_map(|k| [[share, (f32::from(k) + 0.5) * share]; 4])
        .collect();
    let indices = (0..AURA_SLICES)
        .flat_map(|k| [0, 1, 2, 0, 2, 3].map(|corner| 4 * k + corner))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![end.to_array(); corners])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![line.to_array(); corners])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        [[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]].repeat(usize::from(AURA_SLICES)),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, slices)
    .with_inserted_attribute(
        ATTRIBUTE_ACROSS,
        vec![across.extend(part.thick).to_array(); corners],
    )
    .with_inserted_attribute(ATTRIBUTE_LOW, vec![low; corners])
    .with_inserted_attribute(ATTRIBUTE_HIGH, vec![high; corners])
    .with_inserted_indices(Indices::U16(indices))
}

/// How far (m) loose matter on a blade lags behind it as it moves, eased, so
/// that it streams after a swing and settles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Lag {
    last: Option<Vec3>,
    by: Vec3,
}

/// How long (s) matter takes to follow, and how far it can be left behind on
/// an axis (m, `weapon_glow.wesl`'s `LAG_MOST`).
const LAG_TIME: f32 = 0.045;
const LAG_MOST: f32 = 0.25;

impl Lag {
    fn step(&mut self, dt: f32, middle: Vec3) {
        let Some(last) = self.last.replace(middle) else {
            return;
        };
        if dt <= 0.0 {
            return;
        }
        let behind = (last - middle) / dt * LAG_TIME;
        let ease = 1.0 - (-dt / LAG_TIME).exp();
        self.by += (behind.clamp_length_max(LAG_MOST) - self.by) * ease;
    }

    /// Packed over a twin's seed: seven bits an axis.
    fn pack(self, seed: u32) -> u32 {
        let axis = |x: f32| (x / LAG_MOST).clamp(-1.0, 1.0).mul_add(63.0, 63.0).round() as u32;
        (seed & 1023) | axis(self.by.x) << 10 | axis(self.by.y) << 17 | axis(self.by.z) << 24
    }
}

/// Whole numbers scattered, 0 to 1; `weapon_glow.wesl`'s `scatter`, to the
/// last bit.
fn scatter(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).wrapping_add(0x5bd1_e995);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65_535.0
}

/// How long one of a storm's great bolts lives (s).
const BOLT_LIFE: f32 = 0.55;

/// How brightly the bolts of the blade `id` burn at `t`, 0 to 1: the shader's
/// `struck`, for the light they throw.
fn struck(t: f32, id: u32) -> f32 {
    (0..2u32)
        .map(|k| {
            let every = 2.1 + 1.4 * k as f32;
            let clock = t / every + scatter(id, 40 + k);
            let n = clock.floor() as u32;
            let roll = id * 64 + k * 16 + 7;
            let starts = scatter(roll, n * 3) * (every - BOLT_LIFE);
            let age = (clock.fract() * every - starts) / BOLT_LIFE;
            if scatter(roll, n * 3 + 1) < 0.8 && (0.0..1.0).contains(&age) {
                flash(age)
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max)
}

/// How bright a bolt is `age` through its life: a leader feeling its way,
/// the flash, dark, two strokes again.
fn flash(age: f32) -> f32 {
    let after = |at: f32, fall: f32| {
        if age >= at {
            (-(age - at) * fall).exp()
        } else {
            0.0
        }
    };
    let lead = if age <= 0.2 { 0.12 } else { 0.0 };
    let hit = if age >= 0.2 {
        after(0.21, 26.0).max(f32::from(u8::from(age < 0.21)))
    } else {
        0.0
    };
    (lead + hit + 0.6 * after(0.4, 17.0) + 0.32 * after(0.55, 13.0)).min(1.0)
}

/// How many times brighter than its data says a storm's light is at the flash
/// of a great bolt.
const STRUCK: f32 = 2.6;

/// How fast (m/s) the tip of a blade `length` m long must move beside its
/// bearer to be swinging: `speed` for a dagger, more for a longer one,
/// whose tip is faster at a run too.
fn swing_speed(speed: f32, length: f32) -> f32 {
    speed * (length / DAGGER).sqrt().max(1.0)
}

/// Where a glowing blade has been while it swung, the oldest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Trail {
    edges: [Edge; EDGES],
    len: usize,
    /// The blade's guard and tip last frame, and where its bearer stood.
    last: Option<(Vec3, Vec3, Vec3)>,
    /// The guard and tip the frame before.
    before: Option<(Vec3, Vec3)>,
}

impl Trail {
    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges[..self.len]
    }

    /// `dt` later, the blade's guard and tip being `at` (`None`: not
    /// shown) and its bearer standing at `feet`. A new edge is kept only
    /// while the tip moves at least `speed` m/s beside its bearer, so a
    /// blade held still, or carried at a run, leaves nothing (ADR 0196).
    pub(crate) fn step(&mut self, dt: f32, at: Option<(Vec3, Vec3)>, feet: Vec3, speed: f32) {
        for edge in &mut self.edges[..self.len] {
            edge.age += dt;
        }
        let gone = self.edges[..self.len]
            .iter()
            .take_while(|edge| edge.age > LONGEST)
            .count();
        if gone > 0 {
            self.edges.copy_within(gone..self.len, 0);
            self.len -= gone;
        }
        let Some((heel, tip)) = at else {
            *self = Self::default();
            return;
        };
        let last = self.last.replace((heel, tip, feet));
        self.before = last.map(|(heel, tip, _)| (heel, tip));
        let Some((last_heel, last_tip, last_feet)) = last else {
            return;
        };
        let swung = (tip - feet).distance(last_tip - last_feet);
        if dt <= 0.0 || swung < speed * dt {
            return;
        }
        // It starts moving: the trail begins where the blade was.
        let newest = self.len.checked_sub(1).map(|n| self.edges[n]);
        if newest.is_none_or(|edge| edge.age > dt * 1.5) {
            self.push(Edge {
                heel: last_heel,
                tip: last_tip,
                age: dt,
            });
        }
        // The newest edge is the blade itself; it stays when it is far
        // enough in time from the one before.
        let moves = self.len >= 2 && self.edges[self.len - 2].age < APART;
        if !moves {
            self.push(Edge::default());
        }
        self.edges[self.len - 1] = Edge {
            heel,
            tip,
            age: 0.0,
        };
    }

    fn push(&mut self, edge: Edge) {
        if self.len == EDGES {
            self.edges.copy_within(1.., 0);
            self.len -= 1;
        }
        self.edges[self.len] = edge;
        self.len += 1;
    }
}

/// One glowing blade this frame, in the world, for the effects to draw
/// its trail and what it sheds, holds and strikes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlowWake {
    pub actor: usize,
    pub glow: u16,
    pub seed: u32,
    /// The blade's length (m): the trail's emitters are sized in it.
    pub scale: f32,
    pub trail: Trail,
    /// Its part's heel and tip.
    pub heel: Vec3,
    pub tip: Vec3,
    /// The way off its bearer's back, while it lies on it.
    pub worn: Option<Vec3>,
    /// Half its width (m), for one whose glow is set into its carving.
    pub carved: Option<f32>,
    /// [`Part::vent`].
    pub vent: Option<[Vec3; 2]>,
    /// [`GlowShape::clear`].
    pub clear: f32,
    /// Across it, toward one edge, and through it (unit lengths).
    pub across: Vec3,
    pub through: Vec3,
    /// Points on its edges and the way out of each, for its studs.
    pub studs: [(Vec3, Vec3); MAX_STUDS],
    pub stud_count: usize,
}

/// The least and most what a blade holds (studs, orbs) is scaled by its
/// length over [`REFERENCE_LENGTH`].
const MIN_HELD: f32 = 0.55;
const MAX_HELD: f32 = 1.25;

/// A number from 0 to 1 for `n` of `seed`.
fn unit(seed: u32, n: u32) -> f32 {
    (hash(seed, n) & 0xffff) as f32 / 65_535.0
}

/// A fire's unevenness at `t`, 0 to 1: a slow swell and a quick stutter,
/// each wandering from one chance height to the next, never a wave.
fn gutter(t: f32, seed: u32) -> f32 {
    let wander = |t: f32, seed: u32| {
        let n = t.max(0.0).floor();
        let f = t.max(0.0) - n;
        let (a, b) = (unit(seed, n as u32), unit(seed, n as u32 + 1));
        a + (b - a) * f * f * (3.0 - 2.0 * f)
    };
    0.45 * wander(t * 0.4, seed) + 0.55 * wander(t * 1.7, seed ^ 0x6a77)
}

/// The studs of `glow` on `part`, in the weapon's space: along its edges
/// from the span's start to its end, sides in turn, unevenly apart, each
/// leaning toward the tip by the glow's `lean`.
fn studs(glow: &Glow, part: &Part, seed: u32) -> ([(Vec3, Vec3); MAX_STUDS], usize) {
    let mut out = [(Vec3::ZERO, Vec3::Y); MAX_STUDS];
    let Some(studs) = &glow.studs else {
        return (out, 0);
    };
    let count = studs.count.min(MAX_STUDS);
    let [from, to] = studs.span;
    let up = (part.tip - part.heel).normalize_or(Vec3::Y);
    for (k, slot) in out.iter_mut().enumerate().take(count) {
        let jitter = unit(seed, k as u32) - 0.5;
        let along = from + (to - from) * ((k as f32 + 0.5 + 0.7 * jitter) / count as f32);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let (at, out) = part.edge_point(along, side);
        *slot = (at, (out + up * studs.lean).normalize_or(out));
    }
    (out, count)
}

/// What a glowing blade draws beside the weapon: its twins and its light.
type Drawn = Or<(With<GlowTwin>, With<GlowLamp>)>;

/// The half angles of a glow light's cone: full to the first, gone at the
/// second.
const LAMP_INNER: f32 = 0.6;
const LAMP_OUTER: f32 = 1.45;

/// The colour of `glow`'s light, at its brightest.
fn lamp_color(glow: &Glow) -> Color {
    let c = glow.colors[1] / glow.colors[1].max_element().max(1e-3);
    Color::linear_rgb(c.x, c.y, c.z)
}

/// Which way a glow light at `from` shines for a bearer standing at `feet`:
/// down and away from them. It casts no shadow, so whatever it reached of
/// its bearer it would light through the rest of them: the far arm and leg
/// through the body (ADR 0180). Close over their middle it shines down.
fn lamp_way(from: Vec3, feet: Vec3) -> Vec3 {
    let out = (from - feet).with_y(0.0) / 0.3;
    (out.clamp_length_max(1.0) - 0.6 * Vec3::Y).normalize()
}

/// Follows each glowing blade as this frame draws it: its twins and light
/// hidden while its fighter is in shadow or hidden, its light breathing,
/// its trail stepped, and all of it handed to the effects.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn follow(
    time: Res<Time>,
    mut practice: ResMut<Practice>,
    mut weapons: Query<(&HeldWeapon, &mut Glowing, &GlobalTransform, &ChildOf), Without<GlowLamp>>,
    mut twins: Query<(&mut Visibility, Option<&mut MeshTag>), Drawn>,
    mut lamps: Query<(&mut SpotLight, &mut GlobalTransform), With<GlowLamp>>,
    bodies: Query<(&FighterVisual, &GlobalTransform), Without<GlowLamp>>,
    controllers: Query<&Controller>,
) {
    let registry = Registry::embedded();
    let practice = &mut *practice;
    let now = time.elapsed_secs_wrapped();
    practice.vfx.glow_wakes.clear();
    for (weapon, mut glowing, at, hung) in &mut weapons {
        let actor = weapon.actor();
        let shown = practice.shows(actor) && crate::shade::look(practice, actor).is_none();
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for &twin in glowing.twins.iter().chain(&glowing.light) {
            if let Ok((mut visibility, _)) = twins.get_mut(twin) {
                visibility.set_if_neq(wanted);
            }
        }
        let Some(glow) = registry.glows().get(usize::from(glowing.glow)) else {
            continue;
        };
        let feet = bodies
            .iter()
            .find(|(body, _)| body.0 == actor)
            .map(|(_, body)| body.translation());
        if let (Some(lamp), Some(light)) = (glowing.light, glow.light)
            && let Ok((mut lamp, mut placed)) = lamps.get_mut(lamp)
        {
            let mut flicker = 1.0 - light.flicker * gutter(now * light.flicker_rate, glowing.seed);
            if glow.air.form == AirForm::Arcs {
                // It is the bolts that throw it.
                flicker = 0.25 * flicker + STRUCK * struck(now, glowing.seed & 1023);
            }
            lamp.intensity = light.brightness * LUMENS * flicker;
            // As a reloaded file has them.
            lamp.color = lamp_color(glow);
            lamp.range = light.range;
            // Turned here, after the frame's transforms are settled: where
            // its bearer stands is known only now.
            let from = placed.translation();
            *placed = Transform::from_translation(from)
                .looking_to(lamp_way(from, feet.unwrap_or(from)), Vec3::X)
                .into();
        }
        let Some(part) = glowing.part else {
            continue;
        };
        let blade = shown.then(|| (at.transform_point(part.heel), at.transform_point(part.tip)));
        if glow.air.form.wears_skin()
            && let Some((heel, tip)) = blade
        {
            glowing.lag.step(time.delta_secs(), heel.lerp(tip, 0.6));
            if let Some(aura) = glowing.aura
                && let Ok((_, Some(mut tag))) = twins.get_mut(aura)
            {
                tag.set_if_neq(MeshTag::new(glowing.lag.pack(glowing.seed)));
            }
        }
        let has_trail = !glow.trail.is_empty();
        // Speed alone does not tell a swing: an arm carries a dagger at 11 m/s
        // in a run, a greatsword at 19.
        let speed = if controllers
            .iter()
            .find(|body| body.actor() == actor)
            .is_none_or(|body| body.strikes(weapon.side()))
        {
            swing_speed(glow.trail_speed, part.heel.distance(part.tip))
        } else {
            f32::INFINITY
        };
        glowing.trail.step(
            time.delta_secs(),
            blade.filter(|_| has_trail),
            feet.unwrap_or_default(),
            speed,
        );
        let Some((heel, tip)) = blade else {
            continue;
        };
        if practice.vfx.glow_wakes.len() >= TRAILS {
            continue;
        }
        let (local, count) = studs(glow, &part, glowing.seed);
        let mut placed = [(Vec3::ZERO, Vec3::Y); MAX_STUDS];
        for (slot, (point, out)) in placed.iter_mut().zip(local).take(count) {
            *slot = (
                at.transform_point(point),
                at.affine().transform_vector3(out).normalize_or(Vec3::Y),
            );
        }
        let mut across = Vec3::ZERO;
        across[part.wide] = 1.0;
        let across = at.affine().transform_vector3(across).normalize_or(Vec3::X);
        let along = (tip - heel).normalize_or(Vec3::Y);
        practice.vfx.glow_wakes.push(GlowWake {
            actor,
            glow: glowing.glow,
            seed: glowing.seed,
            scale: part.heel.distance(part.tip),
            trail: glowing.trail,
            heel,
            tip,
            worn: feet.filter(|_| weapon.is_worn(hung.parent())).map(|feet| {
                let away = heel.lerp(tip, 0.5) - feet;
                // Square to the blade, which may lean.
                away.with_y(0.0).reject_from(along).normalize_or_zero()
            }),
            carved: (glow.carved.is_some() && registry.is_carved(weapon.model()))
                .then(|| part.half_width()),
            vent: part.vent(),
            clear: part.shape.clear,
            across,
            through: along.cross(across).normalize_or(Vec3::Z),
            studs: placed,
            stud_count: count,
        });
    }
}

/// Runs what a glowing blade sheds, holds and strikes for the frame from
/// `now - dt` to `now`: its shed particles along its line (more on a longer
/// blade), its studs on its edges, its orbs and, now and then, a strike
/// from its tip to the ground its fighter stands on (`feet`).
pub(crate) fn shed(
    fx: &mut Fx,
    registry: &Registry,
    blade: &GlowWake,
    (dt, now): (f32, f32),
    feet: Vec3,
) {
    let Some(glow) = registry.glows().get(usize::from(blade.glow)) else {
        return;
    };
    let ages = (now - dt, now);
    let on = |origin: Vec3, seed: u32| {
        let mut ctx = Ctx::at(origin, glow.colors, seed);
        ctx.unit = Some(blade.actor);
        ctx.worn = blade.worn;
        ctx
    };
    let line = |t: f32| blade.heel.lerp(blade.tip, t);
    // What it holds is sized to the blade: smaller on a dagger than on a
    // greatsword, within reason.
    let size = (blade.scale / REFERENCE_LENGTH).clamp(MIN_HELD, MAX_HELD);
    let swinging = matches!(blade.trail.edges(), [_, .., now] if now.age == 0.0);
    let carved = blade.carved.zip(glow.carved.as_ref());
    let shed = carved.map_or(&glow.shed, |(_, carved)| &carved.shed);
    for (k, (list, span, fog)) in shed.iter().enumerate() {
        // Along the blade, or across a head at one height.
        let [from, to] = *span;
        let ends = |line: &dyn Fn(f32) -> Vec3| match carved {
            Some(_) if let Some(vent) = blade.vent => {
                let [a, b] = vent.map(|end| {
                    line(0.0)
                        + (line(1.0) - line(0.0)) * end.x
                        + blade.across * end.y
                        + blade.through * end.z
                });
                let (middle, half) = ((a + b) * 0.5, (b - a) * 0.5 * to);
                (middle - half, middle + half)
            }
            Some((half, _)) => {
                let side = blade.across * half * to;
                (line(from) - side, line(from) + side)
            }
            None => (line(from), line(to)),
        };
        let path = ends(&line);
        let mut ctx = on(path.0, hash(blade.seed, 0x5bed + k as u32));
        ctx.path = path;
        ctx.forward = blade.across;
        ctx.density = (path.0.distance(path.1).max(0.05 * blade.scale) / REFERENCE_LENGTH).sqrt();
        if *fog {
            ctx.scale = (blade.scale / DAGGER).clamp(1.0, 3.0);
            // Carried fast it is drawn out too, and there is more of it.
            let middle = |(heel, tip): (Vec3, Vec3)| (heel + tip) * 0.5;
            let speed = blade.trail.before.map_or(0.0, |before| {
                middle(before).distance(middle((blade.heel, blade.tip))) / dt.max(1e-4)
            });
            if !swinging {
                ctx.density *= 1.0 + 0.7 * (speed / CARRIED).min(1.0);
            }
            let swept = blade
                .trail
                .before
                .filter(|_| swinging || speed > CARRIED * 0.5)
                .map(|(heel, tip)| (ends(&|t: f32| heel.lerp(tip, t)), dt));
            ctx.fog = Some(crate::spell_vfx::fx::Fog {
                feet,
                swept,
                clear: blade.clear,
            });
        }
        // A swing tears more of it off: its trail breaks up into that.
        if swinging {
            ctx.density *= if *fog { SMEARED } else { SWUNG };
        }
        fx.run(registry, list, &ctx, ages, Run::Lasting);
    }
    if let Some(studs) = &glow.studs {
        for (k, (at, out)) in blade.studs.iter().take(blade.stud_count).enumerate() {
            let mut ctx = on(*at, hash(blade.seed, 0x57d + k as u32));
            ctx.path = (*at, *at + *out);
            ctx.forward = *out;
            ctx.scale = size;
            fx.run(registry, &studs.emit, &ctx, ages, Run::Lasting);
        }
    }
    if let Some(orbit) = &glow.orbit {
        let [from, to] = orbit.span;
        for k in 0..orbit.count.min(MAX_ORBS) {
            let seed = hash(blade.seed, 0x0b + k as u32);
            // Each its own pace and height, none evenly apart.
            let pace = orbit.speed * (0.75 + 0.5 * unit(seed, 1));
            let turn = (now * pace + k as f32 / orbit.count as f32 + 0.2 * unit(seed, 2))
                * std::f32::consts::TAU;
            let bob = 0.5
                + 0.45
                    * (now * (0.3 + 0.4 * unit(seed, 3)) * std::f32::consts::TAU
                        + unit(seed, 4) * 6.0)
                        .sin();
            let centre = line(from + (to - from) * bob);
            let at = centre
                + (blade.across * turn.cos() + blade.through * turn.sin()) * orbit.radius * size;
            let mut ctx = on(at, seed);
            ctx.scale = size;
            ctx.forward = blade.across;
            fx.run(registry, &orbit.emit, &ctx, ages, Run::Lasting);
        }
    }
    if let Some(strike) = &glow.strike {
        let clock = now + unit(blade.seed, 9) * strike.every;
        let n = (clock / strike.every).floor();
        let age = clock - n * strike.every;
        let seed = hash(blade.seed, n as i64 as u32);
        if unit(seed, 0) < strike.chance && age < 1.5 {
            let angle = unit(seed, 1) * std::f32::consts::TAU;
            let reach = strike.reach * (0.4 + 0.6 * unit(seed, 2));
            let ground = Vec3::new(
                blade.tip.x + angle.cos() * reach,
                feet.y + 0.02,
                blade.tip.z + angle.sin() * reach,
            );
            let mut ctx = on(blade.tip, seed);
            ctx.path = (blade.tip, ground);
            fx.run(registry, &strike.emit, &ctx, (age - dt, age), Run::Once);
        }
    }
}
