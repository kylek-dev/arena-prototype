//! Skins (ADR 0171): what an aura's look draws on its bearer's own body,
//! hardened blood set over the arms and chest (Blood Tithe), forged
//! hardened-blood armour on the arms and legs (Coagulant Skin), a pale
//! tint. Data: a look's
//! `skin` (`fx_data::SkinFile`).
//!
//! The body itself is never touched, as with the shadows (`shade.rs`):
//! each of its meshes in the regions the skin names (the character kits'
//! `Body_*` nodes and `Trunks`) gets a twin, a child drawing the same mesh
//! on the same bones in a [`SkinMaterial`] (`skin.wesl`), a few millimetres
//! off it. So a region shown or hidden, a model that loads late or another
//! look put on carries it along. The pattern is drawn on the mesh's rest
//! pose, so it sticks to the skin as the body moves.
//!
//! It crawls over the body as the aura begins and crumbles away as it
//! ends (its mesh tag carries how far along each is); a bearer that falls
//! keeps it crumbling, one hidden from this player loses it at once, and a
//! unit drawn as a shadow (the Veil, a mirror) shows none. Up to
//! [`MAX_SKINS`] at once on one body, each one more draw a mesh. A body
//! with no kit (a summon's stand-in) has no regions, and shows none.
//! Presentation only: it reads the auras the server sent, like the motes.
//!
//! A `wound` is a skin too: a cut in the body on the side it was struck
//! from, worn with an aura or, as an impact's `mark`, for as long as that
//! impact lasts ([`mark`]). So it turns with the body and not with the eye.
//! A `burn` is the same with heat in it, stamped in the shape it names; one
//! an aura keeps flares with each pulse of that aura ([`flare`]).
//!
//! What is worn is part of the frame's effects ([`super::Effects`]): a new
//! match or world, or a slot's new holder, drops it with them, and its
//! twins go on that frame. Behind a loading screen one twin of each kind of
//! mesh is drawn quite clear ([`warm`]), so the first skin of a fight waits
//! for no pipeline.
use std::collections::{HashMap, HashSet};

use bevy::{
    camera::visibility::{DynamicSkinnedMeshBounds, VisibilitySystems},
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{
        MeshTag, MeshVertexAttributeId, MeshVertexBufferLayoutRef, VertexFormat,
        morph::MeshMorphWeights, skinning::SkinnedMesh,
    },
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Face, ShaderType},
    shader::ShaderRef,
};

use super::{
    flames::Burning,
    fx_data::{ARMOR, Flames, HAIR, HELMET, REGIONS, Skin, SkinPattern, Stamp, hair_covered},
    registry::Registry,
};
use crate::{FighterVisual, Practice, worn_gear};

/// Skins drawn at once on one body.
pub(crate) const MAX_SKINS: usize = 3;
/// How far up from a mesh its region's node may be: the mesh itself, the
/// node it is a primitive of, and that node's parent.
const REGION_DEPTH: usize = 3;

/// A [`Skin`] as `skin.wesl` takes it (linear colours).
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct SkinUniform {
    color: Vec4,
    deep: Vec4,
    edge: Vec4,
    shape: Vec4,
    moves: Vec4,
    origin: Vec4,
    hot: Vec4,
    /// A wound's: its limb's middle and thickness; its length, width, tilt
    /// and runs; how many cuts, how far apart, its turn (radians)
    /// and its stitches (a burn: what it was stamped with).
    limb: Vec4,
    cut: Vec4,
    cuts: Vec4,
}

impl SkinUniform {
    /// `skin` on the body, or on its `hair`.
    pub(crate) fn of(skin: &Skin, hair: bool) -> Self {
        let (point, reach) = skin.from.point();
        let wound = skin.wound;
        Self {
            color: skin.color.extend(skin.opacity),
            deep: skin.deep.extend(skin.gloss),
            edge: skin.edge.extend(skin.glow),
            shape: Vec4::new(skin.cover, skin.scale, skin.lift, skin.pattern.id()),
            moves: Vec4::new(
                skin.pulse[0],
                skin.pulse[1],
                f32::from(hair),
                if skin.charge.is_some() {
                    1.0
                } else if skin.pattern == SkinPattern::Slag {
                    0.0
                } else {
                    skin.dust
                },
            ),
            origin: Vec3::from(point).extend(reach),
            hot: skin.hot.extend(wound.map_or(0.0, |w| w.keeps)),
            limb: wound.map_or(Vec4::ZERO, |w| Vec3::from(w.axis).extend(w.radius)),
            cut: wound.map_or(Vec4::ZERO, |w| {
                Vec4::new(w.length, w.width, w.tilt.to_radians(), w.runs)
            }),
            cuts: wound.map_or(Vec4::ZERO, |w| {
                Vec4::new(
                    w.count as f32,
                    w.apart,
                    w.turn.to_radians(),
                    if skin.pattern == SkinPattern::Burn {
                        w.stamp.id()
                    } else {
                        w.stitches as f32
                    },
                )
            }),
        }
    }
}

/// One look's skin, shared by every body wearing it; another for its hair.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(SkinKey)]
pub(crate) struct SkinMaterial {
    #[uniform(0)]
    look: SkinUniform,
}

/// What a skin's pipeline differs by: hair is drawn from both sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(C)]
pub(crate) struct SkinKey {
    hair: bool,
}

impl From<&SkinMaterial> for SkinKey {
    fn from(material: &SkinMaterial) -> Self {
        Self {
            hair: material.look.moves.z > 0.5,
        }
    }
}

const SHADER: &str = "embedded://arena_client/spell_vfx/skin.wesl";

impl Material for SkinMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// What it covers it hides; its glow adds.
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
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Only its near side: the body hides the far one anyway. The
        // sheets of a kit's hair show either.
        descriptor.primitive.cull_mode = (!key.bind_group_data.hair).then_some(Face::Back);
        Ok(())
    }
}

/// A twin drawing a skin over one mesh of a body.
#[derive(Component)]
pub(crate) struct SkinTwin;

/// A skin on one body: whose, which look's, how long it has been on and,
/// once its aura is gone, how long it has been crumbling (s), and its
/// twins by the mesh each covers.
#[derive(Clone, Debug)]
pub(crate) struct Worn {
    actor: usize,
    look: String,
    skin: Skin,
    seed: u32,
    age: f32,
    ending: Option<f32>,
    twins: Vec<(Entity, Entity)>,
    /// How long it is worn at all (s), for a blow's mark; `None` for one
    /// that goes with its aura.
    life: Option<f32>,
    /// Of one that comes on with what its caster deals: how far it has come,
    /// 0 to 1.
    full: f32,
    /// The last blow its bearer took: which way it came from, as a sixteenth
    /// of a turn round the body from its front to its left, and how much of
    /// it still glows, 0 to 1 (above it while its projectile flies).
    blow: (u8, f32),
    /// Its look's flames off this body ([`super::flames`]).
    pub(super) burning: Burning,
}

/// How far a skin that comes on with the damage dealt ([`Skin::charge`]) has
/// come with none of it, and with all: past the front's own way out, its
/// edge still alight (`slag` in `skin.wesl`).
const PATCH: f32 = 0.075;
const COVERED: f32 = 0.5;
/// How much of a blow's glow it keeps once all of it has come.
const KEPT: f32 = 0.5;
/// How fast it follows a blow (a second).
const COMES_ON: f32 = 5.0;

/// Seconds a blow takes to fade from a skin that flares.
const FLARE: f32 = 0.65;

impl Worn {
    pub(super) fn on(&self, actor: usize) -> bool {
        self.actor == actor
    }

    /// How far it has come over the body and how far it has crumbled,
    /// 0 to 1.
    fn state(&self) -> (f32, f32) {
        // Slag still cools behind its front once that has passed: it counts
        // on, twice as long (`slag` in `skin.wesl`).
        if self.skin.charge.is_some() {
            let first = (self.age / self.skin.spread.max(1e-3)).min(1.0);
            let come = first * (PATCH + (COVERED - PATCH) * self.full);
            let gone = self
                .ending
                .map_or(0.0, |ending| (ending / self.skin.fade).min(1.0));
            return (come, gone);
        }
        let over = match self.skin.pattern {
            SkinPattern::Slag => 2.0 * self.skin.spread,
            _ => self.skin.spread,
        };
        let come = if over > 0.0 {
            (self.age / over).min(1.0)
        } else {
            1.0
        };
        let gone = self
            .ending
            .map_or(0.0, |ending| (ending / self.skin.fade).min(1.0));
        (come, gone)
    }

    pub(super) fn actor(&self) -> usize {
        self.actor
    }

    pub(super) fn flames(&self) -> Option<Flames> {
        self.skin.flames
    }

    /// Seconds it has been on, how long it takes to cover the body, and how
    /// long it has been ending.
    pub(super) fn ages(&self) -> (f32, f32, Option<f32>) {
        (self.age, self.skin.spread, self.ending)
    }

    pub(super) fn seed(&self) -> u32 {
        self.seed
    }

    /// How much of the last blow still glows, 0 to 1.
    pub(super) fn flare(&self) -> f32 {
        if self.blow.1 > 1.0 { 0.0 } else { self.blow.1 }
    }

    /// Its mesh tag: how far it has come and crumbled, a byte each, a byte
    /// of its seed, and the last blow's way and glow, four bits each.
    fn tag(&self) -> u32 {
        let (come, gone) = self.state();
        let byte = |x: f32| (x * 255.0).round() as u32;
        // One that comes on with the damage dealt glows the more for it too.
        let glows = match self.skin.charge {
            Some(_) if self.ending.is_none() => self.flare().max(KEPT * self.full),
            _ => self.flare(),
        };
        let blow = u32::from(self.blow.0 & 15) | (((glows * 15.0).round() as u32) << 4);
        byte(come) | (byte(gone) << 8) | ((self.seed & 255) << 16) | (blow << 24)
    }
}

/// Marks worn at once on one body: a new one takes the oldest's place.
const MAX_MARKS: usize = 2;

/// The mark a blow of `look` leaves on `actor` for `life` seconds, on the
/// side it came from: `toward`, in the body's own frame. A second blow of
/// the same look opens it anew where that fell.
pub(super) fn mark(
    skins: &mut Vec<Worn>,
    actor: usize,
    (look, skin): (&str, Skin),
    toward: Vec3,
    life: f32,
    seed: u32,
) {
    let look = format!("{look} mark");
    // A light that sank through the body leaves nothing: it is drawn no
    // longer than it shows.
    let sinks = skin.wound.is_some_and(|w| w.stamp == Stamp::Sink);
    let life = if sinks {
        life.min(skin.spread + skin.fade)
    } else {
        life
    };
    let of = |worn: &Worn| worn.actor == actor && worn.life.is_some();
    let anew = Worn {
        actor,
        look,
        skin,
        seed,
        age: 0.0,
        ending: None,
        twins: Vec::new(),
        life: Some(life),
        full: 0.0,
        blow: (sixteenth(toward), 0.0),
        burning: Burning::default(),
    };
    if let Some(worn) = skins.iter_mut().find(|w| of(w) && w.look == anew.look) {
        let twins = std::mem::take(&mut worn.twins);
        *worn = Worn { twins, ..anew };
        return;
    }
    if skins.iter().filter(|worn| of(worn)).count() >= MAX_MARKS
        && let Some(oldest) = skins.iter().position(of)
    {
        // Its twins go in `wear`, as nobody's.
        skins.remove(oldest);
    }
    skins.push(anew);
}

/// Flares the burn `look` keeps on `actor`, as a pulse of it lands, or as it
/// is laid again.
pub(super) fn flare(skins: &mut [Worn], actor: usize, look: &str) {
    for worn in skins.iter_mut().filter(|worn| {
        worn.actor == actor
            && worn.look == look
            && worn.ending.is_none()
            && worn.skin.pattern == SkinPattern::Burn
    }) {
        worn.blow.1 = 1.0;
    }
}

/// Which way `toward`, in a body's own frame (its front is -Z), lies: in
/// sixteenths of a turn from its front to its left.
fn sixteenth(toward: Vec3) -> u8 {
    // In the rest pose the front is +Z and its left +X.
    let way = (-toward.x).atan2(-toward.z);
    let sixteenth = (way / std::f32::consts::TAU * 16.0).round() as i32;
    sixteenth.rem_euclid(16) as u8
}

/// The way from `target` to `actor`, in `target`'s own frame, and how far;
/// `None` when the viewer is not shown who that is.
fn way_to(practice: &Practice, target: usize, actor: usize) -> Option<Vec3> {
    let fighters = practice.arena.fighters();
    let (from, on) = (fighters.get(actor)?, fighters.get(target)?);
    if !practice.shows(actor) {
        return None;
    }
    let toward = crate::world(from.position) - crate::world(on.position);
    Some(Quat::from_rotation_y(-crate::drawn_facing(practice, target)) * toward)
}

/// Flares the slag on `target` where a blow from `actor` fell: on the side
/// it came from, or its front when the viewer is not shown who struck
/// (nothing drawn may say where a hidden one stands, ADR 0112).
///
/// The rules' blow has landed; its projectile is still to fly there, so the
/// flare waits as long (`flies`: that look's speed, m/s, and longest flight, s).
pub(crate) fn struck(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    flies: Option<(f32, f32)>,
) {
    let burns = |worn: &Worn| {
        worn.actor == target && worn.ending.is_none() && worn.skin.pattern == SkinPattern::Slag
    };
    if actor == target || !practice.vfx.skins.iter().any(burns) {
        return;
    }
    // One that grows with its caster's blows answers to nobody else's.
    let registry = Registry::embedded();
    let own: Vec<String> = (practice.vfx.skins.iter())
        .filter(|worn| burns(worn) && worn.skin.charge.is_some())
        .filter(|worn| caster_of(practice, registry, target, &worn.look) != Some(actor))
        .map(|worn| worn.look.clone())
        .collect();
    let burns = |worn: &Worn| burns(worn) && !own.contains(&worn.look);
    let toward = way_to(practice, target, actor);
    let wait = toward.zip(flies).map_or(0.0, |(toward, (speed, most))| {
        (toward.length() / speed).min(most)
    });
    let way = toward.map_or(0, sixteenth);
    for worn in practice.vfx.skins.iter_mut().filter(|worn| burns(worn)) {
        worn.blow = (way, 1.0 + wait / FLARE);
    }
}

/// The worn skins' materials, by look.
#[derive(Resource, Default)]
pub(crate) struct Skins {
    /// Those on hair beside those on the body.
    materials: HashMap<(String, bool), (SkinUniform, Handle<SkinMaterial>)>,
}

/// A twin drawn behind a loading screen for its pipeline alone.
#[derive(Component)]
pub(crate) struct WarmTwin;

/// The mesh tag of a skin crumbled away: nothing of it shows.
const CLEAR: u32 = 255 << 8;

/// What makes Bevy build a skin another pipeline: the mesh's vertex layout
/// (the mesh itself, if that cannot be read) and whether it is skinned and
/// morphed. The looks all share theirs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Kind {
    layout: Result<Vec<(MeshVertexAttributeId, VertexFormat)>, AssetId<Mesh>>,
    skinned: bool,
    morphed: bool,
    hair: bool,
}

/// The kinds of mesh warmed already, and the twins warming more.
#[derive(Resource, Default)]
pub(crate) struct Warmth {
    done: HashSet<Kind>,
    twins: Vec<(Kind, Entity)>,
}

pub(crate) struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "skin.wesl");
        app.add_plugins(MaterialPlugin::<SkinMaterial>::default())
            .init_resource::<Skins>()
            .init_resource::<Warmth>()
            .add_systems(
                PostUpdate,
                // As the shadows: after the frame's scenes have spawned,
                // before anything looks at what is to be drawn.
                (wear, warm)
                    .after(crate::shade::wear)
                    .before(bevy::asset::AssetEventSystems)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(VisibilitySystems::CalculateBounds)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

/// The skins `actor`'s auras draw on it now, at most [`MAX_SKINS`], each
/// with its look's id and a seed: none on a unit that is down, gone,
/// hidden from this player or drawn as a shadow.
pub(crate) fn borne(
    practice: &Practice,
    registry: &Registry,
    actor: usize,
) -> Vec<(String, Skin, u32)> {
    let mut found: Vec<(String, Skin, u32)> = Vec::new();
    let Some(fighter) = practice.arena.fighters().get(actor) else {
        return found;
    };
    if fighter.health == 0
        || !practice.shows(actor)
        || crate::shade::look(practice, actor).is_some()
    {
        return found;
    }
    for aura in fighter.auras.iter() {
        if found.len() >= MAX_SKINS {
            break;
        }
        let (look, _) = super::aura_look(registry, aura.spell, aura.effect);
        let Some(skin) = look.fx.as_ref().and_then(|moments| moments.skin) else {
            continue;
        };
        if found.iter().any(|(id, ..)| *id == look.id) {
            continue;
        }
        // A wound that another tells, or whose blade is still on its way.
        if skin.pattern == SkinPattern::Wound
            && (practice.vfx.unlanded(aura.caster, actor, aura.spell)
                || fighter.auras.iter().any(|other| {
                    other.caster == aura.caster && registry.look(other.spell).covers(look)
                }))
        {
            continue;
        }
        let seed = super::borne_salt(actor, aura.spell);
        found.push((look.id.clone(), skin, seed));
    }
    found
}

/// Who laid the aura on `actor` that draws `look`.
fn caster_of(practice: &Practice, registry: &Registry, actor: usize, look: &str) -> Option<usize> {
    let auras = &practice.arena.fighters().get(actor)?.auras;
    auras
        .iter()
        .find(|aura| super::aura_look(registry, aura.spell, aura.effect).0.id == look)
        .map(|aura| aura.caster)
        .filter(|caster| *caster != actor)
}

/// What the caster of the aura that draws `look` on `actor` has dealt it
/// since (a mark's).
fn charge_of(practice: &Practice, registry: &Registry, actor: usize, look: &str) -> u32 {
    let fighter = practice.arena.fighters().get(actor);
    fighter
        .into_iter()
        .flat_map(|fighter| fighter.auras.iter())
        .filter(|aura| super::aura_look(registry, aura.spell, aura.effect).0.id == look)
        .map(|aura| aura.amount)
        .max()
        .unwrap_or(0)
}

/// Which of [`REGIONS`] `part` lies in, as a bit: by its own name or a
/// near ancestor's (a kit's region node, or one of its primitives); hair is
/// [`HAIR`], a piece of armor below the head [`ARMOR`], one on it [`HELMET`].
fn region_of(
    part: Entity,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    armor: &Query<&worn_gear::Worn>,
) -> Option<u16> {
    let piece = parents
        .iter_ancestors(part)
        .find_map(|over| armor.get(over).ok());
    if let Some(piece) = piece {
        return Some(match piece.slot() {
            worn_gear::Slot::Head => HELMET,
            _ => ARMOR,
        });
    }
    let mut at = part;
    for _ in 0..REGION_DEPTH {
        if let Ok(name) = names.get(at) {
            let name = name.as_str();
            if let Some(covered) = hair_covered(name) {
                return covered.then_some(HAIR);
            }
            let found = REGIONS.iter().position(|(_, node)| {
                name == *node
                    || name
                        .strip_prefix(node)
                        .is_some_and(|rest| rest.starts_with('.'))
            });
            if let Some(i) = found {
                return Some(1 << i);
            }
        }
        at = parents.get(at).ok()?.parent();
    }
    None
}

/// A twin of a mesh of a body, `part`, on the same bones.
fn twin(
    commands: &mut Commands,
    part: Entity,
    (mesh, skinned, bounded, morph): (
        &Mesh3d,
        Option<&SkinnedMesh>,
        bool,
        Option<&MeshMorphWeights>,
    ),
    (material, tag): (Handle<SkinMaterial>, u32),
) -> Entity {
    let mut twin = commands.spawn((
        Name::new("Skin"),
        ChildOf(part),
        mesh.clone(),
        MeshMaterial3d(material),
        MeshTag::new(tag),
        Transform::default(),
        Visibility::Inherited,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    if let Some(skinned) = skinned {
        twin.insert(skinned.clone());
    }
    if bounded {
        twin.insert(DynamicSkinnedMeshBounds);
    }
    if let Some(morph) = morph {
        twin.insert(morph.clone());
    }
    twin.id()
}

/// Behind a loading screen, draws one clear twin of each kind of mesh a
/// skin may cover, so its pipeline is built there (`pipeline_pacing`
/// spreads them); takes them off once the screen lifts.
#[allow(clippy::too_many_arguments)]
pub(crate) fn warm(
    mut commands: Commands,
    startup: Res<crate::startup::State>,
    mut warmth: ResMut<Warmth>,
    mut made: ResMut<Assets<SkinMaterial>>,
    meshes: Res<Assets<Mesh>>,
    bodies: Query<Entity, With<FighterVisual>>,
    children: Query<&Children>,
    parts: Query<(Part, &InheritedVisibility), With<MeshMaterial3d<StandardMaterial>>>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    armor: Query<&worn_gear::Worn>,
    alive: Query<(), With<WarmTwin>>,
) {
    let warmth = &mut *warmth;
    if !startup.watching() {
        for (kind, twin) in warmth.twins.drain(..) {
            commands.entity(twin).try_despawn();
            warmth.done.insert(kind);
        }
        return;
    }
    // One whose mesh went before the screen lifted may have built nothing.
    warmth.twins.retain(|(_, twin)| alive.contains(*twin));
    let registry = Registry::embedded();
    let skins = arena_sim::spells::SpellId::all()
        .iter()
        .filter_map(|&spell| registry.look(spell).fx.as_ref())
        .flat_map(|look| [look.skin, look.mark])
        .flatten();
    let mut any = None;
    let mut regions = 0;
    for skin in skins {
        regions |= skin.regions;
        any = Some(skin);
    }
    let Some(any) = any else {
        return;
    };
    let mut material: [Option<Handle<SkinMaterial>>; 2] = [None, None];
    for part in bodies
        .iter()
        .flat_map(|body| children.iter_descendants(body))
    {
        let Ok((of, seen)) = parts.get(part) else {
            continue;
        };
        let region = region_of(part, &names, &parents, &armor).filter(|bit| regions & bit != 0);
        let Some(region) = region.filter(|_| seen.get()) else {
            continue;
        };
        let hair = region == HAIR;
        let Some(mesh) = meshes.get(of.0.id()) else {
            continue;
        };
        let kind = Kind {
            layout: match mesh.try_attributes() {
                Ok(attributes) => Ok(attributes
                    .map(|(attribute, _)| (attribute.id, attribute.format))
                    .collect()),
                Err(_) => Err(of.0.id()),
            },
            skinned: of.1.is_some(),
            morphed: of.3.is_some(),
            hair,
        };
        if warmth.done.contains(&kind) || warmth.twins.iter().any(|(other, _)| *other == kind) {
            continue;
        }
        let material = material[usize::from(hair)].get_or_insert_with(|| {
            made.add(SkinMaterial {
                look: SkinUniform::of(&any, hair),
            })
        });
        let twin = twin(&mut commands, part, of, (material.clone(), CLEAR));
        commands.entity(twin).insert(WarmTwin);
        warmth.twins.push((kind, twin));
    }
}

type Part = (
    &'static Mesh3d,
    Option<&'static SkinnedMesh>,
    Has<DynamicSkinnedMeshBounds>,
    Option<&'static MeshMorphWeights>,
);

/// Lays each skin borne on its body, crawling on, and takes it off again,
/// crumbling.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn wear(
    mut commands: Commands,
    mut practice: ResMut<Practice>,
    time: Res<Time>,
    mut skins: ResMut<Skins>,
    mut made: ResMut<Assets<SkinMaterial>>,
    visuals: Query<(Entity, &FighterVisual)>,
    children: Query<&Children>,
    parts: Query<Part, (With<MeshMaterial3d<StandardMaterial>>, Without<SkinTwin>)>,
    seen: Query<&InheritedVisibility>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    armor: Query<&worn_gear::Worn>,
    mut twins: Query<
        (Entity, &mut MeshTag, &mut Mesh3d),
        (With<SkinTwin>, Without<MeshMaterial3d<StandardMaterial>>),
    >,
) {
    let registry = Registry::embedded();
    let dt = time.delta_secs();
    let skins = &mut *skins;
    let mut all = std::mem::take(&mut practice.vfx.skins);
    // Whose skin was dropped with a match, a world or a slot's holder.
    for (twin, ..) in &twins {
        if !all
            .iter()
            .any(|worn| worn.twins.iter().any(|(_, of)| *of == twin))
        {
            commands.entity(twin).try_despawn();
        }
    }
    let count = practice.arena.fighters().len();
    let wanted: Vec<Vec<(String, Skin, u32)>> = (0..count)
        .map(|actor| borne(&practice, registry, actor))
        .collect();
    // Age what is worn; what is no longer borne crumbles, and goes once it
    // has (at once from a unit no longer shown).
    all.retain_mut(|worn| {
        worn.blow.1 = (worn.blow.1 - dt / FLARE).max(0.0);
        let still = match worn.life {
            Some(life) => worn.age < life - worn.skin.fade,
            None => wanted
                .get(worn.actor)
                .is_some_and(|list| list.iter().any(|(id, ..)| *id == worn.look)),
        };
        let shown =
            practice.shows(worn.actor) && crate::shade::look(&practice, worn.actor).is_none();
        let keep = if still {
            worn.ending = None;
            worn.age += dt;
            if let Some(all) = worn.skin.charge {
                let dealt = charge_of(&practice, registry, worn.actor, &worn.look);
                let full = (dealt as f32 / all as f32).min(1.0);
                worn.full += (full - worn.full) * (1.0 - (-COMES_ON * dt).exp());
            }
            true
        } else if shown {
            let ending = worn.ending.unwrap_or(0.0) + dt;
            worn.ending = Some(ending);
            ending < worn.skin.fade
        } else {
            false
        };
        if !keep {
            for (_, twin) in worn.twins.drain(..) {
                commands.entity(twin).try_despawn();
            }
        }
        keep
    });
    for (actor, list) in wanted.into_iter().enumerate() {
        for (look, skin, seed) in list {
            if !all
                .iter()
                .any(|worn| worn.actor == actor && worn.look == look)
            {
                // A wound or a burn that stays is on the side its caster struck from.
                let struck = matches!(skin.pattern, SkinPattern::Wound | SkinPattern::Burn)
                    .then(|| caster_of(&practice, registry, actor, &look))
                    .flatten()
                    .and_then(|caster| way_to(&practice, actor, caster));
                all.push(Worn {
                    actor,
                    look,
                    skin,
                    seed,
                    age: 0.0,
                    ending: None,
                    twins: Vec::new(),
                    life: None,
                    full: 0.0,
                    blow: (struck.map_or(0, sixteenth), 0.0),
                    burning: Burning::default(),
                });
            }
        }
    }
    if all.is_empty() {
        // Nobody wears one: their materials go, so none outlives its look.
        skins.materials.clear();
        return;
    }
    let roots: HashMap<usize, Entity> = visuals
        .iter()
        .map(|(root, visual)| (visual.0, root))
        .collect();
    for worn in &mut all {
        let mut material = |hair: bool| {
            let uniform = SkinUniform::of(&worn.skin, hair);
            let look = (worn.look.clone(), hair);
            match skins.materials.get(&look) {
                Some((was, handle)) if *was == uniform => handle.clone(),
                _ => {
                    let handle = made.add(SkinMaterial { look: uniform });
                    skins.materials.insert(look, (uniform, handle.clone()));
                    handle
                }
            }
        };
        let on_body = material(false);
        let on_hair = (worn.skin.regions & HAIR != 0).then(|| material(true));
        let tag = worn.tag();
        // A twin whose mesh went (a kit swapped) went with it.
        worn.twins.retain(|(_, twin)| twins.contains(*twin));
        let Some(&root) = roots.get(&worn.actor) else {
            continue;
        };
        for part in children.iter_descendants(root) {
            let Ok(of) = parts.get(part) else {
                continue;
            };
            let region = region_of(part, &names, &parents, &armor);
            let Some(region) = region.filter(|bit| worn.skin.regions & bit != 0) else {
                continue;
            };
            if let Some(&(_, twin)) = worn.twins.iter().find(|(covered, _)| *covered == part) {
                if let Ok((_, mut worn_tag, mut shape)) = twins.get_mut(twin) {
                    worn_tag.set_if_neq(MeshTag::new(tag));
                    // The body's model detail may change under it.
                    shape.set_if_neq(of.0.clone());
                }
                continue;
            }
            // One crumbling away only leaves: a mesh that comes meanwhile
            // (another kit) never had it.
            if worn.ending.is_some() {
                continue;
            }
            let material = match &on_hair {
                Some(on_hair) if region == HAIR => {
                    // The kit holds every style, all but one hidden.
                    if !seen.get(part).is_ok_and(|seen| seen.get()) {
                        continue;
                    }
                    on_hair.clone()
                }
                _ => on_body.clone(),
            };
            let twin = twin(&mut commands, part, of, (material, tag));
            commands.entity(twin).insert(SkinTwin);
            worn.twins.push((part, twin));
        }
    }
    practice.vfx.skins = all;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::fx_data::{self, region_bits};
    use arena_sim::auras::{Aura, Auras};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;

    fn round() -> Practice {
        let bloodbinder = Class::from_id("bloodbinder").unwrap();
        Practice::seated(&arena_map::colosseum(), vec![bloodbinder; 2])
    }

    fn bear(practice: &mut Practice, actor: usize, spells: &[&str]) {
        let auras: Vec<Aura> = spells
            .iter()
            .map(|key| Aura {
                spell: SpellId::from_key(key).unwrap(),
                effect: 0,
                caster: actor,
                remaining_ticks: 100,
                amount: 0,
            })
            .collect();
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[actor].auras = Auras::from_list(&auras).unwrap();
        let layout = practice.arena.layout().clone();
        practice.arena = arena_sim::arena::Arena::restore(layout, 0, fighters, None).unwrap();
    }

    fn app(practice: Practice) -> App {
        let mut app = App::new();
        app.insert_resource(practice)
            .init_resource::<Time>()
            .init_resource::<Skins>()
            .init_resource::<Assets<SkinMaterial>>()
            .add_systems(Update, wear);
        app
    }

    /// A Sunwarden burning in Slagskin at `actor`, its skin on.
    fn burning(practice: &mut Practice, actor: usize) {
        practice.vfx.skins = borne_of(practice, actor);
    }

    fn borne_of(practice: &mut Practice, actor: usize) -> Vec<Worn> {
        bear(practice, actor, &["slagskin"]);
        borne_of_look(practice, actor)
    }

    fn borne_of_look(practice: &Practice, actor: usize) -> Vec<Worn> {
        borne(practice, Registry::embedded(), actor)
            .into_iter()
            .map(|(look, skin, seed)| Worn {
                actor,
                look,
                skin,
                seed,
                age: 1.0,
                ending: None,
                twins: Vec::new(),
                life: None,
                full: 0.0,
                blow: (0, 0.0),
                burning: Burning::default(),
            })
            .collect()
    }

    #[test]
    fn a_blow_flares_the_slag_on_the_side_it_came_from() {
        let mut practice = round();
        burning(&mut practice, 0);
        assert_eq!(practice.vfx.skins.len(), 1);
        // Faced from the front, then from behind.
        let at = |practice: &Practice, actor: usize| {
            crate::world(practice.arena.fighters()[actor].position)
        };
        let toward = at(&practice, 1) - at(&practice, 0);
        for (turned, sixteenth) in [(0.0, 0), (std::f32::consts::PI, 8)] {
            practice.facings[0] = (-toward.x).atan2(-toward.z) + turned;
            struck(&mut practice, 1, 0, None);
            assert_eq!(practice.vfx.skins[0].blow, (sixteenth, 1.0));
        }
        // Its left is a quarter on: the rest pose's +X.
        practice.facings[0] = (-toward.x).atan2(-toward.z) - std::f32::consts::FRAC_PI_2;
        struck(&mut practice, 1, 0, None);
        assert_eq!(practice.vfx.skins[0].blow.0, 4);
        // The tag carries it, whole, in its top byte.
        assert_eq!(practice.vfx.skins[0].tag() >> 24, 4 | (15 << 4));
    }

    #[test]
    fn a_mark_comes_on_with_what_its_caster_deals_and_answers_to_nobody_else() {
        let knell = SpellId::from_key("knell").unwrap();
        let necromancer = Class::from_id("necromancer").unwrap();
        let mut app = app(Practice::seated(
            &arena_map::colosseum(),
            vec![necromancer; 4],
        ));
        let mut come = Vec::new();
        for amount in [0, 4_000, 8_000, 40_000] {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            let mut fighters = practice.arena.fighters().to_vec();
            let aura = Aura {
                spell: knell,
                effect: 0,
                caster: 0,
                remaining_ticks: 200,
                amount,
            };
            fighters[1].auras = Auras::from_list(&[aura]).unwrap();
            let layout = practice.arena.layout().clone();
            practice.arena = arena_sim::arena::Arena::restore(layout, 0, fighters, None).unwrap();
            for _ in 0..40 {
                step(&mut app, 0.1);
            }
            let practice = app.world().resource::<Practice>();
            come.push(practice.vfx.skins[0].state().0);
        }
        assert!(come.is_sorted_by(|a, b| a < b), "{come:?}");
        assert!((come[0] - PATCH).abs() < 1e-3 && (come[3] - COVERED).abs() < 1e-3);
        let mut practice = app.world_mut().resource_mut::<Practice>();
        struck(&mut practice, 2, 1, None);
        assert_eq!(practice.vfx.skins[0].blow.1, 0.0, "an ally's blow");
        struck(&mut practice, 0, 1, None);
        assert!(practice.vfx.skins[0].blow.1 > 0.0);
    }

    #[test]
    fn a_light_that_sank_is_drawn_no_longer_than_it_shows() {
        let look = |key: &str| {
            let look = Registry::embedded().look(arena_sim::spells::SpellId::named(key));
            look.fx.clone().unwrap().mark.unwrap()
        };
        let mut skins = Vec::new();
        let sunk = look("sundown");
        mark(&mut skins, 0, ("sundown", sunk), Vec3::Z, 2.0, 1);
        assert_eq!(skins[0].life, Some(sunk.spread + sunk.fade));
        // A scar stays for as long as its impact.
        mark(
            &mut skins,
            1,
            ("searbrand", look("searbrand")),
            Vec3::Z,
            2.0,
            1,
        );
        assert_eq!(skins[1].life, Some(2.0));
    }

    #[test]
    fn a_kept_burn_flares_at_its_own_pulse_and_no_other_looks() {
        let mut practice = round();
        bear(&mut practice, 1, &["slagburn"]);
        let mut worn = borne_of_look(&practice, 1);
        assert_eq!(worn.len(), 1);
        for (actor, look) in [(0, "slagburn"), (1, "crucible-blow")] {
            flare(&mut worn, actor, look);
            assert_eq!(worn[0].flare(), 0.0, "{actor} {look}");
        }
        flare(&mut worn, 1, "slagburn");
        assert_eq!(worn[0].flare(), 1.0);
        // Once it is going out nothing lights it again.
        worn[0].blow.1 = 0.0;
        worn[0].ending = Some(0.1);
        flare(&mut worn, 1, "slagburn");
        assert_eq!(worn[0].flare(), 0.0);
    }

    #[test]
    fn a_blow_waits_for_its_projectile_and_one_on_oneself_or_no_slag_flares_nothing() {
        let mut practice = round();
        burning(&mut practice, 0);
        struck(&mut practice, 1, 0, Some((20.0, 0.3)));
        let worn = &practice.vfx.skins[0];
        assert!(worn.blow.1 > 1.0 && worn.flare() == 0.0, "{:?}", worn.blow);
        practice.vfx.skins[0].blow = (0, 0.0);
        struck(&mut practice, 0, 0, None);
        assert_eq!(practice.vfx.skins[0].blow.1, 0.0);
        bear(&mut practice, 0, &["coagulant_skin"]);
        practice.vfx.skins = borne_of(&mut practice, 1);
        practice.vfx.skins[0].skin.pattern = SkinPattern::Crust;
        struck(&mut practice, 0, 1, None);
        assert_eq!(practice.vfx.skins[0].blow.1, 0.0);
    }

    /// An app whose loading screen is up, warming skins.
    fn loading() -> App {
        let mut app = App::new();
        app.init_resource::<crate::startup::State>()
            .init_resource::<Warmth>()
            .init_resource::<Assets<SkinMaterial>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Mesh>>()
            .add_systems(Update, warm);
        app
    }

    /// `part` drawn as `mesh`, seen or not.
    fn shape(app: &mut App, part: Entity, mesh: &Handle<Mesh>, seen: bool) {
        let seen = if seen {
            InheritedVisibility::VISIBLE
        } else {
            InheritedVisibility::HIDDEN
        };
        app.world_mut()
            .entity_mut(part)
            .insert((Mesh3d(mesh.clone()), seen));
    }

    /// A kit body for `actor`: region nodes, each with a mesh primitive
    /// under it, a hair mesh and a weapon in the hand.
    fn body(app: &mut App, actor: usize) -> HashMap<&'static str, Entity> {
        let world = app.world_mut();
        let worn = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let root = world
            .spawn((FighterVisual(actor), Transform::default()))
            .id();
        let mut parts = HashMap::new();
        for node in [
            "Body_Head",
            "Body_Chest",
            "Body_UpperArms",
            "Body_Shins",
            "Hair_SweptBack",
            "hand_r",
        ] {
            let at = world.spawn((Name::new(node), ChildOf(root))).id();
            let mesh = world
                .spawn((
                    Name::new(format!("{node}.0")),
                    ChildOf(at),
                    Mesh3d(Handle::default()),
                    MeshMaterial3d(worn.clone()),
                ))
                .id();
            parts.insert(node, mesh);
        }
        parts
    }

    fn twin_of(app: &mut App, part: Entity) -> Option<Entity> {
        let mut query = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<SkinTwin>>();
        query
            .iter(app.world())
            .find(|(_, parent)| parent.parent() == part)
            .map(|(twin, _)| twin)
    }

    fn twins(app: &mut App) -> usize {
        let mut query = app.world_mut().query::<&SkinTwin>();
        query.iter(app.world()).count()
    }

    fn step(app: &mut App, seconds: f32) {
        let frames = (seconds / 0.05).ceil() as usize;
        for _ in 0..frames {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(50));
            app.update();
        }
    }

    fn come_and_gone(app: &App, twin: Entity) -> (u32, u32) {
        let tag = app.world().get::<MeshTag>(twin).unwrap().value;
        (tag & 255, (tag >> 8) & 255)
    }

    #[test]
    fn regions_and_their_groups_name_the_kits_nodes() {
        assert_eq!(region_bits("chest"), Some(1 << 2));
        let arms = region_bits("arms").unwrap();
        assert_eq!(arms.count_ones(), 4);
        let body = region_bits("body").unwrap();
        assert_eq!(
            body & region_bits("head").unwrap(),
            0,
            "the face stays clear"
        );
        assert_eq!(body.count_ones() as usize, REGIONS.len() - 1);
        assert_eq!(region_bits("tail"), None);
        // Every kit names the same regions the file may.
        for kit in [
            "meshy-human-male",
            "meshy-human-female",
            "meshy-undead-male",
            "meshy-undead-female",
        ] {
            let path = format!(
                "{}/../../assets/characters/kits/{kit}/kit.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).unwrap();
            let json: serde_json::Value = serde_json::from_str(&text).unwrap();
            let nodes: Vec<&str> = json["regions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|node| node.as_str().unwrap())
                .collect();
            let ours: Vec<&str> = REGIONS.iter().map(|(_, node)| *node).collect();
            assert_eq!(nodes, ours, "{kit}");
        }
    }

    #[test]
    fn blood_tithe_and_coagulant_skin_draw_on_the_body() {
        let registry = Registry::embedded();
        let skin = |key: &str| {
            registry
                .look(SpellId::from_key(key).unwrap())
                .fx
                .as_ref()
                .and_then(|moments| moments.skin)
                .unwrap_or_else(|| panic!("{key} has a skin"))
        };
        let tithe = skin("ichor_carapace");
        let chest = region_bits("chest").unwrap();
        let arms = region_bits("upper_arms").unwrap();
        let head = region_bits("head").unwrap();
        assert_eq!(tithe.regions & (chest | arms), chest | arms);
        assert_eq!(tithe.regions & head, 0, "the face stays clear");
        let coagulant = skin("coagulant_skin");
        assert_eq!(coagulant.regions & head, 0, "the face stays clear");
        // The armour lies on the skin a player sees: the shirt covers the
        // torso.
        let limbs = region_bits("arms").unwrap() | region_bits("legs").unwrap();
        assert_eq!(coagulant.regions, limbs, "arms and legs only");
        let torso = region_bits("torso").unwrap() | region_bits("trunks").unwrap();
        assert_eq!(coagulant.regions & torso, 0, "nothing on the torso");
        assert!(coagulant.cover >= tithe.cover, "a shell, not markings");
        for skin in [tithe, coagulant] {
            assert!(skin.spread > 0.0 && skin.fade > 0.0);
        }
    }

    /// What is worn hides the body: a skin that names `armor` lies on that
    /// too, all but the helmet, and one that does not leaves it alone.
    #[test]
    fn grit_lies_over_the_armor_and_other_skins_do_not() {
        use worn_gear::{Slot, Worn};
        let mut practice = round();
        bear(&mut practice, 0, &["grit"]);
        bear(&mut practice, 1, &["coagulant_skin"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let mut pieces = Vec::new();
        for actor in [0, 1] {
            let parts = body(&mut app, actor);
            let world = app.world_mut();
            let kit = world.get::<ChildOf>(parts["Body_Chest"]).unwrap().parent();
            let kit = world.get::<ChildOf>(kit).unwrap().parent();
            let material = world.resource_mut::<Assets<StandardMaterial>>();
            let material = material.into_inner().add(StandardMaterial::default());
            for slot in [Slot::Chest, Slot::Head] {
                let piece = world.spawn((Worn::on(kit, slot), ChildOf(kit))).id();
                let node = world.spawn((Name::new("Gear"), ChildOf(piece))).id();
                let mesh = (Mesh3d(Handle::default()), MeshMaterial3d(material.clone()));
                pieces.push(world.spawn((mesh, ChildOf(node))).id());
            }
        }
        step(&mut app, 0.2);
        let covered: Vec<bool> = pieces
            .into_iter()
            .map(|piece| twin_of(&mut app, piece).is_some())
            .collect();
        assert_eq!(covered, [true, false, false, false]);
    }

    fn wound(fade: f32) -> Skin {
        let file: fx_data::SkinFile = toml::from_str(
            "regions = [\"chest\"]\npattern = \"wound\"\nwound = { length = 0.5, width = 0.06 }",
        )
        .unwrap();
        Skin {
            fade,
            ..file.resolve(&[Vec3::ONE; 3])
        }
    }

    #[test]
    fn a_blows_mark_is_on_the_side_it_came_from_and_goes_in_its_time() {
        let mut app = app(round());
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        let skins = |app: &mut App, toward: Vec3| {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            mark(
                &mut practice.vfx.skins,
                0,
                ("cut", wound(0.2)),
                toward,
                0.6,
                7,
            );
        };
        // From its left, in its own frame, where its front is -Z.
        skins(&mut app, Vec3::NEG_X);
        step(&mut app, 0.1);
        let worn = |app: &App| app.world().resource::<Practice>().vfx.skins.clone();
        assert_eq!(worn(&app)[0].blow.0, 4);
        let twin = twin_of(&mut app, parts["Body_Chest"]).expect("on the struck chest");
        assert!(twin_of(&mut app, parts["Body_UpperArms"]).is_none());
        // A second blow of the same look opens it anew where that one fell.
        skins(&mut app, Vec3::Z);
        step(&mut app, 0.1);
        assert_eq!(worn(&app).len(), 1);
        assert_eq!((worn(&app)[0].blow.0, worn(&app)[0].ending), (8, None));
        assert_eq!(twin_of(&mut app, parts["Body_Chest"]), Some(twin));
        // It closes over its last 0.2 s and is gone with its moment.
        step(&mut app, 0.35);
        assert!(worn(&app)[0].ending.is_some());
        step(&mut app, 0.25);
        assert!(worn(&app).is_empty());
        assert!(twin_of(&mut app, parts["Body_Chest"]).is_none());
    }

    #[test]
    fn a_body_carries_two_marks_at_most_and_the_oldest_goes() {
        let mut skins = Vec::new();
        for look in ["one", "two", "three"] {
            mark(&mut skins, 0, (look, wound(0.2)), Vec3::NEG_Z, 1.0, 1);
        }
        let looks: Vec<&str> = skins.iter().map(|worn| worn.look.as_str()).collect();
        assert_eq!(looks, ["two mark", "three mark"]);
    }

    #[test]
    fn a_skin_crawls_on_over_its_regions_and_crumbles_off() {
        let mut practice = round();
        bear(&mut practice, 0, &["ichor_carapace"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        let theirs = body(&mut app, 1);
        app.update();
        let chest = twin_of(&mut app, parts["Body_Chest"]).expect("on the chest");
        assert!(
            twin_of(&mut app, parts["Body_UpperArms"]).is_some(),
            "on the arms"
        );
        for clear in ["Body_Head", "Hair_SweptBack", "hand_r"] {
            assert!(
                twin_of(&mut app, parts[clear]).is_none(),
                "{clear} stays clear"
            );
        }
        for part in theirs.values() {
            assert!(twin_of(&mut app, *part).is_none(), "only on its bearer");
        }
        // It comes over the body, then stays whole.
        let (come, gone) = come_and_gone(&app, chest);
        assert!(come < 255 && gone == 0, "{come}");
        step(&mut app, 2.0);
        assert_eq!(come_and_gone(&app, chest), (255, 0));
        let drawn = twins(&mut app);

        // The aura ends: it crumbles, then goes, and the body is as it was.
        bear(&mut app.world_mut().resource_mut::<Practice>(), 0, &[]);
        step(&mut app, 0.1);
        let (_, gone) = come_and_gone(&app, chest);
        assert!(gone > 0 && gone < 255, "{gone}");
        assert_eq!(twins(&mut app), drawn, "still there while it crumbles");
        step(&mut app, 2.0);
        assert_eq!(twins(&mut app), 0);
        assert!(app.world().resource::<Skins>().materials.is_empty());
        assert!(app.world().get_entity(parts["Body_Chest"]).is_ok());
    }

    #[test]
    fn slag_burns_the_hair_that_shows_but_not_what_shades_the_scalp() {
        for (name, covered) in [
            ("Hair_Waves", Some(true)),
            ("Hair_Dreads.Hair_Dreads_Band", Some(true)),
            ("Beard_Full.Beard_Full", Some(true)),
            ("Hair_Waves.Hair_Waves_Scalp", Some(false)),
            ("Hair_Braid.Hair_Scalp", Some(false)),
            ("Beard_Stubble", Some(false)),
            ("Brows_Bold", None),
            ("Body_Head", None),
        ] {
            assert_eq!(hair_covered(name), covered, "{name}");
        }
        let mut practice = round();
        bear(&mut practice, 0, &["slagskin"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        let hair = parts["Hair_SweptBack"];
        shape(&mut app, hair, &Handle::default(), false);
        app.update();
        assert!(twin_of(&mut app, parts["Body_Head"]).is_some());
        assert!(twin_of(&mut app, hair).is_none(), "a style not worn");
        shape(&mut app, hair, &Handle::default(), true);
        app.update();
        let twin = twin_of(&mut app, hair).expect("on the hair worn");
        let of = |app: &App, twin: Entity| {
            app.world()
                .get::<MeshMaterial3d<SkinMaterial>>(twin)
                .unwrap()
                .id()
        };
        let head = twin_of(&mut app, parts["Body_Head"]).unwrap();
        assert_ne!(of(&app, twin), of(&app, head), "hair has its own");
    }

    #[test]
    fn two_skins_lie_together_and_a_hidden_bearer_loses_them_at_once() {
        let mut practice = round();
        bear(&mut practice, 0, &["ichor_carapace", "coagulant_skin"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        app.update();
        let mut query = app.world_mut().query_filtered::<&ChildOf, With<SkinTwin>>();
        let mut on = |app: &App, part: &str| {
            query
                .iter(app.world())
                .filter(|parent| parent.parent() == parts[part])
                .count()
        };
        assert_eq!(on(&app, "Body_UpperArms"), 2, "one twin a skin");
        assert_eq!(on(&app, "Body_Chest"), 1, "the armour leaves the chest");
        assert!(
            twin_of(&mut app, parts["Body_Shins"]).is_some(),
            "the armour reaches the legs"
        );

        app.world_mut().resource_mut::<Practice>().hidden = vec![true, false];
        app.update();
        assert_eq!(twins(&mut app), 0, "nothing hints at where it is");
    }

    /// One wearing Coagulant Skin a while, on its shins.
    fn worn() -> (App, HashMap<&'static str, Entity>) {
        let mut practice = round();
        bear(&mut practice, 0, &["coagulant_skin"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        step(&mut app, 1.0);
        assert!(twin_of(&mut app, parts["Body_Shins"]).is_some());
        (app, parts)
    }

    #[test]
    fn a_new_match_or_a_slots_new_holder_drops_a_skin_at_once() {
        for new_match in [true, false] {
            let (mut app, _) = worn();
            let mut practice = app.world_mut().resource_mut::<Practice>();
            bear(&mut practice, 0, &[]);
            if new_match {
                practice.vfx = crate::spell_vfx::Effects::default();
            } else {
                practice.vfx.forget(0);
            }
            app.update();
            assert_eq!(twins(&mut app), 0, "no crumbling on another's body");
            assert!(app.world().resource::<Skins>().materials.is_empty());
        }
        // Another slot's new holder leaves it be.
        let (mut app, _) = worn();
        let drawn = twins(&mut app);
        app.world_mut().resource_mut::<Practice>().vfx.forget(1);
        app.update();
        assert_eq!(twins(&mut app), drawn);
    }

    #[test]
    fn a_skin_crumbling_away_covers_no_mesh_that_comes_meanwhile() {
        let (mut app, parts) = worn();
        // Another mesh of `Body_Shins`, as another kit's comes in.
        let arrive = |app: &mut App| {
            let shins = parts["Body_Shins"];
            let node = app.world().get::<ChildOf>(shins).unwrap().parent();
            let own = app
                .world()
                .get::<MeshMaterial3d<StandardMaterial>>(shins)
                .unwrap()
                .clone();
            app.world_mut()
                .spawn((ChildOf(node), Mesh3d(Handle::default()), own))
                .id()
        };
        let early = arrive(&mut app);
        step(&mut app, 0.05);
        assert!(
            twin_of(&mut app, early).is_some(),
            "covered while it is worn"
        );
        bear(&mut app.world_mut().resource_mut::<Practice>(), 0, &[]);
        step(&mut app, 0.05);
        let drawn = twins(&mut app);
        assert!(drawn > 0, "still crumbling");
        let late = arrive(&mut app);
        step(&mut app, 0.05);
        assert!(twin_of(&mut app, late).is_none());
        assert_eq!(twins(&mut app), drawn);
    }

    #[test]
    fn each_kind_of_mesh_is_warmed_once_and_clear_behind_the_loading_screen() {
        let mut app = loading();
        let parts = body(&mut app, 0);
        let twin_body = body(&mut app, 1);
        let mut add = |mesh: Mesh| app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        let plain = add(Mesh::from(Cuboid::default()));
        let alike = add(Mesh::from(Sphere::default()));
        let bare = add(Mesh::from(Cuboid::default()).with_removed_attribute(Mesh::ATTRIBUTE_UV_0));
        shape(&mut app, parts["Body_Chest"], &plain, true);
        shape(&mut app, parts["Body_UpperArms"], &alike, true);
        shape(&mut app, parts["Body_Shins"], &bare, false);
        shape(&mut app, parts["Hair_SweptBack"], &bare, true);
        shape(&mut app, twin_body["Body_Chest"], &plain, true);
        let warming = |app: &mut App| -> Vec<(Entity, u32)> {
            let mut query = app
                .world_mut()
                .query_filtered::<(&ChildOf, &MeshTag), With<WarmTwin>>();
            query
                .iter(app.world())
                .map(|(parent, tag)| (parent.parent(), tag.value))
                .collect()
        };
        app.update();
        app.update();
        // One for the two meshes laid out alike and one for the hair, drawn
        // from both sides; none for what is not in view.
        let twins = warming(&mut app);
        assert_eq!(twins.len(), 2, "{twins:?}");
        assert!(twins.iter().any(|(on, _)| *on == parts["Hair_SweptBack"]));
        for (_, tag) in twins {
            assert_eq!((tag >> 8) & 255, 255, "crumbled away: nothing shows");
        }
        // Another kind comes into view.
        shape(&mut app, parts["Body_Shins"], &bare, true);
        app.update();
        assert_eq!(warming(&mut app).len(), 3);
        // The screen lifts: they go, and are never needed again.
        app.world_mut()
            .resource_mut::<crate::startup::State>()
            .finish_for_tests();
        app.update();
        assert!(warming(&mut app).is_empty());
        app.insert_resource(crate::startup::State::default());
        app.update();
        assert!(warming(&mut app).is_empty(), "warmed already");
    }
}
